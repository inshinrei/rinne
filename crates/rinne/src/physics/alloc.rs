use glam::{Affine3A, Quat, Vec3};

use crate::diag::testing::assert_zero_alloc;
use crate::mem::MemBudgets;

use super::{
    ColliderId, ColliderShape, ContactBuf, PhysicsWorld, QueryFilter, QueryShape, Sensor,
    SensorBuf, SensorKind, SurfaceTag,
};

fn range(sensors: u16) -> (PhysicsWorld, Vec<ColliderId>) {
    let mut world = PhysicsWorld::with_capacity(&MemBudgets::default());
    let mut placed = 0u32;
    'place: for z in 0..27 {
        for x in 0..26 {
            if placed == 700 {
                break 'place;
            }
            world.add_static(
                ColliderShape::Cuboid {
                    half: Vec3::splat(0.5),
                },
                Affine3A::from_translation(Vec3::new(x as f32 * 4.0, 0.0, z as f32 * 4.0)),
                SurfaceTag::default(),
            );
            placed += 1;
        }
    }
    assert_eq!(placed, 700);
    let mut ids = Vec::with_capacity(sensors as usize);
    for index in 0..sensors {
        ids.push(world.add_sensor(Sensor {
            kind: SensorKind::Zone(index),
            shape: ColliderShape::Capsule {
                radius: 0.35,
                half_height: 0.55,
            },
            pose: Affine3A::from_translation(Vec3::new(index as f32 * 4.0, 4.0, -8.0)),
        }));
    }
    world.update_queries();
    (world, ids)
}

fn ray_hits(world: &mut PhysicsWorld, x: f32) -> bool {
    world
        .queries()
        .raycast(
            Vec3::new(x, 30.0, 0.0),
            Vec3::new(0.0, -1.0, 0.0),
            60.0,
            QueryFilter::default(),
        )
        .is_some()
}

fn overlaps(world: &mut PhysicsWorld, at: Vec3) -> bool {
    world.queries().overlap_any(
        QueryShape::Sphere { r: 0.4 },
        at,
        Quat::IDENTITY,
        QueryFilter::default(),
    )
}

#[test]
fn set_pose_moves_the_sensor_in_the_broad_phase() {
    let (mut world, ids) = range(1);
    let id = ids[0];
    let old = Vec3::new(0.0, 4.0, -8.0);
    let far = Vec3::new(0.0, 40.0, -8.0);
    assert!(overlaps(&mut world, old));
    world.set_pose(id, Affine3A::from_translation(far));
    assert!(overlaps(&mut world, far));
    assert!(!overlaps(&mut world, old));
}

#[test]
fn set_pose_on_a_removed_id_does_not_revive_it() {
    let (mut world, ids) = range(1);
    let id = ids[0];
    let old = Vec3::new(0.0, 4.0, -8.0);
    let far = Vec3::new(0.0, 40.0, -8.0);
    assert!(overlaps(&mut world, old));

    let stale = ColliderId::new(id.index(), id.generation().wrapping_add(1));
    world.set_pose(stale, Affine3A::from_translation(far));
    world.set_pose(ColliderId::new(9_000, 1), Affine3A::from_translation(far));
    world.set_pose(
        id,
        Affine3A::from_translation(Vec3::new(f32::NAN, 4.0, -8.0)),
    );
    world.set_pose(
        id,
        Affine3A::from_rotation_translation(Quat::from_xyzw(f32::NAN, 0.0, 0.0, 1.0), old),
    );
    assert!(overlaps(&mut world, old));
    assert!(!overlaps(&mut world, far));

    world.remove(id);
    world.update_queries();
    world.set_pose(id, Affine3A::from_translation(far));
    world.update_queries();
    assert!(!overlaps(&mut world, far));
    assert!(!overlaps(&mut world, old));
    assert_eq!(world.tag(id), SurfaceTag::default());
}

