use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};

use lb_core::{Algorithm, Backend, BackendRegistry};

#[derive(Debug)]
pub struct Balancer {
    registry: BackendRegistry,
    algorithm: Algorithm,
    cursor: AtomicUsize,
}

impl Balancer {
    pub fn new(registry: BackendRegistry, algorithm: Algorithm) -> Self {
        Self {
            registry,
            algorithm,
            cursor: AtomicUsize::new(0),
        }
    }

    pub fn select(self: &Arc<Self>) -> Selection {
        let count = self.registry.entries().len();
        let start = match self.algorithm {
            Algorithm::RoundRobin => self
                .cursor
                .try_update(Ordering::Relaxed, Ordering::Relaxed, |index| {
                    Some((index + 1) % count)
                })
                .unwrap_or_else(|index| index),
        };
        Selection {
            balancer: Arc::clone(self),
            start,
        }
    }
}

pub struct Selection {
    balancer: Arc<Balancer>,
    start: usize,
}

impl Selection {
    pub fn candidates(&self) -> impl Iterator<Item = &Backend> {
        let (before, after) = self.balancer.registry.entries().split_at(self.start);
        after.iter().chain(before)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lb_core::BackendSpec;

    fn balancer() -> Arc<Balancer> {
        let specs = (8081..=8083)
            .map(|port| BackendSpec {
                name: format!("backend-{port}"),
                address: ([127, 0, 0, 1], port).into(),
            })
            .collect();
        Arc::new(Balancer::new(
            BackendRegistry::new(specs).unwrap(),
            Algorithm::RoundRobin,
        ))
    }

    #[test]
    fn advances_once_per_connection_and_wraps_candidate_order() {
        let balancer = balancer();
        for expected in [
            [8081, 8082, 8083],
            [8082, 8083, 8081],
            [8083, 8081, 8082],
            [8081, 8082, 8083],
        ] {
            assert!(
                balancer
                    .select()
                    .candidates()
                    .map(|backend| backend.address().port())
                    .eq(expected)
            );
        }
    }

    #[test]
    fn balances_concurrent_selections() {
        let balancer = balancer();
        let counts = [const { AtomicUsize::new(0) }; 3];
        std::thread::scope(|scope| {
            for _ in 0..8 {
                scope.spawn(|| {
                    for _ in 0..300 {
                        let port = balancer
                            .select()
                            .candidates()
                            .next()
                            .unwrap()
                            .address()
                            .port();
                        counts[usize::from(port - 8081)].fetch_add(1, Ordering::Relaxed);
                    }
                });
            }
        });
        assert_eq!(counts.map(AtomicUsize::into_inner), [800; 3]);
    }
}
