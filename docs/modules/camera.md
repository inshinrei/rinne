# module: camera

Layer L2. Depends on: world, render (CameraView), physics (spring-arm cast), character (LocomotionPose, events). Status: APPROVED 2026-12-14 (see decisions.md); **0.4 adds the feel layer (elastic lag, FOV kicks, wall-run roll, tight pull-in, impact shake), scoped by D23.** Signatures below the shipped note are still sketches.

R-023 ships mouse look on `CameraRig`. `from_rotation` reads `rot * -Z`. `rotation` is yaw about +Y, then pitch about +X. Yaw 0 and pitch 0 look down -Z. `apply_look` turns `0.002` radians per pixel of `frame_view().look_delta`, which already includes sensitivity and invert-y. Mouse right looks toward `forward × up`. Mouse down looks down. Pitch clamps at ±89°. After each step, yaw wraps into `[-PI, PI)`.

R-024 adds `ThirdPersonParams` and `target: Option<Entity>` and stores the one rig on the world. `size_of::<CameraRig>()` is 36. The rig is not on `Ctx`, and the loop does not keep a copy. `ensure` spawns `CameraRig::from_rotation` of the current view only when the world has no rig. `aim` turns that rig and returns yaw and pitch for the latch. `update_camera` writes `CameraView.rot` from the rig. When the target has a position, the eye is `pivot - forward * distance + right * shoulder`, where `pivot` is the position plus `pivot_offset`, `forward` is `rot * -Z`, and `right` is `rot * +X`. Defaults are distance 4 m, pivot offset `(0, 1.5, 0)`, and shoulder 0.4. Yaw 0 and pitch 0 with a target at the origin put the eye at `(0.4, 1.5, 4.0)`. A static target, or a target with no `PrevTransform`, uses the `GlobalTransform` translation, then `Transform.pos`. An unparented dynamic target uses `interpolated` at `alpha`. A parented dynamic target uses the global translation. No rig leaves the view unchanged. No target, or a dead entity, leaves the eye unchanged and still writes `rot`. Fov, near, and far stay on `CameraView`. After one warmup, `aim` and `update_camera` allocate 0. `CameraMode`, first person, fly, the feel layer, and the spring-arm cast stay later. Desktop `modules/camera.md` had no spec delta beyond the R-023 shipped note and a `proposals/` link, which was not copied. Desktop was not edited.

## Types
~~~rust
pub enum CameraMode { ThirdPerson, FirstPerson, Fly }
pub struct CameraRig {                       // component on the camera entity
    pub mode: CameraMode, pub target: Option<Entity>,
    pub yaw: f32, pub pitch: f32,            // owned here, fed to input latch
    pub tp: ThirdPersonParams, pub fp: FirstPersonParams, pub fly_speed: f32,
    pub feel: FeelState,                     // 0.4: spring state, copy-sized
    arm_len: f32,                            // current (after collision), smoothed
}
pub struct ThirdPersonParams { pub distance: f32 /*4.0; feel 3.5*/, pub pivot_offset: Vec3 /*(0,1.5,0); feel (0,1.7,0)*/, pub shoulder: f32 /*0.4; feel 0*/,
                               pub probe_radius: f32 /*0.2; feel 0.15*/, pub pitch_limits: (f32, f32), pub pitch_default: f32 /*feel -12°*/, pub fov: f32 /*70°; feel 75°*/, pub lag: f32 }
pub struct FirstPersonParams { pub fov: f32 /*90°*/, pub head_bob: f32 /*0 default*/, pub crouch_lerp: f32 }

// ---- 0.4 feel layer (all in the profile's `camera` group; presentation only, never feeds sim) ----
#[derive(Serialize, Deserialize, Clone, Copy)] #[serde(default)]
pub struct CameraFeel { pub follow_omega_xz: f32 /*12*/, pub follow_omega_y: f32 /*8*/, pub lag_max: f32 /*1.5 m*/,
    pub fov_per_speed: f32 /*2.7 deg per m/s above run speed*/, pub fov_speed_max: f32 /*+8°*/, pub fov_omega: f32 /*10*/, pub kick: FovKicks,
    pub wallrun_roll: f32 /*14°*/, pub roll_attack_omega: f32 /*14*/, pub roll_release_omega: f32 /*8*/, pub roll_sign: f32 /*+1: head away from wall (D25, approved); verify vs clip 02 0:05-0:08 in R-126/R-142; a flip is a data change*/,
    pub arm_ease_out: f32 /*0.35 s*/, pub min_arm: f32 /*1.2 m*/, pub shake: ShakeTun }
