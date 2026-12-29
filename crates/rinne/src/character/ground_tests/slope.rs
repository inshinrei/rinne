use glam::Vec3;

use crate::diag::testing::assert_zero_alloc;

use super::super::{GroundInfo, GroundParams, Motor, Step};
use super::{beam, body, cuboid, finish, floor, near, params, ramp_only, stepped, walk, world};

#[test]
fn bad_ground_input_does_not_query() {
    let mut world = floor();
    let body = body();
    let cases = [
        (Vec3::new(f32::NAN, 0.0, 0.0), GroundParams::default()),
        (
            Vec3::ZERO,
            GroundParams {
                snap_distance: -0.1,
                ..GroundParams::default()
            },
        ),
        (
            Vec3::ZERO,
            GroundParams {
                perch_radius: -1.0,
                ..GroundParams::default()
            },
        ),
        (
            Vec3::ZERO,
            GroundParams {
                slope_limit: 2.0,
                ..GroundParams::default()
            },
        ),
    ];
    for (pos, gp) in cases {
        let _ = world.take_stats();
        let info = Motor::probe_ground(&mut world.queries(), &body, &gp, pos);
        assert_eq!(info, GroundInfo::default());
        assert_eq!(world.take_stats().total, 0);
        let snap = Motor::snap_to_ground(&mut world.queries(), &body, &gp, pos, Vec3::ZERO);
        assert!(!snap.info.grounded);
        if pos.is_finite() {
            assert_eq!(snap.pos, pos);
        }
        assert_eq!(world.take_stats().total, 0);
    }

    let kept = Vec3::new(1.0, 2.0, 3.0);
    for slope in [2.0_f32, f32::NAN, -0.1] {
        let _ = world.take_stats();
        let result = Motor::move_and_slide(
            &mut world.queries(),
            &body,
            4,
            slope,
            Step::NONE,
            kept,
            Vec3::new(4.0, 0.0, 0.0),
            0.5,
        );
        assert!(result.hits.is_empty());
        assert_eq!(result.velocity, Vec3::ZERO);
        assert_eq!(result.pos, kept);
        assert_eq!(world.take_stats().total, 0);
    }
}

#[test]
fn probe_and_snap_allocate_nothing() {
    let mut floor = floor();
    let mut beam = beam();
    let (mut ramp, ramp_geo) = ramp_only(46.0);
    let (mut steep, steep_geo) = ramp_only(60.0);
    let mut stairs = stepped(0.20, 3);
    let mut ceiling = super::floor();
    cuboid(
        &mut ceiling,
        Vec3::new(0.0, 3.0, 0.0),
        Vec3::new(4.0, 0.1, 4.0),
    );
    finish(&mut ceiling);
    let body = body();
    let gp = GroundParams::default();
    let on_ramp = ramp_geo.point(3.0);
    let on_steep = steep_geo.point(3.0);
    let on_lip = Vec3::new(0.0, 0.557, 2.233);
    let steep_info = Motor::probe_ground(&mut steep.queries(), &body, &gp, on_steep);
    assert!(
        steep_info.normal.dot(steep_geo.normal) > 0.99,
        "{steep_info:?}"
    );
    assert!(!steep_info.grounded, "{steep_info:?}");
    assert_zero_alloc("probe_ground", 4, 8, || {
        let _ = Motor::probe_ground(&mut floor.queries(), &body, &gp, Vec3::ZERO);
        let _ = Motor::snap_to_ground(
            &mut floor.queries(),
            &body,
            &gp,
            Vec3::new(0.0, 0.20, 0.0),
            Vec3::ZERO,
        );
        let _ = Motor::probe_ground(&mut beam.queries(), &body, &gp, Vec3::ZERO);
        let _ = Motor::snap_to_ground(
            &mut beam.queries(),
            &body,
            &gp,
            Vec3::new(0.0, 0.50, 0.0),
            Vec3::ZERO,
        );
        let _ = Motor::probe_ground(&mut ramp.queries(), &body, &gp, on_ramp);
        let _ = Motor::probe_ground(&mut steep.queries(), &body, &gp, on_steep);
        let _ = Motor::snap_to_ground(&mut steep.queries(), &body, &gp, on_steep, Vec3::ZERO);
        let _ = Motor::probe_ground(&mut stairs.queries(), &body, &gp, on_lip);
        let _ = Motor::probe_ground(&mut ceiling.queries(), &body, &gp, Vec3::ZERO);
    });
}

#[test]
fn a_downward_velocity_still_climbs_a_walkable_ramp() {
    let limit = 46.0_f32.to_radians();
    for down in [-0.5_f32, -5.0, -10.0] {
        let wish = Vec3::new(0.0, down, 4.0);
        for angle in [20.0_f32, 40.0, 46.0] {
            let climbed = walk(angle, limit, wish, 360, Vec3::ZERO);
            assert!(climbed.max_y > 0.5, "{angle} at {down}: {}", climbed.max_y);
        }
        let blocked = walk(47.0, limit, wish, 360, Vec3::ZERO);
        assert!(blocked.max_y <= 0.05, "{down}: {}", blocked.max_y);
    }
}

#[test]
fn an_upward_velocity_keeps_a_steep_face() {
    let (mut world, ramp) = ramp_only(60.0);
    let feet = ramp.point(3.0) + ramp.normal * 0.08;
    let result = Motor::move_and_slide(
        &mut world.queries(),
        &body(),
        4,
        46.0_f32.to_radians(),
        Step::NONE,
        feet,
        Vec3::new(0.0, 5.0, 4.0),
        0.05,
    );
    assert!(result.velocity.z > 1.0, "{:?} from {feet}", result.velocity);
}

