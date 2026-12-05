use std::{
    collections::VecDeque,
    convert::Infallible,
    net::SocketAddr,
    pin::Pin,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
    task::{Context, Poll},
    time::Duration,
};

use bytes::Bytes;
use http::{HeaderMap, HeaderValue, Request, Response, StatusCode, Version};
use http_body::{Body, Frame};
use http_body_util::{BodyExt, Full, combinators::UnsyncBoxBody};
use hyper::{body::Incoming, service::service_fn};
use hyper_util::{
    client::legacy::Client,
    rt::{TokioExecutor, TokioIo},
};
use lb_config::HttpConfig;
use lb_proxy::HttpServer;
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
    sync::oneshot,
    task::{JoinHandle, JoinSet},
    time::timeout,
};

const WAIT: Duration = Duration::from_secs(5);
type TestBody = UnsyncBoxBody<Bytes, Infallible>;

fn full(data: &'static [u8]) -> TestBody {
    Full::new(Bytes::from_static(data)).boxed_unsync()
}

struct Proxy {
    address: SocketAddr,
    stop: oneshot::Sender<()>,
    task: JoinHandle<Result<(), lb_proxy::HttpServerError>>,
}

impl Proxy {
    async fn start(settings: &str, routes: &str) -> Self {
        let config = HttpConfig::parse(&format!(
            "[http]\nlisten = '127.0.0.1:0'\n{settings}\n{routes}"
        ))
        .unwrap();
        let proxy = HttpServer::bind(config).await.unwrap();
        let address = proxy.local_addr().unwrap();
        let (stop, signal) = oneshot::channel();
        let task = tokio::spawn(proxy.serve(async {
            let _ = signal.await;
        }));
        Self {
            address,
            stop,
            task,
        }
    }

    async fn finish(self) {
        self.stop.send(()).unwrap();
        timeout(WAIT, self.task).await.unwrap().unwrap().unwrap();
    }
}

fn route(address: SocketAddr, protocol: &str) -> String {
    format!("[[routes]]\npath_prefix = '/'\nprotocol = '{protocol}'\nupstream = '{address}'\n")
}

async fn listener() -> TcpListener {
    TcpListener::bind("127.0.0.1:0").await.unwrap()
}

fn run_upstream<F, Fut>(
    listener: TcpListener,
    h2: bool,
    handler: F,
) -> (Arc<AtomicUsize>, JoinHandle<()>)
where
    F: Fn(Request<Incoming>) -> Fut + Clone + Send + Sync + 'static,
    Fut: Future<Output = Response<TestBody>> + Send + 'static,
{
    let accepted = Arc::new(AtomicUsize::new(0));
    let count = accepted.clone();
    let task = tokio::spawn(async move {
        let mut tasks = JoinSet::new();
        loop {
            tokio::select! {
                Some(_) = tasks.join_next(), if !tasks.is_empty() => {}
                socket = listener.accept() => {
                    let (socket, _) = socket.unwrap();
                    count.fetch_add(1, Ordering::Relaxed);
                    let handler = handler.clone();
                    tasks.spawn(async move {
                        let service = service_fn(move |request| {
                            let result = handler(request);
                            async move { Ok::<_, Infallible>(result.await) }
                        });
                        let io = TokioIo::new(socket);
                        if h2 {
                            let _ = hyper::server::conn::http2::Builder::new(TokioExecutor::new()).serve_connection(io, service).await;
                        } else {
                            let _ = hyper::server::conn::http1::Builder::new().serve_connection(io, service).with_upgrades().await;
                        }
                    });
                }
            }
        }
    });
    (accepted, task)
}

async fn send(
    client: &Client<hyper_util::client::legacy::connect::HttpConnector, TestBody>,
    request: Request<TestBody>,
) -> Response<Incoming> {
    timeout(WAIT, client.request(request))
        .await
        .unwrap()
        .unwrap()
}

