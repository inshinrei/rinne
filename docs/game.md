# test-a16277 — the test range

Status: **APPROVED 2026-12-14** (see decisions.md); **0.4 adds the grey-box look, the Dash control and the feel-course zones Z12–Z16 (Z17 STRETCH), D23.** Engine-side spec for the polygon that exercises every move. Visual/UI design of the real game comes later. Level is data: `games/test-a16277/assets/levels/range.ron` (`modules/level.md`), hot-reloaded.

## Layout
A 120 × 80 m grey slab at y = 0, grid 1 m minor / 4 m major (0.4). A central **hub** (spawn) with zones around it like clock positions; each zone ~20 × 20 m, separated by 4 m walkways. Zone signs = floating 3D text labels (debug UI). Kill plane at y = -50 → respawn at the zone's teleport.

~~~
          N (-Z)
   [Z7 Walls]   [Z8 Climb]   [Z9 Ladder/Tower]
   [Z4 Gaps ]   [ HUB/spawn ][Z5 Ledges]
   [Z1 Blocks]  [Z2 Slopes]  [Z3 Stairs]
   [Z6 Low ceilings/slide]   [Z10 Beams]  [Z11 Flow course: all moves chained]
          S (+Z)
~~~

## Zones
| Zone | Contents (exact) | Tests |
|---|---|---|
| Z1 Blocks | Row of 1×1 m-wide, 2 m-deep boxes at heights 0.25, 0.35, 0.5, 0.75, 1.0, 1.1, 1.25, 1.5, 1.75, 2.0, 2.3, 2.6 m (`Repeat`); second row same heights but 0.3 m deep (thin, vaultable) | step-up limit, vault vs mantle thresholds, max mantle, airborne mantle from jump |
| Z2 Slopes | Ramps at 10°, 20°, 30°, 40°, 45°, 50°, 60° (6 m long); a crest (two ramps apex); a bowl | slope limit, sliding down steep, crest launch, slide on downhill, stop_on_slope |
| Z3 Stairs | Stairs: 0.15/0.30 (normal), 0.25/0.25, 0.35/0.30 (limit), 0.40/0.30 (blocked); one with `smooth_collider` | step-up, ground snap going down, stair jitter |
| Z4 Gaps | Platforms at y=1 with gaps 1, 2, 3, 4, 5, 6, 7 m; a coyote ledge strip (walk off, jump late); a long gap with landing marks every 0.5 m | jump distance (walk/sprint/slide-jump), coyote, buffer, landing soft/hard |
| Z5 Ledges | Walls 2.2, 2.6, 3.0 m tall with 0.4 m-deep ledges; a long ledge 10 m with a gap and a 30° bend; a ledge with a ceiling above (no climb-up headroom, crouch-only headroom) | ledge grab, shimmy, stop at end/bend, climb-up standing/crouch/blocked, drop, jump back |
| Z6 Low ceilings | Tunnels 1.5 m (crouch), 1.1 m (crouch), 0.9 m (slide only) high, 10 m long; a ceiling 2.0 m above the ground for jump head-bump | crouch, auto-crouch, uncrouch headroom, slide under, ceiling bump |
| Z7 Walls | Parallel walls 4 m apart, 20 m long, 5 m tall (wall-run + wall-jump zig-zag); a single 12 m wall with a gap mid-way; a wall tagged `no_wallrun`; a 30 m pit under the corridor | wall run L/R, wall end, timeout, wall jump chain limit, same-wall cooldown |
| Z8 Climb | Walls 3.5 and 4.5 m high with ledges for wall-climb → ledge; a 6 m wall (unreachable: must kick off) | wall climb, wall-climb→ledge→climb-up, kick-off |
| Z9 Ladder | Tower 8 m with ladder, top platform with railing gap; a second ladder 3 m starting 1 m above ground (airborne catch) | ladder enter/climb/slide/jump-off/top mantle |
| Z10 Beams | Beams 0.3 m and 0.15 m wide, 10 m long, at 1 m and 4 m height; a beam with a 45° turn | narrow-surface speed cap, perch rule, falling off |
| Z11 Flow course | Linear course: slide under → vault → gap jump → wall run → wall jump → ledge → climb up → ladder → drop + roll. Timer start/finish sensors | chaining, momentum preservation, feel |
| Z12 Wall arena (0.4) | 20 m straight wall, 6 m tall, both sides (blue edge strips); concave and convex ArcWalls, R = 6, 8, 12 m, 90° and 180°, 6 m tall, 7.5° facets; an S-curve (convex into concave); a wall with a 3 m gap | wall-run arc and duration (20 m ≥ 8 m/s × 2.0 s), curved follow, entry angle window (marks at 15°, 30°, 45°, 60°), roll, chain via wall jump |
| Z13 Dash gaps (0.4) | Platforms at y = 1 with gaps 6, 9 (jump only), 11, 13 (dash needed: jump ≈ 8.8–10.4 m, +4.5 m dash), 15 m (impossible, fail test); a dash into a wall at 10°, 30°, 60° (attach, wall run); a head-on wall (bump); a low ceiling 2.2 m (dash under); a ledge 1.0 m above a dash path (ledge grace) | dash distance, charge refill (ground, wall run, wall jump, ledge), dash to wall run, bump, ceiling clamp |
| Z14 Pads and momentum (0.4) | Pink pads: flat forward pad, 30° lift pad, an air pad over a gap; a run of three pads with 10 m between (overspeed decays 1.5 m/s²) | pad boost, lift, overspeed decay, camera kick, shake |
| Z15 Roll drops (0.4) | Drops of 2, 3.5, 4.5, 6, 9 m onto grey (hard ≥ 11.5 m/s ≈ 3.9 m drop at g≈17); a 6 m drop with a wall run exit | soft, free zone, hard, roll window, roll speed kept |
| Z16 Chain course (0.4) | Linear course: pad → wall run (curved) → wall jump → dash → ledge → climb up → roll drop → pad, 150 m; timer sensors; all accents visible | momentum chaining, feel comparison against clips |
| Z17 Rails (STRETCH) | Swing bars and a 30 m zip line (approved stretch after R-142, D24); pole and pipe tunnel only if later scheduled (deferred) | rail family |
| Hub | Flat 20×20 m, distance markers, a 0.5 m and 1.0 m box, a 46° and 47° ramp side by side | quick sanity, slope-limit boundary |
| Stress | Off-range block field: 2,000 boxes in a grid (toggle from Level panel) | render + query budget |

