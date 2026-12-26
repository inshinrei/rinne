use glam::{Affine3A, Quat, Vec3};
use rapier3d::parry::math::{Pose, Rotation, Vector};
use rapier3d::parry::shape::{Ball, Capsule, Cuboid, Shape, ShapeType};
use rapier3d::prelude::{Collider, ColliderBuilder};

use super::types::{ColliderShape, QueryShape};

pub(crate) enum StackShape {
    Cuboid(Cuboid),
    Ball(Ball),
    Capsule(Capsule),
}

impl StackShape {
    pub(crate) fn as_shape(&self) -> &dyn rapier3d::parry::shape::Shape {
        match self {
            Self::Cuboid(shape) => shape,
            Self::Ball(shape) => shape,
            Self::Capsule(shape) => shape,
        }
    }
}

pub(crate) fn vec3_to_vector(v: Vec3) -> Vector {
    Vector::new(v.x, v.y, v.z)
}

pub(crate) fn vector_to_vec3(v: Vector) -> Vec3 {
    Vec3::new(v.x, v.y, v.z)
}

pub(crate) fn pose_is_baked(shape: &dyn Shape) -> bool {
    matches!(
        shape.shape_type(),
        ShapeType::TriMesh | ShapeType::ConvexPolyhedron
    )
}

pub(crate) fn pose_from(pos: Vec3, rot: Quat) -> Pose {
    Pose::from_parts(
        vec3_to_vector(pos),
        Rotation::from_xyzw(rot.x, rot.y, rot.z, rot.w),
    )
}

pub(crate) fn query_shape(shape: QueryShape) -> StackShape {
    match shape {
        QueryShape::Cuboid { half } => StackShape::Cuboid(Cuboid::new(vec3_to_vector(half))),
        QueryShape::Sphere { r } => StackShape::Ball(Ball::new(r)),
        QueryShape::Capsule {
            radius,
            half_height,
        } => StackShape::Capsule(Capsule::new_y(half_height, radius)),
    }
}

pub(crate) fn convex_hull_ok(points: &[Vec3], pose: Affine3A) -> bool {
    if points.len() < 4 {
        return false;
    }
    let mut baked = Vec::with_capacity(points.len());
    for point in points {
        let at = pose.transform_point3(*point);
        // Parry squares coordinates in f32. Past this magnitude that product overflows.
        if !at.is_finite() || at.abs().max_element() > 1.0e19 {
            return false;
        }
        baked.push(at);
    }
    tetrahedron_clears(&baked)
}

fn tetrahedron_clears(points: &[Vec3]) -> bool {
    let mut min = points[0];
    let mut max = points[0];
    for point in &points[1..] {
        min = min.min(*point);
        max = max.max(*point);
    }
    let extent = (max - min).max_element();
    let limit = extent * extent * extent * 6.0e-9;
    let origin = points[0];
    for (i, from_i) in points.iter().enumerate().skip(1) {
        let edge_i = *from_i - origin;
        for (j, from_j) in points.iter().enumerate().skip(i + 1) {
            let cross = edge_i.cross(*from_j - origin);
            for point in points.iter().skip(j + 1) {
                if (*point - origin).dot(cross).abs() > limit {
                    return true;
                }
            }
        }
    }
    false
}

pub(crate) fn collider(shape: ColliderShape, pose: Affine3A, sensor: bool) -> Collider {
    let (scale, rot, pos) = pose.to_scale_rotation_translation();
    let rigid = pose_from(pos, rot);
    let abs = scale.abs();
    let builder = match shape {
        ColliderShape::Cuboid { half } => {
            let half = half * abs;
            ColliderBuilder::cuboid(half.x, half.y, half.z).position(rigid)
        }
        ColliderShape::Capsule {
            radius,
            half_height,
        } => {
            let radius = radius * abs.x.max(abs.z);
            let half_height = half_height * abs.y;
            ColliderBuilder::capsule_y(half_height, radius).position(rigid)
        }
        ColliderShape::Sphere { r } => ColliderBuilder::ball(r * abs.max_element()).position(rigid),
        ColliderShape::ConvexHull(points) => {
            let verts = bake(&points, pose);
            let Some(builder) = ColliderBuilder::convex_hull(&verts) else {
                panic!("convex hull rejected");
            };
            builder.position(Pose::identity())
        }
        ColliderShape::TriMesh { verts, idx } => {
            let verts = bake(&verts, pose);
            let Ok(builder) = ColliderBuilder::trimesh(verts, idx) else {
                panic!("trimesh rejected");
            };
            builder.position(Pose::identity())
        }
    };
    builder.sensor(sensor).build()
}

fn bake(points: &[Vec3], pose: Affine3A) -> Vec<Vector> {
    points
        .iter()
        .map(|point| vec3_to_vector(pose.transform_point3(*point)))
        .collect()
}
