use std::mem::size_of;

use glam::{Affine3A, Quat, Vec3};

use crate::diag::testing::assert_zero_alloc;
use crate::mem::MemBudgets;
use crate::physics::{ColliderShape, PhysicsWorld, QueryStats, Sensor, SensorKind, SurfaceTag};

use super::{ANY_SLOPE, Body, Character, Motor, MoveResult, SlideHit, Step};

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

fn cuboid(world: &mut PhysicsWorld, center: Vec3, half: Vec3) {
    world.add_static(
        ColliderShape::Cuboid { half },
        Affine3A::from_translation(center),
        SurfaceTag::default(),
    );
}

fn scene(solids: &[(Vec3, Vec3)]) -> PhysicsWorld {
    let mut world = world();
    for &(center, half) in solids {
        cuboid(&mut world, center, half);
    }
    world.update_queries();
    let _ = world.take_stats();
    world
}

fn wall() -> PhysicsWorld {
    scene(&[(Vec3::new(2.0, 1.0, 0.0), Vec3::new(0.5, 2.0, 4.0))])
}

fn crease() -> PhysicsWorld {
    scene(&[
        (Vec3::new(2.0, 1.0, 0.0), Vec3::new(0.5, 2.0, 4.0)),
        (Vec3::new(0.0, 1.0, 2.0), Vec3::new(4.0, 2.0, 0.5)),
    ])
}

fn thin_wall() -> PhysicsWorld {
    scene(&[(Vec3::new(3.0, 1.0, 0.0), Vec3::new(0.01, 2.0, 4.0))])
}

fn close_wall() -> PhysicsWorld {
    scene(&[(Vec3::new(0.41, 1.0, 0.0), Vec3::new(0.01, 2.0, 4.0))])
}

fn open_floor() -> PhysicsWorld {
    scene(&[(Vec3::new(0.0, -0.5, 0.0), Vec3::new(8.0, 0.5, 8.0))])
}

fn stairs() -> PhysicsWorld {
    let mut world = world();
    for index in 0..3 {
        let step = index as f32;
        cuboid(
            &mut world,
            Vec3::new(0.0, 0.1 + step * 0.2, 1.2 + step * 0.4),
            Vec3::new(1.0, 0.1, 0.2),
        );
    }
    world.update_queries();
    let _ = world.take_stats();
    world
}

fn slide(
    world: &mut PhysicsWorld,
    pos: Vec3,
    velocity: Vec3,
    dt: f32,
    max_slides: u32,
) -> (MoveResult, QueryStats) {
    let result = Motor::move_and_slide(
        &mut world.queries(),
        &body(),
        max_slides,
        ANY_SLOPE,
        Step::NONE,
        pos,
        velocity,
        dt,
    );
    (result, world.take_stats())
}

fn near(got: f32, want: f32) {
    assert!((got - want).abs() < 1e-3, "{got} vs {want}");
}

fn on_near_side(pos: Vec3) {
    assert!(pos.x + RADIUS <= 1.5 + 1e-3, "x {}", pos.x);
    assert!(pos.z + RADIUS <= 1.5 + 1e-3, "z {}", pos.z);
}

#[test]
fn size_is_36() {
    assert_eq!(size_of::<Character>(), 36);
}

#[test]
fn slide_hit_is_32() {
    assert_eq!(size_of::<SlideHit>(), 32);
}

#[test]
fn move_result_is_288_bytes() {
    assert_eq!(size_of::<MoveResult>(), 288);
    assert_eq!(size_of::<Step>(), 8);
}

#[test]
fn default_stands_at_the_origin_facing_neg_z() {
    let character = Character::default();
    assert_eq!(character.pos, Vec3::ZERO);
    assert_eq!(character.vel, Vec3::ZERO);
    assert_eq!(character.facing, Vec3::NEG_Z);
}

#[test]
fn wall_at_45_degrees_keeps_tangential_speed() {
    let mut world = wall();
    let (first, _) = slide(&mut world, Vec3::ZERO, Vec3::new(4.0, 0.0, 4.0), 0.5, 4);
    near(first.velocity.x, 0.0);
    near(first.velocity.y, 0.0);
    near(first.velocity.z, 4.0);
    assert!(first.pos.x + RADIUS <= 1.5 + 1e-3, "{}", first.pos.x);
    assert!(first.pos.z > 0.0, "{}", first.pos.z);
    let (second, _) = slide(&mut world, first.pos, first.velocity, 0.5, 4);
    assert!(second.pos.x + RADIUS <= 1.5 + 1e-3, "{}", second.pos.x);
    near(second.velocity.z, 4.0);
}