#[tokio::test]
async fn host_and_path_routes_strip_hop_headers_and_reuse_http1_upstream() {
    let primary = listener().await;
    let fallback = listener().await;
    let routes = format!(
        "[[routes]]\nhost = 'api.local'\npath_prefix = '/api'\nupstream = '{}'\n{}",
        primary.local_addr().unwrap(),
        route(fallback.local_addr().unwrap(), "http1")
    );
    let (primary_count, primary) = run_upstream(primary, false, |request| async move {
        assert_eq!(request.uri().path_and_query().unwrap(), "/api/test?a=1");
        assert_eq!(request.headers()["host"], "API.local:8080");
        assert!(!request.headers().contains_key("x-private-a"));
        assert!(!request.headers().contains_key("x-private-b"));
        assert!(!request.headers().contains_key("x-forwarded-for"));
        Response::builder()
            .header("connection", "x-upstream-private")
            .header("x-upstream-private", "secret")
            .body(full(b"primary"))
            .unwrap()
    });
    let (_, fallback) = run_upstream(fallback, false, |_| async {
        Response::new(full(b"fallback"))
    });
    let proxy = Proxy::start("", &routes).await;
    let client = Client::builder(TokioExecutor::new()).build_http();
    for path in ["/api/test?a=1", "/api/test?a=1", "/apix"] {
        let request = Request::builder()
            .uri(format!("http://{}{path}", proxy.address))
            .header("host", "API.local:8080")
            .header("connection", "x-private-a")
            .header("connection", "x-private-b")
            .header("x-private-a", "secret")
            .header("x-private-b", "secret")
            .header("x-forwarded-for", "198.51.100.1")
            .body(full(b""))
            .unwrap();
        let response = send(&client, request).await;
        assert_eq!(response.status(), StatusCode::OK);
        assert!(!response.headers().contains_key("x-upstream-private"));
        let data = response.into_body().collect().await.unwrap().to_bytes();
        assert_eq!(
            data,
            if path == "/apix" {
                &b"fallback"[..]
            } else {
                &b"primary"[..]
            }
        );
    }
    assert_eq!(primary_count.load(Ordering::Relaxed), 1);
    proxy.finish().await;
    primary.abort();
    fallback.abort();
}

struct Frames(VecDeque<Frame<Bytes>>);
impl Body for Frames {
    type Data = Bytes;
    type Error = Infallible;

    fn poll_frame(
        mut self: Pin<&mut Self>,
        _: &mut Context<'_>,
    ) -> Poll<Option<Result<Frame<Bytes>, Infallible>>> {
        Poll::Ready(self.0.pop_front().map(Ok))
    }
}

#[tokio::test]
async fn http2_forwards_grpc_frames_and_status_trailers() {
    let upstream = listener().await;
    let routes = route(upstream.local_addr().unwrap(), "h2c");
    let (_, upstream) = run_upstream(upstream, true, |request| async {
        assert_eq!(request.version(), Version::HTTP_2);
        assert_eq!(request.uri().path(), "/demo.Echo/Send");
        assert_eq!(request.headers()["te"], "trailers");
        assert_eq!(request.headers()["content-type"], "application/grpc");
        let body = request.into_body().collect().await.unwrap().to_bytes();
        assert_eq!(body, &b"\x00\x00\x00\x00\x01z"[..]);
        let mut trailers = HeaderMap::new();
        trailers.insert("grpc-status", HeaderValue::from_static("0"));
        let frames = Frames(VecDeque::from([
            Frame::data(body),
            Frame::trailers(trailers),
        ]));
        Response::builder()
            .header("content-type", "application/grpc")
            .body(frames.boxed_unsync())
            .unwrap()
    });
    let proxy = Proxy::start("", &routes).await;
    let client = Client::builder(TokioExecutor::new())
        .http2_only(true)
        .build_http();
    let request = Request::post(format!("http://{}/demo.Echo/Send", proxy.address))
        .version(Version::HTTP_2)
        .header("te", "trailers")
        .header("content-type", "application/grpc")
        .body(full(b"\x00\x00\x00\x00\x01z"))
        .unwrap();
    let response = send(&client, request).await;
    assert_eq!(response.version(), Version::HTTP_2);
    assert_eq!(response.status(), StatusCode::OK);
    let response = response.into_body().collect().await.unwrap();
    assert_eq!(response.trailers().unwrap()["grpc-status"], "0");
    assert_eq!(response.to_bytes(), &b"\x00\x00\x00\x00\x01z"[..]);
    proxy.finish().await;
    upstream.abort();
}

