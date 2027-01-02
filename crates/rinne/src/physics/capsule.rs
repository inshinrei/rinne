use rapier3d::parry::math::Pose;
use rapier3d::parry::query::{ClosestPoints, closest_points};
use rapier3d::parry::shape::{Capsule, Shape};

use super::convert::vector_to_vec3;
use super::types::{ColliderId, Contact};

pub(crate) enum CapsuleHit {
    Surface(Contact),
    Core(ColliderId),
}

pub(crate) fn capsule_hit(
    capsule: &Capsule,
    pose: &Pose,
    other_pose: &Pose,
    other: &dyn Shape,
    prediction: f32,
    collider: ColliderId,
) -> Option<CapsuleHit> {
    let radius = capsule.radius;
    let max = radius + prediction.max(0.0);
    match closest_points(pose, &capsule.segment, other_pose, other, max).ok()? {
        ClosestPoints::Intersecting => Some(CapsuleHit::Core(collider)),
        ClosestPoints::Disjoint => None,
        ClosestPoints::WithinMargin(on_segment, on_shape) => {
            let delta = on_segment - on_shape;
            let dist = delta.length();
            if !dist.is_finite() || dist <= 1.0e-6 {
                return Some(CapsuleHit::Core(collider));
            }
            let depth = radius - dist;
            if depth < -prediction {
                return None;
            }
            let normal = vector_to_vec3(delta / dist);
            if !normal.is_finite() || normal.length() < 1.0e-6 {
                return None;
            }
            Some(CapsuleHit::Surface(Contact {
                normal,
                depth,
                collider,
            }))
        }
    }
}
