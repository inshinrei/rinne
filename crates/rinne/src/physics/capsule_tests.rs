use glam::{Affine3A, Quat, Vec3};
use rapier3d::parry::query::contact;

use crate::diag::testing::assert_zero_alloc;
use crate::mem::MemBudgets;

use super::convert::{pose_from, query_shape};
use super::{ColliderShape, ContactBuf, CoreBuf, PhysicsWorld, QueryShape, SurfaceTag};

const RADIUS: f32 = 0.35;
const HALF: f32 = 0.55;

fn capsule() -> QueryShape {
    QueryShape::Capsule {
        radius: RADIUS,
        half_height: HALF,
    }
}

fn world() -> PhysicsWorld {
    PhysicsWorld::with_capacity(&MemBudgets {
        max_colliders: 64,
        ..MemBudgets::default()
    })
}

fn floor() -> PhysicsWorld {
    let mut world = world();
    world.add_static(
        ColliderShape::Cuboid {
            half: Vec3::new(8.0, 0.5, 8.0),
        },
        Affine3A::from_translation(Vec3::new(0.0, -0.5, 0.0)),
        SurfaceTag::default(),
    );
    world.update_queries();
    world
}

fn cuboid() -> PhysicsWorld {
    let mut world = world();
    world.add_static(
        ColliderShape::Cuboid {
            half: Vec3::splat(1.0),
        },
        Affine3A::IDENTITY,
        SurfaceTag::default(),
    );
    world.update_queries();
    world
}

fn hull() -> PhysicsWorld {
    let mut world = world();
    world.add_static(
        ColliderShape::ConvexHull(vec![
            Vec3::new(-1.0, 0.0, -1.0),
            Vec3::new(1.0, 0.0, -1.0),
            Vec3::new(1.0, 0.0, 1.0),
            Vec3::new(-1.0, 0.0, 1.0),
            Vec3::new(-1.0, 1.0, -1.0),
            Vec3::new(1.0, 1.0, -1.0),
            Vec3::new(1.0, 1.0, 1.0),
            Vec3::new(-1.0, 1.0, 1.0),
        ]),
        Affine3A::IDENTITY,
        SurfaceTag::default(),
    );
    world.update_queries();
    world
}

fn trimesh() -> PhysicsWorld {
    let mut world = world();
    world.add_static(
        ColliderShape::TriMesh {
            verts: vec![
                Vec3::new(-4.0, 0.0, -4.0),
                Vec3::new(4.0, 0.0, -4.0),
                Vec3::new(4.0, 0.0, 4.0),
                Vec3::new(-4.0, 0.0, 4.0),
            ],
            idx: vec![[0, 2, 1], [0, 3, 2]],
        },
        Affine3A::IDENTITY,
        SurfaceTag::default(),
    );
    world.update_queries();
    world
}

fn center_at(feet_y: f32) -> Vec3 {
    Vec3::new(0.0, feet_y + HALF + RADIUS, 0.0)
}

fn parry_contact(world: &PhysicsWorld, at: Vec3) -> Option<(Vec3, f32)> {
    let stack = query_shape(capsule());
    let pose = pose_from(at, Quat::IDENTITY);
    let handle = world.colliders.iter().next()?.0;
    let collider = world.colliders.get(handle)?;
    let hit = contact(
        &pose,
        stack.as_shape(),
        collider.position(),
        collider.shape(),
        0.02,
    )
    .ok()??;
    Some((
        Vec3::new(hit.normal2.x, hit.normal2.y, hit.normal2.z),
        -hit.dist,
    ))
}

#[test]
fn shallow_capsule_contacts_match_parry() {
    let mut world = floor();
    let cases = [
        center_at(-0.05),
        center_at(-0.02),
        Vec3::new(0.2, HALF + RADIUS - 0.03, 0.1),
    ];
    for at in cases {
        let mut out = ContactBuf::new();
        let mut core = CoreBuf::new();
        world
            .queries()
            .contacts_and_core(capsule(), at, Quat::IDENTITY, 0.02, &mut out, &mut core);
        assert!(core.is_empty(), "{at}");
        let (want_n, want_d) = parry_contact(&world, at).expect("parry contact");
        assert_eq!(out.len(), 1, "{at}");
        assert!((out[0].normal - want_n).length() < 1.0e-4, "{at}");
        assert!(
            (out[0].depth - want_d).abs() < 1.0e-4,
            "{at} {} vs {want_d}",
            out[0].depth
        );
    }
}

#[test]
fn a_core_inside_a_cuboid_is_not_a_contact() {
    let mut world = cuboid();
    let mut out = ContactBuf::new();
    let mut core = CoreBuf::new();
    world.queries().contacts_and_core(
        capsule(),
        Vec3::new(0.0, 0.0, 0.0),
        Quat::IDENTITY,
        0.02,
        &mut out,
        &mut core,
    );
    assert!(out.is_empty());
    assert_eq!(core.len(), 1);
}

#[test]
fn capsule_contacts_allocate_nothing() {
    let capsule = capsule();
    let mut floor = floor();
    let mut cuboid = cuboid();
    let mut hull = hull();
    let mut mesh = trimesh();
    let mut out = ContactBuf::new();
    let sunk_floor = center_at(-0.05);
    let sunk_solid = Vec3::new(0.0, 1.60, 0.0);
    assert_zero_alloc("capsule_floor", 1, 32, || {
        floor
            .queries()
            .contacts(capsule, sunk_floor, Quat::IDENTITY, 0.02, &mut out);
        assert!(!out.is_empty());
    });
    assert_zero_alloc("capsule_cuboid", 1, 32, || {
        cuboid
            .queries()
            .contacts(capsule, sunk_solid, Quat::IDENTITY, 0.02, &mut out);
        assert!(!out.is_empty());
    });
    assert_zero_alloc("capsule_hull", 1, 32, || {
        hull.queries()
            .contacts(capsule, sunk_solid, Quat::IDENTITY, 0.02, &mut out);
        assert!(!out.is_empty());
    });
    assert_zero_alloc("capsule_trimesh", 1, 32, || {
        mesh.queries()
            .contacts(capsule, center_at(-0.30), Quat::IDENTITY, 0.02, &mut out);
        assert!(!out.is_empty());
    });
}
