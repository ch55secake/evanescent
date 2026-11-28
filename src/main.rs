mod budget;
mod catalog;
mod controller;
mod expiry;
mod helm;
mod isolation;
mod stack;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt::init();
    let catalog = catalog::Catalog::from_env()?;
    let isolate_network = isolation::enabled_from_env()?;
    controller::run(kube::Client::try_default().await?, catalog, isolate_network).await;
    Ok(())
}