async fn read_head(socket: &mut TcpStream) -> String {
    timeout(WAIT, async {
        let mut bytes = Vec::new();
        while !bytes.ends_with(b"\r\n\r\n") {
            assert!(bytes.len() < 8192);
            bytes.push(socket.read_u8().await.unwrap());
        }
        String::from_utf8(bytes).unwrap()
    })
    .await
    .unwrap()
}

#[tokio::test]
async fn websocket_handshake_preserves_buffered_frames_and_tunnels_bytes() {
    let upstream = listener().await;
    let routes = route(upstream.local_addr().unwrap(), "http1");
    let (finished, done) = oneshot::channel();
    let task = tokio::spawn(async move {
        let (mut socket, _) = upstream.accept().await.unwrap();
        let request = read_head(&mut socket).await.to_ascii_lowercase();
        assert!(request.contains("upgrade: websocket"));
        assert!(request.contains("sec-websocket-key: dghlihnhbxbszsbub25jzq=="));
        socket.write_all(b"HTTP/1.1 101 Switching Protocols\r\nConnection: Upgrade\r\nUpgrade: websocket\r\nSec-WebSocket-Accept: s3pPLMBiTxaQ9kYGzzhZRbK+xOo=\r\n\r\n\x81\x02ok").await.unwrap();
        let mut masked = [0; 7];
        socket.read_exact(&mut masked).await.unwrap();
        assert_eq!(masked, [0x81, 0x81, 1, 2, 3, 4, b'x' ^ 1]);
        finished.send(()).unwrap();
    });
    let proxy = Proxy::start("", &routes).await;
    let mut socket = TcpStream::connect(proxy.address).await.unwrap();
    socket.write_all(b"GET /ws HTTP/1.1\r\nHost: local\r\nConnection: Upgrade\r\nUpgrade: websocket\r\nSec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\nSec-WebSocket-Version: 13\r\n\r\n").await.unwrap();
    assert!(read_head(&mut socket).await.starts_with("HTTP/1.1 101"));
    let mut frame = [0; 4];
    timeout(WAIT, socket.read_exact(&mut frame))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(&frame, b"\x81\x02ok");
    socket
        .write_all(&[0x81, 0x81, 1, 2, 3, 4, b'x' ^ 1])
        .await
        .unwrap();
    timeout(WAIT, done).await.unwrap().unwrap();
    drop(socket);
    proxy.finish().await;
    task.await.unwrap();
}

#[tokio::test]
async fn upload_forwards_before_client_finishes_and_overload_returns_503() {
    let upstream = listener().await;
    let routes = route(upstream.local_addr().unwrap(), "http1");
    let (seen, first_chunk) = oneshot::channel();
    let seen = Arc::new(tokio::sync::Mutex::new(Some(seen)));
    let (_, upstream) = run_upstream(upstream, false, move |request| {
        let seen = seen.clone();
        async move {
            let mut body = request.into_body();
            assert_eq!(
                body.frame().await.unwrap().unwrap().into_data().unwrap(),
                &b"abc"[..]
            );
            seen.lock().await.take().unwrap().send(()).unwrap();
            assert_eq!(body.collect().await.unwrap().to_bytes(), &b"def"[..]);
            Response::new(full(b"done"))
        }
    });
    let proxy = Proxy::start("max_in_flight = 1", &routes).await;
    let mut upload = TcpStream::connect(proxy.address).await.unwrap();
    upload
        .write_all(b"POST / HTTP/1.1\r\nHost: local\r\nContent-Length: 6\r\n\r\nabc")
        .await
        .unwrap();
    timeout(WAIT, first_chunk).await.unwrap().unwrap();
    let client = Client::builder(TokioExecutor::new()).build_http();
    let response = send(
        &client,
        Request::get(format!("http://{}/", proxy.address))
            .body(full(b""))
            .unwrap(),
    )
    .await;
    assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);
    upload.write_all(b"def").await.unwrap();
    assert!(read_head(&mut upload).await.starts_with("HTTP/1.1 200"));
    proxy.finish().await;
    upstream.abort();
}

