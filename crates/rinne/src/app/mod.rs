//! Opens one window and calls the game.

use std::fmt;
#[cfg(debug_assertions)]
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

use winit::application::ApplicationHandler;
use winit::event::{DeviceEvent, DeviceId, StartCause, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::window::WindowId;

use crate::camera::{ensure, update_camera};
use crate::config::{ConfigError, EngineConfig};
use crate::diag::latch_scope as scope;
use crate::diag::{Counter, Diagnostics};
use crate::input::{Input, InputFrame};
use crate::mem::Arenas;
use crate::physics::PhysicsWorld;
use crate::platform::{self, KeyCode, MouseButton, PlatformEvent, RawInput, Window};
use crate::render::{CameraView, Present, RenderApi, RenderError, RenderFrame, Renderer};
use crate::time::{FixedStepper, Time};
use crate::world::{World, propagate_transforms};

mod glue;
mod overlay;
mod phases;
#[cfg(test)]
mod tests;

#[derive(Debug)]
pub enum RinneError {
    Config(ConfigError),
    Window(String),
    Render(RenderError),
    Level(String),
}

impl fmt::Display for RinneError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Config(err) => write!(f, "{err}"),
            Self::Window(msg) => write!(f, "{msg}"),
            Self::Render(err) => write!(f, "{err}"),
            Self::Level(msg) => write!(f, "{msg}"),
        }
    }
}

impl std::error::Error for RinneError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Config(err) => Some(err),
            Self::Window(_) | Self::Level(_) => None,
            Self::Render(err) => Some(err),
        }
    }
}

impl From<RenderError> for RinneError {
    fn from(err: RenderError) -> Self {
        Self::Render(err)
    }
}

impl From<ConfigError> for RinneError {
    fn from(err: ConfigError) -> Self {
        Self::Config(err)
    }
}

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

    fn ui(&mut self, ctx: &mut Ctx, egui: &egui::Context) {
        let _ = (ctx, egui);
    }

    fn shutdown(&mut self, ctx: &mut Ctx) {
        let _ = ctx;
    }
}

pub struct Ctx {
    pub config: EngineConfig,
    pub window: Window,
    pub renderer: Renderer,
    pub frame: RenderFrame,
    pub mem: Arenas,
    pub diag: Diagnostics,
    pub world: World,
    pub physics: PhysicsWorld,
    pub time: Time,
    pub render_api: RenderApi,
    pub input: Input,
    pub input_frame: InputFrame,
    #[cfg(feature = "parkour")]
    pub tuning: crate::parkour::TuningFile,
    close: bool,
    debug_overlay: bool,
}

impl Ctx {
    pub fn request_close(&mut self) {
        self.close = true;
    }

    pub fn show_debug_overlay(&mut self) {
        self.debug_overlay = true;
    }
}

/// The loop waits. It does not poll. `shutdown` runs once.
pub fn run<G: Game>(config: EngineConfig, game: G) -> Result<(), RinneError> {
    config
        .budgets
        .check()
        .map_err(|fault| config_range(fault.field, fault.value))?;
    config
        .window
        .check()
        .map_err(|(field, value)| config_range(field, value))?;
    let event_loop = EventLoop::new().map_err(window_error)?;
    let mut app = Loop {
        config: Some(config),
        game,
        ctx: None,
        error: None,
        shut_down: false,
        opened: false,
        stepper: FixedStepper::new(8),
        frame_start: None,
        captured: false,
        ui: crate::ui::DebugUi::default(),
        egui: overlay::Host::new(),
        #[cfg(debug_assertions)]
        feed_step: glue::initial_feed(),
    };
    event_loop.run_app(&mut app).map_err(window_error)?;
    match app.error {
        Some(err) => Err(err),
        None => Ok(()),
    }
}

fn config_range(field: &str, value: u32) -> RinneError {
    RinneError::Config(crate::config::range_fault("config", field, value))
}

fn requests_close(ready: bool, event: &WindowEvent) -> bool {
    ready && platform::translate(event) == Some(PlatformEvent::CloseRequested)
}

fn window_error(err: impl fmt::Display) -> RinneError {
    RinneError::Window(err.to_string())
}

fn captured_after_focus(captured: bool, focused: bool) -> bool {
    focused && captured
}

