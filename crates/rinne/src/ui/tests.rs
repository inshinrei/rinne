use super::{DebugUi, PanelFlags};
use crate::character::Character;
use crate::diag::{AllocTag, Diagnostics, alloc_scope, testing, thread_stats};
use crate::mem::MemBudgets;
use crate::time::{FixedStepper, Time};
use crate::world::World;
use glam::Vec3;

struct Harness {
    ui: DebugUi,
    egui: egui::Context,
    world: World,
    time: Time,
    diag: Diagnostics,
    stepper: FixedStepper,
}

impl Harness {
    fn new() -> Self {
        Self {
            ui: DebugUi::default(),
            egui: egui::Context::default(),
            world: World::with_capacity(&MemBudgets {
                max_entities: 8,
                ..MemBudgets::default()
            }),
            time: Time::new(120),
            diag: Diagnostics::new(),
            stepper: FixedStepper::new(8),
        }
    }

    fn draw(&mut self, events: Vec<egui::Event>) -> egui::FullOutput {
        let Harness {
            ui,
            egui,
            world,
            time,
            diag,
            stepper,
        } = self;
        let mut output = alloc_scope(AllocTag::Ui, || {
            let raw = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(800.0, 600.0),
                )),
                events,
                ..Default::default()
            };
            egui.run_pass(raw, |ctx| ui.draw(ctx, world, time, diag, stepper))
        });
        output.textures_delta.clear();
        output
    }
}

fn fill_frames(diag: &mut Diagnostics) {
    for _ in 0..120 {
        diag.record_frame(1.0 / 60.0);
    }
}

fn text_pos(shapes: &[egui::epaint::ClippedShape], needle: &str) -> Option<egui::Pos2> {
    shapes
        .iter()
        .find_map(|clipped| shape_pos(&clipped.shape, needle))
}

fn shape_pos(shape: &egui::Shape, needle: &str) -> Option<egui::Pos2> {
    match shape {
        egui::Shape::Text(text) if text.galley.text().contains(needle) => {
            Some(text.pos + text.galley.rect.center().to_vec2())
        }
        egui::Shape::Vec(list) => list.iter().find_map(|item| shape_pos(item, needle)),
        _ => None,
    }
}

fn polyline_steps(shape: &egui::Shape) -> usize {
    match shape {
        egui::Shape::LineSegment { points, .. } => {
            let dx = (points[0].x - points[1].x).abs();
            let dy = (points[0].y - points[1].y).abs();
            usize::from(dx > 0.5 && dx < 8.0 && dy < 0.5)
        }
        egui::Shape::Vec(list) => list.iter().map(polyline_steps).sum(),
        _ => 0,
    }
}

fn median(samples: &[u64]) -> u64 {
    let mut sorted = samples.to_vec();
    sorted.sort_unstable();
    sorted[sorted.len() / 2]
}

fn click(harness: &mut Harness, pos: egui::Pos2) {
    harness.draw(vec![egui::Event::PointerMoved(pos)]);
    harness.draw(vec![egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed: true,
        modifiers: egui::Modifiers::default(),
    }]);
    harness.draw(vec![egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed: false,
        modifiers: egui::Modifiers::default(),
    }]);
}

#[test]
fn the_overlay_starts_hidden_with_the_three_panels() {
    let ui = DebugUi::default();
    assert!(!ui.visible);
    assert!(ui.panels.contains(PanelFlags::STATS));
    assert!(ui.panels.contains(PanelFlags::CHARACTER));
    assert!(ui.panels.contains(PanelFlags::TIME));
    assert!(!ui.panels.contains(PanelFlags::TUNING));
    assert!(!ui.panels.contains(PanelFlags::LEVEL));
    assert!(!ui.panels.contains(PanelFlags::REPLAY));
}

