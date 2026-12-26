use std::collections::BTreeMap;

use glam::{Affine3A, Quat, Vec3};

use crate::physics::{ColliderShape, SurfaceTag};
use crate::render::primitives;
use crate::world::Transform;

use super::check::{
    euler, finite_scalar, finite_vec, positive_scalar, positive_vec, vec3, xform, yaw_quat,
};
use super::desc::{Entry, MaterialDesc};
use super::error::{LevelError, LevelErrorKind};
use super::plan::{MeshKind, Solid, StairSpec};

pub(super) fn place(
    entry: &Entry,
    offset: Vec3,
    path: &str,
    materials: &BTreeMap<String, MaterialDesc>,
    hulls: &mut Hulls,
    stairs: &mut Vec<StairSpec>,
    solids: &mut Vec<Solid>,
) -> Result<(), LevelError> {
    match entry {
        Entry::Box {
            at,
            size,
            rot_deg,
            mat,
            tag,
        } => {
            let size = positive_vec(path, "size", vec3(*size))?;
            let rot_deg = finite_vec(path, "rotation", vec3(*rot_deg))?;
            let pos = finite_vec(path, "position", vec3(*at) + offset)?;
            let transform = xform(pos, euler(rot_deg), size);
            solids.push(leaf(
                MeshKind::Cuboid,
                transform,
                material_index(materials, mat, path)?,
                *tag,
                ColliderShape::Cuboid {
                    half: Vec3::splat(0.5),
                },
                transform,
            ));
        }
        Entry::Ramp {
            at,
            size,
            yaw_deg,
            mat,
        } => {
            let size = positive_vec(path, "size", vec3(*size))?;
            let yaw = finite_scalar(path, "yaw", *yaw_deg)?;
            let pos = finite_vec(path, "position", vec3(*at) + offset)?;
            let transform = xform(pos, yaw_quat(yaw), size);
            let points = hulls.wedge();
            accept_hull(path, &points, transform)?;
            solids.push(leaf(
                MeshKind::Wedge,
                transform,
                material_index(materials, mat, path)?,
                SurfaceTag::default(),
                ColliderShape::ConvexHull(points),
                transform,
            ));
        }
        Entry::Cylinder { at, r, h, mat, tag } => {
            let radius = positive_scalar(path, "radius", *r)?;
            let height = positive_scalar(path, "height", *h)?;
            let pos = finite_vec(path, "position", vec3(*at) + offset)?;
            let transform = xform(
                pos,
                Quat::IDENTITY,
                Vec3::new(radius * 2.0, height, radius * 2.0),
            );
            let points = hulls.cylinder();
            accept_hull(path, &points, transform)?;
            solids.push(leaf(
                MeshKind::Cylinder,
                transform,
                material_index(materials, mat, path)?,
                *tag,
                ColliderShape::ConvexHull(points),
                transform,
            ));
        }
        Entry::Stairs {
            at,
            steps,
            step_h,
            step_d,
            width,
            yaw_deg,
            mat,
            smooth_collider,
        } => place_stairs(
            StairsIn {
                at: *at,
                steps: *steps,
                step_h: *step_h,
                step_d: *step_d,
                width: *width,
                yaw_deg: *yaw_deg,
                mat,
                smooth: *smooth_collider,
            },
            offset,
            path,
            materials,
            hulls,
            stairs,
            solids,
        )?,
        Entry::Group {
            offset: group_offset,
            entries,
            ..
        } => {
            let group_offset = finite_vec(path, "offset", vec3(*group_offset))?;
            let shifted = finite_vec(path, "offset", offset + group_offset)?;
            for (index, child) in entries.iter().enumerate() {
                let child_path = format!("{path}.Group.entries[{index}]");
                place(
                    child,
                    shifted,
                    &child_path,
                    materials,
                    hulls,
                    stairs,
                    solids,
                )?;
            }
        }
        Entry::Repeat { count, step, entry } => {
            let step = finite_vec(path, "step", vec3(*step))?;
            if *count == 0 {
                return Ok(());
            }
            let child_path = format!("{path}.Repeat.entry");
            for index in 0..*count {
                let placed = finite_vec(path, "step", offset + step * index as f32)?;
                place(entry, placed, &child_path, materials, hulls, stairs, solids)?;
            }
        }
    }
    Ok(())
}

struct StairsIn<'a> {
    at: [f32; 3],
    steps: u32,
    step_h: f32,
    step_d: f32,
    width: f32,
    yaw_deg: f32,
    mat: &'a str,
    smooth: bool,
}

