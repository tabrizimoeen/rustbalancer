use super::*;
use std::time::Duration;
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    sync::oneshot,
};

const WAIT: Duration = Duration::from_secs(3);

#[tokio::test]
async fn tunnel_is_active_after_headers_and_preserves_half_close() {
    for expire in [false, true] {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let (address, state, stop, task) = proxy(
            listener.local_addr().unwrap(),
            if expire { 100 } else { 2000 },
        )
        .await;
        let upstream = tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.unwrap();
            headers(&mut socket).await;
            socket.write_all(b"HTTP/1.1 101 Switching Protocols\r\nConnection: Upgrade\r\nUpgrade: websocket\r\nSec-WebSocket-Accept: s3pPLMBiTxaQ9kYGzzhZRbK+xOo=\r\n\r\n").await.unwrap();
            let mut bytes = Vec::new();
            socket.read_to_end(&mut bytes).await.unwrap();
            if !expire {
                assert_eq!(bytes, b"client");
                socket.write_all(b"after-half-close").await.unwrap();
                socket.shutdown().await.unwrap();
            }
        });
        let mut client = TcpStream::connect(address).await.unwrap();
        client.write_all(b"GET / HTTP/1.1\r\nHost: local\r\nConnection: Upgrade\r\nUpgrade: websocket\r\nSec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\nSec-WebSocket-Version: 13\r\n\r\n").await.unwrap();
        headers(&mut client).await;
        assert_eq!(state.metrics.snapshot().transfer.transfers_active, 1);
        if !expire {
            client.write_all(b"client").await.unwrap();
            client.shutdown().await.unwrap();
        }
        let mut response = Vec::new();
        timeout(WAIT, client.read_to_end(&mut response))
            .await
            .unwrap()
            .unwrap();
        if !expire {
            assert_eq!(response, b"after-half-close");
        }
        settled(&state.metrics, |s| s.transfer.transfers_active == 0).await;
        let sample = state.metrics.snapshot();
        assert_eq!(sample.transfer.transfers_timed_out, u64::from(expire));
        assert_eq!(sample.transfer.transfers_completed, u64::from(!expire));
        assert_eq!(sample.transfer.transfers_canceled, 0);
        upstream.await.unwrap();
        stop.send(()).unwrap();
        task.await.unwrap();
    }
}

#[tokio::test]
async fn http2_transfer_observes_completion_after_grpc_trailers() {
    use bytes::Bytes;
    use http_body::{Body, Frame};
    use http_body_util::Full;
    use std::{
        collections::VecDeque,
        pin::Pin,
        task::{Context, Poll},
    };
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
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let upstream_address = listener.local_addr().unwrap();
    let upstream = tokio::spawn(async move {
        let (socket, _) = listener.accept().await.unwrap();
        hyper::server::conn::http2::Builder::new(TokioExecutor::new())
            .serve_connection(
                TokioIo::new(socket),
                service_fn(|request: Request<Incoming>| async move {
                    request.into_body().collect().await.unwrap();
                    let mut trailers = http::HeaderMap::new();
                    trailers.insert("grpc-status", HeaderValue::from_static("0"));
                    Ok::<_, Infallible>(Response::new(Frames(VecDeque::from([
                        Frame::data(Bytes::from_static(b"abc")),
                        Frame::trailers(trailers),
                    ]))))
                }),
            )
            .await
            .unwrap();
    });
    let config = HttpConfig::parse(&format!("[http]\nlisten='127.0.0.1:0'\n[[routes]]\npath_prefix='/'\nprotocol='h2c'\nupstream='{upstream_address}'\n")).unwrap();
    let server = HttpServer::bind(config).await.unwrap();
    let address = server.local_addr().unwrap();
    let state = server.state.clone();
    let (stop, signal) = oneshot::channel();
    let task = tokio::spawn(server.serve(async {
        let _ = signal.await;
    }));
    let client = Client::builder(TokioExecutor::new())
        .http2_only(true)
        .build_http();
    let request = Request::post(format!("http://{address}/"))
        .version(Version::HTTP_2)
        .header("te", "trailers")
        .body(Full::new(Bytes::from_static(b"upload")))
        .unwrap();
    let response = timeout(WAIT, client.request(request))
        .await
        .unwrap()
        .unwrap();
    let body = response.into_body().collect().await.unwrap();
    assert_eq!(body.trailers().unwrap()["grpc-status"], "0");
    assert_eq!(body.to_bytes(), b"abc".as_slice());
    settled(&state.metrics, |s| s.transfer.transfer_seconds.count == 1).await;
    let sample = state.metrics.snapshot();
    assert_eq!(sample.transfer.transfers_active, 0);
    assert_eq!(sample.transfer.transfers_completed, 1);
    assert_eq!(sample.transfer.dial_seconds.count, 1);
    stop.send(()).unwrap();
    timeout(WAIT, task).await.unwrap().unwrap().unwrap();
    upstream.abort();
}

