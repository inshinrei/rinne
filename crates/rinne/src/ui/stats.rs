use std::fmt::Write;

use arrayvec::ArrayString;

use crate::diag::{BudgetRow, Counter, Diagnostics};

pub(super) fn show(egui: &egui::Context, diag: &Diagnostics) {
    let latest = latest_frame(diag);
    let fps = if latest.is_finite() && latest > 0.0 {
        1.0 / latest
    } else {
        0.0
    };
    let mut samples = [0.0; 240];
    let count = copy_recent(diag, &mut samples);
    egui::Window::new("Stats")
        .default_pos([12.0, 12.0])
        .fade_in(false)
        .show(egui, |ui| {
            ui.label(number("fps ", fps, 0).as_str());
            ui.label(number("p50 ", diag.frame_p50_ms(), 1).as_str());
            ui.label(number("p99 ", diag.frame_p99_ms(), 1).as_str());
            ui.label(number("tick p50 ", diag.tick_p50_ms(), 1).as_str());
            ui.label(number("tick p99 ", diag.tick_p99_ms(), 1).as_str());
            graph(ui, &samples[..count]);
            for row in diag.rows() {
                let line = row_line(row);
                if row.over {
                    ui.colored_label(egui::Color32::from_rgb(220, 40, 40), line.as_str());
                } else {
                    ui.label(line.as_str());
                }
            }
            if !diag.gpu.valid {
                ui.label("gpu n/a");
            }
            for (counter, label) in COUNTERS {
                let line = counter_line(label, diag.counters[counter as usize]);
                ui.label(line.as_str());
            }
            let ring = number(
                "ring ",
                diag.counters[Counter::RingUsedPct as usize] as f32,
                1,
            );
            ui.label(ring.as_str());
        });
}

const COUNTERS: [(Counter, &str); 14] = [
    (Counter::TickAllocs, "tick allocs "),
    (Counter::FrameAllocsOurs, "frame allocs ours "),
    (Counter::FrameAllocsWgpu, "frame allocs wgpu "),
    (Counter::FrameAllocsUi, "frame allocs ui "),
    (Counter::AudioAllocs, "frame allocs audio "),
    (Counter::ArenaTickHigh, "arena tick "),
    (Counter::ArenaFrameHigh, "arena frame "),
    (Counter::QueriesPerTick, "queries "),
    (Counter::DrawCalls, "draws "),
    (Counter::Instances, "instances "),
    (Counter::CpuAssetBytes, "cpu assets "),
    (Counter::GpuAssetBytes, "gpu assets "),
    (Counter::Rss, "rss "),
    (Counter::OverflowDrops, "drops "),
];

fn latest_frame(diag: &Diagnostics) -> f32 {
    let len = diag.frame_times.len();
    if len == 0 {
        0.0
    } else {
        diag.frame_times.get(len - 1).unwrap_or(0.0)
    }
}

fn copy_recent(diag: &Diagnostics, out: &mut [f32; 240]) -> usize {
    let len = diag.frame_times.len();
    let count = len.min(out.len());
    let skip = len - count;
    for (index, sample) in out.iter_mut().take(count).enumerate() {
        *sample = diag.frame_times.get(skip + index).unwrap_or(0.0) * 1000.0;
    }
    count
}

fn graph(ui: &mut egui::Ui, samples: &[f32]) {
    let (response, painter) = ui.allocate_painter(egui::vec2(240.0, 48.0), egui::Sense::hover());
    let rect = response.rect;
    let stroke = egui::Stroke::new(1.0, egui::Color32::from_rgb(180, 220, 160));
    painter.line_segment([rect.left_top(), rect.right_top()], stroke);
    painter.line_segment([rect.right_top(), rect.right_bottom()], stroke);
    painter.line_segment([rect.right_bottom(), rect.left_bottom()], stroke);
    painter.line_segment([rect.left_bottom(), rect.left_top()], stroke);
    if samples.len() < 2 {
        return;
    }
    let mut low = samples[0];
    let mut high = samples[0];
    for sample in samples {
        low = low.min(*sample);
        high = high.max(*sample);
    }
    let span = (high - low).max(1e-6);
    let mut previous = graph_point(rect, samples.len(), 0, samples[0], low, span);
    for index in 1..samples.len() {
        let point = graph_point(rect, samples.len(), index, samples[index], low, span);
        painter.line_segment([previous, point], stroke);
        previous = point;
    }
}

