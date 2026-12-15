# module: platform (windowing)

Layer L0. Depends on: winit, gilrs. Status: APPROVED 2026-12-14 (see decisions.md). Signatures are sketches (no bodies).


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
pub enum RawInput { Key { code: KeyCode, pressed: bool }, MouseButton { b: MouseButton, pressed: bool },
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