async fn request(address: SocketAddr) -> TcpStream {
    let mut socket = TcpStream::connect(address).await.unwrap();
    socket
        .write_all(b"GET / HTTP/1.1\r\nHost: local\r\nConnection: close\r\n\r\n")
        .await
        .unwrap();
    socket
}

async fn headers(socket: &mut TcpStream) {
    let mut raw = Vec::new();
    timeout(WAIT, async {
        while !raw.ends_with(b"\r\n\r\n") {
            raw.push(socket.read_u8().await.unwrap());
        }
    })
    .await
    .unwrap();
}

async fn settled(metrics: &Metrics, expected: impl Fn(&lb_metrics::Snapshot) -> bool) {
    timeout(WAIT, async {
        loop {
            if expected(&metrics.snapshot()) {
                break;
            }
            tokio::time::sleep(Duration::from_millis(1)).await;
        }
    })
    .await
    .unwrap();
}

async fn proxy(
    upstream: SocketAddr,
    deadline_ms: u64,
) -> (
    SocketAddr,
    Arc<Proxy>,
    oneshot::Sender<()>,
    tokio::task::JoinHandle<()>,
) {
    let config = HttpConfig::parse(&format!("[http]\nlisten='127.0.0.1:0'\nmax_in_flight=1\nrequest_timeout_ms={deadline_ms}\ntunnel_timeout_ms={deadline_ms}\n[[routes]]\npath_prefix='/'\nupstream='{upstream}'\n")).unwrap();
    let server = HttpServer::bind(config).await.unwrap();
    let address = server.local_addr().unwrap();
    let state = server.state.clone();
    let (stop, signal) = oneshot::channel();
    let task = tokio::spawn(async move {
        server
            .serve(async {
                let _ = signal.await;
            })
            .await
            .unwrap();
    });
    (address, state, stop, task)
}

#[tokio::test]
async fn completed_and_truncated_streams_are_distinct() {
    for (wire, success) in [
        (
            b"HTTP/1.1 200 OK\r\nContent-Length: 3\r\n\r\nabc".as_slice(),
            true,
        ),
        (
            b"HTTP/1.1 200 OK\r\nContent-Length: 9\r\n\r\nabc".as_slice(),
            false,
        ),
    ] {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let upstream_address = listener.local_addr().unwrap();
        let (address, state, stop, task) = proxy(upstream_address, 1000).await;
        let upstream = tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.unwrap();
            headers(&mut socket).await;
            socket.write_all(wire).await.unwrap();
        });
        let mut client = request(address).await;
        let _ = timeout(WAIT, client.read_to_end(&mut Vec::new()))
            .await
            .unwrap();
        settled(&state.metrics, |s| s.transfer.transfer_seconds.count == 1).await;
        let sample = state.metrics.snapshot();
        assert_eq!(sample.transfer.transfers_active, 0);
        assert_eq!(sample.transfer.transfers_completed, u64::from(success));
        assert_eq!(sample.transfer.transfers_failed, u64::from(!success));
        assert_eq!(sample.transfer.header_seconds.count, 1);
        assert_eq!(sample.transfer.dial_seconds.count, 1);
        let routing = state.management.routing();
        let backend = routing
            .backend(
                Protocol::Http1,
                &upstream_address.to_string().parse().unwrap(),
            )
            .unwrap()
            .snapshot();
        assert_eq!(backend.transfer.transfer_seconds.count, 1);
        assert_eq!(backend.transfer.header_seconds.count, 1);
        upstream.await.unwrap();
        stop.send(()).unwrap();
        task.await.unwrap();
    }
}

