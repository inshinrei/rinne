# module: input (action mapping)

Layer L1. Depends on: platform, serde. Status: APPROVED 2026-12-14 (see decisions.md). Signatures are sketches (no bodies).

R-022 (main `ec5c748`, PR #22) ships `Input`, `Bindings`, `InputFrame`, `FrameInput`, `ActionSet`, `Input::load` / `load_or_create`, `handle`, `latch`, `frame_view`, `finish_frame`, and `set_focused`. `BINDINGS_VERSION` is 1. The sketch below matches the shipped API; `Ctx` keeps the latest latch in public `input_frame` (app.md).

R-031 adds `take_pressed`. It returns whether that action's pressed bit is set and clears the bit. Pause, Step, SlowMo, and ToggleUi are taken before `advance`, so the edge still arrives when the clock is paused and `latch` does not run. Desktop supplied the R-022 note above. Desktop was not edited.


## Types
```rust
#[derive(Copy, Clone, Eq, PartialEq, Hash, Serialize, Deserialize)]
pub enum Action { Jump, Crouch, Sprint, Dash /*0.4: air dash; default key Q, gamepad RB / R1; rebindable in input.ron*/, Interact, CameraToggle, Reset, Pause, Step, SlowMo, ToggleUi }
#[derive(Copy, Clone, Eq, PartialEq, Hash, Serialize, Deserialize)]
pub enum Axis2 { Move, Look }

#[derive(Serialize, Deserialize)]
pub struct Bindings { pub version: u32, pub buttons: HashMap<Action, Vec<ButtonSrc>>, pub axes: HashMap<Axis2, Vec<AxisSrc>>,
                      pub mouse_sensitivity: f32, pub pad_look_speed: f32, pub pad_deadzone: f32, pub invert_y: bool }
pub enum ButtonSrc { Key(KeyCode), Mouse(MouseButton), Pad(PadButton) }
pub enum AxisSrc { Keys { up: KeyCode, down: KeyCode, left: KeyCode, right: KeyCode }, MouseDelta, PadStick(Stick) }

pub struct Input {                                   // 488 B as shipped (R-022); raw state is held inline, not a RawState type
    bindings: Bindings,                              // serde form, cold
    table: BindingTable,                             // compiled, hot
    keys: [u64; 2], mouse: u8, pad: u16, sticks: [Vec2; 2],   // raw held state
    mouse_delta: Vec2, wheel: f32,                   // accumulated per frame; cleared by finish_frame
    held: ActionSet, pressed: ActionSet, released: ActionSet, move_axis: Vec2,
    focused: bool, tick: u64,
    sensitivity: f32, invert_y: bool, deadzone: f32, // copied from Bindings at load
}
pub struct BindingTable { buttons: ArrayVec<(ButtonSrc, Action), 64>, axes: ArrayVec<(AxisSrc, Axis2), 16> }   // linear scan per event; rebuilt on load/reload
impl Input {
    pub fn load(path: &Path) -> Result<Self, ConfigError>;            // version mismatch reported before unknown fields; bad floats -> Range
    pub fn load_or_create(path: &Path) -> Result<Self, ConfigError>;  // missing file: writes the defaults, then loads
    pub fn bindings(&self) -> &Bindings;
    pub fn handle(&mut self, ev: &RawInput);                                 // dropped while unfocused; recomputes held
    pub fn latch(&mut self, look_yaw: f32, look_pitch: f32) -> InputFrame;   // once per tick; clears pressed/released, keeps mouse delta
    pub fn frame_view(&self) -> FrameInput;                                   // per-frame (camera, UI); look_delta = mouse delta * sensitivity, invert_y
    pub fn finish_frame(&mut self);                                           // clears mouse delta and wheel
    pub fn set_focused(&mut self, focused: bool);                             // false: releases keys, buttons, sticks, mouse delta, wheel; ignores events until true
    pub fn take_pressed(&mut self, action: Action) -> bool;                   // one pressed bit, then clear it
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub struct FrameInput { pub move_axis: Vec2, pub look_delta: Vec2, pub wheel: f32, pub held: ActionSet }   // 24 B

/// What sim sees. Plain data, serializable: this IS the replay format.
#[derive(Clone, Copy, Default, Serialize, Deserialize, PartialEq)]
pub struct InputFrame { pub tick: u64, pub move_axis: Vec2, pub look_yaw: f32, pub look_pitch: f32,
                        pub held: ActionSet, pub pressed: ActionSet, pub released: ActionSet }
pub struct ActionSet(u32);   // bitset over Action
```

## Invariants
- A press and release within one tick still yields `pressed` (edges accumulate).
- If several ticks run in one frame, the edge goes to the first tick only.
- Sim only reads `InputFrame`. Camera yaw/pitch are input to the frame, so replay reproduces look direction.
- While unfocused, `handle` drops every event (keys, buttons, wheel, sticks, mouse delta). Focus loss clears held raw state, the pending mouse delta and the wheel, so no stuck key and no look jump on return.
- Mouse delta accumulates across `latch` calls and is cleared only by `finish_frame` (once per frame) or focus loss.
- Load validation: `mouse_sensitivity` must be finite and >= 0; `pad_deadzone` must be in `[0, 1)`. Otherwise `ConfigErrorKind::Range`, and the file is left untouched.

## Combat and game UI actions (0.20, D36/D37)
- `Action` gains `Attack, Heavy, Deflect /*held = guard*/, Dodge, LockOn` (D37, R-162). Target switch is a flick on the Look axis while locked. 16 of 32 `ActionSet` bits used. `InputFrame` stays the replay format, so lock and combat actions replay.
- Game UI (D36): `impl Input { pub fn ui_view(&mut self, dt: f32) -> UiInput; }` builds menu navigation (edges, hold-repeat, last device) once per frame from `ui_*` bindings. `UiInput` is not part of `InputFrame` and is not replayed.

## Left out
Contexts/layers, chords, rebinding UI (edit `input.ron`), touch.

## Performance & memory
- **Hot path:** Input::handle (about 5-20 raw events per frame), Input::latch (once per tick). Mouse delta events are summed into one accumulator, not queued.
- **Allocation policy:** zero. Bindings (HashMap, Vec) exist only for load/save; the compiled BindingTable is a fixed ArrayVec scanned linearly (at most 64 entries, tens of ns per event). latch returns InputFrame by value (Copy).
- **Data layout:** Input 488 B, BindingTable 280 B, FrameInput 24 B (measured on main `ec5c748`); InputFrame 40 B Copy (recorded at 120 Hz = 4.7 KiB/s, 2.7 MiB per 10 minutes); ActionSet is one u32.
- **Budget share:** T1 = 0.02 ms per tick, F1 input part <= 0.02 ms per frame.
- **Measured by:** unit test under NoAllocGuard (latch + 1,000 events), scope input.latch; too small to bench on its own.
