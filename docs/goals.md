# Goals — milestone 1 "Parkour on a grey range" (0.4: reference-feel pass, D22/D23)

## Goal
A Rinne build where a placeholder capsule character performs the full base parkour moveset (movement.md) on the test range (game.md), with every subsystem a real engine needs present in its smallest solid form, and a clean seam for a skinned character later.

## In scope
- Moves: walk, sprint, crouch, slide, jump (coyote, buffer, variable height), fall, landing (soft/hard/roll), vault, mantle, ledge grab/hang/shimmy/climb-up/drop, wall run (0.4: arc gravity, curved walls, camera roll), wall jump, wall climb, ladder, beam, step-up/stairs, slopes, **air dash (our own design), boost pads**.
- Feel (0.4, D23): the test game's movement, animation and traversal match the reference feel on `profiles/feel.ron` (feel.md): momentum rules, camera feel (elastic lag, FOV kick, roll, tight pull-in, impact shake), feel FX (speed lines, trails, dust), procedural lean + hand/foot IK, flourish slots. Numbers are estimates from reference footage, tuned with Ivan (R-142).
- Customization (0.4, D22): a game changes feel by a RON profile and adds moves by a `Move` impl composed with `moveset!`, with no engine edit and no runtime cost.
- Look (0.4): grey-box world, grid 1 m / 4 m, neon accents per interactable type, one shadow, flat sky, optional fog, crease AO.
- Engine basics: app loop + fixed tick, platform window, world/ECS + hierarchy, assets (sync + hot reload), forward renderer (Lambert, grid, one shadow map, debug lines, glTF static meshes), input action map, cameras (TP/FP/Fly), physics queries (Rapier), config/RON, logging/profiling, debug UI + live tuning, level format + hot reload, replay + headless scenario tests.
- After the movement gate: audio one-shots, skeletal playback basics on a sample model (P9).
- Performance and memory standard (performance.md, D21): numeric CPU/GPU budgets, zero heap allocations per tick and per frame in steady state, counting allocator, criterion benches, overlay, CI gates.

## Non-goals (milestone)
Editor · networking · web, mobile, consoles · dynamic rigid bodies and props · moving platforms (interface reserved) · swimming · combat and AI in milestone 1 (milestone 2 phase P18, D37) · game menus in milestone 1 (game UI layer after R-142, P19, D36) · PBR/IBL/general post-FX/general particle system (fixed FX pools and the speed-lines draw are in scope) · anim graph/general IK/retargeting (lean and 4 two-bone IK chains are in scope) · multiplayer abilities · scripting VM · async asset streaming · save games · menus · the real character design/model (later, Ivan + team). STRETCH (D24): swing bar and zipline are approved stretch and run after R-142; vertical pole and pipe slide are deferred (P16).

