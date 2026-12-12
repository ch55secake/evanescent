use std::sync::{LazyLock, OnceLock};

use axum::{Router, http::header, routing::get};
use evanescent::environment::EphemeralEnvironment;
use kube::runtime::reflector::Store;
use prometheus::{Histogram, IntCounter, TextEncoder, register_histogram, register_int_counter};

static ENVIRONMENTS: OnceLock<Store<EphemeralEnvironment>> = OnceLock::new();
static ACTIVE: LazyLock<prometheus::IntGauge> = LazyLock::new(|| {
    prometheus::register_int_gauge!(
        "evanescent_active_environments",
        "Non-terminating environment requests in the leader cache."
    )
    .unwrap()
});

pub(crate) static CLEANUPS: LazyLock<IntCounter> = LazyLock::new(|| {
    register_int_counter!(
        "evanescent_cleanups_total",
        "Successful finalizer removals."
    )
    .unwrap()
});
pub(crate) static FAILURES: LazyLock<IntCounter> = LazyLock::new(|| {
    register_int_counter!(
        "evanescent_reconcile_failures_total",
        "Failed reconciliations excluding normal namespace deletion waits."
    )
    .unwrap()
});
pub(crate) static DEPLOYMENT: LazyLock<Histogram> = LazyLock::new(|| {
    register_histogram!(
        "evanescent_deployment_duration_seconds",
        "Time in Helm upgrade --install, including failed attempts.",
        vec![0.5, 1., 2., 5., 10., 30., 60., 120., 300., 600.]
    )
    .unwrap()
});

/// Only the elected controller has a watch cache. Leadership loss exits the process.
pub(crate) fn watch(store: Store<EphemeralEnvironment>) {
    let _ = ENVIRONMENTS.set(store);
}

fn render() -> String {
    // Register zero-valued series even on standby replicas.
    LazyLock::force(&CLEANUPS);
    LazyLock::force(&FAILURES);
    LazyLock::force(&DEPLOYMENT);
    let active = ENVIRONMENTS.get().map_or(0, |store| {
        store
            .state()
            .iter()
            .filter(|env| env.metadata.deletion_timestamp.is_none())
            .count()
    });
    ACTIVE.set(active as i64);
    TextEncoder::new()
        .encode_to_string(&prometheus::gather())
        .unwrap()
}

pub(crate) async fn serve() -> std::io::Result<()> {
    let listener = tokio::net::TcpListener::bind("0.0.0.0:9090").await?;
    let app = Router::new().route(
        "/metrics",
        get(async || {
            (
                [(
                    header::CONTENT_TYPE,
                    "text/plain; version=0.0.4; charset=utf-8",
                )],
                render(),
            )
        }),
    );
    axum::serve(listener, app).await
}
