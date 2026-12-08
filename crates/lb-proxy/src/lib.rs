mod admin_listener;
mod body;
mod connector;
mod headers;
mod security;
#[cfg(test)]
mod telemetry_tests;

use std::{convert::Infallible, future::Future, io, net::SocketAddr, path::PathBuf, sync::Arc};

use body::{ProxyBody, bounded, full};
use connector::ObservedConnector;
use http::{
    HeaderValue, Method, Request, Response, StatusCode, Uri, Version, header,
    uri::{Authority, PathAndQuery},
};
use http_body_util::BodyExt;
use hyper::{
    body::Incoming,
    service::service_fn,
    upgrade::{self, OnUpgrade},
};
use hyper_util::{
    client::legacy::{Client, connect::HttpConnector},
    rt::{TokioExecutor, TokioIo, TokioTimer},
    server::conn::auto,
};
use lb_admin::Management;
use lb_config::HttpConfig;
use lb_metrics::{Metrics, TransferPart};
use lb_routing::Protocol;
use lb_security::SecurityError;
use security::Security;
use thiserror::Error;
use tokio::{
    io::{AsyncRead, AsyncWrite, copy_bidirectional},
    net::{TcpListener, TcpStream},
    sync::{Notify, OwnedSemaphorePermit, Semaphore, mpsc, watch},
    task::JoinSet,
    time::{Instant, timeout, timeout_at},
};

