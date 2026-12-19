# module: platform (windowing)

Layer L0. Depends on: winit, gilrs. Status: APPROVED 2026-12-14 (see decisions.md). Signatures below the shipped note are still sketches.

R-010 ships `Window` (`physical_size`, `scale_factor`, `request_physical_size`, `request_redraw`, `raw`) and `PlatformEvent` with `Resized`, `ScaleChanged`, `Focus`, and `CloseRequested`. A translator maps those four from `&winit::event::WindowEvent` and ignores the rest. `size_of::<PlatformEvent>() <= 24` is asserted in `platform.rs`. It is not a performance.md §4.1 row. `WindowConfig` is defined in config.md so `config` does not import this module. No `Input` variant (R-022), no cursor grab, and no gilrs in this task. Shipped `WindowConfig` is `title` and `size`. `vsync` and `fullscreen` arrive in R-011.

R-011 (main `64824d1`, PR #15) opens the window with `Fullscreen::Borderless(None)` when `WindowConfig.fullscreen` is on, and windowed otherwise. `vsync` is read by the renderer, not by platform. `Window` and `PlatformEvent` are unchanged.

R-022 (main `ec5c748`, PR #22) adds `PlatformEvent::Input(RawInput)` with `RawInput::{Key { code, pressed }, MouseButton { button, pressed }, MouseDelta(Vec2), Wheel(f32), Pad(PadEvent)}`, plus `KeyCode`, `MouseButton`, `PadButton`, `Stick`, and `PadEvent`. `translate` maps key and mouse button window events (key repeats are ignored); `translate_device` maps `DeviceEvent::MouseMotion` to `MouseDelta`. `RawInput` is 12 B and `PlatformEvent` 16 B (asserted <= 16 B and <= 24 B). No cursor grab and no gilrs polling yet.

R-023 adds `CursorMode` and `Window::set_cursor_captured`. Capture tries `CursorGrabMode::Locked`, then `Confined`, then returns `Free` and shows the cursor again. Success hides the cursor. The info log is `cursor Locked`, `cursor Confined`, or `cursor Free`. Release grabs `None`, shows the cursor, and does not log. On macOS, Locked succeeds and Confined returns `NotSupported`. On X11, Locked returns `NotSupported` and Confined is `XGrabPointer`.

## Types
```rust
pub struct WindowConfig { pub title: String, pub size: (u32, u32), pub vsync: bool, pub fullscreen: bool }
pub struct Window { inner: Arc<winit::window::Window> }
impl Window {
    pub fn physical_size(&self) -> (u32, u32);
    pub fn scale_factor(&self) -> f64;
    pub fn set_cursor_captured(&mut self, on: bool) -> CursorMode;   // tries Locked, falls back to Confined
    pub fn raw(&self) -> Arc<winit::window::Window>;                  // for wgpu surface only
}
pub enum CursorMode { Locked, Confined, Free }
pub enum PlatformEvent { Resized((u32,u32)), ScaleChanged(f64), Focus(bool), CloseRequested, Input(RawInput) }
pub enum RawInput { Key { code: KeyCode, pressed: bool }, MouseButton { button: MouseButton, pressed: bool },
                    MouseDelta(Vec2), Wheel(f32), Pad(PadEvent) }
```

## Responsibilities
- Translates winit + gilrs events into `PlatformEvent` (input module never sees winit).
- Mouse look uses raw `DeviceEvent::MouseMotion`, not cursor position.
- On focus loss: release cursor, clear held keys (prevents stuck sprint).

## Invariants
- Physical-pixel surface size everywhere; logical size only for egui.
- macOS: run on main thread (winit requirement); no blocking work in event callbacks.

## Left out
Multiple windows, IME/text input beyond egui, clipboard, file dialogs, mobile/web.

## Performance & memory
- **Hot path:** the winit callback (about 5-50 events per frame; raw mouse motion can arrive at 1,000 Hz) and the event-to-RawInput translation.
- **Allocation policy:** zero per event in our code. PlatformEvent and RawInput are small Copy enums handed straight to Input::handle (no queue, no Vec per frame); mouse motion is summed. The window title/config Strings and Arc<Window> are created once. winit and AppKit allocate on their own; that is outside our gate, but the callback code we write adds none.
- **Data layout:** PlatformEvent <= 24 B, RawInput <= 16 B, both Copy.
- **Budget share:** F1 = 0.05 ms per frame including input handling.
- **Measured by:** scope frame.events; test feeding 1,000 synthetic events under NoAllocGuard.
