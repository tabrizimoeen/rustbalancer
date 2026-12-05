use std::{collections::HashSet, net::SocketAddr};

use http::uri::{Authority, PathAndQuery};
use thiserror::Error;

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
    pub upstream: SocketAddr,
    pub protocol: Protocol,
}

#[derive(Debug)]
pub struct Route {
    host: Option<String>,
    path_prefix: String,
    upstream: Authority,
    pub protocol: Protocol,
}

impl Route {
    pub fn host(&self) -> Option<&str> {
        self.host.as_deref()
    }

    pub fn path_prefix(&self) -> &str {
        &self.path_prefix
    }

    pub fn upstream(&self) -> &Authority {
        &self.upstream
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
            let ip = spec.upstream.ip().to_canonical();
            if spec.upstream.port() == 0
                || ip.is_unspecified()
                || ip.is_multicast()
                || ip == std::net::Ipv4Addr::BROADCAST
            {
                return Err(RouteError::Upstream(spec.upstream));
            }
            let upstream = spec
                .upstream
                .to_string()
                .parse()
                .map_err(|_| RouteError::Upstream(spec.upstream))?;
            routes.push(Route {
                host,
                path_prefix: spec.path_prefix,
                upstream,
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
