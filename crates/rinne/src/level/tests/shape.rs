use glam::{Quat, Vec3};

use super::{box_at, chunk_bounds, near, plan, same_rot, unique_len};
use crate::level::MeshKind;
use crate::physics::ColliderShape;
use crate::render::primitives;

#[test]
fn a_box_keeps_its_size_position_and_unit_collider() {
    let solid = &plan(&box_at(
        "(1.0, 2.0, 3.0)",
        "(2.0, 4.0, 6.0)",
        "(0.0, 0.0, 0.0)",
        "grey",
    ))
    .solids[0];
    assert_eq!(solid.kind, MeshKind::Cuboid);
    near(solid.transform.pos, Vec3::new(1.0, 2.0, 3.0));
    near(solid.transform.scale, Vec3::new(2.0, 4.0, 6.0));
    assert_eq!(solid.transform.rot, Quat::IDENTITY);
    assert_eq!(solid.material, 0);
    assert!(solid.extra.is_empty());
    match &solid.shape {
        ColliderShape::Cuboid { half } => near(*half, Vec3::splat(0.5)),
        other => panic!("cuboid collider, got {other:?}"),
    }
}

#[test]
fn yaw_90_turns_negative_z_toward_negative_x() {
    let solid = &plan(&box_at(
        "(0.0, 0.0, 0.0)",
        "(1.0, 1.0, 1.0)",
        "(0.0, 90.0, 0.0)",
        "grey",
    ))
    .solids[0];
    let yaw = Quat::from_rotation_y(90_f32.to_radians());
    same_rot(solid.transform.rot, yaw);
    near(
        solid.transform.rot * Vec3::new(0.0, 0.0, -1.0),
        Vec3::new(-1.0, 0.0, 0.0),
    );
}

#[test]
fn group_offsets_sum_and_the_child_keeps_its_yaw() {
    let entries = r#"
        Group(name: "outer", offset: (10.0, 0.0, -4.0), entries: [
            Group(name: "inner", offset: (0.0, 2.0, 0.0), entries: [
                Box(at: (1.0, 0.0, 3.0), size: (1.0, 1.0, 1.0), rot_deg: (0.0, 90.0, 0.0), mat: "grey"),
            ]),
        ])
    "#;
    let solid = &plan(entries).solids[0];
    near(solid.transform.pos, Vec3::new(11.0, 2.0, -1.0));
    same_rot(
        solid.transform.rot,
        Quat::from_rotation_y(90_f32.to_radians()),
    );
}

#[test]
fn ramp_and_cylinder_scale_a_unit_hull() {
    let entries = r#"
        Ramp(at: (3.0, 1.0, -8.0), size: (2.0, 4.0, 6.0), yaw_deg: 90.0, mat: "red"),
        Cylinder(at: (-3.0, 1.0, -8.0), r: 1.5, h: 4.0, mat: "grey"),
    "#;
    let planned = plan(entries);
    let ramp = &planned.solids[0];
    assert_eq!(ramp.kind, MeshKind::Wedge);
    assert_eq!(ramp.material, 1);
    near(ramp.transform.scale, Vec3::new(2.0, 4.0, 6.0));
    near(ramp.transform.pos, Vec3::new(3.0, 1.0, -8.0));
    same_rot(
        ramp.transform.rot,
        Quat::from_rotation_y(90_f32.to_radians()),
    );
    assert_eq!(ramp.collider_pose, ramp.transform);
    let ColliderShape::ConvexHull(points) = &ramp.shape else {
        panic!("wedge hull");
    };
    assert_eq!(
        points.len(),
        unique_len(&primitives::wedge(Vec3::ONE).positions)
    );
    let cylinder = &planned.solids[1];
    assert_eq!(cylinder.kind, MeshKind::Cylinder);
    near(cylinder.transform.scale, Vec3::new(3.0, 4.0, 3.0));
    assert_eq!(cylinder.transform.rot, Quat::IDENTITY);
    let ColliderShape::ConvexHull(points) = &cylinder.shape else {
        panic!("cylinder hull");
    };
    assert_eq!(
        points.len(),
        unique_len(&primitives::cylinder(0.5, 1.0, 16).positions)
    );
    assert!(points.len() > 8);
}

