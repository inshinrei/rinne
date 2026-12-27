use glam::{Affine3A, Quat, Vec3};

use crate::diag::testing::assert_zero_alloc;
use crate::physics::{ColliderShape, PhysicsWorld, SurfaceTag};

use super::super::Motor;
use super::{body, cuboid, finish, params, world};

fn probe(world: &mut PhysicsWorld) -> super::super::GroundInfo {
    Motor::probe_ground(&mut world.queries(), &body(), &params(46.0), Vec3::ZERO)
}

fn with_floor(shape: ColliderShape) -> PhysicsWorld {
    let mut world = world();
    cuboid(
        &mut world,
        Vec3::new(0.0, -0.5, 0.0),
        Vec3::new(8.0, 0.5, 8.0),
    );
    world.add_static(shape, Affine3A::IDENTITY, SurfaceTag::default());
    finish(&mut world);
    world
}

fn sheet_at(centre: f32) -> ColliderShape {
    let rot = Quat::from_rotation_x(-60.0_f32.to_radians());
    let pose = Affine3A::from_rotation_translation(rot, Vec3::new(0.0, centre, 0.0));
    let corner = |sx: f32, sz: f32| pose.transform_point3(Vec3::new(sx * 1.5, 0.0, sz * 3.0));
    let verts = vec![
        corner(-1.0, -1.0),
        corner(1.0, -1.0),
        corner(1.0, 1.0),
        corner(-1.0, 1.0),
    ];
    let low = verts.iter().fold(f32::MAX, |low, point| low.min(point.y));
    assert!(low < 0.0, "{centre} {low}");
    ColliderShape::TriMesh {
        verts,
        idx: vec![[0, 1, 2], [0, 2, 3]],
    }
}

fn hull_slab() -> ColliderShape {
    let rot = Quat::from_rotation_x(-60.0_f32.to_radians());
    let half = Vec3::new(1.5, 0.04, 3.0);
    let pose = Affine3A::from_rotation_translation(rot, Vec3::new(0.0, 2.5, 0.0));
    let mut verts = Vec::new();
    let mut low = f32::MAX;
    for sx in [-1.0, 1.0] {
        for sy in [-1.0, 1.0] {
            for sz in [-1.0, 1.0] {
                let point = pose.transform_point3(half * Vec3::new(sx, sy, sz));
                low = low.min(point.y);
                verts.push(point);
            }
        }
    }
    assert!(low < 0.0, "{low}");
    assert!(pose.transform_point3(Vec3::new(0.0, -half.y, 0.0)).y > 1.8);
    ColliderShape::ConvexHull(verts)
}

#[test]
fn a_tilted_sheet_or_hull_whose_low_corner_is_under_the_floor_is_not_ground() {
    for centre in [2.2_f32, 2.5] {
        let mut world = with_floor(sheet_at(centre));
        let info = probe(&mut world);
        assert!(info.grounded, "{centre} {info:?}");
        assert!(info.normal.y > 0.99, "{centre} {info:?}");
        assert!(info.point.y < 0.35, "{centre} {info:?}");
    }
    let mut world = with_floor(hull_slab());
    let info = probe(&mut world);
    assert!(info.grounded, "{info:?}");
    assert!(info.normal.y > 0.99, "{info:?}");
    assert!(info.point.y < 0.35, "{info:?}");
}

#[test]
fn a_tilted_sheet_and_hull_allocate_nothing() {
    let mut sheet = with_floor(sheet_at(2.5));
    let mut hull = with_floor(hull_slab());
    assert_zero_alloc("tilted_sheet_hull", 4, 8, || {
        let _ = probe(&mut sheet);
        let _ = probe(&mut hull);
    });
}

#[test]
fn a_cuboid_hit_on_its_side_still_finds_the_floor() {
    let mut world = world();
    cuboid(
        &mut world,
        Vec3::new(0.0, -0.5, 0.0),
        Vec3::new(8.0, 0.5, 8.0),
    );
    let rot = Quat::from_rotation_z(90.0_f32.to_radians());
    world.add_static(
        ColliderShape::Cuboid {
            half: Vec3::new(0.05, 1.5, 1.5),
        },
        Affine3A::from_rotation_translation(rot, Vec3::new(0.0, 2.05, 0.0)),
        SurfaceTag::default(),
    );
    finish(&mut world);
    let info = probe(&mut world);
    assert!(info.grounded, "{info:?}");
    assert!(info.point.y < 0.35, "{info:?}");
}

