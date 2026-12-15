use std::path::PathBuf;

use rinne::config::EngineConfig;

fn main() {
    let path = match config_path() {
        Ok(path) => path,
        Err(err) => fail(err),
    };
    let config = match EngineConfig::load_or_create(&path) {
        Ok(config) => config,
        Err(err) => fail(err),
    };
    init_logging(&config.log_filter);
    tracing::info!("test-a16277 running on {}", rinne::name());
    tracing::debug!("package version {}", env!("CARGO_PKG_VERSION"));
}

fn config_path() -> Result<PathBuf, String> {
    if let Ok(path) = std::env::var("RINNE_CONFIG")
        && !path.is_empty()
    {
        return Ok(PathBuf::from(path));
    }
    let exe = std::env::current_exe().map_err(|err| err.to_string())?;
    match exe.parent() {
        Some(dir) => Ok(dir.join("rinne.ron")),
        None => Err(format!("no parent directory for {}", exe.display())),
    }
}

fn fail(err: impl std::fmt::Display) -> ! {
    eprintln!("{err}");
    std::process::exit(1);
}

fn init_logging(log_filter: &str) {
    let filter = match rust_log_directive() {
        Some(directive) => match tracing_subscriber::EnvFilter::try_new(&directive) {
            Ok(filter) => filter,
            Err(err) => {
                let fallback = config_directive(log_filter);
                eprintln!("RUST_LOG={directive:?} is invalid ({err}); using {fallback:?}");
                tracing_subscriber::EnvFilter::new(fallback)
            }
        },
        None => tracing_subscriber::EnvFilter::new(config_directive(log_filter)),
    };
    tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_writer(std::io::stderr)
        .with_ansi(std::io::IsTerminal::is_terminal(&std::io::stderr()))
        .init();
}

fn rust_log_directive() -> Option<String> {
    std::env::var("RUST_LOG")
        .ok()
        .filter(|value| !value.trim().is_empty())
}

fn config_directive(log_filter: &str) -> String {
    let trimmed = log_filter.trim();
    if trimmed.is_empty() {
        eprintln!("log_filter is empty; using \"info\"");
        return "info".to_string();
    }
    if let Err(err) = tracing_subscriber::EnvFilter::try_new(trimmed) {
        eprintln!("log_filter {trimmed:?} is invalid ({err}); using \"info\"");
        return "info".to_string();
    }
    trimmed.to_string()
}
