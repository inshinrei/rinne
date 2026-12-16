# module: animation (seam + skeletal basics)

Layer L3. Depends on: assets, world, character (LocomotionPose, MovementEvent). Status: APPROVED 2026-12-14 (see decisions.md); **0.4 adds Part 3, the feel bridge (lean, hand/foot IK, flourish slots), scoped by D23; **0.5: player model handoff, timing and spec in [character-model.md](../character-model.md) (import check R-096)**; **0.6: D28 hero budget 40k tris, normal map, cutout hair**; **0.10 (D34): `MAX_JOINTS` = 128 for spring-bone hair, see [hair.md](hair.md) (R-160)**; `AnimBridge` is the animation-bridge events layer named in D22.** Signatures are sketches (no bodies).


## Part 1 — the seam (milestone)
```rust
/// Written by parkour every tick, interpolated by nothing (read the latest). Component on the character.
#[derive(Clone, Copy, Debug, Default)]
pub struct LocomotionPose {
    pub mode: ModeTag, pub stance: StanceTag, pub velocity: Vec3, pub local_velocity: Vec3, pub speed01: f32,
    pub grounded: bool, pub ground_normal: Vec3, pub facing: Vec3, pub wall: Option<(Side, Vec3)>,
    pub ledge: Option<Vec3>, pub traversal: Option<(TraversalKind, f32 /*progress 0..1*/)>, pub balance: f32, pub mode_time: f32,
    pub hand_targets: [Option<Vec3>; 2],   // IK targets for vault/ledge/bar (consumed by Part 3)
    // 0.4:
    pub dash: Option<(Vec3 /*dir*/, f32 /*progress 0..1*/)>, pub wall_normal: Vec3 /*smoothed, curved walls*/,
    pub heading_rate: f32 /*deg/s of velocity direction*/, pub lateral_accel: f32 /*m/s², signed, + right*/, pub airtime_predicted: f32 /*s until ground at current v, 0 if grounded or unknown*/,
}
pub trait CharacterAnimator {          // implemented later by the game or by Animator below
    fn on_event(&mut self, e: &MovementEvent);
    fn update(&mut self, pose: &LocomotionPose, dt: f32);
}
pub struct PlaceholderVisual;          // milestone impl: squash capsule on land, tilt on wall run, colour by mode
pub enum Visual { Placeholder(PlaceholderVisual), Skinned(SkinnedVisual) }   // enum dispatch; the game holds a Visual, not a Box<dyn CharacterAnimator>
```
Swap-in rule: the character entity has `Character` + `LocomotionPose` (sim) and a *visual child* entity (capsule mesh now, skinned glTF later). Replacing the model = replacing the child + the `CharacterAnimator` impl. Sim never changes.

