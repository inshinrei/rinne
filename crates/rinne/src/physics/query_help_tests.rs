use glam::{Affine3A, Quat, Vec3};

use crate::mem::MemBudgets;

use super::query_help::{id_of, tag_matches, tag_of, unit_dir};
use super::{ColliderShape, PhysicsWorld, QueryFilter, QueryShape, SurfaceTag};

fn fresh() -> PhysicsWorld {
    PhysicsWorld::with_capacity(&MemBudgets {
        max_colliders: 8,
        ..MemBudgets::default()
    })
}

#[test]
fn tag_of_returns_the_live_tag_and_default_for_a_stale_id() {
    let mut world = fresh();
    let climb = SurfaceTag {
        climbable: true,
        ..SurfaceTag::default()
    };
    let id = world.add_static(
        ColliderShape::Cuboid {
            half: Vec3::splat(0.5),
        },
        Affine3A::IDENTITY,
        climb,
    );
    assert_eq!(tag_of(&world.meta, id), climb);
    world.remove(id);
    assert_eq!(tag_of(&world.meta, id), SurfaceTag::default());
    let reused = world.add_static(
        ColliderShape::Cuboid {
            half: Vec3::splat(0.5),
        },
        Affine3A::IDENTITY,
        climb,
    );
    assert_eq!(reused.index(), id.index());
    assert_eq!(tag_of(&world.meta, id), SurfaceTag::default());
    assert_eq!(tag_of(&world.meta, reused), climb);
}

#[test]
fn query_helpers_reject_stale_handles_and_bad_directions() {
    let mut world = fresh();
    let id = world.add_static(
        ColliderShape::Cuboid {
            half: Vec3::splat(0.5),
        },
        Affine3A::IDENTITY,
        SurfaceTag::default(),
    );
    world.update_queries();
    let handle = world
        .colliders
        .iter()
        .next()
        .map(|(handle, _)| handle)
        .expect("handle");
    assert_eq!(id_of(&world.meta, handle), Some(id));
    assert!(tag_matches(&world.meta, handle, None));
    assert!(tag_matches(
        &world.meta,
        handle,
        Some(SurfaceTag::default())
    ));
    assert!(!tag_matches(
        &world.meta,
        handle,
        Some(SurfaceTag {
            climbable: true,
            ..SurfaceTag::default()
        })
    ));
    world.remove(id);
    assert_eq!(id_of(&world.meta, handle), None);
    assert!(tag_matches(&world.meta, handle, None));
    assert!(!tag_matches(
        &world.meta,
        handle,
        Some(SurfaceTag::default())
    ));

    assert_eq!(unit_dir(Vec3::ZERO, Vec3::Y, 1.0), Some(Vec3::Y));
    assert_eq!(unit_dir(Vec3::ZERO, Vec3::Y * 4.0, 1.0), Some(Vec3::Y));
    assert_eq!(unit_dir(Vec3::ZERO, Vec3::ZERO, 1.0), None);
    assert_eq!(unit_dir(Vec3::ZERO, Vec3::Y, -0.1), None);
    assert_eq!(unit_dir(Vec3::ZERO, Vec3::Y, 0.0), Some(Vec3::Y));
    assert_eq!(unit_dir(Vec3::new(f32::NAN, 0.0, 0.0), Vec3::Y, 1.0), None);
    assert_eq!(
        unit_dir(Vec3::ZERO, Vec3::new(f32::NAN, 0.0, 0.0), 1.0),
        None
    );
    assert_eq!(unit_dir(Vec3::ZERO, Vec3::Y, f32::NAN), None);

    let mut world = fresh();
    let _ = &mut world;
    world.add_static(
        ColliderShape::Cuboid {
            half: Vec3::splat(0.5),
        },
        Affine3A::IDENTITY,
        SurfaceTag::default(),
    );
    world.update_queries();
    assert!(
        world
            .queries()
            .raycast(
                Vec3::new(0.0, 2.0, 0.0),
                Vec3::NEG_Y,
                0.0,
                QueryFilter::default()
            )
            .is_none()
    );
    assert!(!world.queries().overlap_any(
        QueryShape::Sphere { r: 0.1 },
        Vec3::new(0.0, 3.0, 0.0),
        Quat::IDENTITY,
        QueryFilter::default(),
    ));
}
