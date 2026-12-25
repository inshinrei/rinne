#[cfg(debug_assertions)]
use std::panic::{AssertUnwindSafe, catch_unwind};

use glam::{Affine3A, Quat, Vec3};

use crate::mem::MemBudgets;

use super::{
    ColliderId, ColliderShape, ContactBuf, PhysicsWorld, QueryFilter, QueryShape, QueryStats,
    Sensor, SensorBuf, SensorKind, SurfaceTag,
};

fn fresh() -> PhysicsWorld {
    PhysicsWorld::with_capacity(&MemBudgets {
        max_colliders: 64,
        ..MemBudgets::default()
    })
}

fn add_box(world: &mut PhysicsWorld, pos: Vec3, tag: SurfaceTag) -> ColliderId {
    world.add_static(
        ColliderShape::Cuboid {
            half: Vec3::splat(0.5),
        },
        Affine3A::from_translation(pos),
        tag,
    )
}

fn down(world: &mut PhysicsWorld, origin: Vec3, filter: QueryFilter) -> Option<super::RayHit> {
    world
        .queries()
        .raycast(origin, Vec3::new(0.0, -1.0, 0.0), 10.0, filter)
}

fn near_v(got: Vec3, want: Vec3) {
    assert!((got - want).length() < 1e-3, "{got} vs {want}");
}

fn near_f(got: f32, want: f32) {
    assert!((got - want).abs() < 1e-3, "{got} vs {want}");
}

#[test]
fn ray_and_shape_cast_hit_the_box() {
    let mut world = fresh();
    let id = add_box(&mut world, Vec3::ZERO, SurfaceTag::default());
    assert!(down(&mut world, Vec3::new(0.0, 2.0, 0.0), QueryFilter::default()).is_none());
    world.update_queries();

    let hit = down(&mut world, Vec3::new(0.0, 2.0, 0.0), QueryFilter::default()).unwrap();
    assert_eq!(hit.collider, id);
    near_f(hit.toi, 1.5);
    near_v(hit.normal, Vec3::Y);
    near_v(hit.point, Vec3::new(0.0, 0.5, 0.0));

    let angled = world
        .queries()
        .raycast(
            Vec3::new(0.0, 2.0, 0.0),
            Vec3::new(0.0, -2.0, 0.0),
            10.0,
            QueryFilter::default(),
        )
        .unwrap();
    near_f(angled.toi, 1.5);
    near_v(angled.point, Vec3::new(0.0, 0.5, 0.0));

    assert!(
        world
            .queries()
            .raycast(
                Vec3::new(0.0, 2.0, 0.0),
                Vec3::Y,
                10.0,
                QueryFilter::default(),
            )
            .is_none()
    );

    let cast = world
        .queries()
        .shape_cast(
            QueryShape::Cuboid {
                half: Vec3::splat(0.25),
            },
            Vec3::new(0.0, 2.0, 0.0),
            Quat::IDENTITY,
            Vec3::new(0.0, -1.0, 0.0),
            10.0,
            QueryFilter::default(),
        )
        .unwrap();
    assert_eq!(cast.collider, id);
    assert!(!cast.started_penetrating);
    near_f(cast.toi, 1.25);
    near_v(cast.point, Vec3::new(0.0, 0.5, 0.0));
    near_v(cast.normal, Vec3::Y);

    let buried = world
        .queries()
        .shape_cast(
            QueryShape::Cuboid {
                half: Vec3::splat(0.25),
            },
            Vec3::ZERO,
            Quat::IDENTITY,
            Vec3::new(0.0, -1.0, 0.0),
            10.0,
            QueryFilter::default(),
        )
        .unwrap();
    assert!(buried.started_penetrating);
}