#[test]
fn queries_allocate_nothing() {
    let (mut world, _) = range(18);
    let filter = QueryFilter::default();
    let capsule = QueryShape::Capsule {
        radius: 0.3,
        half_height: 0.5,
    };
    let sphere = QueryShape::Sphere { r: 0.4 };
    let mut contacts = ContactBuf::new();
    let mut sensors = SensorBuf::new();

    assert_zero_alloc("raycast", 1, 10_000, || {
        world.take_stats();
        assert!(
            world
                .queries()
                .raycast(
                    Vec3::new(0.0, 2.0, 0.0),
                    Vec3::new(0.0, -1.0, 0.0),
                    5.0,
                    filter,
                )
                .is_some()
        );
    });
    assert_zero_alloc("capsule shape_cast", 1, 10_000, || {
        world.take_stats();
        assert!(
            world
                .queries()
                .shape_cast(
                    capsule,
                    Vec3::new(0.0, 3.0, 0.0),
                    Quat::IDENTITY,
                    Vec3::new(0.0, -1.0, 0.0),
                    5.0,
                    filter,
                )
                .is_some()
        );
    });
    assert_zero_alloc("sphere shape_cast", 1, 10_000, || {
        world.take_stats();
        assert!(
            world
                .queries()
                .shape_cast(
                    sphere,
                    Vec3::new(4.0, 3.0, 4.0),
                    Quat::IDENTITY,
                    Vec3::new(0.0, -1.0, 0.0),
                    5.0,
                    filter,
                )
                .is_some()
        );
    });
    assert_zero_alloc("overlap_any", 1, 10_000, || {
        world.take_stats();
        assert!(world.queries().overlap_any(
            sphere,
            Vec3::new(8.0, 0.2, 8.0),
            Quat::IDENTITY,
            filter,
        ));
    });
    assert_zero_alloc("contacts", 1, 10_000, || {
        world.take_stats();
        world.queries().contacts(
            sphere,
            Vec3::new(8.0, 0.2, 8.0),
            Quat::IDENTITY,
            0.05,
            &mut contacts,
        );
        assert!(!contacts.is_empty());
    });
    assert_zero_alloc("sensors_at", 1, 10_000, || {
        world.take_stats();
        world
            .queries()
            .sensors_at(sphere, Vec3::new(0.0, 4.0, -8.0), &mut sensors);
        assert!(!sensors.is_empty());
    });
}

#[test]
fn sensor_pose_changes_allocate_nothing() {
    let (mut world, ids) = range(18);
    let low = Vec3::new(0.0, 4.0, -8.0);
    let high_pos = Vec3::new(0.0, 6.0, -8.0);
    assert!(overlaps(&mut world, low));
    world.set_pose(ids[0], Affine3A::from_translation(high_pos));
    assert!(overlaps(&mut world, high_pos));
    assert!(!overlaps(&mut world, low));
    world.set_pose(ids[0], Affine3A::from_translation(low));

    let mut high = false;
    assert_zero_alloc("sensor poses", 8, 10_000, || {
        high = !high;
        let y = if high { 6.0 } else { 4.0 };
        for (index, id) in ids.iter().enumerate() {
            world.set_pose(
                *id,
                Affine3A::from_translation(Vec3::new(index as f32 * 4.0, y, -8.0)),
            );
        }
        world.update_queries();
    });
}

#[test]
fn set_pose_rotates_a_cuboid() {
    let mut world = PhysicsWorld::with_capacity(&MemBudgets::default());
    let id = world.add_static(
        ColliderShape::Cuboid {
            half: Vec3::new(0.25, 2.0, 0.25),
        },
        Affine3A::from_translation(Vec3::new(0.0, 10.0, 0.0)),
        SurfaceTag::default(),
    );
    world.update_queries();
    assert!(!ray_hits(&mut world, 1.5));
    world.set_pose(
        id,
        Affine3A::from_rotation_translation(
            Quat::from_rotation_z(std::f32::consts::FRAC_PI_2),
            Vec3::new(0.0, 10.0, 0.0),
        ),
    );
    assert!(ray_hits(&mut world, 1.5));
}

