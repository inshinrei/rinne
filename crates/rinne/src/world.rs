use std::mem::size_of;

use glam::{Affine3A, Quat, Vec3};
use hecs::{PreparedQuery, Without};
use smallvec::SmallVec;

use crate::mem::MemBudgets;

pub use hecs::{Entity, Query};

const _: () = assert!(size_of::<Transform>() == 48);
const _: () = assert!(size_of::<PrevTransform>() == 48);
const _: () = assert!(size_of::<GlobalTransform>() == 64);
const _: () = assert!(size_of::<Visible>() == 1);

// The lifetimes are only the query's type. `query_mut` borrows the world for the call.
type PrevQuery =
    PreparedQuery<Without<(&'static Transform, &'static mut PrevTransform), &'static Static>>;
type DynamicQuery =
    PreparedQuery<Without<(Entity, &'static Transform, Option<&'static Parent>), &'static Static>>;

#[derive(Copy, Clone, Debug, PartialEq)]
pub struct Transform {
    pub rot: Quat,
    pub pos: Vec3,
    pub scale: Vec3,
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub struct PrevTransform(pub Transform);

#[derive(Copy, Clone, Debug, PartialEq)]
pub struct GlobalTransform(pub Affine3A);

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct Parent(pub Entity);

#[derive(Clone, Debug)]
pub struct Children(pub SmallVec<[Entity; 4]>);

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct Visible(pub bool);

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct Static;

pub struct World {
    pub ecs: hecs::World,
    cmd: hecs::CommandBuffer,
    walk: Vec<Entity>,
    prev: PrevQuery,
    dynamic: DynamicQuery,
}

impl World {
    pub fn with_capacity(budgets: &MemBudgets) -> Self {
        let mut ecs = hecs::World::new();
        let count = budgets.max_entities;
        // `reserve` pre-sizes entity metadata and archetype columns. `reserve_entities` only hands out ids.
        ecs.reserve::<(Transform, GlobalTransform, Static)>(count);
        ecs.reserve::<(Transform, PrevTransform, GlobalTransform)>(count);
        Self {
            ecs,
            cmd: hecs::CommandBuffer::new(),
            walk: Vec::with_capacity(count as usize),
            prev: PreparedQuery::new(),
            dynamic: PreparedQuery::new(),
        }
    }

    pub fn reserve<B: hecs::Bundle + 'static>(&mut self, additional: u32) {
        self.ecs.reserve::<B>(additional);
    }

    pub fn spawn(&mut self, bundle: impl hecs::DynamicBundle) -> Entity {
        let entity = self.ecs.spawn(bundle);
        if self.ecs.satisfies::<&Static>(entity) && self.ecs.satisfies::<&Transform>(entity) {
            write_static_global(&mut self.ecs, entity);
        }
        entity
    }

    pub fn despawn_recursive(&mut self, entity: Entity) {
        if !self.ecs.contains(entity) {
            return;
        }
        self.walk.clear();
        self.walk.push(entity);
        let mut cursor = 0;
        while cursor < self.walk.len() {
            let id = self.walk[cursor];
            cursor += 1;
            let mut kids = SmallVec::<[Entity; 4]>::new();
            if let Ok(children) = self.ecs.get::<&Children>(id) {
                kids.extend_from_slice(&children.0);
            }
            self.walk.extend_from_slice(&kids);
        }
        unlink(&mut self.ecs, entity);
        for id in self.walk.iter().copied() {
            let _ = self.ecs.despawn(id);
        }
        self.walk.clear();
    }

    /// Panics when `parent` is `child` or an ancestor of `child`.
    pub fn set_parent(&mut self, child: Entity, parent: Option<Entity>) {
        if !self.ecs.contains(child) {
            return;
        }
        if let Some(parent) = parent
            && !self.ecs.contains(parent)
        {
            return;
        }
        if let Some(parent) = parent
            && cycles(&self.ecs, child, parent)
        {
            panic!("set_parent would cycle");
        }
        unlink(&mut self.ecs, child);
        if let Some(parent) = parent {
            let _ = self.ecs.insert_one(child, Parent(parent));
            if let Ok(mut children) = self.ecs.get::<&mut Children>(parent) {
                children.0.push(child);
            } else {
                let mut kids = SmallVec::<[Entity; 4]>::new();
                kids.push(child);
                let _ = self.ecs.insert_one(parent, Children(kids));
            }
        }
        if self.ecs.satisfies::<&Static>(child) {
            write_static_global(&mut self.ecs, child);
        }
    }

    pub fn commands(&mut self) -> &mut hecs::CommandBuffer {
        &mut self.cmd
    }

    pub fn flush(&mut self) {
        self.cmd.run_on(&mut self.ecs);
    }
}

pub fn store_prev(world: &mut World) {
    let World { ecs, prev, .. } = world;
    for (current, previous) in prev.query_mut(ecs) {
        previous.0 = *current;
    }
}

