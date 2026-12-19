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
