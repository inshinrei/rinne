fn main() {
    init_logging("info");
    tracing::info!("test-a16277 running on {}", rinne::name());
    tracing::debug!("package version {}", env!("CARGO_PKG_VERSION"));
}

/// Installs the log subscriber on stderr. `RUST_LOG` overrides `default`; an unset, empty
/// or invalid `RUST_LOG` uses `default`. Color is on only when stderr is a terminal.
/// Runs once, before any other output.
fn init_logging(default: &str) {
    let from_env = std::env::var("RUST_LOG")
        .ok()
        .filter(|s| !s.trim().is_empty());
    let filter = match from_env.as_deref() {
        Some(directive) => {
            tracing_subscriber::EnvFilter::try_new(directive).unwrap_or_else(|err| {
                eprintln!("RUST_LOG={directive:?} is invalid ({err}); using {default:?}");
                tracing_subscriber::EnvFilter::new(default)
            })
        }
        None => tracing_subscriber::EnvFilter::new(default),
    };
    tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_writer(std::io::stderr)
        .with_ansi(std::io::IsTerminal::is_terminal(&std::io::stderr()))
        .init();
}
