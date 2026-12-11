use criterion::{BenchmarkId, Criterion, criterion_group, criterion_main};
use lb_balancing::Balancer;
use lb_core::{Algorithm, BackendRegistry, BackendSpec};
use std::{hint::black_box, net::IpAddr, sync::Arc, time::Duration};

fn selection(c: &mut Criterion) {
    let client = IpAddr::from([192, 0, 2, 1]);
    let mut group = c.benchmark_group("tcp_selection");
    group
        .sample_size(30)
        .warm_up_time(Duration::from_secs(1))
        .measurement_time(Duration::from_secs(2));
    for count in [3, 32, 256] {
        for (name, algorithm) in [
            ("lc", Algorithm::LeastConnections),
            ("wlc", Algorithm::WeightedLeastConnections),
            ("hash", Algorithm::ConsistentHash),
        ] {
            let registry = BackendRegistry::new(
                (0..count)
                    .map(|i| BackendSpec {
                        name: format!("backend-{i}"),
                        address: ([127, 0, 0, 1], 9000 + i as u16).into(),
                        weight: 1 + (i % 7) as u16,
                    })
                    .collect(),
            )
            .unwrap();
            let balancer = Arc::new(Balancer::new(registry, algorithm));
            let _busy: Vec<_> = balancer
                .backends()
                .iter()
                .enumerate()
                .flat_map(|(i, b)| (0..i % 4).map(move |_| b.track_connection()))
                .collect();
            for all in [false, true] {
                group.bench_with_input(
                    BenchmarkId::new(
                        format!("{name}-{}", if all { "fallback" } else { "first" }),
                        count,
                    ),
                    &all,
                    |b, all| {
                        b.iter(|| {
                            let selection = balancer.select(black_box(client), |_| true);
                            let mut candidates = selection.candidates();
                            if *all {
                                for (index, _) in candidates {
                                    black_box(index);
                                }
                            } else {
                                black_box(candidates.next());
                            }
                        })
                    },
                );
            }
        }
    }
    group.finish();
}
criterion_group!(benches, selection);
criterion_main!(benches);
