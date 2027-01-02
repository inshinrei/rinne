mod capsule;
mod convert;
mod keep;
mod queries;
mod query_help;
mod types;

#[cfg(test)]
mod alloc;
#[cfg(test)]
mod capsule_tests;
#[cfg(test)]
mod query_help_tests;
#[cfg(test)]
mod tests;

use std::mem::{size_of, take};

use glam::Affine3A;
use rapier3d::parry::query::DefaultQueryDispatcher;
use rapier3d::prelude::{
    BroadPhaseBvh, BroadPhasePairEvent, ColliderHandle, ColliderSet, IntegrationParameters,
    IslandManager, RigidBodySet, SoftBodySet,
};

use crate::mem::MemBudgets;

use types::{finite_quat, finite_vec};

pub use queries::Queries;
pub use types::{
    ColliderId, ColliderShape, Contact, ContactBuf, CoreBuf, QueryFilter, QueryScratch, QueryShape,
    QueryStats, RayHit, Sensor, SensorBuf, SensorKind, ShapeHit, SurfaceTag,
};

use query_help::tag_of;

pub(crate) use convert::convex_hull_ok;

const _: () = assert!(size_of::<RayHit>() <= 40);
const _: () = assert!(size_of::<Contact>() <= 32);
const _: () = assert!(size_of::<Meta>() == 36);

#[derive(Copy, Clone)]
pub(crate) struct Meta {
    pub(crate) tag: SurfaceTag,
    pub(crate) sensor: Option<SensorKind>,
    pub(crate) generation: u32,
    presence: u8,
}

impl Meta {
    const VACANT: u8 = 0;
    const PENDING: u8 = 1;
    const PLACED: u8 = 2;

    fn vacant() -> Self {
        Self {
            tag: SurfaceTag::default(),
            sensor: None,
            generation: 0,
            presence: Self::VACANT,
        }
    }

    pub(crate) fn live(self) -> bool {
        self.presence != Self::VACANT
    }

    fn placed(self) -> bool {
        self.presence == Self::PLACED
    }
}

pub struct PhysicsWorld {
    colliders: ColliderSet,
    bodies: RigidBodySet,
    islands: IslandManager,
    soft_bodies: SoftBodySet,
    broad_phase: BroadPhaseBvh,
    dispatcher: DefaultQueryDispatcher,
    meta: Vec<Meta>,
    scratch: QueryScratch,
    stats: QueryStats,
    events: Vec<BroadPhasePairEvent>,
}

impl PhysicsWorld {
    pub fn with_capacity(budgets: &MemBudgets) -> Self {
        let capacity = budgets.max_colliders as usize;
        Self {
            colliders: ColliderSet::with_capacity(capacity),
            bodies: RigidBodySet::new(),
            islands: IslandManager::new(),
            soft_bodies: SoftBodySet::new(),
            broad_phase: BroadPhaseBvh::new(),
            dispatcher: DefaultQueryDispatcher,
            meta: Vec::with_capacity(capacity),
            scratch: QueryScratch::with_capacity(capacity),
            stats: QueryStats::default(),
            events: Vec::new(),
        }
    }

    pub fn add_static(
        &mut self,
        shape: ColliderShape,
        pose: Affine3A,
        tag: SurfaceTag,
    ) -> ColliderId {
        let collider = convert::collider(shape, pose, false);
        let handle = self.colliders.insert(collider);
        self.remember(handle, tag, None)
    }

    pub fn add_sensor(&mut self, sensor: Sensor) -> ColliderId {
        let collider = convert::collider(sensor.shape, sensor.pose, true);
        let handle = self.colliders.insert(collider);
        self.remember(handle, SurfaceTag::default(), Some(sensor.kind))
    }

    pub fn remove(&mut self, id: ColliderId) {
        let Some(slot) = self.meta.get(id.index() as usize) else {
            return;
        };
        if !slot.live() || slot.generation != id.generation() {
            return;
        }
        let handle = ColliderHandle::from_raw_parts(id.index(), id.generation());
        self.colliders.remove(
            handle,
            &mut self.islands,
            &mut self.bodies,
            &mut self.soft_bodies,
            false,
        );
        self.meta[id.index() as usize] = Meta::vacant();
    }

    pub fn set_pose(&mut self, id: ColliderId, pose: Affine3A) {
        let Some(slot) = self.meta.get(id.index() as usize) else {
            return;
        };
        if !slot.live() || slot.generation != id.generation() {
            return;
        }
        let placed = slot.placed();
        let (_, rot, pos) = pose.to_scale_rotation_translation();
        if !finite_vec(pos) || !finite_quat(rot) {
            return;
        }
        let handle = ColliderHandle::from_raw_parts(id.index(), id.generation());
        let params = IntegrationParameters::default();
        let aabb = {
            let Some(collider) = self.colliders.get_mut(handle) else {
                return;
            };
            if convert::pose_is_baked(collider.shape()) {
                return;
            }
            collider.set_position(convert::pose_from(pos, rot));
            placed.then(|| collider.compute_broad_phase_aabb(&params, &self.bodies))
        };
        if let Some(aabb) = aabb {
            self.broad_phase.set_aabb(&params, handle, aabb);
        }
    }

    pub fn clear(&mut self) {
        let mut index = 0;
        while index < self.meta.len() {
            if self.meta[index].live() {
                let id = ColliderId::new(index as u32, self.meta[index].generation);
                self.remove(id);
            }
            index += 1;
        }
        self.update_queries();
        self.meta.clear();
        self.stats = QueryStats::default();
        self.events.clear();
        self.scratch.clear();
    }

    pub fn update_queries(&mut self) {
        self.events.clear();
        let modified = self.colliders.take_modified();
        let removed = self.colliders.take_removed();
        let params = IntegrationParameters::default();
        self.broad_phase.update(
            &params,
            &self.colliders,
            &self.bodies,
            &modified,
            &removed,
            &mut self.events,
        );
        for handle in modified.iter() {
            let index = handle.into_raw_parts().0 as usize;
            let Some(slot) = self.meta.get_mut(index) else {
                continue;
            };
            if slot.live() {
                slot.presence = Meta::PLACED;
            }
        }
    }

    pub fn queries(&mut self) -> Queries<'_> {
        Queries {
            colliders: &self.colliders,
            bodies: &self.bodies,
            broad_phase: &self.broad_phase,
            dispatcher: &self.dispatcher,
            meta: &self.meta,
            scratch: &mut self.scratch,
            stats: &mut self.stats,
        }
    }

    pub fn tag(&self, id: ColliderId) -> SurfaceTag {
        tag_of(&self.meta, id)
    }

    pub fn live_colliders(&self) -> usize {
        self.meta.iter().filter(|slot| slot.live()).count()
    }

    pub fn take_stats(&mut self) -> QueryStats {
        take(&mut self.stats)
    }

    fn remember(
        &mut self,
        handle: ColliderHandle,
        tag: SurfaceTag,
        sensor: Option<SensorKind>,
    ) -> ColliderId {
        let (index, generation) = handle.into_raw_parts();
        let slot = index as usize;
        if self.meta.len() <= slot {
            self.meta.resize(slot + 1, Meta::vacant());
        }
        self.meta[slot] = Meta {
            tag,
            sensor,
            generation,
            presence: Meta::PENDING,
        };
        ColliderId::new(index, generation)
    }
}
