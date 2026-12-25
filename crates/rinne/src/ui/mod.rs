use std::fmt::Write;

use arrayvec::ArrayString;
use glam::Vec3Swizzles;

use crate::character::Character;
use crate::diag::Diagnostics;
use crate::diag::latch_scope as scope;
use crate::time::{FixedStepper, Time};
use crate::world::World;

#[derive(Copy, Clone, Eq, PartialEq)]
pub struct PanelFlags(pub u32);

impl PanelFlags {
    pub const STATS: Self = Self(1 << 0);
    pub const CHARACTER: Self = Self(1 << 1);
    pub const TUNING: Self = Self(1 << 2);
    pub const TIME: Self = Self(1 << 3);
    pub const LEVEL: Self = Self(1 << 4);
    pub const REPLAY: Self = Self(1 << 5);

    pub const fn contains(self, flag: Self) -> bool {
        self.0 & flag.0 == flag.0
    }

    pub const fn with(self, flag: Self) -> Self {
        Self(self.0 | flag.0)
    }

    pub const fn without(self, flag: Self) -> Self {
        Self(self.0 & !flag.0)
    }
}

impl std::ops::BitOr for PanelFlags {
    type Output = Self;

    fn bitor(self, rhs: Self) -> Self {
        self.with(rhs)
    }
}

#[derive(Copy, Clone, Eq, PartialEq)]
pub struct OverlayFlags(pub u32);

impl OverlayFlags {
    pub const QUERIES: Self = Self(1 << 0);
    pub const GROUND: Self = Self(1 << 1);
    pub const VELOCITY: Self = Self(1 << 2);
    pub const CAPSULE: Self = Self(1 << 3);
    pub const ZONES: Self = Self(1 << 4);
    pub const TRAIL: Self = Self(1 << 5);

    pub const fn empty() -> Self {
        Self(0)
    }

    pub const fn contains(self, flag: Self) -> bool {
        self.0 & flag.0 == flag.0
    }

    pub const fn with(self, flag: Self) -> Self {
        Self(self.0 | flag.0)
    }

    pub const fn without(self, flag: Self) -> Self {
        Self(self.0 & !flag.0)
    }
}

impl std::ops::BitOr for OverlayFlags {
    type Output = Self;

    fn bitor(self, rhs: Self) -> Self {
        self.with(rhs)
    }
}

pub struct DebugUi {
    pub visible: bool,
    pub panels: PanelFlags,
    pub overlays: OverlayFlags,
    tuning_dirty: bool,
}

impl Default for DebugUi {
    fn default() -> Self {
        Self {
            visible: false,
            panels: PanelFlags::STATS
                .with(PanelFlags::CHARACTER)
                .with(PanelFlags::TIME)
                .with(PanelFlags::TUNING),
            overlays: OverlayFlags::empty(),
            tuning_dirty: false,
        }
    }
}

impl DebugUi {
    #[cfg(feature = "parkour")]
    pub(crate) fn poll_tuning(&mut self, tuning: &mut crate::parkour::TuningFile) {
        if tuning.poll() {
            self.tuning_dirty = false;
        }
    }

    pub fn draw<T: tune::TuneFile + tune::TunableFields>(
        &mut self,
        egui: &egui::Context,
        world: &World,
        time: &mut Time,
        diag: &mut Diagnostics,
        stepper: &mut FixedStepper,
        tuning: &mut T,
    ) {
        if !self.visible {
            return;
        }
        scope!("ui.draw");
        let show_stats = self.panels.contains(PanelFlags::STATS);
        let show_character = self.panels.contains(PanelFlags::CHARACTER);
        let show_time = self.panels.contains(PanelFlags::TIME);
        if show_stats {
            stats(egui, diag);
        }
        if show_character {
            character(egui, world);
        }
        if show_time {
            clock(egui, time, stepper);
        }
        tune::panel(self, egui, tuning);
    }
}

fn stats(egui: &egui::Context, diag: &mut Diagnostics) {
    let latest = latest_frame(diag);
    let fps = if latest.is_finite() && latest > 0.0 {
        1.0 / latest
    } else {
        0.0
    };
    let p99_ms = diag.percentile(0.99) * 1000.0;
    let mut samples = [0.0; 120];
    let count = copy_recent(diag, &mut samples);
    egui::Window::new("Stats")
        .default_pos([12.0, 12.0])
        .fade_in(false)
        .show(egui, |ui| {
            ui.label(text("fps ", fps, 0).as_str());
            ui.label(text("p99 ", p99_ms, 1).as_str());
            graph(ui, &samples[..count]);
        });
}

