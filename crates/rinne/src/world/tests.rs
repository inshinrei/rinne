use glam::{Affine3A, Quat, Vec3};

use super::{
    Children, Entity, GlobalTransform, Parent, PrevTransform, Static, Transform, World,
    propagate_transforms, store_prev,
};
use crate::diag::testing::assert_zero_alloc;
use crate::mem::MemBudgets;

fn world() -> World {
    let budgets = MemBudgets {
        max_entities: 64,
        ..MemBudgets::default()
    };
    World::with_capacity(&budgets)
}

fn at(pos: Vec3) -> Transform {
    Transform {
        rot: Quat::IDENTITY,
        pos,
        scale: Vec3::ONE,
    }
}

fn pose(rot: Quat, pos: Vec3, scale: Vec3) -> Transform {
    Transform { rot, pos, scale }
}

fn global(world: &World, entity: Entity) -> Affine3A {
    world.ecs.get::<&GlobalTransform>(entity).expect("global").0
}

fn transform(world: &World, entity: Entity) -> Transform {
    *world.ecs.get::<&Transform>(entity).expect("transform")
}

fn assert_affine(actual: Affine3A, expected: Affine3A) {
    let actual = glam::Mat4::from(actual);
    let expected = glam::Mat4::from(expected);
    assert!(actual.abs_diff_eq(expected, 1.0e-5), "{actual} {expected}");
}

fn placed(parent: Affine3A, local: &Transform, point: Vec3) -> Vec3 {
    let scaled = local.rot * (local.scale * point) + local.pos;
    parent.transform_point3(scaled)
}

#[test]
fn child_and_grandchild_globals_follow_the_chain() {
    let mut world = world();
    let parent = world.spawn((pose(
        Quat::from_rotation_y(0.4),
        Vec3::new(1.0, 0.0, 0.0),
        Vec3::ONE,
    ),));
    let child = world.spawn((pose(
        Quat::from_rotation_x(0.2),
        Vec3::new(0.0, 2.0, 0.0),
        Vec3::new(2.0, 1.0, 1.0),
    ),));
    let grand = world.spawn((at(Vec3::new(0.0, 0.0, 3.0)),));
    world.set_parent(child, Some(parent));
    world.set_parent(grand, Some(child));
    propagate_transforms(&mut world);

    let parent_global = global(&world, parent);
    let child_global = global(&world, child);
    let grand_global = global(&world, grand);
    assert_affine(
        parent_global,
        Affine3A::from_scale_rotation_translation(
            transform(&world, parent).scale,
            transform(&world, parent).rot,
            transform(&world, parent).pos,
        ),
    );
    let child_local = transform(&world, child);
    let grand_local = transform(&world, grand);
    assert!(
        child_global
            .transform_point3(Vec3::ZERO)
            .abs_diff_eq(placed(parent_global, &child_local, Vec3::ZERO), 1.0e-4)
    );
    assert!(
        child_global
            .transform_point3(Vec3::X)
            .abs_diff_eq(placed(parent_global, &child_local, Vec3::X), 1.0e-4)
    );
    assert!(
        grand_global
            .transform_point3(Vec3::ZERO)
            .abs_diff_eq(placed(child_global, &grand_local, Vec3::ZERO), 1.0e-4)
    );
    assert!(
        grand_global
            .transform_point3(Vec3::X)
            .abs_diff_eq(placed(child_global, &grand_local, Vec3::X), 1.0e-4)
    );
}

#[test]
fn despawn_recursive_removes_the_subtree_and_keeps_the_sibling() {
    let mut world = world();
    let parent = world.spawn((at(Vec3::ZERO),));
    let keep = world.spawn((at(Vec3::X),));
    let child = world.spawn((at(Vec3::Y),));
    let grand = world.spawn((at(Vec3::Z),));
    world.set_parent(keep, Some(parent));
    world.set_parent(child, Some(parent));
    world.set_parent(grand, Some(child));
    world.despawn_recursive(child);
    assert!(world.ecs.contains(parent));
    assert!(world.ecs.contains(keep));
    assert!(!world.ecs.contains(child));
    assert!(!world.ecs.contains(grand));
    let kids = world.ecs.get::<&Children>(parent).expect("children");
    assert_eq!(kids.0.as_slice(), &[keep]);
}