## Part 2 — skeletal playback (post-milestone phase 9)
```rust
pub const MAX_JOINTS: usize = 128;     // D34: <= 128 joints (was 64); JointId stays u8
pub struct Skin { pub parents: Vec<u16> /* u16::MAX = root */, pub inverse_bind: Vec<Mat4>, pub rest: Vec<Transform>,
                  pub names: Box<JointNames> /* cold: setup-time lookup only */ }   // topo-sorted, len <= MAX_JOINTS
pub struct AnimClip { pub name: String, pub duration: f32, pub tracks: Vec<JointTrack>, pub root_motion: Option<Track<Vec3>> }
pub struct JointTrack { pub joint: u16, pub t: Track<Vec3>, pub r: Track<Quat>, pub s: Track<Vec3> }
pub struct Track<T> { pub times: Vec<f32>, pub values: Vec<T>, pub interp: Interp }   // Step | Linear (Cubic later)
pub struct Animator { pub skin: Handle<Skin>, pub clips: Vec<Handle<AnimClip>>,  // component; ClipId indexes clips
                      pub current: Playing, pub previous: Option<(Playing, f32 /*fade left*/, f32 /*fade total*/)>,
                      pub palette: Vec<Mat4> /* len = joints; allocated at spawn, never resized */ }
#[derive(Copy, Clone, Eq, PartialEq)] pub struct ClipId(u16);    // resolved once at setup from a name
#[derive(Copy, Clone, Eq, PartialEq)] pub struct JointId(u8);
pub struct AnimScratch { local: [Transform; MAX_JOINTS], global: [Mat4; MAX_JOINTS] }   // about 13 KiB at 128 joints (was about 7 KiB at 64), one per engine, reused by every animator
pub struct Playing { pub clip: Handle<AnimClip>, pub time: f32, pub speed: f32, pub looping: bool }
impl Animator { pub fn play(&mut self, clip: ClipId, crossfade: f32); pub fn set_speed(&mut self, s: f32);
                pub fn clip_id(&self, assets: &Assets, name: &str) -> Option<ClipId>;     // setup only
                pub fn joint_world(&self, j: JointId) -> Option<Mat4>; }
pub fn advance(world: &mut World, assets: &Assets, dt: f32, scratch: &mut AnimScratch);   // sample → blend 2 → global → palette = global * inverse_bind, written in place
pub struct RootMotionCurve { /* clip root track warped so its end lands on the detected ledge point */ }   // impl TraversalCurve
```
- GPU skinning: `lit_skinned.wgsl`, 4 joints/vertex, palette in a storage buffer; `DrawItem.palette_base` offset into the palette ring (NO_SKIN when unskinned). **0.6 (D28):** the skinned vertex is 48 B and carries a tangent; variants `lit_skinned_normal` (normal map) and `lit_skinned_cutout` (hair cards, alpha test + alpha-to-coverage, two-sided) are render pipelines picked per material (render.md §Hero character). Skinning itself is unchanged: the tangent is skinned as a direction with the same blend.
- Test assets: Khronos glTF-Sample-Assets (CesiumMan, Fox) — https://github.com/KhronosGroup/glTF-Sample-Assets.
- Player model: described by `assets/character.ron` (model path, bone map, clip map), so swapping the stand-in for Ivan's model is a data change. Spec, clip list and validator: [character-model.md](../character-model.md). Not needed before P9; wanted by R-095; needed for a meaningful R-129 and R-142.

## Part 3 — feel bridge (0.4, D22/D23): events → cues, lean, IK, flourishes
The "animation bridge" turns movement events and the pose into presentation cues. It never feeds sim (S10 stays: replay hash identical with Placeholder and Skinned). Closed enums, fixed arrays, no `Box<dyn>`.
~~~rust
pub struct AnimBridge { cfg: AnimTun, st: BridgeState }               // cfg from the profile (anim group); st is ~200 B, Copy-like
#[derive(Copy, Clone)] pub enum FlourishSlot { JumpFlip, DashTwist, VaultFlip, WallExitSpin, RollIn }   // closed set; more slots = new variants
#[derive(Copy, Clone)] pub struct Flourish { pub slot: FlourishSlot, pub t: f32, pub dur: f32, pub axis: Vec3, pub turns: f32 }   // rotation curve on the visual root, hides a transition
#[derive(Copy, Clone)] pub enum IkChain { HandL, HandR, FootL, FootR }
#[derive(Copy, Clone)] pub struct IkGoal { pub chain: IkChain, pub target: Vec3, pub normal: Vec3, pub weight: f32 }   // weight eased, 0 = off
#[derive(Copy, Clone, Default)] pub struct AnimOut { pub clip: Option<(ClipId, f32 /*crossfade*/)>, pub lean: Vec2 /*pitch, roll rad*/,
                                           pub flourish: Option<Flourish>, pub ik: [Option<IkGoal>; 4], pub root_pitch: f32 }
impl AnimBridge {
    pub fn on_event(&mut self, e: &MovementEvent, pose: &LocomotionPose, rng: &mut Rng32);   // picks flourishes (presentation RNG, never sim RNG)
    pub fn update(&mut self, pose: &LocomotionPose, dt: f32, out: &mut AnimOut);            // lean, IK goals, flourish progress
}
pub struct AnimTun { pub blend_time: f32 /*0.12*/, pub lean_max_deg: f32 /*15*/, pub lean_omega: f32 /*10*/, pub flip_min_airtime: f32 /*0.7*/,
                     pub hand_ik_blend: f32 /*0.08*/, pub foot_ik_wall: bool, pub flourishes: [FlourishRule; 8] }