pub fn propagate_transforms(world: &mut World) {
    world.walk.clear();
    let World {
        ecs, walk, dynamic, ..
    } = world;
    for (entity, _, parent) in dynamic.query_mut(ecs) {
        if parent.is_none() {
            walk.push(entity);
        }
    }
    let roots = walk.len();
    for entity in walk.iter().take(roots).copied() {
        let Some(transform) = copy_transform(ecs, entity) else {
            continue;
        };
        write_global(ecs, entity, affine_of(&transform));
    }
    for (entity, _, parent) in dynamic.query_mut(ecs) {
        if parent.is_some() {
            walk.push(entity);
        }
    }
    let mut keep = roots;
    let mut index = roots;
    while index < walk.len() {
        let entity = walk[index];
        let under_static = ecs
            .get::<&Parent>(entity)
            .ok()
            .is_some_and(|parent| !ecs.contains(parent.0) || ecs.satisfies::<&Static>(parent.0));
        if under_static {
            walk.swap(keep, index);
            keep += 1;
        }
        index += 1;
    }
    walk.truncate(keep);
    for entity in walk.iter().skip(roots).copied() {
        let Some(transform) = copy_transform(ecs, entity) else {
            continue;
        };
        let local = affine_of(&transform);
        let global = match ecs.get::<&Parent>(entity).map(|parent| parent.0) {
            Ok(parent) => match ecs.get::<&GlobalTransform>(parent).map(|value| value.0) {
                Ok(parent_global) => parent_global * local,
                Err(_) => local,
            },
            Err(_) => local,
        };
        write_global(ecs, entity, global);
    }
    let mut cursor = 0;
    while cursor < walk.len() {
        let entity = walk[cursor];
        cursor += 1;
        let Ok(parent_global) = ecs.get::<&GlobalTransform>(entity).map(|global| global.0) else {
            continue;
        };
        let mut kids = SmallVec::<[Entity; 4]>::new();
        if let Ok(children) = ecs.get::<&Children>(entity) {
            kids.extend_from_slice(&children.0);
        }
        for child in kids {
            if ecs.satisfies::<&Static>(child) {
                walk.push(child);
                continue;
            }
            if ecs
                .get::<&Parent>(child)
                .is_ok_and(|parent| ecs.satisfies::<&Static>(parent.0) || !ecs.contains(parent.0))
            {
                continue;
            }
            let Some(transform) = copy_transform(ecs, child) else {
                continue;
            };
            write_global(ecs, child, parent_global * affine_of(&transform));
            walk.push(child);
        }
    }
}

pub fn interpolated(prev: &Transform, current: &Transform, alpha: f32) -> Transform {
    let alpha = alpha.clamp(0.0, 1.0);
    Transform {
        rot: prev.rot.slerp(current.rot, alpha),
        pos: prev.pos.lerp(current.pos, alpha),
        scale: prev.scale.lerp(current.scale, alpha),
    }
}

fn affine_of(transform: &Transform) -> Affine3A {
    Affine3A::from_scale_rotation_translation(transform.scale, transform.rot, transform.pos)
}

fn copy_transform(ecs: &hecs::World, entity: Entity) -> Option<Transform> {
    ecs.get::<&Transform>(entity)
        .ok()
        .map(|transform| *transform)
}

fn write_global(ecs: &mut hecs::World, entity: Entity, affine: Affine3A) {
    if let Ok(mut global) = ecs.get::<&mut GlobalTransform>(entity) {
        global.0 = affine;
        return;
    }
    let _ = ecs.insert_one(entity, GlobalTransform(affine));
}

fn write_static_global(ecs: &mut hecs::World, entity: Entity) {
    let Some(transform) = copy_transform(ecs, entity) else {
        return;
    };
    let local = affine_of(&transform);
    let global = match ecs.get::<&Parent>(entity).map(|parent| parent.0) {
        Ok(parent) => match ecs.get::<&GlobalTransform>(parent).map(|value| value.0) {
            Ok(parent_global) => parent_global * local,
            Err(_) => local,
        },
        Err(_) => local,
    };
    write_global(ecs, entity, global);
}

fn unlink(ecs: &mut hecs::World, child: Entity) {
    let Ok(parent) = ecs.get::<&Parent>(child).map(|parent| parent.0) else {
        return;
    };
    let _ = ecs.remove_one::<Parent>(child);
    if let Ok(mut children) = ecs.get::<&mut Children>(parent)
        && let Some(index) = children.0.iter().position(|id| *id == child)
    {
        children.0.swap_remove(index);
    }
}

fn cycles(ecs: &hecs::World, child: Entity, parent: Entity) -> bool {
    let mut at = parent;
    let mut steps = 0u32;
    let cap = ecs.len().saturating_add(1);
    loop {
        if at == child {
            return true;
        }
        let Ok(next) = ecs.get::<&Parent>(at).map(|link| link.0) else {
            return false;
        };
        at = next;
        steps += 1;
        if steps > cap {
            return true;
        }
    }
}

#[cfg(test)]
mod tests {
    use glam::{Affine3A, Quat, Vec3};

    use super::{
        Children, Entity, GlobalTransform, Parent, PrevTransform, Static, Transform, World,
        propagate_transforms, store_prev,
    };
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
            Affine3A::from_scale_rotation_translation(
                parent_now.scale,
                parent_now.rot,
                parent_now.pos,
            ),
        );
        let local_only = Affine3A::from_scale_rotation_translation(
            child_pose.scale,
            child_pose.rot,
            child_pose.pos,
        );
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
}
