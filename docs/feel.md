# Feel target

Status: **0.4, 2026-12-14.** Scope approved by Ivan (D23); every value below is a starting tunable. Source: `refs/feel-reference/feel-analysis.md` (estimates from reference footage, ±25 %). **Derived from reference footage estimates; tune in R-142 with Ivan.**

We copy feel, not assets or IP. No reference-game models, textures, animations, audio, UI, level layouts, names or marks enter the repo. We take measurable motion numbers, camera behaviour and the idea of neon signposting. Everything is built from our own primitives (movement.md, render.md).

Units: SI (m, s, m/s, m/s², degrees where marked). Character 1.80 m tall, capsule r = 0.35, so 1 body length (BL) = 1.8 m. Y-up, -Z forward.

## 1. How it layers

| Layer | File | Holds | Used by |
|---|---|---|---|
| Engine defaults | `tuning.ron` (movement.md §7) | base values, unchanged by 0.4 | scenario tests R-075 (stay valid), the base range zones |
| Feel profile | `games/test-a16277/assets/profiles/feel.ron` | **overrides only** (serde defaults fill the rest) + momentum table + camera/FX/anim feel groups | the playable test game, feel tasks R-115…R-143 |

The profile is the feel delta in one readable file and hot-reloads (R-111). Base zones Z1–Z11 must pass under both. New feel scenarios run on the feel profile.

## 2. Findings → tunables

Column "Engine" is the existing default (movement.md §7) or "new" for a tunable 0.4 adds. "Ref" is a clip and timestamp for the feel check (clip numbers: the clip index in refs/feel-reference/feel-analysis.md).

### 2.1 Ground and air

| Finding | Tunable | Reference | Engine | Unit | Ref |
|---|---|---|---|---|---|
| Run 4–5 BL/s (7.2–9) | `ground.sprint_speed` (run) | **8.0** (4.4 BL/s) | 7.5 | m/s | 01 0:15–0:18; 02 0:24–0:26 |
| No sprint button; running is the default | `ground.auto_run` | true | new | bool | dev: momentum running |
| Near-instant acceleration (90 % in ≈ 0.1 s) | `ground.accel` | 12 (≈ 96 m/s² at 8 m/s) | 10 | 1/s | 02 0:24 |
| Snappy turns with a slight arc, no pivot at speed | `ground.heading_turn_rate` | **540** (radius ≈ 0.85 m at 8 m/s) | new (∞) | deg/s | 02 0:24–0:27; 06 0:12–0:17 |
| | `ground.heading_turn_min_speed` | 3.0 | new | m/s | |
| Body faces travel quickly | `ground.turn_rate` | 720 | 720 | deg/s | |
| Boosted speed fades back to run speed (momentum is earned) | `ground.overspeed_decay` | 1.5 | new | m/s² | 04 0:24–0:27 |
| | `air.overspeed_decay` | 0.3 (air commits) | new | m/s² | |
| Soft ceiling for chained momentum | `momentum.soft_cap` | 13 | new | m/s | |
| Safety clamp | `momentum.hard_cap` | 18 | new | m/s | |
| Moderate air control, commits to momentum | `air.air_accel` / `air_wish_cap` | 3.0 / 2.0 | 2.0 / 1.0 | 1/s, m/s | 02 0:30–0:35 |
| | `air.air_turn_rate` | **90** (radius ≈ 5 m at 8 m/s) | new | deg/s | |

### 2.2 Jump

Estimate says 1.5–2× character height. That is ambiguous (apex above ground vs arc including run-up), so we take the low end as apex height. Pick of Core, easy to retune: jump apex **2.6 m** (1.44 BL), time to apex **0.55 s**, so `g = 2h/t² = 17.2 m/s²`, `v0 = 9.45 m/s`.

