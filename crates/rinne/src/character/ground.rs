use std::mem::size_of;

use arrayvec::ArrayVec;
use glam::Vec3;

use crate::physics::{ColliderId, Queries, QueryFilter, QueryShape, RayHit, ShapeHit, SurfaceTag};

use super::{
    Body, Motor, body_rejected, capsule, clears_slope, contact_normal, in_shell, plane_of,
    slope_rejected,
};

pub const ANY_SLOPE: f32 = core::f32::consts::FRAC_PI_2;

#[derive(Copy, Clone, Debug, PartialEq)]
pub struct GroundParams {
    pub slope_limit: f32,
    pub snap_distance: f32,
    pub perch_radius: f32,
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub struct GroundInfo {
    pub normal: Vec3,
    pub point: Vec3,
    pub ground_velocity: Vec3,
    pub collider: Option<ColliderId>,
    pub distance: f32,
    pub tag: SurfaceTag,
    pub grounded: bool,
    pub walkable: bool,
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub struct GroundSnap {
    pub pos: Vec3,
    pub info: GroundInfo,
}

const _: () = assert!(size_of::<GroundParams>() == 12);
const _: () = assert!(size_of::<GroundInfo>() == 60);
const _: () = assert!(size_of::<GroundSnap>() == 72);

impl Default for GroundParams {
    fn default() -> Self {
        Self {
            slope_limit: 46.0_f32.to_radians(),
            snap_distance: 0.30,
            perch_radius: 0.15,
        }
    }
}

impl Default for GroundInfo {
    fn default() -> Self {
        Self {
            normal: Vec3::Y,
            point: Vec3::ZERO,
            ground_velocity: Vec3::ZERO,
            collider: None,
            distance: 0.0,
            tag: SurfaceTag::default(),
            grounded: false,
            walkable: false,
        }
    }
}

impl Motor {
    pub fn probe_ground(
        q: &mut Queries<'_>,
        body: &Body,
        gp: &GroundParams,
        pos: Vec3,
    ) -> GroundInfo {
        Self::probe_along(q, body, gp, pos, Vec3::ZERO)
    }

    fn probe_along(
        q: &mut Queries<'_>,
        body: &Body,
        gp: &GroundParams,
        pos: Vec3,
        travel: Vec3,
    ) -> GroundInfo {
        if !probe_ok(body, gp, pos) {
            return GroundInfo::default();
        }
        let shape = capsule(body);
        let filter = QueryFilter {
            exclude_sensors: true,
            only_tags: None,
        };
        let cast = Seek {
            feet: pos,
            snap: gp.snap_distance,
            shape,
            filter,
            skip: None,
        };
        let Some(found) = seek(q, body, &cast) else {
            return missed(pos, gp.snap_distance);
        };
        let info = ground_hit(q, shape, body, gp, pos, &found);
        let steep = !clears_slope(info.normal.y, gp.slope_limit) && info.normal.y > 1e-3;
        if info.grounded || steep {
            return info;
        }
        let Some(id) = info.collider else {
            return info;
        };
        let again = Seek {
            skip: Some(id),
            ..cast
        };
        let Some(lower) = seek(q, body, &again) else {
            return info;
        };
        let stepped = ground_hit(q, shape, body, gp, pos, &lower);
        // A lip in front of the travel is the step being climbed. The floor
        // under that search is the surface the body left. A lip behind the
        // travel is an edge already passed, and the lower hit is the next tread.
        if stepped.grounded && keeps_lower(pos, found.hit.point, travel) {
            stepped
        } else {
            info
        }
    }

    pub fn snap_to_ground(
        q: &mut Queries<'_>,
        body: &Body,
        gp: &GroundParams,
        pos: Vec3,
        travel: Vec3,
    ) -> GroundSnap {
        let info = Self::probe_along(q, body, gp, pos, travel);
        let pos = if info.grounded {
            let dropped = pos.y - info.distance;
            // A flat lip sits on the side of the capsule. The raw distance
            // plants the feet below that lip and into the riser. Stop one
            // skin above the contact. A point under the feet keeps the drop.
            let along = Vec3::new(info.point.x - pos.x, 0.0, info.point.z - pos.z).length();
            let y = if info.normal.y > 0.99 && along > body.skin {
                dropped.max(info.point.y + body.skin)
            } else {
                dropped
            };
            Vec3::new(pos.x, y, pos.z)
        } else {
            pos
        };
        GroundSnap { pos, info }
    }
}

fn keeps_lower(feet: Vec3, lip: Vec3, travel: Vec3) -> bool {
    let horiz = Vec3::new(travel.x, 0.0, travel.z);
    let span = horiz.length();
    if span <= 1e-6 {
        return true;
    }
    let to_lip = Vec3::new(lip.x - feet.x, 0.0, lip.z - feet.z);
    to_lip.dot(horiz) <= 1e-3 * span
}

fn missed(pos: Vec3, snap_distance: f32) -> GroundInfo {
    GroundInfo {
        point: pos,
        distance: snap_distance,
        ..GroundInfo::default()
    }
}

struct Found {
    hit: ShapeHit,
    center: Vec3,
    lift: f32,
}

fn ground_hit(
    q: &mut Queries<'_>,
    shape: QueryShape,
    body: &Body,
    gp: &GroundParams,
    pos: Vec3,
    found: &Found,
) -> GroundInfo {
    let hit = &found.hit;
    let distance = (hit.toi - body.skin - found.lift).max(0.0);
    let normal = ground_normal(q, shape, found.center, body.skin, hit).unwrap_or(Vec3::ZERO);
    let walkable =
        clears_slope(normal.y, gp.slope_limit) && perched(body, gp, pos, hit.point, normal);
    GroundInfo {
        normal,
        point: hit.point,
        ground_velocity: Vec3::ZERO,
        collider: Some(hit.collider),
        distance,
        tag: q.tag(hit.collider),
        grounded: walkable,
        walkable,
    }
}

fn probe_ok(body: &Body, gp: &GroundParams, pos: Vec3) -> bool {
    pos.is_finite()
        && !body_rejected(body)
        && gp.snap_distance.is_finite()
        && gp.snap_distance >= 0.0
        && !slope_rejected(gp.slope_limit)
        && gp.perch_radius.is_finite()
        && gp.perch_radius >= 0.0
}

const LIFT_COS: f32 = 0.05;
const CAST_MIN_Y: f32 = 1e-4;

struct Face {
    normal: Vec3,
    point: Vec3,
    collider: Option<ColliderId>,
}

impl Face {
    fn flat(feet: Vec3) -> Self {
        Self {
            normal: Vec3::Y,
            point: feet,
            collider: None,
        }
    }

    fn ray(hit: &RayHit) -> Self {
        Self {
            normal: hit.normal,
            point: hit.point,
            collider: Some(hit.collider),
        }
    }
}

fn cast_lift(body: &Body) -> f32 {
    body.radius * (1.0 - LIFT_COS) / LIFT_COS + body.skin
}

fn lift_for(body: &Body, normal_y: f32) -> f32 {
    let cos = normal_y.max(LIFT_COS);
    (body.radius * (1.0 - cos) / cos + body.skin).min(cast_lift(body))
}

struct Seek {
    feet: Vec3,
    snap: f32,
    shape: QueryShape,
    filter: QueryFilter,
    skip: Option<ColliderId>,
}

fn seek(q: &mut Queries<'_>, body: &Body, cast: &Seek) -> Option<Found> {
    let mut origin = cast.feet + Vec3::Y * (body.height + cast_lift(body) + body.skin);
    let mut skipped = ArrayVec::<ColliderId, 8>::new();
    if let Some(id) = cast.skip {
        skipped.try_push(id).ok()?;
    }
    let ceiling = cast.feet.y + body.radius;
    for _ in 0..skipped.capacity() + 1 {
        let max = origin.y - cast.feet.y + cast.snap;
        if max <= body.skin {
            return None;
        }
        let Some(hit) = q.raycast(origin, Vec3::NEG_Y, max, cast.filter) else {
            return cast_found(q, body, cast, Face::flat(cast.feet), &skipped);
        };
        if Some(hit.collider) == cast.skip {
            return cast_found(q, body, cast, Face::flat(cast.feet), &skipped);
        }
        let overhead = hit.normal.y <= 0.0 || hit.point.y > ceiling;
        if !overhead {
            return cast_found(q, body, cast, Face::ray(&hit), &skipped);
        }
        if !skipped.contains(&hit.collider) && skipped.try_push(hit.collider).is_err() {
            return None;
        }
        let below = under_hit(q, &hit, body.skin);
        if below >= origin.y {
            return None;
        }
        origin.y = below;
    }
    None
}

fn under_hit(q: &Queries<'_>, hit: &RayHit, skin: f32) -> f32 {
    q.overhead_exit(hit.collider, hit.point, hit.normal) - skin
}

fn cast_found(
    q: &mut Queries<'_>,
    body: &Body,
    cast: &Seek,
    face: Face,
    skipped: &[ColliderId],
) -> Option<Found> {
    let sunk = (face.point.y - cast.feet.y).max(0.0);
    let lift = lift_for(body, face.normal.y) + sunk;
    let center = cast.feet + Vec3::Y * (body.height * 0.5 + lift);
    let reach = cast.snap + body.skin + lift;
    let mut hit =
        q.shape_cast_excluding(cast.shape, center, Vec3::NEG_Y, reach, cast.filter, skipped)?;
    if hit.normal.y <= CAST_MIN_Y || skipped.contains(&hit.collider) {
        return None;
    }
    let above = hit.point.y > cast.feet.y + body.radius;
    let flatter = hit.normal.y > face.normal.y + 1e-3;
    if above && flatter && face.collider == Some(hit.collider) {
        hit.normal = face.normal;
        hit.point = face.point;
        hit.toi = lift + body.skin;
        hit.started_penetrating = false;
    }
    Some(Found { hit, center, lift })
}

fn perched(body: &Body, gp: &GroundParams, feet: Vec3, point: Vec3, normal: Vec3) -> bool {
    let raw = Vec3::new(point.x - feet.x, 0.0, point.z - feet.z);
    let axis = Vec3::new(normal.x, 0.0, normal.z);
    let along = axis.length();
    let support = if along > 1e-4 {
        let dir = axis / along;
        raw - dir * raw.dot(dir)
    } else {
        raw
    };
    let allowance = (body.radius - gp.perch_radius).max(0.0);
    support.length() <= allowance
}

fn ground_normal(
    q: &mut Queries<'_>,
    shape: QueryShape,
    center: Vec3,
    skin: f32,
    hit: &ShapeHit,
) -> Option<Vec3> {
    let dir = Vec3::NEG_Y;
    let sunk = in_shell(hit, skin);
    let mut normal = hit.normal;
    if sunk
        && q.cuboid_face(hit.collider, hit.normal, dir).is_none()
        && let Some(contact) = contact_normal(q, shape, center, skin, hit.collider, &[])
    {
        normal = contact;
    }
    plane_of(q, hit.collider, normal, dir, sunk)
}