#[test]
fn a_steep_downhill_keeps_the_face() {
    let (mut world, ramp) = ramp_only(60.0);
    let feet = ramp.point(3.0) + ramp.normal * 0.05;
    let result = Motor::move_and_slide(
        &mut world.queries(),
        &body(),
        4,
        46.0_f32.to_radians(),
        Step::NONE,
        feet,
        Vec3::new(0.0, -1.0, 0.5),
        0.05,
    );
    assert!(
        result.velocity.z < -0.1,
        "{:?} from {feet}",
        result.velocity
    );
}

#[test]
fn a_resting_steep_face_does_not_launch() {
    let (mut world, ramp) = ramp_only(60.0);
    let separated = ramp.normal * (body().radius * (1.0 - ramp.normal.y) + 0.01);
    let feet = ramp.point(3.0) + separated;
    let result = Motor::move_and_slide(
        &mut world.queries(),
        &body(),
        4,
        46.0_f32.to_radians(),
        Step::NONE,
        feet,
        Vec3::new(0.0, 0.0, 0.4),
        0.02,
    );
    let stats = world.take_stats();
    assert!(stats.contacts >= 1, "{stats:?} {result:?}");
    assert!(result.velocity.y < 0.05, "{:?} {stats:?}", result.velocity);
}

#[test]
fn the_slope_test_allows_eight_ulps() {
    let limit = 46.0_f32.to_radians();
    let cos = limit.cos();
    assert!(super::super::clears_slope(cos, limit));
    assert!(super::super::clears_slope(cos - 4.0 * f32::EPSILON, limit));
    assert!(!super::super::clears_slope(
        cos - 16.0 * f32::EPSILON,
        limit
    ));
}

#[test]
fn a_penetrating_probe_reports_distance_zero() {
    let mut world = floor();
    let gp = GroundParams::default();
    for y in [-0.01_f32, -0.05, -0.1] {
        let info = Motor::probe_ground(&mut world.queries(), &body(), &gp, Vec3::new(0.0, y, 0.0));
        assert!(info.grounded, "{y} {info:?}");
        near(info.distance, 0.0);
    }
}

#[test]
fn a_ledge_grounds_15_cm_past_the_edge_and_not_20() {
    let mut world = world();
    cuboid(
        &mut world,
        Vec3::new(0.0, -0.5, -4.0),
        Vec3::new(4.0, 0.5, 4.0),
    );
    finish(&mut world);
    let gp = GroundParams::default();
    let body = body();
    let close = Motor::probe_ground(&mut world.queries(), &body, &gp, Vec3::new(0.0, 0.0, 0.15));
    assert!(close.grounded, "{close:?}");
    let past = Motor::probe_ground(&mut world.queries(), &body, &gp, Vec3::new(0.0, 0.0, 0.20));
    assert!(!past.grounded, "{past:?}");
    let offset = Vec3::new(past.point.x, 0.0, past.point.z - 0.20).length();
    assert!(offset > 0.20, "{offset} {past:?}");
}

#[test]
fn a_ceiling_is_not_the_ground() {
    let mut world = floor();
    cuboid(
        &mut world,
        Vec3::new(0.0, 3.0, 0.0),
        Vec3::new(4.0, 0.1, 4.0),
    );
    finish(&mut world);
    let info = Motor::probe_ground(
        &mut world.queries(),
        &body(),
        &GroundParams::default(),
        Vec3::ZERO,
    );
    assert!(info.grounded, "{info:?}");
    near(info.normal.y, 1.0);
    assert!(info.point.y < 0.35, "{info:?}");
    let stats = world.take_stats();
    assert_eq!(stats.shape_casts, 1, "{stats:?}");
    assert_eq!(stats.contacts, 0, "{stats:?}");
}

#[test]
fn a_downward_velocity_stops_at_a_floor_wall() {
    let mut world = world();
    cuboid(
        &mut world,
        Vec3::new(0.0, -0.5, 0.0),
        Vec3::new(8.0, 0.5, 8.0),
    );
    cuboid(
        &mut world,
        Vec3::new(0.0, 1.0, 2.0),
        Vec3::new(4.0, 2.0, 0.5),
    );
    finish(&mut world);
    let body = body();
    let gp = params(46.0);
    let mut pos = Vec3::new(0.0, super::SKIN, 0.0);
    let wish = Vec3::new(0.0, -0.5, 4.0);
    let dt = 1.0 / 120.0;
    for _ in 0..180 {
        let _ = world.take_stats();
        let moved = Motor::move_and_slide(
            &mut world.queries(),
            &body,
            4,
            gp.slope_limit,
            Step::NONE,
            pos,
            wish,
            dt,
        );
        pos = moved.pos;
        if moved.velocity.y <= 1e-3 {
            let snap = Motor::snap_to_ground(&mut world.queries(), &body, &gp, pos, wish);
            if snap.info.grounded {
                pos = snap.pos;
            }
        }
    }
    assert!(pos.z + body.radius <= 1.5 + 1e-2, "{pos}");
    assert!(pos.y < 0.15, "{pos}");
}

#[test]
fn snap_reuses_the_probe() {
    let mut world = floor();
    let snap = Motor::snap_to_ground(
        &mut world.queries(),
        &body(),
        &params(46.0),
        Vec3::new(0.0, 0.20, 0.0),
        Vec3::ZERO,
    );
    assert!(snap.info.grounded, "{:?}", snap.info);
    near(snap.pos.y, super::SKIN);
    let stats = world.take_stats();
    assert_eq!(stats.shape_casts, 1, "{stats:?}");
    assert_eq!(stats.contacts, 0, "{stats:?}");
}
