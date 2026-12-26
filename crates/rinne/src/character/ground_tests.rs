use std::mem::size_of;

use glam::{Affine3A, Quat, Vec3};

use crate::diag::testing::assert_zero_alloc;
use crate::mem::MemBudgets;
use crate::physics::{ColliderShape, PhysicsWorld, SurfaceTag};

use super::{ANY_SLOPE, Body, GroundInfo, GroundParams, Motor};

const RADIUS: f32 = 0.35;
const HEIGHT: f32 = 1.8;
const SKIN: f32 = 0.02;

fn body() -> Body {
    Body {
        radius: RADIUS,
        height: HEIGHT,
        skin: SKIN,
    }
}

fn world() -> PhysicsWorld {
    PhysicsWorld::with_capacity(&MemBudgets {
        max_colliders: 64,
        ..MemBudgets::default()
    })
}

fn finish(world: &mut PhysicsWorld) {
    world.update_queries();
    let _ = world.take_stats();
}

fn cuboid(world: &mut PhysicsWorld, center: Vec3, half: Vec3) {
    world.add_static(
        ColliderShape::Cuboid { half },
        Affine3A::from_translation(center),
        SurfaceTag::default(),
    );
}

fn floor() -> PhysicsWorld {
    let mut world = world();
    cuboid(
        &mut world,
        Vec3::new(0.0, -0.5, 0.0),
        Vec3::new(8.0, 0.5, 8.0),
    );
    finish(&mut world);
    world
}

fn beam() -> PhysicsWorld {
    let mut world = world();
    cuboid(
        &mut world,
        Vec3::new(0.0, -0.05, 0.0),
        Vec3::new(2.0, 0.05, 0.05),
    );
    finish(&mut world);
    world
}

struct Ramp {
    half: Vec3,
    pose: Affine3A,
    normal: Vec3,
    low: Vec3,
    axis: Vec3,
}

impl Ramp {
    fn rising(angle_deg: f32) -> Self {
        let angle = angle_deg.to_radians();
        let rot = Quat::from_rotation_x(-angle);
        let half = Vec3::new(3.0, 0.25, 3.0);
        let low = Vec3::new(0.0, -0.5, 1.0);
        let center = low - rot * Vec3::new(0.0, half.y, -half.z);
        Self {
            half,
            pose: Affine3A::from_rotation_translation(rot, center),
            normal: rot * Vec3::Y,
            low,
            axis: rot * Vec3::Z,
        }
    }

    fn point(&self, along: f32) -> Vec3 {
        self.low + self.axis * along
    }
}

fn ramp_world(angle_deg: f32) -> (PhysicsWorld, Ramp) {
    let ramp = Ramp::rising(angle_deg);
    let mut world = world();
    cuboid(
        &mut world,
        Vec3::new(0.0, -0.5, 8.0),
        Vec3::new(6.0, 0.5, 16.0),
    );
    world.add_static(
        ColliderShape::Cuboid { half: ramp.half },
        ramp.pose,
        SurfaceTag::default(),
    );
    finish(&mut world);
    (world, ramp)
}

fn ramp_only(angle_deg: f32) -> (PhysicsWorld, Ramp) {
    let ramp = Ramp::rising(angle_deg);
    let mut world = world();
    world.add_static(
        ColliderShape::Cuboid { half: ramp.half },
        ramp.pose,
        SurfaceTag::default(),
    );
    finish(&mut world);
    (world, ramp)
}

fn near(got: f32, want: f32) {
    assert!((got - want).abs() < 1e-3, "{got} vs {want}");
}

fn params(slope_deg: f32) -> GroundParams {
    GroundParams {
        slope_limit: slope_deg.to_radians(),
        ..GroundParams::default()
    }
}

struct Walk {
    max_y: f32,
    end_y: f32,
    on_face: bool,
    face_grounded: bool,
    all_grounded: bool,
}