pub struct FovKicks { pub dash: f32 /*+10°*/, pub pad: f32 /*+12°*/, pub bar_exit: f32 /*+6°, STRETCH*/, pub decay: f32 /*~0.25 s*/ }
pub struct ShakeTun { pub land_min_impact: f32 /*9 m/s*/, pub land_gain: f32, pub pad_trauma: f32 /*0.25*/, pub max_angle: f32 /*1.5°*/, pub max_offset: f32 /*0.04 m*/, pub decay: f32 /*1.6 per s*/ }
#[derive(Copy, Clone, Default)] pub struct FeelState { pivot: Vec3, pivot_v: Vec3, fov_extra: f32, fov_v: f32, kick: f32, roll: f32, roll_v: f32, trauma: f32, noise_t: f32 }   // ~72 B

/// Exact critically damped spring step (no stability limit on dt): x' = target + (d + (v + omega*d) * dt) * exp(-omega * dt), d = x - target.
pub fn spring(x: &mut f32, v: &mut f32, target: f32, omega: f32, dt: f32);
pub fn spring3(x: &mut Vec3, v: &mut Vec3, target: Vec3, omega_xz: f32, omega_y: f32, dt: f32);

pub fn update_camera(world: &mut World, q: &mut Queries<'_>, input: &FrameInput, time: &Time, events: &[MovementEvent], out: &mut CameraView);
~~~

## Responsibilities
- Reads the target's interpolated transform + `CharacterView` (eye height, mode) and `LocomotionPose` from world; writes `RenderApi.camera`.
- Spring arm: sphere cast pivot → desired eye; **pull in at once on a hit** (no lag: never see through a wall), ease out over `arm_ease_out`; never shorter than `min_arm`. We do not fade the character when the arm is that short, so test corridors are ≥ 3 m wide (game.md).
- **Elastic lag (0.4):** the pivot is `spring3`-followed toward the character's interpolated pivot point with `follow_omega_xz/_y`; steady-state offset at speed v is about 2v/ω (1.3 m at 8 m/s), clamped to `lag_max`. The offset is subtracted from the look target so the character drifts off-centre and catches up.
- **FOV (0.4):** `fov = base + fov_extra`, where the target of `fov_extra` is `min(fov_speed_max, fov_per_speed · max(0, speed − run_speed)) + kick`, springed with `fov_omega`. `kick` is set by events (AirDashStart +dash, BoostPad +pad, later rail exits) and decays exponentially. Total clamp +18°.
- **Roll (0.4):** target roll = `roll_sign · wallrun_roll · side` while `pose.mode == WallRun` (side = ±1), else 0; springed with `roll_attack_omega` / `roll_release_omega`. Applied as rotation about the view forward axis; applies to third and first person. (Replaces the FP-only ±8° note.)
- **Shake (0.4):** `trauma` in 0..1 from Landed (impact ≥ `land_min_impact`) and BoostPad; offset and angle = `max · trauma² · noise(noise_t)` from a fixed 256-entry table; trauma decays at `decay` per s. No RNG, no allocation.
- FP: eye at feet + eye height (smoothed on crouch).
- Fly: noclip debug cam; sim keeps running or paused. No feel layer.

## Invariants
- Camera never writes sim state. Only yaw/pitch flow back through `Input::latch`.
- Feel effects are presentation: removing them (all gains 0) must not change a replay hash.
- The pull-in query count stays at exactly 1 shape cast per frame.

## Left out
Cinematic cameras, per-zone camera volumes, camera look-ahead on aiming. (Lock-on moved into scope by D37, 2026-12-16: see below.)

## Lock-on (0.20, D37)
- Reads `world::TargetLock` (written by `combat::update_lock` in sim, replay-exact); never writes it. Only yaw/pitch flow back through `Input::latch`, as before.
- Framing blends inside the ThirdPerson rig: exploring 3.5 m / −12° / FOV 75 ↔ locked 4.5 m / −15° / FOV 70, with three springs at `lock_omega` (≈ 6/s). Yaw target = direction to a point 40 % of the way from player to target chest height. FOV kicks, roll, shake and elastic lag stay on top; spring-arm pull-in is unchanged (1 sphere cast per frame).
- `LockFraming { explore, locked, lock_omega, aim_bias }` lives in `CameraFeel`. The HUD dot uses `game_ui::project()` on the target chest point.
- Cost: F2 +0.005 ms; no extra camera query. Spec: proposals/combat.md (kept outside the repo) §5.

## Performance & memory
- **Hot path:** update_camera once per frame: one sphere cast (spring arm) plus ~5 scalar springs, one noise lookup and a quaternion compose.
- **Allocation policy:** zero. Uses the physics Queries scratch; writes into the caller's CameraView; the noise table is a `const [f32; 256]`; events are read as a slice.
- **Data layout:** CameraRig is one component on one entity (about 300 B with FeelState and CameraFeel); no SoA concern.
- **Budget share:** part of F2: <= 0.05 ms per frame (0.4: was 0.03; 1 query at <= 5 µs + springs about 0.5 µs).
- **Measured by:** scope frame.update, QueryStats (camera adds exactly 1 shape cast per frame; asserted in a test), unit tests for the spring (converges, no overshoot, dt-independent within 1 %), alloc harness frame test.