#[tokio::test]
async fn cancellation_deadline_and_admission_release_live_gauges() {
    for expire in [false, true] {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let (address, state, stop, task) = proxy(
            listener.local_addr().unwrap(),
            if expire { 300 } else { 2000 },
        )
        .await;
        let (release, wait) = oneshot::channel();
        let upstream = tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.unwrap();
            headers(&mut socket).await;
            socket
                .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 100\r\n\r\nabc")
                .await
                .unwrap();
            let _ = wait.await;
        });
        let mut first = request(address).await;
        headers(&mut first).await;
        settled(&state.metrics, |s| {
            s.awaiting_headers == 0 && s.transfer.transfers_active == 1
        })
        .await;
        let mut second = request(address).await;
        let mut rejected = Vec::new();
        timeout(WAIT, second.read_to_end(&mut rejected))
            .await
            .unwrap()
            .unwrap();
        assert!(rejected.starts_with(b"HTTP/1.1 503"));
        assert_eq!(state.metrics.snapshot().transfer.capacity_rejected, 1);
        if expire {
            let _ = timeout(WAIT, first.read_to_end(&mut Vec::new()))
                .await
                .unwrap();
        }
        drop(first);
        settled(&state.metrics, |s| s.transfer.transfers_active == 0).await;
        let sample = state.metrics.snapshot();
        assert_eq!(sample.transfer.transfers_timed_out, u64::from(expire));
        assert_eq!(sample.transfer.transfers_canceled, u64::from(!expire));
        assert_eq!(sample.transfer.transfers_completed, 0);
        assert_eq!(sample.transfer.transfer_seconds.count, 1);
        assert_eq!(state.requests.available_permits(), 1);
        let _ = release.send(());
        upstream.await.unwrap();
        stop.send(()).unwrap();
        task.await.unwrap();
    }
}

#[tokio::test]
async fn cancel_before_headers_and_header_timeout_are_not_successes() {
    for expire in [false, true] {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let (address, state, stop, task) = proxy(
            listener.local_addr().unwrap(),
            if expire { 100 } else { 2000 },
        )
        .await;
        let (seen, arrived) = oneshot::channel();
        let (release, wait) = oneshot::channel();
        let upstream = tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.unwrap();
            headers(&mut socket).await;
            let _ = seen.send(());
            let _ = wait.await;
        });
        let mut client = request(address).await;
        timeout(WAIT, arrived).await.unwrap().unwrap();
        if expire {
            let mut response = Vec::new();
            timeout(WAIT, client.read_to_end(&mut response))
                .await
                .unwrap()
                .unwrap();
            assert!(response.starts_with(b"HTTP/1.1 504"));
        }
        drop(client);
        settled(&state.metrics, |s| s.transfer.transfers_active == 0).await;
        let sample = state.metrics.snapshot();
        assert_eq!(sample.awaiting_headers, 0);
        assert_eq!(sample.transfer.transfers_completed, 0);
        assert_eq!(sample.transfer.transfers_timed_out, u64::from(expire));
        assert_eq!(sample.transfer.transfers_canceled, u64::from(!expire));
        let _ = release.send(());
        upstream.await.unwrap();
        stop.send(()).unwrap();
        task.await.unwrap();
    }
}