fn posed_sheet(angle_deg: f32, centre: Vec3, half: Vec3) -> Vec<Vec3> {
    let rot = Quat::from_rotation_x(-angle_deg.to_radians());
    let pose = Affine3A::from_rotation_translation(rot, centre);
    let corner = |sx: f32, sz: f32| pose.transform_point3(Vec3::new(sx * half.x, 0.0, sz * half.z));
    vec![
        corner(-1.0, -1.0),
        corner(1.0, -1.0),
        corner(1.0, 1.0),
        corner(-1.0, 1.0),
    ]
}

#[test]
fn a_high_shelf_beside_a_steep_sheet_stays_the_shelf() {
    let mut world = world();
    world.add_static(
        ColliderShape::TriMesh {
            verts: posed_sheet(60.0, Vec3::new(0.0, 0.05, 0.0), Vec3::new(0.4, 0.0, 0.4)),
            idx: vec![[0, 1, 2], [0, 2, 3]],
        },
        Affine3A::IDENTITY,
        SurfaceTag::default(),
    );
    cuboid(
        &mut world,
        Vec3::new(0.25, 0.50, 0.0),
        Vec3::new(0.12, 0.04, 0.40),
    );
    finish(&mut world);
    let info = probe(&mut world);
    assert!(info.grounded, "{info:?}");
    assert!(info.normal.y > 0.99, "{info:?}");
    assert!(info.point.y > 0.5, "{info:?}");
    assert_eq!(info.collider.map(|id| id.index()), Some(1), "{info:?}");
}

#[test]
fn a_low_pad_beside_a_steep_sheet_stays_the_pad() {
    let mut verts = posed_sheet(70.0, Vec3::new(0.0, 0.08, 0.0), Vec3::new(0.08, 0.0, 0.08));
    verts.extend([
        Vec3::new(0.08, 0.22, -0.25),
        Vec3::new(0.45, 0.22, -0.25),
        Vec3::new(0.45, 0.22, 0.25),
        Vec3::new(0.08, 0.22, 0.25),
    ]);
    let mut world = world();
    world.add_static(
        ColliderShape::TriMesh {
            verts,
            idx: vec![[0, 1, 2], [0, 2, 3], [4, 5, 6], [4, 6, 7]],
        },
        Affine3A::IDENTITY,
        SurfaceTag::default(),
    );
    finish(&mut world);
    let info = probe(&mut world);
    assert!(info.grounded, "{info:?}");
    assert!(info.normal.y > 0.9, "{info:?}");
    assert!(info.point.y > 0.15, "{info:?}");
}

#[test]
fn a_high_steep_face_on_the_same_mesh_stays_steep() {
    let mut verts = vec![
        Vec3::new(-2.0, 0.0, -2.0),
        Vec3::new(2.0, 0.0, -2.0),
        Vec3::new(2.0, 0.0, 2.0),
        Vec3::new(-2.0, 0.0, 2.0),
    ];
    verts.extend(posed_sheet(
        75.0,
        Vec3::new(0.0, 0.70, 0.12),
        Vec3::new(0.6, 0.0, 0.35),
    ));
    let mut world = world();
    world.add_static(
        ColliderShape::TriMesh {
            verts,
            idx: vec![[0, 2, 1], [0, 3, 2], [4, 5, 6], [4, 6, 7]],
        },
        Affine3A::IDENTITY,
        SurfaceTag::default(),
    );
    finish(&mut world);
    let info = probe(&mut world);
    assert!(!info.grounded, "{info:?}");
    assert!(info.normal.y < 0.5, "{info:?}");
    assert!(info.point.y > 0.35, "{info:?}");
}

#[test]
fn a_floor_under_a_near_vertical_sheet_stays_the_floor() {
    let mut world = world();
    cuboid(
        &mut world,
        Vec3::new(0.0, -0.5, 0.0),
        Vec3::new(8.0, 0.5, 8.0),
    );
    world.add_static(
        ColliderShape::TriMesh {
            verts: posed_sheet(89.95, Vec3::new(0.0, 0.05, 0.0), Vec3::new(1.5, 0.0, 4.0)),
            idx: vec![[0, 1, 2], [0, 2, 3]],
        },
        Affine3A::IDENTITY,
        SurfaceTag::default(),
    );
    cuboid(
        &mut world,
        Vec3::new(0.40, 4.0, 0.0),
        Vec3::new(0.25, 0.05, 1.0),
    );
    finish(&mut world);
    let info = probe(&mut world);
    assert!(info.grounded, "{info:?}");
    assert!(info.normal.y > 0.99, "{info:?}");
    assert!(info.point.y < 0.35, "{info:?}");
}
