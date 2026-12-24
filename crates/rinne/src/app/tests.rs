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
fn an_open_overlay_keeps_the_pointer() {
    let press = RawInput::MouseButton {
        button: MouseButton::Left,
        pressed: true,
    };
    assert_eq!(super::capture_request(true, false, &press), None);
    assert_eq!(super::capture_request(false, false, &press), Some(true));
}

#[test]
fn debug_keys_toggle_pause_step_and_slow_before_the_tick() {
    let mut input = crate::input::Input::default();
    let mut ui = crate::ui::DebugUi::default();
    let mut time = crate::time::Time::new(120);
    let mut stepper = crate::time::FixedStepper::new(8);
    input.handle(&RawInput::Key {
        code: KeyCode::F1,
        pressed: true,
    });
    input.handle(&RawInput::Key {
        code: KeyCode::F6,
        pressed: true,
    });
    super::overlay::apply_debug(&mut input, &mut ui, &mut time, &mut stepper);
    assert!(ui.visible);
    assert!(time.paused);
    assert_eq!(stepper.advance(&mut time, 1.0), 0);
    input.handle(&RawInput::Key {
        code: KeyCode::F7,
        pressed: true,
    });
    input.handle(&RawInput::Key {
        code: KeyCode::F8,
        pressed: true,
    });
    super::overlay::apply_debug(&mut input, &mut ui, &mut time, &mut stepper);
    assert!((time.scale - 0.1).abs() < 1e-4);
    assert_eq!(stepper.advance(&mut time, 1.0), 1);
    assert_eq!(time.tick, 1);
    super::overlay::apply_debug(&mut input, &mut ui, &mut time, &mut stepper);
    assert!(ui.visible);
    assert!(time.paused);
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

fn pose(pos: glam::Vec3) -> crate::world::Transform {
    crate::world::Transform {
        rot: glam::Quat::IDENTITY,
        pos,
        scale: glam::Vec3::ONE,
    }
}

#[test]
fn frame_camera_uses_the_frame_alpha() {
    let budgets = crate::mem::MemBudgets {
        max_entities: 32,
        ..crate::mem::MemBudgets::default()
    };
    let mut world = crate::world::World::with_capacity(&budgets);
    let target = world.spawn((
        pose(glam::Vec3::new(10.0, 0.0, 0.0)),
        crate::world::PrevTransform(pose(glam::Vec3::ZERO)),
    ));
    let mut rig = crate::camera::CameraRig::new(0.0, 0.0);
    rig.target = Some(target);
    world.spawn((rig,));
    let mut time = crate::time::Time::new(120);
    time.alpha = 0.5;
    let mut camera = crate::render::CameraView::default();
    super::frame_camera(&mut world, &time, &mut camera);
    assert_eq!(camera.eye, glam::Vec3::new(5.4, 1.5, 4.0));
}

#[test]
fn frame_camera_propagates_before_it_reads_the_eye() {
    let budgets = crate::mem::MemBudgets {
        max_entities: 32,
        ..crate::mem::MemBudgets::default()
    };
    let mut world = crate::world::World::with_capacity(&budgets);
    let parent = world.spawn((pose(glam::Vec3::ZERO), crate::world::Static));
    let child = world.spawn((
        pose(glam::Vec3::new(3.0, 0.0, 0.0)),
        crate::world::GlobalTransform(glam::Affine3A::from_translation(glam::Vec3::new(
            100.0, 100.0, 100.0,
        ))),
    ));
    world.set_parent(child, Some(parent));
    let mut rig = crate::camera::CameraRig::new(0.0, 0.0);
    rig.target = Some(child);
    world.spawn((rig,));
    let time = crate::time::Time::new(120);
    let mut camera = crate::render::CameraView {
        eye: glam::Vec3::new(9.0, 8.0, 7.0),
        ..crate::render::CameraView::default()
    };
    super::frame_camera(&mut world, &time, &mut camera);
    assert_eq!(camera.eye, glam::Vec3::new(3.4, 1.5, 4.0));
}
