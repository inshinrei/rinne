use glam::Vec3;
use rapier3d::prelude::{Collider, ColliderHandle, QueryFilter as RapierFilter, QueryFilterFlags};

use super::Meta;
use super::types::{ColliderId, QueryFilter, SurfaceTag, finite_vec};

pub(crate) fn tag_of(meta: &[Meta], id: ColliderId) -> SurfaceTag {
    let Some(slot) = meta.get(id.index() as usize) else {
        return SurfaceTag::default();
    };
    if !slot.live() || slot.generation != id.generation() {
        return SurfaceTag::default();
    }
    slot.tag
}

pub(super) fn id_of(meta: &[Meta], handle: ColliderHandle) -> Option<ColliderId> {
    let (index, generation) = handle.into_raw_parts();
    let slot = meta.get(index as usize)?;
    if !slot.live() || slot.generation != generation {
        return None;
    }
    Some(ColliderId::new(index, generation))
}

pub(super) fn tag_matches(meta: &[Meta], handle: ColliderHandle, want: Option<SurfaceTag>) -> bool {
    let Some(want) = want else {
        return true;
    };
    let (index, generation) = handle.into_raw_parts();
    let Some(slot) = meta.get(index as usize) else {
        return false;
    };
    slot.live() && slot.generation == generation && slot.tag == want
}

pub(super) fn unit_dir(origin: Vec3, dir: Vec3, max: f32) -> Option<Vec3> {
    if !finite_vec(origin) || !finite_vec(dir) || !max.is_finite() || max < 0.0 {
        return None;
    }
    let len_sq = dir.length_squared();
    if len_sq == 0.0 {
        return None;
    }
    let unit = dir / len_sq.sqrt();
    if unit.is_finite() { Some(unit) } else { None }
}

pub(super) fn flags_for(filter: &QueryFilter, sensors_only: bool) -> QueryFilterFlags {
    if sensors_only {
        QueryFilterFlags::EXCLUDE_SOLIDS
    } else if filter.exclude_sensors {
        QueryFilterFlags::EXCLUDE_SENSORS
    } else {
        QueryFilterFlags::empty()
    }
}

pub(super) fn scene_filter<'a>(
    flags: QueryFilterFlags,
    use_pred: bool,
    pred: &'a dyn Fn(ColliderHandle, &Collider) -> bool,
) -> RapierFilter<'a> {
    RapierFilter {
        flags,
        predicate: use_pred.then_some(pred),
        ..RapierFilter::default()
    }
}
