use std::ops::RangeInclusive;

use arrayvec::ArrayVec;

use super::{DebugUi, PanelFlags};
use crate::config::ConfigError;

pub struct TunField<'a> {
    pub name: &'static str,
    pub unit: &'static str,
    pub value: &'a mut f32,
    pub range: RangeInclusive<f32>,
}

pub trait TunableFields {
    fn fields<'a>(&'a mut self, out: &mut ArrayVec<TunField<'a>, 128>);
}

pub trait TuneFile {
    fn save(&mut self) -> Result<(), ConfigError>;
    fn reload(&mut self) -> Result<(), ConfigError>;
    fn reset_defaults(&mut self);
    fn error(&self) -> Option<&str>;
}

#[derive(Default)]
pub struct NoTune;

impl TunableFields for NoTune {
    fn fields<'a>(&'a mut self, _out: &mut ArrayVec<TunField<'a>, 128>) {}
}

impl TuneFile for NoTune {
    fn save(&mut self) -> Result<(), ConfigError> {
        Ok(())
    }

    fn reload(&mut self) -> Result<(), ConfigError> {
        Ok(())
    }

    fn reset_defaults(&mut self) {}

    fn error(&self) -> Option<&str> {
        None
    }
}

pub fn tunables_editor(ui: &mut egui::Ui, values: &mut impl TunableFields) -> bool {
    let mut fields = ArrayVec::new();
    values.fields(&mut fields);
    let mut changed = false;
    for field in &mut fields {
        let before = *field.value;
        let range = field.range.clone();
        ui.add(
            egui::Slider::new(field.value, range)
                .text(field.name)
                .suffix(field.unit),
        );
        if *field.value != before {
            changed = true;
        }
    }
    changed
}

pub(super) fn panel<T: TuneFile + TunableFields>(
    debug: &mut DebugUi,
    egui: &egui::Context,
    tuning: &mut T,
) {
    if !debug.panels.contains(PanelFlags::TUNING) {
        return;
    }
    egui::Window::new("Tuning")
        .default_pos([280.0, 160.0])
        .default_size([480.0, 320.0])
        .fade_in(false)
        .show(egui, |ui| {
            if tunables_editor(ui, tuning) {
                debug.tuning_dirty = true;
            }
            ui.horizontal(|ui| {
                if ui.button("Save").clicked() && tuning.save().is_ok() {
                    debug.tuning_dirty = false;
                }
                if ui.button("Revert").clicked() && tuning.reload().is_ok() {
                    debug.tuning_dirty = false;
                }
                if ui.button("Reset").clicked() {
                    tuning.reset_defaults();
                    debug.tuning_dirty = true;
                }
            });
            if debug.tuning_dirty {
                ui.label("unsaved");
            }
            if let Some(err) = tuning.error() {
                ui.label(err);
            }
            #[cfg(debug_assertions)]
            if super::reset_click_on() {
                let dirty = u8::from(debug.tuning_dirty);
                tracing::info!("tuning_dirty {dirty}");
            }
        });
}

#[cfg(feature = "parkour")]
impl TunableFields for crate::parkour::Tunables {
    fn fields<'a>(&'a mut self, out: &mut ArrayVec<TunField<'a>, 128>) {
        push_ground(&mut self.ground, out);
    }
}

#[cfg(feature = "parkour")]
impl TunableFields for crate::parkour::TuningFile {
    fn fields<'a>(&'a mut self, out: &mut ArrayVec<TunField<'a>, 128>) {
        self.values.fields(out);
    }
}

#[cfg(feature = "parkour")]
impl TuneFile for crate::parkour::TuningFile {
    fn save(&mut self) -> Result<(), ConfigError> {
        crate::parkour::TuningFile::save(self)
    }

    fn reload(&mut self) -> Result<(), ConfigError> {
        crate::parkour::TuningFile::reload(self)
    }

    fn reset_defaults(&mut self) {
        crate::parkour::TuningFile::reset_defaults(self);
    }

    fn error(&self) -> Option<&str> {
        self.error_str()
    }
}

#[cfg(feature = "parkour")]
fn push_ground<'a>(
    ground: &'a mut crate::parkour::GroundTun,
    out: &mut ArrayVec<TunField<'a>, 128>,
) {
    let crate::parkour::GroundTun {
        walk_speed,
        sprint_speed,
        accel,
        friction,
        stop_speed,
        turn_rate,
        sprint_cone,
    } = ground;
    push(out, 0, walk_speed);
    push(out, 1, sprint_speed);
    push(out, 2, accel);
    push(out, 3, friction);
    push(out, 4, stop_speed);
    push(out, 5, turn_rate);
    push(out, 6, sprint_cone);
}

#[cfg(feature = "parkour")]
fn push<'a>(out: &mut ArrayVec<TunField<'a>, 128>, index: usize, value: &'a mut f32) {
    let bound = &crate::parkour::tuning::GROUND_FIELDS[index];
    out.push(TunField {
        name: bound.name,
        unit: bound.unit,
        value,
        range: bound.min..=bound.max,
    });
}