#[test]
fn filters_skip_sensors_and_match_tags() {
    let mut world = fresh();
    let solid = add_box(&mut world, Vec3::ZERO, SurfaceTag::default());
    let _sensor = world.add_sensor(Sensor {
        kind: SensorKind::KillVolume,
        shape: ColliderShape::Sphere { r: 0.2 },
        pose: Affine3A::from_translation(Vec3::new(0.0, 1.0, 0.0)),
    });
    world.update_queries();
    let origin = Vec3::new(0.0, 2.0, 0.0);
    let open = down(&mut world, origin, QueryFilter::default()).unwrap();
    near_f(open.toi, 0.8);
    let solids = down(
        &mut world,
        origin,
        QueryFilter {
            exclude_sensors: true,
            only_tags: None,
        },
    )
    .unwrap();
    assert_eq!(solids.collider, solid);
    near_f(solids.toi, 1.5);

    let mut tagged = fresh();
    let climb = SurfaceTag {
        climbable: true,
        ..SurfaceTag::default()
    };
    let narrow = SurfaceTag {
        narrow: true,
        ..SurfaceTag::default()
    };
    let far = add_box(&mut tagged, Vec3::ZERO, climb);
    let near = add_box(&mut tagged, Vec3::new(0.0, 2.0, 0.0), narrow);
    tagged.update_queries();
    let origin = Vec3::new(0.0, 4.0, 0.0);
    assert_eq!(
        down(&mut tagged, origin, QueryFilter::default())
            .unwrap()
            .collider,
        near
    );
    let filtered = down(
        &mut tagged,
        origin,
        QueryFilter {
            exclude_sensors: false,
            only_tags: Some(climb),
        },
    )
    .unwrap();
    assert_eq!(filtered.collider, far);
    near_f(filtered.toi, 3.5);
}

#[test]
fn overlap_contacts_and_sensors() {
    let mut world = fresh();
    let id = add_box(&mut world, Vec3::ZERO, SurfaceTag::default());
    world.update_queries();
    let sphere = QueryShape::Sphere { r: 0.5 };
    assert!(world.queries().overlap_any(
        sphere,
        Vec3::ZERO,
        Quat::IDENTITY,
        QueryFilter::default()
    ));
    assert!(!world.queries().overlap_any(
        sphere,
        Vec3::new(0.0, 5.0, 0.0),
        Quat::IDENTITY,
        QueryFilter::default()
    ));

    let mut contacts = ContactBuf::new();
    world.queries().contacts(
        sphere,
        Vec3::new(0.0, 0.9, 0.0),
        Quat::IDENTITY,
        0.2,
        &mut contacts,
    );
    assert_eq!(contacts.len(), 1);
    assert_eq!(contacts[0].collider, id);
    near_v(contacts[0].normal, Vec3::Y);
    near_f(contacts[0].depth, 0.1);

    let mut stacked = fresh();
    let mut ids = Vec::new();
    for _ in 0..17 {
        ids.push(add_box(&mut stacked, Vec3::ZERO, SurfaceTag::default()));
    }
    stacked.update_queries();
    let mut contacts = ContactBuf::new();
    stacked.queries().contacts(
        QueryShape::Sphere { r: 1.0 },
        Vec3::ZERO,
        Quat::IDENTITY,
        0.1,
        &mut contacts,
    );
    assert_eq!(contacts.len(), 16);
    assert!(
        contacts
            .windows(2)
            .all(|pair| pair[0].collider < pair[1].collider)
    );
    assert!(contacts.iter().all(|hit| hit.collider != ids[16]));
    assert_eq!(contacts[0].collider, ids[0]);

    let mut sensed = fresh();
    let _solid = add_box(&mut sensed, Vec3::ZERO, SurfaceTag::default());
    let mut sensors = Vec::new();
    for index in 0..9u16 {
        sensors.push(sensed.add_sensor(Sensor {
            kind: SensorKind::Zone(index),
            shape: ColliderShape::Sphere { r: 0.5 },
            pose: Affine3A::IDENTITY,
        }));
    }
    sensed.update_queries();
    let mut found = SensorBuf::new();
    sensed
        .queries()
        .sensors_at(QueryShape::Sphere { r: 0.2 }, Vec3::ZERO, &mut found);
    assert_eq!(found.len(), 8);
    assert!(found.windows(2).all(|pair| pair[0].0 < pair[1].0));
    assert_eq!(found[0], (sensors[0], SensorKind::Zone(0)));
    assert!(found.iter().all(|hit| hit.0 != sensors[8]));
}

