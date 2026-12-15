# Rinne design pack v6

Design and specs for Rinne (Rust game engine, repo https://github.com/inshinrei/rinne) and its test game `test-a16277`. No code here; Ivan builds from `tasks.md`. Decisions D0–D28 are logged in `decisions.md` (D28 approved by Ivan on 2026-12-15, answered in the Models chat; D0–D21 approved by Ivan on 2026-12-14; D22 delegated to Core; D23 scope asked by Ivan; D24–D27 approved by Ivan, "go with yours"). **v6 = v5 + D28, the hero character budget:** LOD0 ≤ 40k triangles (target 30–40k), base colour + MikkTSpace normal map (tangents exported, never generated), ≤ 2 materials with alpha-cutout two-sided hair (alpha-to-coverage + alpha-tested shadows); new tasks R-156 and R-157; R-094 and R-096 amended; GPU plan 3.43 → 3.59 ms of 4.0. Disk compression and skinned LODs deferred (character-model.md §6). **v5 = v4 + Ivan's answers to Q12–Q15 and the character model handoff** ([character-model.md](character-model.md), tasks R-096 and R-144). **v4 = v3 + the Tachyon Flow feel pass:** customizable character core (D22), Tachyon-derived feel profile, air dash (our own design), emphasized wall runs, grey-box look with neon accents, and tasks P11–P16 to land it. No code here; Ivan builds from `tasks.md`.

## Read in this order
1. `decisions.md`: D0–D28. `open-questions.md`: the ranked list (Q1–Q15 resolved).
2. `goals.md`: milestone, non-goals, measurable success criteria (S1–S26: performance and memory S11–S18, feel and look S19–S26).
3. `engine.md`: architecture decisions D0–D23 and D28 (D24–D27 are logged in decisions.md), each with options and the approved pick; reference engines and what we borrow.
4. `performance.md`: the performance and memory standard (D21): CPU/GPU budgets, memory rules, data layout, concurrency, enforcement, review checklist. Every module has a "Performance & memory" section that follows it.
5. `feel.md` (v4): Tachyon-derived feel mapped to tunables in SI units, borrow vs skip, feel checks F1–F10. Derived from reference footage estimates; tuned in R-142.
6. `movement.md`: the parkour moveset (detection geometry, state machine, tunables, momentum, wall run v4, air dash §5.15, boost pad §5.16, rail family §5.17 STRETCH). The heart of the milestone.
7. `game.md`: the test range, zones Z1–Z17 mapped to moves, controls, grey-box look.
8. `tasks.md`: 105 ordered tasks in 17 phases (99 core incl. R-096, R-144, R-156 and R-157, + 6 STRETCH of which 4 are approved stretch after R-142 and 2 deferred); the perf harness is R-005…R-009; capsule walks on a plane at R-025; P11–P16 are the v4 feel work.
9. `modules/*.md`: per-subsystem types and signatures plus performance and memory; read when you reach the task that references them. v4 changes most in character, parkour, camera, animation, render, config, level.
10. `character-model.md` (v5, updated in v6 for D28: 40k budget, normal map, tangents, hair cards, validator checks, deferred optimizations): when Ivan's player model is needed (not before P9; ideally by R-095; required for a meaningful R-129 and R-142), model spec, clip list, import check R-096, stand-ins.
11. `needs.md`: engine-side asset needs (drafts, not sent; N-E12–N-E15 are v4, N-E16 is v5; N-E02, N-E03, N-E08, N-E16 updated in v6). `refs/tachyon-flow/`: source list and the feel analysis (no video files in the pack).

## Modules
| Layer | Modules |
|---|---|
| L0 | time, platform, config, diagnostics, mem |
| L1 | world, assets, input |
| L2 | physics, render, audio, camera |
| L3 | character, parkour, animation |
| L4 | app, level, ui, tooling · gameplay (game crate) |

## Conventions
Meters, seconds, Y-up, right-handed, -Z forward, f32. Fixed tick 120 Hz (approved, D2). Data files are RON (bank.json is the one JSON exception). Budgets and memory rules: `performance.md`.