fn capture_request(ui_visible: bool, captured: bool, event: &RawInput) -> Option<bool> {
    if ui_visible {
        None
    } else {
        cursor_request(captured, event)
    }
}

fn cursor_request(captured: bool, event: &RawInput) -> Option<bool> {
    match *event {
        RawInput::MouseButton {
            button: MouseButton::Left,
            pressed: true,
        } if !captured => Some(true),
        RawInput::Key {
            code: KeyCode::Escape,
            pressed: true,
        } if captured => Some(false),
        _ => None,
    }
}

struct Loop<G: Game> {
    config: Option<EngineConfig>,
    game: G,
    ctx: Option<Ctx>,
    error: Option<RinneError>,
    shut_down: bool,
    opened: bool,
    stepper: FixedStepper,
    frame_start: Option<Instant>,
    captured: bool,
    ui: crate::ui::DebugUi,
    egui: overlay::Host,
    #[cfg(debug_assertions)]
    feed_step: u8,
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
        let renderer = match Renderer::new(&window, &config) {
            Ok(renderer) => renderer,
            Err(err) => {
                self.error = Some(RinneError::Render(err));
                event_loop.exit();
                return;
            }
        };
        window.request_redraw();
        let world = World::with_capacity(&config.budgets);
        let physics = PhysicsWorld::with_capacity(&config.budgets);
        let mem = Arenas::from_budgets(&config.budgets);
        let diag = Diagnostics::new();
        let mut frame = RenderFrame::with_capacity(config.budgets.max_draw_items as usize);
        frame.draws.freeze();
        let render_api = RenderApi::from_budgets(&config.budgets);
        let mut ctx = Ctx {
            config,
            window,
            renderer,
            frame,
            mem,
            diag,
            world,
            physics,
            time: Time::new(120),
            render_api,
            input: Input::default(),
            input_frame: InputFrame::default(),
            #[cfg(feature = "parkour")]
            tuning: crate::parkour::TuningFile::memory(crate::parkour::Tunables::default()),
            close: false,
            debug_overlay: false,
        };
        if let Err(err) = self.game.init(&mut ctx) {
            self.error = Some(err);
            event_loop.exit();
            return;
        }
        ensure(&mut ctx.world, ctx.render_api.camera.rot);
        self.ctx = Some(ctx);
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        _window: WindowId,
        event: WindowEvent,
    ) {
        if requests_close(self.ctx.is_some(), &event) {
            self.shutdown_once(event_loop);
            return;
        }
        #[cfg(debug_assertions)]
        let phases_window = phases_device_once(self, event_loop);
        let redraw = {
            let allow_focus = self.allow_focus();
            let visible = self.ui.visible;
            let Loop {
                ctx,
                captured,
                egui,
                ..
            } = self;
            let Some(ctx) = ctx.as_mut() else {
                return;
            };
            let scale = ctx.window.scale_factor() as f32;
            {
                scope!("frame.events");
                if let Some(event) = platform::translate(&event) {
                    glue::dispatch(ctx, captured, allow_focus, event, visible);
                }
                #[cfg(debug_assertions)]
                if phases_window {
                    tracing::info!("window_ns {}", crate::diag::now_ns());
                }
            }
            let redraw = matches!(event, WindowEvent::RedrawRequested);
            if !redraw {
                egui.on_window(&event, visible, *captured, scale);
            }
            redraw
        };
        if redraw {
            self.present_frame(event_loop);
        }
    }

    fn device_event(
        &mut self,
        _event_loop: &ActiveEventLoop,
        _device_id: DeviceId,
        event: DeviceEvent,
    ) {
        let Some(ctx) = self.ctx.as_mut() else {
            return;
        };
        if let Some(PlatformEvent::Input(raw)) = platform::translate_device(&event) {
            scope!("frame.events");
            ctx.input.handle(&raw);
            #[cfg(debug_assertions)]
            if PHASES_DEVICE.load(Ordering::Relaxed) {
                tracing::info!("device_ns {}", crate::diag::now_ns());
            }
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        if self.shut_down {
            return;
        }
        if platform::take_redraw() {
            self.present_frame(event_loop);
        }
        if self.shut_down {
            return;
        }
        if self.ctx.as_ref().is_some_and(|ctx| ctx.close) {
            self.shutdown_once(event_loop);
            return;
        }
        if platform::redraw_pending() {
            event_loop.set_control_flow(ControlFlow::Poll);
        } else {
            event_loop.set_control_flow(ControlFlow::Wait);
        }
    }
}