#[tokio::test]
async fn maps_missing_route_unreachable_upstream_and_response_head_timeout() {
    let dead = tokio::net::TcpSocket::new_v4().unwrap();
    dead.bind("127.0.0.1:0".parse().unwrap()).unwrap();
    let upstream = listener().await;
    let routes = format!(
        "[[routes]]\npath_prefix = '/dead'\nupstream = '{}'\n[[routes]]\npath_prefix = '/slow'\nupstream = '{}'\n",
        dead.local_addr().unwrap(),
        upstream.local_addr().unwrap()
    );
    let (_, upstream) = run_upstream(upstream, false, |_| async {
        std::future::pending::<()>().await;
        Response::new(full(b"late"))
    });
    let proxy = Proxy::start("request_timeout_ms = 250", &routes).await;
    let client = Client::builder(TokioExecutor::new()).build_http();
    for (path, expected) in [
        ("/missing", StatusCode::NOT_FOUND),
        ("/dead", StatusCode::BAD_GATEWAY),
        ("/slow", StatusCode::GATEWAY_TIMEOUT),
    ] {
        let response = send(
            &client,
            Request::get(format!("http://{}{path}", proxy.address))
                .body(full(b""))
                .unwrap(),
        )
        .await;
        assert_eq!(response.status(), expected);
    }
    proxy.finish().await;
    upstream.abort();
}

#[tokio::test]
async fn response_body_streams_before_upstream_finishes_and_expires_at_deadline() {
    let upstream = listener().await;
    let routes = route(upstream.local_addr().unwrap(), "http1");
    let task = tokio::spawn(async move {
        let (mut socket, _) = upstream.accept().await.unwrap();
        read_head(&mut socket).await;
        socket
            .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 6\r\n\r\nabc")
            .await
            .unwrap();
        std::future::pending::<()>().await;
    });
    let proxy = Proxy::start("request_timeout_ms = 1000", &routes).await;
    let client = Client::builder(TokioExecutor::new()).build_http();
    let mut body = send(
        &client,
        Request::get(format!("http://{}/", proxy.address))
            .body(full(b""))
            .unwrap(),
    )
    .await
    .into_body();
    let first = timeout(Duration::from_millis(750), body.frame())
        .await
        .unwrap()
        .unwrap()
        .unwrap()
        .into_data()
        .unwrap();
    assert_eq!(first, &b"abc"[..]);
    let result = timeout(WAIT, body.frame()).await.unwrap();
    assert!(matches!(result, Some(Err(_))));
    proxy.finish().await;
    task.abort();
}

#[tokio::test]
async fn never_replays_a_post_that_the_upstream_consumed() {
    let upstream = listener().await;
    let routes = route(upstream.local_addr().unwrap(), "http1");
    let task = tokio::spawn(async move {
        let (mut socket, _) = upstream.accept().await.unwrap();
        let head = read_head(&mut socket).await;
        assert!(head.starts_with("POST / HTTP/1.1"));
        let mut bytes = [0; 4];
        socket.read_exact(&mut bytes).await.unwrap();
        assert_eq!(&bytes, b"once");
        drop(socket);
        assert!(
            timeout(Duration::from_millis(250), upstream.accept())
                .await
                .is_err()
        );
    });
    let proxy = Proxy::start("", &routes).await;
    let client = Client::builder(TokioExecutor::new()).build_http();
    let response = send(
        &client,
        Request::post(format!("http://{}/", proxy.address))
            .body(full(b"once"))
            .unwrap(),
    )
    .await;
    assert_eq!(response.status(), StatusCode::BAD_GATEWAY);
    timeout(WAIT, task).await.unwrap().unwrap();
    proxy.finish().await;
}

