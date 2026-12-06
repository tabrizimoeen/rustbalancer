use std::{
    cmp::Reverse,
    net::IpAddr,
    sync::{
        Arc, Mutex,
        atomic::{AtomicUsize, Ordering},
    },
};

use lb_core::{Algorithm, Backend, BackendRegistry};

#[derive(Debug)]
pub struct Balancer {
    registry: BackendRegistry,
    algorithm: Algorithm,
    cursor: AtomicUsize,
    smooth: Option<Mutex<Box<[i64]>>>,
}

impl Balancer {
    pub fn new(registry: BackendRegistry, algorithm: Algorithm) -> Self {
        let smooth = (algorithm == Algorithm::SmoothWeightedRoundRobin)
            .then(|| Mutex::new(vec![0; registry.entries().len()].into_boxed_slice()));
        Self {
            registry,
            algorithm,
            cursor: AtomicUsize::new(0),
            smooth,
        }
    }

    pub fn backends(&self) -> &[Backend] {
        self.registry.entries()
    }

    pub fn select(self: &Arc<Self>, client: IpAddr, eligible: impl Fn(usize) -> bool) -> Selection {
        let count = self.backends().len();
        let order = match self.algorithm {
            Algorithm::RoundRobin => CandidateOrder::Rotated(self.advance()),
            Algorithm::SmoothWeightedRoundRobin => {
                CandidateOrder::Rotated(self.smooth_start(eligible))
            }
            Algorithm::LeastConnections | Algorithm::WeightedLeastConnections => {
                let start = self.advance();
                let mut scores: Vec<_> = (0..count)
                    .map(|offset| {
                        let index = (start + offset) % count;
                        let backend = &self.backends()[index];
                        let weight = if self.algorithm == Algorithm::WeightedLeastConnections {
                            backend.weight()
                        } else {
                            1
                        };
                        (
                            index,
                            backend.active_connections() as u128 + 1,
                            u128::from(weight),
                        )
                    })
                    .collect();
                scores.sort_by(|left, right| (left.1 * right.2).cmp(&(right.1 * left.2)));
                CandidateOrder::Ranked(scores.into_iter().map(|(index, _, _)| index).collect())
            }
            Algorithm::IpHash => {
                CandidateOrder::Rotated((client_hash(client) % count as u64) as usize)
            }
            Algorithm::ConsistentHash => {
                // Rendezvous hashing ranks the same backend identity consistently across pool changes.
                let key = client_hash(client);
                let mut scores: Vec<_> = self
                    .backends()
                    .iter()
                    .enumerate()
                    .map(|(index, backend)| {
                        (
                            index,
                            hash_bytes(key, backend.name().as_bytes()),
                            backend.name(),
                        )
                    })
                    .collect();
                scores.sort_unstable_by_key(|&(_, score, name)| (Reverse(score), name));
                CandidateOrder::Ranked(scores.into_iter().map(|(index, _, _)| index).collect())
            }
        };
        Selection {
            balancer: Arc::clone(self),
            order,
        }
    }

    fn advance(&self) -> usize {
        let count = self.backends().len();
        self.cursor
            .try_update(Ordering::Relaxed, Ordering::Relaxed, |index| {
                Some((index + 1) % count)
            })
            .unwrap_or_else(|index| index)
    }

    fn smooth_start(&self, eligible: impl Fn(usize) -> bool) -> usize {
        let Some(smooth) = &self.smooth else { return 0 };
        let mut current = smooth.lock().unwrap_or_else(|error| error.into_inner());
        let mut total = 0;
        let mut best = None;
        for (index, (value, backend)) in current.iter_mut().zip(self.backends()).enumerate() {
            if !eligible(index) {
                *value = 0;
                continue;
            }
            let weight = i64::from(backend.weight());
            total += weight;
            *value += weight;
            if best.is_none_or(|(_, score)| *value > score) {
                best = Some((index, *value));
            }
        }
        // Normalize to bound state even if the eligible pool changes frequently.
        let Some((index, score)) = best else { return 0 };
        let bound = i64::from(lb_core::MAX_WEIGHT) * lb_core::MAX_BACKENDS as i64;
        current[index] = (score - total).clamp(-bound, bound);
        for value in current.iter_mut() {
            *value = (*value).clamp(-bound, bound);
        }
        index
    }
}

fn client_hash(client: IpAddr) -> u64 {
    let seed = 0xcbf2_9ce4_8422_2325;
    match client.to_canonical() {
        IpAddr::V4(address) => hash_bytes(seed, &address.octets()),
        IpAddr::V6(address) => hash_bytes(seed, &address.octets()),
    }
}

