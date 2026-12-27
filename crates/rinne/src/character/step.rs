use std::mem::size_of;

use glam::Vec3;

use crate::physics::{ColliderId, Queries, QueryFilter, QueryShape, ShapeHit};

use super::{Body, capsule, clears_slope, in_shell, plane_of};

#[derive(Copy, Clone, Debug, PartialEq)]
pub struct Step {
    pub height: f32,
    pub grounded: bool,
}

impl Step {
    pub const NONE: Self = Self {
        height: 0.0,
        grounded: false,
    };
}

const _: () = assert!(size_of::<Step>() == 8);

const HORIZONTAL: f32 = 0.3;
const SLACK: f32 = 1e-4;

pub(super) struct Landed {
    pub pos: Vec3,
    pub time_left: f32,
}

#[allow(clippy::too_many_arguments)]
pub(super) fn attempt(
    q: &mut Queries<'_>,
    body: &Body,
    step: Step,
    slope_limit: f32,
    feet: Vec3,
    velocity: Vec3,
    time_left: f32,
    hit: &ShapeHit,
    normal: Vec3,
    ignored: &[ColliderId],
) -> Option<Landed> {
    if !wants_step(step, feet, hit, normal) {
        return None;
    }
    let horizontal = Vec3::new(velocity.x, 0.0, velocity.z);
    let speed = horizontal.length();
    if !speed.is_finite() || speed < 1e-6 || !time_left.is_finite() || time_left <= 0.0 {
        return None;
    }
    let dir = horizontal / speed;
    let wished = speed * time_left;
    // A 120 Hz tick at 4 m/s is a few centimeters. The capsule is still a
    // radius short of the lip, so the forward sweep reaches at least
    // radius + skin and the feet come down on the tread. Time is spent
    // against the wish, not that probe.
    let distance = wished.max(body.radius + body.skin);
    if !wished.is_finite() || !distance.is_finite() || distance < 1e-6 {
        return None;
    }

    let shape = capsule(body);
    let filter = QueryFilter {
        exclude_sensors: true,
        only_tags: None,
    };
    let center = feet + Vec3::Y * (body.height * 0.5);
    // The up sweep goes one skin past the step. A ceiling in that skin
    // stops the rise short. Parry runs EPA, and allocates, when a sweep
    // starts within 1e-4 of a surface. The down sweep starts one skin
    // above the rise and the landing subtracts that skin.
    let up = cast(
        q,
        shape,
        center,
        Vec3::Y,
        step.height + body.skin,
        body.skin,
        filter,
        ignored,
    );
    if up.travel + SLACK < step.height {
        return None;
    }
    let rise = step.height;
    let forward = cast(
        q,
        shape,
        center + Vec3::Y * rise,
        dir,
        distance,
        body.skin,
        filter,
        ignored,
    );
    let forward_travel = forward_motion(&forward, dir, distance)?;
    let raised = rise + body.skin;
    let down = cast(
        q,
        shape,
        center + Vec3::Y * raised + dir * forward_travel,
        Vec3::NEG_Y,
        step.height + body.skin,
        body.skin,
        filter,
        ignored,
    );
    let down_normal = down.normal?;
    if !clears_slope(down_normal.y, slope_limit) {
        return None;
    }
    if down.point.y - feet.y > step.height + SLACK {
        return None;
    }
    let y = feet.y + raised - down.travel;
    if y <= feet.y || y > feet.y + step.height + body.skin {
        return None;
    }
    let along = forward_travel.min(wished);
    let time_left = (time_left - along / wished * time_left).max(0.0);
    Some(Landed {
        pos: Vec3::new(
            feet.x + dir.x * forward_travel,
            y,
            feet.z + dir.z * forward_travel,
        ),
        time_left,
    })
}

fn wants_step(step: Step, feet: Vec3, hit: &ShapeHit, normal: Vec3) -> bool {
    step.grounded
        && step.height.is_finite()
        && step.height > 0.0
        && normal.y.abs() < HORIZONTAL
        && hit.point.y - feet.y <= step.height + SLACK
}

struct Cast {
    travel: f32,
    normal: Option<Vec3>,
    point: Vec3,
}

#[allow(clippy::too_many_arguments)]
fn cast(
    q: &mut Queries<'_>,
    shape: QueryShape,
    from: Vec3,
    dir: Vec3,
    distance: f32,
    skin: f32,
    filter: QueryFilter,
    ignored: &[ColliderId],
) -> Cast {
    let Some(hit) = q.shape_cast_excluding(shape, from, dir, distance, filter, ignored) else {
        return Cast {
            travel: distance,
            normal: None,
            point: Vec3::ZERO,
        };
    };
    let travel = if hit.started_penetrating {
        0.0
    } else {
        (hit.toi - skin).clamp(0.0, distance)
    };
    let normal = plane_of(q, hit.collider, hit.normal, dir, in_shell(&hit, skin));
    Cast {
        travel,
        normal,
        point: hit.point,
    }
}

fn forward_motion(cast: &Cast, dir: Vec3, distance: f32) -> Option<f32> {
    let Some(normal) = cast.normal else {
        return Some(distance);
    };
    if normal.y >= HORIZONTAL {
        return Some(distance);
    }
    if normal.y < -HORIZONTAL {
        return None;
    }
    if dir.dot(normal) > super::OPPOSE {
        return Some(distance);
    }
    if normal.y.abs() < HORIZONTAL && cast.travel <= 1e-3 {
        return None;
    }
    Some(cast.travel)
}