fn character(egui: &egui::Context, world: &World) {
    let character = first_character(world);
    egui::Window::new("Character")
        .default_pos([12.0, 280.0])
        .fade_in(false)
        .show(egui, |ui| match character {
            None => {
                ui.label("none");
            }
            Some(character) => {
                ui.label(text("h ", character.vel.xz().length(), 2).as_str());
                ui.label(text("v ", character.vel.y, 2).as_str());
            }
        });
}

fn clock(egui: &egui::Context, time: &mut Time, stepper: &mut FixedStepper) {
    let hz = if time.tick_dt > 0.0 {
        (1.0 / time.tick_dt).round() as u32
    } else {
        0
    };
    egui::Window::new("Time")
        .default_pos([300.0, 12.0])
        .fade_in(false)
        .show(egui, |ui| {
            ui.horizontal(|ui| {
                if ui.button("Pause").clicked() {
                    time.toggle_paused();
                }
                if ui.button("Step").clicked() {
                    stepper.request_single_step();
                }
                if ui.button("Slow").clicked() {
                    time.toggle_slow();
                }
            });
            ui.label(text("hz ", hz as f32, 0).as_str());
            ui.label(text("scale ", time.scale, 2).as_str());
        });
}

fn first_character(world: &World) -> Option<Character> {
    let mut query = world.ecs.query::<&Character>();
    query.iter().next().copied()
}

fn latest_frame(diag: &Diagnostics) -> f32 {
    let len = diag.frame_times.len();
    if len == 0 {
        0.0
    } else {
        diag.frame_times.get(len - 1).unwrap_or(0.0)
    }
}

fn copy_recent(diag: &Diagnostics, out: &mut [f32; 120]) -> usize {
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

fn text(prefix: &str, value: f32, decimals: u8) -> ArrayString<32> {
    let mut buf = ArrayString::new();
    let written = match decimals {
        0 => write!(buf, "{prefix}{value:.0}"),
        1 => write!(buf, "{prefix}{value:.1}"),
        _ => write!(buf, "{prefix}{value:.2}"),
    };
    if written.is_err() {
        buf.clear();
    }
    buf
}

mod tune;

pub use tune::{NoTune, TunField, TunableFields, TuneFile, tunables_editor};

#[cfg(debug_assertions)]
pub(crate) fn reset_click_on() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("RINNE_FEED").ok().as_deref() == Some("reload"))
}

#[cfg(debug_assertions)]
fn reset_at() -> &'static std::sync::Mutex<Option<egui::Pos2>> {
    static AT: std::sync::Mutex<Option<egui::Pos2>> = std::sync::Mutex::new(None);
    &AT
}

#[cfg(debug_assertions)]
fn note_reset(at: egui::Pos2) {
    if !reset_click_on() {
        return;
    }
    *reset_at().lock().unwrap_or_else(|err| err.into_inner()) = Some(at);
}

#[cfg(debug_assertions)]
pub(crate) fn reset_click() -> Option<egui::Pos2> {
    if !reset_click_on() {
        return None;
    }
    *reset_at().lock().unwrap_or_else(|err| err.into_inner())
}

#[cfg(debug_assertions)]
pub(crate) fn note_reset_shapes(shapes: &[egui::epaint::ClippedShape]) {
    if !reset_click_on() {
        return;
    }
    let Some(at) = shapes
        .iter()
        .find_map(|clipped| reset_center(&clipped.shape))
    else {
        return;
    };
    note_reset(at);
}

#[cfg(debug_assertions)]
fn reset_center(shape: &egui::Shape) -> Option<egui::Pos2> {
    match shape {
        egui::Shape::Text(text) if text.galley.text() == "Reset" => {
            Some(text.pos + text.galley.rect.center().to_vec2())
        }
        egui::Shape::Vec(list) => list.iter().find_map(reset_center),
        _ => None,
    }
}

#[cfg(test)]
mod tests;
