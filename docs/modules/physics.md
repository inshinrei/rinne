# module: physics integration

Layer L2. Depends on: rapier3d, world, mem, glam. Status: APPROVED 2026-12-14 (see decisions.md). Signatures are sketches (no bodies).

R-040 ships `PhysicsWorld` for static colliders and sensors. Queries are `raycast`, `shape_cast`, `overlap_any`, `contacts`, and `sensors_at`. There is no `step()`. `parry` math in rapier3d 0.36.1 is glamx, so `convert.rs` copies components. A hole is `live: false`. `clear` removes each collider, so Rapier's generation keeps climbing and an id from before `clear` does not name the next collider. `contacts` skips sensors. `max_colliders` reserves the collider set, the meta vec, and the scratch, and a later insert still succeeds. Medians on 700 cuboids, Apple M1 Pro, bench profile: ray 0.102 µs, capsule cast 0.630 µs, overlap 0.062 µs, contacts 0.142 µs. R-171 measured those queries at 0 allocations. Desktop `modules/physics.md` matched before this paragraph. Desktop was not edited.

R-045 queries a capsule as its core segment plus radius. `contacts` and `contacts_and_core` call Parry `closest_points` on that segment with prediction `radius + prediction`. Depth is `radius - distance`. The normal is the direction from the shape point to the segment point. A non-finite distance, or a distance at most 1e-6, is core-inside. A segment that intersects the collider is core-inside: it is listed in `CoreBuf` and is not returned as a `Contact`. That path does not run EPA. Sphere and cuboid queries still use Parry `contact`. `capsule_contacts_allocate_nothing` records 0 warm allocations for a capsule sunk 0.05 m in the floor and 0.30 m into a cuboid, a hull, and a trimesh. `shallow_capsule_contacts_match_parry` keeps normal and depth within 1e-4 of Parry `contact` on shallow floor and hull cases, and of Parry segment `contact` on trimesh face, edge, vertex, and back-face cases.

R-171 ships `PhysicsWorld::set_pose`. It writes translation and rotation for a cuboid, capsule, or sphere. Scale in the affine is ignored, and the shape is not rebuilt. `ConvexHull` and `TriMesh` return without writing, because `convert::collider` bakes the insert pose into the vertices. A stale id, or a non-finite translation or rotation, returns without writing. The live and generation checks match `remove`. A removed handle already misses in Rapier's `get_mut`, so the tests do not isolate those two lines. After `update_queries` has placed the leaf, `set_pose` calls `BroadPhaseBvh::set_aabb`, and a later query sees the new pose without another `update_queries`. Before that first update, `set_pose` stores the pose and does not insert a leaf. The caller still calls `update_queries` to drain `pending_set_aabb`. On 700 cuboids and 18 sensor capsules, raycast, capsule `shape_cast`, sphere `shape_cast`, `overlap_any`, `contacts`, and `sensors_at` allocate nothing across 10,000 calls after one warm-up. The cold first ray and the cold first capsule cast were also 0. The 2026-12-16 review-box spike of about 4 allocations per capsule `cast_shape` does not reproduce on rapier3d 0.36.1 through this wrapper. Eighteen sensor moves plus `update_queries` allocate nothing after 8 warm-up calls. `remove` still allocates 32 bytes, because `ColliderSet::take_removed` drops Rapier's buffer. Desktop `modules/physics.md` was older by the R-040 paragraph and was not copied. Desktop was not edited.

## Types
~~~rust
pub struct PhysicsWorld { colliders: ColliderSet, bodies: RigidBodySet /* empty in the milestone */, query: QueryPipeline,
                          tags: Vec<SurfaceTag> /* indexed by collider index, not a HashMap */,
                          scratch: QueryScratch, stats: QueryStats }
#[derive(Copy, Clone, Eq, PartialEq, Hash)] pub struct ColliderId(ColliderHandle);
#[derive(Copy, Clone, Default)] pub struct SurfaceTag { pub narrow: bool, pub no_wallrun: bool, pub no_ledge: bool, pub climbable: bool }

