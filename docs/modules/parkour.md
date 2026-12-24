# module: parkour (the default moveset)

Layer L3, feature `parkour` (default on). Depends on: character (Move runtime, motor), physics, input (InputFrame), time, config. Status: APPROVED 2026-12-14 (see decisions.md); **0.4 (D22, D23): re-expressed as `Move` impls composed by `moveset!`, plus AirDash, boost pad, wall-run 0.4, rail family sketch.** Signatures below the shipped note are still sketches.

R-025 ships `MoveIntent`, `GroundTun`, `Tunables { version: 1, ground }`, and `tick` for grounded movement only. `size_of::<MoveIntent>()` is 32, `GroundTun` is 28, and `Tunables` is 32. `from_input` builds the wish in the horizontal camera frame. Yaw 0 looks down -Z, and `move_axis.y` is forward. `turn_rate` and `sprint_cone` are degrees. `tick` turns facing, applies friction, then accelerates. A non-finite or non-positive `dt` returns after pinning y. `from_input` clamps a finite wish length to 1, and a non-finite axis is idle. `tick` clamps a finite `wish_mag` into 0..=1, and a non-finite mag is idle. The moveset, events, and `tick_all` below are still sketches.

R-032 loads and saves `Tunables` through `TuningFile` as `tuning.ron`. `TUNING_VERSION` is 1. `GroundTun` and `Tunables` deny unknown fields and default missing fields. Sizes stay 28 and 32 bytes. A missing file is written as the defaults. A version other than 1 is `ConfigErrorKind::Version`, including when the file also has an unknown field. An unknown field on version 1 is `Parse`. A non-finite value, or a value outside the slider range, is `Range`, with line and column unset. The message is `{field}: {value} out of range`. The inclusive ranges are walk_speed 0 to 20 m/s, sprint_speed 0 to 30 m/s, accel 0 to 40 1/s, friction 0 to 40 1/s, stop_speed 0 to 10 m/s, turn_rate 0 to 1440 deg/s, and sprint_cone 0 to 180 deg. `poll` calls `metadata` once per frame on the main thread, before the tick loop. An unchanged mtime allocates 0. A new mtime is parsed off the tick. The next tick after a swap that succeeds allocates 0. A bad file warns once for that mtime and keeps the previous values. `TuningFile::memory` has no path. Its `poll` returns false, and its `save` returns `ConfigErrorKind::Io` with the message `tuning has no file`. The other movement groups stay sketches. `RINNE_TUNING`, when set and non-empty, names the file. Otherwise the file sits beside the executable. Desktop `modules/parkour.md` matched before this paragraph. Desktop was not edited.

A game uses this set as is, tunes it (`tuning.ron` / a profile), overrides single moves, or replaces the whole set. The spec of every move is `movement.md`.

## Types
~~~rust
// ---- moves (each implements character::Move; State is Copy) ----
pub struct Ground;     pub struct GroundState { pub stance: Stance }                    // Stand / Crouch / Slide are sub-state: shared motor path (D10 two-level)
pub struct Airborne;   pub struct AirState { pub jumped: bool }
pub struct Jump;       // Instant: v.y = v0, consume buffer + coyote, then Airborne{jumped}
pub struct AirDash;    pub struct DashState { pub dir: Vec3, pub t: f32, pub v_start: f32, pub v_end: f32 }          // 0.4, movement.md §5.15
pub struct WallRun;    pub struct WallRunState { pub side: Side, pub wall: WallId, pub normal: Vec3, pub tangent: Vec3, pub turned: f32 }   // 0.4: smoothed normal, curved walls
pub struct WallJump;   // Instant
pub struct WallClimb;  pub struct WallClimbState { pub wall: WallId, pub normal: Vec3 }
pub struct Ledge;      pub struct LedgeState { pub ledge: LedgeInfo }
pub struct Ladder;     pub struct LadderState { pub ladder: ColliderId, pub normal: Vec3, pub top_y: f32 }
pub struct Traversal;  pub struct TravState { pub kind: TraversalKind, pub curve: Curve, pub t: f32, pub then: Stance }  // enter() runs Mantle then Vault detection
// STRETCH: pub struct Rail; pub struct RailState { pub rail: RailId, pub s: f32, pub vs: f32, pub spin: f32, pub phase: RailPhase }

pub enum Stance { Stand, Crouch, Slide }       pub enum Side { Left, Right }
pub enum TraversalKind { Vault, Mantle, ClimbUp, LadderTop }
pub struct LedgeInfo { pub point: Vec3, pub normal: Vec3, pub tangent: Vec3, pub collider: ColliderId }
pub struct WallId { pub collider: ColliderId, pub normal_q: [i8; 3] }   // same-wall identity; refreshed when the normal moves > 15° along a curved run

