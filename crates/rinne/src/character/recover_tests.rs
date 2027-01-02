use glam::{Affine3A, Vec3};

use crate::mem::MemBudgets;
use crate::physics::{ColliderShape, PhysicsWorld, QueryStats, SurfaceTag};

use super::{Body, Recover, SafePositions, tick_recover};

const DT: f32 = 1.0 / 120.0;

fn body() -> Body {
    Body {
        radius: 0.35,
        height: 1.8,
        skin: 0.02,
    }
}

fn world() -> PhysicsWorld {
    PhysicsWorld::with_capacity(&MemBudgets {
        max_colliders: 64,
        ..MemBudgets::default()
    })
}

fn slot() -> PhysicsWorld {
    let mut world = floor();
    world.add_static(
        ColliderShape::Cuboid {
            half: Vec3::new(0.2, 1.0, 2.0),
        },
        Affine3A::from_translation(Vec3::new(-0.5, 1.0, 0.0)),
        SurfaceTag::default(),
    );
    world.add_static(
        ColliderShape::Cuboid {
            half: Vec3::new(0.2, 1.0, 2.0),
        },
        Affine3A::from_translation(Vec3::new(0.5, 1.0, 0.0)),
        SurfaceTag::default(),
    );
    world.update_queries();
    world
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

fn stats(world: &mut PhysicsWorld) -> QueryStats {
    world.take_stats()
}

#[test]
fn a_flat_floor_tick_uses_one_contact_and_a_record_tick_uses_three_queries() {
    let mut world = floor();
    let body = body();
    let mut recover = Recover::default();
    let mut pos = Vec3::new(0.0, 0.02, 0.0);
    let _ = stats(&mut world);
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
    let first = stats(&mut world);
    assert_eq!(first.total, 1);
    assert_eq!(first.contacts, 1);
    for _ in 0..59 {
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
        let tick = stats(&mut world);
        assert_eq!(tick.total, 1);
        assert_eq!(tick.contacts, 1);
    }
    let _ = tick_recover(
        &mut world.queries(),
        &body,
        &mut recover,
        pos,
        Vec3::ZERO,
        DT,
        false,
    );
    let record = stats(&mut world);
    assert_eq!(record.total, 3);
    assert_eq!(record.contacts, 1);
    assert_eq!(record.rays, 1);
    assert_eq!(record.shape_casts, 1);
    assert!(recover.safe.last().is_some());
}

#[test]
fn reset_and_kill_y_clear_the_stuck_counter() {
    let mut world = boxed();
    let body = body();
    let mut recover = grounded(&mut world, &body);
    for _ in 0..20 {
        let _ = tick_recover(
            &mut world.queries(),
            &body,
            &mut recover,
            Vec3::ZERO,
            Vec3::ZERO,
            DT,
            false,
        );
        let _ = world.take_stats();
    }
    assert_eq!(recover.stuck, 20);
    let _ = tick_recover(
        &mut world.queries(),
        &body,
        &mut recover,
        Vec3::new(4.0, 0.0, 0.0),
        Vec3::ZERO,
        DT,
        true,
    );
    assert_eq!(recover.stuck, 0);

    let mut recover = grounded(&mut world, &body);
    for _ in 0..20 {
        let _ = tick_recover(
            &mut world.queries(),
            &body,
            &mut recover,
            Vec3::ZERO,
            Vec3::ZERO,
            DT,
            false,
        );
        let _ = world.take_stats();
    }
    assert_eq!(recover.stuck, 20);
    let _ = tick_recover(
        &mut world.queries(),
        &body,
        &mut recover,
        Vec3::new(0.0, -50.1, 0.0),
        Vec3::ZERO,
        DT,
        false,
    );
    assert_eq!(recover.stuck, 0);
}

fn boxed() -> PhysicsWorld {
    let mut world = floor();
    world.add_static(
        ColliderShape::Cuboid {
            half: Vec3::splat(1.0),
        },
        Affine3A::from_translation(Vec3::new(0.0, 1.0, 0.0)),
        SurfaceTag::default(),
    );
    world.update_queries();
    world
}

fn grounded(world: &mut PhysicsWorld, body: &Body) -> Recover {
    let mut recover = Recover::default();
    let mut pos = Vec3::new(4.0, 0.0, 0.0);
    for _ in 0..61 {
        pos = tick_recover(
            &mut world.queries(),
            body,
            &mut recover,
            pos,
            Vec3::ZERO,
            DT,
            false,
        )
        .0;
        let _ = world.take_stats();
    }
    assert!(recover.safe.last().is_some());
    recover
}

#[test]
fn stuck_holds_through_tick_29_and_respawns_on_tick_30() {
    let mut world = boxed();
    let body = body();
    let mut recover = grounded(&mut world, &body);
    let safe = recover.safe.last().expect("safe");
    let mut pos = Vec3::ZERO;
    for _ in 0..29 {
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
    assert_eq!(recover.stuck, 29);
    assert_eq!(pos, Vec3::ZERO);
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
    assert_eq!(pos, safe);
    assert_eq!(recover.stuck, 0);
}

#[test]
fn safe_positions_start_empty_and_wrap_after_twelve_records() {
    assert_eq!(SafePositions::default().last(), None);
    let mut world = world();
    let body = body();
    let mut recover = Recover::default();
    let kept = tick_recover(
        &mut world.queries(),
        &body,
        &mut recover,
        Vec3::new(1.0, 2.0, 3.0),
        Vec3::X,
        DT,
        true,
    );
    assert_eq!(kept, (Vec3::new(1.0, 2.0, 3.0), Vec3::X));

    let mut safe = SafePositions::default();
    for i in 0..12 {
        safe.push(Vec3::new(i as f32, 0.0, 0.0));
    }
    assert_eq!(safe.last(), Some(Vec3::new(11.0, 0.0, 0.0)));
    let mut wrapped = SafePositions::default();
    for i in 0..8 {
        wrapped.push(Vec3::new(i as f32, 1.0, 0.0));
    }
    assert_eq!(wrapped.last(), Some(Vec3::new(7.0, 1.0, 0.0)));
}

#[test]
fn airborne_and_overlapping_poses_are_not_recorded() {
    let mut world = floor();
    let body = body();
    let mut recover = Recover::default();
    let mut pos = Vec3::new(0.0, 2.0, 0.0);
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
    assert_eq!(recover.safe.last(), None);

    let mut world = boxed();
    let mut recover = grounded(&mut world, &body);
    let before = recover.safe.last();
    for _ in 0..61 {
        let _ = tick_recover(
            &mut world.queries(),
            &body,
            &mut recover,
            Vec3::ZERO,
            Vec3::ZERO,
            DT,
            false,
        );
        let _ = world.take_stats();
    }
    assert_eq!(recover.safe.last(), before);
}

#[test]
fn kill_y_equality_and_bad_dt_do_not_respawn() {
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
        let _ = world.take_stats();
    }
    let safe = recover.safe.last().expect("safe");
    let at_kill = tick_recover(
        &mut world.queries(),
        &body,
        &mut recover,
        Vec3::new(0.0, -50.0, 0.0),
        Vec3::X,
        DT,
        false,
    );
    assert_ne!(at_kill.0, safe);
    assert_eq!(at_kill.1, Vec3::X);

    let bad = tick_recover(
        &mut world.queries(),
        &body,
        &mut recover,
        Vec3::new(2.0, 0.0, 0.0),
        Vec3::Z,
        -1.0,
        false,
    );
    assert_eq!(bad, (Vec3::new(2.0, 0.0, 0.0), Vec3::Z));
    let sunk_nan = Vec3::new(0.0, -0.05, 0.0);
    let nan = tick_recover(
        &mut world.queries(),
        &body,
        &mut recover,
        sunk_nan,
        Vec3::Z,
        f32::NAN,
        false,
    );
    assert_eq!(nan, (sunk_nan, Vec3::Z));

    let sunk = Vec3::new(0.0, -0.05, 0.0);
    let zero = tick_recover(
        &mut world.queries(),
        &body,
        &mut recover,
        sunk,
        Vec3::ZERO,
        0.0,
        false,
    );
    assert!(zero.0.y > sunk.y);
}

#[test]
fn a_canceling_slot_respawns_at_the_safe_position() {
    let mut world = slot();
    let body = body();
    let mut recover = Recover::default();
    let mut pos = Vec3::new(2.0, 0.0, 0.0);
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
fn a_canceling_slot_is_not_recorded_as_safe() {
    let mut world = slot();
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
        let _ = world.take_stats();
    }
    assert_eq!(pos, Vec3::ZERO);
    assert_eq!(recover.safe.last(), None);
}

#[test]
fn a_floor_push_that_settles_near_skin_does_not_respawn() {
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
        let _ = world.take_stats();
    }
    let safe = recover.safe.last().expect("safe");
    pos = Vec3::new(0.0, -0.08, 0.0);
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
    assert_ne!(pos, safe);
    assert!(pos.y > -0.03, "y {}", pos.y);
    assert_eq!(recover.stuck, 0);
}

#[test]
fn a_cleared_fourth_push_does_not_count_as_stuck() {
    let mut world = world();
    world.add_static(
        ColliderShape::Sphere { r: 0.57981116 },
        Affine3A::from_translation(Vec3::new(-0.70152915, 0.9, -0.5476481)),
        SurfaceTag::default(),
    );
    world.add_static(
        ColliderShape::Cuboid {
            half: Vec3::new(0.16209294, 1.0, 0.16209294),
        },
        Affine3A::from_translation(Vec3::new(-0.30246896, 0.9, 0.37241322)),
        SurfaceTag::default(),
    );
    world.update_queries();
    let mut recover = Recover::default();
    let _ = tick_recover(
        &mut world.queries(),
        &body(),
        &mut recover,
        Vec3::ZERO,
        Vec3::ZERO,
        DT,
        false,
    );
    assert_eq!(recover.stuck, 0);
}
