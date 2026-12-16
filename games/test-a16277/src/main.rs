use std::path::PathBuf;

use rinne::config::EngineConfig;

#[cfg(feature = "alloc-count")]
#[global_allocator]
static ALLOC: rinne::diag::CountingAlloc = rinne::diag::CountingAlloc;

fn main() {
    let path = match config_path() {
        Ok(path) => path,
        Err(err) => fail(err),
    };
    let loaded = match EngineConfig::load_or_create(&path) {
        Ok(loaded) => loaded,
        Err(err) => fail(err),
    };
    if let Some(warning) = &loaded.warning {
        eprintln!("{warning}");
    }
    init_logging(&loaded.config.log_filter);
    tracing::info!("test-a16277 running on {}", rinne::name());
    tracing::debug!("package version {}", env!("CARGO_PKG_VERSION"));
    let game = TestGame {
        mode: smoke_mode(),
        frames: 0,
        asked: false,
    };
    if let Err(err) = rinne::run(loaded.config, game) {
        fail(err);
    }
}

struct TestGame {
    mode: Smoke,
    frames: u32,
    asked: bool,
}

enum Smoke {
    Stay,
    Close,
    Resize,
    Surface,
}

fn smoke_mode() -> Smoke {
    match std::env::var("RINNE_SMOKE") {
        Ok(value) if value == "1" => Smoke::Close,
        Ok(value) if value == "resize" => Smoke::Resize,
        Ok(value) if value == "surface" => Smoke::Surface,
        _ => Smoke::Stay,
    }
}

impl TestGame {
    fn surface_probe(&self, ctx: &mut rinne::Ctx) -> Result<(), rinne::RinneError> {
        ctx.renderer.draw()?;
        ctx.renderer.draw()?;
        let creations = ctx.renderer.frame_creations();
        tracing::info!("frame_creations {creations}");
        let (w, h) = ctx.renderer.configured_size();
        tracing::info!("configured_before {w}x{h}");
        ctx.renderer.resize((w, h));
        let same = ctx.renderer.frame_creations();
        tracing::info!("same_size_creations {same}");
        ctx.renderer.resize((0, h));
        ctx.renderer.resize((w, 0));
        ctx.renderer.resize((0, 0));
        let (after_w, after_h) = ctx.renderer.configured_size();
        tracing::info!("configured_after {after_w}x{after_h}");
        ctx.renderer.draw()?;
        ctx.request_close();
        Ok(())
    }
}

impl rinne::Game for TestGame {
    fn init(&mut self, ctx: &mut rinne::Ctx) -> Result<(), rinne::RinneError> {
        let scale = ctx.window.scale_factor();
        tracing::info!("scale_factor {scale}");
        let (w, h) = ctx.window.physical_size();
        tracing::info!("physical_size {w}x{h}");
        if matches!(self.mode, Smoke::Surface) {
            self.surface_probe(ctx)?;
        }
        Ok(())
    }

    fn update(&mut self, ctx: &mut rinne::Ctx) {
        match self.mode {
            Smoke::Stay | Smoke::Surface => {}
            Smoke::Close => ctx.request_close(),
            Smoke::Resize => {
                if !self.asked {
                    ctx.window.request_physical_size((800, 600));
                    self.asked = true;
                }
                let (w, h) = ctx.window.physical_size();
                self.frames = self.frames.saturating_add(1);
                if (w, h) == (800, 600) || self.frames >= 180 {
                    tracing::info!("resized {w}x{h}");
                    if (w, h) == (800, 600) {
                        let present_mode = ctx.renderer.present_mode_name();
                        tracing::info!("present_mode {present_mode}");
                        let gpu_creations =
                            ctx.diag.counters[rinne::diag::Counter::GpuCreations as usize] as u32;
                        tracing::info!("gpu_creations {gpu_creations}");
                    }
                    ctx.request_close();
                } else {
                    ctx.window.request_redraw();
                }
            }
        }
    }

    fn shutdown(&mut self, ctx: &mut rinne::Ctx) {
        let _ = ctx;
        tracing::info!("shutdown");
    }
}

/// `rinne.ron` beside the executable, so `cargo run` and a double-click read the same file.
/// `RINNE_CONFIG`, when set and non-empty, names another file; the tests use it.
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

/// Prints `err` and exits 1. Used before the subscriber exists.
fn fail(err: impl std::fmt::Display) -> ! {
    eprintln!("{err}");
    std::process::exit(1);
}

/// Installs the log subscriber on stderr. `RUST_LOG` overrides `log_filter`, the filter
/// from `rinne.ron`. An unset, empty or blank `RUST_LOG` uses `log_filter`; an invalid one
/// prints a message and uses it too. An empty, blank or invalid `log_filter` prints a
/// message and uses `info`. Color is on only when stderr is a terminal. Runs once, before any
/// other output, and builds each filter once.
fn init_logging(log_filter: &str) {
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
