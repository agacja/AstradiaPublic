#[tokio::main]
async fn main() {
    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::INFO)
        .json()
        .init();
    if astradia::runtime::serve().await.is_err() {
        tracing::error!("Private API stopped: configuration or service unavailable");
        std::process::exit(1)
    }
}
