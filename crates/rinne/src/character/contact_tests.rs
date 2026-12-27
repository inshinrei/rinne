use glam::{Affine3A, Quat, Vec3};

use crate::mem::MemBudgets;
use crate::physics::{ColliderShape, PhysicsWorld, QueryStats, SurfaceTag};

use super::{ANY_SLOPE, Body, Motor, MoveResult, Step};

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

fn finish(world: &mut PhysicsWorld) {
    world.update_queries();
    let _ = world.take_stats();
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

fn wall() -> PhysicsWorld {
    let mut world = world();
    cuboid(
        &mut world,
        Vec3::new(2.0, 1.0, 0.0),
        Vec3::new(0.5, 2.0, 4.0),
    );
    finish(&mut world);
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

fn stairs_on_floor() -> PhysicsWorld {
    let mut world = world();
    cuboid(
        &mut world,
        Vec3::new(0.0, -0.5, 0.0),
        Vec3::new(8.0, 0.5, 8.0),
    );
    for index in 0..3 {
        let step = index as f32;
        cuboid(
            &mut world,
            Vec3::new(0.0, 0.1 + step * 0.2, 1.2 + step * 0.4),
            Vec3::new(1.0, 0.1, 0.2),
        );
    }
    finish(&mut world);
    world
}

#[test]
fn horizontal_walk_on_the_floor_does_not_rise() {
    let mut world = floor();
    let mut pos = Vec3::ZERO;
    let mut vel = Vec3::new(4.0, 0.0, 0.0);
    let dt = 1.0 / 60.0;
    for _ in 0..40 {
        let (result, _) = slide(&mut world, pos, vel, dt, 4);
        assert!(result.pos.y.abs() < 1e-4, "{}", result.pos);
        assert!(result.velocity.y.abs() < 1e-4, "{:?}", result.velocity);
        assert!(result.velocity.x > 3.9, "{:?}", result.velocity);
        pos = result.pos;
        vel = result.velocity;
    }
    assert!(pos.x > 2.5, "{pos}");
}

#[test]
fn skin_gap_stops_at_the_stair() {
    let dt = 1.0 / 60.0;
    for start_y in [0.0, SKIN] {
        let mut world = stairs_on_floor();
        let mut pos = Vec3::new(0.0, start_y, 0.0);
        let mut vy = 0.0;
        for _ in 0..40 {
            vy += -20.0 * dt;
            let (result, _) = slide(&mut world, pos, Vec3::new(0.0, vy, 4.0), dt, 4);
            assert!(result.pos.y < 0.05, "start {start_y} {}", result.pos);
            assert!(result.pos.y >= -1e-3, "start {start_y} {}", result.pos);
            assert!(
                result.velocity.y < 0.2,
                "start {start_y} {:?}",
                result.velocity
            );
            pos = result.pos;
            vy = result.velocity.y;
        }
        assert!(pos.z > 0.4 && pos.z < 0.85, "start {start_y} {pos}");
        assert!(vy.abs() < 0.05, "start {start_y} {vy}");
    }
}

#[test]
fn feet_on_the_floor_keep_the_walk() {
    let mut world = floor();
    let mut pos = Vec3::ZERO;
    let mut vy = 0.0;
    let dt = 1.0 / 60.0;
    for _ in 0..30 {
        vy += -20.0 * dt;
        let (result, _) = slide(&mut world, pos, Vec3::new(4.0, vy, 0.0), dt, 4);
        assert!(result.pos.y >= -1e-3, "{}", result.pos);
        assert!(result.velocity.x > 3.5, "{:?}", result.velocity);
        assert!(result.velocity.y.abs() < 0.05, "{:?}", result.velocity);
        pos = result.pos;
        vy = result.velocity.y;
    }
    assert!(pos.x > 1.5, "{pos}");
}

#[test]
fn feet_on_the_floor_do_not_launch() {
    let mut world = floor();
    let (result, _) = slide(
        &mut world,
        Vec3::ZERO,
        Vec3::new(4.0, 0.0, 0.0),
        1.0 / 60.0,
        4,
    );
    near(result.pos.y, 0.0);
    near(result.velocity.y, 0.0);
    near(result.velocity.x, 4.0);
    near(result.pos.x, 4.0 / 60.0);
}

#[test]
fn diagonal_on_the_floor_does_not_stick() {
    let mut world = floor();
    let mut pos = Vec3::ZERO;
    let mut vy = 0.0;
    let dt = 1.0 / 60.0;
    for _ in 0..30 {
        vy += -20.0 * dt;
        let (result, _) = slide(&mut world, pos, Vec3::new(3.0, vy, 3.0), dt, 4);
        assert!(result.pos.y >= -1e-3, "{}", result.pos);
        let horizontal = Vec3::new(result.velocity.x, 0.0, result.velocity.z).length();
        assert!(horizontal > 3.5, "{:?}", result.velocity);
        pos = result.pos;
        vy = result.velocity.y;
    }
    assert!(pos.x > 1.0 && pos.z > 1.0, "{pos}");
}

#[test]
fn touching_a_wall_slides_along_it() {
    let mut world = wall();
    let (result, _) = slide(
        &mut world,
        Vec3::new(1.15, 0.0, 0.0),
        Vec3::new(0.0, 0.0, 4.0),
        1.0 / 60.0,
        4,
    );
    near(result.pos.x, 1.15);
    near(result.velocity.z, 4.0);
    assert!(result.pos.z > 0.05, "{}", result.pos);
}

#[test]
fn overlap_does_not_push_out_or_go_deeper() {
    let start = Vec3::new(1.3, 0.0, 0.0);
    let mut into = wall();
    let (into, _) = slide(&mut into, start, Vec3::new(4.0, 0.0, 0.0), 0.1, 4);
    near(into.pos.x, 1.3);
    near(into.velocity.x, 0.0);

    let mut out = wall();
    let (out, _) = slide(&mut out, start, Vec3::new(-4.0, 0.0, 0.0), 0.1, 4);
    assert!(out.pos.x < 1.2, "{}", out.pos);

    let mut along = wall();
    let (along, _) = slide(&mut along, start, Vec3::new(0.0, 0.0, 4.0), 0.1, 4);
    assert!(along.pos.z > 0.2, "{}", along.pos);
    assert!(along.pos.x <= start.x + 1e-3, "{}", along.pos);
}

#[test]
fn a_fall_keeps_the_full_horizontal_distance() {
    let mut world = floor();
    let (result, _) = slide(
        &mut world,
        Vec3::new(0.0, 1.0, 0.0),
        Vec3::new(2.0, -10.0, 0.0),
        0.25,
        4,
    );
    near(result.pos.x, 0.5);
    near(result.velocity.x, 2.0);
    near(result.velocity.y, 0.0);
    assert!((-1e-3..=0.05).contains(&result.pos.y), "{}", result.pos.y);
}

#[test]
fn floor_and_two_walls_stop() {
    let mut world = world();
    cuboid(
        &mut world,
        Vec3::new(0.0, -0.5, 0.0),
        Vec3::new(8.0, 0.5, 8.0),
    );
    cuboid(
        &mut world,
        Vec3::new(2.0, 1.0, 0.0),
        Vec3::new(0.5, 2.0, 4.0),
    );
    cuboid(
        &mut world,
        Vec3::new(0.0, 1.0, 2.0),
        Vec3::new(4.0, 2.0, 0.5),
    );
    finish(&mut world);
    let (result, stats) = slide(
        &mut world,
        Vec3::new(0.0, SKIN, 0.0),
        Vec3::new(4.0, -1.0, 4.0),
        1.0,
        8,
    );
    assert!(result.velocity.length() < 0.05, "{:?}", result.velocity);
    assert!(result.pos.x + RADIUS <= 1.5 + 1e-3, "{}", result.pos);
    assert!(result.pos.z + RADIUS <= 1.5 + 1e-3, "{}", result.pos);
    assert!(result.pos.y >= -1e-3, "{}", result.pos);
    assert!(stats.shape_casts <= 8, "{}", stats.shape_casts);
}

#[test]
fn an_axis_aligned_normal_drops_tiny_components() {
    let mut wall = wall();
    let (hit, _) = slide(&mut wall, Vec3::ZERO, Vec3::new(4.0, 0.0, 0.0), 0.5, 4);
    let normal = hit.hits[0].normal;
    assert!(normal.y.abs() < 1e-6 && normal.z.abs() < 1e-6, "{normal:?}");

    let mut floor = floor();
    let (hit, _) = slide(
        &mut floor,
        Vec3::new(0.0, 1.0, 0.0),
        Vec3::new(0.0, -4.0, 0.0),
        0.5,
        4,
    );
    let normal = hit.hits[0].normal;
    assert!(normal.x.abs() < 1e-6 && normal.z.abs() < 1e-6, "{normal:?}");
    near(normal.y, 1.0);
}

fn fan(world: &mut PhysicsWorld, theta_deg: f32, face_x: f32, face_z: f32) {
    let theta = theta_deg.to_radians();
    let rot = Quat::from_rotation_y(-theta);
    let face = Vec3::new(face_x, 2.0, face_z);
    let half_x = 1.5;
    world.add_static(
        ColliderShape::Cuboid {
            half: Vec3::new(half_x, 4.0, 25.0),
        },
        Affine3A::from_rotation_translation(rot, face + rot * Vec3::new(half_x, 0.0, 0.0)),
        SurfaceTag::default(),
    );
}

#[test]
fn a_repeated_plane_keeps_the_tangent() {
    let mut world = world();
    cuboid(
        &mut world,
        Vec3::new(2.0, 1.0, 0.0),
        Vec3::new(0.5, 2.0, 2.0),
    );
    world.add_static(
        ColliderShape::Cuboid {
            half: Vec3::new(0.05, 2.0, 0.8),
        },
        Affine3A::from_rotation_translation(
            Quat::from_rotation_y(1.5_f32.to_radians()),
            Vec3::new(1.22, 1.0, 3.0),
        ),
        SurfaceTag::default(),
    );
    finish(&mut world);
    let (result, _) = slide(&mut world, Vec3::ZERO, Vec3::new(2.0, 0.0, 6.0), 1.0, 8);
    assert!(result.velocity.z > 4.0, "duplicate plane zeroed {result:?}");
    assert!(result.pos.z > 2.0, "{}", result.pos);
}

#[test]
fn max_slides_stops_after_eight_casts() {
    let mut world = world();
    for index in 0..8 {
        let step = index as f32;
        let theta = 0.4 + step * 0.18;
        let cross_z = 8.0 + step * 1.1;
        let x_anchor = 1.5 + theta.to_radians().tan() * (cross_z - 6.0);
        fan(&mut world, theta, x_anchor, 6.0);
    }
    finish(&mut world);
    let start = Vec3::ZERO;
    let velocity = Vec3::new(1.5, 0.0, 22.0);
    let (capped, stats) = slide(&mut world, start, velocity, 1.0, 100);
    let (eight, _) = slide(&mut world, start, velocity, 1.0, 8);
    assert_eq!(capped.pos, eight.pos, "100 slides was not clamped to 8");
    assert_eq!(
        stats.shape_casts, 16,
        "pos {:?} vel {:?}",
        capped.pos, capped.velocity
    );
    assert!(capped.pos.z < 20.0, "{}", capped.pos);
}
