use glam::{Affine3A, Vec3};

use crate::diag::testing::assert_zero_alloc;
use crate::mem::MemBudgets;
use crate::physics::{ColliderShape, ContactBuf, CoreBuf, PhysicsWorld, QueryShape, SurfaceTag};

use super::{Body, Motor, Recover, tick_recover};

const RADIUS: f32 = 0.35;
const HEIGHT: f32 = 1.8;
const SKIN: f32 = 0.02;
const DT: f32 = 1.0 / 120.0;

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

fn floor() -> PhysicsWorld {
    let mut world = world();
    world.add_static(
        ColliderShape::Cuboid {
            half: Vec3::new(8.0, 0.5, 8.0),
        },
        Affine3A::from_translation(Vec3::new(0.0, -0.5, 0.0)),
        SurfaceTag::default(),
    );
    world.update_queries();
    world
}

fn max_depth(world: &mut PhysicsWorld, pos: Vec3) -> f32 {
    let mut hits = ContactBuf::new();
    let mut core = CoreBuf::new();
    let center = pos + Vec3::Y * (HEIGHT * 0.5);
    world.queries().contacts_and_core(
        QueryShape::Capsule {
            radius: RADIUS,
            half_height: HEIGHT * 0.5 - RADIUS,
        },
        center,
        glam::Quat::IDENTITY,
        SKIN,
        &mut hits,
        &mut core,
    );
    if !core.is_empty() {
        return RADIUS;
    }
    hits.iter().map(|hit| hit.depth).fold(0.0, f32::max)
}

#[test]
fn a_shallow_spawn_ejects_within_three_ticks() {
    let mut world = floor();
    let body = body();
    let mut recover = Recover::default();
    let mut pos = Vec3::new(0.0, -0.20, 0.0);
    let mut vel = Vec3::ZERO;
    assert!(max_depth(&mut world, pos) <= 0.30);
    assert!(max_depth(&mut world, pos) > SKIN);
    for _ in 0..3 {
        let stepped = tick_recover(
            &mut world.queries(),
            &body,
            &mut recover,
            pos,
            vel,
            DT,
            false,
        );
        pos = stepped.0;
        vel = stepped.1;
    }
    assert!(
        max_depth(&mut world, pos) <= SKIN + 1.0e-3,
        "depth {}",
        max_depth(&mut world, pos)
    );
}

#[test]
fn falling_below_kill_y_respawns_at_a_safe_position() {
    let mut world = floor();
    let body = body();
    let mut recover = Recover::default();
    let mut pos = Vec3::ZERO;
    let mut vel = Vec3::ZERO;
    for _ in 0..61 {
        let stepped = tick_recover(
            &mut world.queries(),
            &body,
            &mut recover,
            pos,
            vel,
            DT,
            false,
        );
        pos = stepped.0;
        vel = stepped.1;
    }
    let safe = recover.safe.last().expect("safe");
    pos = Vec3::new(3.0, -50.1, 1.0);
    let stepped = tick_recover(
        &mut world.queries(),
        &body,
        &mut recover,
        pos,
        Vec3::new(1.0, -2.0, 0.0),
        DT,
        false,
    );
    assert_eq!(stepped.0, safe);
    assert_eq!(stepped.1, Vec3::ZERO);
}

#[test]
fn reset_returns_to_the_last_safe_position() {
    let mut world = floor();
    let body = body();
    let mut recover = Recover::default();
    let mut pos = Vec3::ZERO;
    for _ in 0..61 {
        pos = tick_recover(
            &mut world.queries(),
            &body,
            &mut recover,
            pos,
            Vec3::ZERO,
            DT,
            false,
        )
        .0;
    }
    let safe = recover.safe.last().expect("safe");
    pos = Vec3::new(4.0, 0.0, 2.0);
    let stepped = tick_recover(
        &mut world.queries(),
        &body,
        &mut recover,
        pos,
        Vec3::X,
        DT,
        true,
    );
    assert_eq!(stepped.0, safe);
    assert_eq!(stepped.1, Vec3::ZERO);
}

#[test]
fn stuck_for_thirty_ticks_returns_to_the_safe_position() {
    let mut world = world();
    world.add_static(
        ColliderShape::Cuboid {
            half: Vec3::new(8.0, 0.5, 8.0),
        },
        Affine3A::from_translation(Vec3::new(0.0, -0.5, 0.0)),
        SurfaceTag::default(),
    );
    world.add_static(
        ColliderShape::Cuboid {
            half: Vec3::splat(1.0),
        },
        Affine3A::from_translation(Vec3::new(0.0, 1.0, 0.0)),
        SurfaceTag::default(),
    );
    world.update_queries();
    let body = body();
    let mut recover = Recover::default();
    let mut pos = Vec3::new(4.0, 0.0, 0.0);
    for _ in 0..61 {
        pos = tick_recover(
            &mut world.queries(),
            &body,
            &mut recover,
            pos,
            Vec3::ZERO,
            DT,
            false,
        )
        .0;
        let _ = world.take_stats();
    }
    let safe = recover.safe.last().expect("safe");
    pos = Vec3::ZERO;
    for _ in 0..30 {
        pos = tick_recover(
            &mut world.queries(),
            &body,
            &mut recover,
            pos,
            Vec3::ZERO,
            DT,
            false,
        )
        .0;
        let _ = world.take_stats();
    }
    assert_eq!(pos, safe);
}

#[test]
fn recover_tick_allocates_nothing() {
    let mut world = floor();
    let body = body();
    assert_zero_alloc("recover", 1, 2, || {
        let mut local = Recover::default();
        let mut at = Vec3::ZERO;
        let _ = world.take_stats();
        for _ in 0..61 {
            let stepped = tick_recover(
                &mut world.queries(),
                &body,
                &mut local,
                at,
                Vec3::ZERO,
                DT,
                false,
            );
            at = stepped.0;
            let _ = world.take_stats();
        }
        assert!(local.safe.last().is_some());
        let _ = tick_recover(
            &mut world.queries(),
            &body,
            &mut local,
            at,
            Vec3::X,
            DT,
            true,
        );
        let _ = tick_recover(
            &mut world.queries(),
            &body,
            &mut local,
            Vec3::new(0.0, -50.1, 0.0),
            Vec3::ZERO,
            DT,
            false,
        );
        let _ = Motor::depenetrate(
            &mut world.queries(),
            &body,
            Vec3::new(0.0, -0.05, 0.0),
            0.10,
        );
    });
}