| Finding | Tunable | Reference | Engine | Unit | Ref |
|---|---|---|---|---|---|
| Apex 2.6 m, airtime 1.1–1.3 s | `air.jump_height` / `t_apex` | **2.6 / 0.55** | 1.25 / 0.38 | m / s | 02 0:12–0:14; 03 0:34–0:38 [2:22–2:26] |
| Slightly floaty, predictable (no heavy fall) | `air.fall_gravity_mult` | 1.0 | 1.5 | × | |
| Hang at the apex | `air.apex_gravity_scale` / `apex_band` | 0.6 / 1.5 | new | × / m/s (|vy| below band) | |
| Variable height | `air.jump_cut_gravity_mult` | 2.0 | 2.0 | × | |
| Fall cap | `air.max_fall_speed` | 35 | 30 | m/s | |
| Forgiving timing | `air.coyote_time` / `jump_buffer` | 0.12 / 0.14 | 0.10 / 0.12 | s | |
| Front flip on leaps (presentation) | `anim.flip_min_airtime` | 0.7 | new | s predicted | 04 0:37–0:39; 05 0:08–0:09 |

Apex scale adds ≈ +0.05 m and ≈ +0.12 s, so the acceptance airtime band is 1.1–1.3 s (S20).

### 2.3 Landing and roll

| Finding | Tunable | Reference | Engine | Unit | Ref |
|---|---|---|---|---|---|
| Ordinary leaps land soft (a 2.6 m jump lands at 9.5 m/s) | `land.land_soft_max` | **10.0** | 8 | m/s | |
| Big drops are hard unless rolled | `land.land_hard_min` | **11.5** (≈ 3.9 m drop) | 13 | m/s | 01 0:25–0:26 |
| Stuck in a landing pose if you miss the roll (dev) | `land.land_hard_time` / `land_hard_speed_mult` | 0.30 / 0.3 | 0.25 / 0.4 | s / × | |
| Roll pops into a sprint, speed kept | `land.roll_speed_keep` | **1.0** | 0.8 | × | 01 0:31; 05 0:09 |
| Roll press window before touchdown | `land.roll_window` | 0.25 | 0.20 | s | |
| Roll length | `land.roll_time` | 0.40 | 0.45 | s | |
| Rolls below this impact do nothing | `land.roll_min_impact` | 5.0 | new | m/s | |

Between 10 and 11.5 m/s there is no penalty and a roll is still allowed (it just pops cleanly). Only ≥ 11.5 m/s is hard. Ordinary leaps stay penalty-free, like the clips.

Roll input stays the crouch button (our existing design). The reference uses Space for roll and Ctrl for slide/tuck (dev quote). We skip that mapping: our jump buffer would fight it.

### 2.4 Wall run (emphasis)

Shape of the vertical speed: an upward arc on entry, a plateau, then a smooth pull-down, 1.5–2.5 s in total. Gravity scale over run time fraction `τ = time / wallrun_max_time`:

~~~
 gravity scale
 1.0 |                              ........--- (smoothstep to 1.0 at τ = 1)
     |                        ....'
 0.35|‾‾‾‾‾‾‾‾‾\              .'
 0.05|          '‾‾‾‾‾‾‾‾‾‾‾‾'   plateau τ 0.25–0.55
     +----------+------------+---------+--> τ
     0         0.25         0.55      1.0
     entry arc   plateau       pull-down
~~~

