use std::sync::Arc;

use glam::Vec2;
use serde::{Deserialize, Serialize};
use winit::dpi::PhysicalSize;
use winit::event::WindowEvent;
use winit::event_loop::ActiveEventLoop;

use crate::config::WindowConfig;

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
        self.inner.request_redraw();
    }

    pub fn raw(&self) -> Arc<winit::window::Window> {
        Arc::clone(&self.inner)
    }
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
            if event.repeat {
                return None;
            }
            let winit::keyboard::PhysicalKey::Code(code) = event.physical_key else {
                return None;
            };
            let pressed = event.state == winit::event::ElementState::Pressed;
            Some(PlatformEvent::Input(RawInput::Key {
                code: key_code(code)?,
                pressed,
            }))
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
        KeyCode, MouseButton, PlatformEvent, RawInput, fullscreen_mode, translate, translate_device,
    };
    use crate::diag::{AllocTag, NoAllocGuard, thread_stats};
    use std::mem::{align_of, offset_of, size_of};
    use winit::dpi::PhysicalSize;
    use winit::event::{
        DeviceEvent, DeviceId, ElementState, KeyEvent, MouseScrollDelta, TouchPhase, WindowEvent,
    };
    use winit::keyboard::{Key, KeyLocation, NativeKey, PhysicalKey};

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
        let key = keyboard_input(winit::keyboard::KeyCode::KeyW, true, false);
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
            translate(&key),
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
        let press = keyboard_input(winit::keyboard::KeyCode::KeyW, true, false);
        assert_eq!(
            translate(&press),
            Some(PlatformEvent::Input(RawInput::Key {
                code: KeyCode::KeyW,
                pressed: true,
            }))
        );
        let repeat = keyboard_input(winit::keyboard::KeyCode::KeyW, true, true);
        assert_eq!(translate(&repeat), None);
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

    fn keyboard_input(code: winit::keyboard::KeyCode, pressed: bool, repeat: bool) -> WindowEvent {
        WindowEvent::KeyboardInput {
            device_id: DeviceId::dummy(),
            event: key_event(
                |sample: &KeyEvent| sample.text.clone(),
                code,
                pressed,
                repeat,
            ),
            is_synthetic: false,
        }
    }

    fn key_event<T: Default>(
        _text: fn(&KeyEvent) -> T,
        code: winit::keyboard::KeyCode,
        pressed: bool,
        repeat: bool,
    ) -> KeyEvent {
        struct Extra<T> {
            text_with_all_modifiers: T,
            key_without_modifiers: Key,
        }
        struct Mirror<T> {
            physical_key: PhysicalKey,
            logical_key: Key,
            text: T,
            location: KeyLocation,
            state: ElementState,
            repeat: bool,
            platform_specific: Extra<T>,
        }

        let unidentified = Key::Unidentified(NativeKey::Unidentified);
        let mirror = Mirror {
            physical_key: PhysicalKey::Code(code),
            logical_key: unidentified.clone(),
            text: T::default(),
            location: KeyLocation::Standard,
            state: if pressed {
                ElementState::Pressed
            } else {
                ElementState::Released
            },
            repeat,
            platform_specific: Extra {
                text_with_all_modifiers: T::default(),
                key_without_modifiers: unidentified,
            },
        };
        let _ = (
            &mirror.platform_specific.text_with_all_modifiers,
            &mirror.platform_specific.key_without_modifiers,
        );
        assert_eq!(size_of::<Mirror<T>>(), size_of::<KeyEvent>());
        assert_eq!(align_of::<Mirror<T>>(), align_of::<KeyEvent>());
        assert_eq!(
            offset_of!(Mirror<T>, physical_key),
            offset_of!(KeyEvent, physical_key)
        );
        assert_eq!(
            offset_of!(Mirror<T>, logical_key),
            offset_of!(KeyEvent, logical_key)
        );
        assert_eq!(offset_of!(Mirror<T>, text), offset_of!(KeyEvent, text));
        assert_eq!(
            offset_of!(Mirror<T>, location),
            offset_of!(KeyEvent, location)
        );
        assert_eq!(offset_of!(Mirror<T>, state), offset_of!(KeyEvent, state));
        assert_eq!(offset_of!(Mirror<T>, repeat), offset_of!(KeyEvent, repeat));
        // SAFETY: size, align, and the public field offsets match `KeyEvent`. The private tail is
        // `text_with_all_modifiers` then `key_without_modifiers` on macOS and Linux, same as `Extra`.
        let mirror = std::mem::ManuallyDrop::new(mirror);
        unsafe { std::ptr::read((&*mirror as *const Mirror<T>).cast::<KeyEvent>()) }
    }
}