pub struct FlourishRule { pub on: Trigger, pub slot: FlourishSlot, pub min_speed: f32, pub min_airtime: f32, pub chance: f32 /*0..1, presentation RNG*/ }
pub enum Trigger { Jumped, AirDashStart, TraversalVault, WallRunEndJump, Landed(LandKind), None }
// IK solve (analytic two-bone, no iteration): fn solve_two_bone(root: Vec3, mid_len: f32, tip_len: f32, goal: Vec3, pole: Vec3) -> (Quat, Quat)
// Skinned: Animator applies AnimOut after sampling: lean on spine joints, IK on the chains, flourish as a rotation on the root.
// Placeholder: lean tilts the capsule, flourish rotates the visual child, IK goals are drawn as debug spheres.
~~~
- **Lean:** `pitch = clamp(−lateral_accel · k_a, ±lean_max)`, `roll = clamp(heading_rate · k_h, ±lean_max)`, critically damped at `lean_omega`. Cosmetic.
- **Hand IK:** goals from `pose.hand_targets` (ledge point, vault top, bar later), blended in/out over `hand_ik_blend`. **Foot IK:** on a wall run, both feet target the wall plane (`pose.wall_normal`, `pose.wall`) alternating by stride; on ground, foot IK is off in the milestone (flat boxes). No physics queries: goals come from the plane in the pose (`wall_normal`, wall point), so IK adds 0 queries.
- **Flourishes** are chosen on events by `FlourishRule` (a jump with `airtime_predicted ≥ flip_min_airtime` plays JumpFlip; AirDashStart → DashTwist; a vault → VaultFlip; a wall run ended by a jump → WallExitSpin; a rolled landing → RollIn). They are procedural rotations of the visual root until Models delivers clips (N-E08); then a slot can name a `ClipId` instead.
- **Blend:** every clip change uses `blend_time` (0.12 s) crossfade; flourishes overlay and fade out over their last 20 %.

## Combat clips (0.20, D37)
Combat windows are sim-side frame tables (`combat.ron`), never clip events, so S10 holds. Clips are authored to the tables and time-warped so the contact pose lands on the first active frame. While `Hitstop` is frozen the animator pauses clip time (presentation). Combat lunges are procedural; clip root motion stays traversal-only. The deathblow is a snap over 4 frames plus two authored clips.

## Left out
Anim graph/state machine, blend spaces, additive layers, general IK solver (only the 4 two-bone chains), retargeting, morph targets.

## Performance & memory
- **Hot path:** Part 1: LocomotionPose copy per tick, CharacterAnimator::on_event per event. Part 2: advance once per frame per skinned character: sample 2 clips x joints x (T, R, S), blend, walk the parent array, multiply by inverse bind.
- **Allocation policy:** zero in advance. Palettes are allocated once at spawn (len = joint count); temporaries live in AnimScratch (fixed arrays, MAX_JOINTS = 128 since D34); clip lookup by name happens at setup (ClipId), never per frame; no Box<dyn CharacterAnimator> (Visual enum); animation never feeds sim (S10), so it may later move to a worker (performance.md §6 J1).
- **Data layout:** Track<T> is SoA already (times[], values[]); sampling uses partition_point on times (about 8 steps for 300 keys). Skin keeps parents/inverse_bind/rest as parallel Vecs; joint names are a cold boxed table. Joints are topologically sorted so the global pass is one forward loop over contiguous arrays. Palette is 64 B per joint (8 KiB per character at 128 joints; was 4 KiB at 64), uploaded into the palette ring.
- **Budget share:** F3 = 0.13 ms per frame for one character of up to 128 joints (budgeted at 64; the joint cap rose in D34 and F3 is unchanged until measured) with 2 clips plus the feel bridge (target about 0.07 ms; was 0.10, +0.03 in 0.4, see performance.md §2.2); placeholder visual 0.01 ms. Cap 8 skinned characters.
- **0.4 (Part 3):** `AnimBridge::update` + four analytic two-bone solves + lean ≈ 0.02 ms per character (included in F3 = 0.13 ms; bench `anim_bridge`); `AnimOut` is Copy (≈ 140 B) and lives on the stack; `AnimTun.flourishes` is a fixed array (no Vec). IK adds 0 physics queries (goals are analytic from the pose).
- **0.10 (D34):** spring-bone hair (R-160) runs after `advance` samples and applies IK, writes hair joint local rotations, and is counted in F3 (≤ 20 µs for 40 bones). Types and step: [hair.md](hair.md).
- **Measured by:** bench anim_advance_64 and anim_bridge, scope frame.anim, alloc harness (headless animation step on CesiumMan with IK on), test that sim trace hash is identical with Placeholder vs Skinned visual (S10).
