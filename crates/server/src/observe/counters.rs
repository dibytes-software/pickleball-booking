//! Where the counters are kept. The names follow the habits of Prometheus.

use std::sync::OnceLock;

use metrics_exporter_prometheus::{PrometheusBuilder, PrometheusHandle};

/// In seconds. The promises are 0.1, 0.3 and 1 (NFR-2).
const BORDERS: [f64; 9] = [0.01, 0.05, 0.1, 0.2, 0.3, 0.5, 1.0, 3.0, 10.0];

/// One for the whole program. The first call puts it in place.
pub fn handle() -> &'static PrometheusHandle {
    static HANDLE: OnceLock<PrometheusHandle> = OnceLock::new();
    HANDLE.get_or_init(|| {
        PrometheusBuilder::new()
            .set_buckets(&BORDERS)
            .expect("borders")
            .install_recorder()
            .expect("the only place that installs counters")
    })
}
