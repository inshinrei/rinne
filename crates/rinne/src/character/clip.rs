use glam::Vec3;

use super::clears_slope;

pub(super) fn clip_velocity(velocity: Vec3, planes: &[Vec3], slope_limit: f32) -> Vec3 {
    let velocity = along_walkable(velocity, planes, slope_limit);
    match planes {
        [normal] => clip_plane(velocity, *normal),
        [first, second] => {
            if let Some(ramp) = floor_ramp(*first, *second, velocity, slope_limit) {
                return clip_plane(velocity, ramp);
            }
            let crease = first.cross(*second);
            if crease.length_squared() < 1e-8 {
                Vec3::ZERO
            } else {
                let dir = crease.normalize();
                let along = dir * velocity.dot(dir);
                if along.dot(*first) < -1e-4 || along.dot(*second) < -1e-4 {
                    Vec3::ZERO
                } else {
                    along
                }
            }
        }
        _ => velocity,
    }
}

fn along_walkable(velocity: Vec3, planes: &[Vec3], slope_limit: f32) -> Vec3 {
    let horizontal = Vec3::new(velocity.x, 0.0, velocity.z);
    if velocity.y >= 0.0 || horizontal.length_squared() <= 1e-8 {
        return velocity;
    }
    if planes
        .iter()
        .any(|plane| clears_slope(plane.y, slope_limit))
    {
        horizontal
    } else {
        velocity
    }
}

fn clip_plane(velocity: Vec3, normal: Vec3) -> Vec3 {
    let dot = velocity.dot(normal);
    if dot < 0.0 {
        velocity - normal * dot
    } else {
        velocity
    }
}

pub(super) fn floor_ramp(
    first: Vec3,
    second: Vec3,
    velocity: Vec3,
    slope_limit: f32,
) -> Option<Vec3> {
    if !clears_slope(first.y, slope_limit) || !clears_slope(second.y, slope_limit) {
        return None;
    }
    let (floor, ramp) = if first.y >= second.y {
        (first, second)
    } else {
        (second, first)
    };
    if floor.y < 0.95 || ramp.y < 0.5 || ramp.y >= floor.y - 1e-4 {
        return None;
    }
    let wish = Vec3::new(velocity.x, 0.0, velocity.z);
    if wish.length_squared() <= 1e-8 {
        return None;
    }
    if ramp.dot(wish) < floor.dot(wish) - 1e-4 {
        Some(ramp)
    } else {
        None
    }
}
