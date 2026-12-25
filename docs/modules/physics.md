# module: physics integration

Layer L2. Depends on: rapier3d, world, mem, glam. Status: APPROVED 2026-12-14 (see decisions.md). Signatures are sketches (no bodies).

R-040 ships `PhysicsWorld` for static colliders and sensors. Queries are `raycast`, `shape_cast`, `overlap_any`, `contacts`, and `sensors_at`. There is no `step()`. `parry` math in rapier3d 0.36.1 is glamx, so `convert.rs` copies components. A hole is `live: false`. `clear` removes each collider, so Rapier's generation keeps climbing and an id from before `clear` does not name the next collider. `contacts` skips sensors. `max_colliders` reserves the collider set, the meta vec, and the scratch, and a later insert still succeeds. Medians on 700 cuboids, Apple M1 Pro, bench profile: ray 0.102 µs, capsule cast 0.630 µs, overlap 0.062 µs, contacts 0.142 µs. Allocations per query stay with R-171. Desktop `modules/physics.md` matched before this paragraph. Desktop was not edited.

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
- **Allocation policy:** zero per query. Traversal stacks and hit lists live in `QueryScratch` (cleared, not freed). `QueryShape` is Copy and converted on the stack; `ColliderShape` with Vec data is build-time only. Output goes to caller buffers (`ContactBuf`, `SensorBuf`: ArrayVec). R-040 verifies that Rapier/parry's traversal itself is allocation-free with the counting allocator; if a version allocates (best-first traversal can), use the callback/stack-based variants or call parry's BVH directly (performance.md §11 item 1).
- **Data layout:** `tags` is a Vec indexed by collider index (one array read, no hashing); BVH is Rapier's. Collider budget 4,096 (cap 2,100 stress); a cuboid collider is analytic, no mesh data.
- **Budget share:** T4 = 0.25 ms per tick (3.0 % of 8.33 ms): ≤ 64 queries at ≤ 4 µs average. Per query on the range (~700 colliders, M1): ray ≤ 1 µs, capsule cast ≤ 5 µs, overlap ≤ 3 µs, contacts ≤ 8 µs (targets).
- **Measured by:** `QueryStats` → `Counter::QueriesPerTick` (overlay + tier-1 baseline), scope `physics.queries`, bench `queries`, alloc harness (`0 allocs per tick`).

## 0.4 notes (D22/D23)
- ArcWall = a chain of cuboid colliders (≤ 7.5° per segment); wall-run follow uses only rays and the existing sweep, so no new collider kind. Curved-wall per-tick follow costs ≤ 4 rays (movement.md §5.9): typical queries 24 → ≤ 28, cap 64 unchanged (performance.md §2.5).
- Sensors: `SensorBuf` stays `ArrayVec<_, 8>`; a pad overlap is a pure AABB test inside the existing sensor loop (T5 0.02 ms).

## Combat and AI (0.20, D37)
Combat hit detection uses no physics queries: analytic capsules in `combat`. Queries added by combat scenes: lock-on LOS 1 ray per frame tick (≤ 16 on toggle or switch), perception LOS 1 per frame tick (round-robin), projectiles ≤ 1 ray each per frame tick, NPC motor ≤ 4 per enemy step. Worst case ≈ 49 per tick, under the 64 cap.

**Allocation check split out (R-171).** The review-box spike saw a capsule `cast_shape` in rapier3d 0.36.1 allocate about 4 times per call (rays and overlaps 0), and moving 18 sensor capsules + `detect_collisions` allocate 16 times per call. R-171 measures and fixes this before more motor work lands; R-040 keeps the wrapper.

## Left out
Dynamic/kinematic bodies, joints, CCD, collision events, physics materials beyond `SurfaceTag`, the Rapier KCC.
