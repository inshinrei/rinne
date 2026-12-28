use glam::{Affine3A, Quat, Vec3};

use crate::diag::testing::assert_zero_alloc;
use crate::physics::{ColliderShape, SurfaceTag};

use super::super::{ANY_SLOPE, Motor};
use super::{body, cuboid, finish, floor, near, params, ramp_only, world};

fn face(deg: f32) -> Vec3 {
    let angle = deg.to_radians();
    Vec3::new(0.0, angle.cos(), -angle.sin())
}

fn with_floor(angle: f32, behind: bool) -> (crate::physics::PhysicsWorld, super::Ramp) {
    let (mut world, ramp) = ramp_only(angle);
    if behind {
        let feet = ramp.point(3.0);
        cuboid(
            &mut world,
            Vec3::new(feet.x, feet.y - 0.35, feet.z),
            Vec3::new(4.0, 0.2, 4.0),
        );
        finish(&mut world);
    }
    (world, ramp)
}

fn slabs(count: u32, top0: f32, step: f32) -> crate::physics::PhysicsWorld {
    let mut world = floor();
    for index in 0..count {
        let top = top0 + index as f32 * step;
        cuboid(
            &mut world,
            Vec3::new(0.0, top - 0.04, 0.0),
            Vec3::new(3.0, 0.04, 3.0),
        );
    }
    finish(&mut world);
    world
}

fn on_floor(world: &mut crate::physics::PhysicsWorld) -> super::super::GroundInfo {
    Motor::probe_ground(&mut world.queries(), &body(), &params(46.0), Vec3::ZERO)
}

#[test]
fn a_60_and_85_degree_face_stays_with_or_without_a_floor() {
    for angle in [60.0_f32, 85.0] {
        for behind in [false, true] {
            let (mut world, ramp) = with_floor(angle, behind);
            let feet = ramp.point(3.0);
            let info = Motor::probe_ground(&mut world.queries(), &body(), &params(46.0), feet);
            assert!(info.collider.is_some(), "{angle} behind {behind} {info:?}");
            assert!(
                info.normal.dot(ramp.normal) > 0.99,
                "{angle} behind {behind} {info:?} vs {}",
                ramp.normal
            );
            assert!(!info.grounded, "{angle} behind {behind} {info:?}");
            assert!(!info.walkable, "{angle} behind {behind} {info:?}");
        }
    }
}

#[test]
fn a_low_ceiling_between_radius_and_height_is_not_ground() {
    let mut world = floor();
    cuboid(
        &mut world,
        Vec3::new(0.0, 1.0, 0.0),
        Vec3::new(3.0, 0.25, 3.0),
    );
    finish(&mut world);
    let info = on_floor(&mut world);
    assert!(info.grounded, "{info:?}");
    near(info.normal.y, 1.0);
    assert!(info.point.y < 0.35, "{info:?}");
}

#[test]
fn six_overhead_slabs_still_find_the_floor() {
    let mut world = slabs(6, 2.0, 0.8);
    let info = on_floor(&mut world);
    assert!(info.grounded, "{info:?}");
    near(info.normal.y, 1.0);
    assert!(info.point.y < 0.35, "{info:?}");
    let stats = world.take_stats();
    assert_eq!(stats.contacts, 0, "{stats:?}");
}

#[test]
fn a_full_overhead_list_does_not_adopt_the_ceiling() {
    let mut world = slabs(9, 1.0, 0.45);
    let info = on_floor(&mut world);
    assert!(info.collider.is_none() || info.point.y < 0.35, "{info:?}");
    assert!(!(info.grounded && info.point.y > 0.35), "{info:?}");
}

#[test]
fn overhead_and_steep_faces_allocate_nothing() {
    let mut low = floor();
    cuboid(
        &mut low,
        Vec3::new(0.0, 1.0, 0.0),
        Vec3::new(3.0, 0.25, 3.0),
    );
    finish(&mut low);
    let mut high = floor();
    for underside in [3.0_f32, 7.0, 8.0, 8.45, 9.0] {
        cuboid(
            &mut high,
            Vec3::new(0.0, underside + 0.1, 0.0),
            Vec3::new(3.0, 0.1, 3.0),
        );
    }
    finish(&mut high);
    let mut stack = slabs(6, 2.0, 0.8);
    let (mut steep, steep_geo) = ramp_only(60.0);
    let (mut sheer, sheer_geo) = ramp_only(85.0);
    let (mut wall, wall_geo) = ramp_only(89.0);
    let mut tilted = tilted_slab();
    let body = body();
    let gp = params(46.0);
    let on_steep = steep_geo.point(3.0);
    let on_sheer = sheer_geo.point(3.0);
    let on_wall = wall_geo.point(3.0);
    let wall_info = Motor::probe_ground(&mut wall.queries(), &body, &gp, on_wall);
    assert!(
        wall_info.normal.dot(wall_geo.normal) > 0.99,
        "{wall_info:?}"
    );
    assert!(!wall_info.grounded, "{wall_info:?}");
    let tilted_info = on_floor(&mut tilted);
    assert!(tilted_info.grounded, "{tilted_info:?}");
    assert_zero_alloc("probe_overhead", 4, 8, || {
        let _ = Motor::probe_ground(&mut low.queries(), &body, &gp, Vec3::ZERO);
        let _ = Motor::probe_ground(&mut high.queries(), &body, &gp, Vec3::ZERO);
        let _ = Motor::probe_ground(&mut stack.queries(), &body, &gp, Vec3::ZERO);
        let _ = Motor::probe_ground(&mut steep.queries(), &body, &gp, on_steep);
        let _ = Motor::probe_ground(&mut sheer.queries(), &body, &gp, on_sheer);
        let _ = Motor::probe_ground(&mut wall.queries(), &body, &gp, on_wall);
        let _ = Motor::probe_ground(&mut tilted.queries(), &body, &gp, Vec3::ZERO);
    });
}