| Finding | Tunable | Reference | Engine | Unit | Ref |
|---|---|---|---|---|---|
| Entry at 20–45° to the wall | `wallrun.min_entry_angle` / `max_entry_angle` | **20 / 45** | – / 45 | deg | 02 0:03, 0:11; 03 0:21–0:22 |
| Perpendicular hit = bump or kick | `wallrun.kick_min_angle` | 60 (with jump pressed → wall jump; else slide) | new | deg | 03 0:24–0:25 |
| Slight upward arc on entry | `wallrun.entry_up` | 3.0 (rises ≈ 0.75 m) | 2.0 | m/s | 02 0:04–0:07 |
| | `wallrun.arc_gravity_scale` | 0.35 | new | × | |
| Plateau | `wallrun.plateau` (τ start, τ end, scale) | 0.25, 0.55, 0.05 | new | frac, frac, × | |
| Smooth pull-down | `wallrun.pulldown` | smoothstep to 1.0 at τ = 1 | ease-in | curve | |
| Lasts 1.5–2.5 s | `wallrun.max_time` | **2.2** | 1.5 | s | 02 0:48–0:50 |
| Fall ends the run | `wallrun.fall_exit_vy` | -3.0 | new | m/s | |
| Speed along the wall is kept | `wallrun.speed_floor` | 6.5 (floor only; never reduces speed) | 7.5 | m/s | |
| Start speed | `wallrun.min_speed` | 5.0 | 5.0 | m/s | |
| Curved and concave walls | `wallrun.reach` | 0.45 | 0.40 | m | 04 0:52–0:56; 06 0:32–0:35 |
| | `wallrun.fan_angle` | ±20 | new | deg | |
| | `wallrun.normal_smooth_rate` | 25 | new | 1/s | |
| | `wallrun.max_turn_rate` | 200 | new | deg/s | |
| | `wallrun.lookahead` | 0.6 | new | m | |
| Chains with wall jumps | `walljump.out` / `up` / `keep` / `chain` | 6.0 / 7.0 / 0.9 / 5 | 6.0 / 6.5 / 0.8 / 3 | m/s, m/s, ×, count | 03 0:43–0:47; 02 0:36–0:44 |
| Wall run refills the dash | `dash.refill_on` | Ground, WallRun, WallJump, Ledge | new | set | |
| Camera roll | `camera.wallrun_roll` | 14 | new | deg | 02 0:05–0:08 |

**Curved-wall support (per-tick wall normal re-probing).** While in WallRun, each tick:
1. Ray from chest height along the previous wall normal inward, length `radius + reach`. A hit gives `n_new`.
2. On a miss, up to two fan rays at ±`fan_angle` around the up axis. Take the first hit whose normal is within `max_turn_rate · dt` plus one facet of the previous normal.
3. Look-ahead ray along the run tangent, length `lookahead`. A hit with a normal within 60° of the current one is a concave inside corner: blend onto it.
4. Normal: `n = normalize(lerp(n_prev, n_new, 1 - exp(-normal_smooth_rate · dt)))`; tangent `t = normalize(v_h - n·dot(v_h, n))`; speed magnitude is preserved (redirect, not scale).
5. No hit from any ray, or turn faster than `max_turn_rate` → wall ended → Airborne with momentum.
Cost: at most 4 rays per tick (S17 query cap holds). Curved walls are faceted in the level (7.5° per facet, level.md `ArcWall`); smoothing hides the seams.

### 2.5 Air dash (our own; none seen in any clip)

Full spec in movement.md §5.15. Defaults:

| Tunable | Default | Unit | Note |
|---|---|---|---|
| `dash.distance` | 4.5 | m | ≈ 2.5 BL |
| `dash.time` | 0.16 | s | range 0.12–0.20 |
| `dash.exit_speed` | 9.0 | m/s | floor of horizontal speed after the dash |
| `dash.charges` | 1 | count | refill: ground, wall run, wall jump, ledge |
| `dash.cooldown` | 0.25 | s | after the dash ends |
| `dash.gravity_scale` | 0.0 | × | flat line |
| `dash.vertical` | `Flat` (D27; `CameraPitch { max_deg }` stays a tunable option) | enum | or `CameraPitch { max_deg }` |
| `dash.exit_vy_min` | -3.0 | m/s | falling speed is capped on exit |
| `dash.buffer` | 0.10 | s | |
| `dash.wall_attach_angle` | 10–60 | deg | dash into a wall starts a wall run |
| `camera.fov_kick.dash` | +10 | deg | |

### 2.6 Slide, vault, ledge (seamless, speed-preserving)

| Finding | Tunable | Reference | Engine | Unit | Ref |
|---|---|---|---|---|---|
| Slides keep 100 % speed, hitbox only | `slide.slide_boost` / `slide_friction` | 0.0 / 0.0 | 1.5 / 1.2 | m/s, 1/s | 02 0:15; 06 0:12–0:13 |
| Enter at any run speed | `slide.slide_min_entry` | 4.0 | 6.0 | m/s | |
| Ends on release or timeout | `slide.slide_max_time` / `slide_cooldown` | 1.5 / 0.0 | 1.2 / 0.3 | s | |
| Steer in a slide | `slide.slide_steer` | 90 | 60 | deg/s | |
| Vault without breaking stride | `vault.vault_auto` / `vault_time` / `vault_min_h` | true / 0.32 / 0.4 | false / 0.40 / 0.5 | – / s / m | 04 1:33–1:34 |
| | `vault.speed_keep` | 1.0 | new | × | |
| Ledge hang/climb is slower | `ledge.climb_up_time` | 0.90 | 0.60 | s | 05 0:47–0:56 |