fn graph_point(
    rect: egui::Rect,
    count: usize,
    index: usize,
    sample: f32,
    low: f32,
    span: f32,
) -> egui::Pos2 {
    let t = index as f32 / (count - 1) as f32;
    let norm = ((sample - low) / span).clamp(0.0, 1.0);
    egui::pos2(
        rect.left() + t * rect.width(),
        rect.bottom() - norm * rect.height(),
    )
}

fn row_line(row: &BudgetRow) -> ArrayString<64> {
    let mut buf = ArrayString::new();
    let written = match row.ms {
        None => write!(buf, "{} n/a / {:.3}", row.name, row.budget_ms),
        Some(ms) => write!(buf, "{} {:.3} / {:.3}", row.name, ms, row.budget_ms),
    };
    if written.is_err() {
        buf.clear();
    }
    buf
}

fn counter_line(label: &str, value: f64) -> ArrayString<64> {
    let mut buf = ArrayString::new();
    let whole = value as u64;
    if write!(buf, "{label}{whole}").is_err() {
        buf.clear();
    }
    buf
}

fn number(prefix: &str, value: f32, decimals: u8) -> ArrayString<64> {
    let mut buf = ArrayString::new();
    let written = match decimals {
        0 => write!(buf, "{prefix}{value:.0}"),
        1 => write!(buf, "{prefix}{value:.1}"),
        _ => write!(buf, "{prefix}{value:.3}"),
    };
    if written.is_err() {
        buf.clear();
    }
    buf
}

#[cfg(test)]
mod tests {
    use crate::diag::Diagnostics;
    use crate::diag::latch_scope as scope;
    use crate::mem::MemBudgets;
    use crate::time::{FixedStepper, Time};
    use crate::ui::DebugUi;
    use crate::world::World;

    #[cfg(feature = "parkour")]
    type LiveTune = crate::parkour::TuningFile;
    #[cfg(not(feature = "parkour"))]
    type LiveTune = crate::ui::NoTune;

    struct Harness {
        ui: DebugUi,
        egui: egui::Context,
        world: World,
        time: Time,
        diag: Diagnostics,
        stepper: FixedStepper,
        tuning: LiveTune,
    }

    impl Harness {
        fn open() -> Self {
            #[cfg(feature = "parkour")]
            let tuning = crate::parkour::TuningFile::memory(crate::parkour::Tunables::default());
            #[cfg(not(feature = "parkour"))]
            let tuning = crate::ui::NoTune;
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

        fn draw(&mut self) -> egui::FullOutput {
            let Harness {
                ui,
                egui,
                world,
                time,
                diag,
                stepper,
                tuning,
            } = self;
            let mut output = egui.run_pass(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(800.0, 600.0),
                    )),
                    ..Default::default()
                },
                |ctx| ui.draw(ctx, world, time, diag, stepper, tuning),
            );
            output.textures_delta.clear();
            output
        }
    }

    #[test]
    fn an_over_row_paints_red_and_an_idle_row_does_not() {
        let mut harness = Harness::open();
        {
            scope!("frame.diag");
            let start = crate::diag::now_ns();
            while crate::diag::now_ns().saturating_sub(start) <= 50_000 {
                std::hint::spin_loop();
            }
        }
        harness.diag.latch();
        harness.ui.visible = true;
        let _ = harness.draw();
        let output = harness.draw();
        let over = label_color(&output.shapes, "frame.diag").expect("frame.diag");
        let idle = label_color(&output.shapes, "input.latch").expect("input.latch");
        assert!(is_red(over), "{over:?}");
        assert!(!is_red(idle), "{idle:?}");
    }

    fn label_color(shapes: &[egui::epaint::ClippedShape], needle: &str) -> Option<egui::Color32> {
        shapes
            .iter()
            .find_map(|clipped| shape_color(&clipped.shape, needle))
    }

    fn shape_color(shape: &egui::Shape, needle: &str) -> Option<egui::Color32> {
        match shape {
            egui::Shape::Text(text) if text.galley.text().contains(needle) => {
                Some(glyph_color(text))
            }
            egui::Shape::Vec(list) => list.iter().find_map(|item| shape_color(item, needle)),
            _ => None,
        }
    }

    fn is_red(color: egui::Color32) -> bool {
        let [r, g, _, _] = color.to_array();
        r > 180 && g < 80
    }

    fn glyph_color(text: &egui::epaint::TextShape) -> egui::Color32 {
        text.override_text_color
            .or_else(|| {
                text.galley
                    .job
                    .sections
                    .first()
                    .map(|section| section.format.color)
            })
            .unwrap_or(text.fallback_color)
    }
}
