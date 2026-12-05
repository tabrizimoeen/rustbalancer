use std::{
    net::SocketAddr,
    path::{Path, PathBuf},
    time::Duration,
};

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
    pub tls: Option<TlsConfig>,
    pub rate_limit: Option<RateLimitConfig>,
    pub admin: Option<AdminConfig>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct TlsConfig {
    pub certificate_file: PathBuf,
    pub private_key_file: PathBuf,
    pub handshake_timeout: Duration,
    pub max_handshakes: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RateLimitConfig {
    pub requests_per_second: u32,
    pub burst: u32,
}

#[derive(Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct AdminConfig {
    pub token_env: String,
    pub listen: Option<SocketAddr>,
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
    #[error("each HTTP route must set exactly one of upstream and upstreams")]
    UpstreamForm,
    #[error("TLS file paths cannot be empty")]
    TlsFile,
    #[error("rate_limit.requests_per_second and rate_limit.burst must each be in 1..=1000000")]
    Rate,
    #[error("admin.token_env must be a valid environment variable name")]
    TokenEnv,
    #[error("admin requires TLS when HTTP listens on a non-loopback address")]
    AdminPlaintext,
    #[error("the separate management listener must bind a loopback address")]
    AdminNonLoopback,
    #[error("management and HTTP listeners must use different addresses")]
    AdminAddress,
    #[error("invalid HTTP TOML: {0}")]
    Parse(#[from] toml::de::Error),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawConfig {
    http: RawHttp,
    routes: Vec<RawRoute>,
    tls: Option<RawTls>,
    rate_limit: Option<RawRateLimit>,
    admin: Option<AdminConfig>,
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
struct RawTls {
    certificate_file: PathBuf,
    private_key_file: PathBuf,
    #[serde(default = "default_tls_timeout")]
    handshake_timeout_ms: u64,
    #[serde(default = "default_tls_limit")]
    max_handshakes: usize,
}

fn default_tls_timeout() -> u64 {
    5000
}

fn default_tls_limit() -> usize {
    32
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawRateLimit {
    requests_per_second: u32,
    burst: u32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawRoute {
    host: Option<String>,
    path_prefix: String,
    upstream: Option<SocketAddr>,
    upstreams: Option<Vec<SocketAddr>>,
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
    pub fn same_runtime_settings(&self, other: &Self) -> bool {
        self.listen == other.listen
            && self.max_connections == other.max_connections
            && self.max_in_flight == other.max_in_flight
            && self.connect_timeout == other.connect_timeout
            && self.request_timeout == other.request_timeout
            && self.header_timeout == other.header_timeout
            && self.idle_timeout == other.idle_timeout
            && self.drain_timeout == other.drain_timeout
            && self.tunnel_timeout == other.tunnel_timeout
            && self.tls == other.tls
            && self.rate_limit == other.rate_limit
            && self.admin == other.admin
    }

    pub fn load(path: &Path) -> Result<Self, HttpConfigError> {
        let bytes = read_config(path)?;
        let text = std::str::from_utf8(&bytes).map_err(ConfigError::from)?;
        let mut config = Self::parse(text)?;
        if let Some(tls) = &mut config.tls {
            let base = path.parent().unwrap_or_else(|| Path::new("."));
            tls.certificate_file = base.join(&tls.certificate_file);
            tls.private_key_file = base.join(&tls.private_key_file);
        }
        Ok(config)
    }

    pub fn parse(text: &str) -> Result<Self, HttpConfigError> {
        if text.len() as u64 > MAX_CONFIG_BYTES {
            return Err(ConfigError::TooLarge.into());
        }
        let RawConfig {
            http,
            routes,
            tls,
            rate_limit,
            admin,
        } = toml::from_str(text)?;
        for (field, value) in [
            ("http.max_connections", http.max_connections),
            ("http.max_in_flight", http.max_in_flight),
        ] {
            if !(1..=MAX_CONNECTIONS).contains(&value) {
                return Err(HttpConfigError::Limit(field));
            }
        }
        let tls = tls
            .map(|raw| {
                if raw.certificate_file.as_os_str().is_empty()
                    || raw.private_key_file.as_os_str().is_empty()
                {
                    return Err(HttpConfigError::TlsFile);
                }
                if !(1..=MAX_CONNECTIONS).contains(&raw.max_handshakes) {
                    return Err(HttpConfigError::Limit("tls.max_handshakes"));
                }
                Ok(TlsConfig {
                    certificate_file: raw.certificate_file,
                    private_key_file: raw.private_key_file,
                    handshake_timeout: timeout(
                        "tls.handshake_timeout_ms",
                        raw.handshake_timeout_ms,
                    )?,
                    max_handshakes: raw.max_handshakes.min(http.max_connections),
                })
            })
            .transpose()?;
        let rate_limit = rate_limit
            .map(|raw| {
                if !(1..=1_000_000).contains(&raw.requests_per_second)
                    || !(1..=1_000_000).contains(&raw.burst)
                {
                    return Err(HttpConfigError::Rate);
                }
                Ok(RateLimitConfig {
                    requests_per_second: raw.requests_per_second,
                    burst: raw.burst,
                })
            })
            .transpose()?;
        if let Some(admin) = &admin {
            let name = admin.token_env.as_bytes();
            if name.len() > 128
                || !name
                    .first()
                    .is_some_and(|byte| byte.is_ascii_alphabetic() || *byte == b'_')
                || !name
                    .iter()
                    .all(|byte| byte.is_ascii_alphanumeric() || *byte == b'_')
            {
                return Err(HttpConfigError::TokenEnv);
            }
            if let Some(listen) = admin.listen {
                if !listen.ip().to_canonical().is_loopback() {
                    return Err(HttpConfigError::AdminNonLoopback);
                }
                if listen.port() != 0
                    && listen.port() == http.listen.port()
                    && (listen.ip().to_canonical() == http.listen.ip().to_canonical()
                        || http.listen.ip().is_unspecified())
                {
                    return Err(HttpConfigError::AdminAddress);
                }
            } else if tls.is_none() && !http.listen.ip().to_canonical().is_loopback() {
                return Err(HttpConfigError::AdminPlaintext);
            }
        }
        let mut specs = Vec::with_capacity(routes.len());
        for route in routes {
            let upstreams = match (route.upstream, route.upstreams) {
                (Some(address), None) => vec![address],
                (None, Some(addresses)) => addresses,
                _ => return Err(HttpConfigError::UpstreamForm),
            };
            let listener_ip = http.listen.ip().to_canonical();
            for address in &upstreams {
                let ip = address.ip().to_canonical();
                if address.port() == http.listen.port()
                    && (ip == listener_ip || (listener_ip.is_unspecified() && ip.is_loopback()))
                {
                    return Err(HttpConfigError::SelfProxy(*address));
                }
            }
            specs.push(RouteSpec {
                host: route.host,
                path_prefix: route.path_prefix,
                upstreams,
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
            tls,
            rate_limit,
            admin,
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
        assert_eq!(matched.upstreams()[0].port_u16(), Some(9081));
        let fallback = config.router.resolve("API.local", "/apix").unwrap();
        assert_eq!(fallback.upstreams()[0].port_u16(), Some(9082));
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

    #[test]
    fn rejects_non_loopback_admin_without_tls_and_validates_limits() {
        let route = "[[routes]]\npath_prefix = '/'\nupstream = '127.0.0.1:9082'\n";
        assert!(matches!(
            HttpConfig::parse(&format!(
                "[http]\nlisten = '0.0.0.0:9080'\n[admin]\ntoken_env = 'ADMIN_KEY'\n{route}"
            )),
            Err(HttpConfigError::AdminPlaintext)
        ));
        for invalid in [
            "[admin]\ntoken_env = 'not-an-env-name'",
            "[rate_limit]\nrequests_per_second = 0\nburst = 1",
            "[tls]\ncertificate_file = ''\nprivate_key_file = 'key.pem'",
            "[tls]\ncertificate_file = 'cert.pem'\nprivate_key_file = 'key.pem'\nmax_handshakes = 0",
        ] {
            assert!(
                HttpConfig::parse(&format!("[http]\n{invalid}\n{route}")).is_err(),
                "{invalid}"
            );
        }
        let config = HttpConfig::parse(&format!(
            "[http]\nlisten = '0.0.0.0:9080'\nmax_connections = 4\n[admin]\ntoken_env = 'ADMIN_KEY'\n[tls]\ncertificate_file = 'cert.pem'\nprivate_key_file = 'key.pem'\n{route}"
        )).unwrap();
        assert_eq!(config.tls.unwrap().max_handshakes, 4);
    }

    #[test]
    fn management_listener_must_use_its_own_loopback_address() {
        let config = include_str!("../../../config/admin-example.toml");
        assert_eq!(
            HttpConfig::parse(config)
                .unwrap()
                .admin
                .unwrap()
                .listen
                .unwrap()
                .port(),
            9090
        );
        assert!(matches!(
            HttpConfig::parse(&config.replace("127.0.0.1:9090", "0.0.0.0:9090")),
            Err(HttpConfigError::AdminNonLoopback)
        ));
        assert!(matches!(
            HttpConfig::parse(&config.replace("127.0.0.1:9090", "127.0.0.1:9080")),
            Err(HttpConfigError::AdminAddress)
        ));
    }

    #[test]
    fn validates_http_pool_forms_and_every_upstream() {
        let base = "[http]\nlisten = '127.0.0.1:9080'\n[[routes]]\npath_prefix = '/'\n";
        for invalid in [
            "",
            "upstreams = []",
            "upstream = '127.0.0.1:9081'\nupstreams = ['127.0.0.1:9082']",
            "upstreams = ['127.0.0.1:9081', '127.0.0.1:9081']",
            "upstreams = ['127.0.0.1:9081', '127.0.0.1:9080']",
            "upstreams = ['127.0.0.1:9081', '127.0.0.1:0']",
        ] {
            assert!(
                HttpConfig::parse(&format!("{base}{invalid}")).is_err(),
                "{invalid}"
            );
        }
        let config = HttpConfig::parse(include_str!("../../../config/admin-example.toml")).unwrap();
        assert_eq!(config.router.routes()[0].upstreams().len(), 3);
    }
}