#[test]
fn set_parent_none_unlinks() {
    let mut world = world();
    let parent = world.spawn((at(Vec3::ZERO),));
    let child = world.spawn((at(Vec3::X),));
    world.set_parent(child, Some(parent));
    world.set_parent(child, None);
    assert!(world.ecs.get::<&Parent>(child).is_err());
    let kids = world.ecs.get::<&Children>(parent).expect("children");
    assert!(kids.0.is_empty());
}

#[test]
fn a_missing_despawn_or_parent_does_nothing() {
    let mut world = world();
    let parent = world.spawn((at(Vec3::ZERO),));
    world.despawn_recursive(Entity::DANGLING);
    world.set_parent(Entity::DANGLING, Some(parent));
    world.set_parent(parent, Some(Entity::DANGLING));
    assert!(world.ecs.contains(parent));
    assert!(world.ecs.get::<&Parent>(parent).is_err());
    assert!(world.ecs.get::<&Children>(parent).is_err());
    world.despawn_recursive(parent);
    world.despawn_recursive(parent);
    assert!(!world.ecs.contains(parent));
}

#[test]
#[should_panic(expected = "set_parent would cycle")]
fn self_parent_panics() {
    let mut world = world();
    let entity = world.spawn((at(Vec3::ZERO),));
    world.set_parent(entity, Some(entity));
}

#[test]
#[should_panic(expected = "set_parent would cycle")]
fn parenting_an_ancestor_panics() {
    let mut world = world();
    let parent = world.spawn((at(Vec3::ZERO),));
    let child = world.spawn((at(Vec3::X),));
    world.set_parent(child, Some(parent));
    world.set_parent(parent, Some(child));
}

#[test]
fn store_prev_copies_a_dynamic_transform_and_skips_static() {
    let mut world = world();
    let start = at(Vec3::ZERO);
    let moved = at(Vec3::new(3.0, 0.0, 0.0));
    let dynamic = world.spawn((moved, PrevTransform(start)));
    let fixed = world.spawn((moved, Static));
    store_prev(&mut world);
    let prev = world.ecs.get::<&PrevTransform>(dynamic).expect("prev").0;
    assert_eq!(prev, moved);
    assert!(world.ecs.get::<&PrevTransform>(fixed).is_err());
}

#[test]
fn propagate_leaves_a_static_child_at_its_spawn_global() {
    let mut world = world();
    let parent_pose = pose(
        Quat::from_rotation_y(0.3),
        Vec3::new(4.0, 0.0, 0.0),
        Vec3::ONE,
    );
    let parent = world.spawn((parent_pose,));
    propagate_transforms(&mut world);
    let child_pose = pose(
        Quat::IDENTITY,
        Vec3::new(3.0, 0.0, 0.0),
        Vec3::new(2.0, 1.0, 1.0),
    );
    let child = world.spawn((child_pose, Static));
    world.set_parent(child, Some(parent));
    let spawned = global(&world, child);
    let mut current = world.ecs.get::<&mut Transform>(child).expect("child");
    current.pos = Vec3::new(9.0, 1.0, 0.0);
    drop(current);
    let mut current = world.ecs.get::<&mut Transform>(parent).expect("parent");
    current.pos = Vec3::new(10.0, 0.0, 0.0);
    drop(current);
    propagate_transforms(&mut world);
    assert_affine(global(&world, child), spawned);
    let parent_now = transform(&world, parent);
    assert_affine(
        global(&world, parent),
        Affine3A::from_scale_rotation_translation(parent_now.scale, parent_now.rot, parent_now.pos),
    );
    let local_only =
        Affine3A::from_scale_rotation_translation(child_pose.scale, child_pose.rot, child_pose.pos);
    assert!(
        !glam::Mat4::from(spawned).abs_diff_eq(glam::Mat4::from(local_only), 1.0e-4),
        "spawn global should include the parent"
    );
}

