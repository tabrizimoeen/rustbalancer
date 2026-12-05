use std::hint::black_box;

use criterion::{BenchmarkId, Criterion, criterion_group, criterion_main};
use lb_routing::{Protocol, RouteSpec, Router};

fn scenario(route_count: usize) -> Router {
    Router::new(
        (0..route_count)
            .map(|index| RouteSpec {
                host: Some(format!("backend-{index}.local")),
                path_prefix: "/api".into(),
                upstreams: (9081..=9083)
                    .map(|port| ([127, 0, 0, 1], port).into())
                    .collect(),
                protocol: Protocol::Http1,
            })
            .collect(),
    )
    .expect("benchmark configuration is valid")
}

fn routing(criterion: &mut Criterion) {
    let mut group = criterion.benchmark_group("http_route_lookup_and_round_robin");
    for count in [1, 32, 256] {
        let router = scenario(count);
        let host = format!("backend-{}.local", count - 1);
        group.bench_with_input(
            BenchmarkId::from_parameter(count),
            &host,
            |bencher, host| {
                bencher.iter(|| {
                    router
                        .resolve(black_box(host), black_box("/api/items"))
                        .map(|route| black_box(route.select_upstream()))
                });
            },
        );
    }
    group.finish();
}

criterion_group!(benches, routing);
criterion_main!(benches);
