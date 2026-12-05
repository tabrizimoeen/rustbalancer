use std::{
    net::SocketAddr,
    sync::{Mutex, MutexGuard},
    time::Duration,
};

use tokio::{
    net::TcpStream,
    time::{Instant, MissedTickBehavior, interval_at, timeout},
};

#[derive(Clone, Copy, Debug)]
pub struct Policy {
    pub cooldown: Duration,
    pub active_failures: u32,
    pub passive_failures: u32,
}

#[derive(Clone, Copy, Debug)]
pub enum Observation {
    Active,
    Passive,
}

#[derive(Debug)]
enum Circuit {
    Closed,
    Open { until: Instant },
    HalfOpen,
}

#[derive(Debug)]
struct State {
    circuit: Circuit,
    generation: u64,
    active_failures: u32,
    passive_failures: u32,
}

#[derive(Debug)]
pub struct BackendHealth {
    policy: Policy,
    state: Mutex<State>,
}

impl BackendHealth {
    pub fn new(policy: Policy) -> Self {
        Self {
            policy,
            state: Mutex::new(State {
                circuit: Circuit::Closed,
                generation: 0,
                active_failures: 0,
                passive_failures: 0,
            }),
        }
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|error| error.into_inner())
    }

    pub fn eligible(&self) -> bool {
        match self.state().circuit {
            Circuit::Closed => true,
            Circuit::Open { until } => Instant::now() >= until,
            Circuit::HalfOpen => false,
        }
    }

    pub fn begin(&self, source: Observation) -> Option<Attempt<'_>> {
        let mut state = self.state();
        let trial = match state.circuit {
            Circuit::Closed => false,
            Circuit::Open { until } if Instant::now() >= until => {
                state.circuit = Circuit::HalfOpen;
                true
            }
            Circuit::Open { .. } | Circuit::HalfOpen => return None,
        };
        Some(Attempt {
            health: self,
            generation: state.generation,
            source,
            trial,
            finished: false,
        })
    }

    fn open(&self, state: &mut State) {
        state.circuit = Circuit::Open {
            until: Instant::now() + self.policy.cooldown,
        };
        state.generation = state.generation.wrapping_add(1);
    }

    /// Probe TCP reachability without sending application data.
    pub async fn monitor(
        &self,
        address: SocketAddr,
        start: Instant,
        interval: Duration,
        deadline: Duration,
    ) {
        let mut ticks = interval_at(start, interval);
        ticks.set_missed_tick_behavior(MissedTickBehavior::Skip);
        loop {
            ticks.tick().await;
            if let Some(attempt) = self.begin(Observation::Active) {
                let success = matches!(
                    timeout(deadline, TcpStream::connect(address)).await,
                    Ok(Ok(_))
                );
                if attempt.finish(success) {
                    tracing::info!(%address, healthy = success, "upstream circuit changed by active probe");
                }
            }
        }
    }
}

#[must_use]
pub struct Attempt<'a> {
    health: &'a BackendHealth,
    generation: u64,
    source: Observation,
    trial: bool,
    finished: bool,
}

impl Attempt<'_> {
    /// Returns true if this outcome opened or closed the circuit.
    pub fn finish(mut self, success: bool) -> bool {
        let mut state = self.health.state();
        self.finished = true;
        if state.generation != self.generation {
            return false;
        }
        if self.trial {
            if success {
                state.circuit = Circuit::Closed;
                state.active_failures = 0;
                state.passive_failures = 0;
            } else {
                self.health.open(&mut state);
            }
            return true;
        }
        let (failures, threshold) = match self.source {
            Observation::Active => (
                &mut state.active_failures,
                self.health.policy.active_failures,
            ),
            Observation::Passive => (
                &mut state.passive_failures,
                self.health.policy.passive_failures,
            ),
        };
        if success {
            *failures = 0;
            return false;
        }
        *failures = failures.saturating_add(1);
        if *failures >= threshold {
            self.health.open(&mut state);
            return true;
        }
        false
    }
}

impl Drop for Attempt<'_> {
    fn drop(&mut self) {
        if self.trial && !self.finished {
            let mut state = self.health.state();
            if state.generation == self.generation {
                self.health.open(&mut state);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn health() -> BackendHealth {
        BackendHealth::new(Policy {
            cooldown: Duration::from_secs(10),
            active_failures: 2,
            passive_failures: 2,
        })
    }

    fn expire(health: &BackendHealth) {
        let mut state = health.state();
        assert!(matches!(state.circuit, Circuit::Open { .. }));
        state.circuit = Circuit::Open {
            until: Instant::now(),
        };
    }

    #[test]
    fn separates_thresholds_and_discards_stale_results() {
        let health = health();
        let stale = health.begin(Observation::Passive).unwrap();
        assert!(!health.begin(Observation::Active).unwrap().finish(false));
        assert!(!health.begin(Observation::Passive).unwrap().finish(false));
        assert!(health.eligible());
        assert!(!health.begin(Observation::Active).unwrap().finish(true));
        assert!(health.begin(Observation::Passive).unwrap().finish(false));
        assert!(!stale.finish(true));
        assert!(!health.eligible());
    }

    #[test]
    fn allows_one_half_open_attempt_across_observation_sources() {
        let health = health();
        health.begin(Observation::Active).unwrap().finish(false);
        health.begin(Observation::Active).unwrap().finish(false);
        expire(&health);
        std::thread::scope(|scope| {
            let attempts: Vec<_> = (0..8)
                .map(|_| scope.spawn(|| health.begin(Observation::Passive)))
                .collect();
            let trials: Vec<_> = attempts
                .into_iter()
                .filter_map(|task| task.join().unwrap())
                .collect();
            assert_eq!(trials.len(), 1);
            assert!(health.begin(Observation::Active).is_none());
            assert!(trials.into_iter().next().unwrap().finish(true));
        });
        assert!(health.eligible());
        assert!(!health.begin(Observation::Passive).unwrap().finish(false));
    }

    #[test]
    fn cancelled_and_failed_trials_reopen_the_circuit() {
        let health = health();
        health.begin(Observation::Passive).unwrap().finish(false);
        health.begin(Observation::Passive).unwrap().finish(false);
        expire(&health);
        drop(health.begin(Observation::Active).unwrap());
        assert!(health.begin(Observation::Passive).is_none());
        expire(&health);
        assert!(health.begin(Observation::Passive).unwrap().finish(false));
        assert!(!health.eligible());
    }
}