#[tokio::test]
async fn closes_an_idle_connection_before_http_protocol_detection() {
    let upstream = listener().await;
    let proxy = Proxy::start(
        "header_timeout_ms = 150",
        &route(upstream.local_addr().unwrap(), "http1"),
    )
    .await;
    let mut socket = TcpStream::connect(proxy.address).await.unwrap();
    let mut byte = [0];
    assert_eq!(
        timeout(WAIT, socket.read(&mut byte))
            .await
            .unwrap()
            .unwrap(),
        0
    );
    proxy.finish().await;
}

#[tokio::test]
async fn global_rate_limit_rejects_excess_without_touching_upstream() {
    let upstream = listener().await;
    let routes = route(upstream.local_addr().unwrap(), "http1");
    let requests = Arc::new(AtomicUsize::new(0));
    let count = requests.clone();
    let (_, upstream) = run_upstream(upstream, false, move |_| {
        count.fetch_add(1, Ordering::Relaxed);
        async { Response::new(full(b"ok")) }
    });
    let proxy = Proxy::start("[rate_limit]\nrequests_per_second = 1\nburst = 1", &routes).await;
    let client = Client::builder(TokioExecutor::new()).build_http();
    let get = || {
        Request::get(format!("http://{}/", proxy.address))
            .body(full(b""))
            .unwrap()
    };
    let first = send(&client, get()).await;
    assert_eq!(first.status(), StatusCode::OK);
    first.into_body().collect().await.unwrap();
    let throttled = send(&client, get()).await;
    assert_eq!(throttled.status(), StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(throttled.headers()["retry-after"], "1");
    assert_eq!(requests.load(Ordering::Relaxed), 1);
    proxy.finish().await;
    upstream.abort();
}

struct TestTls {
    _dir: tempfile::TempDir,
    cert: rustls::pki_types::CertificateDer<'static>,
    settings: String,
}

use tokio_rustls::rustls;

impl TestTls {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let cert = rcgen::generate_simple_self_signed(vec!["localhost".into()]).unwrap();
        let cert_path = dir.path().join("cert.pem");
        let key_path = dir.path().join("key.pem");
        std::fs::write(&cert_path, cert.cert.pem()).unwrap();
        std::fs::write(&key_path, cert.signing_key.serialize_pem()).unwrap();
        // TOML literal strings also preserve Windows path separators.
        let settings = format!(
            "[tls]\ncertificate_file = '{}'\nprivate_key_file = '{}'\nhandshake_timeout_ms = 500\nmax_handshakes = 1",
            cert_path.display(),
            key_path.display()
        );
        Self {
            _dir: dir,
            cert: cert.cert.der().clone(),
            settings,
        }
    }

    async fn connect(
        &self,
        address: SocketAddr,
        alpn: &[u8],
    ) -> tokio_rustls::client::TlsStream<TcpStream> {
        let mut roots = rustls::RootCertStore::empty();
        roots.add(self.cert.clone()).unwrap();
        let mut config = rustls::ClientConfig::builder()
            .with_root_certificates(roots)
            .with_no_client_auth();
        config.alpn_protocols.push(alpn.to_vec());
        let connector = tokio_rustls::TlsConnector::from(Arc::new(config));
        let socket = TcpStream::connect(address).await.unwrap();
        let stream = timeout(
            WAIT,
            connector.connect("localhost".try_into().unwrap(), socket),
        )
        .await
        .unwrap()
        .unwrap();
        assert_eq!(stream.get_ref().1.alpn_protocol(), Some(alpn));
        stream
    }
}

