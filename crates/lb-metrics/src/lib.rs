mod transfer;
pub use transfer::{Dial, HistogramSnapshot, Transfer, TransferPart};

use std::{
    fmt::Write,
    sync::atomic::{AtomicU64, Ordering::Relaxed},
};

#[derive(Default)]
pub struct Metrics {
    telemetry: transfer::Telemetry,
    connections: AtomicU64,
    active_connections: AtomicU64,
    requests: AtomicU64,
    awaiting_headers: AtomicU64,
    responses: [AtomicU64; 5],
    rate_limited: AtomicU64,
    reloads: AtomicU64,
    reload_failures: AtomicU64,
}

#[derive(serde::Serialize)]
pub struct Snapshot {
    #[serde(flatten)]
    pub transfer: transfer::TelemetrySnapshot,
    pub connections: u64,
    pub active_connections: u64,
    pub requests: u64,
    pub awaiting_headers: u64,
    pub responses: [u64; 5],
    pub rate_limited: u64,
    pub reloads: u64,
    pub reload_failures: u64,
}

impl Metrics {
    pub fn connection(&self) -> Gauge<'_> {
        self.connections.fetch_add(1, Relaxed);
        Gauge::increment(&self.active_connections)
    }

    pub fn request(&self) -> Gauge<'_> {
        self.requests.fetch_add(1, Relaxed);
        Gauge::increment(&self.awaiting_headers)
    }

    pub fn response(&self, status: u16) {
        if let Some(counter) = self
            .responses
            .get(usize::from(status / 100).wrapping_sub(1))
        {
            counter.fetch_add(1, Relaxed);
        }
    }

    pub fn rate_limited(&self) {
        self.rate_limited.fetch_add(1, Relaxed);
    }

    pub fn reload(&self, success: bool) {
        let counter = if success {
            &self.reloads
        } else {
            &self.reload_failures
        };
        counter.fetch_add(1, Relaxed);
    }

    pub fn snapshot(&self) -> Snapshot {
        Snapshot {
            transfer: self.telemetry.snapshot(),
            connections: self.connections.load(Relaxed),
            active_connections: self.active_connections.load(Relaxed),
            requests: self.requests.load(Relaxed),
            awaiting_headers: self.awaiting_headers.load(Relaxed),
            responses: self
                .responses
                .each_ref()
                .map(|counter| counter.load(Relaxed)),
            rate_limited: self.rate_limited.load(Relaxed),
            reloads: self.reloads.load(Relaxed),
            reload_failures: self.reload_failures.load(Relaxed),
        }
    }
}

impl Snapshot {
    pub fn prometheus(&self) -> String {
        let mut text = String::new();
        for (name, kind, value) in [
            ("http_connections_total", "counter", self.connections),
            ("http_connections_active", "gauge", self.active_connections),
            ("http_requests_total", "counter", self.requests),
            (
                "http_requests_awaiting_headers",
                "gauge",
                self.awaiting_headers,
            ),
            ("http_rate_limited_total", "counter", self.rate_limited),
        ] {
            let _ = writeln!(
                text,
                "# TYPE rustbalancer_{name} {kind}\nrustbalancer_{name} {value}"
            );
        }
        text.push_str("# TYPE rustbalancer_http_responses_total counter\n");
        for (index, count) in self.responses.iter().enumerate() {
            let _ = writeln!(
                text,
                "rustbalancer_http_responses_total{{class=\"{}xx\"}} {count}",
                index + 1
            );
        }
        text.push_str("# TYPE rustbalancer_http_reloads_total counter\n");
        for (result, count) in [("success", self.reloads), ("failure", self.reload_failures)] {
            let _ = writeln!(
                text,
                "rustbalancer_http_reloads_total{{result=\"{result}\"}} {count}"
            );
        }
        text.push_str(&self.transfer.prometheus(""));
        text
    }
}

#[must_use]
pub struct Gauge<'a>(&'a AtomicU64);

impl<'a> Gauge<'a> {
    fn increment(value: &'a AtomicU64) -> Self {
        value.fetch_add(1, Relaxed);
        Self(value)
    }
}

impl Drop for Gauge<'_> {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Relaxed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_counter_types_and_releases_live_gauges() {
        let metrics = Metrics::default();
        let connection = metrics.connection();
        let request = metrics.request();
        metrics.response(502);
        metrics.response(429);
        metrics.rate_limited();
        metrics.reload(false);
        let live = metrics.snapshot();
        assert_eq!(live.active_connections, 1);
        assert_eq!(live.awaiting_headers, 1);
        drop(request);
        drop(connection);
        let wire = metrics.snapshot().prometheus();
        assert!(wire.contains("# TYPE rustbalancer_http_connections_active gauge\nrustbalancer_http_connections_active 0"));
        assert!(wire.contains("rustbalancer_http_requests_awaiting_headers 0"));
        assert!(wire.contains("rustbalancer_http_responses_total{class=\"5xx\"} 1"));
        assert!(wire.contains("rustbalancer_http_rate_limited_total 1"));
        assert!(wire.contains("rustbalancer_http_reloads_total{result=\"failure\"} 1"));
    }
}
