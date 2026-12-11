use std::{net::SocketAddr, sync::Arc, time::Duration};

use lb_config::Config;
use lb_transport::{ConnectionStats, ServerError, TcpServer};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpSocket, TcpStream},
    sync::oneshot,
    task::{JoinHandle, yield_now},
    time::timeout,
};

const WAIT: Duration = Duration::from_secs(5);

struct Proxy {
    address: SocketAddr,
    stats: Arc<ConnectionStats>,
    shutdown: oneshot::Sender<()>,
    task: JoinHandle<Result<(), ServerError>>,
}

impl Proxy {
    async fn start(backends: &[SocketAddr], limit: usize, session_ms: u64, drain_ms: u64) -> Self {
        Self::start_with(backends, limit, session_ms, drain_ms, "").await
    }

    async fn start_with(
        backends: &[SocketAddr],
        limit: usize,
        session_ms: u64,
        drain_ms: u64,
        health: &str,
    ) -> Self {
        let mut text = format!(
            "[tcp]\nlisten = '127.0.0.1:0'\nmax_connections = {limit}\nconnect_timeout_ms = 250\nsession_timeout_ms = {session_ms}\ndrain_timeout_ms = {drain_ms}\n"
        );
        text.push_str(health);
        for (index, address) in backends.iter().enumerate() {
            text.push_str(&format!(
                "[[backends]]\nname = 'b{index}'\naddress = '{address}'\n"
            ));
        }
        let server = TcpServer::bind(Config::parse(&text).unwrap())
            .await
            .unwrap();
        let address = server.local_addr().unwrap();
        let stats = server.stats();
        let (shutdown, signal) = oneshot::channel();
        let task = tokio::spawn(server.serve(async {
            let _ = signal.await;
        }));
        Self {
            address,
            stats,
            shutdown,
            task,
        }
    }

    async fn connect(&self) -> TcpStream {
        timeout(WAIT, TcpStream::connect(self.address))
            .await
            .unwrap()
            .unwrap()
    }

    async fn stop(self) {
        self.shutdown.send(()).unwrap();
        join(self.task).await;
    }
}

async fn join(task: JoinHandle<Result<(), ServerError>>) {
    timeout(WAIT, task).await.unwrap().unwrap().unwrap();
}

async fn backend() -> TcpListener {
    TcpListener::bind("127.0.0.1:0").await.unwrap()
}

async fn accept(listener: &TcpListener) -> TcpStream {
    timeout(WAIT, listener.accept()).await.unwrap().unwrap().0
}

async fn read_to_end(stream: &mut TcpStream) -> Vec<u8> {
    let mut data = Vec::new();
    timeout(WAIT, stream.read_to_end(&mut data))
        .await
        .unwrap()
        .unwrap();
    data
}

async fn wait_closed(address: SocketAddr) {
    timeout(WAIT, async {
        while TcpStream::connect(address).await.is_ok() {
            yield_now().await;
        }
    })
    .await
    .unwrap();
}

#[tokio::test]
async fn rotates_across_three_backends_and_preserves_client_half_close() {
    let backends = [backend().await, backend().await, backend().await];
    let addresses = backends
        .each_ref()
        .map(|listener| listener.local_addr().unwrap());
    let proxy = Proxy::start(&addresses, 16, 10_000, 500).await;

    for index in [0_u8, 1, 2, 0, 1, 2] {
        let mut client = proxy.connect().await;
        let mut upstream = accept(&backends[usize::from(index)]).await;
        // A transfer larger than the forwarding buffers takes place concurrently.
        let payload = vec![index; 128 * 1024];
        let exchange = async {
            client.write_all(&payload).await.unwrap();
            client.shutdown().await.unwrap();
            assert_eq!(read_to_end(&mut client).await, [index]);
        };
        let respond = async {
            assert_eq!(read_to_end(&mut upstream).await, payload);
            upstream.write_all(&[index]).await.unwrap();
            upstream.shutdown().await.unwrap();
        };
        timeout(WAIT, async {
            tokio::join!(exchange, respond);
        })
        .await
        .unwrap();
    }
    let stats = Arc::clone(&proxy.stats);
    proxy.stop().await;
    assert_eq!(stats.active(), 0);
    assert_eq!(stats.accepted(), 6);
    assert_eq!(stats.connect_failures(), 0);
}

