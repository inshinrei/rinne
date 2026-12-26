# module: level (greybox format + loader)

Layer L4. Depends on: world, physics, render (primitives), assets, config. Status: APPROVED 2026-12-14 (see decisions.md); **0.4: curved wall, boost pad, accent kinds, AO mask at load, optional fog/sky (D23); rail entry is STRETCH.** Signatures below the shipped note are still sketches.

R-041 ships `load_level` and `reload_level`. They take the RON text, a `World`, a `PhysicsWorld`, a `GreyboxCache`, and a `GreyboxHost`. The `load_level(ctx, desc)` sketch below is not the shipped signature. RON fields are `[f32; 3]` and `[f32; 4]`. Materials are a `BTreeMap`. A version other than 1 is `LevelErrorKind::Version`. An unknown field is `Parse`. Box, Ramp, Stairs, Cylinder, Group, and Repeat become static entities and colliders. One cuboid mesh, one wedge, and one cylinder are shared. Stair meshes are dropped on unload. Fog and zones are stored and add no solid. A failed reload leaves the old root and its colliders. `unload_level` is public and removes that level's entities and colliders. Planning counts entities and colliders already in the world, charges an empty `Repeat` once per copy, and charges stair steps against the entity budget before any mesh is built. A reload subtracts the outgoing level first. A flat, non-finite, or out-of-range hull is a `Range` error during planning. A smooth stair collider is the bounds wedge rotated 180 degrees about Y, so the slope rises toward +Z. The mesh transform is not rotated. Reload drops materials the new plan does not name. A `GreyboxCache` serves one level. The plan buffer stays on the cache. A release load of 2000 repeated boxes measured min 1.459 ms, median 1.467 ms, and max 1.638 ms, under the 100 ms gate. The limiter is entity spawn and `set_parent`, then one `update_queries`. Retained CPU bytes after upload are 0, so they stay under 25% of the loaded size. Desktop `modules/level.md` matched before this paragraph. Desktop was not edited.

## Types
```rust
#[derive(Serialize, Deserialize)] pub struct LevelDesc { pub version: u32, pub name: String, pub spawn: Spawn, pub sun: SunDesc, #[serde(default)] pub fog: Option<FogDesc>,
    pub materials: HashMap<String, MaterialDesc>, pub entries: Vec<Entry>, pub zones: Vec<ZoneDesc> }
pub struct Spawn { pub pos: Vec3, pub yaw_deg: f32 }
#[derive(Serialize, Deserialize)] pub enum Entry {
    Box    { at: Vec3, size: Vec3, rot_deg: Vec3, mat: String, tag: SurfaceTag },
    Ramp   { at: Vec3, size: Vec3, yaw_deg: f32, mat: String },                 // wedge; slope = atan(size.y/size.z)
    Stairs { at: Vec3, steps: u32, step_h: f32, step_d: f32, width: f32, yaw_deg: f32, mat: String, smooth_collider: bool },
    Cylinder { at: Vec3, r: f32, h: f32, mat: String, tag: SurfaceTag },
    Beam   { from: Vec3, to: Vec3, width: f32, height: f32 },                   // tag narrow
    // 0.4 (D23). Any entry may carry `accent: Option<AccentKind>` (default: derived from role, below).
    ArcWall { center: Vec3, radius: f32, from_deg: f32, to_deg: f32, height: f32, thickness: f32, mat: String, tag: SurfaceTag },   // concave or convex (radius sign); collider = chain of box segments, one per ≤ 7.5°, wall run follows it per tick
    Pad    { at: Vec3, size: Vec3, yaw_deg: f32, boost: f32 /*m/s added along the facing*/, lift: f32 /*m/s up*/ },               // sensor volume + neon pad mesh; fires BoostPad
    Rail   { path: RailPath, kind: RailKind, /* STRETCH (movement.md §5.17) */ },                                                 // visual + sensor; compiled to a RailDef
    Ladder { at: Vec3, height: f32, width: f32, yaw_deg: f32 },                 // visual rails + sensor + backing wall
    Gltf   { path: String, at: Vec3, rot_deg: Vec3, scale: f32, collider: GltfCollider },
    Group  { name: String, offset: Vec3, entries: Vec<Entry> },
    Repeat { count: u32, step: Vec3, entry: Box<Entry> },                       // graded heights, gap series
}
pub struct FogDesc { pub density: f32, pub start: f32 }   // colour = sky; absent = no fog
pub struct ZoneDesc { pub id: u16, pub name: String, pub bounds: Aabb, pub teleport: Spawn, pub label_at: Vec3 }
pub struct LevelHandle { pub root: Entity, pub colliders: Vec<ColliderId> }
pub fn load_level(ctx: &mut Ctx, desc: &LevelDesc) -> Result<LevelHandle, LevelError>;
pub fn unload_level(ctx: &mut Ctx, h: LevelHandle);
pub fn reload_level(ctx: &mut Ctx, h: &mut LevelHandle, desc: &LevelDesc) -> Result<(), LevelError>;   // keeps player pos
```
## Invariants
- One description → render mesh **and** collider from the same numbers (no drift). ArcWall: the mesh and the collider chain use the same segment table (radius, 7.5° step).
- Accent by role (R-136): wall-run face (marked `accent: Some(WallRun)`, or any ArcWall) → `WallRun`; `Pad` → `BoostPad`; `Beam` → `Beam`; `Ladder` → `Ladder`; ledge-height box tops (marked `ledge: true`) → `Ledge`; kill volumes → `Hazard`; `Rail` → `Rail`. Neutral geometry stays grey.
- `load_level` computes the 6-bit crease `ao_mask` per static box (render.md) and the contact decals for boxes > 1 m tall; stress levels set `ao: false`.
- Reload = unload + load; on parse error keep the old level and show the error in the UI.
- Validation: overlapping spawn, zero sizes, unknown materials → `LevelError` with entry path (`entries[12].Group.entries[3]`).
## Conventions (positions and yaw)
- `Box.at`, `Cylinder.at` and `Pad.at` are the **centre** of the primitive (the shared unit mesh is centred on its origin; colliders are `Cuboid { half }`). `size` is the full extents (x, y, z), not half-extents. Level `spawn.pos` and enemy `Spawn.at` are the feet position on the floor.
- `yaw_deg` rotates about +Y: **0 faces −Z**, positive yaw turns toward −X, so facing = (−sin yaw, 0, −cos yaw). 90 = −X, 180 = +Z, 270 = +X. Same for `Spawn.yaw_deg` and the level `spawn`.
- `ledge: true` on a box marks a ledge-height top for the `Ledge` accent (an accent flag, not a `SurfaceTag` field).
- Wall run: a wall face is runnable by default; `SurfaceTag.no_wallrun: true` forbids it (there is no `WallRun` surface tag). The blue accent is visual only and is set with `accent: Some(WallRun)`.

