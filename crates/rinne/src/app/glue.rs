use glam::Vec3;

use crate::platform::{CursorMode, MouseButton, RawInput};

use super::{Ctx, captured_after_focus, cursor_request};

const FEED_PIXELS: f32 = 400.0;

pub(super) fn initial_feed() -> u8 {
    match std::env::var("RINNE_FEED") {
        Ok(value) if value == "glue" => 1,
        _ => 0,
    }
}

pub(super) fn on_focus(ctx: &mut Ctx, captured: &mut bool, focused: bool) {
    ctx.input.set_focused(focused);
    if !focused {
        ctx.window.set_cursor_captured(false);
    }
    *captured = captured_after_focus(*captured, focused);
}

pub(super) fn on_input(ctx: &mut Ctx, captured: &mut bool, raw: &RawInput) {
    ctx.input.handle(raw);
    if let Some(on) = cursor_request(*captured, raw) {
        let mode = ctx.window.set_cursor_captured(on);
        *captured = mode != CursorMode::Free;
    }
}

pub(super) fn take_feed(step: u8, ctx: &mut Ctx, captured: &mut bool) -> u8 {
    if !(1..=7).contains(&step) {
        return step;
    }
    let delta = |x: f32| RawInput::MouseDelta(glam::Vec2::new(x, 0.0));
    match step {
        2 | 7 => on_input(ctx, captured, &delta(FEED_PIXELS)),
        4 => on_input(ctx, captured, &delta(-FEED_PIXELS)),
        3 => on_input(
            ctx,
            captured,
            &RawInput::MouseButton {
                button: MouseButton::Left,
                pressed: true,
            },
        ),
        5 => on_focus(ctx, captured, false),
        6 => on_focus(ctx, captured, true),
        _ => {}
    }
    step + 1
}

pub(super) fn log_sample(step: u8, yaw: f32, ctx: &Ctx) {
    let forward = ctx.render_api.camera.rot * Vec3::NEG_Z;
    tracing::info!(
        "glue {step} {yaw} {} {} {}",
        ctx.input_frame.look_pitch,
        forward.x,
        ctx.input_frame.tick
    );
}