#[test]
fn contacts_skip_sensors() {
    let mut world = fresh();
    world.add_sensor(Sensor {
        kind: SensorKind::KillVolume,
        shape: ColliderShape::Cuboid {
            half: Vec3::splat(0.5),
        },
        pose: Affine3A::IDENTITY,
    });
    world.update_queries();
    let mut contacts = ContactBuf::new();
    let sphere = QueryShape::Sphere { r: 0.5 };
    world
        .queries()
        .contacts(sphere, Vec3::ZERO, Quat::IDENTITY, 0.2, &mut contacts);
    assert!(contacts.is_empty());

    let solid = add_box(&mut world, Vec3::ZERO, SurfaceTag::default());
    world.update_queries();
    world
        .queries()
        .contacts(sphere, Vec3::ZERO, Quat::IDENTITY, 0.2, &mut contacts);
    assert_eq!(contacts.len(), 1);
    assert_eq!(contacts[0].collider, solid);
}

#[test]
fn full_contact_buffer_keeps_the_lowest_ids() {
    let mut out = ContactBuf::new();
    for index in (1..=16).rev() {
        super::queries::keep_contact(&mut out, contact(index));
    }
    super::queries::keep_contact(&mut out, contact(0));
    assert_eq!(out.len(), 16);
    assert_eq!(out[0].collider, ColliderId::new(0, 1));
    assert!(out.iter().all(|hit| hit.collider != ColliderId::new(16, 1)));
    super::queries::keep_contact(&mut out, contact(17));
    assert_eq!(out[0].collider, ColliderId::new(0, 1));
    assert!(out.iter().all(|hit| hit.collider != ColliderId::new(17, 1)));
}

fn contact(index: u32) -> super::Contact {
    super::Contact {
        normal: Vec3::Y,
        depth: 0.0,
        collider: ColliderId::new(index, 1),
    }
}

#[test]
fn remove_clear_and_stats_drop_stale_results() {
    let mut world = fresh();
    let id = add_box(&mut world, Vec3::ZERO, SurfaceTag::default());
    let other = add_box(&mut world, Vec3::new(10.0, 0.0, 0.0), SurfaceTag::default());
    world.update_queries();
    assert_eq!(
        down(&mut world, Vec3::new(0.0, 2.0, 0.0), QueryFilter::default())
            .unwrap()
            .collider,
        id
    );
    assert_eq!(
        down(
            &mut world,
            Vec3::new(10.0, 2.0, 0.0),
            QueryFilter::default()
        )
        .unwrap()
        .collider,
        other
    );

    world.remove(id);
    world.remove(id);
    world.update_queries();
    assert!(down(&mut world, Vec3::new(0.0, 2.0, 0.0), QueryFilter::default()).is_none());
    assert_eq!(world.tag(id), SurfaceTag::default());
    assert_eq!(
        down(
            &mut world,
            Vec3::new(10.0, 2.0, 0.0),
            QueryFilter::default()
        )
        .unwrap()
        .collider,
        other
    );

    world.clear();
    world.update_queries();
    assert!(
        down(
            &mut world,
            Vec3::new(10.0, 2.0, 0.0),
            QueryFilter::default()
        )
        .is_none()
    );
    assert_eq!(world.tag(other), SurfaceTag::default());

    let stats = world.take_stats();
    assert_eq!(stats.rays, 1);
    assert_eq!(stats.total, 1);
    assert_eq!(world.take_stats(), QueryStats::default());
}

#[test]
fn clear_does_not_reuse_a_collider_id() {
    let mut world = fresh();
    let old = add_box(
        &mut world,
        Vec3::ZERO,
        SurfaceTag {
            climbable: true,
            ..SurfaceTag::default()
        },
    );
    world.clear();
    let new_id = add_box(&mut world, Vec3::new(4.0, 0.0, 0.0), SurfaceTag::default());
    assert_ne!(old, new_id);
    assert_eq!(world.tag(old), SurfaceTag::default());
    world.remove(old);
    world.update_queries();
    assert_eq!(
        down(&mut world, Vec3::new(4.0, 2.0, 0.0), QueryFilter::default())
            .unwrap()
            .collider,
        new_id
    );
    assert!(down(&mut world, Vec3::new(0.0, 2.0, 0.0), QueryFilter::default()).is_none());
}