#[test]
fn propagate_moves_a_dynamic_descendant_of_a_static_parent() {
    let mut world = world();
    let fixed = pose(Quat::IDENTITY, Vec3::new(5.0, 0.0, 0.0), Vec3::ONE);
    let parent = world.spawn((fixed, Static));
    let child = world.spawn((at(Vec3::new(2.0, 0.0, 0.0)),));
    let grand = world.spawn((at(Vec3::new(1.0, 0.0, 0.0)),));
    world.set_parent(child, Some(parent));
    world.set_parent(grand, Some(child));
    let static_global = global(&world, parent);
    {
        let mut current = world.ecs.get::<&mut Transform>(parent).expect("static");
        current.pos = Vec3::new(100.0, 0.0, 0.0);
    }
    propagate_transforms(&mut world);
    assert_affine(global(&world, parent), static_global);
    assert_affine(
        global(&world, child),
        Affine3A::from_translation(Vec3::new(7.0, 0.0, 0.0)),
    );
    assert_affine(
        global(&world, grand),
        Affine3A::from_translation(Vec3::new(8.0, 0.0, 0.0)),
    );
}

#[test]
fn five_children_propagate_allocates_nothing() {
    let mut world = world();
    let root = world.spawn((at(Vec3::ZERO),));
    let mut kids = [Entity::DANGLING; 5];
    for (index, child) in kids.iter_mut().enumerate() {
        let spawned = world.spawn((at(Vec3::new(index as f32 + 1.0, 0.0, 0.0)),));
        world.set_parent(spawned, Some(root));
        *child = spawned;
    }
    {
        let mut current = world.ecs.get::<&mut Transform>(root).expect("root");
        current.pos = Vec3::new(10.0, 0.0, 0.0);
    }
    propagate_transforms(&mut world);
    propagate_transforms(&mut world);
    for (index, child) in kids.iter().copied().enumerate() {
        assert_affine(
            global(&world, child),
            Affine3A::from_translation(Vec3::new(10.0 + index as f32 + 1.0, 0.0, 0.0)),
        );
    }
    assert_zero_alloc("five children", 0, 1, || propagate_transforms(&mut world));
    world.despawn_recursive(root);
    assert!(!world.ecs.contains(root));
    for child in kids {
        assert!(!world.ecs.contains(child));
    }
}

#[test]
fn flush_writes_a_static_spawn_global() {
    let mut world = world();
    let entity = world.ecs.reserve_entity();
    let pose = at(Vec3::new(3.0, 4.0, 0.0));
    world.commands().insert(entity, (pose, Static));
    assert!(world.ecs.get::<&GlobalTransform>(entity).is_err());
    world.flush();
    let expected = Affine3A::from_scale_rotation_translation(pose.scale, pose.rot, pose.pos);
    assert_affine(global(&world, entity), expected);
    propagate_transforms(&mut world);
    assert_affine(global(&world, entity), expected);
    assert_zero_alloc("static flush", 1, 1, || world.flush());
}

#[test]
fn flush_writes_a_static_child_after_its_parent() {
    let mut world = world();
    let parent = world.spawn(());
    let child = world.spawn(());
    let grand = world.spawn(());
    world
        .commands()
        .insert(grand, (at(Vec3::new(1.0, 0.0, 0.0)), Static));
    world
        .commands()
        .insert(child, (at(Vec3::new(1.0, 0.0, 0.0)), Static));
    world
        .commands()
        .insert(parent, (at(Vec3::new(10.0, 0.0, 0.0)), Static));
    world.set_parent(child, Some(parent));
    world.set_parent(grand, Some(child));
    world.flush();
    assert_affine(
        global(&world, parent),
        Affine3A::from_translation(Vec3::new(10.0, 0.0, 0.0)),
    );
    assert_affine(
        global(&world, child),
        Affine3A::from_translation(Vec3::new(11.0, 0.0, 0.0)),
    );
    assert_affine(
        global(&world, grand),
        Affine3A::from_translation(Vec3::new(12.0, 0.0, 0.0)),
    );
    world.flush();
    assert_affine(
        global(&world, grand),
        Affine3A::from_translation(Vec3::new(12.0, 0.0, 0.0)),
    );
}
