//! Opens one window and calls the game.

use std::fmt;
use std::time::Instant;

use winit::application::ApplicationHandler;
use winit::event::{DeviceEvent, DeviceId, StartCause, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::window::WindowId;

use crate::camera::{aim, ensure, update_camera};
use crate::config::{ConfigError, EngineConfig};
use crate::diag::{Counter, Diagnostics};
use crate::input::{Input, InputFrame};
use crate::mem::Arenas;
use crate::platform::{self, KeyCode, MouseButton, PlatformEvent, RawInput, Window};
use crate::render::{CameraView, Present, RenderApi, RenderError, RenderFrame, Renderer, extract};
use crate::time::{FixedStepper, Time};
use crate::world::{World, propagate_transforms, store_prev};

mod glue;
mod overlay;
#[cfg(test)]
mod tests;

#[derive(Debug)]
pub enum RinneError {
    Config(ConfigError),
    Window(String),
    Render(RenderError),
}

impl fmt::Display for RinneError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Config(err) => write!(f, "{err}"),
            Self::Window(msg) => write!(f, "{msg}"),
            Self::Render(err) => write!(f, "{err}"),
        }
    }
}

impl std::error::Error for RinneError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Config(err) => Some(err),
            Self::Window(_) => None,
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
    pub time: Time,
    pub render_api: RenderApi,
    pub input: Input,
    pub input_frame: InputFrame,
    #[cfg(feature = "parkour")]
    pub tuning: crate::parkour::TuningFile,
    close: bool,
}

impl Ctx {
    pub fn request_close(&mut self) {
        self.close = true;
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
            time: Time::new(120),
            render_api,
            input: Input::default(),
            input_frame: InputFrame::default(),
            #[cfg(feature = "parkour")]
            tuning: crate::parkour::TuningFile::memory(crate::parkour::Tunables::default()),
            close: false,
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
            if let Some(event) = platform::translate(&event) {
                glue::dispatch(ctx, captured, allow_focus, event, visible);
            }
            egui.on_window(&event, visible, *captured, scale);
            matches!(event, WindowEvent::RedrawRequested)
        };
        if !redraw {
            return;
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
        let redraw_error = {
            let Some(ctx) = self.ctx.as_mut() else {
                return;
            };
            match ctx.renderer.draw(&ctx.frame) {
                Ok(present) => {
                    if present == Present::Outdated {
                        ctx.renderer.reconfigure(ctx.window.physical_size());
                    }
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
            ctx.input.handle(&raw);
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        if self.shut_down {
            return;
        }
        if self.ctx.as_ref().is_some_and(|ctx| ctx.close) {
            self.shutdown_once(event_loop);
        }
    }
}

fn frame_camera(world: &mut World, time: &Time, camera: &mut CameraView) {
    propagate_transforms(world);
    update_camera(world, time.alpha, camera);
}

impl<G: Game> Loop<G> {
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

    fn step_frame(&mut self) {
        let now = Instant::now();
        let Loop {
            game,
            ctx,
            stepper,
            frame_start,
            captured,
            ui,
            #[cfg(debug_assertions)]
            feed_step,
            ..
        } = self;
        let Some(ctx) = ctx.as_mut() else {
            return;
        };
        #[cfg(debug_assertions)]
        let fed = *feed_step;
        #[cfg(debug_assertions)]
        if (1..=7).contains(&fed) {
            *feed_step = glue::take_feed(fed, ctx, captured);
        }
        #[cfg(debug_assertions)]
        if fed == 8 {
            *feed_step = 9;
        }
        #[cfg(debug_assertions)]
        if fed == 9 {
            glue::click_for_overlay(ctx, captured, false);
            *feed_step = 10;
        }
        let real_dt = match frame_start.replace(now) {
            Some(start) => now.saturating_duration_since(start).as_secs_f64(),
            None => 0.0,
        };
        ctx.diag.record_frame(real_dt as f32);
        let show = ui.visible;
        overlay::apply_debug(&mut ctx.input, ui, &mut ctx.time, stepper);
        if ui.visible && !show {
            ctx.window.set_cursor_captured(false);
            *captured = false;
            tracing::info!("overlay_opened {}", u8::from(*captured));
        }
        #[cfg(debug_assertions)]
        if fed == 10 && ui.visible {
            glue::click_for_overlay(ctx, captured, ui.visible);
            *feed_step = 0;
        }
        ctx.render_api.debug.begin_frame(real_dt as f32);
        let look = ctx.input.frame_view().look_delta;
        let (yaw, pitch) = aim(&mut ctx.world, *captured, look);
        let ticks = stepper.advance(&mut ctx.time, real_dt);
        #[cfg(feature = "parkour")]
        if ctx.tuning.poll() {
            ui.clear_tuning_dirty();
        }
        for _ in 0..ticks {
            ctx.mem.tick.begin();
            ctx.input_frame = ctx.input.latch(yaw, pitch);
            store_prev(&mut ctx.world);
            game.fixed_update(ctx);
            ctx.world.flush();
        }
        ctx.mem.frame.begin();
        game.update(ctx);
        ctx.input.finish_frame();
        frame_camera(&mut ctx.world, &ctx.time, &mut ctx.render_api.camera);
        #[cfg(debug_assertions)]
        if (1..=7).contains(&fed) {
            glue::log_sample(fed, yaw, ctx);
        }
        extract(
            &ctx.world,
            &ctx.render_api,
            ctx.time.alpha,
            &ctx.mem.frame,
            &mut ctx.frame,
        );
        crate::render::Renderer::load_lines(&mut ctx.renderer, ctx.render_api.debug.lines());
        ctx.world.flush();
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