## Combat entries (0.20, D37, R-169/R-168)
`Perch { at: Vec3, normal: Vec3, radius: f32 }` (karasu perch points, accent kind Perch; its colour is Art's, N-E22) · `Spawn { archetype: String, at: Vec3, yaw_deg: f32, group: u8 }` (every spawn is active at level load; `group` = alert group: an enemy that sees the player alerts the spawns with the same `group`, combat.md §6.3) · `Arena { bounds: Aabb, nav_cell: f32 }` (one `NavGrid` per arena). Cold path only.

## Left out
Streaming, prefabs beyond Group/Repeat, CSG, editor gizmos.

## Performance & memory
- **Hot path:** none per tick or frame (static data). load_level / reload_level are cold but bounded: S7 needs the reload under 1 s; target load of 2,000 boxes <= 100 ms.
- **Allocation policy:** load allocates (allowed phase) but pre-reserves from the description: world entities, colliders, level handle lists. reload = unload then load so peak memory is the larger of the two, not the sum; on a parse error the old level stays and nothing is freed. Steady state after load allocates nothing.
- **Data layout:** one shared unit mesh per primitive kind (cuboid, wedge, cylinder, capsule) with size in Transform.scale (non-uniform); about 8 materials, not one per entry. Level entities are Static: Transform + GlobalTransform + MeshRenderer + Visible (about 120 B), no PrevTransform. Stairs and glTF entries are the only per-entry meshes. Colliders are analytic cuboids/ramps (convex hull for wedges), tags in a Vec by collider index.
- **Budget share:** 0 per frame; the stress field (2,000 boxes) must change CPU frame time by < 0.05 ms outside extract (performance.md L4) and draw calls by < 20 (instance merge).
- **0.4:** ArcWall adds ≤ 48 box colliders per 360° at 7.5° steps (the test course has ≤ 6 arcs, ≤ 120 colliders); AO mask pass is 6 overlap tests per static box at load (≈ 40 ms for 2,000 boxes; the stress-level load target moves from 100 ms to ≤ 140 ms with AO on, still far inside the S7 1 s reload gate; measured in R-135).
- **Measured by:** load-time bench in the scenario harness (2,000-box Repeat), instance and draw-call counts on the stress level (tier-1 gate), CPU asset bytes after load, a reload-twice test checks RSS does not grow.
