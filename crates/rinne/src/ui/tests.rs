#[cfg(not(feature = "parkour"))]
use super::tune::NoTune;
#[cfg(feature = "parkour")]
use super::tune::TunField;
use super::tune::{TunableFields, TuneFile};
use super::{DebugUi, PanelFlags};
use crate::character::Character;
use crate::diag::{AllocTag, Diagnostics, alloc_scope, testing, thread_stats};
use crate::mem::MemBudgets;
use crate::time::{FixedStepper, Time};
use crate::world::World;
use glam::Vec3;

struct Harness<T: TuneFile + TunableFields> {
    ui: DebugUi,
    egui: egui::Context,
    world: World,
    time: Time,
    diag: Diagnostics,
    stepper: FixedStepper,
    tuning: T,
}

#[cfg(feature = "parkour")]
type LiveTune = crate::parkour::TuningFile;
#[cfg(not(feature = "parkour"))]
type LiveTune = NoTune;

impl<T: TuneFile + TunableFields> Harness<T> {
    fn with(tuning: T) -> Self {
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
            tuning,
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
            tuning,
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
            egui.run_pass(raw, |ctx| ui.draw(ctx, world, time, diag, stepper, tuning))
        });
        output.textures_delta.clear();
        output
    }
}

impl Harness<LiveTune> {
    fn new() -> Self {
        #[cfg(feature = "parkour")]
        let tuning = crate::parkour::TuningFile::memory(crate::parkour::Tunables::default());
        #[cfg(not(feature = "parkour"))]
        let tuning = NoTune;
        Self::with(tuning)
    }
}