/// Build-time shape: owns its data; used by add_static / add_sensor only.
pub enum ColliderShape { Cuboid { half: Vec3 }, Capsule { radius: f32, half_height: f32 }, Sphere { r: f32 },
                         ConvexHull(Vec<Vec3>), TriMesh { verts: Vec<Vec3>, idx: Vec<[u32;3]> } }
/// Query-time shape: Copy, no heap. Converted to a parry shape on the stack.
#[derive(Copy, Clone)] pub enum QueryShape { Cuboid { half: Vec3 }, Capsule { radius: f32, half_height: f32 }, Sphere { r: f32 } }

pub struct Sensor { pub kind: SensorKind, pub shape: ColliderShape, pub pose: Affine3A }
#[derive(Copy, Clone)] pub enum SensorKind { Ladder { face_normal: Vec3, top_y: f32 }, Zone(u16), KillVolume,
                       BoostPad { dir: Vec3, boost: f32, lift: f32 },     // 0.4: pad volume; the character reads it from SensorBuf, no query
                       Rail { id: u16 } /* STRETCH: index into the level's RailDef table */ }

/// Reusable traversal stacks / hit buffers owned by PhysicsWorld (one per thread later). Cleared per query, capacity kept.
pub struct QueryScratch { /* opaque */ }
#[derive(Default)] pub struct QueryStats { pub total: u32, pub rays: u32, pub shape_casts: u32, pub overlaps: u32, pub contacts: u32 }   // reset per tick

impl PhysicsWorld {
    pub fn with_capacity(b: &MemBudgets) -> Self;
    pub fn add_static(&mut self, shape: ColliderShape, pose: Affine3A, tag: SurfaceTag) -> ColliderId;
    pub fn add_sensor(&mut self, s: Sensor) -> ColliderId;
    pub fn remove(&mut self, id: ColliderId);
    pub fn set_pose(&mut self, id: ColliderId, pose: Affine3A);
    pub fn clear(&mut self);
    pub fn update_queries(&mut self);                                   // after level (re)load
    pub fn queries(&mut self) -> Queries<'_>;                           // one per tick; splits the borrow into read-only world + scratch + stats
    pub fn tag(&self, id: ColliderId) -> SurfaceTag;
    pub fn take_stats(&mut self) -> QueryStats;                         // read and reset (feeds Counter::QueriesPerTick)
}

/// What every move calls. Holds &world and &mut scratch, so queries need no allocation and no RefCell.
pub struct Queries<'a> { /* &'a ColliderSet, &'a QueryPipeline, &'a [SurfaceTag], &'a mut QueryScratch, &'a mut QueryStats */ }
impl Queries<'_> {
    pub fn raycast(&mut self, origin: Vec3, dir: Vec3, max: f32, f: QueryFilter) -> Option<RayHit>;
    pub fn shape_cast(&mut self, shape: QueryShape, from: Vec3, rot: Quat, dir: Vec3, max: f32, f: QueryFilter) -> Option<ShapeHit>;
    pub fn overlap_any(&mut self, shape: QueryShape, at: Vec3, rot: Quat, f: QueryFilter) -> bool;
    pub fn contacts(&mut self, shape: QueryShape, at: Vec3, rot: Quat, prediction: f32, out: &mut ContactBuf);   // depenetration
    pub fn sensors_at(&mut self, shape: QueryShape, at: Vec3, out: &mut SensorBuf);
    pub fn tag(&self, id: ColliderId) -> SurfaceTag;
}
pub type ContactBuf = ArrayVec<Contact, 16>;
pub type SensorBuf = ArrayVec<(ColliderId, SensorKind), 8>;
pub struct RayHit { pub point: Vec3, pub normal: Vec3, pub toi: f32, pub collider: ColliderId }
pub struct ShapeHit { pub toi: f32, pub point: Vec3, pub normal: Vec3, pub collider: ColliderId, pub started_penetrating: bool }
pub struct Contact { pub normal: Vec3, pub depth: f32, pub collider: ColliderId }
pub struct QueryFilter { pub exclude_sensors: bool, pub only_tags: Option<SurfaceTag> }
~~~

