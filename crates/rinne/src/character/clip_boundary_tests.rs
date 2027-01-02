use glam::Vec3;

use super::clip::{clip_velocity, floor_ramp};

const LIMIT: f32 = 46.0 * std::f32::consts::PI / 180.0;

#[test]
fn a_short_crease_still_slides_and_opposite_planes_stop() {
    let mut crease_planes = None;
    let mut best = f32::MAX;
    let mut y = 0.0_f32;
    while y <= 1.0e-4 {
        let remain = (1.0e-8 - y * y).max(0.0).sqrt();
        let mut z = remain;
        for _ in 0..8 {
            z = f32::from_bits(z.to_bits().saturating_sub(1));
        }
        for _ in 0..16 {
            let first = Vec3::X;
            let second = Vec3::new(0.0, y, z);
            let len = first.cross(second).length_squared();
            best = best.min((len - 1.0e-8).abs());
            if len == 1.0e-8 {
                crease_planes = Some((first, second));
                break;
            }
            z = f32::from_bits(z.to_bits() + 1);
        }
        if crease_planes.is_some() {
            break;
        }
        y = f32::from_bits(y.to_bits() + 64);
    }
    let (first, second) = crease_planes.unwrap_or_else(|| panic!("crease best {best}"));
    let slide = clip_velocity(second, &[first, second], LIMIT);
    assert!(slide.length() > 0.0, "{slide}");
    assert_eq!(
        clip_velocity(Vec3::X, &[Vec3::X, -Vec3::X], LIMIT),
        Vec3::ZERO
    );
}

#[test]
fn one_rejecting_plane_stops_an_extreme_crease_slide() {
    let first = Vec3::new(0.54765964, 0.04641184, 0.83541304);
    let second = Vec3::new(-0.3922134, 0.4804614, 0.7844268);
    let velocity = Vec3::new(-1359319.0, 8078463.5, -11527823.0);
    assert_eq!(clip_velocity(velocity, &[first, second], LIMIT), Vec3::ZERO);
    assert_eq!(clip_velocity(velocity, &[second, first], LIMIT), Vec3::ZERO);
}

#[test]
fn floor_ramp_keeps_the_boundary_faces_and_rejects_near_copies() {
    let wish = Vec3::new(0.0, 0.0, -1.0);
    let floor = Vec3::new(0.0, 0.95, 0.2);
    let ramp = Vec3::new(0.0, 0.5, 0.8);
    let limit = super::ANY_SLOPE;
    assert!(floor_ramp(floor, ramp, wish, limit).is_some());
    assert!(floor_ramp(ramp, floor, wish, limit).is_some());

    let copy = Vec3::new(0.0, 1.0 - 5.0e-5, 0.01);
    assert!(floor_ramp(Vec3::Y, copy, wish, limit).is_none());
}

#[test]
fn floor_ramp_uphill_threshold_is_strict() {
    let floor = Vec3::Y;
    let ramp = Vec3::new(0.0, 0.6, 0.8);
    let mut at = None;
    let mut above = None;
    let mut z = -1.25e-4_f32;
    let limit = super::ANY_SLOPE;
    for _ in 0..200_000 {
        let wish = Vec3::new(0.0, 0.0, z);
        let gap = floor.dot(wish) - ramp.dot(wish);
        if gap == 1.0e-4 {
            at = Some(wish);
        } else if at.is_some() && gap < 1.0e-4 && gap > 1.0e-4 - 2.0e-6 {
            above = Some(wish);
            break;
        }
        z = f32::from_bits(z.to_bits() - 1);
    }
    let at = at.expect("threshold");
    let above = above.expect("above");
    assert!(floor_ramp(floor, ramp, at, limit).is_none());
    assert!(floor_ramp(floor, ramp, above, limit).is_none());
    assert!(floor_ramp(floor, ramp, Vec3::new(0.0, 0.0, -1.0), limit).is_some());
}
