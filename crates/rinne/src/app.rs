//! Opens one window and calls the game.

use std::fmt;
use std::time::Instant;

use winit::application::ApplicationHandler;
use winit::event::{DeviceEvent, DeviceId, StartCause, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::window::WindowId;

use crate::camera::CameraRig;
use crate::config::{ConfigError, EngineConfig};
use crate::diag::{Counter, Diagnostics};
use crate::input::{Input, InputFrame};
use crate::mem::Arenas;
use crate::platform::{self, CursorMode, KeyCode, MouseButton, PlatformEvent, RawInput, Window};
use crate::render::{Present, RenderApi, RenderError, RenderFrame, Renderer, extract};
use crate::time::{FixedStepper, Time};
use crate::world::{World, propagate_transforms, store_prev};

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
        rig: CameraRig {
            yaw: 0.0,
            pitch: 0.0,
        },
        captured: false,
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
    rig: CameraRig,
    captured: bool,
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
        let mut ctx = Ctx {
            config,
            window,
            renderer,
            frame,
            mem,
            diag,
            world,
            time: Time::new(120),
            render_api: RenderApi::default(),
            input: Input::default(),
            input_frame: InputFrame::default(),
            close: false,
        };
        if let Err(err) = self.game.init(&mut ctx) {
            self.error = Some(err);
            event_loop.exit();
            return;
        }
        self.rig = CameraRig::from_rotation(ctx.render_api.camera.rot);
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
            let Loop { ctx, captured, .. } = self;
            let Some(ctx) = ctx.as_mut() else {
                return;
            };
            match platform::translate(&event) {
                Some(PlatformEvent::Resized(size)) => {
                    ctx.renderer.resize(size);
                    ctx.window.request_redraw();
                }
                Some(PlatformEvent::Input(raw)) => {
                    ctx.input.handle(&raw);
                    if let Some(on) = cursor_request(*captured, &raw) {
                        let mode = ctx.window.set_cursor_captured(on);
                        *captured = mode != CursorMode::Free;
                    }
                }
                Some(PlatformEvent::Focus(focused)) => {
                    ctx.input.set_focused(focused);
                    if !focused {
                        ctx.window.set_cursor_captured(false);
                    }
                    *captured = captured_after_focus(*captured, focused);
                }
                Some(PlatformEvent::ScaleChanged(_) | PlatformEvent::CloseRequested) | None => {}
            }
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
                    let drops = ctx.renderer.take_overflow_drops();
                    ctx.diag.set(Counter::OverflowDrops, drops as f64);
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

impl<G: Game> Loop<G> {
    fn step_frame(&mut self) {
        let now = Instant::now();
        let Loop {
            game,
            ctx,
            stepper,
            frame_start,
            rig,
            captured,
            ..
        } = self;
        let Some(ctx) = ctx.as_mut() else {
            return;
        };
        let real_dt = match frame_start.replace(now) {
            Some(start) => now.saturating_duration_since(start).as_secs_f64(),
            None => 0.0,
        };
        let rot = rig.aim(*captured, ctx.input.frame_view().look_delta);
        let ticks = stepper.advance(&mut ctx.time, real_dt);
        for _ in 0..ticks {
            ctx.mem.tick.begin();
            ctx.input_frame = ctx.input.latch(rig.yaw, rig.pitch);
            store_prev(&mut ctx.world);
            game.fixed_update(ctx);
            ctx.world.flush();
        }
        ctx.mem.frame.begin();
        game.update(ctx);
        ctx.input.finish_frame();
        propagate_transforms(&mut ctx.world);
        ctx.render_api.camera.rot = rot;
        extract(
            &ctx.world,
            &ctx.render_api,
            ctx.time.alpha,
            &ctx.mem.frame,
            &mut ctx.frame,
        );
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

#[cfg(test)]
mod tests {
    use super::{captured_after_focus, cursor_request, requests_close};
    use crate::diag::{AllocTag, NoAllocGuard, thread_stats};
    use crate::platform::{KeyCode, MouseButton, PadButton, PadEvent, RawInput};
    use winit::dpi::PhysicalSize;
    use winit::event::WindowEvent;

    #[test]
    fn close_request_is_the_only_event_that_shuts_down_and_it_allocates_nothing() {
        let before = thread_stats(AllocTag::Ours);
        let _probe = Vec::<u8>::with_capacity(8);
        let after = thread_stats(AllocTag::Ours);
        assert!(
            after.allocs > before.allocs,
            "CountingAlloc is not installed for this test"
        );

        let close = WindowEvent::CloseRequested;
        let resized = WindowEvent::Resized(PhysicalSize::new(800, 600));
        let redraw = WindowEvent::RedrawRequested;
        let _guard = NoAllocGuard::new("window event");
        assert!(!requests_close(false, &close));
        assert!(requests_close(true, &close));
        assert!(!requests_close(true, &resized));
        assert!(!requests_close(true, &redraw));
    }

    #[test]
    fn focus_loss_clears_capture_and_focus_gain_keeps_it() {
        assert!(!captured_after_focus(true, false));
        assert!(!captured_after_focus(false, false));
        assert!(captured_after_focus(true, true));
        assert!(!captured_after_focus(false, true));
    }

    #[test]
    fn left_press_captures_only_when_free() {
        let press = RawInput::MouseButton {
            button: MouseButton::Left,
            pressed: true,
        };
        assert_eq!(cursor_request(false, &press), Some(true));
        assert_eq!(cursor_request(true, &press), None);
    }

    #[test]
    fn escape_releases_only_when_captured() {
        let press = RawInput::Key {
            code: KeyCode::Escape,
            pressed: true,
        };
        assert_eq!(cursor_request(true, &press), Some(false));
        assert_eq!(cursor_request(false, &press), None);
    }

    #[test]
    fn other_raw_input_leaves_capture_alone() {
        let events = [
            RawInput::MouseButton {
                button: MouseButton::Left,
                pressed: false,
            },
            RawInput::MouseButton {
                button: MouseButton::Right,
                pressed: true,
            },
            RawInput::Key {
                code: KeyCode::Escape,
                pressed: false,
            },
            RawInput::Key {
                code: KeyCode::KeyW,
                pressed: true,
            },
            RawInput::MouseDelta(glam::Vec2::new(3.0, 4.0)),
            RawInput::Wheel(1.0),
            RawInput::Pad(PadEvent::Button {
                button: PadButton::South,
                pressed: true,
            }),
        ];
        for event in events {
            assert_eq!(cursor_request(false, &event), None);
            assert_eq!(cursor_request(true, &event), None);
        }
    }
}
