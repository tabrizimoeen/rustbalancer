use std::{
    fmt::Write,
    sync::{
        Arc,
        atomic::{AtomicU8, AtomicU64, Ordering::Relaxed},
    },
    time::{Duration, Instant},
};

use crate::Metrics;

const BOUNDS: [f64; 12] = [
    0.001, 0.005, 0.01, 0.025, 0.05, 0.1, 0.25, 0.5, 1.0, 5.0, 30.0, 120.0,
];

#[derive(Default)]
struct Histogram {
    bins: [AtomicU64; 13],
    micros: AtomicU64,
}

#[derive(serde::Serialize)]
pub struct HistogramSnapshot {
    pub buckets: [u64; 13],
    pub sum_seconds: f64,
    pub count: u64,
}

impl Histogram {
    fn observe(&self, elapsed: Duration) {
        let seconds = elapsed.as_secs_f64();
        let slot = BOUNDS
            .iter()
            .position(|bound| seconds <= *bound)
            .unwrap_or(BOUNDS.len());
        self.bins[slot].fetch_add(1, Relaxed);
        self.micros.fetch_add(
            elapsed.as_micros().min(u128::from(u64::MAX)) as u64,
            Relaxed,
        );
    }
    fn snapshot(&self) -> HistogramSnapshot {
        let mut total = 0;
        let buckets = self.bins.each_ref().map(|bin| {
            total += bin.load(Relaxed);
            total
        });
        HistogramSnapshot {
            buckets,
            sum_seconds: self.micros.load(Relaxed) as f64 / 1e6,
            count: total,
        }
    }
}

#[derive(Default)]
pub(crate) struct Telemetry {
    active: AtomicU64,
    outcomes: [AtomicU64; 4],
    capacity_rejected: AtomicU64,
    headers: Histogram,
    transfers: Histogram,
    dials: Histogram,
    dial_errors: AtomicU64,
    dial_canceled: AtomicU64,
}

#[derive(serde::Serialize)]
pub struct TelemetrySnapshot {
    pub transfers_active: u64,
    pub transfers_completed: u64,
    pub transfers_canceled: u64,
    pub transfers_failed: u64,
    pub transfers_timed_out: u64,
    pub capacity_rejected: u64,
    pub header_seconds: HistogramSnapshot,
    pub transfer_seconds: HistogramSnapshot,
    pub dial_seconds: HistogramSnapshot,
    pub dial_errors: u64,
    pub dial_canceled: u64,
}

impl Telemetry {
    pub(crate) fn snapshot(&self) -> TelemetrySnapshot {
        TelemetrySnapshot {
            transfers_active: self.active.load(Relaxed),
            transfers_completed: self.outcomes[0].load(Relaxed),
            transfers_canceled: self.outcomes[1].load(Relaxed),
            transfers_failed: self.outcomes[2].load(Relaxed),
            transfers_timed_out: self.outcomes[3].load(Relaxed),
            capacity_rejected: self.capacity_rejected.load(Relaxed),
            header_seconds: self.headers.snapshot(),
            transfer_seconds: self.transfers.snapshot(),
            dial_seconds: self.dials.snapshot(),
            dial_errors: self.dial_errors.load(Relaxed),
            dial_canceled: self.dial_canceled.load(Relaxed),
        }
    }
}

impl TelemetrySnapshot {
    pub fn prometheus(&self, labels: &str) -> String {
        let mut text = String::new();
        for (name, kind, value) in [
            ("transfers_active", "gauge", self.transfers_active),
            (
                "transfers_completed_total",
                "counter",
                self.transfers_completed,
            ),
            (
                "transfers_canceled_total",
                "counter",
                self.transfers_canceled,
            ),
            ("transfers_failed_total", "counter", self.transfers_failed),
            (
                "transfers_timed_out_total",
                "counter",
                self.transfers_timed_out,
            ),
            ("capacity_rejected_total", "counter", self.capacity_rejected),
            ("dial_errors_total", "counter", self.dial_errors),
            ("dial_canceled_total", "counter", self.dial_canceled),
        ] {
            if !labels.is_empty() && name.starts_with("dial_") {
                continue;
            }
            if labels.is_empty() {
                let _ = writeln!(text, "# TYPE rustbalancer_http_{name} {kind}");
            }
            let _ = writeln!(text, "rustbalancer_http_{name}{{{labels}}} {value}");
        }
        for (name, histogram) in [
            ("header_seconds", &self.header_seconds),
            ("transfer_seconds", &self.transfer_seconds),
            ("dial_seconds", &self.dial_seconds),
        ] {
            if !labels.is_empty() && name == "dial_seconds" {
                continue;
            }
            if labels.is_empty() {
                let _ = writeln!(text, "# TYPE rustbalancer_http_{name} histogram");
            }
            let separator = if labels.is_empty() { "" } else { "," };
            for (index, value) in histogram.buckets.iter().enumerate() {
                let bound = BOUNDS
                    .get(index)
                    .map_or_else(|| "+Inf".into(), ToString::to_string);
                let _ = writeln!(
                    text,
                    "rustbalancer_http_{name}_bucket{{{labels}{separator}le=\"{bound}\"}} {value}"
                );
            }
            let _ = writeln!(
                text,
                "rustbalancer_http_{name}_sum{{{labels}}} {}\nrustbalancer_http_{name}_count{{{labels}}} {}",
                histogram.sum_seconds, histogram.count
            );
        }
        text
    }
}