// ---- the default set (generated; the macro is rinne::character::moveset!) ----
moveset! {
    pub struct ParkourSet {
        tun = Tunables;                           // movement.md §7 groups, plus the 0.4 groups
        local = ParkourLocal;                     // dash charges, last_wall, walljumps_left
        moves { Ground, Airborne, Jump, AirDash, WallRun, WallJump, WallClimb, Ledge, Ladder, Traversal }
        order [ Ladder, Ledge, Traversal, WallClimb, WallRun, WallJump, AirDash, Jump ]    // Ground / Airborne are entered by flow (ground contact / leaving it)
    }
}
// expands to: pub enum Mode { Ground(GroundState), Airborne(AirState), AirDash(DashState), WallRun(WallRunState), WallClimb(..), Ledge(..), Ladder(..), Traversal(..) }
//             impl MoveSet for ParkourSet (static match on ModeTag; Jump and WallJump have State = ()).
// Mode is Copy and <= 112 B (size assert in the macro expansion's test).

#[derive(Default, Clone, Copy)] pub struct ParkourLocal { pub dash_charges: u8, pub dash_cd: Timer, pub last_wall: Option<WallId>, pub walljumps_left: u8, pub pad_cd: Timer }

pub struct MoveIntent { pub wish_dir: Vec3, pub wish_mag: f32, pub jump_pressed: bool, pub jump_held: bool, pub crouch_pressed: bool,
                        pub crouch_held: bool, pub sprint_held: bool, pub dash_pressed: bool, pub interact_pressed: bool, pub look_yaw: f32, pub look_pitch: f32 }
impl MoveIntent { pub fn from_input(f: &InputFrame) -> Self; }

#[derive(Serialize, Deserialize, Clone)] #[serde(default)]
pub struct Tunables { pub version: u32, pub momentum: MomentumTun, pub ground: GroundTun, pub air: AirTun, pub land: LandTun,
    pub crouch: CrouchTun, pub slide: SlideTun, pub vault: VaultTun, pub mantle: MantleTun, pub ledge: LedgeTun,
    pub wallrun: WallRunTun, pub walljump: WallJumpTun, pub wallclimb: WallClimbTun, pub ladder: LadderTun,
    pub dash: DashTun, pub pad: PadTun, pub motor: MotorTun }
// one struct per movement.md §7 group; field names = table names; DashTun.vertical: DashVertical { Flat, CameraPitch { max_deg: f32 } }

pub struct Detect<'a, 'q> { pub q: &'a mut Queries<'q>, pub dbg: &'a mut DebugDraw }
impl Detect<'_, '_> {
    pub fn vault(&mut self, c: &CharCore, i: &MoveIntent, t: &VaultTun) -> Option<VaultPlan>;
    pub fn mantle(&mut self, c: &CharCore, i: &MoveIntent, t: &MantleTun) -> Option<MantlePlan>;
    pub fn ledge(&mut self, c: &CharCore, i: &MoveIntent, t: &LedgeTun) -> Option<LedgeInfo>;
    pub fn wall_side(&mut self, c: &CharCore, t: &WallRunTun) -> Option<(Side, RayHit)>;
    pub fn wall_follow(&mut self, c: &CharCore, st: &WallRunState, t: &WallRunTun) -> WallFollow;   // 0.4: re-probe: inward ray, fan rays, look-ahead
    pub fn wall_ahead(&mut self, c: &CharCore, reach: f32) -> Option<RayHit>;
    pub fn ladder(&mut self, c: &CharCore) -> Option<(ColliderId, Vec3, f32)>;
}
pub enum WallFollow { Hit { normal: Vec3, point: Vec3 }, Corner { normal: Vec3 }, Lost }                 // Copy

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Curve { Bezier(BezierCurve), RootMotion(RootMotionCurve) }   // closed set, static dispatch (performance.md M4)
impl Curve { pub fn duration(&self) -> f32; pub fn sample(&self, t: f32) -> Vec3; pub fn exit_velocity(&self) -> Vec3; }
#[derive(Clone, Copy, Debug, PartialEq)] pub struct BezierCurve { pub pts: [Vec3; 4], pub duration: f32, pub exit_v: Vec3 }
// RootMotionCurve (clip root track warped to the detected ledge) arrives with animation: see animation.md

// ---- events (defined in character, listed here) ----
#[derive(Clone, Copy, Debug)] pub enum MovementEvent { Jumped { from: JumpFrom }, Landed { impact: f32, kind: LandKind }, Footstep { foot: Foot },
    SlideStart, SlideEnd, TraversalStart { kind: TraversalKind, ledge: Vec3, height: f32, normal: Vec3 }, TraversalEnd { kind: TraversalKind },
    LedgeGrabbed { point: Vec3, normal: Vec3 }, LedgeReleased, Shimmy { dir: f32 }, WallRunStart { side: Side, normal: Vec3 }, WallRunEnd { reason: WallEnd },
    WallJumped { normal: Vec3 }, WallClimbStart, LadderEnter, LadderExit, Roll, Respawned,
    AirDashStart { dir: Vec3, charges_left: u8 }, AirDashEnd { reason: DashEnd }, BoostPad { strength: f32 },
    Custom { id: u16, a: f32 } }            // game moves emit these; audio bank keys Custom0..Custom7