#[test]
fn floor_ramp_returns_the_uphill_face_in_either_order() {
    let floor = Vec3::Y;
    let ramp = face(30.0);
    let wish = Vec3::new(0.0, -0.5, 4.0);
    let limit = 46.0_f32.to_radians();
    let first = super::super::floor_ramp(floor, ramp, wish, limit).expect("ramp");
    let second = super::super::floor_ramp(ramp, floor, wish, limit).expect("ramp");
    assert!(first.dot(ramp) > 0.99, "{first}");
    assert!(second.dot(ramp) > 0.99, "{second}");
}

#[test]
fn floor_ramp_rejects_downhill_low_and_steep_faces() {
    let wish = Vec3::new(0.0, -0.5, 4.0);
    let down = Vec3::new(0.0, -0.5, -4.0);
    let limit = 46.0_f32.to_radians();
    assert!(super::super::floor_ramp(Vec3::Y, face(30.0), down, limit).is_none());
    assert!(super::super::floor_ramp(face(20.0), face(40.0), wish, limit).is_none());
    assert!(super::super::floor_ramp(Vec3::Y, face(47.0), wish, limit).is_none());
    assert!(super::super::floor_ramp(Vec3::Y, face(70.0), wish, ANY_SLOPE).is_none());
}

fn tilted_slab() -> crate::physics::PhysicsWorld {
    let mut world = world();
    cuboid(
        &mut world,
        Vec3::new(0.0, -0.5, 0.0),
        Vec3::new(8.0, 0.5, 8.0),
    );
    let rot = Quat::from_rotation_x(-60.0_f32.to_radians());
    let half = Vec3::new(1.5, 0.04, 3.0);
    let bottom = rot * Vec3::new(0.0, -half.y, 0.0);
    let center = Vec3::new(0.0, 1.9 - bottom.y, 0.0);
    let pose = Affine3A::from_rotation_translation(rot, center);
    let mut low = f32::MAX;
    for sx in [-1.0, 1.0] {
        for sy in [-1.0, 1.0] {
            for sz in [-1.0, 1.0] {
                low = low.min(pose.transform_point3(half * Vec3::new(sx, sy, sz)).y);
            }
        }
    }
    assert!(low < 0.0, "{low}");
    assert!(pose.transform_point3(Vec3::new(0.0, -half.y, 0.0)).y > 1.8);
    world.add_static(ColliderShape::Cuboid { half }, pose, SurfaceTag::default());
    finish(&mut world);
    world
}

fn floor_beside(angle: f32, gap: f32) -> (crate::physics::PhysicsWorld, super::Ramp) {
    let (mut world, ramp) = ramp_only(angle);
    let feet = ramp.point(3.0);
    let flat = Vec3::new(ramp.normal.x, 0.0, ramp.normal.z).normalize();
    let half = Vec3::new(3.0, 0.15, 2.0);
    let center = feet + flat * (gap + half.z) - Vec3::Y * 0.25;
    cuboid(&mut world, center, half);
    finish(&mut world);
    (world, ramp)
}

fn slope_sheet(angle: f32, behind: bool) -> (crate::physics::PhysicsWorld, super::Ramp) {
    let ramp = super::Ramp::rising(angle);
    let feet = ramp.point(3.0);
    let across = Vec3::X * 1.5;
    let along = ramp.axis * 3.0;
    let mut world = world();
    world.add_static(
        ColliderShape::TriMesh {
            verts: vec![
                feet - along - across,
                feet + along - across,
                feet + along + across,
                feet - along + across,
            ],
            idx: vec![[0, 1, 2], [0, 2, 3]],
        },
        Affine3A::IDENTITY,
        SurfaceTag::default(),
    );
    if behind {
        cuboid(
            &mut world,
            Vec3::new(feet.x, feet.y - 0.35, feet.z),
            Vec3::new(4.0, 0.2, 4.0),
        );
    }
    finish(&mut world);
    (world, ramp)
}