#[test]
fn unsmooth_stairs_colliders_match_the_mesh_boxes() {
    let entries = r#"
        Stairs(at: (6.0, 0.0, -8.0), steps: 4, step_h: 0.2, step_d: 0.3, width: 1.5, yaw_deg: 90.0, mat: "grey", smooth_collider: false),
    "#;
    let planned = plan(entries);
    let solid = &planned.solids[0];
    assert_eq!(solid.kind, MeshKind::Stairs(0));
    near(solid.transform.scale, Vec3::ONE);
    near(solid.transform.pos, Vec3::new(6.0, 0.0, -8.0));
    let size = Vec3::new(1.5, 0.8, 1.2);
    assert_eq!(planned.stairs.len(), 1);
    near(planned.stairs[0].size, size);
    let mesh = primitives::stairs(4, size);
    let yaw = Quat::from_rotation_y(90_f32.to_radians());
    let mut bodies = Vec::new();
    bodies.push((solid.collider_pose, solid.shape.clone()));
    bodies.extend(solid.extra.iter().cloned());
    assert_eq!(bodies.len(), 4);
    assert_eq!(mesh.positions.len() / 24, 4);
    for (chunk, (pose, shape)) in mesh.positions.chunks(24).zip(bodies) {
        let (min, max) = chunk_bounds(chunk);
        near(
            pose.pos,
            Vec3::new(6.0, 0.0, -8.0) + yaw * ((min + max) * 0.5),
        );
        same_rot(pose.rot, yaw);
        near(pose.scale, Vec3::ONE);
        let ColliderShape::Cuboid { half } = shape else {
            panic!("step cuboid");
        };
        near(half, (max - min) * 0.5);
    }
}

#[test]
fn smooth_stairs_are_one_wedge_over_the_bounds() {
    let entries = r#"
        Stairs(at: (0.0, 1.0, 0.0), steps: 4, step_h: 0.25, step_d: 0.5, width: 2.0, yaw_deg: 0.0, mat: "grey", smooth_collider: true),
    "#;
    let solid = &plan(entries).solids[0];
    assert_eq!(solid.kind, MeshKind::Stairs(0));
    assert!(solid.extra.is_empty());
    near(solid.transform.scale, Vec3::ONE);
    near(solid.collider_pose.scale, Vec3::new(2.0, 1.0, 2.0));
    near(solid.collider_pose.pos, solid.transform.pos);
    same_rot(
        solid.collider_pose.rot,
        Quat::from_rotation_y(std::f32::consts::PI),
    );
    same_rot(solid.transform.rot, Quat::IDENTITY);
    assert!(matches!(solid.shape, ColliderShape::ConvexHull(_)));
}

#[test]
fn smooth_stairs_keep_their_yaw_on_the_collider() {
    let entries = r#"
        Stairs(at: (0.0, 1.0, 0.0), steps: 4, step_h: 0.25, step_d: 0.5, width: 2.0, yaw_deg: 90.0, mat: "grey", smooth_collider: true),
    "#;
    let solid = &plan(entries).solids[0];
    let yaw = Quat::from_rotation_y(90_f32.to_radians());
    same_rot(solid.transform.rot, yaw);
    same_rot(
        solid.collider_pose.rot,
        yaw * Quat::from_rotation_y(std::f32::consts::PI),
    );
}

#[test]
fn repeat_zero_expands_to_nothing() {
    let entries = r#"
        Repeat(count: 0, step: (1.0, 0.0, 0.0), entry: Box(at: (0.0, 0.0, 0.0), size: (0.0, 1.0, 1.0), rot_deg: (0.0, 0.0, 0.0), mat: "missing")),
    "#;
    assert!(plan(entries).solids.is_empty());
}

#[test]
fn repeat_places_each_copy_along_the_step() {
    let entries = r#"
        Repeat(count: 2000, step: (1.5, 0.0, 0.0), entry: Box(at: (0.0, 1.0, -8.0), size: (1.0, 1.0, 1.0), rot_deg: (0.0, 0.0, 0.0), mat: "grey")),
    "#;
    let planned = plan(entries);
    assert_eq!(planned.solids.len(), 2000);
    near(planned.solids[0].transform.pos, Vec3::new(0.0, 1.0, -8.0));
    near(
        planned.solids[1999].transform.pos,
        Vec3::new(1999.0 * 1.5, 1.0, -8.0),
    );
    assert!(
        planned
            .solids
            .iter()
            .all(|solid| solid.kind == MeshKind::Cuboid)
    );
}