#[tokio::test]
async fn terminates_verified_tls_and_negotiates_http1_and_http2() {
    let tls = TestTls::new();
    let upstream = listener().await;
    let routes = route(upstream.local_addr().unwrap(), "http1");
    let (_, upstream) = run_upstream(upstream, false, |request| async move {
        assert_eq!(request.version(), Version::HTTP_11);
        Response::new(full(b"secure"))
    });
    let proxy = Proxy::start(&tls.settings, &routes).await;

    let stream = tls.connect(proxy.address, b"http/1.1").await;
    let (mut client, driver) = hyper::client::conn::http1::handshake(TokioIo::new(stream))
        .await
        .unwrap();
    let driver = tokio::spawn(driver);
    let request = Request::get("/")
        .header("host", "localhost")
        .body(full(b""))
        .unwrap();
    let response = timeout(WAIT, client.send_request(request))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        response.into_body().collect().await.unwrap().to_bytes(),
        &b"secure"[..]
    );

    let stream = tls.connect(proxy.address, b"h2").await;
    let (mut h2, h2_driver) =
        hyper::client::conn::http2::handshake(TokioExecutor::new(), TokioIo::new(stream))
            .await
            .unwrap();
    let h2_driver = tokio::spawn(h2_driver);
    let request = Request::get("https://localhost/")
        .version(Version::HTTP_2)
        .body(full(b""))
        .unwrap();
    let response = timeout(WAIT, h2.send_request(request))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(response.version(), Version::HTTP_2);
    assert_eq!(
        response.into_body().collect().await.unwrap().to_bytes(),
        &b"secure"[..]
    );

    drop(client);
    drop(h2);
    proxy.finish().await;
    driver.abort();
    h2_driver.abort();
    upstream.abort();
}

#[tokio::test]
async fn idle_tls_handshake_expires_and_releases_its_slot() {
    let tls = TestTls::new();
    let upstream = listener().await;
    let proxy = Proxy::start(
        &tls.settings,
        &route(upstream.local_addr().unwrap(), "http1"),
    )
    .await;
    let mut stalled = TcpStream::connect(proxy.address).await.unwrap();
    let mut byte = [0];
    assert_eq!(
        timeout(WAIT, stalled.read(&mut byte))
            .await
            .unwrap()
            .unwrap(),
        0
    );
    let _stream = tls.connect(proxy.address, b"http/1.1").await;
    proxy.finish().await;
}

#[tokio::test]
async fn round_robin_uses_every_upstream_even_on_one_keep_alive_connection() {
    let mut targets = Vec::new();
    let mut tasks = Vec::new();
    for label in [b"one", b"two", b"tri"] {
        let upstream = listener().await;
        targets.push(format!("'{}'", upstream.local_addr().unwrap()));
        let (_, task) = run_upstream(upstream, false, move |_| async move {
            Response::new(full(label))
        });
        tasks.push(task);
    }
    let routes = format!(
        "[[routes]]\npath_prefix = '/'\nupstreams = [{}]\n",
        targets.join(", ")
    );
    let proxy = Proxy::start("", &routes).await;
    let socket = TcpStream::connect(proxy.address).await.unwrap();
    let (mut client, driver) = hyper::client::conn::http1::handshake(TokioIo::new(socket))
        .await
        .unwrap();
    let driver = tokio::spawn(driver);
    for expected in [b"one", b"two", b"tri", b"one", b"two", b"tri"] {
        let request = Request::get("/")
            .header("host", "localhost")
            .body(full(b""))
            .unwrap();
        let response = timeout(WAIT, client.send_request(request))
            .await
            .unwrap()
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(
            response
                .into_body()
                .collect()
                .await
                .unwrap()
                .to_bytes()
                .as_ref(),
            expected
        );
    }
    drop(client);
    proxy.finish().await;
    driver.abort();
    for task in tasks {
        task.abort();
    }
}
