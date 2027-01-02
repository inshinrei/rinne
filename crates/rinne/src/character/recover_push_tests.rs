use glam::{Affine3A, Vec3};

use crate::mem::MemBudgets;
use crate::physics::{ColliderShape, PhysicsWorld, SurfaceTag};

use super::{Body, Motor, Recover, tick_recover};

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

#[test]
fn push_out_caps_and_rejects_bad_input() {
    let mut world = floor();
    let body = body();
    let start = Vec3::new(0.0, -0.08, 0.0);
    let (once, moved) = Motor::depenetrate(&mut world.queries(), &body, start, 0.10);
    assert!(moved <= 0.10 + 1.0e-5);
    assert!(once.y > start.y);
    assert!(once.y <= 0.02 + 1.0e-3);

    let bad_body = Body {
        radius: 0.0,
        height: 1.8,
        skin: 0.02,
    };
    assert_eq!(
        Motor::depenetrate(&mut world.queries(), &bad_body, start, 0.10),
        (start, 0.0)
    );
    let nan = Vec3::new(f32::NAN, 0.0, 0.0);
    let _ = world.take_stats();
    let (kept, moved) = Motor::depenetrate(&mut world.queries(), &body, nan, 0.10);
    assert!(kept.x.is_nan());
    assert_eq!(moved, 0.0);
    assert_eq!(world.take_stats().total, 0);
    assert_eq!(
        Motor::depenetrate(&mut world.queries(), &body, start, -0.1),
        (start, 0.0)
    );
    assert_eq!(
        Motor::depenetrate(&mut world.queries(), &body, start, f32::NAN),
        (start, 0.0)
    );
    let (deep, moved) = Motor::depenetrate(
        &mut world.queries(),
        &body,
        Vec3::new(0.0, -0.25, 0.0),
        0.10,
    );
    assert!(moved <= 0.10 + 1.0e-5, "moved {moved}");
    assert!(deep.y > -0.25);
    let at_skin = Vec3::new(0.0, -0.02, 0.0);
    let (kept, moved) = Motor::depenetrate(&mut world.queries(), &body, at_skin, 0.10);
    assert_eq!((kept, moved), (at_skin, 0.0));
    let (_, _, overlapping) = Motor::depenetrate_checked(&mut world.queries(), &body, at_skin, 0.0);
    assert!(!overlapping);
    let (_, moved, overlapping) = Motor::depenetrate_checked(
        &mut world.queries(),
        &body,
        Vec3::new(0.0, -0.08, 0.0),
        0.10,
    );
    assert!(moved > 0.0);
    assert!(!overlapping);
    let start = Vec3::new(0.0, -0.08, 0.0);
    assert_eq!(
        Motor::depenetrate_checked(&mut world.queries(), &body, start, 0.0),
        (start, 0.0, true)
    );
    assert_eq!(
        Motor::depenetrate_checked(&mut world.queries(), &body, start, -0.1),
        (start, 0.0, false)
    );
}

#[test]
fn a_floor_wall_crease_does_not_slide_sideways() {
    let mut world = floor();
    world.add_static(
        ColliderShape::Cuboid {
            half: Vec3::new(0.5, 1.0, 2.0),
        },
        Affine3A::from_translation(Vec3::new(0.825, 1.0, 0.0)),
        SurfaceTag::default(),
    );
    world.update_queries();
    let start = Vec3::new(0.0, -0.08, 0.0);
    let (pos, moved) = Motor::depenetrate(&mut world.queries(), &body(), start, 0.10);
    assert!(pos.x.abs() <= 0.015, "x {}", pos.x);
    assert!(pos.y > start.y);
    assert!(moved <= 0.08 - 0.02 + 1.0e-3, "moved {moved}");
}

#[test]
fn an_asymmetric_slot_shifts_toward_the_center() {
    let mut world = world();
    world.add_static(
        ColliderShape::Cuboid {
            half: Vec3::new(0.2, 1.0, 2.0),
        },
        Affine3A::from_translation(Vec3::new(-0.48, 1.0, 0.0)),
        SurfaceTag::default(),
    );
    world.add_static(
        ColliderShape::Cuboid {
            half: Vec3::new(0.2, 1.0, 2.0),
        },
        Affine3A::from_translation(Vec3::new(0.57, 1.0, 0.0)),
        SurfaceTag::default(),
    );
    world.update_queries();
    let start = Vec3::new(0.03, 0.0, 0.0);
    let (pos, moved) = Motor::depenetrate(&mut world.queries(), &body(), start, 0.10);
    assert!(moved > 0.0, "moved {moved}");
    assert!(pos.x > start.x, "x {}", pos.x);
    assert!((pos.x - 0.045).abs() < (start.x - 0.045).abs());
}

#[test]
fn a_capped_push_that_stays_overlapping_counts_as_stuck() {
    let mut world = floor();
    let body = body();
    let mut recover = Recover::default();
    let _ = tick_recover(
        &mut world.queries(),
        &body,
        &mut recover,
        Vec3::new(0.0, -0.25, 0.0),
        Vec3::ZERO,
        DT,
        false,
    );
    assert_eq!(recover.stuck, 1);
    let mut clear = Recover::default();
    let _ = tick_recover(
        &mut world.queries(),
        &body,
        &mut clear,
        Vec3::new(0.0, 0.02, 0.0),
        Vec3::ZERO,
        DT,
        false,
    );
    assert_eq!(clear.stuck, 0);
    let mut skin = Recover::default();
    let _ = tick_recover(
        &mut world.queries(),
        &body,
        &mut skin,
        Vec3::new(0.0, -0.02, 0.0),
        Vec3::ZERO,
        DT,
        false,
    );
    assert_eq!(skin.stuck, 0);
}