### 2.7 Camera

| Finding | Tunable | Reference | Engine | Unit |
|---|---|---|---|---|
| 3–4 m behind, above the head, angled down | `tp.distance` / `pivot_offset` / `pitch_default` | 3.5 / (0, 1.7, 0) / -12 | 4.0 / (0, 1.5, 0) / – | m / m / deg |
| Centered | `tp.shoulder` | 0.0 | 0.4 | m |
| Base FOV | `tp.fov` | 75 | 70 | deg |
| Elastic lag: spring follow | `feel.follow_omega_xz` / `follow_omega_y` | 12 / 8 | new | rad/s |
| (steady lag = 2·v/ω ≈ 1.3 m at 8 m/s) | `feel.lag_max` | 1.5 | new | m |
| FOV from speed | `feel.fov_per_speed` / `fov_speed_max` | 2.7 / +8 | new | deg per m/s over run speed / deg |
| FOV kicks (additive, decay) | `feel.fov_kick` dash / pad / bar exit (STRETCH) | +10 / +12 / +6 | new | deg |
| FOV spring | `feel.fov_omega` | 10 | new | rad/s |
| Roll banking in wall runs | `feel.wallrun_roll`, attack ω / release ω | 14 / 14 / 8 | new | deg, rad/s |
| Roll direction | `feel.roll_sign` | +1 = head away from wall (D25; verify vs 02 0:05–0:08 in R-126/R-142) | new | ±1 |
| Tight pull-in in corridors | `tp.probe_radius` / `feel.arm_ease_out` / `min_arm` | 0.15 / 0.35 / 1.2 | 0.2 / lag / – | m / s / m |
| Shake only on heavy landings and boosts | `feel.shake` land impact ≥ / pad / max angle / max offset / decay | 9 m/s / 0.25 / 1.5° / 0.04 m / 1.6 per s | new | – |

Camera is presentation: no feedback into sim (D12 stands). Shake uses a trauma value (trauma² scales amplitude) and a fixed noise table; no RNG, no allocation.

### 2.8 Animation bridge

| Finding | Tunable | Reference | Unit |
|---|---|---|---|
| Very smooth blending | `anim.blend_time` | 0.12 | s |
| Spine lean into turns | `anim.lean_max` / `lean_omega` | 15 / 10 | deg / rad/s |
| Flourishes hide transitions | slots: `JumpFlip`, `DashTwist`, `VaultFlip`, `WallExitSpin`, `RollIn` | on | – |
| Hand IK (ledge, bar later) | `anim.hand_ik_blend` | 0.08 | s |
| Foot IK on angled walls | `anim.foot_ik_wall` | true | bool |

### 2.9 Feel FX

| Finding | Tunable | Reference | Unit |
|---|---|---|---|
| Radial speed lines at high speed | `fx.speed_lines` start / full / max alpha / count | 9.5 / 14 / 0.35 / 48 | m/s, m/s, –, – |
| Glowing trails on hands and feet | `fx.trails` ribbons × segments / life / min speed | 4 × 24 / 0.35 / 9.5 | –, s, m/s |
| Dust | `fx.dust` pool / life / land min impact | 192 / 0.5 / 6.0 | – , s, m/s |

## 3. Momentum conservation rules

One mechanism: the horizontal velocity *is* the momentum. Each transition applies a `Momentum` rule (character.md) from a table in the profile; the default is `Keep`. Overspeed (above run speed) bleeds off with `overspeed_decay` only when on the ground or airborne, never inside a slide, roll, vault, dash or wall run.

