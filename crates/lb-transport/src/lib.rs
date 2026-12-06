use std::{
    future::Future,
    io,
    net::SocketAddr,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
};

use lb_balancing::{Balancer, Selection};
use lb_config::{Config, TcpConfig};
use lb_health::{BackendHealth, Observation, Policy};
use thiserror::Error;
use tokio::{
    io::copy_bidirectional,
    net::{TcpListener, TcpStream},
    task::{JoinError, JoinSet},
    time::{Instant, timeout, timeout_at},
};

#[derive(Debug, Error)]
pub enum ServerError {
    #[error("cannot bind TCP listener at {address}: {source}")]
    Bind {
        address: SocketAddr,
        source: io::Error,
    },
    #[error("TCP accept failed: {0}")]
    Accept(#[source] io::Error),
}

#[derive(Debug, Error)]
enum SessionError {
    #[error("no eligible upstream connection succeeded")]
    NoUpstream,
    #[error("TCP forwarding failed: {0}")]
    Forward(#[from] io::Error),
}

#[derive(Debug, Default)]
pub struct ConnectionStats {
    accepted: AtomicUsize,
    active: AtomicUsize,
    connect_failures: AtomicUsize,
}

impl ConnectionStats {
    pub fn accepted(&self) -> usize {
        self.accepted.load(Ordering::Relaxed)
    }

    pub fn active(&self) -> usize {
        self.active.load(Ordering::Relaxed)
    }

    pub fn connect_failures(&self) -> usize {
        self.connect_failures.load(Ordering::Relaxed)
    }

    fn admit(self: &Arc<Self>) -> Admission {
        self.active.fetch_add(1, Ordering::Relaxed);
        self.accepted.fetch_add(1, Ordering::Relaxed);
        Admission(Arc::clone(self))
    }
}

struct Admission(Arc<ConnectionStats>);

impl Drop for Admission {
    fn drop(&mut self) {
        self.0.active.fetch_sub(1, Ordering::Relaxed);
    }
}

pub struct TcpServer {
    listener: TcpListener,
    config: TcpConfig,
    balancer: Arc<Balancer>,
    stats: Arc<ConnectionStats>,
    health: Option<Arc<[BackendHealth]>>,
}

impl TcpServer {
    pub async fn bind(config: Config) -> Result<Self, ServerError> {
        let (config, registry) = config.into_parts();
        let listener =
            TcpListener::bind(config.listen)
                .await
                .map_err(|source| ServerError::Bind {
                    address: config.listen,
                    source,
                })?;
        let health = config.health.map(|settings| {
            registry
                .entries()
                .iter()
                .map(|_| {
                    BackendHealth::new(Policy {
                        cooldown: settings.cooldown,
                        active_failures: settings.active_failures,
                        passive_failures: settings.passive_failures,
                    })
                })
                .collect()
        });
        Ok(Self {
            listener,
            config,
            balancer: Arc::new(Balancer::new(registry, config.algorithm)),
            stats: Arc::default(),
            health,
        })
    }

    pub fn local_addr(&self) -> io::Result<SocketAddr> {
        self.listener.local_addr()
    }

    pub fn stats(&self) -> Arc<ConnectionStats> {
        Arc::clone(&self.stats)
    }

