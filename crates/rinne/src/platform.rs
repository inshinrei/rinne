use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use glam::Vec2;
use serde::{Deserialize, Serialize};
use winit::dpi::PhysicalSize;
use winit::event::WindowEvent;
use winit::event_loop::ActiveEventLoop;
use winit::window::CursorGrabMode;

use crate::config::WindowConfig;

static REDRAW: AtomicBool = AtomicBool::new(false);

pub(crate) fn take_redraw() -> bool {
    REDRAW.swap(false, Ordering::Relaxed)
}

pub(crate) fn redraw_pending() -> bool {
    REDRAW.load(Ordering::Relaxed)
}

pub struct Window {
    inner: Arc<winit::window::Window>,
}

impl Window {
    pub(crate) fn open(
        event_loop: &ActiveEventLoop,
        config: &WindowConfig,
    ) -> Result<Self, winit::error::OsError> {
        let attributes = winit::window::Window::default_attributes()
            .with_title(config.title.clone())
            .with_inner_size(PhysicalSize::new(config.size.0, config.size.1))
            .with_fullscreen(fullscreen_mode(config.fullscreen));
        let inner = event_loop.create_window(attributes)?;
        Ok(Self {
            inner: Arc::new(inner),
        })
    }

    pub fn physical_size(&self) -> (u32, u32) {
        let size = self.inner.inner_size();
        (size.width, size.height)
    }

    pub fn scale_factor(&self) -> f64 {
        self.inner.scale_factor()
    }

    pub fn request_physical_size(&self, size: (u32, u32)) {
        let _ = self
            .inner
            .request_inner_size(PhysicalSize::new(size.0, size.1));
    }

    pub fn request_redraw(&self) {
        // winit macOS `mem::take`s the redraw list, so each request allocates.
        REDRAW.store(true, Ordering::Relaxed);
    }

    pub fn set_cursor_captured(&mut self, on: bool) -> CursorMode {
        if !on {
            let _ = self.inner.set_cursor_grab(CursorGrabMode::None);
            self.inner.set_cursor_visible(true);
            return CursorMode::Free;
        }
        self.inner.set_cursor_visible(false);
        if self.inner.set_cursor_grab(CursorGrabMode::Locked).is_ok() {
            tracing::info!("cursor Locked");
            return CursorMode::Locked;
        }
        if self.inner.set_cursor_grab(CursorGrabMode::Confined).is_ok() {
            tracing::info!("cursor Confined");
            return CursorMode::Confined;
        }
        self.inner.set_cursor_visible(true);
        tracing::info!("cursor Free");
        CursorMode::Free
    }