## Success criteria
| # | Criterion | How it's checked |
|---|---|---|
| S1 | Every move in movement.md is triggerable in its game.md zone | R-102 checklist, one replay file per move |
| S2 | Each move has a headless scenario test passing at 60 and 120 Hz ticks | `cargo test` on macOS + Linux CI |
| S3 | Deterministic: replaying a recorded Z11 run gives an identical trace hash 3/3 times (same machine) | R-073 |
| S4 | Frame time on an M-series Mac (M1 or later, 1440p-class window, vsync off): p99 ≤ 8.3 ms on the range; ≤ 16.6 ms with the 2,000-box stress field | Stats panel p99 over 60 s, R-084 |
| S5 | Input → visible motion ≤ 2 ticks + 1 frame (no lost taps) | Input unit test (R-022) + manual |
| S6 | All tunables editable live; saved values survive restart; editing tuning.ron hot-applies < 1 s | R-032 |
| S7 | Level edits in range.ron hot-reload < 1 s; bad edit never crashes | R-041 |
| S8 | No stuck states: 10 min of random input bot on the range (scenario test) ends with no depen failures > stuck_ticks and no NaN | R-075 |
| S9 | Builds and runs with `cargo run -p test-a16277` on macOS (primary), Linux; Windows once | CI + R-101 |
| S10 | Model swap-in proven: replacing the capsule visual with a skinned sample changes no sim output (replay hash identical) | R-095 |
| S11 | Zero heap allocations per tick after warm-up (240 ticks), in every scenario test and the 10-minute bot | `assert_zero_alloc_ticks` (R-006, R-046, R-075), tier-1 CI |
| S12 | Zero allocations per frame in our code with the UI hidden; allocations inside wgpu ≤ 150 per frame (ratchet down); UI-open allocations ≤ measured baseline + 10 % | frame harness + overlay (R-034) |
| S13 | CPU on the range, UI hidden, M1, release: tick p99 ≤ 0.5 ms; frame (1 tick + frame work) p99 ≤ 3.0 ms; every row in performance.md §2.2 within budget | overlay scopes, R-084 |
| S14 | GPU at 2560×1440, MSAA 4×, M1: p99 ≤ 4.0 ms on the range, ≤ 6.0 ms on the stress field; each pass within performance.md §2.3 | timestamp queries (R-085) |
| S15 | Process RSS ≤ 512 MiB on the range and the stress field; growth ≤ 1 MiB per 10 minutes after warm-up | overlay RSS, 10-minute soak (R-102) |
| S16 | No per-frame GPU buffer, texture, bind group or pipeline creation (`GpuCreations` = 0); draw calls ≤ 150 on the range, ≤ 300 on the stress field | counters (R-011, R-012, R-084) |
| S17 | Controller cost: `move_and_slide` ≤ 20 µs, `parkour_tick` ≤ 50 µs median; ≤ 64 queries per tick p99; regression gate +10 % local, +30 % in CI | benches (R-007, R-042, R-046) |
| S18 | Layout: every type in performance.md §4.1 has a size assert; no `Box<dyn` in the hot character/parkour/physics/render files | tests + CI grep (R-009) |
| S19 | Run speed 8.0 ±3 %; 90 % in ≤ 0.2 s; jump apex 2.6 ±0.1 m, airtime 1.1–1.3 s on `feel.ron` (F1–F3) | R-141 report |
| S20 | Wall run entry at 30°: 1.8–2.4 s, speed loss ≤ 5 %; three-phase arc visible (F4) | R-141, side by side with clip 02 0:04–0:07 |
| S21 | Curved walls (R ≥ 6 m, concave and convex) followed in 20/20 scripted runs with ≥ 95 % exit speed; ≤ 4 rays per tick (F5) | R-141, clip 04 0:52–0:56 |
| S22 | Air dash 4.5 ±2 % m in 0.16 s ±1 tick at 60 and 120 Hz; dash into a wall at 10–60° attaches to a wall run in ≤ 2 ticks (F6) | R-121, R-141 |
| S23 | Momentum: roll keeps 100 % speed; slide, vault and wall-jump keep ≥ 98 % per the rule table; boosted speed decays to run speed at 1.5 m/s² (F7) | R-112, R-122, R-141 |
| S24 | Camera: steady lag 1.1–1.5 m at 8 m/s, wall-run roll 14 ±1° in ≤ 0.2 s, dash FOV kick +10 ±1° (F8–F10); all camera feel off = identical replay hash | R-125, R-126, R-141 |
| S25 | Look: grid 1 m / 4 m, one colour per interactable type (7 accent kinds), one shadow, flat sky; GPU ≤ 3.43 ms planned (cap 4.0) incl. FX and AO; FX pools fixed, 0 allocs per frame | R-134…R-136, R-143 |
| S26 | Customization: a game crate adds a custom move and a profile with no engine edit; `Mode` ≤ 112 B; 0 allocs per tick; profile hot reload < 1 s; Ivan signs off the reference-feel pass | R-111, R-113, R-142 |

## After milestone 1 (approved 2026-12-16)
- **Game UI layer (D36, P19, R-172–R-175), after the R-142 feel sign-off:** egui stays debug-only; an engine-owned `game_ui` draws the HUD, title, pause, settings and confirm dialog (gamepad focus, keyboard parity, A/B prompts, fades and pulses, 5 % safe area, UI scale 80–120 %, world anchors for the lock-on reticle and enemy bar on the R-163 target dummy). Zero allocations per frame with the HUD and menus open. Budget F10 0.08 ms CPU, G11 0.10 ms GPU, from the slack (D21 amendment). Japanese localization deferred past the milestone. D39: ground ring decal under lock-on targets approved (G12 ≤ 0.02 ms GPU from the slack); font ships as a TTF asset file in the game folder, hot-reloadable. Spec: proposals/game-ui.md (kept outside the repo).
- **Combat and AI (D37, P18, R-162–R-170), milestone 2 phase after the R-142 feel sign-off; R-162–R-164 (sim only) may start earlier:** analytic hurt/hit capsules and sim-side frame tables in `combat.ron` on a 60 Hz combat clock, per-entity hitstop, lock-on targeting and camera framing, NPC controllers, per-archetype FSMs with attack tokens, grid flow-field navigation, authored perches and kunai projectiles. Scripted fights give identical event logs at 60 and 120 Hz. Tick cap stays 0.5 ms (AI LOD for tokenless far enemies); skinned-character cap 16. Spec: proposals/combat.md (kept outside the repo).
