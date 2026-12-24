#[cfg(debug_assertions)]
use glam::Vec3;

#[cfg(debug_assertions)]
use crate::platform::MouseButton;
use crate::platform::{CursorMode, PlatformEvent, RawInput};

use super::{Ctx, captured_after_focus};

fn on_focus(ctx: &mut Ctx, captured: &mut bool, focused: bool) {
    ctx.input.set_focused(focused);
    if !focused {
        ctx.window.set_cursor_captured(false);
    }
    *captured = captured_after_focus(*captured, focused);
}

fn on_input(ctx: &mut Ctx, captured: &mut bool, raw: &RawInput, ui_visible: bool) {
    ctx.input.handle(raw);
    if let Some(on) = super::capture_request(ui_visible, *captured, raw) {
        let mode = ctx.window.set_cursor_captured(on);
        *captured = mode != CursorMode::Free;
    }
}

pub(super) fn dispatch(
    ctx: &mut Ctx,
    captured: &mut bool,
    allow_focus: bool,
    event: PlatformEvent,
    ui_visible: bool,
) {
    match event {
        PlatformEvent::Resized(size) => {
            ctx.renderer.resize(size);
            ctx.window.request_redraw();
        }
        PlatformEvent::Input(raw) => on_input(ctx, captured, &raw, ui_visible),
        PlatformEvent::Focus(focused) => {
            if allow_focus {
                on_focus(ctx, captured, focused);
            }
        }
        PlatformEvent::ScaleChanged(_) | PlatformEvent::CloseRequested => {}
    }
}

#[cfg(debug_assertions)]
const FEED_PIXELS: f32 = 400.0;

#[cfg(debug_assertions)]
pub(super) fn initial_feed() -> u8 {
    match std::env::var("RINNE_FEED") {
        Ok(value) if value == "glue" => 1,
        Ok(value) if value == "overlay" => {
            super::overlay::arm_pointer_probe();
            super::overlay::arm_paint_sample();
            8
        }
        _ => 0,
    }
}

#[cfg(debug_assertions)]
pub(super) fn click_for_overlay(ctx: &mut Ctx, captured: &mut bool, ui_visible: bool) {
    dispatch(
        ctx,
        captured,
        true,
        PlatformEvent::Input(RawInput::MouseButton {
            button: MouseButton::Left,
            pressed: true,
        }),
        ui_visible,
    );
    if ui_visible {
        tracing::info!("overlay_click {}", u8::from(*captured));
    }
}

#[cfg(debug_assertions)]
pub(super) fn take_feed(step: u8, ctx: &mut Ctx, captured: &mut bool) -> u8 {
    if !(1..=7).contains(&step) {
        return step;
    }
    let delta = |x: f32| PlatformEvent::Input(RawInput::MouseDelta(glam::Vec2::new(x, 0.0)));
    let event = match step {
        2 | 7 => Some(delta(FEED_PIXELS)),
        4 => Some(delta(-FEED_PIXELS)),
        3 => Some(PlatformEvent::Input(RawInput::MouseButton {
            button: MouseButton::Left,
            pressed: true,
        })),
        5 => Some(PlatformEvent::Focus(false)),
        6 => Some(PlatformEvent::Focus(true)),
        _ => None,
    };
    if let Some(event) = event {
        dispatch(ctx, captured, true, event, false);
    }
    step + 1
}

#[cfg(debug_assertions)]
pub(super) fn log_sample(step: u8, yaw: f32, ctx: &Ctx) {
    let forward = ctx.render_api.camera.rot * Vec3::NEG_Z;
    tracing::info!(
        "glue {step} {yaw} {} {} {}",
        ctx.input_frame.look_pitch,
        forward.x,
        ctx.input_frame.tick
    );
}
