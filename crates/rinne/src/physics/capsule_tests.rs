use glam::{Affine3A, Quat, Vec3};
use rapier3d::parry::query::contact;

use crate::diag::testing::assert_zero_alloc;
use crate::mem::MemBudgets;

use super::convert::{pose_from, query_shape};
use super::{ColliderId, ColliderShape, ContactBuf, CoreBuf, PhysicsWorld, QueryShape, SurfaceTag};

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
    parry_hit(world, at, false)
}

fn parry_segment(world: &PhysicsWorld, at: Vec3) -> Option<(Vec3, f32)> {
    parry_hit(world, at, true)
}

fn parry_hit(world: &PhysicsWorld, at: Vec3, segment: bool) -> Option<(Vec3, f32)> {
    let stack = query_shape(capsule());
    let pose = pose_from(at, Quat::IDENTITY);
    let handle = world.colliders.iter().next()?.0;
    let collider = world.colliders.get(handle)?;
    let core = rapier3d::parry::shape::Segment::new(
        rapier3d::parry::math::Vector::new(0.0, -HALF, 0.0),
        rapier3d::parry::math::Vector::new(0.0, HALF, 0.0),
    );
    let shape: &dyn rapier3d::parry::shape::Shape = if segment { &core } else { stack.as_shape() };
    let prediction = if segment { RADIUS + 0.02 } else { 0.02 };
    let hit = contact(
        &pose,
        shape,
        collider.position(),
        collider.shape(),
        prediction,
    )
    .ok()??;
    let depth = if segment {
        RADIUS - hit.dist
    } else {
        -hit.dist
    };
    Some((
        Vec3::new(hit.normal2.x, hit.normal2.y, hit.normal2.z),
        depth,
    ))
}

fn assert_match(world: &mut PhysicsWorld, at: Vec3) {
    assert_against(world, at, false);
}

fn assert_segment_match(world: &mut PhysicsWorld, at: Vec3) {
    assert_against(world, at, true);
}

fn assert_against(world: &mut PhysicsWorld, at: Vec3, segment: bool) {
    let mut out = ContactBuf::new();
    let mut core = CoreBuf::new();
    world
        .queries()
        .contacts_and_core(capsule(), at, Quat::IDENTITY, 0.02, &mut out, &mut core);
    assert!(core.is_empty(), "{at}");
    let (want_n, want_d) = if segment {
        parry_segment(world, at)
    } else {
        parry_contact(world, at)
    }
    .unwrap_or_else(|| panic!("parry contact {at} segment {segment}"));
    assert_eq!(out.len(), 1, "{at}");
    assert!(
        (out[0].normal - want_n).length() < 1.0e-4,
        "{at} n {} vs {want_n}",
        out[0].normal
    );
    assert!(
        (out[0].depth - want_d).abs() < 1.0e-4,
        "{at} {} vs {want_d}",
        out[0].depth
    );
}

#[test]
fn shallow_capsule_contacts_match_parry() {
    let mut floor = floor();
    for at in [
        center_at(-0.05),
        center_at(-0.02),
        Vec3::new(0.2, HALF + RADIUS - 0.03, 0.1),
    ] {
        assert_match(&mut floor, at);
    }
    let mut hull = hull();
    assert_match(&mut hull, Vec3::new(0.0, 1.60, 0.0));
    let mut mesh = trimesh();
    assert_segment_match(&mut mesh, center_at(-0.05));
    assert_segment_match(&mut mesh, Vec3::new(3.95, HALF + RADIUS - 0.05, 0.0));
    assert_segment_match(&mut mesh, Vec3::new(3.95, HALF + RADIUS - 0.05, 3.95));
    let mut back = trimesh();
    assert_segment_match(&mut back, Vec3::new(0.0, -HALF - RADIUS + 0.05, 0.0));
}

