use std::mem::size_of;

use arrayvec::ArrayVec;
use glam::Vec3;

use crate::physics::{ColliderId, Queries, QueryFilter, QueryShape, ShapeHit, SurfaceTag};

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
        if !probe_ok(body, gp, pos) {
            return GroundInfo::default();
        }
        let shape = capsule(body);
        let lift = cast_lift(body);
        let center = pos + Vec3::Y * (body.height * 0.5 + lift);
        let filter = QueryFilter {
            exclude_sensors: true,
            only_tags: None,
        };
        let reach = gp.snap_distance + body.skin + lift;
        let mut skipped = ArrayVec::<ColliderId, 4>::new();
        let Some(hit) = cast_down(
            q,
            shape,
            center,
            reach,
            filter,
            &mut skipped,
            pos.y + body.radius,
        ) else {
            return missed(pos, gp.snap_distance);
        };
        let info = ground_hit(q, shape, center, body, gp, pos, &hit);
        let steep = !clears_slope(info.normal.y, gp.slope_limit) && info.normal.y > WALL_Y;
        if info.grounded || steep {
            return info;
        }
        let Some(id) = info.collider else {
            return info;
        };
        if skipped.try_push(id).is_err() {
            return info;
        }
        let Some(lower) = cast_down(
            q,
            shape,
            center,
            reach,
            filter,
            &mut skipped,
            pos.y + body.radius,
        ) else {
            return info;
        };
        let stepped = ground_hit(q, shape, center, body, gp, pos, &lower);
        if stepped.grounded { stepped } else { info }
    }

    pub fn snap_to_ground(
        q: &mut Queries<'_>,
        body: &Body,
        gp: &GroundParams,
        pos: Vec3,
    ) -> GroundSnap {
        let info = Self::probe_ground(q, body, gp, pos);
        let pos = if info.grounded {
            pos - Vec3::Y * info.distance
        } else {
            pos
        };
        GroundSnap { pos, info }
    }
}

fn missed(pos: Vec3, snap_distance: f32) -> GroundInfo {
    GroundInfo {
        point: pos,
        distance: snap_distance,
        ..GroundInfo::default()
    }
}

fn ground_hit(
    q: &mut Queries<'_>,
    shape: QueryShape,
    center: Vec3,
    body: &Body,
    gp: &GroundParams,
    pos: Vec3,
    hit: &ShapeHit,
) -> GroundInfo {
    let lift = cast_lift(body);
    let distance = (hit.toi - body.skin - lift).max(0.0);
    let normal = ground_normal(q, shape, center, body.skin, hit).unwrap_or(Vec3::ZERO);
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

const WALL_Y: f32 = 0.05;
const LIFT_COS: f32 = 0.05;

fn cast_lift(body: &Body) -> f32 {
    body.radius * (1.0 - LIFT_COS) / LIFT_COS + body.skin
}

fn cast_down(
    q: &mut Queries<'_>,
    shape: QueryShape,
    center: Vec3,
    reach: f32,
    filter: QueryFilter,
    skipped: &mut ArrayVec<ColliderId, 4>,
    max_point_y: f32,
) -> Option<ShapeHit> {
    loop {
        let hit = q.shape_cast_excluding(shape, center, Vec3::NEG_Y, reach, filter, skipped)?;
        if hit.point.y <= max_point_y {
            return Some(hit);
        }
        if skipped.try_push(hit.collider).is_err() {
            return None;
        }
    }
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