#[tokio::test]
async fn refused_connect_falls_through_and_upstream_can_half_close_first() {
    let offline = TcpSocket::new_v4().unwrap();
    offline.bind("127.0.0.1:0".parse().unwrap()).unwrap();
    let healthy = backend().await;
    let proxy = Proxy::start(
        &[offline.local_addr().unwrap(), healthy.local_addr().unwrap()],
        4,
        10_000,
        500,
    )
    .await;
    let mut client = proxy.connect().await;
    let mut upstream = accept(&healthy).await;
    assert_eq!(proxy.stats.connect_failures(), 1);

    upstream.write_all(b"ready").await.unwrap();
    upstream.shutdown().await.unwrap();
    assert_eq!(read_to_end(&mut client).await, b"ready");
    client.write_all(b"still writable").await.unwrap();
    client.shutdown().await.unwrap();
    assert_eq!(read_to_end(&mut upstream).await, b"still writable");
    proxy.stop().await;
}

#[tokio::test]
async fn ranked_algorithms_preserve_dial_fallback_and_passive_health_skips() {
    use lb_balancing::Balancer;

    for name in [
        "least_connections",
        "weighted_least_connections",
        "consistent_hash",
    ] {
        let offline = TcpSocket::new_v4().unwrap();
        offline.bind("127.0.0.1:0".parse().unwrap()).unwrap();
        let healthy = backend().await;
        let (config, registry) = Config::parse(&format!(
            "[tcp]\nlisten = '127.0.0.1:0'\nalgorithm = '{name}'\n\
             [[backends]]\nname = 'b0'\naddress = '{}'\n\
             [[backends]]\nname = 'b1'\naddress = '{}'\n",
            offline.local_addr().unwrap(),
            healthy.local_addr().unwrap(),
        ))
        .unwrap()
        .into_parts();
        let balancer = Arc::new(Balancer::new(registry, config.algorithm));
        let first = balancer
            .select("127.0.0.1".parse().unwrap(), |_| true)
            .candidates()
            .next()
            .unwrap()
            .0;
        let mut addresses = [healthy.local_addr().unwrap(); 2];
        addresses[first] = offline.local_addr().unwrap();
        let proxy = Proxy::start_with(
            &addresses,
            4,
            10_000,
            500,
            &format!("algorithm = '{name}'\n[health]\nactive = false\npassive_failures = 1\ncooldown_ms = 60000\n"),
        )
        .await;
        for _ in 0..4 {
            let mut client = proxy.connect().await;
            let mut upstream = accept(&healthy).await;
            upstream.write_all(b"ready").await.unwrap();
            upstream.shutdown().await.unwrap();
            assert_eq!(read_to_end(&mut client).await, b"ready");
            client.write_all(b"after half-close").await.unwrap();
            client.shutdown().await.unwrap();
            assert_eq!(read_to_end(&mut upstream).await, b"after half-close");
        }
        assert_eq!(proxy.stats.connect_failures(), 1, "{name}");
        let stats = Arc::clone(&proxy.stats);
        proxy.stop().await;
        assert_eq!(stats.accepted(), 4);
        assert_eq!(stats.active(), 0);
    }
}

#[tokio::test]
async fn applies_backpressure_until_capacity_becomes_available() {
    let upstream_listener = backend().await;
    let proxy = Proxy::start(&[upstream_listener.local_addr().unwrap()], 1, 10_000, 500).await;
    let first = proxy.connect().await;
    let mut first_upstream = accept(&upstream_listener).await;
    let second = proxy.connect().await;
    assert!(
        timeout(Duration::from_millis(100), upstream_listener.accept())
            .await
            .is_err()
    );
    assert_eq!(proxy.stats.active(), 1);
    assert_eq!(proxy.stats.accepted(), 1);

    drop(first);
    first_upstream.shutdown().await.unwrap();
    let _second_upstream = accept(&upstream_listener).await;
    assert_eq!(proxy.stats.accepted(), 2);
    drop(second);
    proxy.stop().await;
}

#[tokio::test]
async fn session_deadline_closes_silent_connections() {
    let listener = backend().await;
    let proxy = Proxy::start(&[listener.local_addr().unwrap()], 2, 500, 500).await;
    let mut client = proxy.connect().await;
    let mut upstream = accept(&listener).await;
    assert!(read_to_end(&mut client).await.is_empty());
    assert!(read_to_end(&mut upstream).await.is_empty());
    let stats = Arc::clone(&proxy.stats);
    proxy.stop().await;
    assert_eq!(stats.active(), 0);
}

