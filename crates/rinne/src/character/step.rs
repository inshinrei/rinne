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
const FLAT: f32 = 0.9;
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
    let support = tread_under(q, body, step, slope_limit, feet, hit, normal);
    if !wants_step(step, support, hit, normal) {
        return None;
    }
    let horizontal = Vec3::new(velocity.x, 0.0, velocity.z);
    let speed = horizontal.length();
    if !speed.is_finite() || speed < 1e-6 || !time_left.is_finite() || time_left <= 0.0 {
        return None;
    }
    let dir = horizontal / speed;
    let wished = speed * time_left;
    // A short tick leaves the capsule a radius short of the lip. The search
    // still reaches radius + skin. The landing below stops on the lip.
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
    // The sweep uses the contact lip so a short tread is not cleared.
    let rise = (hit.point.y - feet.y + body.skin).clamp(body.skin, step.height);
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
    // Clearance is how far the search may look. A flat top keeps that
    // distance. A vertical riser stops one skin short of the next face.
    // The body lands on the lip, not at this distance.
    let clearance = landing_reach(&forward, dir, feet, distance, body.radius, body.skin)?;
    // A face that already clears the slope is a ramp behind the curb, not
    // the next riser. The slide keeps that face. A stair corner is steeper.
    if let Some(shape_normal) = forward.shape_normal
        && shape_normal.y < FLAT
        && clears_slope(shape_normal.y, slope_limit)
    {
        return None;
    }
    let raised = rise + body.skin;
    // The search looks past a short wish. Land on the lip. A flat top still
    // drops from the end of the search, where a slope past that lip shows up.
    let face = (hit.point - feet).dot(dir).max(0.0);
    let forward_travel = (face + body.skin).clamp(0.0, clearance);
    // A long clear search still has to see a slope past the lip. A search
    // that ends on the lip drops there, so the cast does not start in a
    // ceiling or the next riser.
    let down_at = if clearance > forward_travel + body.radius {
        clearance
    } else {
        forward_travel
    };
    let down = cast(
        q,
        shape,
        center + Vec3::Y * raised + dir * down_at,
        Vec3::NEG_Y,
        rise + body.skin,
        body.skin,
        filter,
        ignored,
    );
    let down_normal = down.normal?;
    if !clears_slope(down_normal.y, slope_limit) {
        return None;
    }
    if down.point.y - support > step.height + SLACK {
        return None;
    }
    let mut y = feet.y + raised - down.travel;
    if normal.y.abs() < HORIZONTAL {
        y = y.max(hit.point.y);
    }
    // The cap is the tread under the feet. A capsule on a short lip hangs
    // below that tread, so a feet-relative cap reads a legal rise as too high.
    if y <= feet.y || y > support + step.height + body.skin + SLACK {
        return None;
    }
    // The lip is short of the rest of this wish. Spending the tick here keeps
    // the slide from taking another cast.
    Some(Landed {
        pos: Vec3::new(
            feet.x + dir.x * forward_travel,
            y,
            feet.z + dir.z * forward_travel,
        ),
        time_left: 0.0,
    })
}

fn wants_step(step: Step, support: f32, hit: &ShapeHit, normal: Vec3) -> bool {
    step.grounded
        && step.height.is_finite()
        && step.height > 0.0
        && normal.y.abs() < HORIZONTAL
        && hit.point.y - support <= step.height + SLACK
}

fn tread_under(
    q: &mut Queries<'_>,
    body: &Body,
    step: Step,
    slope_limit: f32,
    feet: Vec3,
    hit: &ShapeHit,
    normal: Vec3,
) -> f32 {
    let over = hit.point.y - feet.y;
    let marginal = step.grounded
        && step.height.is_finite()
        && normal.y.abs() < HORIZONTAL
        && over > step.height + SLACK
        && over <= step.height + body.skin;
    if !marginal {
        return feet.y;
    }
    let info = super::Motor::probe_ground(
        q,
        body,
        &super::GroundParams {
            slope_limit,
            ..super::GroundParams::default()
        },
        feet,
    );
    if info.grounded && info.point.y <= hit.point.y {
        info.point.y
    } else {
        feet.y
    }
}

struct Cast {
    travel: f32,
    normal: Option<Vec3>,
    shape_normal: Option<Vec3>,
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
            shape_normal: None,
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
        shape_normal: Some(hit.normal),
        point: hit.point,
    }
}

fn landing_reach(
    cast: &Cast,
    dir: Vec3,
    feet: Vec3,
    distance: f32,
    radius: f32,
    skin: f32,
) -> Option<f32> {
    let Some(normal) = cast.shape_normal else {
        return Some(distance);
    };
    if normal.y < -HORIZONTAL {
        return None;
    }
    if normal.y >= FLAT {
        return Some(distance);
    }
    if normal.y >= HORIZONTAL {
        let along = (cast.point - feet).dot(dir) - radius;
        return Some(along.clamp(0.0, distance));
    }
    if dir.dot(normal) > super::OPPOSE {
        return Some(distance);
    }
    if cast.travel <= 1e-3 {
        return None;
    }
    Some((cast.travel - skin).clamp(0.0, distance))
}
