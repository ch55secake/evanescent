mod budget;
mod catalog;
mod controller;
mod diagnostics;
mod expiry;
mod helm;
mod routes;
mod stack;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt::init();
    let catalog = catalog::Catalog::from_env()?;
    controller::run(kube::Client::try_default().await?, catalog).await;
    Ok(())
}
