use std::collections::HashMap;
use std::path::Path;

use arrayvec::ArrayVec;
use glam::Vec2;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::config::{self, ConfigError, ConfigErrorKind};
use crate::diag::latch_scope as scope;
use crate::platform::{KeyCode, MouseButton, PadButton, PadEvent, RawInput, Stick};

pub const BINDINGS_VERSION: u32 = 1;
#[rustfmt::skip]
const ACTIONS: [Action; 11] = [
    Action::Jump, Action::Crouch, Action::Sprint, Action::Dash, Action::Interact,
    Action::CameraToggle, Action::Reset, Action::Pause, Action::Step, Action::SlowMo,
    Action::ToggleUi,
];
const AXES: [Axis2; 2] = [Axis2::Move, Axis2::Look];
#[rustfmt::skip]
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Action {
    Jump, Crouch, Sprint, Dash, Interact, CameraToggle, Reset, Pause, Step, SlowMo, ToggleUi,
}
#[rustfmt::skip]
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Axis2 { Move, Look }
#[rustfmt::skip]
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ButtonSrc { Key(KeyCode), Mouse(MouseButton), Pad(PadButton) }
#[rustfmt::skip]
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum AxisSrc {
    Keys { up: KeyCode, down: KeyCode, left: KeyCode, right: KeyCode },
    MouseDelta,
    PadStick(Stick),
}
#[rustfmt::skip]
fn one() -> f32 { 1.0 }
#[rustfmt::skip]
fn default_deadzone() -> f32 { 0.2 }
#[rustfmt::skip]
fn bindings_version() -> u32 { BINDINGS_VERSION }
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Bindings {
    #[serde(default = "bindings_version")]
    pub version: u32,
    #[serde(default = "default_buttons")]
    pub buttons: HashMap<Action, Vec<ButtonSrc>>,
    #[serde(default = "default_axes")]
    pub axes: HashMap<Axis2, Vec<AxisSrc>>,
    #[serde(default = "one")]
    pub mouse_sensitivity: f32,
    #[serde(default = "one")]
    pub pad_look_speed: f32,
    #[serde(default = "default_deadzone")]
    pub pad_deadzone: f32,
    #[serde(default)]
    pub invert_y: bool,
}
/// Sensitivity and pad look speed are 1, the identity scale. Deadzone is 0.2.
impl Default for Bindings {
    fn default() -> Self {
        Self {
            version: bindings_version(),
            buttons: default_buttons(),
            axes: default_axes(),
            mouse_sensitivity: one(),
            pad_look_speed: one(),
            pad_deadzone: default_deadzone(),
            invert_y: false,
        }
    }
}
#[rustfmt::skip]
fn default_buttons() -> HashMap<Action, Vec<ButtonSrc>> {
    use Action::*;
    use ButtonSrc::{Key, Pad};
    use KeyCode::*;
    use PadButton::*;
    HashMap::from([
        (Jump, vec![Key(Space), Pad(South)]),
        (Crouch, vec![Key(KeyC), Key(ControlLeft), Pad(East)]),
        (Sprint, vec![Key(ShiftLeft), Pad(LeftThumb), Pad(LeftTrigger)]),
        (Dash, vec![Key(KeyQ), Pad(RightBumper)]),
        (Interact, vec![Key(KeyE), Pad(West)]),
        (CameraToggle, vec![Key(KeyV), Pad(Select)]),
        (Reset, vec![Key(KeyR)]),
        (Pause, vec![Key(F6)]),
        (Step, vec![Key(F7)]),
        (SlowMo, vec![Key(F8)]),
        (ToggleUi, vec![Key(F1)]),
    ])
}
#[rustfmt::skip]
fn default_axes() -> HashMap<Axis2, Vec<AxisSrc>> {
    HashMap::from([
        (Axis2::Move, vec![
            AxisSrc::Keys { up: KeyCode::KeyW, down: KeyCode::KeyS, left: KeyCode::KeyA, right: KeyCode::KeyD },
            AxisSrc::PadStick(Stick::Left),
        ]),
        (Axis2::Look, vec![AxisSrc::MouseDelta, AxisSrc::PadStick(Stick::Right)]),
    ])
}
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActionSet(u32);
const _: () = assert!(std::mem::size_of::<ActionSet>() == 4);
impl ActionSet {
    #[rustfmt::skip]
    pub const fn empty() -> Self { Self(0) }
    pub const fn contains(self, action: Action) -> bool {
        self.0 & (1_u32 << (action as u32)) != 0
    }
}
#[rustfmt::skip]
#[derive(Copy, Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct InputFrame {
    pub tick: u64,
    #[serde(serialize_with = "Input::ser_vec2", deserialize_with = "Input::de_vec2")]
    pub move_axis: Vec2,
    pub look_yaw: f32,
    pub look_pitch: f32,
    pub held: ActionSet,
    pub pressed: ActionSet,
    pub released: ActionSet,
}
const _: () = assert!(std::mem::size_of::<InputFrame>() == 40);
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct FrameInput {
    pub move_axis: Vec2,
    pub look_delta: Vec2,
    pub wheel: f32,
    pub held: ActionSet,
}
struct BindingTable {
    buttons: ArrayVec<(ButtonSrc, Action), 64>,
    axes: ArrayVec<(AxisSrc, Axis2), 16>,
}
#[rustfmt::skip]
pub struct Input {
    bindings: Bindings, table: BindingTable,
    keys: [u64; 2], mouse: u8, pad: u16, sticks: [Vec2; 2],
    mouse_delta: Vec2, wheel: f32,
    held: ActionSet, pressed: ActionSet, released: ActionSet, move_axis: Vec2,
    focused: bool, tick: u64, sensitivity: f32, invert_y: bool, deadzone: f32,
    /// Stored for R-023. `frame_view` does not apply it.
    #[allow(dead_code)]
    pad_look_speed: f32,
}
impl Default for Input {
    fn default() -> Self {
        Self::from_bindings(Path::new("input"), Bindings::default()).expect("default bindings fit")
    }
}
#[rustfmt::skip]
impl Input {
    pub fn bindings(&self) -> &Bindings { &self.bindings }
    /// Rejects a version other than [`BINDINGS_VERSION`] before an unknown-field error.
    pub fn load(path: &Path) -> Result<Self, ConfigError> {
        match config::load::<Bindings>(path) {
            Ok(bindings) if bindings.version == BINDINGS_VERSION => Self::from_bindings(path, bindings),
            Ok(bindings) => Err(Self::version_fault(path, bindings.version)),
            Err(err) => match Self::peeked_version(path) {
                Some(found) if found != BINDINGS_VERSION => Err(Self::version_fault(path, found)),
                _ => Err(err),
            },
        }
    }
    pub fn load_or_create(path: &Path) -> Result<Self, ConfigError> {
        match Self::load(path) {
            Err(err) if err.kind == ConfigErrorKind::NotFound => {
                let bindings = Bindings::default();
                config::save(path, &bindings)?;
                Self::from_bindings(path, bindings)
            }
            other => other,
        }
    }
    pub fn handle(&mut self, raw: &RawInput) {
        match *raw {
            RawInput::MouseDelta(delta) => {
                if self.focused { self.mouse_delta += delta; }
            }
            RawInput::Wheel(delta) => self.wheel += delta,
            RawInput::Key { code, pressed } => Self::set_key(&mut self.keys, code, pressed),
            RawInput::MouseButton { button, pressed } => Self::poke(&mut self.mouse, 1_u8 << button as u8, pressed),
            RawInput::Pad(PadEvent::Button { button, pressed }) => Self::poke(&mut self.pad, 1_u16 << button as u8, pressed),
            RawInput::Pad(PadEvent::Stick { stick, axis }) => self.sticks[stick as usize] = axis,
        }
        self.recompute();
    }
    /// First call returns tick 1. Clears pressed and released. Mouse delta stays.
    pub fn latch(&mut self, look_yaw: f32, look_pitch: f32) -> InputFrame {
        scope!("input.latch");
        self.tick = self.tick.saturating_add(1);
        let frame = InputFrame {
            tick: self.tick, move_axis: self.move_axis, look_yaw, look_pitch,
            held: self.held, pressed: self.pressed, released: self.released,
        };
        self.pressed = ActionSet::empty();
        self.released = ActionSet::empty();
        frame
    }
    /// Mouse delta times sensitivity. Y is negated when `invert_y` is set.
    /// Pad look speed is not applied. A second call without `finish_frame` is the same delta.
    pub fn frame_view(&self) -> FrameInput {
        let mut look_delta = self.mouse_delta * self.sensitivity;
        if self.invert_y { look_delta.y = -look_delta.y; }
        FrameInput { move_axis: self.move_axis, look_delta, wheel: self.wheel, held: self.held }
    }
    pub fn finish_frame(&mut self) {
        self.mouse_delta = Vec2::ZERO;
        self.wheel = 0.0;
    }
    /// `false` releases held actions and clears keys, buttons, and sticks.
    pub fn set_focused(&mut self, focused: bool) {
        self.focused = focused;
        if focused { return; }
        self.keys = [0; 2];
        self.mouse = 0;
        self.pad = 0;
        self.sticks = [Vec2::ZERO; 2];
        self.recompute();
    }
    fn ser_vec2<S: Serializer>(value: &Vec2, serializer: S) -> Result<S::Ok, S::Error> {
        (value.x, value.y).serialize(serializer)
    }
    fn de_vec2<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Vec2, D::Error> {
        let (x, y) = <(f32, f32)>::deserialize(deserializer)?;
        Ok(Vec2::new(x, y))
    }
    fn from_bindings(path: &Path, bindings: Bindings) -> Result<Self, ConfigError> {
        let table = Self::compile(path, &bindings)?;
        Ok(Self {
            sensitivity: bindings.mouse_sensitivity, invert_y: bindings.invert_y,
            deadzone: bindings.pad_deadzone, pad_look_speed: bindings.pad_look_speed,
            bindings, table, keys: [0; 2], mouse: 0, pad: 0,
            sticks: [Vec2::ZERO; 2], mouse_delta: Vec2::ZERO, wheel: 0.0,
            held: ActionSet::empty(), pressed: ActionSet::empty(), released: ActionSet::empty(),
            move_axis: Vec2::ZERO, focused: true, tick: 0,
        })
    }
    fn recompute(&mut self) {
        let mut next = 0_u32;
        for &(src, action) in &self.table.buttons {
            if self.down(src) { next |= 1_u32 << (action as u32); }
        }
        let prev = self.held.0;
        self.pressed.0 |= next & !prev;
        self.released.0 |= prev & !next;
        self.held.0 = next;
        self.move_axis = self.sum_move();
    }
    fn down(&self, src: ButtonSrc) -> bool {
        match src {
            ButtonSrc::Key(code) => Self::key_down(&self.keys, code),
            ButtonSrc::Mouse(button) => self.mouse & (1_u8 << (button as u8)) != 0,
            ButtonSrc::Pad(button) => self.pad & (1_u16 << (button as u8)) != 0,
        }
    }
    fn sum_move(&self) -> Vec2 {
        let mut sum = Vec2::ZERO;
        for &(src, axis) in &self.table.axes {
            if axis != Axis2::Move { continue; }
            sum += match src {
                AxisSrc::Keys { up, down, left, right } => Vec2::new(
                    Self::unit(&self.keys, right) - Self::unit(&self.keys, left),
                    Self::unit(&self.keys, up) - Self::unit(&self.keys, down),
                ),
                AxisSrc::PadStick(stick) => Self::apply_deadzone(self.sticks[stick as usize], self.deadzone),
                AxisSrc::MouseDelta => Vec2::ZERO,
            };
        }
        let len = sum.length();
        if len > 1.0 { sum / len } else { sum }
    }
    fn compile(path: &Path, bindings: &Bindings) -> Result<BindingTable, ConfigError> {
        let buttons = bindings.buttons.values().map(Vec::len).sum::<usize>();
        let axes = bindings.axes.values().map(Vec::len).sum::<usize>();
        if buttons > 64 {
            return Err(config::range_fault(path, "buttons", Self::fit_u32(buttons)));
        }
        if axes > 16 {
            return Err(config::range_fault(path, "axes", Self::fit_u32(axes)));
        }
        let mut table = BindingTable { buttons: ArrayVec::new(), axes: ArrayVec::new() };
        for action in ACTIONS {
            for src in bindings.buttons.get(&action).into_iter().flatten() {
                table.buttons.push((*src, action));
            }
        }
        for axis in AXES {
            for src in bindings.axes.get(&axis).into_iter().flatten() {
                table.axes.push((*src, axis));
            }
        }
        Ok(table)
    }
    fn fit_u32(count: usize) -> u32 { u32::try_from(count).unwrap_or(u32::MAX) }
    fn version_fault(path: &Path, found: u32) -> ConfigError {
        ConfigError {
            path: path.to_path_buf(), line: None, col: None,
            kind: ConfigErrorKind::Version,
            msg: format!("expected version {BINDINGS_VERSION}, found {found}"),
        }
    }
    fn peeked_version(path: &Path) -> Option<u32> {
        #[derive(Deserialize)]
        struct Header { version: u32 }
        let mut text = std::fs::read_to_string(path).ok()?;
        if text.starts_with('\u{feff}') {
            text.replace_range(..'\u{feff}'.len_utf8(), "");
        }
        ron::from_str::<Header>(&text).ok().map(|header| header.version)
    }
    fn key_down(keys: &[u64; 2], code: KeyCode) -> bool {
        let index = code as u8;
        keys[usize::from(index >> 6)] & (1_u64 << (index & 63)) != 0
    }
    fn set_key(keys: &mut [u64; 2], code: KeyCode, down: bool) {
        let index = code as u8;
        Self::poke(&mut keys[usize::from(index >> 6)], 1_u64 << (index & 63), down);
    }
    fn poke<T>(bits: &mut T, mask: T, down: bool)
    where
        T: Copy + std::ops::BitOrAssign + std::ops::BitAndAssign + std::ops::Not<Output = T>,
    {
        if down { *bits |= mask } else { *bits &= !mask }
    }
    fn unit(keys: &[u64; 2], code: KeyCode) -> f32 {
        if Self::key_down(keys, code) { 1.0 } else { 0.0 }
    }
    fn apply_deadzone(axis: Vec2, deadzone: f32) -> Vec2 {
        if deadzone >= 1.0 { return Vec2::ZERO; }
        let len = axis.length();
        if len <= deadzone || len == 0.0 { return Vec2::ZERO; }
        axis * ((len - deadzone) / ((1.0 - deadzone) * len))
    }
}
#[cfg(test)]
#[rustfmt::skip]
mod tests {
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU64, Ordering};
    use glam::Vec2;
    use super::{Action, ActionSet, Bindings, Input};
    use crate::config::{self, ConfigErrorKind};
    use crate::platform::{KeyCode, PadEvent, RawInput, Stick};
    fn key(code: KeyCode, pressed: bool) -> RawInput { RawInput::Key { code, pressed } }
    fn scratch(name: &str) -> PathBuf {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("rinne-r022-{name}-{n}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        dir.join("input.ron")
    }
    fn write(name: &str, body: &str) -> PathBuf {
        let path = scratch(name);
        std::fs::write(&path, body).unwrap();
        path
    }
    #[test]
    fn a_press_and_release_before_the_tick_both_latch() {
        let mut input = Input::default();
        input.handle(&key(KeyCode::Space, true));
        input.handle(&key(KeyCode::Space, false));
        let got = input.latch(0.0, 0.0);
        assert_eq!(got.tick, 1);
        assert!(got.pressed.contains(Action::Jump) && got.released.contains(Action::Jump));
        assert!(!got.held.contains(Action::Jump));
        let got = input.latch(0.0, 0.0);
        assert_eq!(got.tick, 2);
        assert_eq!(got.pressed, ActionSet::empty());
        assert_eq!(got.released, ActionSet::empty());
    }
    #[test]
    fn an_edge_reaches_only_the_first_tick() {
        let mut input = Input::default();
        input.handle(&key(KeyCode::Space, true));
        let first = input.latch(0.0, 0.0);
        let second = input.latch(0.0, 0.0);
        assert!(first.pressed.contains(Action::Jump));
        assert!(!second.pressed.contains(Action::Jump) && second.held.contains(Action::Jump));
    }
    #[test]
    fn crouch_stays_held_until_every_bind_is_up() {
        let mut input = Input::default();
        input.handle(&key(KeyCode::KeyC, true));
        input.handle(&key(KeyCode::ControlLeft, true));
        input.handle(&key(KeyCode::KeyC, false));
        let got = input.latch(0.0, 0.0);
        assert!(got.held.contains(Action::Crouch) && !got.released.contains(Action::Crouch));
        input.handle(&key(KeyCode::ControlLeft, false));
        let got = input.latch(0.0, 0.0);
        assert!(got.released.contains(Action::Crouch) && !got.held.contains(Action::Crouch));
    }
    #[test]
    fn move_keys_normalize_past_length_one() {
        let mut input = Input::default();
        input.handle(&key(KeyCode::KeyW, true));
        input.handle(&key(KeyCode::KeyD, true));
        let axis = input.latch(0.0, 0.0).move_axis;
        assert!((axis.length() - 1.0).abs() < 1e-5 && (axis.x - axis.y).abs() < 1e-5 && axis.x > 0.0);
        let mut input = Input::default();
        input.handle(&key(KeyCode::KeyW, true));
        assert_eq!(input.latch(0.0, 0.0).move_axis, Vec2::new(0.0, 1.0));
    }
    #[test]
    fn the_left_stick_uses_a_radial_deadzone() {
        let mut input = Input::default();
        let stick = |axis| RawInput::Pad(PadEvent::Stick { stick: Stick::Left, axis });
        input.handle(&stick(Vec2::new(0.1, 0.0)));
        assert_eq!(input.latch(0.0, 0.0).move_axis, Vec2::ZERO);
        input.handle(&stick(Vec2::new(0.6, 0.0)));
        let axis = input.latch(0.0, 0.0).move_axis;
        assert!(axis.x > 0.0 && axis.length() <= 1.0 + 1e-5);
    }
    #[test]
    fn look_delta_scales_mouse_motion_and_finish_frame_clears_it() {
        let mut input = Input::default();
        input.handle(&RawInput::MouseDelta(Vec2::new(1.0, 4.0)));
        assert_eq!(input.frame_view().look_delta, Vec2::new(1.0, 4.0));
        assert_eq!(input.frame_view().look_delta, Vec2::new(1.0, 4.0));
        input.finish_frame();
        assert_eq!(input.frame_view().look_delta, Vec2::ZERO);
        let path = scratch("invert");
        let bindings = Bindings { mouse_sensitivity: 2.0, invert_y: true, ..Bindings::default() };
        config::save(&path, &bindings).unwrap();
        let mut input = Input::load(&path).unwrap();
        input.handle(&RawInput::MouseDelta(Vec2::new(1.0, 4.0)));
        assert_eq!(input.frame_view().look_delta, Vec2::new(2.0, -8.0));
    }
    #[test]
    fn focus_loss_releases_sprint_and_drops_mouse_deltas() {
        let mut input = Input::default();
        input.handle(&key(KeyCode::ShiftLeft, true));
        input.set_focused(false);
        let got = input.latch(0.0, 0.0);
        assert!(got.released.contains(Action::Sprint) && !got.held.contains(Action::Sprint));
        input.handle(&RawInput::MouseDelta(Vec2::new(5.0, 6.0)));
        assert_eq!(input.frame_view().look_delta, Vec2::ZERO);
        input.set_focused(true);
        input.handle(&RawInput::MouseDelta(Vec2::new(5.0, 6.0)));
        assert_eq!(input.frame_view().look_delta, Vec2::new(5.0, 6.0));
    }
    #[test]
    fn binding_edits_apply_on_the_next_load() {
        let path = write("rebind", "(version: 1, buttons: { Jump: [Key(KeyK)] })");
        let mut input = Input::load(&path).unwrap();
        input.handle(&key(KeyCode::Space, true));
        assert!(!input.latch(0.0, 0.0).pressed.contains(Action::Jump));
        input.handle(&key(KeyCode::KeyK, true));
        assert!(input.latch(0.0, 0.0).pressed.contains(Action::Jump));
        std::fs::write(&path, "(version: 1, buttons: { Jump: [Key(KeyJ)] })").unwrap();
        let mut input = Input::load(&path).unwrap();
        input.handle(&key(KeyCode::KeyK, true));
        assert!(!input.latch(0.0, 0.0).pressed.contains(Action::Jump));
        input.handle(&key(KeyCode::KeyJ, true));
        assert!(input.latch(0.0, 0.0).pressed.contains(Action::Jump));
    }
    #[test]
    fn a_newer_version_is_rejected() {
        let path = write("version", "(version: 2)");
        let before = std::fs::read(&path).unwrap();
        let Err(err) = Input::load(&path) else { panic!("load succeeded"); };
        assert_eq!(err.kind, ConfigErrorKind::Version);
        assert!(err.msg.contains("found 2"), "{}", err.msg);
        assert_eq!(std::fs::read(&path).unwrap(), before);
    }
    #[test]
    fn too_many_button_sources_is_a_range_error() {
        let sources = "Key(KeyA),".repeat(65);
        let path = write("range", &format!("(version: 1, buttons: {{ Jump: [{sources}] }})"));
        let Err(err) = Input::load(&path) else { panic!("load succeeded"); };
        assert_eq!(err.kind, ConfigErrorKind::Range);
    }
    #[test]
    fn handle_and_latch_allocate_nothing() {
        let mut input = Input::default();
        let events = [key(KeyCode::Space, true), key(KeyCode::Space, false), RawInput::MouseDelta(Vec2::new(1.0, 0.0))];
        let mut frame = super::InputFrame::default();
        crate::diag::testing::assert_zero_alloc("input", 1, 1, || {
            for index in 0..1000 { input.handle(&events[index % 3]); }
            frame = input.latch(0.0, 0.0);
        });
        assert!(frame.pressed.contains(Action::Jump));
    }
    #[test]
    fn a_missing_file_matches_the_default_jump_sources() {
        let path = scratch("missing");
        assert!(!path.exists());
        let loaded = Input::load_or_create(&path).unwrap();
        assert!(path.is_file());
        let jump = |input: &Input| input.bindings().buttons.get(&Action::Jump).cloned();
        assert_eq!(jump(&Input::default()), jump(&loaded));
    }
}