#[test]
fn clear_drops_a_reused_generation() {
    let mut world = fresh();
    let first = add_box(&mut world, Vec3::ZERO, SurfaceTag::default());
    world.remove(first);
    let reused = add_box(&mut world, Vec3::ZERO, SurfaceTag::default());
    assert_eq!(reused.index(), first.index());
    assert_ne!(reused.generation(), first.generation());
    world.update_queries();
    world.clear();
    assert!(!world.queries().overlap_any(
        QueryShape::Sphere { r: 0.4 },
        Vec3::ZERO,
        Quat::IDENTITY,
        QueryFilter::default(),
    ));
    let next = add_box(&mut world, Vec3::ZERO, SurfaceTag::default());
    assert_eq!(next.index(), reused.index());
    assert_ne!(next, reused);
    world.update_queries();
    assert_eq!(
        down(&mut world, Vec3::new(0.0, 2.0, 0.0), QueryFilter::default())
            .unwrap()
            .collider,
        next
    );
}

#[test]
fn stale_remove_after_reuse_keeps_the_new_collider() {
    let mut world = fresh();
    let old = add_box(&mut world, Vec3::ZERO, SurfaceTag::default());
    world.remove(old);
    let new_id = add_box(&mut world, Vec3::new(4.0, 0.0, 0.0), SurfaceTag::default());
    assert_ne!(old, new_id);
    world.remove(old);
    world.update_queries();
    assert_eq!(
        down(&mut world, Vec3::new(4.0, 2.0, 0.0), QueryFilter::default())
            .unwrap()
            .collider,
        new_id
    );
}

#[test]
fn bad_input_misses_and_still_counts() {
    let mut world = fresh();
    add_box(&mut world, Vec3::ZERO, SurfaceTag::default());
    world.update_queries();
    assert!(
        world
            .queries()
            .raycast(Vec3::ZERO, Vec3::ZERO, 1.0, QueryFilter::default())
            .is_none()
    );
    assert!(
        world
            .queries()
            .raycast(
                Vec3::new(f32::NAN, 0.0, 0.0),
                Vec3::NEG_Y,
                1.0,
                QueryFilter::default(),
            )
            .is_none()
    );
    let stats = world.take_stats();
    assert_eq!(stats.rays, 2);
    assert_eq!(stats.total, 2);
}

#[test]
fn scaled_cuboid_bakes_half_extents() {
    let mut world = fresh();
    world.add_static(
        ColliderShape::Cuboid {
            half: Vec3::splat(0.5),
        },
        Affine3A::from_scale(Vec3::splat(2.0)),
        SurfaceTag::default(),
    );
    world.update_queries();
    let hit = down(&mut world, Vec3::new(0.0, 3.0, 0.0), QueryFilter::default()).unwrap();
    near_f(hit.toi, 2.0);
    near_v(hit.point, Vec3::Y);
}

#[cfg(debug_assertions)]
#[test]
fn the_129th_query_panics() {
    let mut world = fresh();
    for _ in 0..128 {
        assert!(
            world
                .queries()
                .raycast(Vec3::ZERO, Vec3::ZERO, 1.0, QueryFilter::default())
                .is_none()
        );
    }
    let panicked = catch_unwind(AssertUnwindSafe(|| {
        let _ = world
            .queries()
            .raycast(Vec3::ZERO, Vec3::ZERO, 1.0, QueryFilter::default());
    }));
    assert!(panicked.is_err());
}

#[test]
fn rapier_reexports_parry_and_na() {
    let pose = rapier3d::parry::math::Pose::identity();
    let vector = rapier3d::na::Vector3::<f32>::new(0.0, 1.0, 0.0);
    assert_eq!(vector.y, 1.0);
    assert_eq!(pose, rapier3d::parry::math::Pose::identity());
}
