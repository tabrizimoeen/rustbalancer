use std::{path::PathBuf, sync::Arc, time::Instant};

use arc_swap::ArcSwap;
use axum::{
    Json, Router,
    body::Body,
    extract::{Request, State},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use http::{HeaderMap, HeaderValue, StatusCode, header};
use lb_config::HttpConfig;
use lb_metrics::{Metrics, Snapshot};
use lb_routing::Protocol;
use lb_security::{ADMIN_HEALTH_PATH, AdminAuth};
use serde::Serialize;
use tokio::sync::Semaphore;
use tower::ServiceExt;

pub type App = Router;

struct RoutingSnapshot {
    generation: u64,
    config: Arc<HttpConfig>,
}

#[derive(Clone)]
pub struct Management {
    inner: Arc<Shared>,
}

struct Shared {
    routing: ArcSwap<RoutingSnapshot>,
    source: Option<PathBuf>,
    reload_slot: Arc<Semaphore>,
    started: Instant,
    metrics: Arc<Metrics>,
}

impl Management {
    pub fn new(config: Arc<HttpConfig>, source: Option<PathBuf>, metrics: Arc<Metrics>) -> Self {
        Self {
            inner: Arc::new(Shared {
                routing: ArcSwap::from_pointee(RoutingSnapshot {
                    generation: 1,
                    config,
                }),
                source,
                reload_slot: Arc::new(Semaphore::new(1)),
                started: Instant::now(),
                metrics,
            }),
        }
    }

    pub fn config(&self) -> Arc<HttpConfig> {
        Arc::clone(&self.inner.routing.load().config)
    }

    pub fn health_router(auth: AdminAuth) -> Router {
        Router::new()
            .route(ADMIN_HEALTH_PATH, get(|| async { "ok" }))
            .layer(middleware::from_fn_with_state(Arc::new(auth), authenticate))
            .layer(middleware::from_fn(harden))
    }

    pub fn router(&self, auth: AdminAuth) -> Router {
        Router::new()
            .route("/_rustbalancer", get(redirect))
            .route("/_rustbalancer/", get(dashboard))
            .route("/_rustbalancer/dashboard.css", get(styles))
            .route("/_rustbalancer/dashboard.js", get(script))
            .route(ADMIN_HEALTH_PATH, get(|| async { "ok" }))
            .route("/_rustbalancer/api/status", get(status))
            .route("/_rustbalancer/api/routes", get(routes))
            .route("/_rustbalancer/api/reload", post(reload))
            .route("/_rustbalancer/metrics", get(metrics))
            .with_state(self.clone())
            .layer(middleware::from_fn_with_state(Arc::new(auth), authenticate))
            .layer(middleware::from_fn(harden))
    }
}

pub async fn dispatch<B>(router: &Router, request: http::Request<B>) -> Response {
    // Management handlers inspect headers and method; they never accept a payload.
    let (parts, _) = request.into_parts();
    match router
        .clone()
        .oneshot(http::Request::from_parts(parts, Body::empty()))
        .await
    {
        Ok(response) => response,
        Err(never) => match never {},
    }
}

async fn authenticate(
    State(auth): State<Arc<AdminAuth>>,
    request: Request,
    next: Next,
) -> Response {
    let path = request.uri().path();
    if path == "/_rustbalancer" && request.method() == http::Method::GET {
        // Set the browser's Basic credential scope to the management namespace.
        return redirect().await;
    }
    let browser = matches!(
        path,
        "/_rustbalancer/"
            | "/_rustbalancer/dashboard.css"
            | "/_rustbalancer/dashboard.js"
            | "/_rustbalancer/api/status"
            | "/_rustbalancer/api/routes"
            | "/_rustbalancer/api/reload"
    );
    if if browser {
        auth.permits_browser(request.headers())
    } else {
        auth.permits(request.headers())
    } {
        return next.run(request).await;
    }

    let mut response = (StatusCode::UNAUTHORIZED, "authentication required").into_response();
    if browser {
        response.headers_mut().append(
            header::WWW_AUTHENTICATE,
            HeaderValue::from_static("Basic realm=\"RustBalancer\""),
        );
    }
    response
        .headers_mut()
        .append(header::WWW_AUTHENTICATE, HeaderValue::from_static("Bearer"));
    response
}

async fn harden(request: Request, next: Next) -> Response {
    let mut response = next.run(request).await;
    let headers = response.headers_mut();
    for (name, value) in [
        (header::CACHE_CONTROL, "no-store"),
        (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
        (header::REFERRER_POLICY, "no-referrer"),
        (
            header::CONTENT_SECURITY_POLICY,
            "default-src 'none'; style-src 'self'; script-src 'self'; connect-src 'self'; frame-ancestors 'none'; base-uri 'none'; form-action 'none'",
        ),
    ] {
        headers.insert(name, HeaderValue::from_static(value));
    }
    response
}

async fn redirect() -> Response {
    (
        StatusCode::TEMPORARY_REDIRECT,
        [(header::LOCATION, "/_rustbalancer/")],
    )
        .into_response()
}

fn asset(content_type: &'static str, content: &'static str) -> Response {
    ([(header::CONTENT_TYPE, content_type)], content).into_response()
}

async fn dashboard() -> Response {
    asset(
        "text/html; charset=utf-8",
        include_str!("../../../dashboard/index.html"),
    )
}

async fn styles() -> Response {
    asset(
        "text/css; charset=utf-8",
        include_str!("../../../dashboard/dashboard.css"),
    )
}

async fn script() -> Response {
    asset(
        "text/javascript; charset=utf-8",
        include_str!("../../../dashboard/dashboard.js"),
    )
}

#[derive(Serialize)]
struct Status {
    generation: u64,
    uptime_seconds: u64,
    route_count: usize,
    tls: bool,
    reload_enabled: bool,
    metrics: Snapshot,
}

async fn status(State(state): State<Management>) -> Json<Status> {
    let snapshot = state.inner.routing.load();
    Json(Status {
        generation: snapshot.generation,
        uptime_seconds: state.inner.started.elapsed().as_secs(),
        route_count: snapshot.config.router.route_count(),
        tls: snapshot.config.tls.is_some(),
        reload_enabled: state.inner.source.is_some(),
        metrics: state.inner.metrics.snapshot(),
    })
}

#[derive(Serialize)]
struct RouteView<'a> {
    host: Option<&'a str>,
    path_prefix: &'a str,
    upstream: &'a str,
    upstreams: Vec<&'a str>,
    protocol: &'static str,
}

async fn routes(State(state): State<Management>) -> Response {
    let snapshot = state.inner.routing.load();
    let views: Vec<_> = snapshot
        .config
        .router
        .routes()
        .iter()
        .map(|route| RouteView {
            host: route.host(),
            path_prefix: route.path_prefix(),
            upstream: route.upstreams()[0].as_str(),
            upstreams: route
                .upstreams()
                .iter()
                .map(http::uri::Authority::as_str)
                .collect(),
            protocol: match route.protocol {
                Protocol::Http1 => "http1",
                Protocol::H2c => "h2c",
            },
        })
        .collect();
    Json(views).into_response()
}

async fn metrics(State(state): State<Management>) -> Response {
    (
        [(
            header::CONTENT_TYPE,
            "text/plain; version=0.0.4; charset=utf-8",
        )],
        state.inner.metrics.snapshot().prometheus(),
    )
        .into_response()
}

#[derive(Serialize)]
struct Reload {
    message: &'static str,
    generation: Option<u64>,
}

fn reload_result(status: StatusCode, message: &'static str, generation: Option<u64>) -> Response {
    (
        status,
        Json(Reload {
            message,
            generation,
        }),
    )
        .into_response()
}

async fn reload(State(state): State<Management>, headers: HeaderMap) -> Response {
    // Browsers cannot send this header cross-origin without an approved preflight.
    if headers
        .get("x-rustbalancer-reload")
        .is_none_or(|value| value != "1")
    {
        return reload_result(StatusCode::FORBIDDEN, "reload header required", None);
    }
    let Some(path) = state.inner.source.clone() else {
        return reload_result(
            StatusCode::CONFLICT,
            "reload requires a startup configuration file",
            None,
        );
    };
    let Ok(slot) = state.inner.reload_slot.clone().try_acquire_owned() else {
        return reload_result(StatusCode::CONFLICT, "reload already in progress", None);
    };
    let shared = state.inner.clone();
    let outcome = tokio::task::spawn_blocking(move || {
        let _slot = slot;
        let next = HttpConfig::load(&path).map_err(|_| {
            shared.metrics.reload(false);
            "invalid configuration"
        })?;
        let current = shared.routing.load_full();
        if !current.config.same_runtime_settings(&next) {
            shared.metrics.reload(false);
            return Err("runtime settings changed; restart required");
        }
        let generation = current.generation.saturating_add(1);
        shared.routing.store(Arc::new(RoutingSnapshot {
            generation,
            config: Arc::new(next),
        }));
        shared.metrics.reload(true);
        tracing::info!(generation, "HTTP routes reloaded");
        Ok(generation)
    })
    .await;
    match outcome {
        Ok(Ok(generation)) => reload_result(StatusCode::OK, "routes reloaded", Some(generation)),
        Ok(Err(reason)) => reload_result(StatusCode::UNPROCESSABLE_ENTITY, reason, None),
        Err(error) => {
            tracing::error!(%error, "reload worker failed");
            state.inner.metrics.reload(false);
            reload_result(
                StatusCode::INTERNAL_SERVER_ERROR,
                "reload worker failed",
                None,
            )
        }
    }
}
