mod http;

pub use http::{HttpConfig, HttpConfigError};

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
    pub health: Option<HealthConfig>,
}

#[derive(Clone, Copy, Debug)]
pub struct HealthConfig {
    pub active: bool,
    pub interval: Duration,
    pub probe_timeout: Duration,
    pub cooldown: Duration,
    pub active_failures: u32,
    pub passive_failures: u32,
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
    #[error("{0} must be in 1..={MAX_TIMEOUT_MS} milliseconds")]
    Timeout(&'static str),
    #[error("{0} must be in 1..=1000")]
    Threshold(&'static str),
    #[error("health.probe_timeout_ms must be no greater than health.interval_ms")]
    ProbeInterval,
    #[error("health.interval_ms must be at least 100 milliseconds")]
    MinimumInterval,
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
    health: Option<RawHealth>,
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
    SmoothWeightedRoundRobin,
    LeastConnections,
    WeightedLeastConnections,
    IpHash,
    ConsistentHash,
}

#[derive(Deserialize)]
#[serde(default, deny_unknown_fields)]
struct RawHealth {
    active: bool,
    interval_ms: u64,
    probe_timeout_ms: u64,
    cooldown_ms: u64,
    active_failures: u32,
    passive_failures: u32,
}

impl Default for RawHealth {
    fn default() -> Self {
        Self {
            active: true,
            interval_ms: 5000,
            probe_timeout_ms: 1000,
            cooldown_ms: 5000,
            active_failures: 2,
            passive_failures: 2,
        }
    }
}

impl RawHealth {
    fn validate(self) -> Result<HealthConfig, ConfigError> {
        if self.interval_ms < 100 {
            return Err(ConfigError::MinimumInterval);
        }
        if self.probe_timeout_ms > self.interval_ms {
            return Err(ConfigError::ProbeInterval);
        }
        for (field, count) in [
            ("health.active_failures", self.active_failures),
            ("health.passive_failures", self.passive_failures),
        ] {
            if !(1..=1000).contains(&count) {
                return Err(ConfigError::Threshold(field));
            }
        }
        Ok(HealthConfig {
            active: self.active,
            interval: timeout("health.interval_ms", self.interval_ms)?,
            probe_timeout: timeout("health.probe_timeout_ms", self.probe_timeout_ms)?,
            cooldown: timeout("health.cooldown_ms", self.cooldown_ms)?,
            active_failures: self.active_failures,
            passive_failures: self.passive_failures,
        })
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawBackend {
    name: String,
    address: SocketAddr,
    #[serde(default = "default_weight")]
    weight: u16,
}

fn default_weight() -> u16 {
    1
}

impl Config {
    pub fn load(path: &Path) -> Result<Self, ConfigError> {
        let bytes = read_config(path)?;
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
                RawAlgorithm::SmoothWeightedRoundRobin => Algorithm::SmoothWeightedRoundRobin,
                RawAlgorithm::LeastConnections => Algorithm::LeastConnections,
                RawAlgorithm::WeightedLeastConnections => Algorithm::WeightedLeastConnections,
                RawAlgorithm::IpHash => Algorithm::IpHash,
                RawAlgorithm::ConsistentHash => Algorithm::ConsistentHash,
            },
            max_connections,
            connect_timeout: timeout("tcp.connect_timeout_ms", config.connect_timeout_ms)?,
            session_timeout: timeout("tcp.session_timeout_ms", config.session_timeout_ms)?,
            drain_timeout: timeout("tcp.drain_timeout_ms", config.drain_timeout_ms)?,
            health: raw.health.map(RawHealth::validate).transpose()?,
        };
        let backends = BackendRegistry::new(
            raw.backends
                .into_iter()
                .map(|backend| BackendSpec {
                    name: backend.name,
                    address: backend.address,
                    weight: backend.weight,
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

fn read_config(path: &Path) -> Result<Vec<u8>, ConfigError> {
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
    Ok(bytes)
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

    #[test]
    fn parses_phase_three_options_and_rejects_bad_health_settings() {
        let text = format!(
            "[tcp]\nalgorithm = 'weighted_least_connections'\n[health]\nactive = false\npassive_failures = 3\n{BACKENDS}weight = 5"
        );
        let (tcp, backends) = Config::parse(&text).unwrap().into_parts();
        assert_eq!(tcp.algorithm, Algorithm::WeightedLeastConnections);
        assert!(!tcp.health.unwrap().active);
        assert_eq!(tcp.health.unwrap().passive_failures, 3);
        assert_eq!(backends.entries()[0].weight(), 5);
        for fields in [
            "interval_ms = 1",
            "probe_timeout_ms = 6000",
            "passive_failures = 0",
            "cooldown_ms = 0",
        ] {
            assert!(Config::parse(&format!("[tcp]\n[health]\n{fields}\n{BACKENDS}")).is_err());
        }
        assert!(Config::parse(&format!("[tcp]\n{BACKENDS}weight = 0")).is_err());
    }
}