fn walk(angle_deg: f32, slope_limit: f32, wish: Vec3, ticks: u32, start: Vec3) -> Walk {
    let (mut world, ramp) = ramp_world(angle_deg);
    let gp = GroundParams {
        slope_limit,
        ..GroundParams::default()
    };
    let body = body();
    let mut pos = start;
    let mut max_y = pos.y;
    let mut on_face = false;
    let mut face_grounded = true;
    let mut all_grounded = true;
    let dt = 1.0 / 120.0;
    for _ in 0..ticks {
        let _ = world.take_stats();
        let moved =
            Motor::move_and_slide(&mut world.queries(), &body, 4, slope_limit, pos, wish, dt);
        pos = moved.pos;
        if moved.velocity.y <= 1e-3
            && let Some(snapped) = Motor::snap_to_ground(&mut world.queries(), &body, &gp, pos)
        {
            pos = snapped;
        }
        let info = Motor::probe_ground(&mut world.queries(), &body, &gp, pos);
        max_y = max_y.max(pos.y);
        all_grounded &= info.grounded;
        if info.normal.dot(ramp.normal) > 0.99 {
            on_face = true;
            face_grounded &= info.grounded;
        }
    }
    Walk {
        max_y,
        end_y: pos.y,
        on_face,
        face_grounded,
        all_grounded,
    }
}

#[test]
fn defaults_are_the_ground_table() {
    let gp = GroundParams::default();
    assert_eq!(gp.slope_limit, 46.0_f32.to_radians());
    assert_eq!(gp.snap_distance, 0.30);
    assert_eq!(gp.perch_radius, 0.15);
    let info = GroundInfo::default();
    assert_eq!(info.normal, Vec3::Y);
    assert_eq!(info.point, Vec3::ZERO);
    assert_eq!(info.ground_velocity, Vec3::ZERO);
    assert_eq!(info.collider, None);
    assert_eq!(info.distance, 0.0);
    assert_eq!(info.tag, SurfaceTag::default());
    assert!(!info.grounded);
    assert!(!info.walkable);
    assert_eq!(size_of::<GroundParams>(), 12);
    assert_eq!(size_of::<GroundInfo>(), 60);
}

#[test]
fn flat_floor_under_the_feet_is_ground() {
    let mut world = floor();
    let gp = GroundParams::default();
    let info = Motor::probe_ground(&mut world.queries(), &body(), &gp, Vec3::ZERO);
    assert!(info.grounded, "{info:?}");
    assert!(info.walkable);
    near(info.normal.x, 0.0);
    near(info.normal.y, 1.0);
    near(info.normal.z, 0.0);
    near(info.distance, 0.0);
    assert!(info.collider.is_some());
    assert_eq!(info.ground_velocity, Vec3::ZERO);
    let stats = world.take_stats();
    assert_eq!(stats.shape_casts, 1, "{stats:?}");
    assert_eq!(stats.contacts, 0, "{stats:?}");
}

#[test]
fn snap_closes_a_gap_inside_the_reach_and_misses_past_it() {
    let mut world = floor();
    let gp = GroundParams::default();
    let low = Vec3::new(0.0, 0.20, 0.0);
    let info = Motor::probe_ground(&mut world.queries(), &body(), &gp, low);
    near(info.distance, 0.20 - SKIN);
    let snapped = Motor::snap_to_ground(&mut world.queries(), &body(), &gp, low).unwrap();
    near(snapped.y, SKIN);
    near(snapped.x, 0.0);
    near(snapped.z, 0.0);

    let high = Vec3::new(0.0, 0.50, 0.0);
    assert!(Motor::snap_to_ground(&mut world.queries(), &body(), &gp, high).is_none());
    let missed = Motor::probe_ground(&mut world.queries(), &body(), &gp, high);
    assert!(!missed.grounded, "{missed:?}");
    near(missed.distance, gp.snap_distance);
    assert_eq!(missed.point, high);
}

#[test]
fn a_46_degree_face_is_ground_and_a_47_is_not() {
    let limit = params(46.0);
    for angle in [46.0_f32, 47.0] {
        let (mut world, ramp) = ramp_only(angle);
        let feet = ramp.point(3.0);
        let info = Motor::probe_ground(&mut world.queries(), &body(), &limit, feet);
        assert!(info.collider.is_some(), "{angle} {info:?}");
        assert!(
            info.normal.dot(ramp.normal) > 0.99,
            "{angle} {info:?} vs {}",
            ramp.normal
        );
        assert_eq!(info.grounded, angle == 46.0, "{angle} {info:?}");
        assert_eq!(info.walkable, angle == 46.0, "{angle} {info:?}");
        let stats = world.take_stats();
        assert_eq!(stats.shape_casts, 1, "{angle} {stats:?}");
        assert_eq!(stats.contacts, 0, "{angle} {stats:?}");
    }
}