impl Metrics {
    pub fn observe_headers(&self, elapsed: Duration) {
        self.telemetry.headers.observe(elapsed);
    }
    pub fn capacity_rejected(&self) {
        self.telemetry.capacity_rejected.fetch_add(1, Relaxed);
    }
    pub fn transfer(self: &Arc<Self>, backend: Option<Arc<Metrics>>) -> Arc<Transfer> {
        self.telemetry.active.fetch_add(1, Relaxed);
        if let Some(backend) = &backend {
            backend.telemetry.active.fetch_add(1, Relaxed);
        }
        Arc::new(Transfer {
            global: self.clone(),
            backend,
            started: Instant::now(),
            outcome: AtomicU8::new(0),
        })
    }
    pub fn dial(self: &Arc<Self>) -> Dial {
        Dial {
            metrics: self.clone(),
            started: Instant::now(),
            outcome: 1,
        }
    }
}

/// One admitted request; shared by upload, download and upgraded tunnel.
pub struct Transfer {
    global: Arc<Metrics>,
    backend: Option<Arc<Metrics>>,
    started: Instant,
    outcome: AtomicU8,
}

impl Transfer {
    pub fn failed(&self) {
        self.outcome.fetch_max(2, Relaxed);
    }
    pub fn timed_out(&self) {
        self.outcome.fetch_max(3, Relaxed);
    }
    pub fn backend_headers(&self, elapsed: Duration) {
        if let Some(backend) = &self.backend {
            backend.observe_headers(elapsed);
        }
    }
    pub fn part(self: &Arc<Self>, complete: bool) -> TransferPart {
        TransferPart {
            transfer: self.clone(),
            complete,
        }
    }
}

impl Drop for Transfer {
    fn drop(&mut self) {
        for metrics in std::iter::once(&self.global).chain(self.backend.iter()) {
            metrics.telemetry.outcomes[usize::from(self.outcome.load(Relaxed))]
                .fetch_add(1, Relaxed);
            metrics.telemetry.transfers.observe(self.started.elapsed());
            metrics.telemetry.active.fetch_sub(1, Relaxed);
        }
    }
}

/// Dropping an unfinished part records cancellation; failures take precedence.
pub struct TransferPart {
    transfer: Arc<Transfer>,
    complete: bool,
}

impl TransferPart {
    pub fn sibling(&self) -> Self {
        Self {
            transfer: self.transfer.clone(),
            complete: false,
        }
    }
    pub fn complete(&mut self) {
        self.complete = true;
    }
    pub fn failed(&mut self) {
        self.transfer.failed();
        self.complete = true;
    }
    pub fn timed_out(&mut self) {
        self.transfer.timed_out();
        self.complete = true;
    }
}
impl Drop for TransferPart {
    fn drop(&mut self) {
        if !self.complete {
            self.transfer.outcome.fetch_max(1, Relaxed);
        }
    }
}

pub struct Dial {
    metrics: Arc<Metrics>,
    started: Instant,
    outcome: u8,
}
impl Dial {
    pub fn finish(&mut self, success: bool) {
        self.outcome = if success { 0 } else { 2 };
    }
}
impl Drop for Dial {
    fn drop(&mut self) {
        self.metrics.telemetry.dials.observe(self.started.elapsed());
        match self.outcome {
            1 => {
                self.metrics.telemetry.dial_canceled.fetch_add(1, Relaxed);
            }
            2 => {
                self.metrics.telemetry.dial_errors.fetch_add(1, Relaxed);
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn terminal_accounting_waits_for_both_streams_and_counts_once() {
        let metrics = Arc::new(Metrics::default());
        let transfer = metrics.transfer(None);
        let mut upload = transfer.part(false);
        let mut download = transfer.part(false);
        drop(transfer);
        upload.complete();
        drop(upload);
        assert_eq!(metrics.snapshot().transfer.transfers_active, 1);
        download.complete();
        drop(download);
        let snapshot = metrics.snapshot();
        assert_eq!(snapshot.transfer.transfers_active, 0);
        assert_eq!(snapshot.transfer.transfers_completed, 1);
        assert_eq!(snapshot.transfer.transfer_seconds.count, 1);
    }
    #[test]
    fn cancellation_and_timeout_have_distinct_terminal_outcomes() {
        let metrics = Arc::new(Metrics::default());
        drop(metrics.transfer(None).part(false));
        let transfer = metrics.transfer(None);
        let mut part = transfer.part(false);
        part.failed();
        transfer.timed_out();
        drop(part);
        drop(transfer);
        let snapshot = metrics.snapshot();
        assert_eq!(snapshot.transfer.transfers_active, 0);
        assert_eq!(snapshot.transfer.transfers_canceled, 1);
        assert_eq!(snapshot.transfer.transfers_failed, 0);
        assert_eq!(snapshot.transfer.transfers_timed_out, 1);
    }
    #[test]
    fn histogram_is_cumulative_and_dial_drop_is_cancellation() {
        let metrics = Arc::new(Metrics::default());
        metrics.observe_headers(Duration::from_millis(5));
        metrics.observe_headers(Duration::from_secs(121));
        drop(metrics.dial());
        let snapshot = metrics.snapshot();
        assert_eq!(snapshot.transfer.header_seconds.buckets[0], 0);
        assert_eq!(snapshot.transfer.header_seconds.buckets[1], 1);
        assert_eq!(snapshot.transfer.header_seconds.buckets[12], 2);
        assert_eq!(snapshot.transfer.dial_canceled, 1);
        assert!(
            snapshot
                .prometheus()
                .contains("header_seconds_bucket{le=\"+Inf\"} 2")
        );
    }
}
