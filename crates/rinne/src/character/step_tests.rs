use glam::{Affine3A, Quat, Vec3};

use crate::diag::testing::assert_zero_alloc;
use crate::mem::MemBudgets;
use crate::physics::{ColliderShape, PhysicsWorld, QueryStats, Sensor, SensorKind, SurfaceTag};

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
        pos.y >= rise + SKIN * 0.5 && pos.y <= rise + SKIN + 1e-3,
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
        assert!(
            result.pos.z > FRONT && result.pos.z < FRONT + 0.08,
            "{:?}",
            result.pos
        );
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

fn ceiling(under: f32) -> PhysicsWorld {
    let mut world = world();
    place_box(&mut world, 0.25);
    cuboid(
        &mut world,
        Vec3::new(0.0, under + 0.1, 1.0),
        Vec3::new(2.0, 0.1, 2.0),
    );
    finish(&mut world);
    world
}

fn overhang() -> PhysicsWorld {
    let mut world = world();
    place_box(&mut world, 0.25);
    cuboid(
        &mut world,
        Vec3::new(0.0, 2.15, 2.0),
        Vec3::new(2.0, 0.1, 1.0),
    );
    finish(&mut world);
    world
}

fn slot(half_w: f32) -> PhysicsWorld {
    let mut world = world();
    place_box(&mut world, 0.25);
    cuboid(
        &mut world,
        Vec3::new(-(half_w + 0.15), 1.5, 2.0),
        Vec3::new(0.15, 1.5, 1.0),
    );
    cuboid(
        &mut world,
        Vec3::new(half_w + 0.15, 1.5, 2.0),
        Vec3::new(0.15, 1.5, 1.0),
    );
    finish(&mut world);
    world
}

fn slanted_ceiling() -> PhysicsWorld {
    let mut world = world();
    place_box(&mut world, 0.25);
    let angle = 20.0_f32.to_radians();
    let rot = Quat::from_rotation_x(angle);
    let half = Vec3::new(2.0, 0.1, 2.0);
    world.add_static(
        ColliderShape::Cuboid { half },
        Affine3A::from_rotation_translation(rot, Vec3::new(0.0, 2.3, 1.5)),
        SurfaceTag::default(),
    );
    finish(&mut world);
    world
}

fn mesh_ceiling(under: f32) -> PhysicsWorld {
    let mut world = world();
    place_box(&mut world, 0.25);
    world.add_static(
        ColliderShape::TriMesh {
            verts: vec![
                Vec3::new(-2.0, under, -1.0),
                Vec3::new(2.0, under, -1.0),
                Vec3::new(2.0, under, 3.0),
                Vec3::new(-2.0, under, 3.0),
            ],
            idx: vec![[0, 2, 1], [0, 3, 2]],
        },
        Affine3A::IDENTITY,
        SurfaceTag::default(),
    );
    finish(&mut world);
    world
}

fn one_slide(world: &mut PhysicsWorld, step: Step) -> MoveResult {
    let _ = world.take_stats();
    Motor::move_and_slide(
        &mut world.queries(),
        &body(),
        4,
        slope_limit(),
        step,
        Vec3::new(0.0, 0.0, START_Z),
        Vec3::new(0.0, 0.0, SPEED),
        (END_Z - START_Z) / SPEED,
    )
}

#[test]
fn a_millimetre_over_the_step_stays_down() {
    for rise in [0.3505_f32, 0.351] {
        let mut world = stair(rise);
        let (result, _) = slide(&mut world, step_up(0.35));
        stayed(&result);
    }
}

#[test]
fn a_downward_approach_steps_and_drops_vertical_speed() {
    let mut world = world();
    cuboid(
        &mut world,
        Vec3::new(0.0, -0.5, 0.0),
        Vec3::new(4.0, 0.5, 4.0),
    );
    place_box(&mut world, 0.25);
    finish(&mut world);
    let _ = world.take_stats();
    let result = Motor::move_and_slide(
        &mut world.queries(),
        &body(),
        4,
        slope_limit(),
        step_up(0.35),
        Vec3::new(0.0, SKIN, START_Z),
        Vec3::new(0.0, -5.0, SPEED),
        (END_Z - START_Z) / SPEED,
    );
    assert!(result.stepped, "{:?}", result.pos);
    assert!(result.velocity.y.abs() < 0.05, "{:?}", result.velocity);
    stands_on(result.pos, 0.25, FRONT + 2.0);
}

#[test]
fn a_steep_ramp_is_not_a_step() {
    for angle in [60.0_f32, 80.0] {
        let mut world = world();
        cuboid(
            &mut world,
            Vec3::new(0.0, -0.5, 4.0),
            Vec3::new(4.0, 0.5, 8.0),
        );
        let rot = Quat::from_rotation_x(-angle.to_radians());
        let half = Vec3::new(2.0, 0.25, 3.0);
        let low = Vec3::new(0.0, 0.0, 1.0);
        let center = low - rot * Vec3::new(0.0, half.y, -half.z);
        world.add_static(
            ColliderShape::Cuboid { half },
            Affine3A::from_rotation_translation(rot, center),
            SurfaceTag::default(),
        );
        finish(&mut world);
        let _ = world.take_stats();
        let result = Motor::move_and_slide(
            &mut world.queries(),
            &body(),
            4,
            slope_limit(),
            step_up(0.35),
            Vec3::new(0.0, SKIN, 0.2),
            Vec3::new(0.0, -5.0, SPEED),
            0.3,
        );
        assert!(!result.stepped, "{angle} {:?}", result.pos);
        assert!(result.pos.y < 0.3, "{angle} {:?}", result.pos);
    }
}