#[tokio::test]
async fn shutdown_stops_accepting_and_finishes_an_active_session() {
    let listener = backend().await;
    let proxy = Proxy::start(&[listener.local_addr().unwrap()], 4, 10_000, 3000).await;
    let mut client = proxy.connect().await;
    let mut upstream = accept(&listener).await;
    proxy.shutdown.send(()).unwrap();
    wait_closed(proxy.address).await;
    client.write_all(b"during drain").await.unwrap();
    client.shutdown().await.unwrap();
    assert_eq!(read_to_end(&mut upstream).await, b"during drain");
    upstream.write_all(b"done").await.unwrap();
    upstream.shutdown().await.unwrap();
    assert_eq!(read_to_end(&mut client).await, b"done");
    join(proxy.task).await;
    assert_eq!(proxy.stats.active(), 0);
}

#[tokio::test]
async fn drain_deadline_cancels_stuck_sessions_and_releases_accounting() {
    let listener = backend().await;
    let proxy = Proxy::start(&[listener.local_addr().unwrap()], 4, 10_000, 50).await;
    let mut client = proxy.connect().await;
    let mut upstream = accept(&listener).await;
    let stats = Arc::clone(&proxy.stats);
    assert_eq!(stats.active(), 1);
    proxy.stop().await;
    assert_eq!(stats.active(), 0);
    assert!(read_to_end(&mut client).await.is_empty());
    assert!(read_to_end(&mut upstream).await.is_empty());
}

#[tokio::test]
async fn passive_circuit_skips_a_backend_after_the_threshold() {
    let offline = TcpSocket::new_v4().unwrap();
    offline.bind("127.0.0.1:0".parse().unwrap()).unwrap();
    let healthy = backend().await;
    let proxy = Proxy::start_with(
        &[offline.local_addr().unwrap(), healthy.local_addr().unwrap()],
        4,
        10_000,
        500,
        "[health]\nactive = false\npassive_failures = 1\ncooldown_ms = 60000\n",
    )
    .await;
    for _ in 0..4 {
        let client = proxy.connect().await;
        let mut upstream = accept(&healthy).await;
        drop(client);
        assert!(read_to_end(&mut upstream).await.is_empty());
    }
    assert_eq!(proxy.stats.connect_failures(), 1);
    proxy.stop().await;
}

#[tokio::test]
async fn active_probe_skips_and_then_restores_a_backend() {
    let offline = TcpSocket::new_v4().unwrap();
    offline.bind("127.0.0.1:0".parse().unwrap()).unwrap();
    let address = offline.local_addr().unwrap();
    let healthy = backend().await;
    let proxy = Proxy::start_with(
        &[address, healthy.local_addr().unwrap()],
        4, 10_000, 500,
        "[health]\ninterval_ms = 200\nprobe_timeout_ms = 100\nactive_failures = 1\ncooldown_ms = 60000\n",
    ).await;
    // The healthy probe is staggered after the refused probe to the first address.
    let mut probe = accept(&healthy).await;
    assert!(read_to_end(&mut probe).await.is_empty());
    let restored = offline.listen(16).unwrap();
    let mut client = proxy.connect().await;
    client.write_all(b"first").await.unwrap();
    client.shutdown().await.unwrap();
    assert_eq!(accept_payload(&healthy).await, b"first");
    assert_eq!(proxy.stats.connect_failures(), 0);
    assert!(
        timeout(Duration::from_millis(100), restored.accept())
            .await
            .is_err()
    );
    proxy.stop().await;

    // A separate pool with a short cooldown verifies background recovery before any client dials.
    let offline = TcpSocket::new_v4().unwrap();
    offline.bind("127.0.0.1:0".parse().unwrap()).unwrap();
    let proxy = Proxy::start_with(
        &[offline.local_addr().unwrap(), healthy.local_addr().unwrap()],
        4, 10_000, 500,
        "[health]\ninterval_ms = 200\nprobe_timeout_ms = 100\nactive_failures = 1\ncooldown_ms = 250\n",
    ).await;
    let mut probe = accept(&healthy).await;
    assert!(read_to_end(&mut probe).await.is_empty());
    let restored = offline.listen(16).unwrap();
    let mut recovery_probe = accept(&restored).await;
    assert!(read_to_end(&mut recovery_probe).await.is_empty());
    let mut client = proxy.connect().await;
    client.write_all(b"recovered").await.unwrap();
    client.shutdown().await.unwrap();
    assert_eq!(accept_payload(&restored).await, b"recovered");
    assert_eq!(proxy.stats.connect_failures(), 0);
    proxy.stop().await;
}

// Active health probes open and close a stream without application data.
async fn accept_payload(listener: &TcpListener) -> Vec<u8> {
    timeout(WAIT, async {
        loop {
            let mut upstream = listener.accept().await.unwrap().0;
            let data = read_to_end(&mut upstream).await;
            if !data.is_empty() {
                return data;
            }
        }
    })
    .await
    .unwrap()
}
