use std::{
    collections::HashSet,
    net::SocketAddr,
    sync::atomic::{AtomicUsize, Ordering},
};

use thiserror::Error;

pub const MAX_BACKENDS: usize = 256;
pub const MAX_WEIGHT: u16 = 1000;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Algorithm {
    #[default]
    RoundRobin,
    SmoothWeightedRoundRobin,
    LeastConnections,
    WeightedLeastConnections,
    IpHash,
    ConsistentHash,
}

#[derive(Debug)]
pub struct BackendSpec {
    pub name: String,
    pub address: SocketAddr,
    pub weight: u16,
}

#[derive(Debug, Error)]
pub enum RegistryError {
    #[error("expected 1 to {MAX_BACKENDS} backends, got {0}")]
    Count(usize),
    #[error(
        "backend name must contain 1 to 64 ASCII letters, digits, underscores or hyphens: {0:?}"
    )]
    Name(String),
    #[error("duplicate backend name: {0}")]
    DuplicateName(String),
    #[error("duplicate backend address: {0}")]
    DuplicateAddress(SocketAddr),
    #[error("invalid upstream address: {0}")]
    Address(SocketAddr),
    #[error("backend {0} weight must be in 1..={MAX_WEIGHT}")]
    Weight(String),
}

#[derive(Debug)]
pub struct BackendRegistry {
    entries: Box<[Backend]>,
}

impl BackendRegistry {
    pub fn new(specs: Vec<BackendSpec>) -> Result<Self, RegistryError> {
        if !(1..=MAX_BACKENDS).contains(&specs.len()) {
            return Err(RegistryError::Count(specs.len()));
        }

        let mut names = HashSet::new();
        let mut addresses = HashSet::new();
        for spec in &specs {
            if !(1..=MAX_WEIGHT).contains(&spec.weight) {
                return Err(RegistryError::Weight(spec.name.clone()));
            }
            if spec.name.is_empty()
                || spec.name.len() > 64
                || !spec
                    .name
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
            {
                return Err(RegistryError::Name(spec.name.clone()));
            }
            if !names.insert(&spec.name) {
                return Err(RegistryError::DuplicateName(spec.name.clone()));
            }
            let ip = spec.address.ip().to_canonical();
            if spec.address.port() == 0
                || ip.is_unspecified()
                || ip.is_multicast()
                || ip == std::net::Ipv4Addr::BROADCAST
            {
                return Err(RegistryError::Address(spec.address));
            }
            if !addresses.insert(spec.address) {
                return Err(RegistryError::DuplicateAddress(spec.address));
            }
        }

        Ok(Self {
            entries: specs
                .into_iter()
                .map(|spec| Backend {
                    spec,
                    active: AtomicUsize::new(0),
                })
                .collect(),
        })
    }

    pub fn entries(&self) -> &[Backend] {
        &self.entries
    }
}

#[derive(Debug)]
pub struct Backend {
    spec: BackendSpec,
    active: AtomicUsize,
}

impl Backend {
    pub fn name(&self) -> &str {
        &self.spec.name
    }

    pub fn address(&self) -> SocketAddr {
        self.spec.address
    }

    pub fn weight(&self) -> u16 {
        self.spec.weight
    }

    pub fn active_connections(&self) -> usize {
        self.active.load(Ordering::Relaxed)
    }

    #[must_use]
    pub fn track_connection(&self) -> ConnectionGuard<'_> {
        self.active.fetch_add(1, Ordering::Relaxed);
        ConnectionGuard(&self.active)
    }
}

pub struct ConnectionGuard<'a>(&'a AtomicUsize);

impl Drop for ConnectionGuard<'_> {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::Relaxed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accounting_is_released_on_drop() {
        let registry = BackendRegistry::new(vec![BackendSpec {
            name: "backend-1".into(),
            address: "127.0.0.1:8081".parse().unwrap(),
            weight: 1,
        }])
        .unwrap();
        let backend = &registry.entries()[0];
        let first = backend.track_connection();
        let second = backend.track_connection();
        assert_eq!(backend.active_connections(), 2);
        drop(first);
        drop(second);
        assert_eq!(backend.active_connections(), 0);
    }
}