fn sloped_top(angle_deg: f32) -> PhysicsWorld {
    let mut world = world();
    let angle = angle_deg.to_radians();
    let rot = Quat::from_rotation_x(-angle);
    let half = Vec3::new(0.5, 0.05, 1.0);
    let front = rot * Vec3::new(0.0, half.y, -half.z);
    let center = Vec3::new(0.0, 0.25, FRONT) - front;
    world.add_static(
        ColliderShape::Cuboid { half },
        Affine3A::from_rotation_translation(rot, center),
        SurfaceTag::default(),
    );
    finish(&mut world);
    world
}

#[test]
fn a_10_degree_top_is_climbed_and_a_20_degree_top_is_not() {
    let mut gentle = sloped_top(10.0);
    let (climbed_on, _) = slide(&mut gentle, step_up(0.35));
    assert!(climbed_on.stepped, "{:?}", climbed_on.pos);
    assert!(climbed_on.pos.y > 0.25, "{:?}", climbed_on.pos);
    assert!(
        climbed_on.pos.z > FRONT && climbed_on.pos.z < FRONT + 2.0,
        "{:?}",
        climbed_on.pos
    );

    let mut steep = sloped_top(20.0);
    let (blocked, _) = slide(&mut steep, step_up(0.35));
    assert!(!blocked.stepped, "{:?}", blocked.pos);
    assert!(blocked.pos.y < 0.05, "{:?}", blocked.pos);
}

#[test]
fn a_wall_on_the_tread_still_lands_in_front_of_it() {
    let mut world = world();
    place_box(&mut world, 0.25);
    cuboid(
        &mut world,
        Vec3::new(0.0, 1.25, 1.4),
        Vec3::new(1.0, 1.0, 0.05),
    );
    finish(&mut world);
    let (result, _) = slide(&mut world, step_up(0.35));
    assert!(result.stepped, "{:?}", result.pos);
    assert!(result.pos.y > 0.2, "{:?}", result.pos);
    assert!(result.pos.z < 1.2, "{:?}", result.pos);
}

#[test]
fn a_sensor_above_the_tread_does_not_block_the_step() {
    let mut world = world();
    place_box(&mut world, 0.25);
    world.add_sensor(Sensor {
        kind: SensorKind::Zone(1),
        shape: ColliderShape::Cuboid {
            half: Vec3::new(1.0, 0.05, 1.0),
        },
        pose: Affine3A::from_translation(Vec3::new(0.0, 2.2, 2.0)),
    });
    finish(&mut world);
    let (result, _) = slide(&mut world, step_up(0.35));
    climbed(&result, 0.25, FRONT + 2.0);
}

#[test]
fn a_steep_landing_past_a_lip_stays_down() {
    // The pad starts past the lip-height sweep, so the down cast is the one
    // that meets the 50° face.
    let mut world = world();
    cuboid(
        &mut world,
        Vec3::new(0.0, 0.075, 0.925),
        Vec3::new(1.0, 0.075, 0.075),
    );
    let rot = Quat::from_rotation_x(-50.0_f32.to_radians());
    world.add_static(
        ColliderShape::Cuboid {
            half: Vec3::new(1.0, 0.02, 1.2),
        },
        Affine3A::from_rotation_translation(rot, Vec3::new(0.0, 0.15, 2.4)),
        SurfaceTag::default(),
    );
    finish(&mut world);
    let _ = world.take_stats();
    let result = Motor::move_and_slide(
        &mut world.queries(),
        &body(),
        4,
        slope_limit(),
        step_up(0.35),
        Vec3::new(0.0, 0.0, START_Z),
        Vec3::new(0.0, 0.0, SPEED),
        (2.2 - START_Z) / SPEED,
    );
    assert!(!result.stepped, "{:?}", result.pos);
    assert!(result.pos.y < 0.05, "{:?}", result.pos);
}

#[test]
fn step_up_allocates_nothing() {
    let mut climbed_on = z1_box(0.35);
    let mut blocked = stair(0.40);
    let mut low = ceiling(2.15);
    let mut high = ceiling(2.17);
    let mut lip = overhang();
    let mut narrow = slot(0.30);
    let mut wide = slot(0.36);
    let mut mesh_low = mesh_ceiling(2.15);
    let mut mesh_high = mesh_ceiling(2.17);
    let mut slant = slanted_ceiling();
    let up = step_up(0.35);
    assert_zero_alloc("step", 4, 8, || {
        assert!(one_slide(&mut climbed_on, up).stepped);
        assert!(!one_slide(&mut blocked, up).stepped);
        assert!(!one_slide(&mut low, up).stepped);
        assert!(one_slide(&mut high, up).stepped);
        assert!(!one_slide(&mut lip, up).stepped);
        let through = one_slide(&mut narrow, up);
        assert!(through.stepped, "{:?}", through.pos);
        assert!(one_slide(&mut wide, up).stepped);
        assert!(!one_slide(&mut mesh_low, up).stepped);
        assert!(one_slide(&mut mesh_high, up).stepped);
        let slanted = one_slide(&mut slant, up);
        assert!(
            slanted.stepped,
            "slant {:?} vy={}",
            slanted.pos, slanted.velocity.y
        );
    });
}