    pub async fn serve(self, shutdown: impl Future<Output = ()>) -> Result<(), ServerError> {
        let Self {
            listener,
            config,
            balancer,
            stats,
            health,
        } = self;
        let mut probes = JoinSet::new();
        if let (Some(settings), Some(health)) =
            (config.health.filter(|settings| settings.active), &health)
        {
            let start = Instant::now();
            let step = settings.interval / health.len() as u32;
            for (index, backend) in balancer.backends().iter().enumerate() {
                let address = backend.address();
                let health = Arc::clone(health);
                probes.spawn(async move {
                    health[index]
                        .monitor(
                            address,
                            start + step * index as u32,
                            settings.interval,
                            settings.probe_timeout,
                        )
                        .await;
                });
            }
        }
        let mut sessions = JoinSet::new();
        tokio::pin!(shutdown);

        let result = loop {
            tokio::select! {
                biased;
                () = &mut shutdown => break Ok(()),
                Some(result) = probes.join_next(), if !probes.is_empty() => report_join(result),
                Some(result) = sessions.join_next(), if !sessions.is_empty() => report_join(result),
                result = listener.accept(), if sessions.len() < config.max_connections() => {
                    match result {
                        Ok((client, peer)) => {
                            // Assign the starting slot in accept order, including under task reordering.
                            let selection = balancer.select(peer.ip(), |index| {
                                health.as_ref().is_none_or(|health| health[index].eligible())
                            });
                            let health = health.clone();
                            let admission = stats.admit();
                            let deadline = Instant::now() + config.session_timeout;
                            sessions.spawn(async move {
                                let result = timeout_at(deadline, forward(client, config, selection, health.as_deref(), &admission.0)).await;
                                match result {
                                    Ok(Ok((sent, received))) => tracing::debug!(%peer, sent, received, "TCP session closed"),
                                    Ok(Err(error)) => tracing::debug!(%peer, %error, "TCP session failed"),
                                    Err(_) => tracing::debug!(%peer, "TCP session timed out"),
                                }
                            });
                        }
                        Err(error) if matches!(error.kind(), io::ErrorKind::Interrupted | io::ErrorKind::ConnectionAborted | io::ErrorKind::ConnectionReset) => {
                            tracing::debug!(%error, "transient TCP accept error");
                        }
                        Err(error) => break Err(ServerError::Accept(error)),
                    }
                }
            }
        };

        drop(listener);
        probes.shutdown().await;
        if !sessions.is_empty() {
            tracing::info!(sessions = sessions.len(), "draining TCP sessions");
            let drained = timeout(config.drain_timeout, async {
                while let Some(result) = sessions.join_next().await {
                    report_join(result);
                }
            })
            .await;
            if drained.is_err() {
                tracing::warn!(sessions = sessions.len(), "TCP drain deadline reached");
                sessions.abort_all();
                while let Some(result) = sessions.join_next().await {
                    report_join(result);
                }
            }
        }
        tracing::info!(
            accepted = stats.accepted(),
            connect_failures = stats.connect_failures(),
            "TCP listener stopped"
        );
        result
    }
}

fn report_join(result: Result<(), JoinError>) {
    if let Err(error) = result
        && !error.is_cancelled()
    {
        tracing::error!(%error, "TCP session task failed");
    }
}

async fn forward(
    mut client: TcpStream,
    config: TcpConfig,
    selection: Selection,
    health: Option<&[BackendHealth]>,
    stats: &ConnectionStats,
) -> Result<(u64, u64), SessionError> {
    for (index, backend) in selection.candidates() {
        let attempt = match health {
            Some(health) => match health[index].begin(Observation::Passive) {
                Some(attempt) => Some(attempt),
                None => continue,
            },
            None => None,
        };
        let _connection = backend.track_connection();
        let dial = timeout(
            config.connect_timeout,
            TcpStream::connect(backend.address()),
        )
        .await;
        let success = matches!(dial, Ok(Ok(_)));
        if attempt.is_some_and(|attempt| attempt.finish(success)) {
            tracing::info!(
                backend = backend.name(),
                healthy = success,
                "upstream circuit changed by client dial"
            );
        }
        let mut upstream = match dial {
            Ok(Ok(upstream)) => upstream,
            failure => {
                stats.connect_failures.fetch_add(1, Ordering::Relaxed);
                tracing::debug!(backend = backend.name(), address = %backend.address(), error = ?failure, "upstream dial failed");
                continue;
            }
        };
        return Ok(copy_bidirectional(&mut client, &mut upstream).await?);
    }
    Err(SessionError::NoUpstream)
}
