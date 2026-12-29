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
// Parry's contact fallback allocates when a cast starts within 1e-4 of a face.
const CLEAR: f32 = 2.0e-4;
// A horizontal step cast starts this far back so it does not begin inside
// a corner. Parry allocates on that start. The reported travel stays put.
const APPROACH: f32 = 0.20;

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
    // A resting block stores the capsule center. That point is not on the lip.
    let witnessed = (hit.point - (feet + Vec3::Y * (body.height * 0.5))).length_squared() > 1e-6;
    if !wants_step(step, support, hit, normal, witnessed) {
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
    // The up sweep starts just off the floor. A body standing on a face is
    // inside the band where Parry's contact fallback allocates. The sweep
    // still covers the step plus one skin, and a ceiling in that skin stops it.
    let up = cast(
        q,
        shape,
        center + Vec3::Y * CLEAR - dir * APPROACH,
        Vec3::Y,
        step.height + body.skin - CLEAR,
        body.skin,
        filter,
        ignored,
    );
    // A short tread overlaps the next riser, so the up sweep starts inside
    // that face. A horizontal normal is the riser. A downward normal is a ceiling.
    let side_overlap =
        up.travel <= 1e-3 && up.normal.is_some_and(|normal| normal.y.abs() < HORIZONTAL);
    if !side_overlap && up.travel + CLEAR + SLACK < step.height {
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
    // The search looks past a short wish. A flat top still drops from the
    // end of the search, where a slope past that lip shows up.
    // The center has no horizontal reach. A hit on the raised sweep is the
    // face in front. A miss has no face there. The down cast stays half a
    // radius ahead, including when the search runs past that station.
    let missed = !witnessed && forward.shape_normal.is_none();
    let face = if witnessed {
        (hit.point - feet).dot(dir).max(0.0)
    } else if missed {
        (body.radius * 0.5 - body.skin).max(0.0)
    } else {
        clearance
    };
    let mount = (face + body.skin).clamp(0.0, clearance);
    // A long clear search still has to see a slope past the lip. A search
    // that ends on the lip drops there, so the cast does not start in a
    // ceiling or the next riser. A missed sweep keeps the half-radius station.
    let down_at = if missed {
        mount
    } else if clearance > mount + body.radius {
        clearance
    } else {
        mount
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
    if witnessed && normal.y.abs() < HORIZONTAL {
        // One skin above the lip. Flush with the tread, the next sweep
        // starts in the band where a shape cast allocates.
        y = y.max(hit.point.y + body.skin);
    }
    // The cap is the tread under the feet. A capsule on a short lip hangs
    // below that tread, so a feet-relative cap reads a legal rise as too high.
    if y <= feet.y || y > support + step.height + body.skin + SLACK {
        return None;
    }
    let lip = Vec3::new(feet.x + dir.x * mount, y, feet.z + dir.z * mount);
    // A long tick reaches the lip. A short tick takes the blocking face
    // only, so a later tread sampled by the search is not the body height.
    let span = (lip - feet).length();
    let along = wished.min(mount);
    let pos = if span <= wished {
        lip
    } else {
        let step_y = feet.y + rise;
        // The center is a body height above the feet. Using it as a lip
        // launches the capsule. The rise already carries that step.
        let stand = if witnessed {
            step_y.max(hit.point.y + body.skin)
        } else {
            step_y
        };
        Vec3::new(feet.x + dir.x * along, stand, feet.z + dir.z * along)
    };
    // Spending the tick keeps the slide from taking another cast.
    Some(Landed {
        pos,
        time_left: 0.0,
    })
}

pub(super) fn hold(
    q: &mut Queries<'_>,
    body: &Body,
    step: Step,
    pos: &mut Vec3,
    ignored: &[ColliderId],
) -> bool {
    let feet = *pos;
    if !step.grounded || !step.height.is_finite() || step.height <= 0.0 {
        return false;
    }
    let shape = capsule(body);
    let filter = QueryFilter {
        exclude_sensors: true,
        only_tags: None,
    };
    // The cast starts a full step above the feet, so a lip we have dipped
    // under is still in the sweep. The floor under a standing body is not.
    let down = cast(
        q,
        shape,
        feet + Vec3::Y * (body.height * 0.5 + step.height),
        Vec3::NEG_Y,
        step.height + body.skin,
        body.skin,
        filter,
        ignored,
    );
    let Some(normal) = down.normal else {
        return false;
    };
    if normal.y < 0.0 || down.travel <= 1e-3 {
        return false;
    }
    // Snap perches on a lip corner and leaves the feet a few centimetres
    // under that surface. A higher tread is the next step. Leave it for
    // the blocked sweep.
    let stand = down.point.y + body.skin;
    let rise = stand - feet.y;
    let reach = body.radius * 0.6;
    let dip = body.radius - (body.radius * body.radius - reach * reach).max(0.0).sqrt();
    let along = Vec3::new(down.point.x - feet.x, 0.0, down.point.z - feet.z).length();
    // The floor under the feet is not a lip. A rise of one skin is that
    // floor, and counting it steps a flat walk.
    if along <= body.skin
        || rise <= body.skin + 1e-3
        || rise > dip + body.skin + 1e-3
        || along > reach
    {
        return false;
    }
    pos.y = stand;
    true
}

fn wants_step(step: Step, support: f32, hit: &ShapeHit, normal: Vec3, witnessed: bool) -> bool {
    step.grounded
        && step.height.is_finite()
        && step.height > 0.0
        && normal.y.abs() < HORIZONTAL
        && (!witnessed || hit.point.y - support <= step.height + SLACK)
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
    // A horizontal sweep starts a shell back so a tick that ended in a
    // corner is cast from outside it. The reported travel stays put.
    let back = if dir.y.abs() < 0.5 { APPROACH } else { 0.0 };
    let Some(hit) = q.shape_cast_excluding(
        shape,
        from - dir * back,
        dir,
        distance + back,
        filter,
        ignored,
    ) else {
        return Cast {
            travel: distance,
            normal: None,
            shape_normal: None,
            point: Vec3::ZERO,
        };
    };
    let toi = hit.toi - back;
    let travel = if hit.started_penetrating && toi <= 1e-4 {
        0.0
    } else {
        (toi - skin).clamp(0.0, distance)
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