#[test]
fn opposing_walls_that_cancel_do_not_push() {
    let mut world = world();
    world.add_static(
        ColliderShape::Cuboid {
            half: Vec3::new(0.2, 1.0, 2.0),
        },
        Affine3A::from_translation(Vec3::new(-0.53, 1.0, 0.0)),
        SurfaceTag::default(),
    );
    world.add_static(
        ColliderShape::Cuboid {
            half: Vec3::new(0.2, 1.0, 2.0),
        },
        Affine3A::from_translation(Vec3::new(0.53, 1.0, 0.0)),
        SurfaceTag::default(),
    );
    world.update_queries();
    let start = Vec3::ZERO;
    let (pos, moved) = Motor::depenetrate(&mut world.queries(), &body(), start, 0.10);
    assert_eq!(moved, 0.0, "moved {moved} pos {pos}");
}

#[test]
fn sixteen_separated_slabs_do_not_hide_a_deep_floor() {
    let mut world = world();
    for i in 0..16 {
        let x = (i % 4) as f32 * 0.03 - 0.045;
        let z = (i / 4) as f32 * 0.03 - 0.045;
        world.add_static(
            ColliderShape::Cuboid {
                half: Vec3::new(0.012, 0.05, 0.012),
            },
            Affine3A::from_translation(Vec3::new(x, -0.055, z)),
            SurfaceTag::default(),
        );
    }
    world.add_static(
        ColliderShape::Cuboid {
            half: Vec3::new(8.0, 0.5, 8.0),
        },
        Affine3A::from_translation(Vec3::new(0.0, -0.35, 0.0)),
        SurfaceTag::default(),
    );
    world.update_queries();
    let start = Vec3::ZERO;
    let (pos, moved) = Motor::depenetrate(&mut world.queries(), &body(), start, 0.10);
    assert!(moved > 0.0, "moved {moved}");
    assert!(pos.y > start.y);
}

#[test]
fn sixteen_skin_depth_slabs_do_not_hide_a_deep_floor() {
    let mut world = world();
    for i in 0..16 {
        let angle = i as f32 * std::f32::consts::TAU / 16.0;
        let face = 0.35 - 0.01;
        world.add_static(
            ColliderShape::Cuboid {
                half: Vec3::new(0.05, 0.4, 0.05),
            },
            Affine3A::from_translation(Vec3::new(
                angle.cos() * (face + 0.05),
                0.9,
                angle.sin() * (face + 0.05),
            )),
            SurfaceTag::default(),
        );
    }
    world.add_static(
        ColliderShape::Cuboid {
            half: Vec3::new(8.0, 0.5, 8.0),
        },
        Affine3A::from_translation(Vec3::new(0.0, -0.5, 0.0)),
        SurfaceTag::default(),
    );
    world.update_queries();
    let start = Vec3::new(0.0, -0.15, 0.0);
    let (pos, moved) = Motor::depenetrate(&mut world.queries(), &body(), start, 0.10);
    assert!(moved > 0.0, "moved {moved}");
    assert!(pos.y > start.y);
}

#[test]
fn sixteen_touching_slabs_do_not_hide_a_deep_floor() {
    let mut top = 0.0_f32;
    let mut found = false;
    for _ in 0..80 {
        let depth = underfoot_depth(top);
        if depth == 0.0 {
            found = true;
            break;
        }
        if depth < 0.0 {
            top += 1.0e-6;
        } else {
            top -= depth;
        }
    }
    assert!(found, "top {top} depth {}", underfoot_depth(top));
    let mut world = world();
    for _ in 0..16 {
        world.add_static(
            ColliderShape::Cuboid {
                half: Vec3::new(0.2, 0.05, 0.2),
            },
            Affine3A::from_translation(Vec3::new(0.0, top - 0.05, 0.0)),
            SurfaceTag::default(),
        );
    }
    world.add_static(
        ColliderShape::Cuboid {
            half: Vec3::new(8.0, 0.5, 8.0),
        },
        Affine3A::from_translation(Vec3::new(0.0, -0.35, 0.0)),
        SurfaceTag::default(),
    );
    world.update_queries();
    let start = Vec3::ZERO;
    let (pos, moved) = Motor::depenetrate(&mut world.queries(), &body(), start, 0.10);
    assert!(moved > 0.0, "moved {moved}");
    assert!(pos.y > start.y);
}

fn underfoot_depth(top: f32) -> f32 {
    let mut world = world();
    world.add_static(
        ColliderShape::Cuboid {
            half: Vec3::new(0.2, 0.05, 0.2),
        },
        Affine3A::from_translation(Vec3::new(0.0, top - 0.05, 0.0)),
        SurfaceTag::default(),
    );
    world.update_queries();
    let mut hits = crate::physics::ContactBuf::new();
    let body = body();
    world.queries().contacts(
        crate::physics::QueryShape::Capsule {
            radius: body.radius,
            half_height: body.height * 0.5 - body.radius,
        },
        Vec3::Y * (body.height * 0.5),
        glam::Quat::IDENTITY,
        0.0,
        &mut hits,
    );
    hits.first().map(|hit| hit.depth).unwrap_or(-1.0)
}

#[test]
fn floor_pushes_from_just_past_skin_do_not_stay_overlapping() {
    let mut world = floor();
    let body = body();
    for step in 0..40 {
        let y = -0.022 - step as f32 * (0.038 / 39.0);
        let (_, _, overlapping) =
            Motor::depenetrate_checked(&mut world.queries(), &body, Vec3::new(0.0, y, 0.0), 0.10);
        assert!(!overlapping, "start {y}");
        let _ = world.take_stats();
    }
}
