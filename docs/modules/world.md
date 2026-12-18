# module: world (ECS, hierarchy, transforms)

Layer L1. Depends on: hecs, glam. Status: APPROVED 2026-12-14 (see decisions.md). Signatures are sketches (no bodies).


## Types
```rust
pub use hecs::{Entity, Query};

pub struct World { pub ecs: hecs::World, pub res: Resources, cmd: hecs::CommandBuffer }
impl World {
    pub fn with_capacity(b: &MemBudgets) -> Self;                 // reserves entity ids and the archetypes the game uses (hecs::World::reserve)
    pub fn spawn(&mut self, b: impl hecs::DynamicBundle) -> Entity;
    pub fn despawn_recursive(&mut self, e: Entity);
    pub fn set_parent(&mut self, child: Entity, parent: Option<Entity>);
    pub fn commands(&mut self) -> &mut hecs::CommandBuffer;   // deferred; flushed end of tick/frame
    pub fn flush(&mut self);
}
pub struct Resources { /* TypeId -> Box<dyn Any>: cold path only (hash + downcast per access); hot systems use Ctx fields */ }
impl Resources { pub fn insert<R: 'static>(&mut self, r: R); pub fn get<R: 'static>(&self) -> Option<&R>; pub fn get_mut<R: 'static>(&mut self) -> Option<&mut R>; }

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Transform { pub rot: Quat, pub pos: Vec3, pub scale: Vec3 }       // local; 48 B (Quat align 16, rot first to keep padding at the tail); asserted
pub struct PrevTransform(pub Transform);                                      // sim entities only
pub struct GlobalTransform(pub Affine3A);                                     // derived; never written by gameplay
pub struct Parent(pub Entity);
pub struct Children(pub SmallVec<[Entity; 4]>);
pub struct Name(pub NameId);                  // cold: interned id (dev builds); components never hold a String
pub struct Visible(pub bool);
pub struct Static;                           // marker (ZST): no PrevTransform; skipped by store_prev and propagate_transforms; GlobalTransform written once at spawn

pub fn store_prev(world: &mut World);               // query (Transform, &mut PrevTransform), Without<Static>; PreparedQuery kept in system state
pub fn propagate_transforms(world: &mut World);      // roots first, then children
pub fn interpolated(prev: &Transform, cur: &Transform, alpha: f32) -> Transform;
```

## Responsibilities / invariants
- One owner per state: `Transform` written by sim (character, level), `GlobalTransform` only by `propagate_transforms`.
- Hierarchy: `Parent` is the source of truth; `Children` maintained by `set_parent` only.
- Sim entities with `PrevTransform` are interpolated at extract; others render at `GlobalTransform`.

## Combat components (0.20, D37)
`TargetLock { target, point, los_lost_frames }` and `Targetable { chest, priority }` live here so camera (L2) and combat (L3) both see them. `Combatant`, `Hitstop`, `Brain` are components owned by `combat`, `character` and `ai`.

## Left out
Change detection, events in ECS (events are typed Vecs in owners), parallel queries, reflection, serialization of arbitrary components (only level entries are serialized).

## Performance & memory
- **Hot path:** store_prev (per tick), propagate_transforms (per frame), the extract query (per frame, see render.md). Only dynamic entities (character, camera, later props) are touched by the first two; the 2,000-box stress field is Static and costs nothing per frame here.
- **Allocation policy:** zero in steady state. World::with_capacity pre-reserves entities and archetypes. Structural changes during a tick or while iterating go through world.commands() (hecs CommandBuffer, reused) and flush at end of tick/frame. No per-frame add/remove of components: toggle fields instead. Resources is a cold-path convenience; if nothing uses it by R-021, delete it (it is in no hot path, and Ctx already holds typed engine state).
- **Data layout:** Transform 48 B, PrevTransform 48 B, GlobalTransform 64 B, MeshRenderer 20 B, Visible 1 B (all size-asserted). hecs stores one array per component per archetype, so extract iterates contiguous Transform/GlobalTransform/MeshRenderer columns. Children is SmallVec<[Entity; 4]>: spills only for glTF nodes with more than 4 children (load time).
- **Budget share:** F2 propagate part <= 0.03 ms per frame; T2 store_prev <= 0.01 ms per tick (1 dynamic entity). Entities: cap 4,096, hard 16,384.
- **Measured by:** size asserts; scope frame.update; harness test: spawn 2,000 Static boxes, run 1,000 ticks and 600 frames, assert 0 allocations and that propagate time does not depend on box count.
