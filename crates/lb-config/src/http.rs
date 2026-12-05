use std::{net::SocketAddr, path::Path, time::Duration};

use lb_routing::{Protocol, RouteError, RouteSpec, Router};
use serde::Deserialize;
use thiserror::Error;

use super::{ConfigError, MAX_CONFIG_BYTES, MAX_CONNECTIONS, read_config, timeout};

#[derive(Debug)]
pub struct HttpConfig {
    pub listen: SocketAddr,
    pub max_connections: usize,
    pub max_in_flight: usize,
    pub connect_timeout: Duration,
    pub request_timeout: Duration,
    pub header_timeout: Duration,
    pub idle_timeout: Duration,
    pub drain_timeout: Duration,
    pub tunnel_timeout: Duration,
    pub router: Router,
}

#[derive(Debug, Error)]
pub enum HttpConfigError {
    #[error(transparent)]
    Common(#[from] ConfigError),
    #[error(transparent)]
    Routes(#[from] RouteError),
    #[error("{0} must be in 1..={MAX_CONNECTIONS}")]
    Limit(&'static str),
    #[error("an HTTP upstream points to the listener: {0}")]
    SelfProxy(SocketAddr),
    #[error("invalid HTTP TOML: {0}")]
    Parse(#[from] toml::de::Error),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawConfig {
    http: RawHttp,
    routes: Vec<RawRoute>,
}

#[derive(Deserialize)]
#[serde(default, deny_unknown_fields)]
struct RawHttp {
    listen: SocketAddr,
    max_connections: usize,
    max_in_flight: usize,
    connect_timeout_ms: u64,
    request_timeout_ms: u64,
    header_timeout_ms: u64,
    idle_timeout_ms: u64,
    drain_timeout_ms: u64,
    tunnel_timeout_ms: u64,
}

impl Default for RawHttp {
    fn default() -> Self {
        Self {
            listen: ([127, 0, 0, 1], 9080).into(),
            max_connections: 256,
            max_in_flight: 512,
            connect_timeout_ms: 1000,
            request_timeout_ms: 30_000,
            header_timeout_ms: 5000,
            idle_timeout_ms: 30_000,
            drain_timeout_ms: 10_000,
            tunnel_timeout_ms: 300_000,
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawRoute {
    host: Option<String>,
    path_prefix: String,
    upstream: SocketAddr,
    #[serde(default)]
    protocol: RawProtocol,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "snake_case")]
enum RawProtocol {
    #[default]
    Http1,
    H2c,
}

impl HttpConfig {
    pub fn load(path: &Path) -> Result<Self, HttpConfigError> {
        let bytes = read_config(path)?;
        let text = std::str::from_utf8(&bytes).map_err(ConfigError::from)?;
        Self::parse(text)
    }

    pub fn parse(text: &str) -> Result<Self, HttpConfigError> {
        if text.len() as u64 > MAX_CONFIG_BYTES {
            return Err(ConfigError::TooLarge.into());
        }
        let RawConfig { http, routes } = toml::from_str(text)?;
        for (field, value) in [
            ("http.max_connections", http.max_connections),
            ("http.max_in_flight", http.max_in_flight),
        ] {
            if !(1..=MAX_CONNECTIONS).contains(&value) {
                return Err(HttpConfigError::Limit(field));
            }
        }
        let mut specs = Vec::with_capacity(routes.len());
        for route in routes {
            let ip = route.upstream.ip().to_canonical();
            let listener_ip = http.listen.ip().to_canonical();
            if route.upstream.port() == http.listen.port()
                && (ip == listener_ip || (listener_ip.is_unspecified() && ip.is_loopback()))
            {
                return Err(HttpConfigError::SelfProxy(route.upstream));
            }
            specs.push(RouteSpec {
                host: route.host,
                path_prefix: route.path_prefix,
                upstream: route.upstream,
                protocol: match route.protocol {
                    RawProtocol::Http1 => Protocol::Http1,
                    RawProtocol::H2c => Protocol::H2c,
                },
            });
        }
        Ok(Self {
            listen: http.listen,
            max_connections: http.max_connections,
            max_in_flight: http.max_in_flight,
            connect_timeout: timeout("http.connect_timeout_ms", http.connect_timeout_ms)?,
            request_timeout: timeout("http.request_timeout_ms", http.request_timeout_ms)?,
            header_timeout: timeout("http.header_timeout_ms", http.header_timeout_ms)?,
            idle_timeout: timeout("http.idle_timeout_ms", http.idle_timeout_ms)?,
            drain_timeout: timeout("http.drain_timeout_ms", http.drain_timeout_ms)?,
            tunnel_timeout: timeout("http.tunnel_timeout_ms", http.tunnel_timeout_ms)?,
            router: Router::new(specs)?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sample_is_valid_and_routes_to_two_targets() {
        let config = HttpConfig::parse(include_str!("../../../config/http-example.toml")).unwrap();
        assert_eq!(config.router.route_count(), 2);
        let matched = config.router.resolve("API.local", "/api/items").unwrap();
        assert_eq!(matched.upstream().port_u16(), Some(9081));
        let fallback = config.router.resolve("API.local", "/apix").unwrap();
        assert_eq!(fallback.upstream().port_u16(), Some(9082));
    }

    #[test]
    fn rejects_invalid_route_and_listener_settings() {
        let route = "[[routes]]\npath_prefix = '/'\nupstream = '127.0.0.1:9082'\n";
        for table in [
            "max_connections = 0",
            "max_in_flight = 65537",
            "header_timeout_ms = 0",
            "listen = '127.0.0.1:9082'",
        ] {
            assert!(HttpConfig::parse(&format!("[http]\n{table}\n{route}")).is_err());
        }
        assert!(HttpConfig::parse(&format!("[http]\n{route}{route}")).is_err());
        assert!(HttpConfig::parse(&format!("[http]\n{route}protocol = 'https'")).is_err());
    }
}
