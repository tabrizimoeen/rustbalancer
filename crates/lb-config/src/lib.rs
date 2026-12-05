use std::{
    fs,
    io::{self, Read},
    net::SocketAddr,
    num::NonZeroUsize,
    path::Path,
    time::Duration,
};

use lb_core::{Algorithm, BackendRegistry, BackendSpec, RegistryError};
use serde::Deserialize;
use thiserror::Error;

const MAX_CONFIG_BYTES: u64 = 256 * 1024;
const MAX_CONNECTIONS: usize = 65_536;
const MAX_TIMEOUT_MS: u64 = 86_400_000;

#[derive(Debug)]
pub struct Config {
    tcp: TcpConfig,
    backends: BackendRegistry,
}

#[derive(Clone, Copy, Debug)]
pub struct TcpConfig {
    pub listen: SocketAddr,
    pub algorithm: Algorithm,
    max_connections: NonZeroUsize,
    pub connect_timeout: Duration,
    pub session_timeout: Duration,
    pub drain_timeout: Duration,
}

impl TcpConfig {
    pub fn max_connections(&self) -> usize {
        self.max_connections.get()
    }
}

#[derive(Debug, Error)]
pub enum ConfigError {
    #[error("cannot read configuration {path}: {source}")]
    Read { path: String, source: io::Error },
    #[error("configuration exceeds {MAX_CONFIG_BYTES} bytes")]
    TooLarge,
    #[error("configuration is not UTF-8")]
    Encoding(#[from] std::str::Utf8Error),
    #[error("invalid TOML: {0}")]
    Parse(#[from] toml::de::Error),
    #[error("tcp.max_connections must be in 1..={MAX_CONNECTIONS}")]
    ConnectionLimit,
    #[error("tcp.{0} must be in 1..={MAX_TIMEOUT_MS} milliseconds")]
    Timeout(&'static str),
    #[error("an upstream points to the listener: {0}")]
    SelfProxy(SocketAddr),
    #[error(transparent)]
    Backends(#[from] RegistryError),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawConfig {
    tcp: RawTcp,
    backends: Vec<RawBackend>,
}

#[derive(Deserialize)]
#[serde(default, deny_unknown_fields)]
struct RawTcp {
    listen: SocketAddr,
    algorithm: RawAlgorithm,
    max_connections: usize,
    connect_timeout_ms: u64,
    session_timeout_ms: u64,
    drain_timeout_ms: u64,
}

impl Default for RawTcp {
    fn default() -> Self {
        Self {
            listen: SocketAddr::from(([127, 0, 0, 1], 8080)),
            algorithm: RawAlgorithm::RoundRobin,
            max_connections: 1024,
            connect_timeout_ms: 1000,
            session_timeout_ms: 300_000,
            drain_timeout_ms: 10_000,
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum RawAlgorithm {
    RoundRobin,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawBackend {
    name: String,
    address: SocketAddr,
}

impl Config {
    pub fn load(path: &Path) -> Result<Self, ConfigError> {
        let read_error = |source| ConfigError::Read {
            path: path.display().to_string(),
            source,
        };
        let file = fs::File::open(path).map_err(read_error)?;
        let mut bytes = Vec::new();
        file.take(MAX_CONFIG_BYTES + 1)
            .read_to_end(&mut bytes)
            .map_err(read_error)?;
        if bytes.len() as u64 > MAX_CONFIG_BYTES {
            return Err(ConfigError::TooLarge);
        }
        Self::parse(std::str::from_utf8(&bytes)?)
    }

    pub fn parse(input: &str) -> Result<Self, ConfigError> {
        if input.len() as u64 > MAX_CONFIG_BYTES {
            return Err(ConfigError::TooLarge);
        }
        let raw: RawConfig = toml::from_str(input)?;
        let config = raw.tcp;
        let max_connections = NonZeroUsize::new(config.max_connections)
            .filter(|limit| limit.get() <= MAX_CONNECTIONS)
            .ok_or(ConfigError::ConnectionLimit)?;
        let tcp = TcpConfig {
            listen: config.listen,
            algorithm: match config.algorithm {
                RawAlgorithm::RoundRobin => Algorithm::RoundRobin,
            },
            max_connections,
            connect_timeout: timeout("connect_timeout_ms", config.connect_timeout_ms)?,
            session_timeout: timeout("session_timeout_ms", config.session_timeout_ms)?,
            drain_timeout: timeout("drain_timeout_ms", config.drain_timeout_ms)?,
        };
        let backends = BackendRegistry::new(
            raw.backends
                .into_iter()
                .map(|backend| BackendSpec {
                    name: backend.name,
                    address: backend.address,
                })
                .collect(),
        )?;
        for backend in backends.entries() {
            let address = backend.address();
            let listener_ip = tcp.listen.ip().to_canonical();
            let backend_ip = address.ip().to_canonical();
            if address.port() == tcp.listen.port()
                && (backend_ip == listener_ip
                    || (listener_ip.is_unspecified() && backend_ip.is_loopback()))
            {
                return Err(ConfigError::SelfProxy(address));
            }
        }
        Ok(Self { tcp, backends })
    }

    pub fn into_parts(self) -> (TcpConfig, BackendRegistry) {
        (self.tcp, self.backends)
    }
}

fn timeout(field: &'static str, value: u64) -> Result<Duration, ConfigError> {
    if (1..=MAX_TIMEOUT_MS).contains(&value) {
        Ok(Duration::from_millis(value))
    } else {
        Err(ConfigError::Timeout(field))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BACKENDS: &str = "[[backends]]\nname = 'one'\naddress = '127.0.0.1:8081'\n";

    #[test]
    fn defaults_are_usable() {
        let (tcp, registry) = Config::parse(&format!("[tcp]\n{BACKENDS}"))
            .unwrap()
            .into_parts();
        assert_eq!(tcp.listen.port(), 8080);
        assert_eq!(tcp.algorithm, Algorithm::RoundRobin);
        assert_eq!(tcp.max_connections(), 1024);
        assert_eq!(registry.entries().len(), 1);
    }

    #[test]
    fn rejects_invalid_limits_and_unknown_fields() {
        for field in [
            "max_connections = 0",
            "max_connections = 65537",
            "connect_timeout_ms = 0",
            "typo = 1",
            "algorithm = 'random'",
        ] {
            assert!(
                Config::parse(&format!("[tcp]\n{field}\n{BACKENDS}")).is_err(),
                "{field}"
            );
        }
    }

    #[test]
    fn rejects_empty_duplicate_and_recursive_backends() {
        assert!(matches!(
            Config::parse("backends = []\n[tcp]"),
            Err(ConfigError::Backends(RegistryError::Count(0)))
        ));
        assert!(matches!(
            Config::parse(&format!("[tcp]\n{BACKENDS}{BACKENDS}")),
            Err(ConfigError::Backends(RegistryError::DuplicateName(_)))
        ));
        assert!(matches!(
            Config::parse(&format!("[tcp]\nlisten = '0.0.0.0:8081'\n{BACKENDS}")),
            Err(ConfigError::SelfProxy(_))
        ));
    }

    #[test]
    fn validates_shipped_example() {
        let (_, registry) = Config::parse(include_str!("../../../config/example.toml"))
            .unwrap()
            .into_parts();
        assert_eq!(registry.entries().len(), 3);
    }
}
