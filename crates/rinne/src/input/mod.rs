use std::collections::HashMap;
use std::path::Path;

use arrayvec::ArrayVec;
use glam::Vec2;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::config::{self, ConfigError, ConfigErrorKind};
use crate::diag::latch_scope as scope;
use crate::platform::{KeyCode, MouseButton, PadButton, PadEvent, RawInput, Stick};

pub const BINDINGS_VERSION: u32 = 1;
const ACTIONS: [Action; 11] = [
    Action::Jump,
    Action::Crouch,
    Action::Sprint,
    Action::Dash,
    Action::Interact,
    Action::CameraToggle,
    Action::Reset,
    Action::Pause,
    Action::Step,
    Action::SlowMo,
    Action::ToggleUi,
];
const AXES: [Axis2; 2] = [Axis2::Move, Axis2::Look];
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Action {
    Jump,
    Crouch,
    Sprint,
    Dash,
    Interact,
    CameraToggle,
    Reset,
    Pause,
    Step,
    SlowMo,
    ToggleUi,
}
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Axis2 {
    Move,
    Look,
}
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ButtonSrc {
    Key(KeyCode),
    Mouse(MouseButton),
    Pad(PadButton),
}
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum AxisSrc {
    Keys {
        up: KeyCode,
        down: KeyCode,
        left: KeyCode,
        right: KeyCode,
    },
    MouseDelta,
    PadStick(Stick),
}
fn one() -> f32 {
    1.0
}
fn default_deadzone() -> f32 {
    0.2
}
fn bindings_version() -> u32 {
    BINDINGS_VERSION
}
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
fn default_buttons() -> HashMap<Action, Vec<ButtonSrc>> {
    use Action::*;
    use ButtonSrc::{Key, Pad};
    use KeyCode::*;
    use PadButton::*;
    HashMap::from([
        (Jump, vec![Key(Space), Pad(South)]),
        (Crouch, vec![Key(KeyC), Key(ControlLeft), Pad(East)]),
        (
            Sprint,
            vec![Key(ShiftLeft), Pad(LeftThumb), Pad(LeftTrigger)],
        ),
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
fn default_axes() -> HashMap<Axis2, Vec<AxisSrc>> {
    HashMap::from([
        (
            Axis2::Move,
            vec![
                AxisSrc::Keys {
                    up: KeyCode::KeyW,
                    down: KeyCode::KeyS,
                    left: KeyCode::KeyA,
                    right: KeyCode::KeyD,
                },
                AxisSrc::PadStick(Stick::Left),
            ],
        ),
        (
            Axis2::Look,
            vec![AxisSrc::MouseDelta, AxisSrc::PadStick(Stick::Right)],
        ),
    ])
}
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActionSet(u32);
const _: () = assert!(std::mem::size_of::<ActionSet>() == 4);
impl ActionSet {
    pub const fn empty() -> Self {
        Self(0)
    }
    pub const fn contains(self, action: Action) -> bool {
        self.0 & (1_u32 << (action as u32)) != 0
    }
    #[cfg(all(test, feature = "parkour"))]
    pub(crate) const fn with(self, action: Action) -> Self {
        Self(self.0 | (1_u32 << (action as u32)))
    }
}
#[derive(Copy, Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct InputFrame {
    pub tick: u64,
    #[serde(
        serialize_with = "Input::ser_vec2",
        deserialize_with = "Input::de_vec2"
    )]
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
pub struct Input {
    bindings: Bindings,
    table: BindingTable,
    keys: [u64; 2],
    mouse: u8,
    pad: u16,
    sticks: [Vec2; 2],
    mouse_delta: Vec2,
    wheel: f32,
    held: ActionSet,
    pressed: ActionSet,
    released: ActionSet,
    move_axis: Vec2,
    focused: bool,
    tick: u64,
    sensitivity: f32,
    invert_y: bool,
    deadzone: f32,
}
impl Default for Input {
    fn default() -> Self {
        Self::from_bindings(Path::new("input"), Bindings::default()).expect("default bindings fit")
    }
}
impl Input {
    pub fn bindings(&self) -> &Bindings {
        &self.bindings
    }
    /// Rejects a version other than [`BINDINGS_VERSION`] before an unknown-field error.
    pub fn load(path: &Path) -> Result<Self, ConfigError> {
        match config::load::<Bindings>(path) {
            Ok(bindings) if bindings.version == BINDINGS_VERSION => {
                Self::from_bindings(path, bindings)
            }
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
        if !self.focused {
            return;
        }
        match *raw {
            RawInput::MouseDelta(delta) => self.mouse_delta += delta,
            RawInput::Wheel(delta) => self.wheel += delta,
            RawInput::Key { code, pressed } => Self::set_key(&mut self.keys, code, pressed),
            RawInput::MouseButton { button, pressed } => {
                Self::poke(&mut self.mouse, 1_u8 << button as u8, pressed)
            }
            RawInput::Pad(PadEvent::Button { button, pressed }) => {
                Self::poke(&mut self.pad, 1_u16 << button as u8, pressed)
            }
            RawInput::Pad(PadEvent::Stick { stick, axis }) => self.sticks[stick as usize] = axis,
        }
        self.recompute();
    }
    /// First call returns tick 1. Clears pressed and released. Mouse delta stays.
    pub fn latch(&mut self, look_yaw: f32, look_pitch: f32) -> InputFrame {
        scope!("input.latch");
        self.tick = self.tick.saturating_add(1);
        let frame = InputFrame {
            tick: self.tick,
            move_axis: self.move_axis,
            look_yaw,
            look_pitch,
            held: self.held,
            pressed: self.pressed,
            released: self.released,
        };
        self.pressed = ActionSet::empty();
        self.released = ActionSet::empty();
        frame
    }
    pub fn frame_view(&self) -> FrameInput {
        let mut look_delta = self.mouse_delta * self.sensitivity;
        if self.invert_y {
            look_delta.y = -look_delta.y;
        }
        FrameInput {
            move_axis: self.move_axis,
            look_delta,
            wheel: self.wheel,
            held: self.held,
        }
    }
    pub fn finish_frame(&mut self) {
        self.mouse_delta = Vec2::ZERO;
        self.wheel = 0.0;
    }
    /// `false` releases held actions and clears keys, buttons, sticks, mouse delta, and wheel.
    /// Events are ignored until focus returns.
    pub fn set_focused(&mut self, focused: bool) {
        self.focused = focused;
        if focused {
            return;
        }
        self.keys = [0; 2];
        self.mouse = 0;
        self.pad = 0;
        self.sticks = [Vec2::ZERO; 2];
        self.mouse_delta = Vec2::ZERO;
        self.wheel = 0.0;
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
        Self::check_scalars(path, &bindings)?;
        let table = Self::compile(path, &bindings)?;
        Ok(Self {
            sensitivity: bindings.mouse_sensitivity,
            invert_y: bindings.invert_y,
            deadzone: bindings.pad_deadzone,
            bindings,
            table,
            keys: [0; 2],
            mouse: 0,
            pad: 0,
            sticks: [Vec2::ZERO; 2],
            mouse_delta: Vec2::ZERO,
            wheel: 0.0,
            held: ActionSet::empty(),
            pressed: ActionSet::empty(),
            released: ActionSet::empty(),
            move_axis: Vec2::ZERO,
            focused: true,
            tick: 0,
        })
    }
    fn recompute(&mut self) {
        let mut next = 0_u32;
        for &(src, action) in &self.table.buttons {
            if self.down(src) {
                next |= 1_u32 << (action as u32);
            }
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
            if axis != Axis2::Move {
                continue;
            }
            sum += match src {
                AxisSrc::Keys {
                    up,
                    down,
                    left,
                    right,
                } => Vec2::new(
                    Self::unit(&self.keys, right) - Self::unit(&self.keys, left),
                    Self::unit(&self.keys, up) - Self::unit(&self.keys, down),
                ),
                AxisSrc::PadStick(stick) => {
                    Self::apply_deadzone(self.sticks[stick as usize], self.deadzone)
                }
                AxisSrc::MouseDelta => Vec2::ZERO,
            };
        }
        let len = sum.length();
        if len > 1.0 { sum / len } else { sum }
    }
    fn check_scalars(path: &Path, bindings: &Bindings) -> Result<(), ConfigError> {
        if !bindings.mouse_sensitivity.is_finite() || bindings.mouse_sensitivity < 0.0 {
            return Err(Self::scalar_fault(
                path,
                "mouse_sensitivity",
                bindings.mouse_sensitivity,
            ));
        }
        if !bindings.pad_deadzone.is_finite()
            || bindings.pad_deadzone < 0.0
            || bindings.pad_deadzone >= 1.0
        {
            return Err(Self::scalar_fault(
                path,
                "pad_deadzone",
                bindings.pad_deadzone,
            ));
        }
        Ok(())
    }
    fn scalar_fault(path: &Path, field: &str, value: f32) -> ConfigError {
        ConfigError {
            path: path.to_path_buf(),
            line: None,
            col: None,
            kind: ConfigErrorKind::Range,
            msg: format!("{field}: {value} out of range"),
        }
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
        let mut table = BindingTable {
            buttons: ArrayVec::new(),
            axes: ArrayVec::new(),
        };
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
    fn fit_u32(count: usize) -> u32 {
        u32::try_from(count).unwrap_or(u32::MAX)
    }
    fn version_fault(path: &Path, found: u32) -> ConfigError {
        ConfigError {
            path: path.to_path_buf(),
            line: None,
            col: None,
            kind: ConfigErrorKind::Version,
            msg: format!("expected version {BINDINGS_VERSION}, found {found}"),
        }
    }
    fn peeked_version(path: &Path) -> Option<u32> {
        #[derive(Deserialize)]
        struct Header {
            version: u32,
        }
        let mut text = std::fs::read_to_string(path).ok()?;
        if text.starts_with('\u{feff}') {
            text.replace_range(..'\u{feff}'.len_utf8(), "");
        }
        ron::from_str::<Header>(&text)
            .ok()
            .map(|header| header.version)
    }
    fn key_down(keys: &[u64; 2], code: KeyCode) -> bool {
        let index = code as u8;
        keys[usize::from(index >> 6)] & (1_u64 << (index & 63)) != 0
    }
    fn set_key(keys: &mut [u64; 2], code: KeyCode, down: bool) {
        let index = code as u8;
        Self::poke(
            &mut keys[usize::from(index >> 6)],
            1_u64 << (index & 63),
            down,
        );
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
        if deadzone >= 1.0 {
            return Vec2::ZERO;
        }
        let len = axis.length();
        if len <= deadzone || len == 0.0 {
            return Vec2::ZERO;
        }
        axis * ((len - deadzone) / ((1.0 - deadzone) * len))
    }

    pub fn take_pressed(&mut self, action: Action) -> bool {
        let hit = self.pressed.contains(action);
        if hit {
            self.pressed.0 &= !(1_u32 << (action as u32));
        }
        hit
    }
}

#[cfg(test)]
mod tests;