## Feature → zone
| Move | Zones |
|---|---|
| walk / sprint / idle | Hub, all |
| crouch / uncrouch headroom | Z6, Z5 (crouch-only ledge) |
| slide (flat, downhill, under) | Z6, Z2, Z11 |
| jump, variable height, ceiling bump | Hub, Z4, Z6 |
| coyote time, jump buffer | Z4 |
| landing soft / hard / roll | Z4, Z9 (drop from tower), Z11 |
| vault | Z1 (thin row), Z11 |
| mantle (ground / airborne) | Z1, Z11 |
| ledge grab / hang / shimmy / climb-up / drop / jump back | Z5, Z8, Z11 |
| wall run | Z7, Z11, Z12, Z16 |
| curved wall run, camera roll | Z12, Z16 |
| air dash | Z13, Z16 |
| boost pad, overspeed decay | Z14, Z16 |
| roll drops | Z15 |
| wall jump | Z7, Z8, Z11 |
| wall climb | Z8 |
| ladder | Z9, Z11 |
| beam | Z10 |
| step-up / stairs / snap | Z3, Z1 (0.25/0.35 boxes) |
| slopes / steep slide / crests | Z2, Hub |
| unstuck / respawn | Z7 pit, kill plane, Reset key |

## Controls
| Action | Keyboard / mouse | Gamepad (gilrs, cheap) |
|---|---|---|
| Move | WASD | left stick |
| Look | mouse | right stick |
| Jump / vault / mantle / climb-up / wall jump | Space | A / Cross |
| Crouch / slide / drop / roll | C or Left Ctrl (Left Ctrl is awkward with WASD on Mac: default C) | B / Circle |
| Sprint (hold; unused with `auto_run`) | Left Shift | L3 or LT |
| Air dash (0.4) | Q | RB / R1 |
| Interact (ladder) | E | X / Square |
| Camera toggle TP/FP/Fly | V | Select |
| Reset to last safe / zone start | R | — |
| Debug UI | F1 · overlays F2 · pause F6 · step F7 · slow-mo F8 | — |
| Record / replay | F9 / F10 | — |
| Teleport zone 1–9 | 1–9 (with UI open) | — |
Bindings in `assets/input.ron`.

## Debug HUD (always on, small)
Crosshair · speed (h, v) m/s · mode + stance · grounded flag · fps · dash charge pip (0.4). With F1: all panels in `modules/ui.md`. Overlays: capsule, ground normal, velocity arrow, detection queries (persist 2 s), 3 s position trail coloured by mode.

## Player visual (placeholder)
Capsule 0.35 × 1.8 m with a nose cone showing facing; colour by mode (Grounded grey, Airborne blue, WallRun cyan, Ledge orange, Ladder yellow, Traversal magenta, Dash white). Flourishes rotate the visual root (JumpFlip, DashTwist, …, 0.4). Squash 10 % on hard landing (presentation only).

## Look: grey-box (0.4, D23)
Engine spec in modules/render.md; this is what the player sees.
- World geometry is flat grey and white with a subtle grid (1 m minor, 4 m major, fades past 40 m), one shadow, flat sky-blue clear colour and optional light fog. Floor mid-grey, walls light/mid grey, ledge and roof tops near-white, pits dark grey.
- Interactables carry neon edge strips, one colour per type and never reused: pad pink, wall-run face blue, ledge amber, ladder yellow, beam teal, hazard red, rail green (STRETCH, swing bar and zipline approved after R-142). Everything else stays grey so the signposting reads.
- Crease AO darkens wall-floor corners; no bloom, no textures, no post-FX other than speed lines at high speed.
- Feel course layout (Z12–Z16): engine-side constraints only; the layout itself comes from Design (needs N-E12). Derived metrics above: jump reach ≈ 8.8–10.4 m, dash +4.5 m, hard landing from ≈ 3.9 m, wall run ≈ 16 m of wall for 2 s, ArcWall R ≥ 6 m.
- We copy feel and the idea of grey blocks with neon cues, not any reference-game asset.
