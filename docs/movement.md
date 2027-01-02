# Movement spec — the parkour moveset

Status: **APPROVED 2026-12-14** (see decisions.md); **0.4 additions 2026-12-14: air dash (§5.15), boost pad (§5.16), wall-run feel + curved walls (§5.9), momentum rules (§4.1), rail family sketch (§5.17, STRETCH)**, scoped by D23. Types live in `modules/character.md` (motor, ground, Move/MoveSet runtime, D22) and `modules/parkour.md` (the default moveset). Units: m, s, m/s, m/s², degrees in tables. Y-up. Defaults are starting points to tune live. The values in §7 are the **engine defaults**; the reference-feel overrides live in `feel.md` and `profiles/feel.ron`.

## 1. Body

| Name | Default | Notes |
|---|---|---|
| `radius` | 0.35 m | capsule radius |
| `height_stand` | 1.80 m | total capsule height |
| `height_crouch` | 1.00 m | crouch and slide |
| `eye_stand` / `eye_crouch` | 1.65 / 0.90 m | FP camera, above feet |
| `hand_height` | 1.95 m | reach point above feet when hanging/grabbing (arms up ≈ +0.15 above head) |
| `skin` | 0.02 m | Rapier `offset` / Godot `safe_margin` |

Position = **feet** (capsule bottom). Crouch shrinks the capsule from the top; feet stay put.

## 2. Tick order (one fixed step)
1. Read `InputFrame` → `MoveIntent { wish_dir (world, from look_yaw), wish_mag, jump_pressed, jump_held, crouch_pressed, crouch_held, sprint_held, interact_pressed }`. Update jump buffer timer.
2. `GroundInfo` from last motor result (Source `CategorizePosition`).
3. **Transition check** in fixed priority (first match wins; each guarded by mode + cooldown):
   Ladder → LedgeGrab → Mantle → Vault → WallClimb → WallRun → WallJump → **AirDash** → Jump → Slide → Crouch/Stand. (Rail, STRETCH, slots in after LedgeGrab.) Each entry is a `Move::enter` in a `MoveSet` (D22); the order is the set's `ORDER` list.
4. Run the current mode's physics fn → desired displacement (or curve sample).
5. `Motor::move_and_slide` (skipped in curve-driven Traversal except for a validation overlap).
6. Post: ground probe + snap, landing detection, timers, emit `MovementEvent`s, write `LocomotionPose`.