#[test]
fn set_pose_moves_a_reused_generation() {
    let (mut world, ids) = range(1);
    let old = ids[0];
    world.remove(old);
    world.update_queries();
    let new = world.add_sensor(Sensor {
        kind: SensorKind::Zone(7),
        shape: ColliderShape::Capsule {
            radius: 0.35,
            half_height: 0.55,
        },
        pose: Affine3A::from_translation(Vec3::new(0.0, 4.0, -8.0)),
    });
    world.update_queries();
    assert_eq!(new.index(), old.index());
    assert_ne!(new.generation(), old.generation());
    let old_at = Vec3::new(0.0, 4.0, -8.0);
    let far = Vec3::new(0.0, 40.0, -8.0);
    world.set_pose(new, Affine3A::from_translation(far));
    assert!(overlaps(&mut world, far));
    assert!(!overlaps(&mut world, old_at));
    world.set_pose(old, Affine3A::from_translation(old_at));
    assert!(overlaps(&mut world, far));
    assert!(!overlaps(&mut world, old_at));
}

#[test]
fn set_pose_leaves_a_baked_hull_and_trimesh() {
    let hull = vec![
        Vec3::new(-1.0, 0.0, -1.0),
        Vec3::new(1.0, 0.0, -1.0),
        Vec3::new(1.0, 0.0, 1.0),
        Vec3::new(-1.0, 0.0, 1.0),
        Vec3::new(-1.0, 1.0, -1.0),
        Vec3::new(1.0, 1.0, -1.0),
        Vec3::new(1.0, 1.0, 1.0),
        Vec3::new(-1.0, 1.0, 1.0),
    ];
    let mut world = PhysicsWorld::with_capacity(&MemBudgets::default());
    let id = world.add_static(
        ColliderShape::ConvexHull(hull),
        Affine3A::from_translation(Vec3::new(10.0, 0.0, 0.0)),
        SurfaceTag::default(),
    );
    world.update_queries();
    assert!(ray_hits(&mut world, 10.0));
    world.set_pose(id, Affine3A::from_translation(Vec3::new(20.0, 0.0, 0.0)));
    world.update_queries();
    assert!(ray_hits(&mut world, 10.0));
    assert!(!ray_hits(&mut world, 20.0));
    assert!(!ray_hits(&mut world, 30.0));

    let mut world = PhysicsWorld::with_capacity(&MemBudgets::default());
    let id = world.add_static(
        ColliderShape::TriMesh {
            verts: vec![
                Vec3::new(-1.0, 0.0, -1.0),
                Vec3::new(1.0, 0.0, -1.0),
                Vec3::new(1.0, 0.0, 1.0),
                Vec3::new(-1.0, 0.0, 1.0),
            ],
            idx: vec![[0, 2, 1], [0, 3, 2]],
        },
        Affine3A::from_translation(Vec3::new(10.0, 0.0, 0.0)),
        SurfaceTag::default(),
    );
    world.update_queries();
    world.set_pose(id, Affine3A::from_translation(Vec3::new(20.0, 0.0, 0.0)));
    world.update_queries();
    assert!(ray_hits(&mut world, 10.0));
    assert!(!ray_hits(&mut world, 20.0));
    assert!(!ray_hits(&mut world, 30.0));
}

#[test]
fn set_pose_before_the_first_update_does_not_insert_a_leaf() {
    let mut world = PhysicsWorld::with_capacity(&MemBudgets::default());
    let first = world.add_static(
        ColliderShape::Cuboid {
            half: Vec3::splat(0.5),
        },
        Affine3A::from_translation(Vec3::ZERO),
        SurfaceTag::default(),
    );
    let _ = world.add_static(
        ColliderShape::Cuboid {
            half: Vec3::splat(0.5),
        },
        Affine3A::from_translation(Vec3::new(10.0, 0.0, 0.0)),
        SurfaceTag::default(),
    );
    world.set_pose(first, Affine3A::from_translation(Vec3::new(4.0, 0.0, 0.0)));
    assert!(!ray_hits(&mut world, 0.0));
    assert!(!ray_hits(&mut world, 4.0));
    assert!(!ray_hits(&mut world, 10.0));
    world.update_queries();
    assert!(!ray_hits(&mut world, 0.0));
    assert!(ray_hits(&mut world, 4.0));
    assert!(ray_hits(&mut world, 10.0));
}