#[test]
fn a_steep_face_stays_the_ground_when_a_floor_is_behind_it() {
    let (mut world, ramp) = ramp_only(47.0);
    let feet = ramp.point(3.0);
    cuboid(
        &mut world,
        Vec3::new(feet.x, feet.y - 0.35, feet.z),
        Vec3::new(4.0, 0.2, 4.0),
    );
    finish(&mut world);
    let info = Motor::probe_ground(&mut world.queries(), &body(), &params(46.0), feet);
    assert!(info.collider.is_some(), "{info:?}");
    assert!(
        info.normal.dot(ramp.normal) > 0.99,
        "{info:?} vs {}",
        ramp.normal
    );
    assert!(!info.grounded, "{info:?}");
    assert!(!info.walkable, "{info:?}");
}

#[test]
fn perch_keeps_a_centered_beam_and_drops_a_shifted_one() {
    let mut world = beam();
    let gp = GroundParams::default();
    let allowance = (RADIUS - gp.perch_radius).max(0.0);
    near(allowance, 0.20);
    let centered = Motor::probe_ground(&mut world.queries(), &body(), &gp, Vec3::ZERO);
    assert!(centered.grounded, "{centered:?}");
    assert!(centered.walkable, "{centered:?}");
    let shift = Vec3::new(0.0, 0.0, 0.26);
    let edge = Motor::probe_ground(&mut world.queries(), &body(), &gp, shift);
    assert!(edge.collider.is_some(), "{edge:?}");
    assert!(edge.normal.y > 0.9, "{edge:?}");
    let flat = Vec3::new(edge.point.x - shift.x, 0.0, edge.point.z - shift.z).length();
    assert!(flat > allowance, "{flat} vs {allowance} {edge:?}");
    assert!(!edge.grounded, "{edge:?}");
    assert!(!edge.walkable, "{edge:?}");
}

#[test]
fn hub_climbs_46_degrees_and_stops_at_47() {
    let limit = 46.0_f32.to_radians();
    let wish = Vec3::new(0.0, 0.0, 4.0);
    let climbed = walk(46.0, limit, wish, 360, Vec3::ZERO);
    assert!(
        climbed.on_face,
        "never reached the 46 face, max {}",
        climbed.max_y
    );
    assert!(climbed.face_grounded, "left the ground on the 46 face");
    assert!(climbed.max_y > 0.5, "{}", climbed.max_y);

    let blocked = walk(47.0, limit, wish, 360, Vec3::ZERO);
    assert!(blocked.max_y <= 0.05, "{}", blocked.max_y);

    let open = walk(47.0, ANY_SLOPE, wish, 360, Vec3::ZERO);
    assert!(open.max_y > 0.5, "{}", open.max_y);
}

#[test]
fn downhill_ramp_and_stairs_stay_grounded() {
    let limit = 46.0_f32.to_radians();
    let ramp = Ramp::rising(20.0);
    let start = ramp.point(5.0);
    let down = walk(20.0, limit, Vec3::new(0.0, 0.0, -4.0), 240, start);
    assert!(down.all_grounded, "ramp end y {}", down.end_y);
    assert!(down.end_y < start.y - 0.5, "{} -> {}", start.y, down.end_y);

    let mut stairs = stepped(0.20, 3);
    let gp = params(46.0);
    let body = body();
    let mut pos = Vec3::new(0.0, 0.60, 0.4);
    let dt = 1.0 / 120.0;
    for _ in 0..240 {
        let info = step(
            &mut stairs,
            &body,
            &gp,
            &mut pos,
            Vec3::new(0.0, 0.0, 4.0),
            dt,
        );
        assert!(info.grounded, "{pos:?} {info:?}");
    }
    assert!(pos.y < 0.05, "{pos:?}");

    let mut drop = stepped(0.40, 1);
    let mut pos = Vec3::new(0.0, 0.40, 0.4);
    let mut saw_ground = false;
    let mut saw_air = false;
    for _ in 0..180 {
        let info = step(
            &mut drop,
            &body,
            &gp,
            &mut pos,
            Vec3::new(0.0, 0.0, 4.0),
            dt,
        );
        saw_ground |= info.grounded;
        saw_air |= !info.grounded;
    }
    assert!(saw_ground);
    assert!(saw_air, "{pos:?}");
}