fn hash_bytes(mut state: u64, bytes: &[u8]) -> u64 {
    for &byte in bytes {
        state = (state ^ u64::from(byte)).wrapping_mul(0x100_0000_01b3);
    }
    state ^= state >> 30;
    state = state.wrapping_mul(0xbf58_476d_1ce4_e5b9);
    state ^= state >> 27;
    state = state.wrapping_mul(0x94d0_49bb_1331_11eb);
    state ^ (state >> 31)
}

enum CandidateOrder {
    Rotated(usize),
    Ranked(Box<[usize]>),
}

pub struct Selection {
    balancer: Arc<Balancer>,
    order: CandidateOrder,
}

impl Selection {
    pub fn candidates(&self) -> impl Iterator<Item = (usize, &Backend)> {
        let backends = self.balancer.backends();
        (0..backends.len()).map(move |offset| {
            let index = match &self.order {
                CandidateOrder::Rotated(start) => (start + offset) % backends.len(),
                CandidateOrder::Ranked(indices) => indices[offset],
            };
            (index, &backends[index])
        })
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
                weight: 1,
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
                    .select(IpAddr::V4(std::net::Ipv4Addr::LOCALHOST), |_| true)
                    .candidates()
                    .map(|(_, backend)| backend.address().port())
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
                            .select(IpAddr::V4(std::net::Ipv4Addr::LOCALHOST), |_| true)
                            .candidates()
                            .next()
                            .unwrap()
                            .1
                            .address()
                            .port();
                        counts[usize::from(port - 8081)].fetch_add(1, Ordering::Relaxed);
                    }
                });
            }
        });
        assert_eq!(counts.map(AtomicUsize::into_inner), [800; 3]);
    }

    const CLIENT: IpAddr = IpAddr::V4(std::net::Ipv4Addr::LOCALHOST);

    fn pool(algorithm: Algorithm, weights: &[u16]) -> Arc<Balancer> {
        let specs = weights
            .iter()
            .enumerate()
            .map(|(index, &weight)| BackendSpec {
                name: format!("backend-{index}"),
                address: ([127, 0, 0, 1], 8081 + index as u16).into(),
                weight,
            })
            .collect();
        Arc::new(Balancer::new(
            BackendRegistry::new(specs).unwrap(),
            algorithm,
        ))
    }

    #[test]
    fn smooth_weighted_selection_is_interleaved_and_excludes_unavailable_backends() {
        let balancer = pool(Algorithm::SmoothWeightedRoundRobin, &[5, 1, 1]);
        let order: Vec<_> = (0..7)
            .map(|_| {
                balancer
                    .select(CLIENT, |_| true)
                    .candidates()
                    .next()
                    .unwrap()
                    .0
            })
            .collect();
        assert_eq!(order, [0, 0, 1, 0, 2, 0, 0]);
        for _ in 0..6 {
            assert_ne!(
                balancer
                    .select(CLIENT, |index| index != 0)
                    .candidates()
                    .next()
                    .unwrap()
                    .0,
                0
            );
        }
    }

    #[test]
    fn least_connections_accounts_for_load_and_optional_weight() {
        for (algorithm, expected) in [
            (Algorithm::LeastConnections, 1),
            (Algorithm::WeightedLeastConnections, 0),
        ] {
            let balancer = pool(algorithm, &[4, 1]);
            let _reservation = balancer.backends()[0].track_connection();
            let selection = balancer.select(CLIENT, |_| true);
            assert_eq!(selection.candidates().next().unwrap().0, expected);
        }
    }

    #[test]
    fn client_hashes_are_stable_and_rendezvous_preserves_unaffected_keys() {
        let ip = pool(Algorithm::IpHash, &[1, 1, 1]);
        let mapped = "::ffff:127.0.0.1".parse().unwrap();
        assert!(
            ip.select(CLIENT, |_| true)
                .candidates()
                .map(|(i, _)| i)
                .eq(ip.select(mapped, |_| true).candidates().map(|(i, _)| i))
        );
        let smaller = pool(Algorithm::ConsistentHash, &[1, 1, 1]);
        let larger = pool(Algorithm::ConsistentHash, &[1, 1, 1, 1]);
        let mut changed = 0;
        for octet in 1..=200 {
            let client = IpAddr::from([192, 0, 2, octet]);
            let old = smaller
                .select(client, |_| true)
                .candidates()
                .next()
                .unwrap()
                .0;
            let order: Vec<_> = larger
                .select(client, |_| true)
                .candidates()
                .map(|(i, _)| i)
                .collect();
            if order[0] != old {
                assert_eq!(order[0], 3);
                changed += 1;
            }
            assert_eq!(
                order
                    .into_iter()
                    .collect::<std::collections::BTreeSet<_>>()
                    .len(),
                4
            );
        }
        assert!((1..200).contains(&changed));
    }
}
