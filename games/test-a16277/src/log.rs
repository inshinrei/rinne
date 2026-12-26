/// Prints `err` and exits 1. Used before the subscriber exists.
pub(super) fn fail(err: impl std::fmt::Display) -> ! {
    eprintln!("{err}");
    std::process::exit(1);
}

/// Installs the log subscriber on stderr. `RUST_LOG` overrides `log_filter`, the filter
/// from `rinne.ron`. An unset, empty or blank `RUST_LOG` uses `log_filter`; an invalid one
/// prints a message and uses it too. An empty, blank or invalid `log_filter` prints a
/// message and uses `info`. Color is on only when stderr is a terminal. Runs once, before any
/// other output, and builds each filter once.
pub(super) fn init_logging(log_filter: &str) {
    let filter = match rust_log_directive() {
        Some(directive) => {
            tracing_subscriber::EnvFilter::try_new(&directive).unwrap_or_else(|err| {
                let fallback = config_filter(log_filter);
                eprintln!("RUST_LOG={directive:?} is invalid ({err}); using \"{fallback}\"");
                fallback
            })
        }
        None => config_filter(log_filter),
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

fn config_filter(log_filter: &str) -> tracing_subscriber::EnvFilter {
    let trimmed = log_filter.trim();
    if trimmed.is_empty() {
        eprintln!("log_filter is empty; using \"info\"");
        return tracing_subscriber::EnvFilter::new("info");
    }
    tracing_subscriber::EnvFilter::try_new(trimmed).unwrap_or_else(|err| {
        eprintln!("log_filter {trimmed:?} is invalid ({err}); using \"info\"");
        tracing_subscriber::EnvFilter::new("info")
    })
}
