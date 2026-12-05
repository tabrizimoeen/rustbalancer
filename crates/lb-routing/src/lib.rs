use std::{
    collections::HashSet,
    net::SocketAddr,
    sync::atomic::{AtomicUsize, Ordering},
};

use http::uri::{Authority, PathAndQuery};
use thiserror::Error;

const MAX_PER_ROUTE: usize = 32;
const MAX_UNIQUE_UPSTREAMS: usize = 256;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Protocol {
    #[default]
    Http1,
    H2c,
}

#[derive(Debug)]
pub struct RouteSpec {
    pub host: Option<String>,
    pub path_prefix: String,
    pub upstreams: Vec<SocketAddr>,
    pub protocol: Protocol,
}

#[derive(Debug)]
pub struct Route {
    host: Option<String>,
    path_prefix: String,
    upstreams: Box<[Authority]>,
    cursor: AtomicUsize,
    pub protocol: Protocol,
}

impl Route {
    pub fn host(&self) -> Option<&str> {
        self.host.as_deref()
    }

    pub fn path_prefix(&self) -> &str {
        &self.path_prefix
    }

    pub fn upstreams(&self) -> &[Authority] {
        &self.upstreams
    }

    pub fn select_upstream(&self) -> &Authority {
        let count = self.upstreams.len();
        if count == 1 {
            return &self.upstreams[0];
        }
        let index = self
            .cursor
            .try_update(Ordering::Relaxed, Ordering::Relaxed, |index| {
                Some((index + 1) % count)
            })
            .unwrap_or_else(|index| index);
        &self.upstreams[index]
    }
}

#[derive(Debug, Error)]
pub enum RouteError {
    #[error("expected 1 to 256 HTTP routes, got {0}")]
    Count(usize),
    #[error("invalid route host {0:?}; use a hostname or IP literal without a port")]
    Host(String),
    #[error("invalid absolute route path prefix {0:?}; omit the query and trailing slash")]
    Path(String),
    #[error("invalid HTTP upstream address {0}")]
    Upstream(SocketAddr),
    #[error("expected 1 to {MAX_PER_ROUTE} HTTP upstreams per route, got {0}")]
    UpstreamCount(usize),
    #[error("HTTP routes may use at most {MAX_UNIQUE_UPSTREAMS} unique upstream addresses")]
    TooManyUpstreams,
    #[error("duplicate upstream in an HTTP route: {0}")]
    DuplicateUpstream(SocketAddr),
    #[error("duplicate HTTP route for {0:?} and {1:?}")]
    Duplicate(Option<String>, String),
}

#[derive(Debug)]
pub struct Router(Box<[Route]>);

impl Router {
    pub fn new(specs: Vec<RouteSpec>) -> Result<Self, RouteError> {
        if !(1..=256).contains(&specs.len()) {
            return Err(RouteError::Count(specs.len()));
        }
        let mut routes = Vec::with_capacity(specs.len());
        let mut seen = HashSet::new();
        let mut destinations = HashSet::new();
        for spec in specs {
            let host = spec
                .host
                .map(|value| {
                    let authority = value
                        .parse::<Authority>()
                        .map_err(|_| RouteError::Host(value.clone()))?;
                    if authority.host() != value || value.contains('@') {
                        return Err(RouteError::Host(value));
                    }
                    Ok(value.to_ascii_lowercase())
                })
                .transpose()?;
            let path = &spec.path_prefix;
            if !path.starts_with('/')
                || path.contains(['?', '#'])
                || (path.len() > 1 && path.ends_with('/'))
                || path.parse::<PathAndQuery>().is_err()
            {
                return Err(RouteError::Path(spec.path_prefix));
            }
            if !seen.insert((host.clone(), spec.path_prefix.clone())) {
                return Err(RouteError::Duplicate(host, spec.path_prefix));
            }
            if !(1..=MAX_PER_ROUTE).contains(&spec.upstreams.len()) {
                return Err(RouteError::UpstreamCount(spec.upstreams.len()));
            }
            let mut upstreams = Vec::with_capacity(spec.upstreams.len());
            let mut pool = HashSet::new();
            for address in &spec.upstreams {
                let ip = address.ip().to_canonical();
                if address.port() == 0
                    || ip.is_unspecified()
                    || ip.is_multicast()
                    || ip == std::net::Ipv4Addr::BROADCAST
                {
                    return Err(RouteError::Upstream(*address));
                }
                let normalized = SocketAddr::new(ip, address.port());
                if !pool.insert(normalized) {
                    return Err(RouteError::DuplicateUpstream(*address));
                }
                destinations.insert(normalized);
                if destinations.len() > MAX_UNIQUE_UPSTREAMS {
                    return Err(RouteError::TooManyUpstreams);
                }
                upstreams.push(
                    address
                        .to_string()
                        .parse()
                        .map_err(|_| RouteError::Upstream(*address))?,
                );
            }
            routes.push(Route {
                host,
                path_prefix: spec.path_prefix,
                upstreams: upstreams.into_boxed_slice(),
                cursor: AtomicUsize::new(0),
                protocol: spec.protocol,
            });
        }
        routes.sort_unstable_by_key(|route| {
            std::cmp::Reverse((route.host.is_some(), route.path_prefix.len()))
        });
        Ok(Self(routes.into_boxed_slice()))
    }

    pub fn resolve(&self, host: &str, path: &str) -> Option<&Route> {
        self.0.iter().find(|route| {
            route
                .host
                .as_ref()
                .is_none_or(|name| name.eq_ignore_ascii_case(host))
                && (route.path_prefix == "/"
                    || path == route.path_prefix
                    || path
                        .strip_prefix(&route.path_prefix)
                        .is_some_and(|suffix| suffix.starts_with('/')))
        })
    }

    pub fn routes(&self) -> &[Route] {
        &self.0
    }

    pub fn route_count(&self) -> usize {
        self.0.len()
    }
}