#[test]
fn an_87_to_89_degree_sheet_keeps_the_slope() {
    for angle in [87.0_f32, 88.0, 89.0] {
        for behind in [false, true] {
            let (mut world, ramp) = slope_sheet(angle, behind);
            let feet = ramp.point(3.0);
            let info = Motor::probe_ground(&mut world.queries(), &body(), &params(46.0), feet);
            assert!(info.collider.is_some(), "{angle} behind {behind} {info:?}");
            assert!(
                info.normal.dot(ramp.normal) > 0.99,
                "{angle} behind {behind} {info:?} vs {}",
                ramp.normal
            );
            assert!(!info.grounded, "{angle} behind {behind} {info:?}");
            assert!(info.point.y < feet.y + 0.35, "{angle} {info:?}");
        }
    }
}

#[test]
fn an_86_to_89_degree_face_stays_with_or_without_a_floor() {
    for angle in [86.0_f32, 87.0, 88.0, 89.0] {
        for behind in [false, true] {
            let (mut world, ramp) = with_floor(angle, behind);
            let feet = ramp.point(3.0);
            let info = Motor::probe_ground(&mut world.queries(), &body(), &params(46.0), feet);
            assert!(info.collider.is_some(), "{angle} behind {behind} {info:?}");
            assert!(
                info.normal.dot(ramp.normal) > 0.99,
                "{angle} behind {behind} {info:?} vs {}",
                ramp.normal
            );
            assert!(!info.grounded, "{angle} behind {behind} {info:?}");
            assert!(info.point.y < feet.y + 0.35, "{angle} {info:?}");
        }
    }
}

#[test]
fn a_floor_beside_a_steep_face_does_not_replace_it() {
    for angle in [60.0_f32, 86.0] {
        let (mut world, ramp) = floor_beside(angle, 0.10);
        let feet = ramp.point(3.0);
        let info = Motor::probe_ground(&mut world.queries(), &body(), &params(46.0), feet);
        assert!(
            info.normal.dot(ramp.normal) > 0.99,
            "{angle} {info:?} vs {}",
            ramp.normal
        );
        assert!(!info.grounded, "{angle} {info:?}");
    }
}

#[test]
fn a_tilted_slab_whose_low_corner_is_under_the_floor_is_not_ground() {
    let mut world = tilted_slab();
    let info = on_floor(&mut world);
    assert!(info.grounded, "{info:?}");
    near(info.normal.y, 1.0);
    assert!(info.point.y < 0.35, "{info:?}");
}

#[test]
fn a_solid_inside_an_overhead_is_not_the_floor() {
    let mut world = world();
    cuboid(
        &mut world,
        Vec3::new(0.0, -0.5, 0.0),
        Vec3::new(8.0, 0.5, 8.0),
    );
    cuboid(
        &mut world,
        Vec3::new(0.0, 1.1, 0.0),
        Vec3::new(2.0, 0.9, 2.0),
    );
    cuboid(
        &mut world,
        Vec3::new(0.0, 0.175, 0.0),
        Vec3::new(1.0, 0.125, 1.0),
    );
    finish(&mut world);
    let info = on_floor(&mut world);
    assert!(info.grounded, "{info:?}");
    assert!(info.point.y < 0.05, "{info:?}");
}

#[test]
fn a_vertical_pillar_the_capsule_overlaps_is_a_miss() {
    let mut world = world();
    cuboid(
        &mut world,
        Vec3::new(0.0, 0.5, 0.35),
        Vec3::new(0.4, 1.0, 0.05),
    );
    finish(&mut world);
    let info = on_floor(&mut world);
    assert!(info.collider.is_none(), "{info:?}");
    assert!(!info.grounded, "{info:?}");
}

#[test]
fn snap_stays_put_on_a_shifted_beam() {
    let mut world = super::beam();
    let feet = Vec3::new(0.0, 0.12, 0.26);
    let body = body();
    let gp = params(46.0);
    let info = Motor::probe_ground(&mut world.queries(), &body, &gp, feet);
    assert!(!info.grounded, "{info:?}");
    assert!(info.collider.is_some(), "{info:?}");
    assert!(info.distance > 0.05, "{info:?}");
    let snap = Motor::snap_to_ground(&mut world.queries(), &body, &gp, feet, Vec3::ZERO);
    assert!((snap.pos.y - feet.y).abs() < 1e-4, "{:?}", snap.pos);
}

#[test]
fn a_perch_miss_keeps_the_beam_when_a_steep_face_is_lower() {
    let mut world = world();
    cuboid(
        &mut world,
        Vec3::new(0.0, -0.05, 0.0),
        Vec3::new(2.0, 0.05, 0.05),
    );
    let rot = Quat::from_rotation_z(70.0_f32.to_radians());
    let half = Vec3::new(0.08, 0.04, 0.15);
    world.add_static(
        ColliderShape::Cuboid { half },
        Affine3A::from_rotation_translation(rot, Vec3::new(0.28, -0.2, 0.26)),
        SurfaceTag::default(),
    );
    finish(&mut world);
    let feet = Vec3::new(0.0, 0.0, 0.26);
    let info = Motor::probe_ground(&mut world.queries(), &body(), &params(46.0), feet);
    assert!(info.collider.is_some(), "{info:?}");
    assert!(info.normal.y > 0.9, "{info:?}");
    assert!(!info.grounded, "{info:?}");
}