## Responsibilities / invariants
- Only module that imports rapier3d. Use rapier3d's re-exported `parry` and `na` modules; no direct dependency on `parry3d` or `nalgebra`. Conversions in one `convert.rs` (glam ↔ `na` on the stack, no allocation).
- Milestone: static colliders + sensors only, no `step()` needed. `step()` arrives with dynamic props (out of scope).
- Callers (Motor, Detect, camera) record each query to `DebugDraw` when the "queries" overlay is on (hit = red, miss = green); this module only counts them (`QueryStats`).
- Queries are read-only over the world: results depend on (world, arguments) only, never on scratch contents.

## Performance & memory
- **Hot path:** ray / shape cast / overlap / contacts, called ≤ 24 times per tick typically, cap 64, hard limit 128 (debug assert). Capsule casts dominate (collide-and-slide ≤ 4, ground probe 1, step-up 3).
- **Allocation policy:** zero per query. Traversal stacks and hit lists live in `QueryScratch` (cleared, not freed). `QueryShape` is Copy and converted on the stack; `ColliderShape` with Vec data is build-time only. Output goes to caller buffers (`ContactBuf`, `SensorBuf`: ArrayVec). R-171 measured 0 allocations per query on rapier3d 0.36.1 with the counting allocator (performance.md §11 item 1). A later version that allocates would use the callback or stack variants, or call parry's BVH directly.
- **Data layout:** `tags` is a Vec indexed by collider index (one array read, no hashing); BVH is Rapier's. Collider budget 4,096 (cap 2,100 stress); a cuboid collider is analytic, no mesh data.
- **Budget share:** T4 = 0.25 ms per tick (3.0 % of 8.33 ms): ≤ 64 queries at ≤ 4 µs average. Per query on the range (~700 colliders, M1): ray ≤ 1 µs, capsule cast ≤ 5 µs, overlap ≤ 3 µs, contacts ≤ 8 µs (targets).
- **Measured by:** `QueryStats` → `Counter::QueriesPerTick` (overlay + tier-1 baseline), scope `physics.queries`, bench `queries`, alloc harness (`0 allocs per tick`).

## 0.4 notes (D22/D23)
- ArcWall = a chain of cuboid colliders (≤ 7.5° per segment); wall-run follow uses only rays and the existing sweep, so no new collider kind. Curved-wall per-tick follow costs ≤ 4 rays (movement.md §5.9): typical queries 24 → ≤ 28, cap 64 unchanged (performance.md §2.5).
- Sensors: `SensorBuf` stays `ArrayVec<_, 8>`; a pad overlap is a pure AABB test inside the existing sensor loop (T5 0.02 ms).

## Combat and AI (0.20, D37)
Combat hit detection uses no physics queries: analytic capsules in `combat`. Queries added by combat scenes: lock-on LOS 1 ray per frame tick (≤ 16 on toggle or switch), perception LOS 1 per frame tick (round-robin), projectiles ≤ 1 ray each per frame tick, NPC motor ≤ 4 per enemy step. Worst case ≈ 49 per tick, under the 64 cap.

**Allocation check (R-171).** The review-box spike saw a capsule `cast_shape` in rapier3d 0.36.1 allocate about 4 times per call (rays and overlaps 0), and moving 18 sensor capsules plus `detect_collisions` allocate 16 times per call. R-171 measured 0 on this wrapper and added `set_pose`. Counts are in performance.md §11 item 1.

## Left out
Dynamic/kinematic bodies, joints, CCD, collision events, physics materials beyond `SurfaceTag`, the Rapier KCC.