| Transition | Rule | Why |
|---|---|---|
| Grounded → Airborne (jump, walk-off) | Keep | |
| Airborne → Grounded, soft | Keep | |
| Airborne → Grounded, hard, no roll | Scale(0.3) | landing pose penalty |
| Airborne → Grounded, rolled | Keep (1.0) and pop to run | roll pops into a sprint |
| Grounded → Slide | Keep (no boost) | slides are hitbox-only |
| Slide → Grounded / Crouch / Airborne | Keep | |
| Airborne → WallRun | Redirect along wall tangent, Floor(6.5) | speed kept |
| WallRun → Airborne (fall, timeout) | Keep tangent speed | |
| WallRun → Airborne (wall jump) | `out·n + up·u + keep·v_t` | movement.md §5.10 |
| WallRun → WallRun (next wall) | Keep | chain |
| Airborne → Dash | Redirect to dash dir; dash profile | |
| Dash → Airborne | Floor(9.0), Cap(soft cap) | |
| Dash → WallRun | Redirect to tangent, Floor(9.0) | |
| Dash → Ledge | Set(0) | |
| Vault | Keep (exit = entry speed) | no break in stride |
| Mantle / ClimbUp | Set(2.0) | slower ledge pacing |
| Boost pad | Redirect to pad dir, Floor(pad speed), Cap(soft cap) | |
| Ladder / Ledge hang | Set(0) | |

## 4. What we borrow on purpose, and what we skip

Borrow:
- **Momentum first.** Speed is never reduced by a transition unless the table says so; the course rewards chaining (03 commentary 0:19–0:34: skipping a wall run, using bars in unintended ways). No auto-assist moves.
- **Wall run as the identity**: entry window, upward arc, plateau, pull-down, curved walls, wall-jump chains.
- **Camera as half the feel**: roll banking, elastic lag, FOV kick, tight pull-in, impact-only shake.
- **Procedural animation on canned clips**: lean, hand/foot IK, flourishes that hide transitions.
- **Neon signposting** against a grey-box world, with a world-space grid for speed and distance.
- **Interactables as momentum builders** (swing bar, pole, zipline, pipe slide) as one generic rail family: swing bar + zipline approved stretch after R-142; pole and pipe slide deferred (D24).
- Skill-based timing on rolls (dev quote), already in our design (roll window).

Skip:
- The filmed character, VRM custom characters, cosmetics, level editor, leaderboards, TAG multiplayer and ability VFX (07).
- Swimming (08). Out of scope per Ivan.
- Brief slow-motion at the jump apex. Our `apex_gravity_scale` gives the same readability in sim; no time scaling.
- Pole bending physics (no dynamic bodies).
- Reference clips, textures and audio never ship in the repo.

Resolved by Ivan (D24, D26): swing bar and zipline are approved stretch after R-142; pole and pipe slide are deferred. The ghost run overlay (replays exist; a translucent second character) is approved only after R-142 sign-off (R-144). The sliding edge grab is skipped.

## 5. Feel checks

Each check is a scenario or a capture compared to a clip (R-141). Pass = inside the band, then Ivan's eye in R-142.

| # | Check | Band | Clip |
|---|---|---|---|
| F1 | Steady run speed | 8.0 ±3 % | 01 0:15 |
| F2 | Time to 90 % run speed from rest | ≤ 0.2 s | 02 0:24 |
| F3 | Jump apex / airtime (running, held) | 2.6 ±0.1 m / 1.1–1.3 s | 02 0:12–0:14 |
| F4 | Wall run duration, entry 30° | 1.8–2.4 s, speed loss ≤ 5 % | 02 0:04–0:07 |
| F5 | Curved wall followed (R ≥ 6 m) | 20/20 scripted runs | 04 0:52–0:56 |
| F6 | Air dash | 4.5 ±2 % m in 0.16 s ±1 tick | no clip (own design) |
| F7 | Slide / roll / vault speed kept | ≥ 98 % (roll 100 %) | 02 0:15; 04 1:33 |
| F8 | Camera steady lag at 8 m/s | 1.1–1.5 m | 02 0:24–0:30 |
| F9 | Wall-run roll reaches | 14 ±1° within 0.2 s | 02 0:05–0:08 |
| F10 | FOV kick on dash | +10 ±1° peak | 04 0:24–0:27 |
