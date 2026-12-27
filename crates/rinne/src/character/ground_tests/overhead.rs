use glam::Vec3;

use crate::diag::testing::assert_zero_alloc;

use super::super::{ANY_SLOPE, Motor};
use super::{body, cuboid, finish, floor, near, params, ramp_only};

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
    let body = body();
    let gp = params(46.0);
    let on_steep = steep_geo.point(3.0);
    let on_sheer = sheer_geo.point(3.0);
    assert_zero_alloc("probe_overhead", 4, 8, || {
        let _ = Motor::probe_ground(&mut low.queries(), &body, &gp, Vec3::ZERO);
        let _ = Motor::probe_ground(&mut high.queries(), &body, &gp, Vec3::ZERO);
        let _ = Motor::probe_ground(&mut stack.queries(), &body, &gp, Vec3::ZERO);
        let _ = Motor::probe_ground(&mut steep.queries(), &body, &gp, on_steep);
        let _ = Motor::probe_ground(&mut sheer.queries(), &body, &gp, on_sheer);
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