#[test]
fn a_hidden_draw_allocates_nothing() {
    let mut harness = Harness::new();
    let Harness {
        ui,
        egui,
        world,
        time,
        diag,
        stepper,
    } = &mut harness;
    testing::assert_zero_alloc("hidden ui", 1, 4, || {
        ui.draw(egui, world, time, diag, stepper);
    });
}

#[test]
fn open_panels_show_the_graph_and_the_clock_buttons_work() {
    let mut harness = Harness::new();
    harness.ui.visible = true;
    fill_frames(&mut harness.diag);
    let _sizing = harness.draw(Vec::new());
    let output = harness.draw(Vec::new());
    assert!(text_pos(&output.shapes, "fps").is_some());
    assert!(text_pos(&output.shapes, "p99").is_some());
    assert!(text_pos(&output.shapes, "none").is_some());
    let steps: usize = output
        .shapes
        .iter()
        .map(|clipped| polyline_steps(&clipped.shape))
        .sum();
    assert!(
        steps >= 119,
        "the 120-sample polyline is {steps} short steps"
    );
    let mesh = harness
        .egui
        .tessellate(output.shapes, output.pixels_per_point);
    assert!(!mesh.is_empty());

    harness.world.spawn((Character {
        pos: Vec3::ZERO,
        vel: Vec3::new(3.0, 4.0, 0.0),
        facing: Vec3::NEG_Z,
    },));
    let output = harness.draw(Vec::new());
    assert!(text_pos(&output.shapes, "h 3.00").is_some());
    assert!(text_pos(&output.shapes, "v 4.00").is_some());

    let pause = text_pos(&output.shapes, "Pause").expect("pause");
    click(&mut harness, pause);
    assert!(harness.time.paused);
    let step = text_pos(&harness.draw(Vec::new()).shapes, "Step").expect("step");
    click(&mut harness, step);
    assert_eq!(harness.stepper.advance(&mut harness.time, 1.0), 1);
    assert_eq!(harness.time.tick, 1);
    let slow = text_pos(&harness.draw(Vec::new()).shapes, "Slow").expect("slow");
    click(&mut harness, slow);
    assert!((harness.time.scale - 0.1).abs() < 1e-4);
}

#[test]
fn open_draw_allocs_stay_on_ui_and_flat() {
    let mut harness = Harness::new();
    harness.ui.visible = true;
    fill_frames(&mut harness.diag);
    for _ in 0..30 {
        harness.diag.record_frame(1.0 / 60.0);
        harness.draw(Vec::new());
    }
    let mut deltas = [0; 600];
    for delta in &mut deltas {
        harness.diag.record_frame(1.0 / 60.0);
        let ours = thread_stats(AllocTag::Ours).allocs;
        let ui = thread_stats(AllocTag::Ui).allocs;
        harness.draw(Vec::new());
        assert_eq!(thread_stats(AllocTag::Ours).allocs, ours);
        *delta = thread_stats(AllocTag::Ui).allocs - ui;
    }
    let head = median(&deltas[..60]);
    let tail = median(&deltas[540..]);
    let mut ordered = deltas;
    ordered.sort_unstable();
    let peak = ordered[ordered.len() - 3];
    assert_eq!(head, tail, "ui allocs grew from {head} to {tail}");
    assert!(
        peak <= head.saturating_add(2),
        "ui alloc spike {peak} above {head}"
    );
}

#[test]
fn open_draw_median_stays_within_the_frame_budget() {
    let mut harness = Harness::new();
    harness.ui.visible = true;
    fill_frames(&mut harness.diag);
    for _ in 0..30 {
        harness.draw(Vec::new());
    }
    let mut samples = [0.0; 100];
    for sample in &mut samples {
        let start = std::time::Instant::now();
        harness.draw(Vec::new());
        *sample = start.elapsed().as_secs_f32() * 1000.0;
    }
    samples.sort_by(f32::total_cmp);
    let median = (samples[49] + samples[50]) * 0.5;
    eprintln!("ui draw median {median:.3} ms");
    assert!(median <= 0.60, "median {median:.3} ms");
}
