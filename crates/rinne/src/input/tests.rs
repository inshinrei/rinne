use super::{Action, ActionSet, Bindings, Input};
use crate::config::{self, ConfigErrorKind};
use crate::platform::{KeyCode, MouseButton, PadButton, PadEvent, RawInput, Stick};
use glam::Vec2;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
fn key(code: KeyCode, pressed: bool) -> RawInput {
    RawInput::Key { code, pressed }
}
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
fn take_pressed_consumes_one_edge() {
    let mut input = Input::default();
    input.handle(&key(KeyCode::F1, true));
    input.handle(&key(KeyCode::F6, true));
    assert!(input.take_pressed(Action::ToggleUi));
    assert!(!input.take_pressed(Action::ToggleUi));
    let frame = input.latch(0.0, 0.0);
    assert!(!frame.pressed.contains(Action::ToggleUi));
    assert!(frame.pressed.contains(Action::Pause));
    assert!(frame.held.contains(Action::ToggleUi));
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
    let stick = |axis| {
        RawInput::Pad(PadEvent::Stick {
            stick: Stick::Left,
            axis,
        })
    };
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
    input.latch(0.0, 0.0);
    assert_eq!(input.frame_view().look_delta, Vec2::new(1.0, 4.0));
    assert_eq!(input.frame_view().look_delta, Vec2::new(1.0, 4.0));
    input.finish_frame();
    assert_eq!(input.frame_view().look_delta, Vec2::ZERO);
    let path = scratch("invert");
    let bindings = Bindings {
        mouse_sensitivity: 2.0,
        invert_y: true,
        ..Bindings::default()
    };
    config::save(&path, &bindings).unwrap();
    let mut input = Input::load(&path).unwrap();
    input.handle(&RawInput::MouseDelta(Vec2::new(1.0, 4.0)));
    assert_eq!(input.frame_view().look_delta, Vec2::new(2.0, -8.0));
}
#[test]
fn focus_loss_releases_sprint_and_drops_mouse_deltas() {
    let mut input = Input::default();
    input.handle(&key(KeyCode::ShiftLeft, true));
    input.handle(&RawInput::MouseDelta(Vec2::new(5.0, 0.0)));
    input.handle(&RawInput::Wheel(2.0));
    input.set_focused(false);
    let got = input.latch(0.0, 0.0);
    assert!(got.released.contains(Action::Sprint) && !got.held.contains(Action::Sprint));
    assert_eq!(input.frame_view().look_delta, Vec2::ZERO);
    assert_eq!(input.frame_view().wheel, 0.0);
    input.handle(&RawInput::MouseDelta(Vec2::new(5.0, 6.0)));
    assert_eq!(input.frame_view().look_delta, Vec2::ZERO);
    input.set_focused(true);
    input.handle(&RawInput::MouseDelta(Vec2::new(5.0, 6.0)));
    assert_eq!(input.frame_view().look_delta, Vec2::new(5.0, 6.0));
}
#[test]
fn events_while_unfocused_leave_the_frame_alone() {
    let mut input = Input::default();
    input.set_focused(false);
    input.handle(&key(KeyCode::Space, true));
    input.handle(&RawInput::Wheel(4.0));
    input.handle(&RawInput::Pad(PadEvent::Button {
        button: PadButton::South,
        pressed: true,
    }));
    input.handle(&RawInput::Pad(PadEvent::Stick {
        stick: Stick::Left,
        axis: Vec2::X,
    }));
    let got = input.latch(0.0, 0.0);
    assert_eq!(got.pressed, ActionSet::empty());
    assert_eq!(got.move_axis, Vec2::ZERO);
    assert_eq!(input.frame_view().wheel, 0.0);
    let path = write(
        "unfocused-click",
        "(version: 1, buttons: { Jump: [Mouse(Left)] })",
    );
    let mut input = Input::load(&path).unwrap();
    input.set_focused(false);
    input.handle(&RawInput::MouseButton {
        button: MouseButton::Left,
        pressed: true,
    });
    assert!(!input.latch(0.0, 0.0).pressed.contains(Action::Jump));
}
#[test]
fn a_bad_sensitivity_or_deadzone_is_a_range_error() {
    for (name, body) in [
        ("nan-sens", "(version: 1, mouse_sensitivity: NaN)"),
        ("neg-sens", "(version: 1, mouse_sensitivity: -1.0)"),
        ("inf-sens", "(version: 1, mouse_sensitivity: inf)"),
        ("dead", "(version: 1, pad_deadzone: 1.0)"),
        ("neg-dead", "(version: 1, pad_deadzone: -0.1)"),
        ("nan-dead", "(version: 1, pad_deadzone: NaN)"),
    ] {
        let path = write(name, body);
        let before = std::fs::read(&path).unwrap();
        let Err(err) = Input::load(&path) else {
            panic!("{name} loaded");
        };
        assert_eq!(err.kind, ConfigErrorKind::Range, "{name}: {err}");
        assert_eq!(std::fs::read(&path).unwrap(), before, "{name}");
    }
    let path = write(
        "zero-scalars",
        "(version: 1, mouse_sensitivity: 0.0, pad_deadzone: 0.0)",
    );
    assert!(Input::load(&path).is_ok());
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
    let Err(err) = Input::load(&path) else {
        panic!("load succeeded");
    };
    assert_eq!(err.kind, ConfigErrorKind::Version);
    assert!(err.msg.contains("found 2"), "{}", err.msg);
    assert_eq!(std::fs::read(&path).unwrap(), before);
}
#[test]
fn too_many_button_sources_is_a_range_error() {
    let sources = "Key(KeyA),".repeat(65);
    let path = write(
        "range",
        &format!("(version: 1, buttons: {{ Jump: [{sources}] }})"),
    );
    let Err(err) = Input::load(&path) else {
        panic!("load succeeded");
    };
    assert_eq!(err.kind, ConfigErrorKind::Range);
}
#[test]
fn handle_and_latch_allocate_nothing() {
    let mut input = Input::default();
    let events = [
        key(KeyCode::Space, true),
        key(KeyCode::Space, false),
        RawInput::MouseDelta(Vec2::new(1.0, 0.0)),
    ];
    let mut frame = super::InputFrame::default();
    crate::diag::testing::assert_zero_alloc("input", 1, 1, || {
        for index in 0..1000 {
            input.handle(&events[index % 3]);
        }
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