#[test]
fn corner_crease_stops() {
    let mut world = crease();
    let (first, _) = slide(&mut world, Vec3::ZERO, Vec3::new(4.0, 0.0, 4.0), 1.0, 4);
    assert!(first.velocity.length() < 0.05, "{}", first.velocity);
    on_near_side(first.pos);
    let (second, _) = slide(&mut world, first.pos, first.velocity, 1.0, 4);
    assert!((second.pos - first.pos).length() < 1e-3, "{}", second.pos);
}

#[test]
fn acute_crease_keeps_the_along_speed() {
    let mut world = world();
    cuboid(
        &mut world,
        Vec3::new(1.0, 1.0, 0.0),
        Vec3::new(0.5, 2.0, 4.0),
    );
    world.add_static(
        ColliderShape::Cuboid {
            half: Vec3::new(0.05, 2.0, 3.0),
        },
        Affine3A::from_rotation_translation(
            Quat::from_rotation_y(60.0_f32.to_radians()),
            Vec3::new(0.275, 1.0, -0.476),
        ),
        SurfaceTag::default(),
    );
    world.update_queries();
    let _ = world.take_stats();
    let (result, _) = slide(&mut world, Vec3::ZERO, Vec3::new(2.0, 3.0, -1.0), 0.5, 4);
    let horizontal = Vec3::new(result.velocity.x, 0.0, result.velocity.z).length();
    assert!(horizontal < 0.05, "{}", result.velocity);
    near(result.velocity.y, 3.0);
}

#[test]
fn a_five_degree_wall_keeps_its_tilt() {
    let mut world = world();
    world.add_static(
        ColliderShape::Cuboid {
            half: Vec3::new(0.05, 2.0, 4.0),
        },
        Affine3A::from_rotation_translation(
            Quat::from_rotation_z(5.0_f32.to_radians()),
            Vec3::new(0.5, 1.0, 0.0),
        ),
        SurfaceTag::default(),
    );
    world.update_queries();
    let _ = world.take_stats();
    let (result, _) = slide(&mut world, Vec3::ZERO, Vec3::new(4.0, 0.0, 0.0), 0.5, 4);
    assert!(
        result.velocity.y.abs() > 0.2,
        "tilt snapped {}",
        result.velocity
    );
}

#[test]
fn fast_move_does_not_tunnel() {
    let velocity = Vec3::new(30.0, 0.0, 0.0);
    let mut short = close_wall();
    let (short, _) = slide(&mut short, Vec3::ZERO, velocity, 1.0 / 60.0, 4);
    assert!(short.pos.x + RADIUS < 0.40 + 1e-3, "{}", short.pos.x);
    assert!(short.pos.x > 0.0, "{}", short.pos.x);
    near(short.velocity.x, 0.0);

    let mut long = thin_wall();
    let (long, _) = slide(&mut long, Vec3::ZERO, velocity, 0.5, 4);
    assert!(long.pos.x + RADIUS < 2.99 + 1e-3, "{}", long.pos.x);
    assert!(long.pos.x > 1.0, "{}", long.pos.x);
    near(long.velocity.x, 0.0);
    near(long.velocity.y, 0.0);
    near(long.velocity.z, 0.0);
}

#[test]
fn sensor_in_the_path_is_ignored() {
    let mut world = world();
    world.add_sensor(Sensor {
        kind: SensorKind::KillVolume,
        shape: ColliderShape::Sphere { r: 0.5 },
        pose: Affine3A::from_translation(Vec3::new(1.0, 0.9, 0.0)),
    });
    world.update_queries();
    let _ = world.take_stats();
    let velocity = Vec3::new(4.0, 0.0, 0.0);
    let (result, _) = slide(&mut world, Vec3::ZERO, velocity, 0.5, 4);
    assert!(result.hits.is_empty());
    assert_eq!(result.velocity, velocity);
    near(result.pos.x, 2.0);
}

#[test]
fn max_slides_clamps_to_the_loop_bounds() {
    let mut wall = wall();
    let (slid, _) = slide(&mut wall, Vec3::ZERO, Vec3::new(4.0, 0.0, 4.0), 0.5, 0);
    near(slid.velocity.x, 0.0);
    near(slid.velocity.z, 4.0);
    assert!(slid.pos.z > 0.0, "{}", slid.pos.z);
    assert!(slid.pos.x + RADIUS <= 1.5 + 1e-3, "{}", slid.pos.x);

    let mut corner = crease();
    let (stopped, stats) = slide(&mut corner, Vec3::ZERO, Vec3::new(4.0, 0.0, 4.0), 1.0, 100);
    assert!(stopped.velocity.length() < 0.05, "{}", stopped.velocity);
    on_near_side(stopped.pos);
    assert!(stats.shape_casts <= 8, "{}", stats.shape_casts);
}