    pub fn raw(&self) -> Arc<winit::window::Window> {
        Arc::clone(&self.inner)
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum CursorMode {
    Locked,
    Confined,
    Free,
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub enum PlatformEvent {
    Resized((u32, u32)),
    ScaleChanged(f64),
    Focus(bool),
    CloseRequested,
    Input(RawInput),
}

const _: () = assert!(std::mem::size_of::<PlatformEvent>() <= 24);
const _: () = assert!(std::mem::size_of::<RawInput>() <= 16);

macro_rules! key_codes {
    ($($name:ident),* $(,)?) => {
        #[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
        #[repr(u8)]
        pub enum KeyCode {
            $($name,)*
        }

        fn key_code(code: winit::keyboard::KeyCode) -> Option<KeyCode> {
            match code {
                $(winit::keyboard::KeyCode::$name => Some(KeyCode::$name),)*
                _ => None,
            }
        }

        const _: () = assert!([$(KeyCode::$name),*].len() <= 128);
    };
}

key_codes! {
    KeyA, KeyB, KeyC, KeyD, KeyE, KeyF, KeyG, KeyH, KeyI, KeyJ, KeyK, KeyL, KeyM, KeyN, KeyO,
    KeyP, KeyQ, KeyR, KeyS, KeyT, KeyU, KeyV, KeyW, KeyX, KeyY, KeyZ, Digit0, Digit1, Digit2,
    Digit3, Digit4, Digit5, Digit6, Digit7, Digit8, Digit9, F1, F2, F3, F4, F5, F6, F7, F8, F9,
    F10, F11, F12, Space, Escape, Enter, Tab, Backspace, ShiftLeft, ShiftRight, ControlLeft,
    ControlRight, AltLeft, AltRight, SuperLeft, SuperRight, ArrowUp, ArrowDown, ArrowLeft,
    ArrowRight, Minus, Equal, Backquote, BracketLeft, BracketRight, Backslash, Semicolon, Quote,
    Comma, Period, Slash,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum MouseButton {
    Left,
    Right,
    Middle,
    Back,
    Forward,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PadButton {
    South,
    East,
    West,
    North,
    LeftBumper,
    RightBumper,
    LeftTrigger,
    RightTrigger,
    LeftThumb,
    RightThumb,
    Select,
    Start,
    DPadUp,
    DPadDown,
    DPadLeft,
    DPadRight,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Stick {
    Left,
    Right,
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub enum PadEvent {
    Button { button: PadButton, pressed: bool },
    Stick { stick: Stick, axis: Vec2 },
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub enum RawInput {
    Key { code: KeyCode, pressed: bool },
    MouseButton { button: MouseButton, pressed: bool },
    MouseDelta(Vec2),
    Wheel(f32),
    Pad(PadEvent),
}

fn fullscreen_mode(fullscreen: bool) -> Option<winit::window::Fullscreen> {
    if fullscreen {
        Some(winit::window::Fullscreen::Borderless(None))
    } else {
        None
    }
}

pub(crate) fn translate(event: &WindowEvent) -> Option<PlatformEvent> {
    match event {
        WindowEvent::Resized(size) => Some(PlatformEvent::Resized((size.width, size.height))),
        WindowEvent::ScaleFactorChanged { scale_factor, .. } => {
            Some(PlatformEvent::ScaleChanged(*scale_factor))
        }
        WindowEvent::Focused(focused) => Some(PlatformEvent::Focus(*focused)),
        WindowEvent::CloseRequested => Some(PlatformEvent::CloseRequested),
        WindowEvent::KeyboardInput { event, .. } => {
            translate_key(event.physical_key, event.state, event.repeat)
        }
        WindowEvent::MouseInput { state, button, .. } => {
            let button = match button {
                winit::event::MouseButton::Left => MouseButton::Left,
                winit::event::MouseButton::Right => MouseButton::Right,
                winit::event::MouseButton::Middle => MouseButton::Middle,
                winit::event::MouseButton::Back => MouseButton::Back,
                winit::event::MouseButton::Forward => MouseButton::Forward,
                winit::event::MouseButton::Other(_) => return None,
            };
            let pressed = *state == winit::event::ElementState::Pressed;
            Some(PlatformEvent::Input(RawInput::MouseButton {
                button,
                pressed,
            }))
        }
        WindowEvent::MouseWheel { delta, .. } => {
            let y = match delta {
                winit::event::MouseScrollDelta::LineDelta(_, y) => *y,
                winit::event::MouseScrollDelta::PixelDelta(pos) => pos.y as f32,
            };
            Some(PlatformEvent::Input(RawInput::Wheel(y)))
        }
        _ => None,
    }
}

fn translate_key(
    key: winit::keyboard::PhysicalKey,
    state: winit::event::ElementState,
    repeat: bool,
) -> Option<PlatformEvent> {
    if repeat {
        return None;
    }
    let winit::keyboard::PhysicalKey::Code(code) = key else {
        return None;
    };
    let pressed = state == winit::event::ElementState::Pressed;
    Some(PlatformEvent::Input(RawInput::Key {
        code: key_code(code)?,
        pressed,
    }))
}

pub(crate) fn translate_device(event: &winit::event::DeviceEvent) -> Option<PlatformEvent> {
    match event {
        winit::event::DeviceEvent::MouseMotion { delta: (x, y) } => Some(PlatformEvent::Input(
            RawInput::MouseDelta(Vec2::new(*x as f32, *y as f32)),
        )),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::{
        KeyCode, MouseButton, PlatformEvent, RawInput, fullscreen_mode, translate,
        translate_device, translate_key,
    };
    use crate::diag::{AllocTag, NoAllocGuard, thread_stats};
    use winit::dpi::PhysicalSize;
    use winit::event::{
        DeviceEvent, DeviceId, ElementState, MouseScrollDelta, TouchPhase, WindowEvent,
    };
    use winit::keyboard::{NativeKeyCode, PhysicalKey};

    #[test]
    fn translate_resized_focused_and_close_allocates_nothing() {
        let before = thread_stats(AllocTag::Ours);
        let _probe = Vec::<u8>::with_capacity(8);
        let after = thread_stats(AllocTag::Ours);
        assert!(
            after.allocs > before.allocs,
            "CountingAlloc is not installed for this test"
        );

        let resized = WindowEvent::Resized(PhysicalSize::new(800, 600));
        let focused = WindowEvent::Focused(false);
        let close = WindowEvent::CloseRequested;
        let mouse = WindowEvent::MouseInput {
            device_id: DeviceId::dummy(),
            state: ElementState::Pressed,
            button: winit::event::MouseButton::Left,
        };
        let wheel = WindowEvent::MouseWheel {
            device_id: DeviceId::dummy(),
            delta: MouseScrollDelta::LineDelta(0.0, 1.0),
            phase: TouchPhase::Moved,
        };
        let motion = DeviceEvent::MouseMotion { delta: (1.0, -2.0) };
        let _guard = NoAllocGuard::new("translate");
        assert_eq!(
            translate(&resized),
            Some(PlatformEvent::Resized((800, 600)))
        );
        assert_eq!(translate(&focused), Some(PlatformEvent::Focus(false)));
        assert_eq!(translate(&close), Some(PlatformEvent::CloseRequested));
        assert_eq!(
            translate_key(
                PhysicalKey::Code(winit::keyboard::KeyCode::KeyW),
                ElementState::Pressed,
                false,
            ),
            Some(PlatformEvent::Input(RawInput::Key {
                code: KeyCode::KeyW,
                pressed: true,
            }))
        );
        assert_eq!(
            translate(&mouse),
            Some(PlatformEvent::Input(RawInput::MouseButton {
                button: MouseButton::Left,
                pressed: true,
            }))
        );
        assert_eq!(
            translate(&wheel),
            Some(PlatformEvent::Input(RawInput::Wheel(1.0)))
        );
        assert_eq!(
            translate_device(&motion),
            Some(PlatformEvent::Input(RawInput::MouseDelta(glam::Vec2::new(
                1.0, -2.0
            ))))
        );
    }

    #[test]
    fn key_w_press_is_a_raw_key_and_a_repeat_is_ignored() {
        let key_w = Some(PlatformEvent::Input(RawInput::Key {
            code: KeyCode::KeyW,
            pressed: true,
        }));
        assert_eq!(
            translate_key(
                PhysicalKey::Code(winit::keyboard::KeyCode::KeyW),
                ElementState::Pressed,
                false,
            ),
            key_w
        );
        assert_eq!(
            translate_key(
                PhysicalKey::Code(winit::keyboard::KeyCode::KeyW),
                ElementState::Pressed,
                true,
            ),
            None
        );
        assert_eq!(
            translate_key(
                PhysicalKey::Unidentified(NativeKeyCode::Unidentified),
                ElementState::Pressed,
                false,
            ),
            None
        );
    }

    #[test]
    fn mouse_motion_is_one_mouse_delta() {
        let motion = DeviceEvent::MouseMotion {
            delta: (3.5, -4.25),
        };
        assert_eq!(
            translate_device(&motion),
            Some(PlatformEvent::Input(RawInput::MouseDelta(glam::Vec2::new(
                3.5, -4.25
            ))))
        );
        assert_eq!(translate_device(&DeviceEvent::Added), None);
    }

    #[test]
    fn fullscreen_mode_is_borderless_or_windowed() {
        assert_eq!(
            fullscreen_mode(true),
            Some(winit::window::Fullscreen::Borderless(None))
        );
        assert_eq!(fullscreen_mode(false), None);
    }
}
