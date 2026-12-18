use std::mem::size_of;

use glam::{Affine3A, Quat, Vec3};
use hecs::{PreparedQuery, With, Without};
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
type StaticSpawnQuery = PreparedQuery<
    Without<With<(Entity, &'static Transform), &'static Static>, &'static GlobalTransform>,
>;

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
    static_spawn: StaticSpawnQuery,
}

impl World {
    pub fn with_capacity(budgets: &MemBudgets) -> Self {
        let mut ecs = hecs::World::new();
        let count = budgets.max_entities;
        ecs.reserve::<(Transform, GlobalTransform, Static)>(count);
        ecs.reserve::<(Transform, PrevTransform, GlobalTransform)>(count);
        Self {
            ecs,
            cmd: hecs::CommandBuffer::new(),
            walk: Vec::with_capacity(count as usize),
            prev: PreparedQuery::new(),
            dynamic: PreparedQuery::new(),
            static_spawn: PreparedQuery::new(),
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
            let count = child_len(&self.ecs, id);
            for index in 0..count {
                self.walk.push(nth_child(&self.ecs, id, index));
            }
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

    /// `set_parent` is the only writer of `Parent` and `Children`.
    pub fn commands(&mut self) -> &mut hecs::CommandBuffer {
        &mut self.cmd
    }

    /// Applies the command buffer, then writes a spawn global for each new `Static`, parents first.
    pub fn flush(&mut self) {
        self.cmd.run_on(&mut self.ecs);
        self.walk.clear();
        let World {
            ecs,
            walk,
            static_spawn,
            ..
        } = self;
        for (entity, _) in static_spawn.query(ecs).iter() {
            walk.push(entity);
        }
        walk.sort_unstable_by(|&left, &right| {
            static_depth(ecs, left).cmp(&static_depth(ecs, right))
        });
        for entity in walk.iter().copied() {
            write_static_global(ecs, entity);
        }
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
        let count = child_len(ecs, entity);
        for index in 0..count {
            let child = nth_child(ecs, entity, index);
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

fn static_depth(ecs: &hecs::World, mut entity: Entity) -> u32 {
    let mut depth = 0u32;
    let cap = ecs.len().saturating_add(1);
    while depth < cap {
        let Ok(parent) = ecs.get::<&Parent>(entity).map(|parent| parent.0) else {
            return depth;
        };
        entity = parent;
        depth += 1;
    }
    depth
}

fn child_len(ecs: &hecs::World, entity: Entity) -> usize {
    ecs.get::<&Children>(entity)
        .map(|children| children.0.len())
        .unwrap_or(0)
}

fn nth_child(ecs: &hecs::World, entity: Entity, index: usize) -> Entity {
    ecs.get::<&Children>(entity).expect("children").0[index]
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
mod tests;