R-042 (main `3c35859`, PR #39) ships the collide-and-slide motor: it returns position, velocity, and up to two recorded plane hits. R-043 (main `ac29654`, PR #40) adds `probe_ground`, `snap_to_ground`, and the slope limit on that motor. A face is ground when its normal clears the cosine and the perch test passes. The shipped perch test drops the downhill part of the offset first. `snap_to_ground` returns the feet and the `GroundInfo` from one probe. A negative `y` on a walkable plane is dropped when the horizontal wish is not zero, and a floor plus a lower ramp the horizontal motion opposes clips against the ramp. `(0, -0.5, 4)`, `(0, -5, 4)`, and `(0, -10, 4)` climb 20°, 40°, and 46°, and stop at 47°. A floor and a wall still stop `(0, -0.5, 4)`. R-044 adds the step. A grounded walk onto a lip of at most 0.35 m sweeps up, forward, and down, and keeps the horizontal speed. A short tick moves forward by at most that tick's wish. A call whose wish covers the lip still lands on it. The same walk at 60 Hz and at 120 Hz climbs that lip and stops at 0.40 m. A 0.40 m lip stops the walk. `Step::NONE` and an airborne body do not step. R-045 ships depenetration, the safe-position ring, `kill_y`, and Reset on `tick_recover`. A shallow spawn ejects within 3 ticks. The parkour tick does not call the motor, the probe, or `tick_recover` yet. A deep spawn whose capsule core is inside a solid stays open. See `modules/character.md`.

## 3. State machine

~~~mermaid
stateDiagram-v2
    [*] --> Grounded
    state Grounded {
        [*] --> Stand
        Stand --> Crouch: crouch held
        Crouch --> Stand: released + headroom
        Stand --> Slide: crouch pressed & speed ≥ slide_min_entry
        Slide --> Crouch: speed < slide_exit_speed or timeout
        Slide --> Stand: crouch released + headroom & speed < slide_exit_speed
    }
    Grounded --> Airborne: jump / walked off (coyote starts)
    Airborne --> Grounded: ground hit (Landed event)
    Airborne --> LedgeHang: ledge in grab window
    Airborne --> WallRun: side wall + speed
    Airborne --> Dash: dash pressed, charge, cooldown ok
    Dash --> Airborne: time up (exit_speed floor)
    Dash --> WallRun: wall within attach angle
    Dash --> LedgeHang: ledge in grab window at the end
    Dash --> Airborne: blocked by wall (bump)
    Airborne --> WallClimb: wall ahead + run-up
    Grounded --> WallClimb: jump into wall, sprinting
    Airborne --> Traversal: mantle ledge in reach
    Grounded --> Traversal: vault / mantle
    WallRun --> Airborne: jump (wall jump) / timeout / fall exit / wall ends
    WallRun --> Dash: dash pressed (charge refilled on entry)
    WallRun --> Grounded: ground hit
    WallClimb --> LedgeHang: ledge found
    WallClimb --> Airborne: timeout / jump (kick-off)
    LedgeHang --> Traversal: climb up (headroom)
    LedgeHang --> Airborne: drop / jump back
    Grounded --> Ladder: enter ladder volume facing it
    Airborne --> Ladder: enter ladder volume facing it
    Ladder --> Traversal: reach top (mantle off)
    Ladder --> Airborne: jump off / slide off bottom
    Ladder --> Grounded: climb down to floor
    Traversal --> Grounded: curve done, ground
    Traversal --> Airborne: curve done, no ground
~~~

Sprint is a Grounded flag (`sprint_held && wish forward within sprint_cone`), not a state. Beam is a Grounded modifier from a surface tag.

## 4. Ground model (Quake/Source)
- Accelerate: `add = clamp(wishspeed - dot(v, wishdir), 0, accel * wishspeed * dt)`; `v += wishdir * add` (`PM_Accelerate`).
- Friction (grounded, not sliding): `drop = max(speed, stop_speed) * friction * dt`; `v *= max(speed - drop, 0) / speed`.
- Velocity is projected onto the ground plane each tick (no launch off crests unless `speed > crest_launch_speed`).
- Air: same accelerate with `air_accel` and `wishspeed = min(wishspeed, air_wish_cap)` (Quake air strafing; set cap = 0 to disable).

### 4.1 Momentum and heading (0.4)
- **Momentum = horizontal velocity.** There is no separate resource. Every mode change goes through one `Momentum` rule (`Keep`, `Scale(k)`, `Floor(v)`, `Cap(v)`, `Redirect{dir}`, `Set(v)`) looked up in the profile's transition table (`character.md`, `feel.md` §3). Default `Keep`. Moves never scale speed ad hoc.
- **Heading turn limit (ground):** above `heading_turn_min_speed` the velocity direction rotates toward `wish_dir` by at most `heading_turn_rate · dt`; the magnitude is untouched by the rotation (then `PM_Accelerate` applies). Gives a turn arc of radius ≈ v / ω instead of a pivot. Set the rate to 0 (= off) for the Quake feel.
- **Air steer:** while airborne the velocity direction rotates toward `wish_dir` at `air_turn_rate`, magnitude kept; `air_accel` / `air_wish_cap` still apply as before.
- **Overspeed decay:** horizontal speed above `run speed` (sprint_speed) bleeds at `ground.overspeed_decay` (grounded) or `air.overspeed_decay` (airborne, normal modes only). Never applied in Slide, Roll, Vault, Dash, WallRun or Rail. Above `momentum.hard_cap` speed is clamped (safety).
- `auto_run`: when true, `wishspeed` is the run speed whenever `wish_mag ≥ 0.5`, else the walk speed scaled by `wish_mag`; the sprint button is ignored.

## 5. Moves

Each move: **Entry** · **Detection** (exact queries; origin = feet `p`, forward `f` = horizontal wish dir or facing if no input, up `u`) · **Behaviour** · **Exit**.

### 5.1 Walk / Sprint / Idle
- Entry: Grounded.Stand. Sprint when `sprint_held` and `dot(wish_dir, facing) ≥ cos(sprint_cone)`.
- Behaviour: §4 with `wishspeed = walk_speed | sprint_speed | beam_speed`. Facing turns toward wish dir at `turn_rate` (third person); FP: facing = look_yaw.
- Events: `Footstep{foot}` every `stride_len` meters travelled (seam for audio/anim).

### 5.2 Crouch
- Entry: `crouch_held` in Grounded.Stand and speed < `slide_min_entry` or not sprinting.
- Behaviour: capsule height lerps to `height_crouch` over `crouch_time` (instant shrink for collision, visual lerp). Speed `crouch_speed`.
- Exit: crouch released **and** headroom: capsule overlap at `height_stand` at `p` (shrunk by skin) is empty. Otherwise stay crouched (auto-crouch under low ceilings).
- Airborne crouch: tucks legs: capsule shrinks from the **bottom** (feet move up by Δh) — helps clear vault-height obstacles. Re-expands on landing only if headroom.

### 5.3 Slide
- Entry: Grounded, horizontal speed ≥ `slide_min_entry`, `crouch_pressed` (edge), slide cooldown elapsed. Also on landing with crouch held and speed ≥ `slide_min_entry`.
- Behaviour: v += `slide_boost` along v (cap `slide_max_speed`); friction = `slide_friction`; steering = `slide_steer` (rad/s turning of v); on slopes add `g * sin(slope)` downhill. Capsule at crouch height.
- Exit: speed < `slide_exit_speed` → Crouch (or Stand if crouch released and headroom); jump → Jump keeps slide speed (slide-jump); duration > `slide_max_time` on flat ground (downhill unlimited).
- Events: `SlideStart`, `SlideEnd`.

### 5.4 Jump (coyote + buffer + variable height)
- Derived: `g = 2 * jump_height / t_apex²`, `v0 = 2 * jump_height / t_apex` (GDC "Better Jump"). With defaults 1.25 m / 0.38 s → g ≈ 17.3 m/s², v0 ≈ 6.58 m/s. `gravity` is not a free tunable; it's derived.
- Entry: `jump_buffer_t > 0` (set to `jump_buffer` on press, counts down) **and** (Grounded or `coyote_t > 0`) **and** headroom (no ceiling hit in a `v0*dt` cast).
- Behaviour: `v.y = v0` (+ ground velocity, 0 for now); horizontal keeps speed; sprint jump adds nothing (speed is already higher). Consume buffer and coyote.
- Variable height: while rising, if `!jump_held` apply `g * jump_cut_gravity_mult`.
- Falling: `g * fall_gravity_mult` when `v.y < 0`; clamp `v.y ≥ -max_fall_speed`.
- Apex hang (0.4): while `|v.y| < apex_band`, gravity is scaled by `apex_gravity_scale` (1.0 = off). Adds ≈ +0.05 m and +0.12 s at the reference values.
- Ceiling: on a hit with normal.y < -0.7 while rising, `v.y = 0`.

### 5.5 Fall / Landing
- Coyote: on leaving ground without jumping, `coyote_t = coyote_time`.
- Landing classified by impact `vy = -v.y` at touchdown:
  - `vy < land_soft_max`: Soft. No penalty.
  - `vy ≥ land_hard_min`: Hard. `land_hard_time` of speed × `land_hard_speed_mult`, no jump.
  - Roll: landing with impact ≥ `roll_min_impact` and `crouch_pressed` within `roll_window` before touchdown → no penalty, keep `roll_speed_keep` (engine 0.8, reference 1.0) of horizontal speed, `Roll` event, crouch capsule for `roll_time`. At the end of the roll the character pops up into the run (Grounded, stand) with the momentum rule `Keep`; if `wish_mag > 0` it never drops below run speed × `roll_speed_keep`. Impacts between soft_max and hard_min need no roll but may use one.
- Events: `Landed{ impact_speed, kind }`.

### 5.6 Vault (low obstacle, hop over)
- Entry: Grounded, horizontal speed ≥ `vault_min_speed`, moving into obstacle (`dot(v_h, -n) > 0.7`), jump pressed (or auto if `vault_auto`).
- Detection:
  1. Wall probe: sphere cast radius `radius*0.9` from `p + u*0.3` along `f`, distance `vault_reach` (0.6 m). Hit point `h`, normal `n` with `|n.y| < 0.3`.
  2. Top: ray down from `h - n*0.05 + u*(vault_max_h + 0.1)`, length `vault_max_h + 0.1`. Top height `t = hit.y - p.y` ∈ [`vault_min_h`, `vault_max_h`], hit normal.y ≥ cos(slope_limit).
  3. Depth: ray down from `h - n*(vault_max_depth + radius)` at same start height. Must hit lower than `t - 0.3` or miss (= thin obstacle). Else → Mantle instead.
  4. Landing: capsule overlap (crouch height) at `h - n*(depth + radius + 0.1)` dropped to the floor via down cast (≤ 2 m). Must be free.
  5. Clearance: capsule cast (crouch height) along the arc's top segment at `t + 0.05` must not hit.
- Behaviour: Traversal with curve `Vault`: 3 control points (start, over-top at `t + 0.1`, landing), duration `vault_time` (scaled by `1/speed`, clamped ±30 %). Exit velocity = entry horizontal speed along `-n`.
- Events: `TraversalStart{kind: Vault, ledge: top point, height: t, normal: n}`, `TraversalEnd`.

### 5.7 Mantle (climb onto a ledge)
- Entry: Grounded or Airborne, facing obstacle, forward input. Grounded: jump pressed. Airborne: automatic.
- Detection:
  1. Wall probe: sphere cast radius `radius*0.9` from `p + u*1.0` along `f`, `mantle_reach` (0.7 m); `|n.y| < 0.3`.
  2. Top: ray down from `h - n*0.15 + u*(mantle_max_h + 0.1 - 1.0)` (relative to feet: `mantle_max_h + 0.1`). Top height `t` ∈ [`mantle_min_h`, `mantle_max_h`] (Grounded) or `t ≤ hand_height + 0.3` (Airborne).
  3. Headroom on top: capsule overlap at `top - n*(radius + 0.1)`: standing → end Stand; else crouch fits → end Crouch; else reject.
  4. Path: ray from `p + u*(t + 0.1)` to the top point is clear.
- Behaviour: Traversal curve `Mantle`: phase 1 vertical rise to `t + 0.05`, phase 2 forward over the lip. Duration `mantle_time_base + mantle_time_per_m * t`. Exit velocity 0 (or `mantle_exit_speed` forward if sprinting).
- Events: `TraversalStart{kind: Mantle, …}`.

### 5.8 Ledge grab / hang / shimmy / climb up / drop
- Entry: Airborne, `v.y ≤ ledge_grab_max_up_speed`, facing wall (input toward it or not away), `ledge_regrab_cooldown` elapsed. Mantle check failed (no ground-level headroom or ledge too high for auto-mantle).
- Detection:
  1. Hand ray: ray from `p + u*hand_height` along `f`, `radius + ledge_reach` (0.35 + 0.35). Must hit wall `|n.y| < 0.3`.
  2. Ledge top: ray down from `hit - n*0.1 + u*ledge_grab_window`, length `2*ledge_grab_window`. Ledge height `e` within `hand_height ± ledge_grab_window`, top normal walkable.
  3. Open above: ray along `f` at `e + 0.1` must miss within `0.3` (it's a ledge, not a step in a wall).
  4. Body fits: capsule overlap at hang position `e - hand_height` under the ledge, `radius + skin` off the wall.
- Hang: position snapped so hands = `(ledge point, e)`; velocity 0; facing = `-n`. Gravity off.
- Shimmy: input left/right → move along ledge tangent `cross(u, n)` at `shimmy_speed`. Each tick re-run detection at the new position; if the ledge ends or bends > `shimmy_max_turn` (30°), stop. Corners deferred.
- Climb up: jump or forward + headroom check (§5.7.3) → Traversal `ClimbUp` (`climb_up_time`).
- Drop: crouch pressed → Airborne, `ledge_regrab_cooldown`.
- Jump back: back input + jump → wall jump away (§5.10) with `-f` facing flip.
- Events: `LedgeGrabbed{point, normal}`, `Shimmy{dir}`, `LedgeReleased`.

### 5.9 Wall run
- Entry: Airborne (or Dash, §5.15), horizontal speed ≥ `wallrun_min_speed`, forward input, height above ground ≥ `wallrun_min_height` (down ray), same-wall cooldown elapsed.
- Detection: rays from `p + u*1.0` along `±right` (right = `cross(f, u)`), length `radius + wallrun_reach`. Wall: `|n.y| < 0.2`; along-wall speed `|v_h - n*dot(v_h,n)| ≥ wallrun_min_speed`; the angle between `v_h` and the wall tangent is in `[wallrun_min_entry_angle, wallrun_max_entry_angle]` (engine 15–45°, reference 20–45°). Angle > `wallrun_kick_min_angle` (perpendicular hit): no wall run; with jump pressed (or buffered) it is a wall jump (§5.10), otherwise the motor slides and `v` loses its normal component (the bump).
- Behaviour (0.4): tangent `t = normalize(v_h - n*dot(v_h, n))`. Horizontal `v_h = t * max(|v_h|, wallrun_speed_floor)` (never reduced; momentum rule `Redirect`+`Floor`). On entry `v.y = max(v.y, wallrun_entry_up)`. Vertical: gravity scaled by the **three-phase curve** over `τ = mode_time / wallrun_max_time`: arc (`arc_gravity_scale`) until `plateau_start`, plateau (`plateau_scale`) until `plateau_end`, then smoothstep to 1.0 at `τ = 1`. Stick force `-n * wallrun_stick` keeps contact. Facing along `t`. Roll and FOV are camera-side (`camera.md`).
- **Curved and concave walls:** each tick re-probe the wall (see `feel.md` §2.4): inward ray along the previous normal; on a miss two fan rays at ±`wallrun_fan_angle`; a look-ahead ray along `t` of length `wallrun_lookahead` for concave inside corners; smooth the normal with `wallrun_normal_smooth_rate`; redirect `v_h` onto the new tangent keeping its magnitude; end the run if no ray hits or the normal turns faster than `wallrun_max_turn_rate`. At most 4 queries per tick. `WallId.normal_q` is only the identity for the same-wall rule and is refreshed when the normal changes by > 15° along the run (so a curved wall counts as one wall).
- Exit: jump → Wall jump; `τ ≥ 1` or `v.y < wallrun_fall_exit_vy`; no ray hits (wall ends) → Airborne with momentum; grounded; input away from wall > 0.5 for `wallrun_release_time`; dash pressed → Dash (§5.15).
- Events: `WallRunStart{side, normal}`, `WallRunEnd{reason}`.
- Refills the dash charge on entry.

### 5.10 Wall jump
- Entry: jump pressed in WallRun, WallClimb, LedgeHang(+back), or Airborne with a wall within `radius + walljump_reach` (ray along -velocity-ish 4 directions; only if `walljump_from_air`).
- Behaviour: `v = n * walljump_out + u * walljump_up + t * (dot(v,t) * walljump_keep)`. Same wall blocked until grounded or a different wall (identity = collider handle + normal within 15°). Max `walljump_chain` before grounded.
- Events: `WallJumped{normal}`.
- Refills the dash charge. Between parallel walls a wall jump kicks to the opposite wall; with `walljump_chain` ≥ 5 (reference) a corridor can be zig-zagged at length.

### 5.11 Wall climb (run up the wall)
- Entry: Grounded sprinting or Airborne, jump pressed, wall ahead (ray from `p + u*1.0` along `f`, `radius + 0.4`), `dot(f, -n) ≥ cos(wallclimb_max_angle)` (30°), once per ground contact.
- Behaviour: `v_h = 0`, `v.y = wallclimb_speed` decaying linearly to 0 over `wallclimb_time`. Each tick run ledge detection (§5.8); success → LedgeHang (or Mantle if top within reach).
- Exit: timeout → Airborne (slides off); jump → wall jump (kick-off, 180° turn).

### 5.12 Ladder
- Level: `Ladder` sensor volume with `up` = Y and `facing_normal` (out of the climbable face), `top` height.
- Entry: overlapping the volume, `dot(f, -normal) ≥ cos(60°)`, forward input (or interact). From Airborne too (catch).
- Behaviour: snap horizontally to `ladder_offset` (radius + 0.05) from the face over `0.1 s`. Forward/back → `±ladder_speed` vertical. Sprint ×1.5. No gravity.
- Exit: top reached (feet ≥ `top - 0.2`) → Traversal `Mantle` onto top; bottom + back input → Grounded; jump → `-normal * 4 + u * 4` Airborne; crouch → slide down at `ladder_slide_speed`.
- Source reference: `FullLadderMove` as its own mode.

### 5.13 Beam / narrow surface
- Level tag `Narrow` on a collider. Grounded on it: `wishspeed = beam_speed`, no sprint, no slide. Perch radius reduced to 0 (so you fall if the capsule centre leaves the beam). Balance wobble is animation-only (`LocomotionPose.balance`).

### 5.14 Step-up / stairs
- Not a state. Motor: when grounded and a horizontal hit has `hit.y - p.y ≤ step_height`: sweep up `step_height`, forward remaining motion, down `step_height + skin`; accept if landing normal walkable (Q3 `PM_StepSlideMove`, Unreal `StepUp`). Then ground snap (Jolt `StickToFloor`) keeps you glued going down stairs. R-044 ships that sweep inside `move_and_slide`. The forward search is at least radius plus skin when the remaining motion is shorter. The down cast that accepts the landing stays at that lip. A call whose wish covers the distance from the feet to that lip lands one skin past the contact. A shorter tick moves forward by at most the wish and rises by the blocking face, so a later tread in that search is not the body height. The tick is spent either way. The up sweep stays the full step height. The down sweep starts one skin above that lip. It drops on the lip when the search ends within a radius of the landing, and at the end of the search otherwise. A resting contact stores the capsule center. That sweep's stop is the face, and a miss drops half a radius ahead. A missing witness lands at the height the down cast found. When the witness is within a skin over the limit, the height is measured from the tread under the feet, which lets a capsule hang on a short lip and climb the next 0.35 m rise. A stair corner is classified on the raw normal. A forward face that already clears the slope is not a step. Eight-step flights at 120 Hz climb rise 0.15 m run 0.30 m, rise 0.18 m run 0.30 m, rise 0.25 m run 0.25 m, rise 0.25 m run 0.30 m, rise 0.35 m run 0.30 m, and rise 0.35 m run 0.25 m. A rise of 0.40 m and run 0.30 m stays down. A 0.15 m by 0.25 m flight, solid and with separate treads, climbs at 120 Hz and records 0 allocations. On a 0.35 m box a 120 Hz tick at 4 m/s and a 60 Hz tick at 8 m/s each move forward by at most that tick's wish. The stair-flight walk snaps whenever vertical speed is at most 1e-3 and the probe is grounded. `snap_to_ground` takes the wish as travel. A lip in front of that travel keeps the first hit. A lip behind it adopts the lower surface. A flat contact with normal y above 0.99, more than one skin off the feet, stops one skin above the contact. A point under the feet, or within one skin horizontally, keeps the full drop. A 60 Hz walk and a 120 Hz walk at 1 m/s climb a flight of rise 0.25 m and run 0.30 m, solid and with separate treads, under that snap. A separate flight of rise 0.35 m and run 0.25 m climbs at 60 Hz and 1 m/s. At 1 m/s the feet stay within a skin of the flight top on a 120 Hz rise of 0.15 m with runs of 0.20 m and 0.25 m, on a rise of 0.18 m with a run of 0.25 m at 60 Hz and 120 Hz, and on a rise of 0.25 m with runs of 0.25 m and 0.30 m at 60 Hz and 120 Hz, solid and with separate treads. `step_up_allocates_nothing` starts at y=0 and records 0, including the ceilings at 2.15 m and 2.17 m. A ceiling inside a skin of the full rise blocks the step. Ground snap on the way down stays with `snap_to_ground`. 

### 5.15 Air dash (0.4, our own design; no air dash seen in the reference clips)
A short, straight, fast burst in the air. Reads as a committed move: the gap-closer and the wall-run starter.

**Mode:** `Mode::Dash { dir: Vec3, t: f32, v_start: f32, v_end: f32 }` (about 32 B). Airborne family: gravity per `dash_gravity_scale`, no ground snapping, the motor runs normally (shape cast), so walls stop it.

- **Entry:** `dash_pressed` (buffered `dash_buffer` s) **and** `charges > 0` **and** not grounded (coyote does not count) **and** `dash_cooldown` elapsed **and** mode in {Airborne, WallRun, LedgeHang drop (after release)}. Not from Slide, Traversal, Ladder.
- **Direction:** horizontal. If `wish_mag ≥ 0.2` use `wish_dir`; else the camera's horizontal forward (`look_yaw`). Vertical policy `dash_vertical`: `Flat` (default, `dir.y = 0`; approved, D27) or `CameraPitch{max_deg}` (optional tunable; pitch of the camera clamped, up or down). Facing snaps toward `dir` over 2 ticks.
- **Speed profile:** linear from `v_start` to `v_end = max(|v_h_before|, dash_exit_speed)` over `dash_time`, so that the distance is exactly `dash_distance`: `v_start = 2·distance/time − v_end`. With 4.5 m, 0.16 s, 9 m/s: `v_start = 47.3 m/s`, ≈ 0.39 m per tick at 120 Hz (below the capsule diameter; the shape cast cannot tunnel). If `v_start` would drop below `v_end`, use constant speed `distance/time`.
- **Vertical during the dash:** `v.y = 0` under `Flat` (gravity scale 0 = flat line). On exit `v.y = max(v.y_before, dash_exit_vy_min)`: a fall is softened to at most 3 m/s down, a rise is kept.
- **Charges:** `dash_charges` (1). Refilled on: landing (Grounded), WallRun entry, WallJump, LedgeHang entry, Ladder entry. Spent on entry. `dash_cooldown` starts when the dash ends.
- **Momentum exit rule:** horizontal velocity after the dash = `dir · max(v_end, dash_exit_speed)` capped at `soft_cap` (momentum rule `Floor(exit)`, `Cap(soft_cap)`). A dash therefore never loses speed and never exceeds the soft cap.
- **Wall interaction (starts a wall run):** every tick of the dash, one ray along `dir` of length `radius + dash_wall_reach` (0.5 m). On a hit with normal `n` (`|n.y| < 0.2`), compute the angle between `dir` and the wall tangent. In `[dash_wall_min_angle, dash_wall_max_angle]` (10°–60°) and speed ≥ `wallrun_min_speed`: end the dash and enter `WallRun` with `v_h = tangent · current_speed` (Floor `dash_exit_speed`), skipping the same-wall cooldown. Beyond 60° (head-on): the dash ends at the wall (bump), a buffered jump becomes a wall jump. Not a wall (tagged `no_wallrun`): bump.
- **Ledge interaction:** ledge detection (§5.8) runs on the tick the dash ends and during `dash_ledge_grace` (0.10 s) after, with the usual grab window; a hit enters LedgeHang (momentum `Set(0)`) and refills the charge. No ledge grab in the middle of a dash.
- **Mantle / vault:** the airborne mantle check runs at dash end as in Airborne. No vault during a dash.
- **Gravity during the dash:** `dash_gravity_scale = 0`. Gravity returns on exit.
- **I-frames:** none. No invulnerability, no collision changes.
- **Exit reasons** (`DashEnd`): `Finished`, `WallAttach`, `Bump`, `Ledge`, `Ground` (touchdown cancels), `Ceiling`.
- **Events:** `AirDashStart{dir, charges_left}`, `AirDashEnd{reason}`. Camera: FOV kick `+10°` (decay over ≈ 0.25 s), a short trail burst. Audio: `AirDashStart`/`AirDashEnd` cues. Animation: `DashTwist` flourish slot.
- **Cost:** ≤ 6 queries per tick while dashing (1 motor cast, 1 ground probe, 1 wall ray, ledge probes only at the end). Zero allocation; `Mode::Dash` is Copy.
- **Tests (R-121):** distance 4.5 m ±2 % in open air at 60 and 120 Hz ticks; flat vertical profile; charge spent and refilled on ground / wall run / wall jump; dash at 30° into a wall → WallRun within 2 ticks with speed ≥ exit speed; head-on → Bump; dash under a ceiling → `Ceiling`; blocked mid-dash does not tunnel; replay hash stable.

### 5.16 Boost pad (0.4)
- A level sensor (`SensorKind::BoostPad { dir, speed, up }`, level.md `Entry::Pad`). **Not a mode**: an instant impulse event applied by the runtime.
- On enter (grounded or airborne, `pad_cooldown` 0.4 s per pad): `v_h = pad_dir · max(|v_h|, pad_speed)` (momentum rule `Redirect`, `Floor(pad_speed)`, `Cap(soft_cap)`); `v.y = max(v.y, pad_up)`; grounded characters leave the ground (coyote cleared). Dash charge is not touched.
- Events: `BoostPad{strength}`. Camera: FOV kick `+12°`, shake. FX: trail burst. Audio cue `BoostPad`.

### 5.17 Attachment / rail family (STRETCH; swing bar + zipline approved stretch after R-142, pole + pipe slide deferred, D24; types sketched now)
One generic move for swing bar, vertical pole, zipline and pipe slide: the character attaches to a parametric path and moves along it. Cheap to add later because it is one `Move` plus data.
- **Data (level):** `Entry::Rail { kind: RailKind, path: RailPath, params: RailParams }`, sensor `SensorKind::Rail { id }`. `RailPath` is a closed Copy enum: `Line{a,b}`, `Arc{center, radius, a0, a1, axis}`, `Tube{a,b,radius}`. `RailKind`: `Bar` (swing), `Pole`, `Zip`, `Pipe`.
- **State:** `Mode::Rail { rail: RailId, s: f32 /* arc length */, vs: f32 /* speed along */, spin: f32, phase: RailPhase }`, `RailPhase = Grab | Hold | Swing | Launch`.
- **Per-kind behaviour** is a parameter set, not a code branch per kind: `gravity_along` (zip slides down the slope, pole 0), `friction`, `max_speed`, `swing: Option<Swing{ radius, max_angle }>` (bar: pendulum around the bar axis, one full 360° then forward launch), `spin: Option<Spin{ rate }>` (pole: orbit around the axis), `climb_speed`, `grab_window`, `exit: LaunchRule` (`Tangent{speed_mult}`, `Forward{speed, up}`, `Radial{speed, up}`).
- **Entry:** overlapping the rail sensor, grab pressed (jump held or interact) or `auto_grab`, grab cooldown elapsed. **Exit:** jump or release → `LaunchRule` with momentum `Floor(launch.min_speed)`; end of path; ceiling hit.
- Neon colour: green (feel.md, render.md). Hand IK targets published in `LocomotionPose.hand_targets`.
- Not in the milestone core. Tasks R-150, R-151, R-153, R-155 are approved stretch and start after R-142; R-152 (pole) and R-154 (pipe slide) are deferred (D24). Swimming is out.

## 6. Edge cases
| Case | Rule |
|---|---|
| Slopes ≤ `slope_limit` | Walkable; velocity projected on plane; `floor_stop_on_slope`: no slide when idle |
| Slopes > `slope_limit` | Not ground. Treated as wall for motion; gravity applies (you slide down). Can't jump from them (no ground) |
| Slope up/down transitions | Ground snap `snap_distance` down after move when last tick was grounded and not jumping |
| Crests at speed | Leave the ground if `v·n_new > crest_launch_speed` (otherwise snap) |
| Creases (two walls / wall+floor) | Clip against first plane, then if second hit: move along `cross(n1, n2)`; third → stop (Q3 crease handling) |
| Ledge edge (capsule half off) | Perch: grounded if the hit point's horizontal distance from axis ≤ `radius - perch_radius` (since R-043, after removing the component along the slope; see `modules/character.md`); otherwise you slide off the edge (Unreal perch) |
| Ceilings | Rising + head hit → `v.y = 0`. Uncrouch/standing blocked by headroom overlap. Slide under low ceilings continues; exit to crouch |
| Penetration / stuck | Each tick start: contact query (parry contacts) for overlaps deeper than skin; push out along normals weighted by depth minus skin, ≤ 4 iterations, ≤ `depen_max_per_tick`. If still overlapping for `stuck_ticks` → teleport to last safe pos |
| Last safe position | Ring buffer of grounded, non-overlapping positions every 0.5 s; used by unstuck and the "reset" key |
| Falling out of the world | `y < kill_y` → respawn at last safe pos |
| Tunnelling | Impossible by construction: all motion is a shape cast |
| Moving platforms | **Deferred.** `GroundInfo.ground_velocity` exists (always 0); Godot `platform_on_leave` semantics noted for later |
| Traversal blocked mid-curve | Each tick overlap-test the capsule at the next curve sample; blocked → abort to Airborne at current pos |
| Frame rate | Nothing reads frame dt; tested at 60/120 Hz ticks |

## 7. Tunables (`tuning.ron`, all live-editable)

| Group | Name | Default | Unit |
|---|---|---|---|
| ground | walk_speed | 4.0 | m/s |
| ground | sprint_speed | 7.5 | m/s |
| ground | crouch_speed | 2.0 | m/s |
| ground | beam_speed | 2.5 | m/s |
| ground | accel | 10 | 1/s |
| ground | friction | 8 | 1/s |
| ground | stop_speed | 1.5 | m/s |
| ground | turn_rate | 720 | deg/s |
| ground | sprint_cone | 50 | deg |
| ground | stride_len | 1.4 | m |
| ground | slope_limit | 46 | deg |
| ground | step_height | 0.35 | m |
| ground | snap_distance | 0.30 | m |
| ground | perch_radius | 0.15 | m |
| ground | crest_launch_speed | 3.0 | m/s |
| air | jump_height | 1.25 | m |
| air | t_apex | 0.38 | s |
| air | jump_cut_gravity_mult | 2.0 | × |
| air | fall_gravity_mult | 1.5 | × |
| air | max_fall_speed | 30 | m/s |
| air | air_accel | 2.0 | 1/s |
| air | air_wish_cap | 1.0 | m/s |
| air | coyote_time | 0.10 | s |
| air | jump_buffer | 0.12 | s |
| land | land_soft_max | 8 | m/s |
| land | land_hard_min | 13 | m/s |
| land | land_hard_time | 0.25 | s |
| land | land_hard_speed_mult | 0.4 | × |
| land | roll_window | 0.20 | s |
| land | roll_time | 0.45 | s |
| crouch | crouch_time | 0.12 | s |
| slide | slide_min_entry | 6.0 | m/s |
| slide | slide_boost | 1.5 | m/s |
| slide | slide_max_speed | 11 | m/s |
| slide | slide_friction | 1.2 | 1/s |
| slide | slide_steer | 60 | deg/s |
| slide | slide_exit_speed | 3.0 | m/s |
| slide | slide_max_time | 1.2 | s |
| slide | slide_cooldown | 0.3 | s |
| vault | vault_min_h / vault_max_h | 0.5 / 1.1 | m |
| vault | vault_max_depth | 1.2 | m |
| vault | vault_reach | 0.6 | m |
| vault | vault_min_speed | 2.0 | m/s |
| vault | vault_time | 0.40 | s |
| vault | vault_auto | false | bool |
| mantle | mantle_min_h / mantle_max_h | 0.5 / 1.6 | m (grounded) |
| mantle | mantle_reach | 0.7 | m |
| mantle | mantle_time_base / per_m | 0.25 / 0.25 | s, s/m |
| mantle | mantle_exit_speed | 2.0 | m/s |
| ledge | ledge_reach | 0.35 | m |
| ledge | ledge_grab_window | 0.30 | m |
| ledge | ledge_grab_max_up_speed | 2.0 | m/s |
| ledge | shimmy_speed | 1.2 | m/s |
| ledge | shimmy_max_turn | 30 | deg |
| ledge | climb_up_time | 0.60 | s |
| ledge | ledge_regrab_cooldown | 0.35 | s |
| wallrun | wallrun_min_speed | 5.0 | m/s |
| wallrun | wallrun_reach | 0.40 | m |
| wallrun | wallrun_min_height | 0.6 | m |
| wallrun | wallrun_max_entry_angle | 45 | deg |
| wallrun | wallrun_entry_up | 2.0 | m/s |
| wallrun | wallrun_max_time | 1.5 | s |
| wallrun | wallrun_gravity_curve | replaced in 0.4 by arc scale + plateau + smoothstep (rows below) | – |
| wallrun | wallrun_stick | 2.0 | m/s |
| wallrun | wallrun_release_time | 0.15 | s |
| wallrun | wallrun_same_wall_cooldown | 0.5 | s |
| walljump | walljump_out / up | 6.0 / 6.5 | m/s |
| walljump | walljump_keep | 0.8 | × |
| walljump | walljump_reach | 0.4 | m |
| walljump | walljump_from_air | true | bool |
| walljump | walljump_chain | 3 | count |
| wallclimb | wallclimb_speed | 6.0 | m/s |
| wallclimb | wallclimb_time | 0.6 | s |
| wallclimb | wallclimb_max_angle | 30 | deg |
| ladder | ladder_speed | 2.5 | m/s |
| ladder | ladder_slide_speed | 6.0 | m/s |
| ladder | ladder_offset | 0.40 | m |
| motor | skin | 0.02 | m |
| motor | max_slides | 4 | count |
| motor | depen_max_per_tick | 0.10 | m |
| motor | stuck_ticks | 30 | ticks |
| world | kill_y | -50 | m |
| momentum | soft_cap | 13 | m/s |
| momentum | hard_cap | 18 | m/s |
| ground | auto_run | false | bool |
| ground | heading_turn_rate | 0 (off) | deg/s |
| ground | heading_turn_min_speed | 3.0 | m/s |
| ground | overspeed_decay | 1.5 | m/s² |
| air | air_turn_rate | 0 (off) | deg/s |
| air | overspeed_decay | 0.3 | m/s² |
| air | apex_gravity_scale / apex_band | 1.0 (off) / 1.5 | × / m/s |
| land | roll_min_impact | 5.0 | m/s |
| land | roll_speed_keep | 0.8 | × |
| wallrun | wallrun_min_entry_angle | 15 | deg |
| wallrun | wallrun_kick_min_angle | 60 | deg |
| wallrun | wallrun_arc_gravity_scale | 0.35 | × |
| wallrun | wallrun_plateau (start, end, scale) | 0.25, 0.55, 0.05 | τ, τ, × |
| wallrun | wallrun_fall_exit_vy | -3.0 | m/s |
| wallrun | wallrun_speed_floor | 7.5 | m/s |
| wallrun | wallrun_fan_angle | 20 | deg |
| wallrun | wallrun_normal_smooth_rate | 25 | 1/s |
| wallrun | wallrun_max_turn_rate | 200 | deg/s |
| wallrun | wallrun_lookahead | 0.6 | m |
| vault | vault_speed_keep | 1.0 | × |
| dash | dash_distance | 4.5 | m |
| dash | dash_time | 0.16 | s |
| dash | dash_exit_speed | 9.0 | m/s |
| dash | dash_charges | 1 | count |
| dash | dash_cooldown | 0.25 | s |
| dash | dash_buffer | 0.10 | s |
| dash | dash_gravity_scale | 0.0 | × |
| dash | dash_vertical | Flat | enum |
| dash | dash_exit_vy_min | -3.0 | m/s |
| dash | dash_wall_reach | 0.5 | m |
| dash | dash_wall_min_angle / max_angle | 10 / 60 | deg |
| dash | dash_ledge_grace | 0.10 | s |
| pad | pad_speed / pad_up / pad_cooldown | 14 / 4.0 / 0.4 | m/s, m/s, s |

## 8. Animation seam (what movement publishes)
- `LocomotionPose` every tick: mode, stance, velocity, local velocity, grounded, ground normal, facing, wall side + normal, ledge point, traversal kind + normalized progress (0..1), balance, time in mode.
- `MovementEvent` stream: Jumped, Landed, Footstep, SlideStart/End, TraversalStart/End, LedgeGrabbed/Released, Shimmy, WallRunStart/End, WallJumped, LadderEnter/Exit, Roll, Respawned, **AirDashStart/End, BoostPad** (0.4; rail events STRETCH).
- 0.4 pose additions: `dash: Option<DashPose { dir, progress }>`, `wall_normal_smoothed`, `heading_rate` (deg/s, for lean), `lateral_accel`, `airtime_predicted` (for flip choice). See `modules/animation.md`.
- `TraversalCurve` trait: procedural now; `RootMotionCurve` from a clip later (motion warping to the detected ledge point). See `modules/animation.md`.
