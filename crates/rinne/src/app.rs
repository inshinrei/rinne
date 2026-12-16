//! Opens one window and calls the game. No fixed step and no render yet.

use std::fmt;
use std::path::PathBuf;

use winit::application::ApplicationHandler;
use winit::event::{StartCause, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::window::WindowId;

use crate::config::{ConfigError, ConfigErrorKind, EngineConfig};
use crate::diag::Diagnostics;
use crate::mem::{Arenas, BudgetFault};
use crate::platform::{self, PlatformEvent, Window};

/// Startup failure. Later tasks add asset, level, render, and bank variants.
#[derive(Debug)]
pub enum RinneError {
    Config(ConfigError),
    Window(String),
}

impl fmt::Display for RinneError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Config(err) => write!(f, "{err}"),
            Self::Window(msg) => write!(f, "{msg}"),
        }
    }
}

impl std::error::Error for RinneError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Config(err) => Some(err),
            Self::Window(_) => None,
        }
    }
}

impl From<ConfigError> for RinneError {
    fn from(err: ConfigError) -> Self {
        Self::Config(err)
    }
}

/// The game the engine calls. Methods other than `init` do nothing unless overridden.
pub trait Game: 'static {
    fn init(&mut self, ctx: &mut Ctx) -> Result<(), RinneError> {
        let _ = ctx;
        Ok(())
    }

    fn fixed_update(&mut self, ctx: &mut Ctx) {
        let _ = ctx;
    }

    fn update(&mut self, ctx: &mut Ctx) {
        let _ = ctx;
    }

    fn shutdown(&mut self, ctx: &mut Ctx) {
        let _ = ctx;
    }
}

/// What the game can touch. `request_close` is the only way to set `close`.
pub struct Ctx {
    pub config: EngineConfig,
    pub window: Window,
    pub mem: Arenas,
    pub diag: Diagnostics,
    close: bool,
}

impl Ctx {
    pub fn request_close(&mut self) {
        self.close = true;
    }
}

/// Checks budgets, opens one window, and runs until close.
///
/// The loop waits. It does not poll. `shutdown` runs once.
pub fn run<G: Game>(config: EngineConfig, game: G) -> Result<(), RinneError> {
    config.budgets.check().map_err(budget_error)?;
    let event_loop = EventLoop::new().map_err(window_error)?;
    let mut app = Loop {
        config: Some(config),
        game,
        ctx: None,
        error: None,
        shut_down: false,
        opened: false,
    };
    event_loop.run_app(&mut app).map_err(window_error)?;
    match app.error {
        Some(err) => Err(err),
        None => Ok(()),
    }
}

fn budget_error(fault: BudgetFault) -> RinneError {
    RinneError::Config(ConfigError {
        path: PathBuf::from("config"),
        line: None,
        col: None,
        kind: ConfigErrorKind::Range,
        msg: fault.to_string(),
    })
}

fn window_error(err: impl fmt::Display) -> RinneError {
    RinneError::Window(err.to_string())
}

struct Loop<G: Game> {
    config: Option<EngineConfig>,
    game: G,
    ctx: Option<Ctx>,
    error: Option<RinneError>,
    shut_down: bool,
    opened: bool,
}

impl<G: Game> ApplicationHandler for Loop<G> {
    fn new_events(&mut self, event_loop: &ActiveEventLoop, _cause: StartCause) {
        event_loop.set_control_flow(ControlFlow::Wait);
    }

    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.opened {
            return;
        }
        self.opened = true;
        let Some(config) = self.config.take() else {
            return;
        };
        let window = match Window::open(event_loop, &config.window) {
            Ok(window) => window,
            Err(err) => {
                self.error = Some(window_error(err));
                event_loop.exit();
                return;
            }
        };
        let mem = Arenas::from_budgets(&config.budgets);
        let diag = Diagnostics::new();
        let mut ctx = Ctx {
            config,
            window,
            mem,
            diag,
            close: false,
        };
        if let Err(err) = self.game.init(&mut ctx) {
            self.error = Some(err);
            event_loop.exit();
            return;
        }
        self.ctx = Some(ctx);
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        _window: WindowId,
        event: WindowEvent,
    ) {
        let close = {
            let Some(ctx) = self.ctx.as_mut() else {
                return;
            };
            match platform::translate(&event) {
                Some(PlatformEvent::Resized(_)) => {
                    let _ = ctx.window.physical_size();
                    false
                }
                Some(PlatformEvent::CloseRequested) => true,
                _ => false,
            }
        };
        if close {
            self.shutdown_once(event_loop);
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        if self.shut_down {
            return;
        }
        let close = {
            let Loop { game, ctx, .. } = self;
            let Some(ctx) = ctx.as_mut() else {
                return;
            };
            game.update(ctx);
            ctx.close
        };
        if close {
            self.shutdown_once(event_loop);
        }
    }
}

impl<G: Game> Loop<G> {
    fn shutdown_once(&mut self, event_loop: &ActiveEventLoop) {
        if self.shut_down {
            return;
        }
        self.shut_down = true;
        {
            let Loop { game, ctx, .. } = self;
            if let Some(ctx) = ctx.as_mut() {
                game.shutdown(ctx);
            }
        }
        event_loop.exit();
    }
}