#[derive(Debug, Error)]
pub enum HttpServerError {
    #[error("cannot bind HTTP listener at {address}: {source}")]
    Bind {
        address: SocketAddr,
        source: io::Error,
    },
    #[error("HTTP accept failed: {0}")]
    Accept(#[source] io::Error),
    #[error(transparent)]
    Security(#[from] SecurityError),
    #[error("management listener only accepts loopback addresses")]
    AdminNonLoopback,
    #[error("admin requires TLS when HTTP listens on a non-loopback address")]
    AdminPlaintext,
}

pub struct HttpServer {
    listener: TcpListener,
    admin_listener: Option<TcpListener>,
    state: Arc<Proxy>,
}

struct Proxy {
    config: Arc<HttpConfig>,
    security: Security,
    management: Management,
    admin: Option<lb_admin::App>,
    metrics: Arc<Metrics>,
    http1: Client<ObservedConnector, ProxyBody>,
    http2: Client<ObservedConnector, ProxyBody>,
    requests: Arc<Semaphore>,
}

impl HttpServer {
    pub fn validate_security(config: &HttpConfig) -> Result<(), HttpServerError> {
        Self::load_security(config)?;
        Ok(())
    }

    fn load_security(config: &HttpConfig) -> Result<Security, HttpServerError> {
        if config
            .admin
            .as_ref()
            .and_then(|admin| admin.listen)
            .is_some_and(|address| !address.ip().to_canonical().is_loopback())
        {
            return Err(HttpServerError::AdminNonLoopback);
        }
        if config
            .admin
            .as_ref()
            .is_some_and(|admin| admin.listen.is_none())
            && config.tls.is_none()
            && !config.listen.ip().to_canonical().is_loopback()
        {
            return Err(HttpServerError::AdminPlaintext);
        }
        Ok(Security::load(config)?)
    }

    pub async fn bind(config: HttpConfig) -> Result<Self, HttpServerError> {
        Self::bind_with_reload(config, None).await
    }

    pub async fn bind_with_reload(
        config: HttpConfig,
        source: Option<PathBuf>,
    ) -> Result<Self, HttpServerError> {
        let mut security = Self::load_security(&config)?;
        let config = Arc::new(config);
        let metrics = Arc::new(Metrics::default());
        let management = Management::new(config.clone(), source, metrics.clone());
        let admin_address = config.admin.as_ref().and_then(|admin| admin.listen);
        let admin = security.admin.take().map(|auth| {
            if admin_address.is_some() {
                management.router(auth)
            } else {
                Management::health_router(auth)
            }
        });
        let admin_listener = if let Some(address) = admin_address {
            Some(
                TcpListener::bind(address)
                    .await
                    .map_err(|source| HttpServerError::Bind { address, source })?,
            )
        } else {
            None
        };
        let listener =
            TcpListener::bind(config.listen)
                .await
                .map_err(|source| HttpServerError::Bind {
                    address: config.listen,
                    source,
                })?;
        let mut connector = HttpConnector::new();
        connector.set_connect_timeout(Some(config.connect_timeout));
        let client = |h2| {
            Client::builder(TokioExecutor::new())
                .pool_timer(TokioTimer::new())
                .pool_idle_timeout(config.idle_timeout)
                .pool_max_idle_per_host(8)
                .retry_canceled_requests(false)
                .http2_max_header_list_size(16 * 1024)
                .http2_max_send_buf_size(64 * 1024)
                .http2_only(h2)
                .build(ObservedConnector {
                    inner: connector.clone(),
                    metrics: metrics.clone(),
                })
        };
        let requests = Arc::new(Semaphore::new(config.max_in_flight));
        Ok(Self {
            listener,
            admin_listener,
            state: Arc::new(Proxy {
                http1: client(false),
                http2: client(true),
                requests,
                config,
                security,
                management,
                admin,
                metrics,
            }),
        })
    }

    pub fn local_addr(&self) -> io::Result<SocketAddr> {
        self.listener.local_addr()
    }

    pub fn admin_addr(&self) -> io::Result<Option<SocketAddr>> {
        self.admin_listener
            .as_ref()
            .map(TcpListener::local_addr)
            .transpose()
    }

    pub async fn serve(self, shutdown: impl Future<Output = ()>) -> Result<(), HttpServerError> {
        let (stop, signal) = watch::channel(false);
        let mut connections = JoinSet::new();
        let mut management = JoinSet::new();
        tokio::pin!(shutdown);
        let result = loop {
            tokio::select! {
                biased;
                () = &mut shutdown => break Ok(()),
                Some(done) = connections.join_next(), if !connections.is_empty() => {
                    if let Err(error) = done {
                        tracing::error!(%error, "HTTP connection task failed");
                    }
                }
                Some(done) = management.join_next(), if !management.is_empty() => {
                    if let Err(error) = done {
                        tracing::error!(%error, "management connection task failed");
                    }
                }
                next = admin_listener::accept(self.admin_listener.as_ref()), if management.len() < 32 => {
                    let socket = match next {
                        Ok(socket) => socket,
                        Err(error) => break Err(HttpServerError::Accept(error)),
                    };
                    if let Some(app) = &self.state.admin {
                        management.spawn(admin_listener::serve(socket, app.clone()));
                    }
                }
                next = self.listener.accept(), if connections.len() < self.state.config.max_connections => {
                    match next {
                        Ok((socket, peer)) => { connections.spawn(serve_connection(socket, peer, self.state.clone(), signal.clone())); }
                        Err(error) if matches!(error.kind(), io::ErrorKind::Interrupted | io::ErrorKind::ConnectionAborted | io::ErrorKind::ConnectionReset) => {
                            tracing::debug!(%error, "transient HTTP accept error");
                        }
                        Err(error) => break Err(HttpServerError::Accept(error)),
                    }
                }
            }
        };
        drop(self.listener);
        drop(self.admin_listener);
        stop.send_replace(true);
        if timeout(self.state.config.drain_timeout, async {
            while connections.join_next().await.is_some() {}
            while management.join_next().await.is_some() {}
        })
        .await
        .is_err()
        {
            connections.shutdown().await;
            management.shutdown().await;
        }
        result
    }
}

async fn serve_connection(
    socket: TcpStream,
    peer: SocketAddr,
    proxy: Arc<Proxy>,
    mut stop: watch::Receiver<bool>,
) {
    let metrics = proxy.metrics.clone();
    let _connection = metrics.connection();
    let Some(tls) = &proxy.security.tls else {
        serve_http(socket, peer, proxy, stop, None).await;
        return;
    };

    let Ok(slot) = tls.handshakes.try_acquire() else {
        tracing::debug!(%peer, "TLS handshake limit reached");
        return;
    };
    let accepted = tokio::select! {
        biased;
        () = async { let _ = stop.wait_for(|stopping| *stopping).await; } => return,
        result = timeout(tls.timeout, tls.acceptor.accept(socket)) => result,
    };
    drop(slot);
    match accepted {
        Ok(Ok(stream)) => {
            let h2 = stream.get_ref().1.alpn_protocol() == Some(b"h2");
            serve_http(stream, peer, proxy, stop, Some(h2)).await;
        }
        Ok(Err(error)) => tracing::debug!(%peer, %error, "TLS handshake failed"),
        Err(_) => tracing::debug!(%peer, "TLS handshake timed out"),
    }
}

async fn serve_http<T>(
    socket: T,
    peer: SocketAddr,
    proxy: Arc<Proxy>,
    mut stop: watch::Receiver<bool>,
    negotiated_h2: Option<bool>,
) where
    T: AsyncRead + AsyncWrite + Unpin + Send + 'static,
{
    let (send_tunnel, mut tunnel) = mpsc::channel(1);
    let mut builder = auto::Builder::new(TokioExecutor::new());
    builder
        .http1()
        .timer(TokioTimer::new())
        .header_read_timeout(proxy.config.header_timeout)
        .max_headers(64)
        .max_buf_size(32 * 1024);
    builder
        .http2()
        .timer(TokioTimer::new())
        .max_concurrent_streams(32)
        .max_header_list_size(16 * 1024)
        .max_send_buf_size(64 * 1024);
    let tunnel_timeout = proxy.config.tunnel_timeout;
    let first_request = Arc::new(Notify::new());
    let startup = timeout(
        proxy.config.header_timeout,
        first_request.clone().notified_owned(),
    );
    tokio::pin!(startup);
    let service = service_fn(move |request: Request<Incoming>| {
        first_request.notify_one();
        let proxy = proxy.clone();
        let send_tunnel = send_tunnel.clone();
        async move {
            let response =
                if negotiated_h2.is_some_and(|h2| h2 != (request.version() == Version::HTTP_2)) {
                    message(
                        StatusCode::BAD_REQUEST,
                        "protocol differs from TLS negotiation",
                    )
                } else {
                    proxy.forward(request, &send_tunnel).await
                };
            Ok::<_, Infallible>(response)
        }
    });
    let connection = builder.serve_connection_with_upgrades(TokioIo::new(socket), service);
    tokio::pin!(connection);
    let result = tokio::select! {
        result = &mut connection => result,
        Err(_) = &mut startup => return,
        () = async { let _ = stop.wait_for(|stopping| *stopping).await; } => {
            connection.as_mut().graceful_shutdown();
            connection.await
        }
    };
    if let Err(error) = result {
        tracing::debug!(%peer, %error, "HTTP connection ended with error");
    }
    if let Ok(tunnel) = tunnel.try_recv() {
        let mut observer = tunnel.transfer.sibling();
        let result = timeout(tunnel_timeout, tunnel.copy()).await;
        match &result {
            Err(_) => observer.timed_out(),
            Ok(Err(_)) => observer.failed(),
            Ok(Ok(_)) => observer.complete(),
        }
        tracing::debug!(%peer, ?result, "WebSocket tunnel ended");
    }
}

struct Tunnel {
    client: OnUpgrade,
    upstream: OnUpgrade,
    _permit: Arc<OwnedSemaphorePermit>,
    transfer: TransferPart,
}

impl Tunnel {
    async fn copy(mut self) -> Result<(u64, u64), body::BoxError> {
        let result = async {
            let (client, upstream) = tokio::try_join!(self.client, self.upstream)?;
            Ok(copy_bidirectional(&mut TokioIo::new(client), &mut TokioIo::new(upstream)).await?)
        }
        .await;
        if result.is_ok() {
            self.transfer.complete();
        } else {
            self.transfer.failed();
        }
        result
    }
}

impl Proxy {
    async fn forward(
        &self,
        request: Request<Incoming>,
        tunnel: &mpsc::Sender<Tunnel>,
    ) -> Response<ProxyBody> {
        let path = request.uri().path();
        let admin = path == "/_rustbalancer" || path.starts_with("/_rustbalancer/");
        let _active = (!admin).then(|| self.metrics.request());
        let started = std::time::Instant::now();
        let response = self.forward_request(request, tunnel, admin).await;
        if !admin {
            self.metrics.observe_headers(started.elapsed());
            self.metrics.response(response.status().as_u16());
        }
        response
    }

    async fn forward_request(
        &self,
        mut request: Request<Incoming>,
        tunnel: &mpsc::Sender<Tunnel>,
        admin: bool,
    ) -> Response<ProxyBody> {
        if request.method() == Method::CONNECT
            || (!request.uri().path().starts_with('/'))
            || (request.version() != Version::HTTP_2 && request.uri().authority().is_some())
        {
            return message(StatusCode::BAD_REQUEST, "unsupported request target");
        }
        let authority = match request_authority(&request) {
            Some(authority) => authority,
            None => return message(StatusCode::BAD_REQUEST, "missing or conflicting authority"),
        };
        if self
            .security
            .rate_limit
            .as_ref()
            .is_some_and(|limit| !limit.admit())
        {
            if !admin {
                self.metrics.rate_limited();
            }
            let mut response = message(StatusCode::TOO_MANY_REQUESTS, "request rate exceeded");
            response
                .headers_mut()
                .insert(header::RETRY_AFTER, HeaderValue::from_static("1"));
            return response;
        }
        if admin {
            let legacy = self
                .config
                .admin
                .as_ref()
                .is_some_and(|admin| admin.listen.is_none());
            let Some(router) = self.admin.as_ref().filter(|_| legacy) else {
                return message(StatusCode::NOT_FOUND, "no matching route");
            };
            return lb_admin::dispatch(router, request)
                .await
                .map(|body| body.map_err(Into::into).boxed_unsync());
        }
        let live = self.management.routing();
        let route = match live
            .config
            .router
            .resolve(authority.host(), request.uri().path())
        {
            Some(route) => route,
            None => return message(StatusCode::NOT_FOUND, "no matching route"),
        };
        let h2 = route.protocol == Protocol::H2c;
        let upgrade = request.headers().contains_key(header::UPGRADE);
        if upgrade
            && (request.method() != Method::GET
                || request.version() != Version::HTTP_11
                || h2
                || !headers::websocket(request.headers()))
        {
            return message(StatusCode::BAD_REQUEST, "unsupported upgrade");
        }
        let permit = match self.requests.clone().try_acquire_owned() {
            Ok(permit) => Arc::new(permit),
            Err(_) => {
                self.metrics.capacity_rejected();
                return message(StatusCode::SERVICE_UNAVAILABLE, "proxy overloaded");
            }
        };
        let path = request
            .uri()
            .path_and_query()
            .cloned()
            .unwrap_or_else(|| PathAndQuery::from_static("/"));
        let destination = route.select_upstream();
        let backend = live.backend(route.protocol, destination);
        let transfer = self.metrics.transfer(backend);
        let mut header_part = transfer.part(false);
        let uri = match Uri::builder()
            .scheme("http")
            .authority(destination.clone())
            .path_and_query(path)
            .build()
        {
            Ok(uri) => uri,
            Err(_) => return message(StatusCode::BAD_REQUEST, "invalid upstream request URI"),
        };
        let client_upgrade = upgrade.then(|| upgrade::on(&mut request));
        let end = Instant::now() + self.config.request_timeout;
        let (mut parts, incoming) = request.into_parts();
        parts.uri = uri;
        parts.version = if h2 {
            Version::HTTP_2
        } else {
            Version::HTTP_11
        };
        parts.extensions.clear();
        headers::sanitize(&mut parts.headers, upgrade, h2);
        // Keep the original authority for HTTP/1 upstream virtual hosts.
        let host = match HeaderValue::from_str(authority.as_str()) {
            Ok(host) => host,
            Err(_) => return message(StatusCode::BAD_REQUEST, "invalid authority"),
        };
        if h2 {
            parts.headers.remove(header::HOST);
        } else {
            parts.headers.insert(header::HOST, host);
        }
        for name in [
            "forwarded",
            "x-forwarded-for",
            "x-forwarded-host",
            "x-forwarded-proto",
            "x-forwarded-port",
            "x-real-ip",
        ] {
            parts.headers.remove(name);
        }
        let outbound =
            Request::from_parts(parts, bounded(incoming, end, permit.clone(), &transfer));
        let client = if h2 { &self.http2 } else { &self.http1 };
        let started = std::time::Instant::now();
        let upstream_result = timeout_at(end, client.request(outbound)).await;
        transfer.backend_headers(started.elapsed());
        let mut response = match upstream_result {
            Ok(Ok(response)) => {
                header_part.complete();
                response
            }
            Ok(Err(error)) => {
                transfer.failed();
                tracing::debug!(%error, upstream = %destination, "HTTP upstream error");
                return message(StatusCode::BAD_GATEWAY, "upstream unavailable");
            }
            Err(_) => {
                transfer.timed_out();
                return message(StatusCode::GATEWAY_TIMEOUT, "upstream response timed out");
            }
        };
        let switching = response.status() == StatusCode::SWITCHING_PROTOCOLS;
        if switching {
            let Some(client) = client_upgrade.filter(|_| headers::websocket(response.headers()))
            else {
                transfer.failed();
                return message(StatusCode::BAD_GATEWAY, "unexpected upstream upgrade");
            };
            let upstream = upgrade::on(&mut response);
            if tunnel
                .try_send(Tunnel {
                    client,
                    upstream,
                    _permit: permit.clone(),
                    transfer: transfer.part(false),
                })
                .is_err()
            {
                self.metrics.capacity_rejected();
                transfer.failed();
                return message(StatusCode::SERVICE_UNAVAILABLE, "upgrade unavailable");
            }
        }
        let (mut parts, incoming) = response.into_parts();
        parts.extensions.clear();
        headers::sanitize(&mut parts.headers, switching, false);
        Response::from_parts(parts, bounded(incoming, end, permit, &transfer))
    }
}

fn request_authority(request: &Request<Incoming>) -> Option<Authority> {
    let mut hosts = request.headers().get_all(header::HOST).iter();
    let header = hosts
        .next()
        .map(|value| value.to_str().ok()?.parse::<Authority>().ok());
    if hosts.next().is_some() || header.as_ref().is_some_and(Option::is_none) {
        return None;
    }
    let header = header.flatten();
    let uri = request.uri().authority();
    if let (Some(uri), Some(header)) = (uri, &header)
        && !uri.as_str().eq_ignore_ascii_case(header.as_str())
    {
        return None;
    }
    uri.cloned()
        .or(header)
        .filter(|authority| !authority.as_str().contains('@'))
}

fn message(status: StatusCode, body: &'static str) -> Response<ProxyBody> {
    let mut response = Response::new(full(body));
    *response.status_mut() = status;
    response.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("text/plain; charset=utf-8"),
    );
    response
}
