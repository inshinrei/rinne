use glam::{Affine3A, Vec3};

use crate::diag::testing::assert_zero_alloc;
use crate::mem::MemBudgets;
use crate::physics::{ColliderShape, PhysicsWorld, QueryStats, SurfaceTag};

use super::{Body, Motor, MoveResult, Step};

const RADIUS: f32 = 0.35;
const HEIGHT: f32 = 1.8;
const SKIN: f32 = 0.02;
const FRONT: f32 = 1.0;
const START_Z: f32 = 0.2;
const END_Z: f32 = 1.05;
const SPEED: f32 = 4.0;
const RUN: f32 = 0.30;

fn body() -> Body {
    Body {
        radius: RADIUS,
        height: HEIGHT,
        skin: SKIN,
    }
}

fn slope_limit() -> f32 {
    46.0_f32.to_radians()
}

fn step_up(height: f32) -> Step {
    Step {
        height,
        grounded: true,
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

fn stair(rise: f32) -> PhysicsWorld {
    let mut world = world();
    cuboid(
        &mut world,
        Vec3::new(0.0, rise * 0.5, FRONT + RUN * 0.5),
        Vec3::new(1.0, rise * 0.5, RUN * 0.5),
    );
    finish(&mut world);
    world
}

fn place_box(world: &mut PhysicsWorld, height: f32) {
    cuboid(
        world,
        Vec3::new(0.0, height * 0.5, FRONT + 1.0),
        Vec3::new(0.5, height * 0.5, 1.0),
    );
}

fn z1_box(height: f32) -> PhysicsWorld {
    let mut world = world();
    place_box(&mut world, height);
    finish(&mut world);
    world
}

fn slide(world: &mut PhysicsWorld, step: Step) -> (MoveResult, QueryStats) {
    let _ = world.take_stats();
    let result = Motor::move_and_slide(
        &mut world.queries(),
        &body(),
        4,
        slope_limit(),
        step,
        Vec3::new(0.0, 0.0, START_Z),
        Vec3::new(0.0, 0.0, SPEED),
        (END_Z - START_Z) / SPEED,
    );
    (result, world.take_stats())
}

fn stands_on(pos: Vec3, rise: f32, far: f32) {
    assert!(
        pos.y + 1e-3 >= rise && pos.y <= rise + SKIN + 1e-3,
        "{pos} rise {rise}"
    );
    assert!(pos.z > FRONT && pos.z < far, "{pos}");
}

fn stayed(result: &MoveResult) {
    assert!(!result.stepped, "{:?}", result.pos);
    assert!(result.pos.y < 0.05, "{:?}", result.pos);
    assert!(result.pos.z > 0.4 && result.pos.z < 0.8, "{:?}", result.pos);
    assert!(result.velocity.z.abs() < 0.1, "{:?}", result.velocity);
}

fn climbed(result: &MoveResult, rise: f32, far: f32) {
    assert!(result.stepped, "{:?}", result.pos);
    assert!(result.velocity.z > 3.9, "{:?}", result.velocity);
    stands_on(result.pos, rise, far);
}

#[test]
fn a_35_cm_stair_is_climbed() {
    let mut world = stair(0.35);
    let (result, _) = slide(&mut world, step_up(0.35));
    climbed(&result, 0.35, FRONT + RUN);
}

#[test]
fn a_40_cm_stair_stays_down() {
    let mut world = stair(0.40);
    let (result, _) = slide(&mut world, step_up(0.35));
    stayed(&result);
}

#[test]
fn boxes_at_25_and_35_cm_are_stepped_onto() {
    for height in [0.25_f32, 0.35] {
        let mut world = z1_box(height);
        let (result, _) = slide(&mut world, step_up(0.35));
        climbed(&result, height, FRONT + 2.0);
    }
}

#[test]
fn none_and_airborne_do_not_climb_a_25_cm_box() {
    let airborne = Step {
        height: 0.35,
        grounded: false,
    };
    for step in [Step::NONE, airborne] {
        let mut world = z1_box(0.25);
        let (result, _) = slide(&mut world, step);
        stayed(&result);
    }
}

#[test]
fn a_low_ceiling_blocks_the_25_cm_box() {
    let mut world = world();
    place_box(&mut world, 0.25);
    cuboid(
        &mut world,
        Vec3::new(0.0, 2.1, 1.0),
        Vec3::new(2.0, 0.1, 2.0),
    );
    finish(&mut world);
    let (result, _) = slide(&mut world, step_up(0.35));
    stayed(&result);
}

#[test]
fn a_step_adds_at_most_three_queries() {
    let mut box_35 = z1_box(0.35);
    let (up, up_stats) = slide(&mut box_35, step_up(0.35));
    let (plain, plain_stats) = slide(&mut box_35, Step::NONE);
    climbed(&up, 0.35, FRONT + 2.0);
    stayed(&plain);
    assert!(
        up_stats.total <= plain_stats.total + 3,
        "step {} plain {}",
        up_stats.total,
        plain_stats.total
    );

    let mut box_40 = z1_box(0.40);
    let (blocked, blocked_stats) = slide(&mut box_40, step_up(0.35));
    let (plain_block, plain_block_stats) = slide(&mut box_40, Step::NONE);
    stayed(&blocked);
    stayed(&plain_block);
    assert!(
        blocked_stats.total <= plain_block_stats.total + 3,
        "reject {} plain {}",
        blocked_stats.total,
        plain_block_stats.total
    );
}

#[test]
fn step_up_allocates_nothing() {
    let mut climbed_on = z1_box(0.35);
    let mut blocked = stair(0.40);
    let body = body();
    let limit = slope_limit();
    let up = step_up(0.35);
    assert_zero_alloc("step", 4, 8, || {
        let result = Motor::move_and_slide(
            &mut climbed_on.queries(),
            &body,
            4,
            limit,
            up,
            Vec3::new(0.0, 0.0, START_Z),
            Vec3::new(0.0, 0.0, SPEED),
            (END_Z - START_Z) / SPEED,
        );
        assert!(result.stepped);
        let result = Motor::move_and_slide(
            &mut blocked.queries(),
            &body,
            4,
            limit,
            up,
            Vec3::new(0.0, 0.0, START_Z),
            Vec3::new(0.0, 0.0, SPEED),
            (END_Z - START_Z) / SPEED,
        );
        assert!(!result.stepped);
    });
}
