# module: character (kinematic motor + ground)

Layer L3. Depends on: physics, world, time. Status: APPROVED 2026-12-14 (see decisions.md); 0.4 adds the Move runtime (D22, approved 2026-12-14, decided by Core, delegated by Ivan). Signatures below the shipped note are still sketches.

R-025 ships `Character { pos, vel, facing }`. `size_of::<Character>()` is 36. `pos` is the feet. `tick` in parkour leaves `pos.y` and `vel.y` at 0. Default facing is -Z. The motor shipped in R-042. The ground probe and snap shipped in R-043. Step-up shipped in R-044. Depenetration, safe positions, kill_y, and Reset ship in this change. The deep-spawn Accept case stays open. The move runtime below is still a sketch.

## Shipped motor (R-042)
R-042 (main `3c35859`, PR #39) moves `crates/rinne/src/character.rs` to `crates/rinne/src/character/mod.rs` and ships the collide-and-slide motor. `crates/rinne/tests/sizes.rs` lists `character/mod.rs` as a hot file.

```rust
pub const MAX_SLIDES: usize = 8;
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct Body { pub radius: f32, pub height: f32, pub skin: f32 }                 // 12 B
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct SlideHit { pub normal: Vec3, pub point: Vec3, pub collider: ColliderId } // 32 B
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct Step { pub height: f32, pub grounded: bool } // 8 B
#[derive(Clone, Debug, PartialEq)]
pub struct MoveResult { pub pos: Vec3, pub velocity: Vec3, pub hits: ArrayVec<SlideHit, MAX_SLIDES>, pub stepped: bool } // 288 B

pub struct Motor;
impl Motor {
    pub fn move_and_slide(q: &mut Queries<'_>, body: &Body, max_slides: u32, slope_limit: f32, step: Step, pos: Vec3, velocity: Vec3, dt: f32) -> MoveResult;
}
```

- **Layout:** `Character` stays 36 B (Copy). `Body` is 12 B and `SlideHit` is 32 B with no padding; both are Copy. `Step` is 8 B and Copy. `MoveResult` is 288 B and `Clone`, not `Copy`, because `arrayvec` 0.7 does not implement `Copy`. It stores up to 8 hits inline, then `stepped`. R-042 shipped it at 284 B. R-044 adds `stepped`. Tests assert the sizes of `Character`, `SlideHit`, `Step`, and `MoveResult`.
- **Capsule and input:** `pos` is the feet. The capsule is always upright; its center is `height / 2` above the feet and its `half_height` is `height / 2 - radius`. `max_slides` is clamped to 1..=8. `slope_limit` is radians. Non-finite position, velocity, `dt`, `slope_limit`, or body dimensions, negative `dt`, `slope_limit` outside 0..=π/2, radius ≤ 0, skin ≤ 0, `height < 2 * radius`, or a non-finite `velocity * dt` returns without a query: the original position is kept if finite (otherwise zero), velocity is zero, and there are no hits. Zero `dt` or zero velocity returns the same position and velocity without a query.
- **Sweep:** each iteration casts along `velocity * time_left` with sensors excluded. The cast uses `target_distance = 0`; the motor travels `(toi - skin)` clamped to the segment and reduces the remaining time proportionally. A hit with `started_penetrating` travels 0; the motor does not push the capsule out. A remaining motion shorter than 1e-6 m, or a non-finite distance, ends the loop.
- **Normals:** a hit inside the skin (`toi < skin`) or starting in penetration takes that collider's contact normal when one exists. `Queries::cuboid_face` then snaps a cuboid hit to the cuboid's nearest face in the collider's local frame; other shapes keep their normal (see `physics.md`). After that, the motor normalizes the normal, zeroes components whose absolute value is below 0.05 inside the skin or below 1e-3 farther away, and renormalizes, so a 5° face keeps its tilt. A non-finite or degenerate normal on a cast hit stops the move with zero velocity.
- **Resting contact:** a hit whose direction does not oppose the motion (`dir · normal ≥ -1e-4`) is skipped and the same segment is cast again; each sweep keeps up to 4 skipped colliders. A side-face snap is the exception when `normal.y.abs()` is below 0.3 and the raw normal opposes by at least 0.1. The sweep then blocks on that raw normal. A grazing fan corner opposes by about 0.02 and stays a skip. If the cast misses, one `contacts` query within the skin checks for a resting contact and uses the first non-skipped one; its recorded point is the capsule center. The step treats that center as a missing witness. It samples the raised sweep's stop, and a miss drops half a radius ahead.
- **Planes:** the first plane removes the inward velocity component. The second plane projects velocity onto the unit cross product of the two normals, so an acute crease keeps the along-speed; nearly parallel planes, or a crease direction that enters either plane, stop the move. When both planes clear the slope limit, the higher `normal.y` is at least 0.95, the lower is at least 0.5 and strictly less upright, and the horizontal velocity opposes the lower plane more than the higher one, the clip uses only the lower plane. Velocity `(0, -0.5, 4)` still climbs a 30° ramp and stops on a 47° ramp at a 46° limit. A third distinct plane stops with zero velocity and is not recorded. `hits` records only the first two distinct planes.
- **Slope:** after the face snap, a steep floor (`normal.y > 0` and below the cosine test in "Shipped ground") that the motion is climbing becomes its horizontal unit normal when that slide would raise y and `velocity.y` is at most 1e-4. A downhill slide keeps the face. A ceiling is unchanged. `ANY_SLOPE` is π/2, so the R-042 benches climb every floor.
- **Duplicates:** normals with a dot product above 0.999 are the same plane and add no hit. A duplicate with zero travel replaces velocity with its tangent and ignores that collider for the rest of the call (up to 4 ignored colliders); if the tangent is ≤ 1e-3 or the ignore list is full, the move stops.
- **Coverage:** feet on the floor keep walking, straight or diagonally, without sinking or launching. Forty ticks of horizontal walking on a flat floor without gravity stay at y = 0. A walk starting one skin width above the floor stops at a stair riser, as a floor start does. Touching a wall still slides along it. A 45° wall slide keeps tangential speed, a corner stops, and 30 m/s does not tunnel through a wall.
- **Later work:** `depenetrate` remains future work. The parkour tick and the test game do not call the motor or the probe yet. `Step::NONE` keeps this slide.

## Shipped ground (R-043)
R-043 (main `ac29654`, PR #40) ships these types and functions in `crates/rinne/src/character/ground.rs`, re-exported from `character`. `crates/rinne/tests/sizes.rs` lists that file as hot.

~~~rust
pub const ANY_SLOPE: f32 = core::f32::consts::FRAC_PI_2;
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct GroundParams { pub slope_limit: f32, pub snap_distance: f32, pub perch_radius: f32 } // 12 B
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct GroundInfo { pub normal: Vec3, pub point: Vec3, pub ground_velocity: Vec3, pub collider: Option<ColliderId>,
                        pub distance: f32, pub tag: SurfaceTag, pub grounded: bool, pub walkable: bool } // 60 B
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct GroundSnap { pub pos: Vec3, pub info: GroundInfo } // 72 B

impl Motor {
    pub fn probe_ground(q: &mut Queries<'_>, body: &Body, gp: &GroundParams, pos: Vec3) -> GroundInfo;
    pub fn snap_to_ground(q: &mut Queries<'_>, body: &Body, gp: &GroundParams, pos: Vec3, travel: Vec3) -> GroundSnap;
}
~~~

`GroundParams` is `slope_limit`, `snap_distance`, and `perch_radius`. It is 12 B. Defaults are 46°, 0.30 m, and 0.15 m. `GroundInfo` is 60 B. `ground_velocity` is always zero. `grounded` and `walkable` are the same value. A miss keeps normal +Y, puts the point at the feet, and sets `distance` to `snap_distance`. A rejected body, a non-finite position, a negative snap or perch, or a slope outside 0..=π/2 returns `GroundInfo::default()` and does not query.

`probe_ground` sends a ray straight down, then casts that same capsule. The ray starts `height + radius * (1 - 0.05) / 0.05 + 2 * skin` above the feet. The capsule lift is `radius * (1 - cos) / cos + skin`, where `cos` is the ray hit's `normal.y` and at least 0.05, plus any distance that surface sits above the feet. A flat floor therefore starts one skin width up, and a steeper face does not start in intersection. A hit is overhead when `normal.y` is at most 0 or the point is more than `radius` above the feet. On a cuboid whose normal matches that face, the ray restarts one skin under the face's far side, using the cuboid's vertical span. A tilted slab whose low corner is under the floor still leaves the ray above the floor. A sheet or a hull restarts one skin under the hit, or under the far side of that solid along the vertical, so a tilted one whose low corner is under the floor still leaves the ray above the floor. The capsule cast ignores those colliders. A shape hit with `normal.y` at most 1e-4 is dropped. A shape contact more than `radius` above the feet, on the same collider, and flatter than the ray face, keeps the ray face, so an 86° to 89° cuboid stays the hit, and a sheet at 87° to 89° does too. Eight overhead colliders can be set aside. A ninth makes the probe miss. A ray that misses still casts the capsule with a flat lift, so a ledge beside the feet is still found. Reported distance subtracts the lift and the skin. A start that is already penetrating reports time of impact 0, and the distance clamps to 0. Sensors are excluded. A cuboid keeps its face and does not take a contact. Another shape that starts inside the skin takes one contact.

A face is ground when `normal.y` is at least `cos(slope_limit) - 8 * f32::EPSILON` and the perch test passes. The perch test removes the part of the horizontal offset that lies along the slope, then compares the remainder with `max(radius - perch_radius, 0)`. On a flat normal that part is zero. A capsule centered on a 46° plane meets the face about `radius * sin(46°)` (0.25 m) downhill of the feet, past the 0.20 m allowance, so a raw horizontal distance would leave that ramp ungrounded. On a flat ledge the contact point sits a fraction past the edge, so feet 0.15 m past the edge stay grounded and feet 0.20 m past do not, with the allowance still 0.20 m.

When the first hit is not ground, and it is not a steep face (`normal.y` above 1e-3 and failing the cosine), one more cast ignores that collider. Zero travel adopts that second hit when it is ground. A non-zero travel adopts it when the first point is not in front of the travel. A lip in front of the travel keeps the first hit. A steep face is the answer, including when a floor sits behind it or beside it inside the snap. A 60° face, an 85° face, and an 86° to 89° face stay that answer with and without a floor behind. A floor beside a 60° or 86° face leaves that face in place. A flat floor and a 46° ramp are one shape cast and no contact. A ceiling above the body is one shape cast on the floor. A stair lip can be two casts.

`snap_to_ground` takes the horizontal travel of the move and returns `GroundSnap { pos, info }` from that one probe. `GroundSnap` is 72 B. `pos` is `pos - Y * distance` when grounded, and the input feet otherwise. A flat contact with normal y above 0.99, more than one skin off the feet, stops one skin above the contact. A point under the feet, or within one skin horizontally, keeps the full drop. A shifted beam with a positive distance stays at the input feet. It does not read velocity. Callers pass the wish as travel, skip the snap when `velocity.y` is above 1e-3, and apply `pos` only when `info.grounded`.

A walk at 4 m/s and 120 Hz for 360 ticks climbs a 46° ramp and stays grounded on that face. The same walk with a 46° limit does not climb a 47° ramp. `ANY_SLOPE` still climbs the 47° ramp. Walking down a 20° ramp stays grounded. Three stairs of 0.20 m stay grounded. A 0.40 m drop is grounded on some ticks and airborne on others. A wish of `(0, -0.5, 4)`, `(0, -5, 4)`, or `(0, -10, 4)` climbs 20°, 40°, and 46° and stops at 47°. The clip drops a negative `y` when a walkable plane is present and the horizontal part is not zero. A pure downward wish is left alone. A floor and a wall still stop `(0, -0.5, 4)`.

## Shipped depenetration (R-045)
`Motor::depenetrate` takes `Queries`, `Body`, feet, and a max push. It returns the feet and the distance moved. It uses a stack `ContactBuf` and `CoreBuf`. Contacts deeper than the skin push along normals weighted by `depth - skin`, at most 4 iterations and at most `max`. Default max is 0.10 m. The query prediction is 0, and a contact whose depth is at most the skin is dropped before it enters the 16-slot buffer. A contact counts as overlapping only when `depth - skin` is at least 1e-6. Core-inside does not invent a normal and does not push. Canceling normals do not push, and a remaining contact deeper than the skin still counts as overlapping. `depenetrate_checked` returns whether the pose is still overlapping, and `tick_recover` reuses that flag. `SafePositions` is an 8-slot ring, `timer`, `next: u8`, and `len`. It is 104 B, align 4, with 2 B tail padding. `Recover` is `SafePositions` plus `stuck`, 108 B, align 4. Both are const-asserted in `character/safe.rs`. `tick_recover` depenetrates, counts stuck ticks, records a grounded non-overlapping position every 0.5 s, respawns when `y < -50` or stuck reaches 30, and respawns on Reset. Reset and `kill_y` clear `stuck`. A shallow spawn 0.20 m into the floor ejects within 3 ticks. Falling below `kill_y` and Reset both return the last safe position. `recover_tick_allocates_nothing` records 0. The parkour tick still does not call this path. A spawn whose core is inside a solid is B2 and is not tested here.

## Shipped step (R-044)
`Step` is `height` and `grounded`. It is 8 B and Copy. `MoveResult` is 288 B after `stepped` was added. Both sizes are const-asserted in `character/step.rs` and `character/mod.rs`. They are not rows in §4.1 or `perf/baseline.ron`. `crates/rinne/tests/sizes.rs` lists `character/step.rs` as hot.

`move_and_slide` takes `step` after `slope_limit`. `Step::NONE` is height 0 and `grounded` false. A non-finite or negative height does not step, and the slide still runs. The parkour tick does not pass a step yet. The slide benches pass `Step::NONE`.

After a blocking hit, and before that hit is clipped, the motor tries a step when `grounded` is true, the height is finite and positive, `normal.y.abs()` is below 0.3, and the hit point is at most the step height plus 1e-4 above the feet. A resting contact whose point is the capsule center skips that height test. The raised sweep's stop is the face. A miss drops half a radius ahead. A missing witness lands at the height the down cast found. When the witness is within a skin over that limit, the height is measured from the tread under the feet. `probe_ground` supplies that tread, and only in that band, so a capsule hanging on a short lip still climbs the next 0.35 m rise. On a box the attempt is three shape casts and no contact query. The up sweep is the step height plus the skin. The forward and down sweeps use the contact lip, clamped to the skin and to the step height. The down distance is that rise plus the skin. The forward search reaches the remaining horizontal motion, or radius plus skin when that motion is shorter. The down cast that accepts the landing stays at that lip. A call whose wish covers the distance from the feet to that lip lands one skin past the contact. A shorter tick moves forward by at most the wish and rises by the blocking face, so a later tread in that search is not the body height. A stair corner is classified on the raw shape normal. A forward face that already clears the slope, and whose normal is below 0.9, is not a step. The tick is spent on that landing, so the slide does not cast again. A search that runs more than a radius past the lip drops from the end of the search. A search that ends on the lip drops there. Each cast uses the motor skin rule. The up sweep has to clear the full step height after the skin is subtracted, so a ceiling inside that skin blocks the step. The down cast starts one skin above the rise, on the lip when the search ends within a radius of that lip and at the end of the search otherwise. A start within 1e-4 of a surface sends Parry through EPA, and that allocates. The landing subtracts that skin. A down hit is accepted when it clears the slope cosine, the witness is at most the step height plus 1e-4 above the tread under the feet, the feet land above the feet at the hit, and the landing is at most one step plus the skin above that tread. A ceiling whose normal points down refuses the step. A side wall stops the forward sweep at the hit instead of letting the body move through it. Horizontal velocity stays. The riser is not clipped. A reject leaves the pose on the clip path.

A stair of rise 0.35 m and run 0.30 m is climbed. A stair of rise 0.40 m and that run is not. Eight-step flights at 120 Hz, separate treads and one solid, climb rise 0.15 m run 0.30 m, rise 0.18 m run 0.30 m, rise 0.25 m run 0.25 m, rise 0.25 m run 0.30 m, rise 0.35 m run 0.25 m, and rise 0.35 m run 0.30 m. The solid 0.15 m by 0.30 m flight is also climbed at 60 Hz. Boxes 1 m wide and 2 m deep, at 0.25 m and 0.35 m, are stepped onto. The feet rest one skin above the tread. On the 0.35 m box one call from z=0.2 at 4 m/s, over the span to z=1.05, lands at y=0.37, z=1.02, with `stepped` set, and uses 4 shape casts. The same call with `Step::NONE` uses 1 shape cast and stops at z=0.63. The difference is 3. A 0.40 m box stops at z=0.63 with 1 shape cast, because the contact sits above the step height and the three sweeps do not run. `Step::NONE`, an airborne body, and a low ceiling do not climb the 0.25 m box. A rise of 0.3505 m or 0.351 m stays down. A 10° top is climbed and a 20° top is not. A downward approach of `(0, -5, 4)` onto a floored 0.25 m box steps and leaves vertical speed at 0. A 60° ramp and an 80° ramp are not steps. A 50° landing past a 0.15 m lip stays down. A sensor slab above the tread does not block the climb. A low sensor just over the lip does not block it either. A 120 Hz tick at 4 m/s and a 60 Hz tick at 8 m/s each move forward by at most that tick's wish on the step tick. The walk still finishes standing on the box. A wall standing on the tread still lands in front of that wall. Walks at 120 Hz and 60 Hz, with snap, climb the 0.35 m stair and the 0.25 m and 0.35 m boxes, and stop at a 0.40 m stair. `step_up_allocates_nothing` warms up 4 times and measures 8 calls. Each call climbs a 0.35 m box, refuses a 0.40 m stair, refuses a ceiling at 2.15 m, climbs under a ceiling at 2.17 m, refuses an overhang whose underside is at 2.05 m, steps a 0.60 m slot and a 0.72 m slot, refuses a trimesh ceiling at 2.15 m, climbs under a trimesh ceiling at 2.17 m, and climbs under a 20° ceiling centered at y=2.3. Each records 0 allocations. `stair_flights_allocate_nothing` records 0 allocations on solid flights of 0.15 m by 0.30 m, 0.35 m by 0.25 m, and 0.18 m by 0.30 m at 120 Hz, and on a 0.15 m by 0.25 m flight, solid and with separate treads, at 120 Hz. A slot whose walls start at z=0.5 records 0 as well. Half-widths 0.30 m and 0.34 m stop on the wall. A half-width of 0.36 m steps. An overhang with its front at z=1.2 and its underside at 2.05 m steps and records 0. The stair-flight walk snaps whenever vertical speed is at most 1e-3 and the probe is grounded. `snap_to_ground` takes the wish as travel. A lip in front of that travel keeps the first hit. A lip behind it adopts the lower surface. A flat contact with normal y above 0.99, more than one skin off the feet, stops one skin above the contact. A point under the feet, or within one skin horizontally, keeps the full drop. `step_up_allocates_nothing` starts at y=0 and records 0, including the ceilings at 2.15 m and 2.17 m. A 60 Hz walk and a 120 Hz walk at 1 m/s climb a flight of rise 0.25 m and run 0.30 m, solid and with separate treads, under that snap. A separate flight of rise 0.35 m and run 0.25 m climbs at 60 Hz and 1 m/s. At 1 m/s the feet stay within a skin of the flight top on a 120 Hz rise of 0.15 m with runs of 0.20 m and 0.25 m, on a rise of 0.18 m with a run of 0.25 m at 60 Hz and 120 Hz, and on a rise of 0.25 m with runs of 0.25 m and 0.30 m at 60 Hz and 120 Hz, solid and with separate treads. A solid 0.15 m by 0.30 m flight at 60 Hz and 1 m/s records 0. `perf/baseline.ron` queries stay empty until R-046.

## Types
The following is the planned extended API. The shipped `GroundParams` is the three fields above, and the shipped `snap_to_ground` returns `GroundSnap`. The shipped `MoveResult` includes `stepped`. The sketch still adds `step_height`, `max_slides`, `stop_on_slope`, and `crest_launch_speed` on `GroundParams`, and `ground` and `depenetrated` on `MoveResult`.

```rust
pub const MAX_SLIDES: usize = 8;   // GroundParams.max_slides is clamped to 1..=MAX_SLIDES
pub struct Body { pub radius: f32, pub height: f32, pub skin: f32 }      // height changes with stance
#[derive(Clone, Copy)] pub struct GroundParams { pub slope_limit: f32, pub step_height: f32, pub snap_distance: f32,
    pub perch_radius: f32, pub max_slides: u32, pub stop_on_slope: bool, pub crest_launch_speed: f32 }   // Godot/Rapier vocabulary

#[derive(Clone, Copy, Default, Debug)]
pub struct GroundInfo { pub grounded: bool, pub normal: Vec3, pub point: Vec3, pub collider: Option<ColliderId>,
                        pub tag: SurfaceTag, pub walkable: bool, pub distance: f32, pub ground_velocity: Vec3 /* always 0: platforms deferred */ }

pub struct GroundSnap { pub pos: Vec3, pub info: GroundInfo }

pub struct MoveResult { pub pos: Vec3, pub velocity: Vec3, pub ground: GroundInfo, pub hits: ArrayVec<SlideHit, MAX_SLIDES>, pub stepped: bool, pub depenetrated: f32 }
pub struct SlideHit { pub normal: Vec3, pub point: Vec3, pub collider: ColliderId }

pub struct Motor;
impl Motor {
    /// Collide-and-slide: shape-cast, clip velocity on hit planes (crease rule), ≤ max_slides iterations; step-up when grounded.
    pub fn move_and_slide(q: &mut Queries<'_>, body: &Body, gp: &GroundParams, pos: Vec3, velocity: Vec3, dt: f32, was_grounded: bool, dbg: &mut DebugDraw) -> MoveResult;
    pub fn probe_ground(q: &mut Queries<'_>, body: &Body, gp: &GroundParams, pos: Vec3) -> GroundInfo;
    pub fn snap_to_ground(q: &mut Queries<'_>, body: &Body, gp: &GroundParams, pos: Vec3, travel: Vec3) -> GroundSnap;
    pub fn depenetrate(q: &mut Queries<'_>, body: &Body, pos: Vec3, max: f32) -> (Vec3, f32);
    pub fn fits(q: &mut Queries<'_>, radius: f32, height: f32, feet: Vec3) -> bool;     // headroom / landing checks
}

pub struct SafePositions { ring: [Vec3; 8], next: usize, timer: f32 }   // last-safe-position for unstuck/respawn
```

## Move runtime (D22, 0.4): the engine-core half of the moveset
`rinne::character` owns the motor above **and** the machinery that runs moves. It knows nothing about wall runs, dashes or ladders; those are `Move` impls in `rinne::parkour` (feature `parkour`, default on) or in the game crate. Static dispatch only (performance.md M4): the game composes a `MoveSet` (an enum over move states, generated by `moveset!`) and the controller is generic over it. No `Box<dyn>`, no per-tick allocation. Refines D10 (flat enum, one transition fn, fixed priority); it does not replace it: the default moveset is exactly D10's mode list.

~~~rust
#[derive(Copy, Clone, Eq, PartialEq, Debug)] pub struct ModeTag(pub u8);     // index in the set's move list

/// Everything every move reads and writes. Copy-sized, one per character, hot fields first.
pub struct CharCore { pub pos: Vec3, pub vel: Vec3, pub facing: Vec3, pub body: Body, pub ground: GroundInfo,
                      pub timers: CoreTimers /* coyote, jump_buffer, 8 generic cooldown slots indexed by a move-owned const */,
                      pub mode_time: f32, pub safe: SafePositions }
pub struct Controller<M: MoveSet> { pub core: CharCore, pub mode: M::Mode, pub local: M::Local }   // Local: set-owned persistent bits (dash charges, last wall, walljumps left)

/// Per-tick context. Borrowed, never stored.
pub struct MoveCtx<'a, 'q> {
    pub core: &'a mut CharCore, pub intent: &'a MoveIntent, pub q: &'a mut Queries<'q>,
    pub senses: &'a mut Senses,            // probe cache: ground, wall left/right, wall ahead, ledge. Each probe runs at most once per tick, shared by all moves
    pub motor: &'a MotorParams,            // GroundParams + Body dims + max_slides + skin
    pub dt: f32, pub events: &'a mut MoveEvents, pub dbg: &'a mut DebugDraw,
}
impl MoveCtx<'_, '_> {
    pub fn slide(&mut self, v: Vec3) -> MoveResult;                // Motor::move_and_slide with the controller's params; updates pos, vel, ground
    pub fn emit(&mut self, e: MovementEvent);                      // EventBuf push; overflow counted
    pub fn buffered(&self, t: Buffered) -> bool;                    // jump / dash / roll buffers; timing helpers below
}

/// A single move. Associated State is a small Copy struct (or ()). No self-allocation.
pub trait Move {
    type State: Copy + Debug + PartialEq;
    type Tun;                                                       // this move's tunable group, borrowed from the set's Tun via Has<Self::Tun>
    const NAME: &'static str;                                      // debug label only
    /// Entry test (priority list) or forced entry (another move asked for it). None = not applicable.
    fn enter(&self, tun: &Self::Tun, cx: &mut MoveCtx<'_, '_>, req: EnterReq) -> Option<Enter<Self::State>>;
    /// One tick inside the move: set velocity, call cx.slide, probe, emit events. Returns a forced next mode or Stay.
    fn step(&self, tun: &Self::Tun, st: &mut Self::State, cx: &mut MoveCtx<'_, '_>) -> Flow;
    fn exit(&self, _tun: &Self::Tun, _st: &Self::State, _cx: &mut MoveCtx<'_, '_>, _why: ExitWhy) {}
    fn pose(&self, st: &Self::State, out: &mut LocomotionPose);
}
pub enum EnterReq { Priority, Forced { from: ModeTag } }
pub enum Enter<S> { Become(S), Instant(ModeTag) }                   // Instant: apply the impulse (wall jump, jump), then run the named mode
pub enum Flow { Stay, To(ModeTag) }
pub enum ExitWhy { Replaced(ModeTag), Forced, Respawn }

/// The composed set. Implemented by the moveset! macro; hand-written impls are allowed.
pub trait MoveSet: Sized {
    type Mode: Copy + Debug + PartialEq;      // enum over every move's State; size asserted <= 112 B (performance.md 4.1)
    type Tun: Serialize + DeserializeOwned + Default + Clone;       // composed tunables, hot-reload unit
    type Local: Default;
    const ORDER: &'static [ModeTag];          // the transition priority list (movement.md §2)
    fn tag(m: &Self::Mode) -> ModeTag;
    fn initial() -> Self::Mode;
    fn try_enter(&self, t: ModeTag, tun: &Self::Tun, cx: &mut MoveCtx<'_, '_>, r: EnterReq) -> Option<Enter<Self::Mode>>;
    fn step(&self, m: &mut Self::Mode, tun: &Self::Tun, cx: &mut MoveCtx<'_, '_>) -> Flow;
    fn exit(&self, m: &Self::Mode, tun: &Self::Tun, cx: &mut MoveCtx<'_, '_>, why: ExitWhy);
    fn pose(&self, m: &Self::Mode, out: &mut LocomotionPose);
}
pub fn tick<M: MoveSet>(c: &mut Controller<M>, set: &M, prof: &Profile<M::Tun>, intent: &MoveIntent,
                        q: &mut Queries<'_>, dt: f32, events: &mut MoveEvents, dbg: &mut DebugDraw);
~~~

**Tick (generic):** 1 update timers and buffers · 2 `senses.reset()` · 3 for `t` in `ORDER`: `try_enter(t, Priority)` (skip the active move; first `Some` wins) → apply the momentum rule `(from, to)` → `exit(old)` → set mode (`Instant(x)` chains one forced entry into `x`) · 4 `step` the active move; a `Flow::To(t)` is a forced entry (`EnterReq::Forced`) with the same momentum rule · 5 post: ground probe/snap, landing, timers, pose · every mode change resets `mode_time` and emits at least one event.

### Momentum rules (applied by the runtime, not by each move)
~~~rust
#[derive(Copy, Clone, Debug, Serialize, Deserialize)]
pub enum Momentum { Keep, Scale(f32), Floor(f32), Cap(f32), Redirect, Set(f32) }   // horizontal speed rules; vertical is the move's business. Redirect turns v_h onto RuleCtx.dir (supplied by the entering move: wall tangent, dash dir, pad dir)
pub struct Rule { pub from: ModeTag, pub to: ModeTag, pub steps: [Momentum; 2] }                 // up to two steps applied in order (e.g. Redirect then Floor); second defaults to Keep
pub struct MomentumTable { rules: ArrayVec<Rule, 64>, soft_cap: f32, hard_cap: f32 }            // compiled from the profile at load
impl MomentumTable { pub fn apply(&self, from: ModeTag, to: ModeTag, core: &mut CharCore, ctx: RuleCtx); }   // linear scan, once per mode change; no match = Keep
~~~
(`[Momentum; 2]` keeps the rule inline and Copy: no `Box`, no `Vec`.) Defaults and the full transition table: `feel.md` §3. A move that needs a one-off speed change (wall jump formula, dash profile) does it in `enter`/`step`; the table covers the mode-to-mode default.

### Timing helpers
~~~rust
#[derive(Copy, Clone, Default)] pub struct Timer(f32);                // counts down; ready() when <= 0; set(t), tick(dt)
#[derive(Copy, Clone)] pub struct Buffered { pub slot: u8, pub window: f32 }   // input buffer: set on press, consumed by the move that uses it
impl CoreTimers { pub fn arm(&mut self, slot: CdSlot, secs: f32); pub fn ready(&self, slot: CdSlot) -> bool; }   // generic cooldowns: moves declare const CdSlot(u8) ids
pub struct Coyote;                                                      // window after leaving the ground, in CoreTimers
~~~
All timers are plain `f32`s in `CoreTimers` (copy, no allocation). Moves own their `CdSlot` constants; the set checks slot uniqueness in a test.

### Profile (tuning + feel, hot-reloadable)
~~~rust
#[derive(Serialize, Deserialize, Clone)] #[serde(deny_unknown_fields, default)]
pub struct Profile<T> { pub version: u32, pub name: ArrayString<24>, pub tun: T, pub momentum: MomentumFile, pub camera: CameraFeel, pub fx: FxTun, pub anim: AnimTun }
~~~
`MomentumFile` is the RON form (move names as strings); `Profile::compile(&set) -> Result<Compiled<T>, ProfileError>` resolves names to `ModeTag`s once at load (cold path) and the tick reads `&Compiled<T>`. Loading and hot reload: `config.md`. A profile file holds overrides only; missing fields take the engine defaults.

## Algorithm (normative summary; details in movement.md §4–6)
R-042 implements the collide-and-slide part of step 2. R-043 implements steps 3 and 4, with the perch projection and the second cast in "Shipped ground". R-044 implements the step-up branch of step 2. Step 1 is still future work.

1. `depenetrate` (contacts deeper than skin → push out, ≤ 4 iter, ≤ depen_max).
2. Loop ≤ `max_slides`: cast capsule along remaining `v*dt`; move to `toi - skin`; if hit: try step-up (grounded, horizontal-ish hit, step ≤ step_height); else clip `v -= n * dot(v, n)` (+ crease along `cross(n1, n2)` on second plane; stop on third).
3. `probe_ground`: ray down, then a capsule cast whose lift follows the surface normal; walkable if `n.y ≥ cos(slope_limit)` and the perch rule passes.
4. Snap if was grounded, not rising and ground found.

## Invariants
- Pure function of inputs (no hidden state) → unit-testable without a window.
- The motor knows nothing about parkour; parkour knows nothing about rapier.
- The runtime knows no concrete move: nothing in `rinne::character` mentions wall, dash, ladder or ledge (a test greps for it).

## Hitstop and NPC controllers (0.20, D37)
~~~rust
#[derive(Copy, Clone, Debug, Default)] pub struct Hitstop { pub ticks: u16 }            // ECS component
impl Hitstop { pub fn freeze(&mut self, frames: u8, k: u8); pub fn frozen(&self) -> bool; }   // ticks = max(ticks, frames·k): no stacking
// character::tick<M>: if hitstop.frozen() { hitstop.ticks -= 1; return; }   // velocity kept, gravity paused, input buffers keep counting
~~~
- Frozen: the entity's controller, action frame, AI and Flow timers don't advance. Camera, UI, audio and input keep running. `Time.scale` stays debug-only.
- `MoveIntent` gains `action: ActionView` (Copy, 6 B) so a game-crate `Act` move can follow `Combatant.action`. `Mode` stays ≤ 112 B.
- NPCs: enemies use `Controller<M>` with an enemy moveset (Ground, Airborne, Act, Perch, PerchJump, Stagger), `max_slides = 2`, stepped once per frame with dt = 1/60 and spread over the frame's ticks by slot parity (proposals/combat.md §6.6).

## Left out
Trait-object moves (`Box<dyn Move>`; D22 option B), a data-only move graph, pushing dynamic bodies, moving platforms, rotation of the capsule (always upright), non-capsule bodies.

## Performance & memory
- **Hot path:** Motor::move_and_slide, probe_ground, snap_to_ground, depenetrate, fits: about 7 queries per tick while moving (<= 4 slide casts + 1 ground ray + 1 ground shape cast + depenetration contacts), up to 10 with a step-up. A flat floor and a 46° ramp are one ray, one shape cast, and no contact. A stair lip can add a second shape cast. Up to eight overhead colliders are set aside. A hit whose normal points down, or whose point is more than `radius` above the feet, is overhead. A cuboid restarts under that face. A sheet or a hull restarts under the hit, or under the far side of that solid. A shape normal with `y` at most 1e-4 is dropped.
- **Allocation policy:** zero. Every query takes q: &mut Queries (scratch inside), results are Copy structs or fixed ArrayVec (MoveResult.hits, ContactBuf on the stack). R-042 keeps planes (2), ignored colliders (4), and per-sweep skipped colliders (4) in stack ArrayVecs; `move_and_slide_allocates_nothing` runs wall and crease calls 4 times to warm up and 8 times under `NoAllocGuard`, with 0 allocations. `probe_and_snap_allocate_nothing` uses the same warmup and measures a floor probe, a snap from 0.20 m, a beam probe, a missed snap from 0.50 m, a 46° ramp probe, a stair-lip probe, a 60° ramp probe and snap, and a probe under a ceiling. `overhead_and_steep_faces_allocate_nothing` measures a ceiling whose top sits between `radius` and `height`, ceilings at 3, 7, 8, 8.45, and 9 m, six slabs, 60°, 85°, and 89° ramps, and a tilted slab whose low corner is under the floor. `step_up_allocates_nothing` warms up 4 times and measures 8 calls covering the 0.35 m climb, the blocked 0.40 m stair, ceilings at 2.15 m and 2.17 m, an overhang at 2.05 m, slots of 0.60 m and 0.72 m, trimesh ceilings at those two heights, and a 20° ceiling centered at y=2.3. Each records 0 allocations. `stair_flights_allocate_nothing` records 0 allocations on solid flights of 0.15 m by 0.30 m, 0.35 m by 0.25 m, and 0.18 m by 0.30 m at 120 Hz, and on a 0.15 m by 0.25 m flight, solid and with separate treads, at 120 Hz. A slot whose walls start at z=0.5 records 0. Half-widths 0.30 m and 0.34 m stop on the wall. A half-width of 0.36 m steps. An overhang with its front at z=1.2 and its underside at 2.05 m steps and records 0. The up sweep reaches one skin past the step, and the down sweep starts one skin above the rise, so Parry does not run EPA. max_slides is clamped to MAX_SLIDES so the hit list can never spill. No Vec, no clone of Body or GroundParams (both Copy).
- **Data layout:** Body is 12 B Copy. GroundParams is 12 B, GroundInfo is 60 B, and GroundSnap is 72 B. All three are Copy, and `character/ground.rs` const-asserts those sizes. They are not rows in §4.1 or `perf/baseline.ron`. `Step` is 8 B. The shipped MoveResult is 288 B, Clone but not Copy, and lives on the stack. SafePositions (8 x Vec3 ring) is cold-ish: touched every 0.5 s.
- **Budget share:** T3 (logic) + T4 (queries): move_and_slide <= 20 us median / 6 queries; probe_ground <= 8 us. R-042 meets the slide budget on the four bench scenes (performance.md §7.2). R-043 meets the probe budget. The 6-query limit is tested on those slide scenes with `max_slides = 4`; the motor does not enforce it as a runtime cap. Skipped hits and contact lookups add queries, and the eight-slide fan test records 16 shape casts. On a box a step adds at most 3 shape casts. A stair whose witness is within a skin over the limit also probes the tread. On a 0.35 m box the climb is 4 and the same call with `Step::NONE` is 1.
- **Move runtime (0.4):** `tick<M>` is monomorphized per set (static `match` over `ModeTag`, no vtable, no `Box<dyn>`); `Senses` caches each probe once per tick so moves share queries; `MomentumTable` is an `ArrayVec<_, 64>` scanned only on a mode change; `Profile` is read by reference in the tick and swapped between ticks. `M::Mode` is Copy and size-asserted (<= 112 B); `CharCore` <= 192 B; `Controller<M>` <= 512 B. Overhead of the generic runtime over a hand-written enum match: <= 2 µs per tick (bench `runtime_dispatch`).
- **Measured by:** benches move_and_slide (open, wall, crease, stairs; shipped in R-042), probe_ground (flat, slope, edge; shipped in R-043), runtime_dispatch, QueryStats per scenario (tier-1 baseline), alloc harness on all scenarios.