fn place_stairs(
    stair: StairsIn<'_>,
    offset: Vec3,
    path: &str,
    materials: &BTreeMap<String, MaterialDesc>,
    hulls: &mut Hulls,
    stairs: &mut Vec<StairSpec>,
    solids: &mut Vec<Solid>,
) -> Result<(), LevelError> {
    if stair.steps == 0 {
        return Err(LevelError::new(
            path,
            LevelErrorKind::Range,
            "steps must be > 0",
        ));
    }
    let step_h = positive_scalar(path, "step height", stair.step_h)?;
    let step_d = positive_scalar(path, "step depth", stair.step_d)?;
    let width = positive_scalar(path, "width", stair.width)?;
    let yaw = finite_scalar(path, "yaw", stair.yaw_deg)?;
    let pos = finite_vec(path, "position", vec3(stair.at) + offset)?;
    let rot = yaw_quat(yaw);
    let size = Vec3::new(
        width,
        stair.steps as f32 * step_h,
        stair.steps as f32 * step_d,
    );
    let index = u16::try_from(stairs.len())
        .map_err(|_| LevelError::new(path, LevelErrorKind::Budget, "stairs meshes"))?;
    stairs.push(StairSpec {
        steps: stair.steps,
        size,
    });
    let material = material_index(materials, stair.mat, path)?;
    let transform = xform(pos, rot, Vec3::ONE);
    if stair.smooth {
        // The unit wedge is high at local -Z. Stair treads rise toward +Z.
        let slope = rot * Quat::from_rotation_y(std::f32::consts::PI);
        let collider_pose = xform(pos, slope, size);
        let points = hulls.wedge();
        accept_hull(path, &points, collider_pose)?;
        solids.push(leaf(
            MeshKind::Stairs(index),
            transform,
            material,
            SurfaceTag::default(),
            ColliderShape::ConvexHull(points),
            collider_pose,
        ));
        return Ok(());
    }
    let mut bodies = step_bodies(stair.steps, step_h, step_d, width, pos, rot);
    let (collider_pose, shape) = bodies.remove(0);
    solids.push(Solid {
        kind: MeshKind::Stairs(index),
        transform,
        material,
        tag: SurfaceTag::default(),
        shape,
        collider_pose,
        extra: bodies,
    });
    Ok(())
}

fn step_bodies(
    steps: u32,
    step_h: f32,
    step_d: f32,
    width: f32,
    at: Vec3,
    rot: Quat,
) -> Vec<(Transform, ColliderShape)> {
    let half = Vec3::new(width, steps as f32 * step_h, steps as f32 * step_d) * 0.5;
    let mut bodies = Vec::with_capacity(steps as usize);
    for step in 0..steps {
        let height = (step + 1) as f32 * step_h;
        let shift = Vec3::new(
            0.0,
            -half.y + height * 0.5,
            -half.z + step_d * 0.5 + step as f32 * step_d,
        );
        bodies.push((
            xform(at + rot * shift, rot, Vec3::ONE),
            ColliderShape::Cuboid {
                half: Vec3::new(width, height, step_d) * 0.5,
            },
        ));
    }
    bodies
}

fn accept_hull(path: &str, points: &[Vec3], pose: Transform) -> Result<(), LevelError> {
    let affine = Affine3A::from_scale_rotation_translation(pose.scale, pose.rot, pose.pos);
    if crate::physics::convex_hull_ok(points, affine) {
        Ok(())
    } else {
        Err(LevelError::new(
            path,
            LevelErrorKind::Range,
            "collider is degenerate",
        ))
    }
}

fn leaf(
    kind: MeshKind,
    transform: Transform,
    material: u16,
    tag: SurfaceTag,
    shape: ColliderShape,
    collider_pose: Transform,
) -> Solid {
    Solid {
        kind,
        transform,
        material,
        tag,
        shape,
        collider_pose,
        extra: Vec::new(),
    }
}

fn material_index(
    materials: &BTreeMap<String, MaterialDesc>,
    name: &str,
    path: &str,
) -> Result<u16, LevelError> {
    let mut index = 0u16;
    for key in materials.keys() {
        if key == name {
            return Ok(index);
        }
        index = index.saturating_add(1);
    }
    Err(LevelError::new(
        path,
        LevelErrorKind::Material,
        format!("unknown material {name}"),
    ))
}

pub(super) struct Hulls {
    wedge: Option<Vec<Vec3>>,
    cylinder: Option<Vec<Vec3>>,
}

impl Hulls {
    pub(super) fn new() -> Self {
        Self {
            wedge: None,
            cylinder: None,
        }
    }

    fn wedge(&mut self) -> Vec<Vec3> {
        let points = self
            .wedge
            .get_or_insert_with(|| dedup(&primitives::wedge(Vec3::ONE).positions));
        points.clone()
    }

    fn cylinder(&mut self) -> Vec<Vec3> {
        let points = self
            .cylinder
            .get_or_insert_with(|| dedup(&primitives::cylinder(0.5, 1.0, 16).positions));
        points.clone()
    }
}

fn dedup(points: &[Vec3]) -> Vec<Vec3> {
    let mut out = Vec::new();
    for point in points {
        let seen = out
            .iter()
            .any(|have: &Vec3| (*have - *point).length_squared() <= 1.0e-12);
        if !seen {
            out.push(*point);
        }
    }
    out
}