fn fill_frames(diag: &mut Diagnostics) {
    for _ in 0..240 {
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

fn click<T: TuneFile + TunableFields>(harness: &mut Harness<T>, pos: egui::Pos2) {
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
fn the_overlay_starts_hidden_with_the_default_panels() {
    let ui = DebugUi::default();
    assert!(!ui.visible);
    assert!(ui.panels.contains(PanelFlags::STATS));
    assert!(ui.panels.contains(PanelFlags::CHARACTER));
    assert!(ui.panels.contains(PanelFlags::TIME));
    assert!(ui.panels.contains(PanelFlags::TUNING));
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
        tuning,
    } = &mut harness;
    testing::assert_zero_alloc("hidden ui", 1, 4, || {
        ui.draw(egui, world, time, diag, stepper, tuning);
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
        steps >= 239,
        "the 240-sample polyline is {steps} short steps"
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
    let median = median(&deltas);
    let budget = ui_alloc_budget();
    let limit = budget + budget / 10;
    eprintln!("ui_allocs median {median} head {head} tail {tail} peak {peak} budget {budget}");
    assert!(median <= limit, "ui alloc median {median} above {limit}");
}

fn ui_alloc_budget() -> u64 {
    #[derive(serde::Deserialize)]
    struct Budget {
        ui_allocs: u32,
    }
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../perf/baseline.ron");
    let text = std::fs::read_to_string(&path).unwrap_or_else(|err| panic!("read {err}"));
    let parsed: Budget = ron::from_str(&text).unwrap_or_else(|err| panic!("parse {err}"));
    u64::from(parsed.ui_allocs)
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

#[cfg(feature = "parkour")]
#[test]
fn fields_lists_the_seven_ground_names() {
    use arrayvec::ArrayVec;

    let expect = [
        ("walk_speed", 4.0_f32),
        ("sprint_speed", 7.5),
        ("accel", 10.0),
        ("friction", 8.0),
        ("stop_speed", 1.5),
        ("turn_rate", 720.0),
        ("sprint_cone", 50.0),
    ];
    {
        let mut values = crate::parkour::Tunables::default();
        let mut out: ArrayVec<TunField<'_>, 128> = ArrayVec::new();
        {
            let _guard = crate::diag::NoAllocGuard::new("fields");
            values.fields(&mut out);
        }
        assert_eq!(out.len(), expect.len());
        for (field, (name, value)) in out.iter().zip(expect) {
            assert_eq!(field.name, name);
            assert_eq!(*field.value, value);
        }
    }
    let mut file = crate::parkour::TuningFile::memory(crate::parkour::Tunables::default());
    let mut listed: ArrayVec<TunField<'_>, 128> = ArrayVec::new();
    {
        let _guard = crate::diag::NoAllocGuard::new("file fields");
        file.fields(&mut listed);
    }
    assert_eq!(listed.len(), expect.len());
    for (field, (name, _)) in listed.iter().zip(expect) {
        assert_eq!(field.name, name);
    }
}

#[cfg(feature = "parkour")]
#[test]
fn the_tuning_panel_drives_save_revert_and_reset() {
    let path = tuning_scratch();
    let loaded = crate::parkour::TuningFile::load_or_create(&path).unwrap();
    let mut harness = Harness::with(loaded);
    harness.ui.visible = true;
    let high = press_slider(&mut harness, "walk_speed", 140.0);
    let edited = harness.tuning.values.ground.walk_speed;
    assert_ne!(edited, 4.0, "slider did not move walk_speed");
    assert!(shows(&high.shapes, "unsaved"));
    let save = text_pos(&high.shapes, "Save").expect("save");
    click(&mut harness, save);
    let stored = crate::parkour::TuningFile::load_or_create(&path).unwrap();
    assert_eq!(stored.values.ground.walk_speed, edited);
    assert!(!shows(&harness.draw(Vec::new()).shapes, "unsaved"));
    let low = press_slider(&mut harness, "walk_speed", 230.0);
    assert_ne!(harness.tuning.values.ground.walk_speed, edited);
    assert!(shows(&low.shapes, "unsaved"));
    let revert = text_pos(&low.shapes, "Revert").expect("revert");
    click(&mut harness, revert);
    assert_eq!(harness.tuning.values.ground.walk_speed, edited);
    let clean = harness.draw(Vec::new());
    assert!(!shows(&clean.shapes, "unsaved"));
    let reset = text_pos(&clean.shapes, "Reset").expect("reset");
    click(&mut harness, reset);
    assert_eq!(harness.tuning.values.ground.walk_speed, 4.0);
    assert!(shows(&harness.draw(Vec::new()).shapes, "unsaved"));
}

#[cfg(feature = "parkour")]
#[test]
fn a_hot_reload_clears_unsaved() {
    let path = tuning_scratch();
    let loaded = crate::parkour::TuningFile::load_or_create(&path).unwrap();
    let mut harness = Harness::with(loaded);
    harness.ui.visible = true;
    let high = press_slider(&mut harness, "walk_speed", 140.0);
    let edited = harness.tuning.values.ground.walk_speed;
    assert_ne!(edited, 4.0, "slider did not move walk_speed");
    assert_ne!(edited, 8.0, "slider landed on the reloaded value");
    assert!(shows(&high.shapes, "unsaved"));
    let mut reloaded = crate::parkour::Tunables::default();
    reloaded.ground.walk_speed = 8.0;
    bump_save(&path, &reloaded);
    harness.ui.poll_tuning(&mut harness.tuning);
    assert_eq!(harness.tuning.values.ground.walk_speed, 8.0);
    assert!(!shows(&harness.draw(Vec::new()).shapes, "unsaved"));
}

#[cfg(feature = "parkour")]
fn bump_save(path: &std::path::Path, values: &crate::parkour::Tunables) {
    let before = std::fs::metadata(path)
        .and_then(|meta| meta.modified())
        .ok();
    crate::config::save(path, values).unwrap();
    let after = std::fs::metadata(path).unwrap().modified().unwrap();
    if before == Some(after) {
        std::thread::sleep(std::time::Duration::from_millis(20));
        crate::config::save(path, values).unwrap();
    }
}

#[cfg(feature = "parkour")]
fn tuning_scratch() -> std::path::PathBuf {
    use std::sync::atomic::{AtomicU64, Ordering};
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("rinne-r032-ui-{n}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir.join("tuning.ron")
}

#[cfg(feature = "parkour")]
fn shows(shapes: &[egui::epaint::ClippedShape], needle: &str) -> bool {
    text_pos(shapes, needle).is_some()
}

#[cfg(feature = "parkour")]
fn press_slider(harness: &mut Harness<LiveTune>, name: &str, left: f32) -> egui::FullOutput {
    let _ = harness.draw(Vec::new());
    let placed = harness.draw(Vec::new());
    let label = text_pos(&placed.shapes, name).unwrap_or_else(|| panic!("missing {name}"));
    let at = label - egui::vec2(left, 0.0);
    harness.draw(vec![egui::Event::PointerMoved(at)]);
    harness.draw(vec![egui::Event::PointerButton {
        pos: at,
        button: egui::PointerButton::Primary,
        pressed: true,
        modifiers: egui::Modifiers::default(),
    }]);
    harness.draw(vec![egui::Event::PointerButton {
        pos: at,
        button: egui::PointerButton::Primary,
        pressed: false,
        modifiers: egui::Modifiers::default(),
    }])
}