#[test]
fn depen_query_drops_depth_at_or_below_skin() {
    let mut world = floor();
    let mut out = ContactBuf::new();
    let mut core = CoreBuf::new();
    world.queries().contacts_and_core(
        capsule(),
        center_at(-0.02),
        Quat::IDENTITY,
        0.0,
        &mut out,
        &mut core,
    );
    assert_eq!(out.len(), 1);
    let skin = out[0].depth;
    world.queries().contacts_deeper_than(
        capsule(),
        center_at(-0.02),
        0.0,
        skin,
        &mut out,
        &mut core,
    );
    assert!(out.is_empty(), "depth {skin}");
    world.queries().contacts_deeper_than(
        capsule(),
        center_at(-0.05),
        0.0,
        0.02,
        &mut out,
        &mut core,
    );
    assert_eq!(out.len(), 1);
    assert!(out[0].depth > 0.02);
}

#[test]
fn depen_query_rejects_non_finite_input() {
    let mut world = floor();
    let mut out = ContactBuf::new();
    let mut core = CoreBuf::new();
    world.queries().contacts_deeper_than(
        capsule(),
        center_at(-0.05),
        0.0,
        0.02,
        &mut out,
        &mut core,
    );
    assert_eq!(out.len(), 1);
    world.queries().contacts_deeper_than(
        capsule(),
        Vec3::new(f32::NAN, 0.0, 0.0),
        0.0,
        0.02,
        &mut out,
        &mut core,
    );
    assert!(out.is_empty());
    assert!(core.is_empty());
    world.queries().contacts_deeper_than(
        capsule(),
        center_at(-0.05),
        f32::NAN,
        0.02,
        &mut out,
        &mut core,
    );
    assert!(out.is_empty());
}

#[test]
fn a_ball_just_off_the_capsule_core_is_core_inside() {
    let mut world = world();
    let ball_r = 0.2;
    world.add_static(
        ColliderShape::Sphere { r: ball_r },
        Affine3A::from_translation(Vec3::new(ball_r + 5.0e-7, 0.0, 0.0)),
        SurfaceTag::default(),
    );
    world.update_queries();
    let mut out = ContactBuf::new();
    let mut core = CoreBuf::new();
    world.queries().contacts_and_core(
        capsule(),
        Vec3::ZERO,
        Quat::IDENTITY,
        0.0,
        &mut out,
        &mut core,
    );
    assert!(out.is_empty());
    assert_eq!(core.len(), 1);
}

#[test]
fn contacts_keep_a_depth_within_skin() {
    let mut world = floor();
    let mut contacts = ContactBuf::new();
    world.queries().contacts(
        capsule(),
        center_at(-0.01),
        Quat::IDENTITY,
        0.0,
        &mut contacts,
    );
    assert_eq!(contacts.len(), 1);
    assert!(contacts[0].depth > 0.0 && contacts[0].depth <= 0.02);
}

#[test]
fn full_core_buffer_keeps_the_lowest_ids() {
    let mut out = CoreBuf::new();
    for index in (1..=16).rev() {
        super::keep::keep_core(&mut out, ColliderId::new(index, 1));
    }
    super::keep::keep_core(&mut out, ColliderId::new(0, 1));
    assert_eq!(out.len(), 16);
    assert_eq!(out[0], ColliderId::new(0, 1));
    assert!(out.iter().all(|id| *id != ColliderId::new(16, 1)));
    super::keep::keep_core(&mut out, ColliderId::new(17, 1));
    assert_eq!(out[0], ColliderId::new(0, 1));
    assert!(out.iter().all(|id| *id != ColliderId::new(17, 1)));
}

#[test]
fn depth_just_under_radius_is_surface_and_radius_is_core() {
    let mut world = floor();
    let mut out = ContactBuf::new();
    let mut core = CoreBuf::new();
    let under = center_at(-(RADIUS - 1.0e-4));
    world
        .queries()
        .contacts_and_core(capsule(), under, Quat::IDENTITY, 0.0, &mut out, &mut core);
    assert!(core.is_empty());
    assert_eq!(out.len(), 1);
    let at = center_at(-RADIUS);
    world
        .queries()
        .contacts_and_core(capsule(), at, Quat::IDENTITY, 0.0, &mut out, &mut core);
    assert!(out.is_empty());
    assert_eq!(core.len(), 1);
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