fn stepped(drop: f32, count: u32) -> PhysicsWorld {
    let mut world = world();
    cuboid(
        &mut world,
        Vec3::new(0.0, -0.5, 6.0),
        Vec3::new(3.0, 0.5, 12.0),
    );
    for index in 0..count {
        let top = drop * (count - index) as f32;
        let z = index as f32 * 2.0 + 1.0;
        cuboid(
            &mut world,
            Vec3::new(0.0, top - 0.1, z),
            Vec3::new(2.0, 0.1, 1.0),
        );
    }
    finish(&mut world);
    world
}

fn step(
    world: &mut PhysicsWorld,
    body: &Body,
    gp: &GroundParams,
    pos: &mut Vec3,
    wish: Vec3,
    dt: f32,
) -> GroundInfo {
    let _ = world.take_stats();
    let moved = Motor::move_and_slide(
        &mut world.queries(),
        body,
        4,
        gp.slope_limit,
        *pos,
        wish,
        dt,
    );
    *pos = moved.pos;
    if moved.velocity.y <= 1e-3
        && let Some(snapped) = Motor::snap_to_ground(&mut world.queries(), body, gp, *pos)
    {
        *pos = snapped;
    }
    Motor::probe_ground(&mut world.queries(), body, gp, *pos)
}

#[test]
fn bad_ground_input_does_not_query() {
    let mut world = floor();
    let body = body();
    let cases = [
        (Vec3::new(f32::NAN, 0.0, 0.0), GroundParams::default()),
        (
            Vec3::ZERO,
            GroundParams {
                snap_distance: -0.1,
                ..GroundParams::default()
            },
        ),
        (
            Vec3::ZERO,
            GroundParams {
                perch_radius: -1.0,
                ..GroundParams::default()
            },
        ),
        (
            Vec3::ZERO,
            GroundParams {
                slope_limit: 2.0,
                ..GroundParams::default()
            },
        ),
    ];
    for (pos, gp) in cases {
        let _ = world.take_stats();
        let info = Motor::probe_ground(&mut world.queries(), &body, &gp, pos);
        assert_eq!(info, GroundInfo::default());
        assert_eq!(world.take_stats().total, 0);
        assert!(Motor::snap_to_ground(&mut world.queries(), &body, &gp, pos).is_none());
        assert_eq!(world.take_stats().total, 0);
    }

    let kept = Vec3::new(1.0, 2.0, 3.0);
    for slope in [2.0_f32, f32::NAN, -0.1] {
        let _ = world.take_stats();
        let result = Motor::move_and_slide(
            &mut world.queries(),
            &body,
            4,
            slope,
            kept,
            Vec3::new(4.0, 0.0, 0.0),
            0.5,
        );
        assert!(result.hits.is_empty());
        assert_eq!(result.velocity, Vec3::ZERO);
        assert_eq!(result.pos, kept);
        assert_eq!(world.take_stats().total, 0);
    }
}

#[test]
fn probe_and_snap_allocate_nothing() {
    let mut floor = floor();
    let mut beam = beam();
    let (mut ramp, ramp_geo) = ramp_only(46.0);
    let mut stairs = stepped(0.20, 3);
    let body = body();
    let gp = GroundParams::default();
    let on_ramp = ramp_geo.point(3.0);
    let on_lip = Vec3::new(0.0, 0.557, 2.233);
    assert_zero_alloc("probe_ground", 4, 8, || {
        let _ = Motor::probe_ground(&mut floor.queries(), &body, &gp, Vec3::ZERO);
        let _ = Motor::snap_to_ground(&mut floor.queries(), &body, &gp, Vec3::new(0.0, 0.20, 0.0));
        let _ = Motor::probe_ground(&mut beam.queries(), &body, &gp, Vec3::ZERO);
        let _ = Motor::snap_to_ground(&mut beam.queries(), &body, &gp, Vec3::new(0.0, 0.50, 0.0));
        let _ = Motor::probe_ground(&mut ramp.queries(), &body, &gp, on_ramp);
        let _ = Motor::probe_ground(&mut stairs.queries(), &body, &gp, on_lip);
    });
}
