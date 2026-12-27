use glam::{Affine3A, Vec3};

use crate::diag::testing::assert_zero_alloc;

use crate::mem::MemBudgets;
use crate::physics::{ColliderShape, PhysicsWorld, SurfaceTag};

use super::{Body, GroundParams, Motor, Step};

const RADIUS: f32 = 0.35;
const HEIGHT: f32 = 1.8;
const SKIN: f32 = 0.02;
const SPEED: f32 = 4.0;

fn body() -> Body {
    Body {
        radius: RADIUS,
        height: HEIGHT,
        skin: SKIN,
    }
}

fn world() -> PhysicsWorld {
    PhysicsWorld::with_capacity(&MemBudgets {
        max_colliders: 32,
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

fn floor(world: &mut PhysicsWorld) {
    cuboid(world, Vec3::new(0.0, -0.5, 2.0), Vec3::new(4.0, 0.5, 8.0));
}

fn stair(rise: f32, run: f32) -> PhysicsWorld {
    let mut world = world();
    floor(&mut world);
    cuboid(
        &mut world,
        Vec3::new(0.0, rise * 0.5, 1.0 + run * 0.5),
        Vec3::new(1.0, rise * 0.5, run * 0.5),
    );
    finish(&mut world);
    world
}

fn long_box(height: f32) -> PhysicsWorld {
    let mut world = world();
    floor(&mut world);
    cuboid(
        &mut world,
        Vec3::new(0.0, height * 0.5, 3.0),
        Vec3::new(1.0, height * 0.5, 2.0),
    );
    finish(&mut world);
    world
}

fn walk(world: &mut PhysicsWorld, hz: f32, ticks: u32) -> (Vec3, u32) {
    let step = Step {
        height: 0.35,
        grounded: true,
    };
    let dt = 1.0 / hz;
    let wish = Vec3::new(0.0, 0.0, SPEED);
    let gp = GroundParams::default();
    let mut pos = Vec3::new(0.0, SKIN, 0.2);
    let mut stepped = 0u32;
    for _ in 0..ticks {
        let _ = world.take_stats();
        let moved = Motor::move_and_slide(
            &mut world.queries(),
            &body(),
            4,
            gp.slope_limit,
            step,
            pos,
            wish,
            dt,
        );
        if moved.stepped {
            stepped += 1;
        }
        pos = moved.pos;
        if moved.velocity.y <= 1e-3 {
            let snap = Motor::snap_to_ground(&mut world.queries(), &body(), &gp, pos);
            if snap.info.grounded {
                pos = snap.pos;
            }
        }
    }
    (pos, stepped)
}

fn flight(rise: f32, run: f32, solid: bool) -> PhysicsWorld {
    let mut world = world();
    floor(&mut world);
    for i in 0..8 {
        let top = rise * (i as f32 + 1.0);
        let z0 = 1.0 + run * i as f32;
        let (cy, hy) = if solid {
            (top * 0.5, top * 0.5)
        } else {
            (top - rise * 0.5, rise * 0.5)
        };
        cuboid(
            &mut world,
            Vec3::new(0.0, cy, z0 + run * 0.5),
            Vec3::new(1.0, hy, run * 0.5),
        );
    }
    let top = rise * 8.0;
    cuboid(
        &mut world,
        Vec3::new(0.0, top - 0.05, 1.0 + run * 8.0 + 3.0),
        Vec3::new(1.5, 0.05, 3.0),
    );
    finish(&mut world);
    world
}

fn climbed_flight(pos: Vec3, rise: f32, run: f32, stepped: u32) {
    let top = rise * 8.0;
    assert!(stepped >= 8, "{pos} stepped {stepped}");
    assert!(pos.y > top && pos.y < top + 0.04, "{pos}");
    assert!(pos.z > 1.0 + run * 8.0, "{pos}");
}

#[test]
fn legal_stairs_are_climbed_at_120_hz() {
    for solid in [false, true] {
        for (rise, run) in [
            (0.15_f32, 0.30),
            (0.18, 0.30),
            (0.25, 0.25),
            (0.25, 0.30),
            (0.35, 0.25),
            (0.35, 0.30),
        ] {
            let mut world = flight(rise, run, solid);
            let ticks = if run < 0.3 { 160 } else { 100 };
            let (pos, stepped) = walk(&mut world, 120.0, ticks);
            climbed_flight(pos, rise, run, stepped);
        }
    }
}

#[test]
fn a_15_cm_stair_is_climbed_at_60_hz() {
    let mut world = flight(0.15, 0.30, true);
    let (pos, stepped) = walk(&mut world, 60.0, 80);
    climbed_flight(pos, 0.15, 0.30, stepped);
}

#[test]
fn stair_flights_allocate_nothing() {
    let mut short = flight(0.15, 0.30, true);
    let mut narrow = flight(0.35, 0.25, true);
    let mut mid = flight(0.18, 0.30, true);
    assert_zero_alloc("stairs", 1, 1, || {
        let (pos, stepped) = walk(&mut short, 120.0, 120);
        climbed_flight(pos, 0.15, 0.30, stepped);
        let (pos, stepped) = walk(&mut narrow, 120.0, 160);
        climbed_flight(pos, 0.35, 0.25, stepped);
        let (pos, stepped) = walk(&mut mid, 120.0, 100);
        climbed_flight(pos, 0.18, 0.30, stepped);
    });
}

fn on_tread(pos: Vec3, rise: f32) {
    assert!(
        pos.y > rise + SKIN * 0.5 && pos.y < rise + SKIN + 0.02,
        "{pos}"
    );
    assert!(pos.z > 1.02 && pos.z < 1.28, "{pos}");
}

#[test]
fn a_120_hz_walk_climbs_a_35_cm_stair() {
    let mut world = stair(0.35, 0.30);
    let (pos, stepped) = walk(&mut world, 120.0, 18);
    assert!(stepped >= 1, "{pos}");
    on_tread(pos, 0.35);
}

#[test]
fn a_60_hz_walk_climbs_a_35_cm_stair() {
    let mut world = stair(0.35, 0.30);
    let (pos, stepped) = walk(&mut world, 60.0, 10);
    assert!(stepped >= 1, "{pos}");
    on_tread(pos, 0.35);
}

#[test]
fn a_120_hz_walk_stops_at_a_40_cm_stair() {
    let mut world = stair(0.40, 0.30);
    let (pos, stepped) = walk(&mut world, 120.0, 40);
    assert_eq!(stepped, 0, "{pos}");
    assert!(pos.y < 0.05, "{pos}");
    assert!(pos.z < 0.8, "{pos}");
}

#[test]
fn a_60_hz_walk_stops_at_a_40_cm_stair() {
    let mut world = stair(0.40, 0.30);
    let (pos, stepped) = walk(&mut world, 60.0, 30);
    assert_eq!(stepped, 0, "{pos}");
    assert!(pos.y < 0.05, "{pos}");
    assert!(pos.z < 0.8, "{pos}");
}

#[test]
fn a_diagonal_step_keeps_its_side() {
    let mut world = long_box(0.25);
    let _ = world.take_stats();
    let moved = Motor::move_and_slide(
        &mut world.queries(),
        &body(),
        4,
        GroundParams::default().slope_limit,
        Step {
            height: 0.35,
            grounded: true,
        },
        Vec3::new(0.0, 0.0, 0.2),
        Vec3::new(0.5, 0.0, SPEED),
        (1.05 - 0.2) / SPEED,
    );
    assert!(moved.stepped, "{:?}", moved.pos);
    assert!(moved.pos.x > 0.01, "{:?}", moved.pos);
    assert!(moved.pos.z > 1.0 && moved.pos.z < 1.3, "{:?}", moved.pos);
}

#[test]
fn tick_walks_step_onto_25_and_35_cm_boxes() {
    for hz in [120.0_f32, 60.0] {
        let ticks = if hz > 100.0 { 30 } else { 16 };
        for height in [0.25_f32, 0.35] {
            let mut world = long_box(height);
            let (pos, stepped) = walk(&mut world, hz, ticks);
            assert!(stepped >= 1, "{hz} {height} {pos}");
            assert!(
                pos.y > height + SKIN * 0.5 && pos.y < height + SKIN + 0.02,
                "{hz} {height} {pos}"
            );
            assert!(pos.z > 1.2 && pos.z < 4.5, "{hz} {height} {pos}");
        }
    }
}
