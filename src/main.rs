mod budget;
mod catalog;
mod controller;
mod diagnostics;
mod expiry;
mod helm;
mod isolation;
mod leader;
mod metrics;
mod routes;
mod stack;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt::init();
    let isolate_network = isolation::enabled_from_env()?;
    let identity = std::env::var("EVANESCENT_POD_UID")?;
    if identity.is_empty() {
        return Err(std::io::Error::other("EVANESCENT_POD_UID must not be empty").into());
    }
    let client = kube::Client::try_default().await?;
    let leases = kube::Api::namespaced(client.clone(), "evanescent-system");
    tokio::select! {
        result = leader::run(leases, &identity, controller::run(client, isolate_network)) => result?,
        result = metrics::serve() => result?,
    }
    Ok(())
}
