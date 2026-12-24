use winit::event::{ElementState, MouseScrollDelta, WindowEvent};

use crate::diag::{AllocTag, alloc_scope};
use crate::input::{Action, Input};
use crate::time::{FixedStepper, Time};
use crate::ui::DebugUi;

use super::{Ctx, Game};

pub(super) struct Host {
    context: egui::Context,
    events: Vec<egui::Event>,
    template: egui::RawInput,
    pointer: egui::Pos2,
}

impl Host {
    pub(super) fn new() -> Self {
        let mut template = egui::RawInput::default();
        template.viewports.insert(
            egui::ViewportId::ROOT,
            egui::ViewportInfo {
                native_pixels_per_point: Some(1.0),
                ..Default::default()
            },
        );
        Self {
            context: egui::Context::default(),
            events: Vec::with_capacity(64),
            template,
            pointer: egui::Pos2::ZERO,
        }
    }

    pub(super) fn on_window(
        &mut self,
        event: &WindowEvent,
        visible: bool,
        captured: bool,
        scale: f32,
    ) {
        if !visible || captured {
            self.events.clear();
            return;
        }
        let scale = if scale.is_finite() && scale > 0.0 {
            scale
        } else {
            1.0
        };
        match event {
            WindowEvent::CursorMoved { position, .. } => {
                let pos = egui::pos2(position.x as f32 / scale, position.y as f32 / scale);
                self.pointer = pos;
                self.events.push(egui::Event::PointerMoved(pos));
            }
            WindowEvent::MouseInput { state, button, .. } => {
                let Some(button) = pointer_button(*button) else {
                    return;
                };
                self.events.push(egui::Event::PointerButton {
                    pos: self.pointer,
                    button,
                    pressed: *state == ElementState::Pressed,
                    modifiers: egui::Modifiers::default(),
                });
            }
            WindowEvent::MouseWheel { delta, phase, .. } => {
                let (unit, delta) = match delta {
                    MouseScrollDelta::LineDelta(x, y) => {
                        (egui::MouseWheelUnit::Line, egui::vec2(*x, *y))
                    }
                    MouseScrollDelta::PixelDelta(pos) => (
                        egui::MouseWheelUnit::Point,
                        egui::vec2(pos.x as f32, pos.y as f32),
                    ),
                };
                self.events.push(egui::Event::MouseWheel {
                    unit,
                    delta,
                    phase: wheel_phase(*phase),
                    source: egui::MouseWheelSource::Unknown,
                    modifiers: egui::Modifiers::default(),
                });
            }
            _ => {}
        }
    }
}

pub(super) fn apply_debug(
    input: &mut Input,
    ui: &mut DebugUi,
    time: &mut Time,
    stepper: &mut FixedStepper,
) {
    if input.take_pressed(Action::ToggleUi) {
        ui.visible = !ui.visible;
    }
    if input.take_pressed(Action::Pause) {
        time.toggle_paused();
    }
    if input.take_pressed(Action::Step) {
        stepper.request_single_step();
    }
    if input.take_pressed(Action::SlowMo) {
        time.toggle_slow();
    }
}

pub(super) fn paint<G: Game>(
    host: &mut Host,
    ui: &mut DebugUi,
    game: &mut G,
    ctx: &mut Ctx,
    stepper: &mut FixedStepper,
) {
    if !ui.visible {
        crate::render::set_ui(&mut ctx.renderer, None);
        return;
    }
    alloc_scope(AllocTag::Ui, || {
        let paint = tessellate(host, ui, game, ctx, stepper);
        crate::render::set_ui(&mut ctx.renderer, Some(paint));
    });
    ctx.window.request_redraw();
}

fn tessellate<G: Game>(
    host: &mut Host,
    ui: &mut DebugUi,
    game: &mut G,
    ctx: &mut Ctx,
    stepper: &mut FixedStepper,
) -> crate::render::UiPaint {
    let (width, height) = ctx.window.physical_size();
    let scale = ctx.window.scale_factor() as f32;
    let scale = if scale.is_finite() && scale > 0.0 {
        scale
    } else {
        1.0
    };
    let mut raw = host.template.clone();
    let points = egui::vec2(width as f32 / scale, height as f32 / scale);
    raw.screen_rect = Some(egui::Rect::from_min_size(egui::Pos2::ZERO, points));
    raw.predicted_dt = if ctx.time.frame_dt.is_finite() && ctx.time.frame_dt > 0.0 {
        ctx.time.frame_dt
    } else {
        1.0 / 60.0
    };
    if let Some(info) = raw.viewports.get_mut(&egui::ViewportId::ROOT) {
        info.native_pixels_per_point = Some(scale);
    }
    raw.events.append(&mut host.events);
    let output = host.context.run_pass(raw, |egui| {
        ui.draw(egui, &ctx.world, &mut ctx.time, &mut ctx.diag, stepper);
        game.ui(ctx, egui);
    });
    let pixels = if output.pixels_per_point.is_finite() && output.pixels_per_point > 0.0 {
        output.pixels_per_point
    } else {
        scale
    };
    let primitives = host.context.tessellate(output.shapes, pixels);
    crate::render::UiPaint::new(primitives, output.textures_delta, pixels, [width, height])
}

fn pointer_button(button: winit::event::MouseButton) -> Option<egui::PointerButton> {
    Some(match button {
        winit::event::MouseButton::Left => egui::PointerButton::Primary,
        winit::event::MouseButton::Right => egui::PointerButton::Secondary,
        winit::event::MouseButton::Middle => egui::PointerButton::Middle,
        winit::event::MouseButton::Back => egui::PointerButton::Extra1,
        winit::event::MouseButton::Forward => egui::PointerButton::Extra2,
        winit::event::MouseButton::Other(_) => return None,
    })
}

fn wheel_phase(phase: winit::event::TouchPhase) -> egui::TouchPhase {
    match phase {
        winit::event::TouchPhase::Started => egui::TouchPhase::Start,
        winit::event::TouchPhase::Moved => egui::TouchPhase::Move,
        winit::event::TouchPhase::Ended => egui::TouchPhase::End,
        winit::event::TouchPhase::Cancelled => egui::TouchPhase::Cancel,
    }
}