#[test]
fn rejected_input_does_not_query() {
    let mut world = wall();
    let samples = [
        (
            Vec3::new(f32::NAN, 0.0, 0.0),
            Vec3::new(4.0, 0.0, 0.0),
            0.5,
            body(),
        ),
        (Vec3::ZERO, Vec3::new(f32::INFINITY, 0.0, 0.0), 0.5, body()),
        (Vec3::ZERO, Vec3::new(4.0, 0.0, 0.0), -0.1, body()),
        (
            Vec3::ZERO,
            Vec3::new(4.0, 0.0, 0.0),
            0.5,
            Body {
                height: 0.5,
                ..body()
            },
        ),
        (
            Vec3::ZERO,
            Vec3::new(4.0, 0.0, 0.0),
            0.5,
            Body {
                radius: 0.0,
                ..body()
            },
        ),
        (
            Vec3::ZERO,
            Vec3::new(4.0, 0.0, 0.0),
            0.5,
            Body {
                skin: -0.01,
                ..body()
            },
        ),
        (
            Vec3::ZERO,
            Vec3::new(4.0, 0.0, 0.0),
            0.5,
            Body {
                skin: 0.0,
                ..body()
            },
        ),
        (
            Vec3::new(1.0, 2.0, 3.0),
            Vec3::new(1.0e30, 0.0, 0.0),
            1.0e30,
            body(),
        ),
    ];
    for (pos, velocity, dt, sample) in samples {
        let _ = world.take_stats();
        let result = Motor::move_and_slide(
            &mut world.queries(),
            &sample,
            4,
            ANY_SLOPE,
            Step::NONE,
            pos,
            velocity,
            dt,
        );
        assert!(result.hits.is_empty());
        assert_eq!(result.velocity, Vec3::ZERO);
        let want = if pos.is_finite() { pos } else { Vec3::ZERO };
        assert_eq!(result.pos, want);
        assert_eq!(world.take_stats().total, 0);
    }
}

#[test]
fn zero_dt_and_zero_velocity_do_not_query() {
    let mut world = wall();
    let kept = Vec3::new(1.0, 2.0, 3.0);
    let velocity = Vec3::new(4.0, 0.0, 0.0);
    let still = Motor::move_and_slide(
        &mut world.queries(),
        &body(),
        4,
        ANY_SLOPE,
        Step::NONE,
        kept,
        velocity,
        0.0,
    );
    assert_eq!(still.pos, kept);
    assert_eq!(still.velocity, velocity);
    assert!(still.hits.is_empty());
    let stopped = Motor::move_and_slide(
        &mut world.queries(),
        &body(),
        4,
        ANY_SLOPE,
        Step::NONE,
        kept,
        Vec3::ZERO,
        0.5,
    );
    assert_eq!(stopped.pos, kept);
    assert_eq!(stopped.velocity, Vec3::ZERO);
    assert!(stopped.hits.is_empty());
    assert_eq!(world.take_stats().total, 0);
}

#[test]
fn query_ceiling_is_six() {
    let scenes = [
        (open_floor(), Vec3::new(4.0, 0.0, 0.0), 0.25),
        (wall(), Vec3::new(4.0, 0.0, 4.0), 0.5),
        (crease(), Vec3::new(4.0, 0.0, 4.0), 1.0),
        (stairs(), Vec3::new(0.0, 0.0, 4.0), 0.5),
    ];
    for (mut world, velocity, dt) in scenes {
        let (_, stats) = slide(&mut world, Vec3::ZERO, velocity, dt, 4);
        assert!(stats.shape_casts >= 1, "{}", stats.shape_casts);
        assert!(stats.total <= 6, "{}", stats.total);
    }
}

#[test]
fn move_and_slide_allocates_nothing() {
    let mut wall = wall();
    let mut crease = crease();
    let body = body();
    assert_zero_alloc("move_and_slide", 4, 8, || {
        let _ = Motor::move_and_slide(
            &mut wall.queries(),
            &body,
            4,
            ANY_SLOPE,
            Step::NONE,
            Vec3::ZERO,
            Vec3::new(4.0, 0.0, 4.0),
            0.5,
        );
        let _ = Motor::move_and_slide(
            &mut crease.queries(),
            &body,
            4,
            ANY_SLOPE,
            Step::NONE,
            Vec3::ZERO,
            Vec3::new(4.0, 0.0, 4.0),
            1.0,
        );
    });
}