#[cfg(debug_assertions)]
static PHASES_DEVICE: AtomicBool = AtomicBool::new(false);

#[cfg(debug_assertions)]
fn phases_device_once<G: Game>(app: &mut Loop<G>, event_loop: &ActiveEventLoop) -> bool {
    static DONE: AtomicBool = AtomicBool::new(false);
    if DONE.load(Ordering::Relaxed) || app.ctx.is_none() {
        return false;
    }
    let phases = std::env::var("RINNE_SMOKE").ok().as_deref() == Some("phases");
    DONE.store(true, Ordering::Relaxed);
    if !phases {
        return false;
    }
    PHASES_DEVICE.store(true, Ordering::Relaxed);
    app.device_event(
        event_loop,
        DeviceId::dummy(),
        DeviceEvent::MouseMotion { delta: (3.0, -4.0) },
    );
    PHASES_DEVICE.store(false, Ordering::Relaxed);
    true
}

fn frame_camera(world: &mut World, time: &Time, camera: &mut CameraView) {
    propagate_transforms(world);
    update_camera(world, time.alpha, camera);
}

impl<G: Game> Loop<G> {
    fn present_frame(&mut self, event_loop: &ActiveEventLoop) {
        {
            let visible = self.ui.visible;
            let captured = self.captured;
            let Loop { ctx, egui, .. } = self;
            if let Some(ctx) = ctx.as_mut() {
                let scale = ctx.window.scale_factor() as f32;
                egui.on_window(&WindowEvent::RedrawRequested, visible, captured, scale);
            }
        }
        if self.ctx.as_ref().is_some_and(|ctx| ctx.close) {
            self.shutdown_once(event_loop);
            return;
        }
        self.step_frame();
        if self.ctx.as_ref().is_some_and(|ctx| ctx.close) {
            self.shutdown_once(event_loop);
            return;
        }
        let redraw_error = {
            scope!("frame");
            {
                let Loop {
                    game,
                    ctx,
                    ui,
                    egui,
                    stepper,
                    ..
                } = self;
                if let Some(ctx) = ctx.as_mut() {
                    overlay::paint(egui, ui, game, ctx, stepper);
                }
            }
            let Some(ctx) = self.ctx.as_mut() else {
                return;
            };
            let drawn = {
                scope!("render.encode");
                ctx.renderer.draw(&ctx.frame)
            };
            match drawn {
                Ok(present) => {
                    if present == Present::Outdated {
                        ctx.renderer.reconfigure(ctx.window.physical_size());
                    }
                    {
                        scope!("frame.diag");
                        let creations = ctx.renderer.take_creations();
                        ctx.diag.set(Counter::GpuCreations, creations as f64);
                        let gpu_drops = ctx.renderer.take_overflow_drops();
                        let cpu_drops = ctx.render_api.debug.take_drops();
                        let line_count = ctx.renderer.debug_line_count();
                        ctx.diag.set(
                            Counter::OverflowDrops,
                            gpu_drops.saturating_add(cpu_drops) as f64,
                        );
                        ctx.diag.set(Counter::DebugLines, line_count as f64);
                        ctx.diag
                            .set(Counter::ArenaTickHigh, ctx.mem.tick.high_water() as f64);
                        ctx.diag
                            .set(Counter::ArenaFrameHigh, ctx.mem.frame.high_water() as f64);
                        ctx.diag
                            .set(Counter::DrawCalls, ctx.renderer.draw_calls() as f64);
                        ctx.diag
                            .set(Counter::Instances, ctx.renderer.instances() as f64);
                        ctx.diag
                            .set(Counter::RingUsedPct, ctx.renderer.ring_used_pct());
                    }
                    if present == Present::Timeout || present == Present::Outdated {
                        ctx.window.request_redraw();
                    }
                    None
                }
                Err(err) => Some(err),
            }
        };
        if let Some(err) = redraw_error {
            self.error = Some(RinneError::Render(err));
            self.shutdown_once(event_loop);
        }
    }

    fn allow_focus(&self) -> bool {
        #[cfg(debug_assertions)]
        {
            self.feed_step == 0
        }
        #[cfg(not(debug_assertions))]
        {
            true
        }
    }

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