pub enum DashEnd { Finished, WallAttach, Bump, Ledge, Ground, Ceiling }
pub enum WallEnd { Jump, Timeout, Fell, WallLost, Grounded, Released, Dash }
pub type MoveEvents = EventBuf<MovementEvent, 128>;   // fixed capacity; overflow dropped and counted, never allocates

pub fn tick_all<M: MoveSet>(ctx: &mut Ctx);    // queries Controller<M> + Transform, writes Transform, LocomotionPose, events
~~~

## Responsibilities
- Transition priority, per-move physics, timers, events: exactly `movement.md`. The runtime (`character.md`) does the ORDER walk, the momentum rules, the mode bookkeeping and the events.
- One fn per move (`Move::step`), the Unreal `Phys*` pattern.
- Dash charge refills live in `ParkourLocal` and are set by `enter`/`step` of Ground, WallRun, WallJump, Ledge, Ladder.
- Boost pads are not a move: the sensor pass in `tick_all` applies the impulse (`movement.md` §5.16) before the transition walk.

## Overriding and extending (how a game uses this)
| Want | Do |
|---|---|
| Different numbers | edit the profile (`profiles/feel.ron`): overrides only |
| A different wall run | write `MyWallRun: Move` in the game crate; put it in the game's `moveset!` instead of `parkour::WallRun` (same `ModeTag` name keeps the momentum table valid) |
| A new move (grapple) | `Grapple: Move` in the game crate, add to `moves` and `order` |
| Drop a move | omit it from `moves`/`order`; moves that name it in `Forced` flows must be omitted too (compile error from the macro) |
| A different order | change `order` |
Example in `games/test-a16277/src/moves.rs`: `moveset! { pub struct TestSet { tun = GameTun; local = GameLocal; moves { ..parkour::DEFAULT_MOVES, Rail } order [ ..parkour::DEFAULT_ORDER_HEAD, Rail, ..parkour::DEFAULT_ORDER_TAIL ] } }` (the `..` splice is macro sugar; `Rail` is the STRETCH move).

## Invariants
- `tick` is deterministic: depends only on (Controller, MoveIntent, Profile, PhysicsWorld, dt).
- Every transition emits at least one event; `mode_time` resets on change.
- `Profile` hot-swaps between ticks only.
- No `Box<dyn>`, `String`, `Vec` in any move state or event.

## Left out
AI/NPC use of the parkour moveset (enemies get their own moveset on `Controller<M>`, D37, R-166). Networking/prediction, swimming, corner wrap on ledges, moving platforms, rails (STRETCH, sketched in movement.md §5.17).

## Performance & memory
- **Hot path:** `tick` (once per tick): ORDER walk, the active move's `step`, Detect queries. Detection runs only when its entry conditions pass, so a plain run costs about 5-8 queries; a curved wall run ≤ 8 (≤ 4 for the re-probe); a dash ≤ 6.
- **Allocation policy:** zero. Events go to MoveEvents (EventBuf<_, 128>); detection returns Option<Plan> (Copy); Curve is an inline Copy enum; the profile is borrowed (&Profile), never cloned in the tick; hot-swap assigns between ticks. No String in Mode, events or timers. `MoveSet` is static dispatch (no vtable).
- **Data layout:** Mode is a Copy enum (<= 112 B, asserted; largest state is Traversal), Controller <= 512 B, MovementEvent <= 48 B (asserted; `Custom` is 8 B payload), MoveIntent about 56 B, DashState 32 B, WallRunState 56 B. One entity, so layout aims at readable and small, not SoA. Hot fields (mode, velocity, facing, ground, timers) come first.
- **Budget share:** T3 = 0.10 ms per tick (logic) + its share of T4 (<= 64 queries). Targets: parkour_tick <= 50 µs median (walk/run), <= 80 µs on a curved wall run, vault detection <= 80 µs, dash step <= 40 µs.
- **Measured by:** bench parkour_tick (walk, run, vault detect, wall run flat, wall run curved, dash, ledge), scope parkour.tick, QueryStats per scenario, size asserts, alloc harness over every scenario and the 10-minute bot.
