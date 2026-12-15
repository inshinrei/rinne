fn main() {
    init_logging("info");
    tracing::info!("test-a16277 running on {}", rinne::name());
    tracing::debug!("package version {}", env!("CARGO_PKG_VERSION"));
}

fn init_logging(filter: &str) {
    let from_env = std::env::var("RUST_LOG");
    let directive = from_env.as_deref().unwrap_or(filter);
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::new(directive))
        .init();
}
