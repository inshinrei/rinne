# Tasks — ordered implementation plan

Status: APPROVED 2026-12-14 (see decisions.md); **0.4 adds P11–P16 (D22/D23). P11–P15 land before the P10 gate; P16 is STRETCH (0.5, D24: R-150, R-151, R-153, R-155 approved stretch after R-142; R-152, R-154 deferred). 0.6 adds R-156 and R-157 (D28: hero normal map and cutout hair) after R-096 and amends R-094 and R-096. 0.10 adds P17 (D34): R-160 spring-bone hair after R-142, and R-161 GPU strand hair prototype, post-milestone and deferred; R-093, R-094 and R-096 use 128 joints. 0.11 syncs with main `339fb07` after PR #4 merged: R-002 completed, default features audio and parkour, the headless layer rule (D35). 0.12 syncs with main `38ded5d` after PR #5 merged: R-003 completed (logs on stderr, `RUST_LOG` fallback to `info`), R-004 accepts the `log_filter` wiring. 0.13 syncs with main `019e7c7` after PR #6 merged: R-004 completed, needs.md owner names shortened. 0.20 (D36, D37, approved by Ivan 2026-12-16): R-162–R-170 approved, R-171 split from R-040, R-172–R-175 added, sections reordered into execution order.** Do in order unless deps say otherwise. Sizes: S ≤ half a day, M ≈ 1–2 days, L ≈ 3–5 days. ★ = first playable. Each task ends green on `cargo fmt --check`, clippy -D warnings, `cargo test`.

## Overview

| Phase | Tasks | Visible result |
|---|---|---|
| P0 Scaffold | R-001…R-009 (9) | logs + config + perf harness (allocator, benches, scopes, profiles) |
| P1 Window and first pixels | R-010…R-014 (5) | lit cube on a grid plane |
| P2 First playable: capsule on a plane | R-020…R-025 (6) | capsule walks on a plane (R-025) |
| P3 Debug, tuning, diagnostics | R-030…R-034 (5) | live tuning + stats + frame/alloc overlay |
| P4 Physics and controller core | R-040…R-046 + R-171 (8) | walk the real level: slopes, stairs; R-171 Rapier query allocation check right after R-040 (D37) |
| P11 Customizable character core (D22) | R-110…R-114 (5) | generic MoveSet runtime, momentum rules, hot-reload profile; **R-110, R-112, R-113 land before R-050** |
| P5 Base moves | R-050…R-055 (6) | jump, slide, crouch, cameras |
| P6 Parkour moves | R-060…R-069 (10) | full parkour moveset |
| P7 Test range and workflow | R-070…R-075 (6) | complete test range, replays |
| P12 Reference moves: feel, air dash, wall runs (D23) | R-115…R-123 (9) | feel.ron feel, curved walls, air dash, boost pads, flourish events |
| P8 Rendering completeness | R-080…R-085 (6) | shadows, glTF, hot reload, GPU timings |
| P9 Audio and animation basics (+ R-096, R-156, R-157) | R-090…R-096, R-156, R-157 (9) + R-176 proposed | sounds, skinned sample model, player model import, normal map, cutout hair |
| P13 Camera, animation feel, FX (D23) | R-125…R-129 (5) | elastic camera, roll, shake, speed lines, trails, dust, lean + IK |
| P14 Grey-box look (D23) | R-134…R-136 (3) | 1 m / 4 m grid, flat sky + fog, crease AO, neon accents |
| P15 Feel course, checks, sign-off (D23) | R-140…R-143 (4) | feel course scene, F1–F10 checks, Ivan's feel pass, perf gate |
| P10 Polish and milestone gate | R-100…R-102 (3) | milestone 1 sign-off; **executes after P11–P15** |
| P18 Combat sim core (D37) | R-162…R-164 (3) | frame clock, frame tables, analytic hit volumes, hitstop, target dummy; may start before R-142 |
| P16 STRETCH: rail interactables | R-150…R-155 (6) | approved stretch after R-142 (D24): R-150, R-151 swing bar, R-153 zipline, R-155; deferred: R-152 pole, R-154 pipe slide |
| P15 add-on (0.5, D26) | R-144 (1) | ghost-run overlay, only after R-142 sign-off |
| P17 Hair (0.10, D34) | R-160, R-161 (2) | R-160 spring-bone hair, after R-142; R-161 GPU strand hair prototype, post-milestone, deferred |
| P19 Game UI layer (D36) | R-172…R-175 (4) | HUD, title, pause, settings, confirm; gamepad focus; world markers on the dummy; after R-142 |
| P18 Combat and AI (D37) | R-165…R-170 (6) | lock-on, NPC controllers, enemy FSMs + tokens, flow field, perches, projectiles, combat arena budget gate; milestone 2, after R-142 |

**Totals (0.41): 121 tasks = 107 (through 0.19) + 9 combat (P18, R-162–R-170, D37) + 1 Rapier allocation check (R-171, D37) + 4 game UI (P19, R-172–R-175, D36).** Of the 107: 99 core (incl. R-096, R-144, R-156, R-157), 6 STRETCH (P16: 4 approved stretch, 2 deferred), 2 hair (P17: R-160 after R-142, R-161 deferred). Done: 31 (R-001–R-014, R-020–R-025, R-030, R-031, R-032, R-033, R-034, R-040, R-041, R-042, R-043, R-044, and R-171).

R-176 (P9, hero skinning and shadow GPU cost on the M1) is **proposed, awaiting Ivan** and not counted in the 121.

Milestone scope (movement): P0–P7 + R-080, plus P11–P15 (all land before the gate). P8 rest and P9 (+ R-096, + R-156, R-157) are the "real engine" basics. P10 closes (R-100 engine defaults, R-102 acceptance). R-144 (ghost overlay) runs after R-142 sign-off and is not a gate for R-102. P16 approved stretch (R-150, R-151, R-153, R-155) runs after R-142 and is outside the milestone gate; R-152 and R-154 are deferred. P17: R-160 (spring-bone hair) runs after R-142 and is outside the milestone gate; R-161 (GPU strand hair prototype) is post-milestone and deferred. **0.20 (D36, D37):** R-171 runs right after R-040. P18 combat sim core (R-162–R-164) may run before R-142 once its deps are done. P19 game UI (R-172–R-175) and the rest of P18 (R-165–R-170, milestone 2) run after the R-142 sign-off. None of these is a gate for R-102.

**Execution order (0.20):** P0–P3, P4 with R-171 right after R-040, P11 (R-110, R-112, R-113 must exist before R-050), P5, P6, P7, P12, P8, P9, P13, P14, P15 up to the R-142 feel sign-off, P10 milestone gate; then P18 combat sim core (R-162–R-164, allowed earlier), P16 stretch, R-144, P17; then P19 game UI (R-172–R-175); then P18 combat and AI (R-165–R-170). The sections below follow this order. Ids are not renumbered; deps are the source of truth.

## P0 — Scaffold

### R-001 Approve decisions, unlock deps · S
- Status: completed 2026-12-15 (pull request 3)
- Goal: Ivan picks D1–D21 (done 2026-12-14, logged in decisions.md); update repo AGENTS.md and .cursor/rules/rinne.mdc to allow the approved crates, including the D21 additions (bumpalo, arrayvec, rustc-hash, criterion as dev-dependency, serde_json for the audio feature) and to point agents at performance.md and its review checklist (§8)
- API: —
- Deps: —
- Accept: decisions.md has dated entries; AGENTS.md lists allowed deps; CI green

### R-002 Module tree + layer check · S
- Status: completed 2026-12-15 (pull request 4)
- Goal: Create empty modules per engine.md D1 layers (L0: time, platform, config, diag, mem, math), feature flags audio/dev/tracy/alloc-count/parkour, with `default = ["audio", "parkour"]` (D22, D35). `parkour` is `#[cfg(feature = "parkour")]`; `audio` stays a module with a no-op stub when off
- API: all modules/*.md (empty pub mods)
- Deps: R-001
- Accept: the engine builds and passes clippy with default features, with `--no-default-features` and with `--all-features`; CI builds it with no default features and with all features. `tests/layers.rs` fails when a module imports a higher layer (same or lower is allowed) and when a headless module (`world`, `physics`, `character`, `parkour`, `config`) imports `render`, `audio` or `platform` (D35). It reads `use crate::…` and inline `crate::…` paths (types, calls, macro paths), including group and nested imports, and skips line and nested block comments, string, raw string and char literals. Every module in the layer table has a file and a `pub mod`, and every module file is in the table. Known accepted gaps: `use super::…` in a top-level module file and `use rinne::…` are not seen, and macro-generated paths are not seen; if the lexer needs another fix, move the check to `syn` (`full`, `visit`) as a dev-dependency. `tests/names.rs` (adopted in PR #6) fails when a tracked file, or its path, contains the old codename, the reference game name or a local absolute workspace path, case-insensitively; the pack copied into `docs/` must pass it as is

### R-003 Logging · S
- Status: completed 2026-12-15 (pull request 5)
- Goal: `init_logging` in the game binary installs tracing-subscriber with the default filter `info`; `RUST_LOG` overrides it. The subscriber is a game-binary dependency, not an engine dependency. The filter from config (`EngineConfig.log_filter`) comes in R-004
- API: gameplay.md `init_logging`; diagnostics.md `scope!`
- Deps: R-002
- Accept: `RUST_LOG=debug cargo run` prints startup lines with module targets on stderr, and stdout stays empty. Logs go to stderr; colour is on only when stderr is a terminal (`NO_COLOR` is not honoured on main `38ded5d`, because `.with_ansi` overrides it). An unset, empty or blank `RUST_LOG` uses the default filter (`info` in R-003; the config's `log_filter` since R-004); an invalid `RUST_LOG` prints a message to stderr and uses it too. 6 tests in `games/test-a16277/tests/logging.rs` spawn the binary and cover the default, `debug`, `warn`, empty, blank and invalid `RUST_LOG`
- Perf: no tracing events above trace level in tick or frame code (performance.md M6); installing the subscriber is the only allocation site

### R-004 Config load/save · S
- Status: completed 2026-12-15 (pull request 6)
- Goal: RON load/save with version + defaults-on-missing. `rinne.ron` is resolved beside the executable (`target/debug/` under `cargo run`), and `RINNE_CONFIG`, when set and non-empty, names another file
- API: config.md `EngineConfig` (`load_or_create`), `LoadedConfig`, `ConfigError`, `ConfigErrorKind`, `load`, `save`; gameplay.md `config_path`
- Deps: R-002
- Accept: Deleting `rinne.ron` beside the executable recreates it. `RINNE_CONFIG` names another file (the tests use it). `EngineConfig` is `#[serde(default, deny_unknown_fields)]`, so a missing `version` or `log_filter` takes its default and a missing `log_filter` loads as `info`. A leading UTF-8 BOM is ignored. A typo prints `path:line:col: msg` on stderr with `eprintln!` and exits 1, and leaves the file. A file with another `version` reports the version, even when it has unknown fields. `save` writes a unique tmp file beside the target and renames it; the tmp file is removed when the write or rename fails. A first-run write refused with a permission or read-only error prints a warning and the game continues with the defaults, and the file stays missing. A missing directory, or a parent that is a file, is a startup error that exits 1. A unit test round-trips. The game passes `EngineConfig.log_filter` to `init_logging`. `RUST_LOG` still overrides. `log_filter` is checked with `EnvFilter::try_new`; an empty, blank, or bad `log_filter` falls back to `info` with a message. An invalid `RUST_LOG` falls back to the config's `log_filter`. Config is cold startup code: nothing on the tick or frame path. Follow-up: `config_is_beside_the_executable_not_the_working_directory` in `games/test-a16277/tests/config.rs` copies the binary and then execs it, and in a parallel release test run on Linux it can fail with `ETXTBSY` ("Text file busy"). Fix: retry the spawn a few times on `ETXTBSY`, or hard-link the binary instead of copying it

### R-005 mem module: arenas, pools, buffers, budgets · S
- Status: completed 2026-12-15 (pull request 7)
- Goal: FrameArena (tick + frame), Handle/Pool/HandleMap, EventBuf, Scratch, MemBudgets inside EngineConfig
- API: mem.md all; config.md `EngineConfig.budgets`
- Deps: R-002, R-004
- Accept: Unit tests: a stale handle reads None after slot reuse (generation bumped); EventBuf overflow returns false and counts; Scratch push beyond the frozen capacity panics in debug; arena `begin()` takes `&mut self` (a doc-test marked `compile_fail` shows a borrow held across `begin()` is rejected); `size_of::<Handle<T>>() == 8` asserted; bench `arena_alloc` ≤ 10 ns per small alloc. Merged in pull request 7 (main `3a23f3b`): `FrameArena` panics past its configured capacity in every build, and the capacity counts alignment padding. The review fixes are in: `Pool::insert` grows the free list with the slab, so `remove` does not allocate after the pool grows; the Scratch panic test runs only with `debug_assertions`, so `cargo test --release` passes; the arena no longer checks capacity twice per allocation. Also shipped: `FrameArena::capacity`, `vec_with_capacity`, `fmt` growing with `try_reserve`, `Handle` implementing `Hash`, and `HandleMap::with_capacity`. `MemBudgets` is `#[serde(deny_unknown_fields, default)]` inside `EngineConfig.budgets`, and a missing `budgets` field loads the defaults. Bench `arena_alloc` reports throughput per 1024 allocs, about 1.2 ns per alloc. Optional: a release-only test that a `Scratch` push past the frozen capacity keeps the value and warns once
- Perf: this task creates the allocation vocabulary every later task uses; no module may add its own ad-hoc pool

### R-006 Counting allocator + zero-alloc harness · M
- Status: completed 2026-12-15 (pull request 8). The capacity-freeze check is not part of R-006: it needs `Sim` and the `Freeze` registry, so it ships with `assert_zero_alloc_ticks` in R-046
- Goal: `CountingAlloc` (per-thread const thread-locals, never allocates), `AllocTag` scopes, `NoAllocGuard` with `RINNE_ALLOC_TRAP`, closure-form `assert_zero_alloc`, capacity-freeze check
- API: diagnostics.md `CountingAlloc`, `AllocStats`, `AllocTag`, `alloc_scope`, `NoAllocGuard`, `testing::assert_zero_alloc`
- Deps: R-005
- Accept: A test binary with its own `#[global_allocator]` proves: a `Vec::push` growth inside the guard is detected; a pre-sized `Scratch` loop passes; an allocation on another thread is not counted; tagged scopes attribute to the innermost tag; counting overhead ≤ 25 ns per allocation; runs on macOS and Linux CI; the harness covers `Pool::remove` after the pool has grown past its `with_capacity` reserve and proves it allocates nothing. Merged in pull request 8 (main `6102588`): `CountingAlloc` forwards `alloc_zeroed` to `System` and counts it as one alloc; `NoAllocGuard` is `!Send` and `#[must_use]`, and its drop panics with the label unless the thread is already panicking; `RINNE_ALLOC_TRAP=1` writes `rinne: alloc while NoAllocGuard armed` to stderr on unix, then aborts; `CountingAlloc` is always compiled, and the `alloc-count` feature only decides which binaries install it (the test game under `--features alloc-count`, `tests/alloc_count.rs` always; CI runs both). `pool_remove_after_growth_allocates_nothing` drains the whole pool under the guard and fails if the R-005 free-list fix is reverted. The capacity-freeze check moved to R-046
- Note: a dealloc while the guard is armed counts, including dropping a `Vec` allocated before the guard. `AllocStats.bytes` is requested size, not bytes still live
- Perf: this is the instrument for S11 and S12; later tasks may not claim "no allocations" without it

### R-007 Criterion benches + A/B script · M
- Status: completed 2026-12-15 (pull request 9)
- Goal: criterion in `crates/rinne/benches/` (dev-dependency, `harness = false`), `[profile.bench]`, `scripts/perf.sh <base-ref>` (build base and head, run each benchmark id on base and then on head before the next id, compare criterion medians and 95 % CIs; critcmp table only when installed), `perf/baseline.ron` (query counts per scenario, size table), CI tier-2 job (same-job A/B)
- API: performance.md §7.2, §7.6, §7.8; first benches: `scope_overhead`, `arena_alloc`, `pool_insert_remove` (others arrive with their modules)
- Deps: R-005, R-008, R-009
- Accept: `cargo bench` runs on macOS; `scripts/perf.sh main` prints median ± 95 % CI per bench and fails on > +10 % with non-overlapping CIs (local) or > +30 % (CI mode); the script prints the benchmark-honesty checklist; a CI job runs A/B on a PR. Merged in pull request 9 (main `2f4fab4`): `crates/rinne/benches/perf.rs` holds `arena_alloc`, `pool_insert_remove` and `pool_churn_1024`; `[profile.bench]` inherits release with `debug = 1`. `scripts/perf.sh <base-ref> [--ci]` builds base and head with `--locked` in separate temp target dirs, runs each benchmark id on base and then on head before the next id (the `--ci` rerun uses head then base), and compares criterion medians and 95 % CIs itself; `scripts/perf.sh --check <base-dir> <head-dir> [--ci]` compares existing criterion dirs. Local mode fails on > +10 % with non-overlapping CIs, `--ci` fails on > +30 % and prints a `::warning::` annotation above +10 %; a bench missing on head fails, a bench only on head passes, and no benches at all fails. `--ci` mode runs in the `perf-tier2` job on pull requests, with a 20-minute timeout. `perf/baseline.ron` is an empty scaffold (`queries: {}, sizes: {}`) that rejects unknown fields. The thresholds are read from the §7.6 table. Optional follow-ups from the review: N10, move the two inline Python programs out of the bash heredocs (`perf.sh:113`, `:243`) into a separate script; also fix the macOS `/bin/bash` 3.2 parse failure at `perf.sh:97` and `:108` by putting the `[[ =~ ]]` regex in a variable, and add a bash 3.2 syntax check; N11, the bench ids are doubled (`arena_alloc/arena_alloc`), so rename them in one PR if at all; from the PR #11 recheck, bench executables are paired by position (`perf.sh:423-440`): pair them by name before a second bench file is added. The same base code measured 1083 ns in one session and 1459 ns in the next, so absolute times are not compared across sessions.
- Perf: thresholds live in performance.md §7.6 and nowhere else
- Note: `scope_overhead` is not in this change. `scope!` is R-008. Shipped benches are `arena_alloc`, `pool_insert_remove`, and `pool_churn_1024`. `[profile.bench]` is set. The other profiles in performance.md §7.7 stay with R-009. `critcmp` is not installed in CI. The job's median lines come from this script. The critcmp table is printed only when `critcmp` is on `PATH`.

### R-008 Profiling scopes core · S
- Status: completed 2026-12-15 (pull request 10). R-033 confirmed the zones in Tracy. tracy-capture 0.15.1 recorded the live phase names from a client built as Tracy 0.15.0.
- Goal: `scope!` → `SpanRing` record (+ Tracy zone with feature `tracy`), `Counter` enum, `Diagnostics` with 8,192-sample rings; no tracing spans in the tick
- API: diagnostics.md `scope!`, `SpanRing`, `Counter`, `Diagnostics::{set, record_frame, percentile}`
- Deps: R-005, R-006
- Accept: `scope!` ≤ 50 ns (bench `scope_overhead`) and 0 allocs under `NoAllocGuard`; nested depth recorded; `percentile` allocates nothing; with `--features tracy` zones appear in Tracy (manual check)
- Perf: scope names are the ones in performance.md §2.2

### R-009 Profiles, target-cpu, size asserts, tier-1 CI · S
- Status: completed 2026-12-16 (pull request 12)
- Goal: `[profile.*]` from performance.md §7.7, `.cargo/config.toml` (`target-cpu=apple-m1` on aarch64-apple-darwin), size-assert test scaffold (each type in §4.1 gets its `const _: () = assert!(..)` when the type is created), CI job `perf-tier1` (zero-alloc harness, size asserts, capacity freeze, `Box<dyn` grep)
- API: performance.md §4.1, §7.6, §7.7
- Deps: R-002, R-006
- Accept: `cargo build --release` uses lto fat, 1 codegen unit, panic abort (a test reads the resolved profile); `cargo test` runs on macOS and Linux with the default test profile (unwind); lto fat vs thin build time and runtime difference recorded in the task notes; tier-1 job green. From R-007 (N13): `perf/baseline.ron` is still the empty scaffold (`queries: {}, sizes: {}`); fill its `sizes` table with the §4.1 sizes here. The `queries` counts are filled by the first task that counts queries. From R-008 (N10): a Miri job next to tier-1 runs `cargo +nightly miri test -p rinne --test scopes`. From the alignment review: `perf.sh` builds with the config flags plus the align flag, and the run-mode test checks both
- Perf: any later PR that changes a §4.1 size edits the table in the same PR
- Note: One cold `cargo build --release -p test-a16277` on an M1 Pro (10 cores, load 8.9 to 13.2) on 2026-12-16. Fat wall 15.91 s, user 26.58 s. Thin wall 13.90 s, user 28.57 s. The game rustc line was `opt-level=3`, `panic=abort`, `codegen-units=1`, `target-cpu=apple-m1`, and `lto=fat` or `lto=thin`. One sample each, and user time went the other way, so the 2 s wall gap is not a build-time result. `arena_alloc` median 2.4755 µs fat and 2.4611 µs thin per 1024 allocs (2.42 ns and 2.40 ns each), 30 samples, warm-up 1 s, measurement 3 s. The 95 % intervals overlap. No measurable runtime difference. Capacity freeze stays with R-046. Cargo forces unwind for `cargo test` and `cargo test --release`, so the bench profile does not set `panic`. A §4.1 row marked ≤ is a ceiling. The task that adds that type asserts `size_of::<T>() <= N`. An exact row asserts `size_of::<T>() == N`. Optional follow-ups from the PR #12 review: the Miri job runs on floating `nightly` (pin a dated nightly if it starts flaking) and does not run Tree Borrows (`-Zmiri-tree-borrows`, about 30 s more); a killed `resolved_release_profile` test leaves `/tmp/rinne-profile-<pid>` behind; the `Box<dyn` scan misses type aliases (`type B<T: ?Sized> = Box<T>; B<dyn Send>`), a comment before `<` (`Box/*c*/<dyn Send>`), and a nested block comment.

## P1 — Window and first pixels

### R-010 Window + app loop · M
- Status: completed 2026-12-16 (pull request 13)
- Goal: winit window, `run(config, game)`, `Game` trait, close/resize
- API: app.md `Game`, `Ctx`, `run`; platform.md `Window`, `PlatformEvent`
- Deps: R-003, R-004
- Accept: Empty window opens on macOS; resize/close work; Retina scale logged. Budgets are validated when the config loads: `MemBudgets::check()` runs from `EngineConfig::load_or_create`, and a value out of range (for example `frame_arena_kib` of 0 or `u32::MAX`, which today panics at startup with a bare "out of memory") prints `path: field: value out of range` and exits 1 instead of panicking
- Perf: the winit callback adds no allocation per event after warm-up (counted, informational)
- Note: The window is a real winit window. `rinne::run` owns the event loop with `ControlFlow::Wait`. `Ctx` holds `config`, `window`, `mem`, and `diag`. `MemBudgets::check` runs from `load_or_create` and from `run` before `Arenas::from_budgets`. Each window side must be in `1..=16_384`; `load_or_create` and `run` reject any other side before the window opens. `PlatformEvent` has no `Input` variant yet (R-022). There is no cursor grab. `WindowConfig` is `title` and `size`. `vsync` and `fullscreen` arrive in R-011 with the surface. `Game::ui`, the other `Ctx` fields, and the phase loop are later tasks. On Linux, tests and the test game run under `xvfb-run -a` (CI installs `xvfb` and `libxkbcommon-x11-0`); the Linux close test sends `WM_DELETE_WINDOW` to the window over X11 itself, so it needs no window manager. Optional follow-ups from the PR #13 review: N8, `read_until` in `games/test-a16277/tests/window.rs` rescans the buffer and the pid is unused on Linux (cosmetic); N9, the test's X11 loader leaks the display if a symbol lookup fails after `XOpenDisplay`; N10, no test catches a double `shutdown`: removing the once-only guard in `shutdown_once` still passes the suite (the engine is correct).

### R-011 wgpu surface + clear · S
- Status: completed 2026-12-17 (pull request 15, merge `64824d1`)
- Goal: Device, surface, present clear colour, resize, vsync. Pin `wgpu` 30, the major `egui-wgpu` 0.38 depends on, so the tree has one `wgpu`. Move to 31 when an `egui-wgpu` release depends on it.
- API: render.md `Renderer::new/resize/draw` (clear only)
- Deps: R-010
- Accept: Window shows the `sky_flat` clear colour; `RenderApi.clear` replaces it in the task that lands `RenderApi`; no validation errors; resize stable; `cargo tree -i wgpu` shows one wgpu, major 30
- Perf: all device, surface and target creation goes through `GpuFactory`; `GpuCreations` = 0 per frame after warm-up; targets sized per performance.md G-5
- Note: `Renderer::new`, `resize`, and `draw` clear the swapchain to linear sky_flat `0.397, 0.552, 0.730`. A 1x1 `Rgba8UnormSrgb` readback on Metal was `169, 196, 222, 255` on both samples. `WindowConfig.vsync` defaults on (`Fifo`). Off is `AutoNoVsync`. `fullscreen` defaults off and is borderless when on. A zero size does not configure. A repeated size does not configure again. `GpuFactory` counts the surface, the device, and `configure`. The app records that count, then resets it, so a frame includes creates since the previous frame. The second draw and a same-size resize report 0. A new size reports 1. The device asks for `Limits::default()`. A surface with no sRGB format returns `RenderError::Capabilities`. wgpu calls in `draw` run under `AllocTag::Wgpu`. Outdated reconfigures from the window and redraws. Timeout redraws. A repeated Lost is an error. The resize smoke waits until a draw has run at 800x600, then the next settled frame reports `gpu_creations 0`. The alloc smoke logs the max wgpu allocs over 100 frames and fails above 150. wgpu is pinned at `=30.0.1` with `std`, `metal`, `dx12`, `vulkan`, and `wgsl`. `cargo tree -e features -i wgpu` shows one wgpu. Linux CI installs `mesa-vulkan-drivers` so lavapipe can present. Targets beyond the swapchain stay with later tasks. Optional follow-up from the PR #15 review: N8, `Renderer::draws` and `drawn_size` count draw attempts (Timeout, Occluded and Outdated included), not presented frames, and are public on `Renderer` only for the test game; if they stay, count only presented frames or mark them as diagnostics.

### R-012 Mesh pipeline + primitives · M
- Status: completed 2026-12-17 (pull request 17)
- Goal: Upload `MeshData`, unlit pipeline, fixed camera, draw a cube and plane
- API: render.md `MeshRenderer`, `Material`, `primitives::*`, `DrawItem`
- Deps: R-011
- Accept: Cube on plane visible from a hard-coded camera
- Perf: transforms go through a `FrameRing` (no per-frame buffer creation); one shared unit cuboid mesh; measure `queue.write_buffer` against `StagingBelt` and keep the cheaper (performance.md G-2)
- Note: `DrawItem` is 72 bytes and `ModelRows` is 48. `Affine3A` is 64, so the model is three rows and there is no stored sort key. `palette_base` `u32::MAX` means no skin. `Renderer::new` builds the unlit pipeline and the two frame rings, then resets the factory count. The test game calls `show_cube_on_plane` in `init`, which uploads one shared unit cuboid and draws a floor slab (scale `8, 0.05, 8`) then a cube at `(0, 0.5, 0)` from eye `(4, 3, 4)`, then `take_creations`. A second call returns `cube scene is already installed`. Rings use `queue.write_buffer`. A full ring writes the items that fit, counts the dropped items in `OverflowDrops`, and the frame draws that prefix. On Metal (Apple M1 Pro), over 100 iterations after 3 warmup writes, `write_buffer` made 1700 wgpu allocs in 24.1 ms and `StagingBelt` made 2603 in 19.2 ms. On lavapipe the same comparison was 2100 allocs in 2.8 to 3.2 ms against 2703 in 3.5 to 4.0 ms. `write_buffer` stays. The comparison test is ignored and prints the backend. A 64×64 `Rgba8UnormSrgb` readback was 1552 sky, 2330 floor, 214 cube, and 0 other pixels, with per-channel tolerance 3. The alloc smoke over 100 frames logged `ours_allocs 0` and `wgpu_allocs 2` on Metal, and `ours_allocs 0` and `wgpu_allocs 101` on lavapipe (81 with 0 draws). Cylinder and capsule quads use one normal per face. `capsule` height is the cylinder length, so the mesh is that plus two radii. `stairs` builds each step from the base. `glam` is `=0.34.3` with `std`. `bytemuck` is `=1.25.2` with defaults. View and projection come from `glam::camera::rh`. The projection is the directx matrix, z from 0 to 1 and y up.

### R-013 Depth + Lambert + sun + hemisphere · S
- Status: completed 2026-12-17 (pull request 18)
- Goal: Depth buffer, lit.wgsl, bind group 0/1/2 layout
- API: render.md `Sun`, `Hemisphere`, `RenderFrame`
- Deps: R-012
- Accept: Cube faces shade differently; changing sun dir in code changes shading
- Perf: first GPU timings of the opaque pass at 2560×1440 recorded in the task notes (target ≤ 2.0 ms p99 with MSAA, performance.md §2.3)
- Note: `draw` takes `&RenderFrame`. `Ctx` owns that frame, sized from `max_draw_items`, and the draw scratch is frozen before `init`. Depth is `Depth32Float`, compare `Less`, clear 1.0, sample count 1. A new size counts 2 (`configure` plus the depth texture). A same-size resize creates nothing when depth already exists. `reconfigure` configures an outdated surface and rebuilds depth only when the size changed. A zero side drops depth, and `draw` returns `Shown` without encoding. A `Lost` retry configures the surface and does not rebuild depth. Group 0 is the 144-byte frame uniform (vertex and fragment): view-projection, eye, sun direction, sun radiance (`color * intensity`), hemisphere sky, hemisphere ground. Group 1 is the 32-byte material uniform (fragment): base colour and `unlit`. Group 2 is the model-row storage buffer (vertex). There is no `light_view_proj` and no shadow texture. `Sun.shadows` is unread. The vertex shader multiplies the normal by the cofactor of the 3×3. The fragment is Lambert plus a hemisphere, and `unlit` replaces that with the albedo. The cube and the floor are lit. The default sun direction is `normalize((-0.35, -0.80, -0.50))`, colour `(0.55, 0.52, 0.47)`, intensity 1. Hemisphere sky is `(0.55, 0.60, 0.68)` and ground is `(0.30, 0.30, 0.32)`. One frame writes the model rows with one `queue.write_buffer`. Readbacks, per-channel tolerance 3: the lit cube has 214 non-sky pixels and a face gap of 133; flipping the sun drops the gap to 67 and the absolute RGB difference is 22146. A tilted non-uniform scale reads back `[189, 181, 173]`, matching the cofactor and not a plain 3×3 multiply (`[117, 113, 111]`). A nearer red quad occludes a blue one (`[255, 0, 0, 255]`). An unlit quad reads back as its base colour `[124, 170, 231]`. GPU time is the ignored test `opaque_pass_time_at_1440p`: offscreen 2560×1440, sample count 1, two draws. That device alone enables `Features::TIMESTAMP_QUERY`. Production `request_device` does not. Apple M1 Pro, Metal, timestamp period 1. The cargo test profile is dev `opt-level` 1. Three runs of 100 samples after 3 warmup draws. The first two had load about 4.30 5.71 7.42 and 3.39 4.90 6.84. The third followed the workspace test suite, and its load was not recorded. The cube pass is an ordinary end minus start. The second and third runs reversed 0 of 103 cube passes. Medians 0.1951 ms, 0.1946 ms, and 0.1949 ms. p99 0.2510 ms, 0.1996 ms, and 0.2013 ms. Max 0.2636 ms, 0.2048 ms, and 0.8380 ms. The 0.838 ms figure is one sample. The second run's other cube samples sit in 0.189–0.205 ms. The first run counted 103 reversed timestamps out of 206 and did not split the series. The second and third runs reversed all 103 empty clears and none of the cube passes, so the empty pass's absolute tick difference is not a pass time and is not the limiter. The cube number is a 1440p colour and depth clear plus two draws. It does not close the task's 2.0 ms MSAA target, and it is not row G2. G2 stays 2.10 ms for the full greybox at MSAA 4×. MSAA stays R-081. The centre pixel was `[185, 189, 196, 255]`, not the sky. The test finished in 0.14 s because each sample maps a buffer. That wall time is not the GPU time.

### R-014 Greybox grid material · S
- Status: completed 2026-12-18 (pull request 19)
- Goal: Triplanar world grid in lit.wgsl (0.3 spec 1 m / 0.25 m; **superseded by R-134 to 1 m minor / 4 m major**; build it with the 0.4 `GridParams` fields from the start)
- API: render.md `GridParams`
- Deps: R-013
- Accept: Grid lines continuous across adjacent boxes; 1 m squares measurable
- Note: `GridParams` is `minor`, `major`, `minor_strength`, `major_strength`, and `fade_start`. Defaults are 1 m, 4 m, 0.06, 0.14, and 40 m. `Material.grid` is `None` or `Some`. The group-1 uniform is 48 bytes. `grid_on` is 0 when `grid` is `None`. Lines are world-space. A face whose largest normal component is above 0.9 uses one plane. Otherwise the three planes blend by the squared normal. Line width is 1.2 px through `fwidth`. Minor lines fade from `fade_start` to twice that distance. Major lines stay. The demo floor and cube use the defaults. On Apple M1 Pro the 256² grid tests measured ridge world-x values -4.001, -3.001, -2.000, -1.000, 0.001, and 1.001. Both sides of the shared face at x = 2 read `[6, 6, 6]`. The cell center read `[255, 255, 255]`. With `fade_start` 5, a minor line at 1.66 m read `[0, 0, 0]` and the same line at 20.0 m read `[255, 255, 255]`. Those three tests use unlit white, minor strength 1, and major spacing 100 m. The same camera with `GridParams::default()` reads cell centres `[255, 255, 255]`, minor lines `[248, 248, 248]`, and major lines `[231, 231, 231]` except x = 4, which reads `[232, 232, 232]`. `grid: None` still reads back the unlit base colour. The 64² cube-on-plane readback, which does use the defaults, was sky 1552, floor 2330, cube 214, faces +X +Y +Z, 0 other.

## P2 — First playable: capsule on a plane

### R-020 Fixed step + interpolation · M
- Status: completed 2026-12-18 (pull request 20)
- Goal: Accumulator, tick_hz=120, clamp, alpha, pause/step/scale
- API: time.md `Time`, `FixedStepper`, `Timer`
- Deps: R-010
- Accept: Unit test: N real seconds → N×hz ticks; dropped-time warning at clamp
- Perf: `FixedStepper` and `Timer` allocate 0 (`NoAllocGuard` test); `max_ticks_per_frame` = 8 caps the catch-up spiral
- Note: `Time` is 48 bytes and `Timer` is 4. The sketch in `modules/time.md` says `Time` is 56 B. `unspent_ticks` counts ticks, and `elapsed` is `tick * (1/hz)` as f64. 240 frames of 1/120 at 120 Hz run 240 ticks with elapsed 2.0. A 1 second hitch with `max_ticks_per_frame` 8 returns 8 and `dropped_ticks` 112. The first frame of a discard run logs `dropped sim time` at warn on target `rinne::time`, with that frame's discarded count and the running total. The next discard frame in that run does not. `alpha` stays below 1. A remainder that rounds to 1 as f32 counts as one tick while the frame still has room. `scale` 0.5 over 1 second of frames runs 60 ticks and leaves `tick_dt` unchanged. Pause holds the tick. `request_single_step` runs one tick on the next paused `advance`. A steady `advance` and `Timer::tick` allocate 0 under `NoAllocGuard`. R-021 calls `advance` from `step_frame`. Desktop `modules/time.md` matches the repo file. Desktop was not edited.

### R-021 World + transforms + extract · M
- Status: completed 2026-12-18 (pull request 21)
- Goal: hecs world, Transform/Prev/Global, hierarchy, extract → RenderFrame
- API: world.md all; render.md `extract`
- Deps: R-013, R-020
- Accept: Spinning cube driven by a tick system renders smoothly at 60 and 120 Hz display
- Perf: `extract` fills a reused `RenderFrame` (0 allocs, test with 2,000 Static entities); Static entities are skipped by `store_prev` and `propagate_transforms`; size asserts: Transform 48 B, GlobalTransform 64 B, MeshRenderer 20 B
- Note: `hecs` is `=0.11.2` with default features. Those pull `foldhash`, `hashbrown`, and `spin`, which are not direct dependencies. `smallvec` is `=1.16.6` with its defaults. `Children` is `SmallVec<[Entity; 4]>`. `Transform` is 48 B, `PrevTransform` is 48 B, `GlobalTransform` is 64 B, and `Visible` is 1 B. `MeshRenderer` stays 20 B. `Resources`, `Name`, combat components, fog, debug draw, and FX are omitted. `extract` takes the frame arena and writes `DrawKey` values there. The material index is the high 32 bits and the mesh index is the low 32. The keys die when `extract` returns. `Time::new(120)` and `FixedStepper::new(8)` live on the loop. `step_frame` calls `advance`. Each tick runs `store_prev`, `fixed_update`, and `flush`. Each frame runs `update`, `propagate_transforms`, `extract`, and `flush`. A dynamic child of a `Static` parent uses that parent's spawn global. A `Static` child keeps the global written when it was parented. 2,000 `Static` entities run 1,000 `store_prev` calls and 600 frames with 0 allocations. `real_dt` of 1.5/120 extracts the pose halfway between tick 0 and tick 1. `real_dt` of 2.5/120 extracts the pose halfway between tick 1 and tick 2. The cube yaws `tick_dt * TAU` per tick. Identical mesh and material items are one `draw_indexed`. The floor and the cube stay two draws. The close smoke waits up to 8 seconds. A node with 5 children allocates 0 in `propagate_transforms`. `flush` writes `GlobalTransform` for a `Static` inserted through the command buffer, parents before children. Desktop `modules/world.md` says `GlobalTransform` is 64 B, and Desktop `performance.md` O2 says 12–64 B. Those two lines were copied. Desktop was not edited.

### R-022 Input + action map · M
- Status: completed 2026-12-18 (pull request 22)
- Goal: Raw state, bindings RON, `InputFrame` latch with edge accumulation
- API: input.md all; platform.md `RawInput`
- Deps: R-020
- Accept: Unit test: press+release inside one frame yields pressed in exactly one tick; input.ron edits apply on restart
- Perf: `handle` and `latch` run under `NoAllocGuard` with 1,000 events; `BindingTable` is a fixed ArrayVec
- Note: `BINDINGS_VERSION` is 1 and is not `config::VERSION`. A missing `input.ron` is written from the defaults and then loaded. A version mismatch is reported before an unknown-field error. More than 64 button rows or 16 axis rows is `ConfigErrorKind::Range`, and the file is left untouched. Defaults are mouse sensitivity 1, pad look speed 1, radial deadzone 0.2, and invert-y off. `pad_look_speed` stays on `Bindings` and is not applied. Multi-bind is OR. `handle` recomputes held from the raw bits. `pressed` and `released` clear in `latch`. Mouse delta clears in `finish_frame` and stays across `latch`. Focus loss clears that delta and the wheel, and `handle` ignores events until focus returns. A non-finite or negative `mouse_sensitivity`, or a `pad_deadzone` outside `[0, 1)`, is `ConfigErrorKind::Range` and the file stays. The first latch returns tick 1. `step_frame` passed yaw and pitch 0 until R-023, which passes `CameraRig` yaw and pitch. `RINNE_INPUT`, when set and non-empty, replaces `input.ron` beside the executable. `InputFrame` is 40 B and `ActionSet` is 4 B. `RawInput` is asserted at most 16 B and `PlatformEvent` at most 24 B. `scope!("input.latch")` wraps `latch`. Pad button and stick types exist so a binding can name them. gilrs polling, combat actions, `UiInput`, cursor capture, and hot reload stay on later tasks. `translate_key` takes the public key fields. `glam`'s serde feature stays off, and `InputFrame` stores `Vec2` as a pair of `f32`.

### R-023 Mouse look + cursor capture · S
- Status: completed 2026-12-19 (pull request 23)
- Goal: Raw mouse delta → yaw/pitch, capture on click, release on Esc/focus loss
- API: platform.md `set_cursor_captured`; camera.md `CameraRig.yaw/pitch`
- Deps: R-022
- Accept: Mouse looks around on macOS (Confined/Locked fallback logged); Esc frees cursor
- Note: `CameraRig` was yaw and pitch, 8 bytes. One pixel at sensitivity 1 turns 0.002 radians. Yaw wraps into `[-PI, PI)` after each step, so one pixel stays 0.002 radians after a million pixels left or right, and a zero delta leaves yaw 0. Mouse right looks toward `forward × up` when the view looks down -Z, which is +X. Mouse down looks down. Pitch clamps at ±89°. `from_rotation` matches the default camera forward within 1e-4. The capture flag lives on the loop, not on `Ctx`. A left press while free captures. A second left press does not release. Escape while captured releases. Focus loss releases and does not capture again on focus gain. Each tick latches yaw and pitch. Window input and focus go through one `PlatformEvent` dispatch. A debug build with `RINNE_FEED=glue` feeds that dispatch in the live loop. A release build does not read `RINNE_FEED`. `set_cursor_captured(true)` tries Locked, then Confined, and logs `cursor Locked`, `cursor Confined`, or `cursor Free`. Release does not log. On this Mac the cursor smoke logged `cursor Locked` and then `shutdown`. R-024 moves the rig onto the world and writes the eye when the rig has a target. `CameraMode`, pad look, and gilrs stay on later tasks. Desktop `modules/platform.md` gained the R-022 shipped note and the `button` field name. Desktop `modules/app.md` gained the R-022 loop note. Desktop `modules/camera.md` differed only by a `proposals/` link, which was not copied. Desktop was not edited.

### R-024 Third-person orbit camera (no collision yet) · S
- Status: completed 2026-12-20 (pull request 24)
- Goal: Orbit around a target entity with offset/distance
- API: camera.md `CameraRig`, `update_camera` (TP only)
- Deps: R-021, R-023
- Note: `CameraRig` is a world component. `size_of::<CameraRig>()` is 36. `ThirdPersonParams` defaults are pivot offset `(0, 1.5, 0)`, distance 4 m, and shoulder 0.4. The rig is not on `Ctx`, and the loop does not keep a copy. `ensure` runs after `Game::init` and spawns a rig only when `init` did not. `aim` turns that rig while the cursor is captured and returns yaw and pitch. `update_camera` writes `CameraView.rot`. With a resolved target the eye is `pivot - forward * distance + right * shoulder`. Yaw 0 and pitch 0, target at the origin, put the eye at `(0.4, 1.5, 4.0)`. Yaw `PI/2` and pitch 0 put it within 1e-5 of `(4.0, 1.5, -0.4)`. A static target uses the global translation. An unparented dynamic target at alpha 0.5 between the origin and `(10, 0, 0)` orbits `(5, 0, 0)` plus the pivot offset, so the eye is `(5.4, 1.5, 4.0)`. A parented dynamic target uses the global translation, not the local position. No target, a despawned target, or no rig leaves a pre-set eye in place. No rig leaves the whole view in place. After one warmup, `aim` and `update_camera` allocate 0. Fov, near, and far are not written. The test game uploads `primitives::capsule(0.35, 1.1, 12)`, spawns it `Static` at `(0, 0.9, 0)`, and sets the pivot offset y to `1.5 - 0.9` so the pivot stays 1.5 m above the ground. The spinning cube moves to x = 2. `CameraMode`, first person, fly, feel, and the spring-arm cast stay later. Desktop `modules/camera.md` and `modules/app.md` had no spec delta beyond shipped notes and a `proposals/` link, which was not copied. Desktop `modules/render.md` supplied the `extract` arena parameter. `performance.md` matched. Desktop was not edited. A pitch of -0.5 rad puts the eye at `(0.4, 1.5 + 4*sin(0.5), 4*cos(0.5))`. `ensure` on an empty world spawns one rig from the view rotation. A target with only `Transform` uses that position. `frame_camera` propagates, then writes the eye at `Time.alpha`. The test game logs `orbit_eye` for the capsule pivot and `bare_yaw` when init spawns no rig. The overview done count is 19.
- Accept: Camera orbits a static capsule

### R-025 Capsule walks on a plane ★ · M
- Status: completed 2026-12-21 (pull request 25)
- Goal: Character with analytic ground y=0 (no physics yet), Quake accel/friction, sprint, facing turn
- API: parkour.md `Character`, `MoveIntent`, `Tunables.ground` (subset), `tick` (Grounded only)
- Deps: R-022, R-024
- Note: `Character` lives in `character` and is 36 bytes. The task text names it on parkour. `pos` is the feet. Default facing is -Z. `vel.y` stays 0. `MoveIntent` is 32 bytes. `from_input` maps `move_axis` through the camera yaw. Yaw 0 and W move on -Z. Yaw `PI/2` and W move on -X. D is camera right. `GroundTun` defaults are walk 4, sprint 7.5, accel 10, friction 8, stop 1.5, turn 720 deg/s, and cone 50 deg. `Tunables` is version 1 plus that ground group. `tick` pins y to 0, turns facing toward the wish, then applies friction and accelerate. A non-finite `dt`, including `+inf`, returns after pinning y and does not move. Friction first holds a 120 Hz tick on the wish speed. Accelerate first lands about 6.7 percent low. `from_input` clamps a finite wish length to 1. A non-finite axis stays idle. `tick` clamps a finite `wish_mag` into 0..=1, so a direct intent with mag 2 stays on the table speed. A non-finite mag is idle. Sprint needs the sprint button and a facing inside the cone, so a 90 degree strafe stays at walk speed on the first tick. Three seconds at 60 Hz and at 120 Hz land on 4.0 and 7.5 within 2 percent. Releasing input reaches speed 0. After one warmup, `tick` and `from_input` allocate 0. Two debug runs of 100000 ticks, at load 8.62 on 10 cores, had batch means 34.8 ns and 123.3 ns. The slower run's per-call p99 was 167 ns. 0.15 ms is 150000 ns, about 900 times that sample. The capsule is dynamic. Feet sit at y = 0 and the mesh center is at 0.9. A 0.12 cube child at local `(0, 0.15, -0.7)` shows facing. `RINNE_SMOKE=walk` calls `set_focused(true)` and holds W and Shift. It logs after 120 latched ticks that carried that input, and it does not step past that count. The log is `walk_feet -4.936635 0 -4.936635 7.499999`. That is 120 sprint ticks from rest in the default camera frame, the view at `(4, 3, 4)` looking toward the origin. The window test builds the same intent through `Input` and `tick` and checks the log. `walk::sample` counts only ticks whose latched frame has sprint and forward, and it stops at 120. A game unit test starts the input unfocused, runs 8 idle ticks, then 120 driving ticks, and checks the feet still match 120 sprint ticks. Parkour tests live in `parkour/tests.rs`. Crouch, jump, airborne, heading turn, overspeed decay, and physics queries stay later. `character.md` and `parkour.md` matched Desktop, and the shipped paragraphs are the delta. `input.md` stays the repo sketch. The Desktop R-022 API note is outside this task. `camera.md` differed by a `proposals/` link and was not copied. `world.md` was not copied. Desktop was not edited. The overview done count is 20.
- Accept: PLAYABLE: WASD moves capsule relative to camera; Shift sprints; stops with friction; speeds match tunables ±2 %
- Perf: tick ≤ 0.15 ms p99 with the analytic ground; 0 allocs per tick

## P3 — Debug, tuning, diagnostics

### R-030 Debug draw · S
- Status: completed 2026-12-23 (pull request 27)
- Goal: Lines, rays, spheres, capsules, axes, persist
- API: render.md `DebugDraw`; lines.wgsl
- Deps: R-021
- Accept: Velocity arrow and capsule wireframe follow the player
- Perf: `DebugDraw.lines` is a fixed-capacity `Scratch`; overflow is dropped and counted; a disabled overlay costs a branch and 0 allocs
- Note: `DebugDraw` sits on `RenderApi`. `DebugLine` is 32 bytes (`a`, `b`, `color`, pad). The GPU vertex is 16 bytes. `lines` is a `Scratch` frozen at `MemBudgets.max_debug_lines`. `try_push` returns false at that cap and does not grow. `persist` stores later shapes until `begin_frame` ages them by the frame's real delta. A shape that fits the frame list and not the kept list still draws this frame and counts one drop. `enabled` false returns before a push. `line`, a disabled `begin_frame`, and a full `begin_frame` allocate 0. `lines.wgsl` runs in the scene pass after the meshes. Depth compare `Less` draws the line. Depth compare `Greater` blends it at 0.3 over whatever occludes it. Neither pass writes depth. The line ring is 2 slots of `max_debug_lines` × 2 × 16 bytes, created through `GpuFactory` before the creation count resets. An empty list skips the draw. `Counter::DebugLines` is the count `load_lines` copied. CPU drops add into `Counter::OverflowDrops`. The test game records a white capsule, radius 0.35 and cylinder length 1.1, on the interpolated mesh. The mesh center is the previous pose lerped to the current pose by `Time.alpha`, and the feet are that center minus 0.9 on Y. A gold arrow of the horizontal velocity starts at that center. The recorder is that unparented dynamic player. A missing `Transform` or `PrevTransform` uses the character feet plus 0.9 on Y and does not follow a parent chain. Extract places a parented entity through its parents. Extract also skips interpolation for a `Static` entity in that chain, while this recorder interpolates a `Static` entity that has `PrevTransform`. Parkour does not import render. A 64² readback shows a green line on the sky and a red line at 30% over the cube. Desktop `modules/render.md` differed by one `proposals/` link, which was not copied. `modules/app.md`, `modules/diagnostics.md`, `modules/mem.md`, and `performance.md` matched. The pack banner is `Totals (0.33)`. Desktop was not edited. The overview done count is 21.

### R-031 egui overlay + stats · M
- Status: completed 2026-12-24 (pull request 28)
- Goal: egui-wgpu integration, Stats + Character + Time panels. Use the wgpu 30 pinned in R-011. Do not add a second wgpu.
- API: ui.md `DebugUi`; diagnostics.md `Diagnostics`
- Deps: R-030
- Accept: F1 toggles UI; fps/p99 graph visible; pause/step/slow-mo buttons work
- Perf: UI hidden = 0 allocs and about 0 µs; UI open measured under `AllocTag::Ui` and ≤ 0.60 ms CPU
- Note: `egui` is `=0.38.1` with defaults. `egui-wgpu` is `=0.38.1` with defaults off and `macos-window-resize-jitter-fix` only. That feature still enables wgpu `std`, `wgsl`, and `web`. The build has one `wgpu` `=30.0.1`. `DebugUi` holds `visible`, `panels`, and `overlays`. `tuning_dirty` is not on the struct. `draw` takes the world, `Time`, `Diagnostics`, and `FixedStepper`, and it does not take `Ctx`. Hidden, it returns before egui and allocates 0. Open, it draws Stats, Character, and Time under `scope!("ui.draw")` and `AllocTag::Ui`. Stats shows fps, p99, and the last 120 frame times. Character shows the first character's horizontal and vertical speed, or "none". Time shows Pause, Step, Slow, the tick rate, and the scale. Fade-in is off. The first window frame is a sizing pass. `Time` stays 48 bytes. `toggle_paused`, `set_scale`, and `toggle_slow` are methods. `set_scale` clamps a finite value into 0.1..=2 and forces a non-finite value to 1. `Input::take_pressed` clears one pressed bit. The loop takes ToggleUi, Pause, Step, and SlowMo before `advance`. Opening the overlay releases the cursor, and a click does not capture while it is open. Paint runs after the close check. The egui pass encodes after the lit pass when a paint is pending, and it returns before the Wgpu scope when none is. The loop stays on `ControlFlow::Wait` and requests one more redraw only while the overlay is open. On this machine the open draw median was 0.034 ms, under the 0.60 ms cap. A 600-frame open draw keeps the same median in its first and last 60 frames, and two frames may sit above that median. `RINNE_SMOKE=overlay` requires an encode while the panels are open, none after they close, a released cursor, a pointer event that reached the panels, and a click while open that leaves the cursor free. The egui pass reads a painted pixel back and drops an unencoded paint. Desktop rinne-pr28-review notes O1 through O4 stayed out. Tunables, the full stats rows, `hud`, and Tracy phase wrapping stay later. Desktop `modules/ui.md` and `modules/render.md` differed by a `proposals/` link, which was not copied. Desktop `modules/time.md` supplied the 48-byte layout line. Desktop `modules/input.md` supplied the R-022 shipped API, and this note adds `take_pressed`. `modules/app.md`, `modules/diagnostics.md`, `modules/character.md`, and `performance.md` matched. The pack banner is `Totals (0.34)`. Desktop was not edited. The overview done count is 22.

### R-032 Live tunables + save · M
- Status: completed 2026-12-24 (pull request 29)
- Goal: Tuning panel, tuning.ron load/save/hot reload
- API: ui.md `tunables_editor`, `TunableFields`; parkour.md `Tunables`
- Deps: R-031, R-004
- Accept: Dragging walk_speed changes speed immediately; Save → restart keeps value; editing file hot-applies
- Perf: `TunableFields` collects into `ArrayVec<_, 128>` (no per-frame Vec); after a tuning hot-swap the next tick still allocates 0
- Note: `TuningFile` holds the path, the last seen mtime, a failed mtime, `Tunables`, and an error string. `TUNING_VERSION` is 1. `GroundTun` and `Tunables` deny unknown fields and default missing fields. Sizes stay 28 and 32 bytes. A missing file is created with the defaults. A version other than 1 is `ConfigErrorKind::Version`, including when an unknown field is also present. An unknown field on version 1 is `Parse`. A non-finite value, or a value outside the slider range, is `Range` with no line or column. The message is `{field}: {value} out of range`. Inclusive ranges are walk_speed 0..=20 m/s, sprint_speed 0..=30 m/s, accel 0..=40 1/s, friction 0..=40 1/s, stop_speed 0..=10 m/s, turn_rate 0..=1440 deg/s, and sprint_cone 0..=180 deg. `poll` reads `metadata` once per frame on the main thread, after `advance` and before the tick loop. An unchanged mtime allocates 0. A changed mtime parses off the tick, and the next tick allocates 0. A bad mtime warns once and keeps the previous values. That warning does not set the panel error. Save and Revert store it. `reset_defaults` sets `Tunables::default()` in memory and does not write. `PanelFlags::TUNING` is on by default. `tuning_dirty` is private. `draw` is generic over `TuneFile` and `TunableFields` and does not take `Ctx`. Hidden, it returns before egui. `tunables_editor` fills `ArrayVec<TunField, 128>`. A slider counts as a change when the `f32` differs. Save and Revert clear `tuning_dirty`. Reset sets it. The label is `unsaved`. A successful poll clears `tuning_dirty`. `TuningFile::memory` has no path. Its `poll` returns false, and its `save` returns `ConfigErrorKind::Io` with `tuning has no file`. With `parkour` off, the overlay passes `NoTune`. `resumed` starts from memory defaults. The test game loads `tuning.ron` and moves it onto `ctx.tuning` in `init`. `RINNE_TUNING`, when set and non-empty, names the file. Otherwise the file sits beside the executable. The walk tick passes `&ctx.tuning.values.ground`. Other movement groups stay sketches. `notify` stays off. Desktop `modules/parkour.md`, `modules/app.md`, `modules/character.md`, and `performance.md` matched before the shipped paragraphs. Desktop `modules/ui.md` differed by a `proposals/` link, which was not copied. Desktop `modules/config.md` has a newer R-011 window sentence and was not copied, because this task did not change config. The pack banner is `Totals (0.35)`. Desktop's banner is already `Totals (0.35)` with Done 22. This note keeps that pack label and sets Done to 23. Desktop was not edited. The overview done count is 23.

### R-033 Profiling spans wired to phases · S
- Status: completed 2026-12-25 (pull request 34)
- Goal: Wrap every phase and system in performance.md §2.2 with `scope!` using the table's names; tracy feature on
- API: diagnostics.md `scope!`
- Deps: R-031, R-008
- Accept: `cargo run --features tracy` shows frame with phases in Tracy. This is the manual Tracy check left from R-008. A new phase name is added to `SCOPE_NAMES` and to performance.md §2.2 in the same PR; the const check rejects any other literal
- Note: `step_frame` lives in `app/phases.rs`. `frame` and `tick` are siblings at depth 0. `frame` is several spans because the tick loop sits between them, and §2.2 sums those spans. `FixedStepper::advance` stays unscoped. `frame.diag` wraps `record_frame`, and when `parkour` is on it also wraps `DebugUi::poll_tuning`. `frame.update` wraps `aim`, and later `game.update`, `finish_frame`, and `frame_camera`. `tick` wraps each tick. `Input::latch` still opens `input.latch`, and this task does not wrap it again. `tick.pre` wraps `store_prev` and `fixed_update`. The test game opens `parkour.tick` in `walk::step`, so that span nests under `tick.pre`. `frame.events` wraps window translation, including a `RedrawRequested` that translates to nothing, and it closes before `egui.on_window`. A raw mouse event opens `frame.events` around `input.handle`. `render.encode` wraps `renderer.draw` and drops before the `Outdated` reconfigure. After the draw, `frame.diag` records `GpuCreations`, `OverflowDrops`, and `DebugLines`. Extract and `load_lines` stay inside `frame` with no child name. `physics.queries`, `tick.post`, `frame.audio`, and `frame.fx` do not run, so they are not opened. `ui.draw` stays inside `DebugUi::draw` and is absent while the overlay is hidden. No name was added to `SCOPE_NAMES` or to performance.md §2.2. The game feature `tracy` forwards `rinne/tracy` and is not a default. The workspace is virtual, so the run is `cargo run -p test-a16277 --features tracy`. `RINNE_SMOKE=phases` logs each closed span as `phase {name} {depth}` and closes once both `tick` and `render.encode` have been recorded. The smoke requires exactly `frame`, `frame.diag`, `frame.events`, `frame.update`, `input.latch`, `parkour.tick`, `render.encode`, `tick`, and `tick.pre`. `frame`, `tick`, and `frame.events` are depth 0. The other names are depth 1, and `parkour.tick` is depth 2. Parents come from close order. `parkour.tick` belongs to `tick.pre`. `tick.pre` and `input.latch` belong to `tick`. `frame.update`, `frame.diag`, and `render.encode` belong to `frame`. One `frame` has both `frame.diag` and `frame.update`. A `frame` that has `render.encode` also has `frame.diag`. Any other name fails. A debug build sends one `DeviceEvent::MouseMotion` through `device_event`, and the smoke requires that timestamp to fall inside a `frame.events` span. The same build logs one timestamp after window translation and dispatch, and that timestamp must fall inside a `frame.events` span that does not contain the device timestamp. tracy-capture 0.15.1 attached to `cargo run -p test-a16277 --features tracy` and recorded those same nine names over 2.45 s (3,276 zones). The client is Tracy 0.15.0. A one-frame `RINNE_SMOKE=phases` run also logged `dropped sim time` with `dropped=7`, the existing R-020 hitch warning. Desktop `modules/app.md`, `modules/diagnostics.md`, `modules/parkour.md`, and `performance.md` matched before the shipped paragraph. Desktop `modules/ui.md`, `modules/input.md`, and `modules/render.md` differed by `proposals/` links and were not copied. `docs/tasks.md` was not copied. Desktop's banner is `Totals (0.36)` with Done 23. The overview banner is `Totals (0.36)`. Done is 24. Desktop was not edited. The overview done count is 24.

### R-034 Frame, alloc and budget overlay · M
- Status: completed 2026-12-25 (pull request 35)
- Goal: Stats panel perf rows: CPU rows vs budget bars (§2.2), p50/p99 over 8,192 frames, allocs per tick and per frame by tag, arena high-water, ring usage, queries/tick, draw calls, instances, asset bytes, RSS, overflow drops; red when over budget
- API: ui.md Stats panel; diagnostics.md `Counter`, `Diagnostics`
- Deps: R-031, R-006, R-008
- Accept: F1 shows the rows; a scope made artificially slow turns its row red; with the UI hidden, frame allocs outside the Wgpu tag are 0; with panels open the Ui-tagged allocs per frame are measured and written to `perf/baseline.ron` (cap = baseline + 10 %); a headless 600-frame UI draw shows no alloc growth
- Perf: the overlay's own cost is a row (`frame.diag` ≤ 0.05 ms). `percentile` on a full 8,192-sample ring is about 15 µs (copy plus `select_nth`). p50 and p99 every frame spend about 30 µs of the 40 µs diagnostics budget. Refresh those two at 4 Hz or less, or add one `percentiles` call that copies the ring once
- Note: `Diagnostics::latch` runs at the start of the first `frame.diag`, after `record_frame`, and folds only spans closed since the previous call. The Stats panel formats that sample. It does not walk the span ring and it does not call `percentile`. The seventeen rows use the §2.2 budgets. `frame.diag` is 0.04 ms. `animation` and `extract` have no scope, so `ms` is `None`, the panel prints `n/a`, and the row is not red. `parkour.tick` is that span minus the `physics.queries` spans inside it, clamped at 0. Per-tick rows keep the worst tick, so two ticks in one frame are not added. `tick` is the longest tick span. `cpu` is the sum of the `frame` spans plus that longest tick, and those two values are `CpuFrameMs` and `CpuTickMs`. Each `tick` span is also pushed onto `tick_times`. p50 and p99 copy one ring into `sort_scratch` and run `select_nth` twice. The cache refreshes on the first latch and then at most every 250 ms. Each tick is bracketed, and `TickAllocs` is the sum of those allocs. Frame alloc counters are the delta of `thread_stats(tag).allocs` only. RSS is read inside `latch` with `task_info` flavor 20 on macOS and `/proc/self/statm` on Linux, with no `std::fs` and no `env::var`. After the draw, `frame.diag` records arena high water, draw calls, instances, and ring percent. `GpuTimings.valid` stays false, so the panel prints `gpu n/a`. `QueriesPerTick`, `CpuAssetBytes`, and `GpuAssetBytes` stay 0. The graph is the last 240 frame times. A row over budget uses red `(220, 40, 40)`. `Window::request_redraw` stores a flag, and `about_to_wait` presents when that flag is set, because a winit redraw request allocates on macOS. With the overlay hidden, `RINNE_SMOKE=alloc` logs `frame_allocs_ours`, `frame_allocs_ui`, and `frame_allocs_audio` as 0. An open 600-frame draw on this machine stayed at 484 Ui allocs per frame: three runs, and within each run the head, the tail, and the peak were 484. A site sample of one of those runs counted 290400 allocs with 0 dropped, which is 600 times 484. Four egui text sites under `stats::show` were 259 of that 484 (`Vec<Atom>` growth 77, `AtomKind::from` 69, `LayoutJob::simple_format` 65, `WidgetText::into_layout_job` 48). Tuning sliders were 49. `AllocTag::Ours` stayed 0, so the count is egui layout, not the `ArrayString` labels. `perf/baseline.ron` stores that median as `ui_allocs`, and the test caps a later run at the baseline plus 10 percent. The number is from a debug `cargo test` on this Mac. Linux CI may differ; update the baseline from that run rather than widening the test. Desktop `modules/diagnostics.md`, `modules/app.md`, and `performance.md` matched before the shipped paragraphs. Desktop `modules/ui.md` and `modules/render.md` differed by `proposals/` links, which were not copied. `docs/tasks.md` was not copied. Desktop's banner is `Totals (0.37)` with Done 24. The overview banner is `Totals (0.37)`. Done is 25. Desktop was not edited.

## P4 — Physics and controller core

### R-040 Physics world + queries · M
- Status: completed 2026-12-25 (pull request 36)
- Goal: Rapier static colliders, sensors, ray/shape/overlap/contacts wrapper
- API: physics.md all
- Deps: R-021
- Accept: Unit tests: ray/shape cast against a box return correct toi/normal; only the physics module imports `rapier3d`, and `parry` / `na` are that crate's re-exports
- Perf: `QueryScratch` reused; replace the µs targets in performance.md §2.2 and §7.2 with measured values (ray ≤ 1, capsule cast ≤ 5, overlap ≤ 3, contacts ≤ 8 µs on the range). Allocs per query are measured and fixed in R-171 (split out 2026-12-16, D37)
- Note: `PhysicsWorld` stores a `BroadPhaseBvh`, an empty `RigidBodySet`, and standalone colliders. `queries` returns `Queries` over that world. A hole is `live: false`. Rapier issues generation 0 for a live collider and uses `u32::MAX` as its invalid handle. `rapier3d` is `=0.36.1` with `dim3`, `f32`, and `std`. `cargo tree -e features -i rapier3d` also shows `alloc`, pulled by `std`. `parry` and `na` are that crate's re-exports. `crates/rinne/tests/physics_deps.rs` fails when another Rust file names those crates. `convert.rs` copies glam 0.34 components into parry 0.31's glamx math. Ray and cuboid casts against a unit box match the prototype: toi 1.5 and 1.25, normal +Y. Contacts store `normal2` and depth `-dist`. Full buffers keep the lowest collider ids. The 129th query panics in debug. The bench is 700 cuboids, half-extent 0.5, spacing 4 m, `update_queries` once outside the loop. Apple M1 Pro, 10 cores, bench profile, 100 samples. Five batches stayed within about 1%. The confirmation run after the `live` flag, load 6.80 / 13.29 / 15.04, medians were ray 101.661 ns (95% CI 101.378 to 101.812), capsule cast 630.176 ns (627.871 to 633.543), overlap 61.664 ns (61.578 to 61.893), and contacts 142.173 ns (141.709 to 143.178). performance.md records 0.102 / 0.630 / 0.062 / 0.142 µs. Sixty-four capsule casts are about 40 µs, inside the 0.25 ms T4 row. CI does not assert the times. `QueryScratch` is cleared and kept. Per-query allocations stay with R-171. `step_frame` does not call the world, and `Counter::QueriesPerTick` stays unwired. `RayHit` is at most 40 bytes and `Contact` at most 32. `perf/baseline.ron` is unchanged. `sizes.rs` lists `physics/mod.rs`. Desktop `modules/physics.md` matched before the shipped paragraph. Desktop `performance.md` lacks the R-034 `ui_allocs` sentence, which repo `performance.md` keeps. `docs/tasks.md` was not copied. The overview banner stays `Totals (0.37)`. Done is 26. Desktop was not edited. Review of pull request 36: `clear` removes each collider so an earlier id does not name the next one, `contacts` skips sensors, `max_colliders` only reserves, and `remove` reuses one island manager and one soft-body set. The full contact buffer and a stale remove after slot reuse are pinned by tests. `clear` of a collider whose generation is already above 0 is pinned too. `Meta` stays 36 bytes. `PhysicsWorld` is 2208 bytes. The extra glam copies come from rapier3d. `ColliderSet::take_removed` drops the removed-handle buffer, so `remove` still allocates 32 bytes and clearing 700 colliders allocates inside Rapier. Per-query allocs on that scene were 0. Those Rapier allocs stay with R-171.

### R-171 Rapier query allocation check and fix · S
- Status: completed 2026-12-25 (pull request 37)
- Goal: measure heap allocations per physics query with the counting allocator (performance.md §11 item 1) for ray, capsule and sphere `shape_cast`, `overlap_any`, `contacts` and sensor moves on the range-like scene; if a query allocates, switch to a traversal that takes a caller-provided stack (`QueryScratch`) or call parry's BVH directly, inside the physics module
- API: physics.md `Queries`, `QueryScratch`; performance.md §11 item 1
- Deps: R-040, R-006
- Accept: a counting-allocator test runs 10,000 of each query kind after warm-up and asserts 0 allocations per query; the per-query allocation counts before the fix are written into performance.md §11 item 1 (review-box spike reference: capsule `cast_shape` about 4 allocations per call, moving 18 sensor capsules + `detect_collisions` 16 per call, rays and overlaps 0, rapier3d 0.36.1); query results are unchanged (R-040 unit tests still pass)
- Perf: 0 allocations per query and per tick (S11); no query slower than before the fix by more than the R-007 gate (+10 %)
- Note: R-040 measured 0 allocations per query on 700 cuboids (ray, capsule cast, overlap, contacts, sensors). R-171 repeated that on 700 cuboids plus 18 sensor capsules, rapier3d 0.36.1. After one warm-up, 10,000 calls of raycast, capsule `shape_cast`, sphere `shape_cast`, `overlap_any`, `contacts`, and `sensors_at` were 0 allocations, 0 reallocations, and 0 deallocations. The cold first ray and the cold first capsule cast were also 0. The 2026-12-16 review-box spike (about 4 allocations per capsule `cast_shape`, 16 per 18 sensor moves plus `detect_collisions`) does not reproduce on this wrapper. parry's `SmallVec` of 32 did not spill, so the query pipeline stays. `set_pose` writes translation and rotation for a cuboid, capsule, or sphere, ignores scale, and rejects a stale id, a non-finite pose, a convex hull, and a trimesh. After the leaf is placed, it calls `BroadPhaseBvh::set_aabb`, and a query sees the new pose without another `update_queries`. The first `set_pose` after `update_queries` is 1 allocation and 32 bytes, and the update after it is 1 allocation and 16 bytes. The next 18 `set_pose` calls are 1 allocation, 3 reallocations, and 480 bytes, then `update_queries` is 1 allocation, 3 reallocations, and 240 bytes. The 18 calls after that are 1 allocation and 16 bytes, and that update is 0. `update` optimizes when `frame_index % 8 == 0`. One probe measured that pass at 2 allocations, 8 reallocations, and 95984 bytes, then 0. Debug and release match. Review of pull request 37: `set_pose` leaves a baked hull and trimesh at the insert pose. A 90 degree rotation and a reused generation are tested. `set_pose` before the first `update_queries` stores the pose and does not insert a leaf. `Meta` stays 36 bytes. The live and generation checks stay. A removed handle already misses in `get_mut`, so those tests do not isolate the two checks. The test warms up 8 calls, then asserts 0 across 10,000 moves. `remove` still allocates 32 bytes, and the first `clear` of 700 colliders at the default budget was 2 allocs, 16 reallocs, 24528 bytes. Both come from `ColliderSet::take_removed` (`mem::take` drops the buffer). `set_removed` is `pub(crate)` in Rapier, so the taken `Vec` cannot be put back. Query functions were not edited, so the +10% speed gate is the unchanged path. Desktop `modules/physics.md` and `performance.md` are older than the repo copies. They lack the R-040 shipped paragraph, the measured query medians, and the R-034 `ui_allocs` sentence, and they were not copied. `docs/tasks.md` was not copied from Desktop. The overview banner stays `Totals (0.37)`. Done is 27. Desktop was not edited.

### R-041 Level v0 + hot reload · M
- Status: completed 2026-12-26 (pull request 38)
- Goal: LevelDesc (Box, Ramp, Stairs, Cylinder, Group, Repeat), load→meshes+colliders, file watch reload
- API: level.md; assets.md `poll_reload` (Ron)
- Deps: R-040, R-014
- Accept: Edit range.ron, save → level updates in <1 s; parse error shown in UI, old level kept
- Perf: loading 2,000 `Repeat` boxes ≤ 100 ms and they share one cuboid mesh; Static entities; CPU asset bytes after load ≤ 25 % of loaded; reloading twice does not grow RSS
- Note: `load_level` and `reload_level` take RON text, the world, the physics world, a `GreyboxCache`, and a `GreyboxHost`. They do not take `Ctx` or a `LevelDesc`. RON fields are `[f32; 3]` and `[f32; 4]`. Materials are a `BTreeMap`. `notify` is pinned at `=9.0.1` with its default features, behind feature `dev`. `cargo tree -e features -i notify -p rinne --features dev` shows notify 9.0.1 and the macOS fsevent backend. Feature `dev` is not a default. `LevelWatch::poll_reload` uses mtime. With feature `dev`, a notify event for the watched file reports a rewrite that keeps the same mtime. An empty parent counts as `.`. Access events, metadata events, and events for other files are ignored, so a read of the level file does not report again. The dev tests show that the watcher constructs, that mtime sees a rewrite within 1 s, that a same-mtime write is reported, that a later read does not report, and that a sibling write does not report. An unchanged poll allocates 0. The test game loads `games/test-a16277/assets/levels/range.ron` beside the cube. The player stays at the cube. A bad save keeps the old level, logs `level_error`, and opens the overlay. The Level window is drawn only while an error is set. `PanelFlags::LEVEL` stays off. Fog and zones parse and spawn nothing. Release load of 2000 repeated boxes, in memory, five samples after one warmup: min 1.459 ms, median 1.467 ms, max 1.638 ms. The limiter is hecs spawn and `set_parent`, then `update_queries`. One cuboid mesh is shared. Retained CPU mesh bytes after upload are 0. The RSS sample runs in a child process because `task_info` is process-wide. Five trials record the growth. The quietest trial must stay within two resident pages. Live allocations must not rise. A per-trial 256KB cap failed on macOS CI when one trial grew by 573440 bytes, so that cap is gone. The frame-alloc smoke takes the minimum of four frames after eight warmup frames, because AppKit `resetCursorRects` can allocate on one frame. That minimum stays 0. The same run counts frames with a nonzero sample. macOS allows one such frame. Other targets allow none. Planning rejects a degenerate hull, a non-finite sun, material, or spawn yaw, an empty `Repeat` whose copies exceed the entity budget, and stair steps above that budget, before unload. A smooth stair collider is the bounds wedge rotated 180 degrees about Y so the slope rises toward +Z. The mesh is not rotated. Reload drops materials the new plan does not name. A `GreyboxCache` serves one level. `unload_level` is public. Entity and collider budgets include what is already in the world, and a reload subtracts the outgoing level first. Both alloc smokes passed. `cargo test --workspace` passed. Desktop `modules/level.md`, `modules/assets.md`, `modules/app.md`, `modules/physics.md`, and `performance.md` matched and were not copied. Desktop `modules/render.md` differed by a proposals link and was not copied. `docs/tasks.md` was not copied. The banner stays `Totals (0.37)`. Done is 28. Desktop was not edited.

### R-042 Collide-and-slide motor · L
- Status: completed 2026-12-26 (pull request 39)
- Goal: Shape-cast sliding with crease rule, ≤ max_slides
- API: character.md `Motor::move_and_slide`, `MoveResult`
- Deps: R-040
- Accept: Scenario tests: slide along wall at 45° keeps tangential speed; corner crease stops cleanly; no tunnelling at 30 m/s
- Perf: bench `move_and_slide` ≤ 20 µs median and ≤ 6 queries on open floor, wall, crease and stairs; 0 allocs per call
- Note: `Motor::move_and_slide` takes `Queries`, `Body`, `max_slides`, feet, velocity, and `dt`. `MoveResult` is `pos`, `velocity`, and `hits`. It is 284 bytes and `Clone`, not `Copy`, because `arrayvec` 0.7 is not `Copy`. `SlideHit` is 32 bytes. `Character` stays 36. `max_slides` clamps into 1..=8. A sweep can cast again after skipping a hit the motion does not oppose, so eight slides are not a cap of eight shape casts. The capsule stays upright. Its center is `height / 2` above the feet. The public shape cast keeps `target_distance` at 0 and stops at penetration. The motor casts with `stop_at_penetration` false and subtracts skin from `toi`. A hit inside the skin uses the contact normal, and a component under 0.05 is dropped. A farther hit drops a component under 1e-3. A 5° face keeps a vertical component above 0.2. A hit the motion does not oppose is skipped and the segment is cast again. A miss uses one contact within the skin. `started_penetrating` travels 0 and is not pushed out. One plane drops the inward component. Two planes move along the unit cross product, so an acute crease keeps the along-speed. A 60° crease with velocity `(2, 3, -1)` keeps `velocity.y` at 3 and a horizontal speed under 0.05. A third distinct plane stops. A duplicate plane is not a second plane. A duplicate with no remaining travel, while a tangent remains, ignores that collider and casts the tangent instead of zeroing the slide. Motion under 1e-6 m per call is dropped. A 45° wall slide keeps tangential speed 4. A corner stops. 30 m/s for 1/60 stops on a wall whose near face is x=0.40, and 30 m/s for 0.5 s stops on a wall whose near face is x=2.99. Sensors are excluded. A non-finite input, a negative `dt`, a non-positive radius, a non-positive skin, a non-finite `velocity * dt`, or `height < 2 * radius` returns without a query. A zero `dt` or a zero velocity does not query. Feet on the floor keep a walk, do not launch, and a diagonal walk does not stick. A cuboid hit uses that cuboid's nearest face, and a tie takes the face the motion opposes. Forty ticks of horizontal walking on a flat floor, with no gravity, stay at y=0. A walk that starts a skin width above the floor stops at a stair the same way a floor start does. Touching a wall still slides. Overlap does not push out or go deeper. The four bench scenes each cast at least once and stay at or under 6 queries. Wall and crease calls allocate 0. The open-floor bench starts at y=1, so the horizontal cast misses. Apple M1 Pro, 10 cores, 32 GiB, load 5.35 / 10.32 / 8.41, bench profile, 100 samples, 3 s warmup: open floor 78.879 ns (95% CI 78.579 to 79.308), wall 1.8633 µs (1.8621 to 1.8662), crease 4.4447 µs (4.4315 to 4.4522), stairs 5.8990 µs (5.8935 to 5.9057). Each interval is under 1% of its median. CV is 2.16%, 1.92%, 1.51%, and 1.78%. The limiter is the shape cast. A miss of the single floor cuboid is cheaper than a hit, so the open floor is faster than the wall. `probe_ground`, snap, step-up, depenetrate, and tick wiring stay later. Desktop `modules/character.md` and `movement.md` matched and were not copied. `performance.md` took the Desktop notify pin and the R-041 paragraphs, then gained this measurement. `modules/physics.md` was not copied. `docs/tasks.md` was not copied. The banner stays `Totals (0.39)`. Done is 29. Desktop was not edited. Review of pull request 39 landed on this branch. No follow-up was filed. `cargo test --workspace` passed 426 tests, 2 ignored. The lib suite passed 264, 2 ignored.

### R-043 Ground probe, slope limit, snap, perch · M
- Status: completed 2026-12-26 (pull request 40)
- Goal: probe_ground + snap_to_ground + perch rule; replace analytic ground
- API: character.md `GroundParams`, `GroundInfo`, `GroundSnap`, `probe_ground`, `snap_to_ground`
- Deps: R-042
- Accept: Hub: walks up 46° ramp, not 47°; walks down ramps/stairs without airborne flicker (grounded flag graph flat)
- Perf: bench `probe_ground` ≤ 8 µs median; 0 allocs
- Note: `GroundParams` is `slope_limit`, `snap_distance`, and `perch_radius`. It is 12 bytes. Defaults are 46°, 0.30 m, and 0.15 m. `GroundInfo` is 60 bytes. `ground_velocity` is always zero. `grounded` and `walkable` are the same bool. A miss sets `distance` to `snap_distance` and the point to the feet. Bad input returns `GroundInfo::default()` and does not query. `move_and_slide` takes `slope_limit` after `max_slides`. `ANY_SLOPE` is π/2. A steep floor the motion would climb, with `velocity.y` at most 1e-4 and a slide that would raise y, is replaced by its horizontal normal. A resting contact, an upward velocity, and a downhill velocity are each tested. Downhill keeps the face. Two walkable planes, one with `normal.y` at least 0.95 and a lower one at least 0.5 that the horizontal motion opposes more, clip against the lower plane. A wish of `(0, -0.5, 4)`, `(0, -5, 4)`, or `(0, -10, 4)` climbs 20°, 40°, and 46° and stops on 47° at a 46° limit. The clip drops a negative `y` when a walkable plane is present and the horizontal part is not zero. A pure downward wish is left alone. A floor and a wall still stop `(0, -0.5, 4)`. The probe sends a ray down from `height + radius * (1 - 0.05) / 0.05 + 2 * skin` above the feet, then casts the capsule. The capsule lift follows the ray hit, with `cos` at least 0.05, plus any distance that surface sits above the feet. A flat floor starts one skin width up. Reported distance subtracts that lift and the skin. A penetrating start reports time of impact 0, and the distance clamps to 0. A hit with `normal.y` at most 0, or a point more than `radius` above the feet, is set aside, up to 8 colliders. A cuboid restarts under that face by its vertical span, so a tilted slab whose low corner is under the floor still finds the floor. A sheet or a hull restarts under the hit, or under the far side of that solid along the vertical, so a 60° sheet at 2.2 m and 2.5 m and a 60° hull at 2.5 m still find the floor when a corner is under it. A shape hit with `normal.y` at most 1e-4 is dropped. A flatter contact more than `radius` above the feet, on the same collider, keeps the ray face, including a cuboid at 86° to 89° and a sheet at 87° to 89°. A ninth makes the probe miss. A ray that misses still casts with a flat lift. A cuboid does not take a contact. The walkable test allows 8 ulps under `cos(slope_limit)`. The perch test drops the downhill part of the horizontal offset. A centered 46° capsule meets the face about 0.25 m downhill of the feet, past the 0.20 m allowance. On a flat ledge the witness sits a fraction past the edge, so feet 0.15 m past the edge stay grounded and feet 0.20 m past do not. The allowance stays 0.20 m. A hit that is not ground and not a steep face (`normal.y` above 1e-3 and failing the cosine) gets one more cast that ignores that collider. A steep face is kept when a floor sits behind it or beside it. A 60° face, an 85° face, and an 86° to 89° face stay that answer with and without a floor behind. A floor beside a 60° or 86° face leaves that face in place. Flat and 46° are one ray, one shape cast, and no contact. A ceiling above the body is one shape cast on the floor. A stair lip can be two. `snap_to_ground` returns `GroundSnap` (72 bytes) from one probe: the snapped feet when grounded, otherwise the input feet, plus that probe's `GroundInfo`. A shifted beam with a positive distance stays at the input feet. It does not read velocity. Callers skip it when `velocity.y` is above 1e-3. The parkour tick still pins y to 0. Step-up and depenetration stay later. `Character` stays 36. `MoveResult` stays 284. `SlideHit` stays 32. The new sizes are const-asserted in `character/ground.rs` and are not in §4.1 or `perf/baseline.ron`. `probe_and_snap_allocate_nothing` covers a floor, a snap from 0.20 m, a beam, a missed snap, a 46° ramp, a stair lip, a 60° ramp probe and snap, and a probe under a ceiling. `overhead_and_steep_faces_allocate_nothing` covers a low ceiling, ceilings at 3, 7, 8, 8.45, and 9 m, six slabs, 60°, 85°, and 89° ramps, and a tilted slab whose low corner is under the floor. Apple M1 Pro (MacBookPro18,1), 10 cores, 32 GiB, bench profile, 100 samples, 3 s warmup, one run after a tilted sheet or hull restarts under its face. The bench binary was already built. Load before the run was 10.38 / 11.47 / 9.61. Load at the end was 12.67 / 11.84 / 9.80. The printed point is the OLS slope. Flat 628.81 ns (95% CI 622.91 to 635.73), slope 1.5330 µs (1.5275 to 1.5398), edge 687.10 ns (684.34 to 690.09). Sample medians are 617.29 ns, 1.5247 µs, and 682.40 ns. CV is 2.63%, 3.22%, and 1.47%. High outliers were 7%, 11%, and 6%. Slope and edge each had 1% low mild outliers. The slope scene is one rotated cuboid. There is no CPU profile of the cast. CI does not assert the times. This run replaces the earlier published times. It is not a comparison with that run. Desktop `modules/character.md`, `movement.md`, and `performance.md` were copied and then gained this note. `modules/physics.md` and `modules/parkour.md` were not copied. `docs/tasks.md` was not copied. The banner is `Totals (0.40)`. Done is 30. Desktop was not edited. Review checklist: the probe is T3 and T4 and the game tick does not call it yet. No new heap buffer. No `Box<dyn>`, `Rc`, `Arc`, map, or string on the path. No clone of an owning type. GPU is n/a. No thread, hash iteration, or wall clock. The bench has no committed base to compare. The replacement still requires the same collider, a contact above the feet, and a flatter normal. A second ray that hits the skipped collider casts flat. A cuboid hit on a side face still finds the floor. Review of pull request 40 landed on this branch, and the second, third, and fourth reviews landed after it. The status line stayed. `docs/tasks.md` still marks R-043 done before the merge, which is the standing rule for this repo, so that line was not reverted. No follow-up was filed. `cargo test --workspace` passed 468 tests, 2 ignored. The lib suite passed 306, 2 ignored. `cargo test --test names -p rinne` passed.

### R-044 Step-up · M
- Status: completed 2026-12-27 (pull request 41)
- Goal: Up-forward-down step in motor
- API: character.md `move_and_slide` (stepped)
- Deps: R-043
- Accept: Z3: 0.35 m steps climb, 0.40 m block; Z1: 0.25/0.35 boxes stepped onto
- Perf: on a box, step-up adds ≤ 3 queries. A stair in the skin band also probes the tread. The box delta is part of the scenario query baseline
- Note: `Step` is `height` and `grounded`. It is 8 bytes and Copy. `Step::NONE` is height 0 and grounded false. `move_and_slide` takes it after `slope_limit`. `MoveResult` is 288 bytes after `stepped`. R-042 shipped 284. Both sizes are const-asserted in `character/step.rs` and `character/mod.rs`. They are not rows in §4.1 or `perf/baseline.ron`. `crates/rinne/tests/sizes.rs` lists `character/step.rs` as hot. After a blocking hit, and before that hit is clipped, the motor tries a step when grounded, the height is finite and positive, `normal.y.abs()` is below 0.3, and the hit point is at most the step height plus 1e-4 above the feet. When the witness is within a skin over that limit, the height is measured from the tread under the feet. `probe_ground` supplies that tread, and only in that band. On a box the attempt is three shape casts and no contact query. The up sweep is the step height plus the skin. The forward and down sweeps use the contact lip, clamped to the skin and to the step height. The forward search reaches the remaining horizontal motion, or radius plus skin when that motion is shorter. The down cast that accepts the landing stays at that lip. A call whose wish covers the distance from the feet to that lip lands one skin past the contact. A shorter tick moves forward by at most the wish and rises by the blocking face. A stair corner is classified on the raw shape normal. A forward face that already clears the slope, and whose normal is below 0.9, is not a step. The tick is spent on that landing. A search that runs more than a radius past the lip drops from the end of the search, and a search that ends on the lip drops there. The up sweep has to clear the full step height after the skin is subtracted. The down cast starts one skin above the rise so Parry does not run EPA. A ceiling inside that skin blocks the step. A downward ceiling normal refuses the step, and a side wall stops the forward sweep at the hit. A walkable landing above the feet at the hit, and at most one step plus the skin above the tread under the feet, keeps the horizontal velocity and does not clip the riser. A stair of rise 0.35 m and run 0.30 m is climbed. A stair of rise 0.40 m and that run is not. Eight-step flights at 120 Hz, separate treads and one solid, climb rise 0.15 m run 0.30 m, rise 0.18 m run 0.30 m, rise 0.25 m run 0.25 m, rise 0.25 m run 0.30 m, rise 0.35 m run 0.25 m, and rise 0.35 m run 0.30 m. The solid 0.15 m by 0.30 m flight is also climbed at 60 Hz. Boxes 1 m wide and 2 m deep, at 0.25 m and 0.35 m, are stepped onto. The feet rest one skin above the tread. On the 0.35 m box one call from z=0.2 at 4 m/s, over the span to z=1.05, lands at y=0.37, z=1.02, with `stepped` set, and uses 4 shape casts. The same call with `Step::NONE` uses 1 shape cast and stops at z=0.63. The difference is 3. A 0.40 m box stops at z=0.63 with 1 shape cast, because the contact sits above the step height and the three sweeps do not run. `Step::NONE`, an airborne body, and a low ceiling do not climb the 0.25 m box. A non-finite or negative height does not step, and the slide still runs. A rise of 0.3505 m or 0.351 m stays down. A 50° landing past a 0.15 m lip stays down. Walks at 120 Hz and 60 Hz climb the 0.35 m stair and the 0.25 m and 0.35 m boxes, and stop at a 0.40 m stair. `step_up_allocates_nothing` warms up 4 times and measures 8 calls covering the 0.35 m climb, the blocked stair, ceilings at 2.15 m and 2.17 m, an overhang at 2.05 m, slots of 0.60 m and 0.72 m, trimesh ceilings at those heights, and a 20° ceiling centered at y=2.3. Each records 0 allocations. `stair_flights_allocate_nothing` records 0 allocations on solid flights of 0.15 m by 0.30 m, 0.35 m by 0.25 m, and 0.18 m by 0.30 m at 120 Hz, and on a 0.15 m by 0.25 m flight, solid and with separate treads, at 120 Hz. A slot whose walls start at z=0.5 records 0. Half-widths 0.30 m and 0.34 m stop on the wall. A half-width of 0.36 m steps. An overhang with its front at z=1.2 and its underside at 2.05 m steps and records 0. A resting contact stores the capsule center. The step treats that center as a missing witness. It samples the raised sweep's stop, drops half a radius ahead when that sweep misses. A missing witness lands at the height the down cast found. The stair-flight walk snaps whenever vertical speed is at most 1e-3 and the probe is grounded. `snap_to_ground` takes the wish as travel. A lip in front of that travel keeps the first hit. A lip behind it adopts the lower surface. A flat contact with normal y above 0.99, more than one skin off the feet, stops one skin above the contact. A point under the feet, or within one skin horizontally, keeps the full drop. `step_up_allocates_nothing` starts at y=0 and records 0, including the ceilings at 2.15 m and 2.17 m. A 60 Hz walk and a 120 Hz walk at 1 m/s climb a flight of rise 0.25 m and run 0.30 m, solid and with separate treads, under that snap. A separate flight of rise 0.35 m and run 0.25 m climbs at 60 Hz and 1 m/s. At 1 m/s the feet stay within a skin of the flight top on a 120 Hz rise of 0.15 m with runs of 0.20 m and 0.25 m, on a rise of 0.18 m with a run of 0.25 m at 60 Hz and 120 Hz, and on a rise of 0.25 m with runs of 0.25 m and 0.30 m at 60 Hz and 120 Hz, solid and with separate treads. A solid 0.15 m by 0.30 m flight at 60 Hz and 1 m/s records 0. A side-face snap blocks when the raw normal opposes by at least 0.1, so that slot does not tunnel. A grazing fan corner stays a skip, and the eight-slide fan still records 16 shape casts. A 120 Hz tick at 4 m/s and a 60 Hz tick at 8 m/s each move forward by at most that tick's wish on the step tick. The slide benches pass `Step::NONE`. There is no new bench. `perf/baseline.ron` queries stay empty until R-046. The parkour tick does not call the motor. Depenetration stays later. Desktop `modules/character.md`, `movement.md`, and `performance.md` were the base, then the shipped step text was added. `modules/physics.md` was not copied. `docs/tasks.md` was not copied. The banner is `Totals (0.41)`. Done is 31. Desktop was not edited. `cargo fmt --check` and workspace clippy `-D warnings` were clean. `cargo test --workspace` passed 497 tests, 2 ignored. The lib suite passed 335, 2 ignored. `cargo test --test names -p rinne` passed.

### R-045 Depenetration + safe positions + reset · M
- Goal: Contacts push-out, stuck counter, ring buffer, kill_y, Reset key
- API: character.md `depenetrate`, `SafePositions`
- Deps: R-043
- Accept: Spawning inside a box ejects within 3 ticks; falling off world respawns; R resets
- Perf: `depenetrate` uses a stack `ContactBuf` (ArrayVec 16); 0 allocs
- Note: Capsule contacts use the core segment and GJK, with no EPA. Core-inside is a `CoreBuf` entry, not a guessed contact. A shallow spawn of at most 0.30 m ejects within 3 ticks. Falling below `kill_y` respawns. Reset returns the last safe position. The deep-spawn Accept case stays open.

### R-046 Headless Sim + scenario harness · M
- Goal: Sim without window, ScriptStep runner, trace hash, run at 60/120 Hz
- API: tooling.md `Sim`, `ScriptStep`, `TraceRow`
- Deps: R-045
- Accept: `cargo test` runs walk/slope/step scenarios headless on macOS + Linux CI. With feature `tracy`, the zero-alloc warm-up hits every `scope!` call site first: the Tracy location allocates once on first use. Capacity-freeze check (moved from R-006): `tooling::testing::assert_zero_alloc_ticks` snapshots every `Scratch`/`Vec` capacity registered with `Freeze` after warm-up and requires equality at the end (performance.md §7.1). Deferred from R-006 (N2): a nested `NoAllocGuard` whose drop sees a violation sets the guard depth to 0, which disarms the outer guard; if the inner panic is caught, the outer guard no longer detects anything. Fix it here if nested guards are used after a caught failure: restore the depth from before the inner guard and exclude the panic allocation another way. Deferred from R-006 (N7): `thread_stats` has no total across tags and no reset, and `AllocStats` has no `PartialEq` or `Sub`, so callers diff snapshots by hand; add them here or in R-008 if needed
- Perf: `Sim::step` passes `assert_zero_alloc_ticks` on every scenario (warm-up 240 ticks); `perf/baseline.ron` records queries per scenario; trace and recorder buffers are pre-reserved

## P11 — Customizable character core (D22)

### R-110 Move / MoveSet traits + generic tick · L
- Goal: `rinne::character` runtime: `Move`, `MoveSet`, `CharCore`, `Controller<M>`, `MoveCtx`, `Senses` (probe cache), `CoreTimers`/`Buffered`/`CdSlot`, generic `tick`; no concrete move in the module
- API: character.md "Move runtime (D22)"
- Deps: R-042, R-043, R-005
- Accept: A test `MoveSet` with two toy moves (Walk, Hop) runs under `tick`: priority order respected, `Instant` entry chains, forced `Flow::To` works, `exit` is called once per change; a grep test fails if `rinne::character` names `WallRun`, `Dash` or `Ladder`
- Perf: `tick` allocates 0 (`assert_zero_alloc`); no `Box<dyn>`; each `Senses` probe runs at most once per tick (counter-asserted); `MoveCtx` is 2 refs + scalars (no clone); bench `tick_generic` ≤ 0.02 ms for the toy set

### R-111 Profile<T>: load, compile, hot reload, editor panel · M
- Goal: overrides-only RON profile on top of engine defaults, compiled between ticks; editor panel with "differs from default" marks
- API: config.md `load_profile`, `apply_profile`; character.md `Profile<T>`; ui.md Tuning panel
- Deps: R-110, R-032
- Accept: Edit `profiles/feel.ron` while running: change visible within 1 s (S6); a parse or range error keeps the old profile and shows path:line; a missing profile = engine defaults; Save writes only differing fields
- Perf: apply = struct move + ≤ 2 KiB copy at a tick boundary; the tick after a reload allocates 0 (`assert_zero_alloc`); profile ≤ 2 KiB asserted

### R-112 Momentum rule table · S
- Goal: `Momentum` enum and `Rule` table applied by the runtime on every mode change, default Keep
- API: character.md "Momentum rules"; feel.md §3 table
- Deps: R-110
- Accept: Unit tests per variant (Keep, Scale, Floor, Cap, Redirect, Set); a rule from→to is looked up once per change; a table above 64 rules fails the profile compile; replay hash changes only when the table changes
- Perf: `ArrayVec<Rule, 64>` (≤ 1.6 KiB), linear scan over ≤ 24 typical rules only on a mode change (not per tick)

### R-113 moveset! macro + ParkourSet shell · M
- Goal: `moveset!` generates `Mode`, `ORDER`, dispatch and size asserts; `ParkourSet` declared with the moves that exist so far (adds one line per later move)
- API: character.md `moveset!`; parkour.md `ParkourSet`
- Deps: R-110
- Accept: Compile-test: a game crate defines `MyMoves` = parkour moves + one custom `Move` with 3 lines of composition; removing `WallRun` from the list compiles and the move never triggers; `Mode` ≤ 112 B assert fails the build if a state outgrows it
- Perf: dispatch is a `match` on the enum (no vtable); bench `parkour_tick` identical to a hand-written match within noise (A/B script R-007)

### R-114 Sim<M> generic harness · S
- Goal: `Sim`, `Replay`, scenarios generic over `M: MoveSet`; replay stores profile name + hash
- API: tooling.md `Sim<M>`
- Deps: R-046, R-113
- Accept: R-075 scenarios compile unchanged against `Sim<ParkourSet>`; a replay recorded with profile A refuses (with a clear message) to run under profile B unless forced
- Perf: no per-step allocation (`Sim::step` under `assert_zero_alloc`); trace buffer pre-reserved

## P5 — Base moves

### R-050 Mode FSM + events + LocomotionPose · M
- Goal: First two moves (Ground, Airborne) as `Move` impls in `ParkourSet` on the D22 runtime, MovementEvent stream, pose (0.4: no hand-written mode fn; no `Mode` match outside `moveset!`)
- API: character.md `Move`, `MoveSet`; parkour.md `ParkourSet`, `MovementEvent`; animation.md `LocomotionPose`, `PlaceholderVisual`
- Deps: R-046, R-110, R-112, R-113
- Accept: Character panel shows mode + last 20 events; capsule colour changes by mode
- Perf: `MoveEvents` (`EventBuf<_, 128>`) never allocates, overflow is counted; size asserts: MovementEvent ≤ 48 B, Mode ≤ 112 B, Character ≤ 512 B

### R-051 Jump: height-based, variable, coyote, buffer · M
- Goal: movement.md §5.4
- API: parkour.md `Tunables.air`, `Timers`
- Deps: R-050
- Accept: Scenario: apex = jump_height ±1 cm at 60 & 120 Hz; tap vs hold heights differ; jump 0.08 s after leaving edge works; press 0.1 s before landing jumps on touchdown

### R-052 Fall + landing classes + roll · S
- Goal: movement.md §5.5
- API: `Landed` event, `LandTun`
- Deps: R-051
- Accept: Drop from Z9 tower → Hard; with crouch timed → Roll keeps speed; HUD shows impact speed

### R-053 Crouch + headroom · S
- Goal: movement.md §5.2, airborne tuck
- API: `CrouchTun`, `Motor::fits`
- Deps: R-050
- Accept: Z6: can't stand under 1.5 m tunnel; auto-crouch; air-tuck clears a 1.0 m box from a jump

### R-054 Slide · M
- Goal: movement.md §5.3 incl. landing-into-slide and slide-jump
- API: `SlideTun`, `SlideStart/End`
- Deps: R-053, R-051
- Accept: Z6 0.9 m tunnel passable only by slide; downhill slide accelerates; slide-jump carries speed

### R-055 Camera collision + FP + Fly · M
- Goal: Spring arm sphere cast, FP eye height, Fly cam, V toggles
- API: camera.md full
- Deps: R-043, R-053
- Accept: Camera never clips through Z7 walls; FP eye lowers on crouch; Fly works while paused
- Perf: the camera adds exactly 1 shape cast per frame (a `QueryStats` test)

## P6 — Parkour moves

### R-060 Traversal framework · M
- Goal: Traversal mode, BezierCurve, per-tick overlap validation, abort
- API: parkour.md `TraversalCurve`, `BezierCurve`, `Mode::Traversal`
- Deps: R-050
- Accept: Debug key runs a test curve; blocked curve aborts to Airborne
- Perf: `Curve` is a Copy enum (no Box<dyn); per-tick overlap validation costs ≤ 1 query

### R-061 Vault · M
- Goal: movement.md §5.6 detection + curve
- API: `Detect::vault`, `VaultTun`
- Deps: R-060
- Accept: Z1 thin row: 0.5–1.1 m vault at sprint; 1.25 m doesn't; deep boxes mantle instead; queries drawn
- Perf: `Detect::vault` ≤ 8 queries and ≤ 80 µs median; 0 allocs

### R-062 Mantle (ground + airborne) · M
- Goal: movement.md §5.7
- API: `Detect::mantle`, `MantleTun`
- Deps: R-060
- Accept: Z1: mantle up to 1.6 m standing, higher from a jump up to hand reach; crouch-only headroom ends crouched
- Perf: `Detect::mantle` ≤ 8 queries; 0 allocs

### R-063 Ledge grab + hang · M
- Goal: movement.md §5.8 detection + hang snap
- API: `Detect::ledge`, `Mode::Ledge`, `LedgeTun`
- Deps: R-062
- Accept: Z5: jumping at 2.2/2.6 m walls grabs; no grab while rising fast; hands visual at ledge point
- Perf: `Detect::ledge` ≤ 8 queries; 0 allocs

### R-064 Shimmy, climb up, drop, jump back · M
- Goal: Ledge sub-actions
- API: `LedgeTun.shimmy_*`, `TraversalKind::ClimbUp`
- Deps: R-063
- Accept: Z5: shimmy stops at gap and at 30°+ bend; climb-up blocked under ceiling; crouch drops; back+jump kicks off

### R-065 Wall run · M
- Goal: movement.md §5.9 baseline wall run on straight walls, engine defaults (**0.4 upgrades are R-118 and R-119**)
- API: `Detect::wall_side`, `Mode::WallRun`, `WallRunTun`
- Deps: R-051
- Accept: Z7: run ≥ 1.0 s along wall; ends at gap; `no_wallrun` wall rejects; timeout drops
- Perf: `Detect::wall_side` ≤ 2 ray queries per tick

### R-066 Wall jump · S
- Goal: movement.md §5.10 incl. chain limit + same-wall rule
- API: `WallJumpTun`, `WallId`
- Deps: R-065
- Accept: Z7: zig-zag between parallel walls 3 times, 4th blocked until grounded

### R-067 Wall climb · S
- Goal: movement.md §5.11
- API: `Mode::WallClimb`, `WallClimbTun`
- Deps: R-063
- Accept: Z8: 3.5 m wall → climb → ledge → up; 6 m wall → slide off/kick off

### R-068 Ladder · M
- Goal: movement.md §5.12 with sensors
- API: physics.md `SensorKind::Ladder`, `Mode::Ladder`, `LadderTun`
- Deps: R-060
- Accept: Z9: climb, slide down, jump off, top mantle; airborne catch of raised ladder

### R-069 Beam / narrow · S
- Goal: movement.md §5.13
- API: `SurfaceTag.narrow`
- Deps: R-043
- Accept: Z10: speed capped, no sprint/slide, falling off when centre leaves the beam

## P7 — Test range and workflow

### R-070 Full range layout · L
- Goal: All zones from game.md in range.ron, materials/tints, signs
- API: level.md `Entry::*`, `ZoneDesc`
- Deps: R-041, R-069
- Accept: Every zone present with sizes as game.md; flying around with Fly cam matches the table

### R-071 Zones: teleport + labels + triggers · S
- Goal: Level panel teleports, 3D labels, flow-course timer
- API: ui.md Level panel; physics.md `SensorKind::Zone`
- Deps: R-070
- Accept: 1–9 teleport; Z11 timer shows lap time

### R-072 HUD + overlays complete · S
- Goal: Crosshair, speed, mode; trail; query persist
- API: ui.md `hud`, `OverlayFlags`
- Deps: R-070
- Accept: All overlays in game.md toggle from F2

### R-073 Record / replay + determinism check · M
- Goal: Recorder/Player, CLI flags, headless replay hash
- API: tooling.md `Replay`, `Recorder`, `Player`
- Deps: R-046, R-070
- Accept: Recording Z11 run and replaying 3× gives identical trace hash; CI test replays a checked-in file
- Perf: `Recorder` pre-reserves 72,000 frames (10 min at 120 Hz); recording adds 0 allocs per tick

### R-074 Gamepad · S
- Goal: gilrs → RawInput::Pad, default pad bindings
- API: input.md `ButtonSrc::Pad`, `AxisSrc::PadStick`
- Deps: R-022
- Accept: Full Z11 run doable on a pad

### R-075 Scenario test per move · M
- Goal: tests/moves.rs: one scenario per move, 60 + 120 Hz
- API: tooling.md scenarios
- Deps: R-069
- Accept: `cargo test` covers all moves in movement.md; CI green on macOS + Linux
- Perf: every scenario runs under `assert_zero_alloc_ticks` and its query count is checked against `perf/baseline.ron` (+10 % allowed, update with a reason)

## P12 — Reference moves: feel, air dash, wall runs (D23)

### R-115 Ground, air and jump feel · M
- Goal: movement.md §4.1: heading turn rate, air steering, overspeed decay, auto_run, jump apex hang, all in the feel profile
- API: `GroundTun`, `AirTun`, `JumpTun` 0.4 fields; feel.md §2.1–2.2
- Deps: R-051, R-111, R-112
- Accept: Feel checks F1–F3 pass on `feel.ron`: steady 8.0 ±3 % m/s (ref 01 0:15); 90 % speed in ≤ 0.2 s (ref 02 0:24); jump apex 2.6 ±0.1 m, airtime 1.1–1.3 s (ref 02 0:12–0:14); engine-default zones Z1–Z11 still pass
- Perf: 0 new queries; added step cost ≤ 0.01 ms; scenario runs under `assert_zero_alloc_ticks`

### R-116 Landing classes 0.4 and landing roll · S
- Goal: movement.md §5.5/§4.1: soft ≤ 10, free zone 10–11.5, hard ≥ 11.5 m/s; roll window 0.25 s, 100 % speed kept, roll pops to run, `RollIn` flourish hook
- API: `LandTun`, `Landed(LandKind)`; feel.md §2.3
- Deps: R-052, R-115
- Accept: Drop from Z9 tower: hard landing with penalty (ref 01 0:25–0:26); same drop with roll in the window keeps 100 % speed and returns to run (ref 01 0:31; 05 0:09); a roll pressed 0.30 s early does nothing; F7 roll row passes
- Perf: 0 new queries (reuses the landing probe); roll buffer is a timer in `CoreTimers`

### R-117 Level entries: ArcWall, Pad, accent field · M
- Goal: level.md `ArcWall` (7.5° facets, mesh and collider from one table), `Pad` (sensor volume), optional `accent`, `SensorKind::BoostPad`
- API: level.md 0.4 entries; physics.md `SensorKind`
- Deps: R-041, R-040
- Accept: A 90° concave and a 90° convex ArcWall (R = 6 m) load, render and collide with matching numbers; hot reload keeps the player; ≤ 48 colliders per 360°; a validation error for radius ≤ 0 shows path
- Perf: load adds 0 steady-state allocations; collider chain pre-reserved from the description; stress level load ≤ 140 ms (level.md)

### R-118 Wall run 0.4: gravity curve, entry window, kick · M
- Goal: movement.md §5.9 0.4: three-phase gravity (arc 0.35, plateau, smoothstep to 1.0 at τ=1), entry window 20–45°, entry kick ≥ 60° with jump, speed floor (never reduces speed), `wallrun.fall_exit_vy`
- API: `WallRunTun` 0.4; feel.md §2.4
- Deps: R-065, R-111, R-112, R-115
- Accept: F4: entry at 30° gives 1.8–2.4 s of wall run with speed loss ≤ 5 % (ref 02 0:04–0:07); the character rises along an arc then plateaus then drops (compare the three phases with 02 0:04–0:07 frame by frame); entry at 15° or 60° is rejected as specified; wall-jump chain of 5 works (ref 03 0:43–0:47)
- Perf: ≤ 2 rays per tick on straight walls (unchanged); no per-tick allocation

### R-119 Curved-wall follow · M
- Goal: movement.md §5.9 curved walls: per-tick inward ray, ±20° fan rays, look-ahead ray, normal smoothing, max turn rate; redirect, not scale
- API: `Detect::wall_follow`; `WallFollowRays` counter
- Deps: R-118, R-117
- Accept: F5: 20/20 scripted runs along a concave and a convex R = 6 m ArcWall complete the arc and exit with ≥ 95 % entry speed (ref 04 0:52–0:56; 06 0:32–0:35); a wall that turns faster than `max_turn_rate` ends the run into Airborne with momentum; debug draw shows the normal and rays
- Perf: ≤ 4 rays per tick (`WallFollowRays` ≤ 4, counter-asserted), total queries ≤ 28 typical; 0 allocations; T3 row stays ≤ 0.12 ms

### R-120 Air dash move · M
- Goal: movement.md §5.15 `Mode::Dash`: linear speed profile, 4.5 m in 0.16 s, flat vertical default (`dash.vertical = Flat`, approved D27; `CameraPitch` stays a tunable option), 1 charge, refill on Ground/WallRun/WallJump/Ledge, cooldown 0.25 s; `Action::Dash`
- API: parkour.md `AirDash` move, `DashState`, `DashTun`; input.md `Action::Dash`
- Deps: R-051, R-112, R-113, R-118
- Accept: F6: 4.5 m ±2 % in open air at 60 and 120 Hz, duration 0.16 s ±1 tick (our own design: no reference clip; the feel reads as a short burst like the boost exit in 04 0:24–0:27); exit speed ≥ 9.0 m/s; the charge is spent and refilled as specified
- Perf: 0 queries when the path is clear except the one forward sweep per tick (≤ 1); `DashState` ≤ 32 B asserted; 0 allocations

### R-121 Air dash interactions and tests · M
- Goal: dash into a wall within 10–60° attaches to a wall run (≤ 2 ticks), head-on bumps, ceiling clamp, ledge grace, dash-to-wall-jump chain
- API: movement.md §5.15 tests list
- Deps: R-120, R-063, R-066, R-119
- Accept: Scenario tests per the movement.md §5.15 list at 60 and 120 Hz, all green; dash at 30° into a wall → WallRun within 2 ticks with speed ≥ exit speed; Z13 (air dash gaps) completes; replay of the chain is deterministic
- Perf: scenarios under `assert_zero_alloc_ticks`; query counts in `perf/baseline.ron` (≤ +10 %)

### R-122 Boost pad · S
- Goal: movement.md §5.16: pad sensor → `Redirect` to pad dir + `Floor(pad speed)`, lift, `BoostPad` event, overspeed decays back to run speed
- API: `SensorKind::BoostPad`, `MovementEvent::BoostPad`, `PadTun`
- Deps: R-117, R-112
- Accept: Z14: running over a pad adds speed along the pad dir and lift per level data (ref 01 0:07, 0:16, 0:36); boosted speed bleeds to 8.0 at 1.5 m/s² (ref 04 0:24–0:27); an air pad works the same; the event carries pad id
- Perf: pad overlap is an AABB test inside the sensor loop (0 queries); T5 ≤ 0.02 ms with 8 sensors

### R-123 AnimBridge and flourish slots · M
- Goal: animation.md Part 3: `AnimBridge`, `FlourishSlot` (JumpFlip, DashTwist, VaultFlip, WallExitSpin, RollIn) as procedural rotations on the visual root, new events AirDashStart/End, BoostPad, Custom
- API: animation.md `AnimBridge`, `AnimOut`, `FlourishRule`
- Deps: R-050, R-116, R-120
- Accept: A leap with predicted airtime ≥ 0.7 s plays JumpFlip (ref 04 0:37–0:39; 05 0:08–0:09); dash plays DashTwist; rolled landing plays RollIn; flourishes never change the sim replay hash (S10 test, Placeholder vs flourishes on)
- Perf: `AnimOut` Copy ≤ 160 B on the stack; presentation RNG separate from sim; 0 allocations; bridge update ≤ 0.02 ms

## P8 — Rendering completeness

### R-080 Shadow map · M
- Goal: Sun shadow pass, texel-snapped box, 3×3 PCF
- API: render.md Passes #1
- Deps: R-070
- Accept: Player shadow visible on floor and on ledges; no shimmering when walking
- Perf: shadow pass ≤ 0.40 ms GPU p99 with ≤ 600 casters instanced (measured once R-085 lands)

### R-081 MSAA 4× · S
- Goal: MSAA colour + resolve
- API: EngineConfig.msaa
- Deps: R-080
- Accept: Grid lines and edges smooth; toggle in config
- Perf: opaque pass with MSAA 4× ≤ 2.0 ms GPU p99 at 2560×1440; MSAA targets ≈ 150 MiB at 1440p; MSAA stays a config switch

### R-082 glTF static meshes · M
- Goal: Load glTF meshes, materials, node hierarchy; Entry::Gltf in levels
- API: assets.md `load_gltf`, `spawn_gltf`; level.md `Entry::Gltf`
- Deps: R-041
- Accept: A Khronos sample (e.g. Duck/Box) shows in the range with correct orientation/scale
- Perf: shared vertex/index buffers per format (performance.md G-6); CPU mesh data freed after upload and collider build (A2); GPU vertex 32 B static, 48 B skinned (0.6, was 40 B)

### R-083 Hot reload: shaders, textures, glTF · S
- Goal: Rebuild pipelines / re-upload on change, keep old on error
- API: assets.md `Reloaded`; render.md `sync_assets`
- Deps: R-082
- Accept: Editing lit.wgsl updates live; a broken shader logs an error and keeps rendering
- Perf: a reload creates GPU resources only on the reload frame (`GpuCreations` spikes once, then 0); peak memory = old + new for one asset

### R-084 Stress scene + perf budget · S
- Goal: 2,000-box field toggle; measure; fill the measured column of performance.md §2.2 and §2.3
- API: diagnostics counters
- Deps: R-080, R-085
- Accept: Meets goals.md perf criteria on M-series Mac (recorded in tasks notes)

### R-085 GPU pass timings · S
- Goal: Per-pass timestamp queries, 3-slot readback ring, overlay rows; shows "n/a" when the feature is missing
- API: render.md `GpuTimers`; diagnostics.md `GpuTimings`
- Deps: R-080, R-034
- Accept: On M1 the overlay shows shadow, opaque, lines, resolve and egui ms; their sum is within 10 % of the GPU frame time in an Xcode GPU capture; readback never blocks (frame time unchanged ±2 % with timers on)
- Perf: this is how S14 is measured; support of `TIMESTAMP_QUERY` on M1 is verified here and the answer written to performance.md §7.5

## P9 — Audio and animation basics

### R-090 Audio one-shots from events · S
- Goal: kira init, buses, footstep/jump/land/slide sounds
- API: audio.md `Audio`, `movement_sounds`
- Deps: R-050
- Accept: Footsteps match stride; landing sound volume scales with impact; a build without feature `audio` builds silent (`audio` is a default feature, D35: `--no-default-features --features parkour` drops only audio)
- Perf: mapping allocates 0; ≤ 8 allocs per play under `AllocTag::Audio`; decoded audio ≤ 24 MiB; bank has no strings on the hot path

### R-091 Spatial audio (optional) · S
- Goal: Listener = camera, play_at
- API: audio.md `play_at`, `set_listener`
- Deps: R-090
- Accept: A looping emitter in hub pans with camera

### R-092 glTF skins + clips import · M
- Goal: Parse skins, joint hierarchy, animation channels
- API: animation.md `Skin`, `AnimClip`, `Track`
- Deps: R-082
- Accept: CesiumMan clip list + durations logged; unit test samples known keyframes

### R-093 CPU sampling + crossfade · M
- Goal: Sample, blend 2 clips, palette
- API: animation.md `Animator`, `advance`
- Deps: R-092
- Accept: Debug skeleton lines animate correctly; crossfade 0.2 s without pops
- Perf: `advance` allocates 0 and takes ≤ 0.10 ms for up to 128 joints × 2 clips (D34; was 64) (bench `anim_advance_64` target 0.05 ms); `AnimScratch` is fixed arrays

### R-094 GPU skinning · M
- Goal: lit_skinned.wgsl, palette storage buffer. 0.6 (D28): use the 48 B skinned vertex with the tangent attribute (Snorm16x4 at offset 32; default (1, 0, 0, 1) when the GLB has none) and add `PipelineKey` with `LitSkinned` / `ShadowSkinned`; the normal-mapped and cutout variants come in R-156 and R-157
- API: render.md `DrawItem.palette_base`, `PipelineKey`; skinned vertex layout (render.md §Hero character)
- Deps: R-093
- Accept: CesiumMan renders skinned and matches debug skeleton
- Perf: palette ring of 8 × 128 × 64 B per frame slot (D34; was 8 × 64 × 64 B); no per-frame buffer creation; GPU skinning ≤ 0.10 ms; skinned GPU vertex 48 B (layout test against the WGSL struct, performance.md L7); tangent import allocates only at load

### R-095 Locomotion animator stub · S
- Goal: `CharacterAnimator` impl mapping LocomotionPose → idle/walk/run clips on a sample model. Player model timing and spec: [character-model.md](character-model.md); Ivan's model is wanted (not required) by this task and plugs in by changing `character.ron` only. Missing minimum clips fall back to the nearest clip with a warning
- API: animation.md `CharacterAnimator`
- Deps: R-094, R-050
- Accept: Sample model replaces the capsule visual; walks/runs with speed; sim unchanged (replay hash identical). 0.4: IK and lean arrive in R-129, flourishes in R-123
- Perf: sim trace hash identical with Placeholder and Skinned visual; `Visual` is an enum, no Box<dyn>

### R-096 Player model import + validation · S
- Goal: data-only player visual: `assets/character.ron` names the GLB, clip map and bone map; a debug-build subcommand `validate-character <file.glb>` (feature `dev`) checks the model against [character-model.md](character-model.md) §2 and §4 and prints a report
- API: character-model.md `CharacterDesc`, validator checks; animation.md `MAX_JOINTS`
- Deps: R-092, R-093, R-095
- Accept: swapping the model or the stand-in is a change of `character.ron` (or the GLB file) and needs no code change; the validator fails with a named check on: > 128 joints (D34; was 64), > 4 weights per vertex, height outside 1.80 m ±5 %, non-unit scale, wrong facing, missing required bone or socket, forbidden extension (incl. KHR_mesh_quantization and EXT_meshopt_compression), missing minimum clip (`idle`, `walk`, `run`, `jump_start`, `fall`, `land`), **0.6 (D28): > 2 materials, texture > 2048², a normal map without `TANGENT`, a cutout hair material that is not `alphaMode` MASK + `doubleSided`, `alphaMode` BLEND on any material**; warns on missing full-set clips and non-PNG images; reports the triangle count with no triangle limit (D38; the 40k error and the 30k note are gone). Unit tests use one fixture per error. Runs on CesiumMan-format and on the CC0 stand-in (which needs a bone-name map); its output goes into the R-142 record. Runs on CesiumMan-format and on the CC0 stand-in (which needs a bone-name map); its output goes into the R-142 record
- Perf: validator is offline (no runtime cost); skinned model load ≤ 50 ms including PNG decode of 2 × 2048² (measure; if PNG decode alone exceeds it, record the number and raise it here with a reason); the model stays inside the character budget (no LOD0 triangle cap, D38; ≤ 2 materials, ≤ 2048² textures); textures are decoded, uploaded and released one at a time (CPU cache ≤ 32 MiB, performance.md §3.3)

### R-156 Normal-mapped skinned shader + tangent import · M
- Status: 0.6, D28 (extends D6, does not overturn it)
- Goal: import glTF `TANGENT` and `normalTexture`; `lit_skinned_normal` variant that skins the tangent, builds the TBN and applies the tangent-space normal to the existing Lambert + hemisphere lighting; linear (non-sRGB) upload of the normal map; mips generated at load if absent. No runtime tangent generation: a normal map without tangents is a load error
- API: assets.md `MeshData.tangents`, `AssetError::MissingTangents`; render.md `Material.normal_tex`, `PipelineKey::LitSkinnedNormal`, `pick_pipeline`; 48 B skinned vertex
- Deps: R-094, R-092
- Accept: the heroine (or a stand-in with a baked normal map) renders skinned with the normal map visibly affecting the shading (compare screenshots with the normal map bound to the flat 1×1 normal); lighting stays Lambert + hemisphere (no specular change); a GLB with a normal map and no `TANGENT` fails to load with `MissingTangents`; a skinned GLB without a normal map renders exactly as in R-094; sim unchanged (replay hash identical, S10)
- Perf: 0 allocations per frame in extract/encode (Ours tag); no per-frame GPU creation (`GpuCreations` = 0); G9 (hero body skinning + normal-mapped shading) ≤ 0.08 ms GPU p99 at 2560×1440 MSAA 4× on M1; hero textures ≤ 42.7 MiB with mips; load uploads and releases one texture at a time

### R-157 Cutout hair pipeline + alpha-tested shadows · M
- Status: 0.6, D28
- Goal: material flags from glTF (`alphaMode` MASK + `alphaCutoff`, `doubleSided`; BLEND rejected); `lit_skinned_cutout`: alpha test, alpha-to-coverage under MSAA 4×, two-sided with flipped normal/tangent on back faces, depth write on; `shadow_skinned_cutout`: alpha test with the same cutoff in the shadow pass, no culling
- API: render.md `AlphaMode`, `Material.alpha`, `Material.double_sided`, `PipelineKey::LitSkinnedCutout`, `PipelineKey::ShadowSkinnedCutout`; assets.md `AssetError::BlendedTransparency`
- Deps: R-156, R-080, R-081
- Accept: the heroine's hair cards render with soft MSAA edges and holes where the alpha is below the cutoff; hair seen from behind, from the side and while the camera orbits shows no sorting artifacts (no cards popping in front of or behind others as the view changes); the hair casts a hair-shaped shadow, not solid quads; with MSAA off the hair falls back to a hard alpha test and still renders correctly; a BLEND material fails to load with a named error; sim unchanged
- Perf: 0 allocations per frame; `GpuCreations` = 0 in steady state; G10 (hair) ≤ 0.05 ms GPU p99; shadow pass G1 ≤ 0.43 ms incl. the hair caster; hero adds ≤ 4 draw calls (body + hair in opaque and shadow), total ≤ 150; GPU total ≤ 4.0 ms (plan 3.59 ms, measured in R-084/R-143 style runs with the hero)

### R-176 Hero skinning and shadow GPU cost (88k tris) · S
- Status: proposed, awaiting Ivan (D38, 2026-12-16: no hero LOD0 triangle cap)
- Goal: measure the GPU cost of the char-heroine hero model (88k tris) for skinning and the shadow pass on the M1, and record the measured values as a performance.md row (G9/G10 and shadow G1 context). Measurement only; it does not set a triangle cap or a new budget
- API: diagnostics GPU timestamps (performance.md §2.3)
- Deps: R-157, R-096, R-084
- Accept: on the M1, with the char-heroine model, GPU timestamps recorded for hero skinning + shading and for the hero's shadow caster (body + hair), median and p99 over the usual perf run; the numbers are written next to G9, G10 and G1 in performance.md; if a measured value exceeds a planned row, the gap is reported to Ivan, not resolved here
- Perf: measurement task; no new runtime cost

## P13 — Camera, animation feel, FX (D23)

### R-125 Camera feel: elastic follow and FOV · M
- Goal: camera.md `CameraFeel`: critically damped spring follow (ω 12 xz / 8 y), lag clamp, FOV from speed, FOV kicks on events
- API: camera.md `spring`, `spring3`, `FeelState`, `FovKicks`
- Deps: R-055, R-111, R-120
- Accept: F8: steady lag at 8 m/s is 1.1–1.5 m (ref 02 0:24–0:30); F10: dash gives +10 ±1° FOV peak that decays in ≈ 0.25 s (ref 04 0:24–0:27 for the boost-kick feel); spring converges without overshoot and is dt-independent within 1 %; with all feel gains 0 the replay hash is unchanged
- Perf: 1 sphere cast per frame (asserted, unchanged); springs are scalar math (≤ 0.01 ms); 0 allocations; `FeelState` ≤ 80 B

### R-126 Camera roll, impact shake, tight pull-in · S
- Goal: wall-run roll (14°, ω 14/8, signed), trauma shake from heavy landings and pads, pull-in with ease-out and `min_arm`
- API: camera.md `CameraFeel` roll/shake/arm fields
- Deps: R-125, R-118, R-116
- Accept: F9: roll reaches 14 ±1° within 0.2 s on wall-run entry and releases in ≈ 0.35 s (ref 02 0:05–0:08; `roll_sign = +1` approved (D25): head tilts away from the wall; verify side by side with 02 0:05–0:08, a flip is a one-field data change); shake only for impact ≥ 9 m/s and pads (ref 02 0:30; 01 0:25); in a 3 m corridor the camera never shows through a wall and eases back out over 0.35 s
- Perf: fixed 256-entry noise table, no RNG; 0 allocations; shake adds 0 queries

### R-127 FX pools: dust and trails · M
- Goal: render.md `FxApi`: `DustPool` (192), 4 `TrailEmitter`s (24 points), `fx_trail.wgsl`, `fx_dust.wgsl`, `fx_step`
- API: render.md `fx_step`, `FxTun`
- Deps: R-080, R-123
- Accept: Trails on hands and feet above 9.5 m/s and during dash (ref 04 0:07–0:09, 0:24–0:27); dust on landings ≥ 6 m/s, slides and wall-run starts; overflow overwrites oldest and counts `FxOverflow`; removing FX does not change the sim hash
- Perf: pools fixed at init (7.5 KiB + 2 KiB), 0 allocations per frame; F9 ≤ 0.05 ms, G6 ≤ 0.10 ms (timestamps R-085); 2 draw calls

### R-128 Speed lines · S
- Goal: `fx_speed.wgsl` fullscreen procedural radial streaks, intensity from speed and kicks (start 9.5, full 14 m/s, max alpha 0.35, 48 streaks)
- API: render.md `SpeedLines`
- Deps: R-125, R-031
- Accept: Lines fade in above 9.5 m/s, strongest on dash and pad (ref 04 0:24–0:27); invisible at run speed; UI draws on top unaffected
- Perf: 1 draw, no texture, G7 ≤ 0.08 ms; no new pass

### R-129 Procedural lean, hand and foot IK · M
- Goal: animation.md Part 3: spine lean from lateral accel and heading rate, two-bone analytic IK for hands (ledge, vault) and feet (angled wall run); placeholder shows goals as debug spheres. Needs a humanoid rig with the IK chains from [character-model.md](character-model.md) §2; Ivan's model is required for a meaningful result, a validated CC0 stand-in works otherwise (R-096)
- API: animation.md `IkGoal`, `solve_two_bone`, `AnimTun.lean_*`
- Deps: R-123, R-095, R-096
- Accept: Lean into 540°/s turns up to 15° (ref 02 0:24–0:27; 06 0:12–0:17); hands land on ledge points (ref 05 0:47–0:56); feet stay on the wall plane during a wall run (ref 02 0:04–0:07); sim hash unchanged with IK on
- Perf: IK adds 0 physics queries (goals come from the pose); `AnimBridge::update` ≤ 0.02 ms per character; F3 ≤ 0.13 ms (bench `anim_bridge`)

## P14 — Grey-box look (D23)

### R-134 Grey-box grid, palette, flat sky, fog · S
- Goal: render.md grey-box section: triplanar dominant-axis grid minor 1 m / major 4 m, palette table, flat sky, optional exp2 fog, one directional shadow
- API: render.md `GridParams`, `Fog`, palette consts
- Deps: R-014, R-080
- Accept: Grid lines continuous and 1 m / 4 m measurable; minor lines fade past 40 m (no moiré); screenshot next to frames of 03 (grey polygon) and 06 (grey-box brutalist) reads as the same family of look (grey/white, subtle grid, one shadow); max lit value ≤ 1.0
- Perf: G2 ≤ 2.10 ms (grid + fog part ≤ 0.05 ms); 0 new passes; shader constants in one uniform

### R-135 Crease AO from per-instance mask + contact decals · M
- Goal: render.md AO option A: 6-bit face mask computed at level load, shader crease darkening, ≤ 128 contact decals for boxes > 1 m tall
- API: `DrawItem.flags` bits 8–13; level.md load step
- Deps: R-134, R-041
- Accept: Wall-floor and ceiling creases darken visibly in the feel course; stress field has AO off; decision recorded: if A looks wrong, SSAO is revisited here with a cost sheet (0.4–0.6 ms) before any change
- Perf: AO adds ≤ 0.05 ms (G2) + decals ≤ 0.05 ms (G8); load adds ≤ 40 ms for 2,000 boxes; instance flags ring fixed 16 KiB per frame slot; 0 per-frame allocations

### R-136 Neon accent materials by interactable type · S
- Goal: `AccentKind` palette (pad pink, wall-run blue, ledge amber, ladder yellow, beam teal, hazard red, rail green), edge-strip emission, accents assigned by role at level load
- API: render.md `AccentKind`; level.md role rule
- Deps: R-134, R-117
- Accept: Pads read pink (ref 01 0:07, 0:16), wall-run faces blue edge strips (ref 04 0:36–0:42 blue bars as the colour reference), one colour per type and never reused; neutral geometry stays grey; the colour table in render.md matches the shader constants (test)
- Perf: 4-bit kind in `DrawItem.flags`; no extra draw calls; emission is a constant lookup (≤ 0.02 ms GPU)

## P15 — Feel course, checks, sign-off (D23)

### R-140 Feel course scene · M
- Goal: `levels/feel-course.ron`: zones Z12 wall-run arena (straight + concave + convex), Z13 air-dash gaps, Z14 pads and momentum, Z15 roll drops, Z16 chain course; built from Design's engine-constrained layout (needs N-E12)
- API: level.md entries; game.md zones
- Deps: R-070, R-117, R-122, R-134
- Accept: Every zone has a teleport and label (R-071); each feel-profile move is triggerable in its zone; the course loads ≤ 140 ms and hot-reloads keeping the player
- Perf: ≤ 700 draw items, ≤ 80 draw calls, ≤ 120 ArcWall colliders; 0 per-frame allocations

### R-141 Feel checks F1–F10 and Feel panel · M
- Goal: scenario tests and a UI Feel panel for the ten checks in feel.md §5, with a report file for R-102
- API: ui.md Feel panel; tooling.md scenarios
- Deps: R-140, R-114, R-119, R-121, R-126
- Accept: Each of F1–F10 runs headless (F8, F9, F10 on the presentation side with a stepped camera) and prints measured value, band and clip ref; all inside band on `feel.ron`; the report is written to `perf/feel-report.txt`
- Perf: all scenarios under `assert_zero_alloc_ticks`; the panel allocates only when visible

### R-142 Feel profile pass with Ivan · M
- Goal: sit with Ivan on the feel course, compare against the clips side by side, retune `feel.ron`, verify `roll_sign = +1` (D25), confirm the flat dash default (D27). Extras are settled (D26): ghost overlay after this sign-off (R-144), sliding edge grab skipped
- API: `profiles/feel.ron`; feel.md values
- Deps: R-141, R-128, R-129, R-136
- Accept: Ivan signs off wall run, air dash, camera and landing roll feel; changed values logged in feel.md with the date; F1–F10 re-run inside band. Character: Ivan's model from [character-model.md](character-model.md) is wanted here for a meaningful sign-off of lean, IK and clips (R-096 import report attached); if it is not delivered, the stand-in is used and the sign-off covers movement and camera only
- Perf: no budget row changes without the PR buying them back

### R-143 Feel perf gate · S
- Goal: measure the 0.4 rows (F9, G6–G8, T3/F2/F3 changes), stress field with FX on, size asserts, soak
- API: performance.md §2.2, §2.3, §4.1
- Deps: R-141, R-084, R-085
- Accept: Measured values written next to the targets; T/F rows ≤ budget, GPU ≤ 3.43 ms planned (cap 4.0); RSS growth ≤ 1 MiB per 10 min with FX running; size asserts for `Mode`, `FeelState`, `AnimOut`, `Dust`, `TrailPoint` present
- Perf: any row over budget blocks R-102 until a row is bought back

## P10 — Polish and milestone gate

### R-100 Feel pass · M
- Goal: Tune the **engine defaults** (no profile) on the range with Ivan; save tuning.ron. The feel profile is tuned in R-142
- API: Tunables
- Deps: R-075
- Accept: Ivan signs off feel; defaults updated in movement.md

### R-101 Windows build check · S
- Goal: CI or manual Windows build + run
- API: —
- Deps: R-070
- Accept: `cargo run -p test-a16277` works on Windows (logged once)

### R-102 Milestone acceptance run · S
- Goal: Walk the goals.md checklist
- API: —
- Deps: all core tasks (P0–P15; P16 only if picked)
- Accept: Every criterion in goals.md checked with evidence (video/replay file), including feel goals S19–S26 (R-141 report)
- Perf: performance.md §2.2 and §2.3 filled with measured numbers (incl. rows F9, G6–G8); S11–S18 checked with evidence. The tier-3 run checks `scope_overhead` ≤ 50 ns on aarch64 macOS. R3: the aarch64 clock does two u64 divisions per read; check that if `scope_overhead` on the Mac comes close to 50 ns. Hosted Linux is not that gate: the x86 path is two `Instant` reads and measured about 50 ns in CI and higher on a loaded box

## P18 — Combat sim core (D37; may start before the R-142 sign-off)

Approved 2026-12-16 (D37). Sim only, no assets, so these may run before R-142 once their deps are done; milestone 1 scope is unchanged. Numbers follow game/research/movement-combat.md §4 (60 fps frames; 2 ticks per frame at 120 Hz). Ids: char-tsubame, enemy-ashigaru, enemy-tate, enemy-karasu (game/names.md). char-tsubame is a separate model from char-heroine; her model is a future, separate handoff (N-E26, D38). Spec: proposals/combat.md (kept outside the repo).

### R-162 Combat clock, frame tables, combat input · M
- Status: approved 2026-12-16 (D37); milestone 2 phase P18, after the R-142 feel sign-off; may start earlier (sim only, no assets)
- Goal: `combat` module (L3, headless set): `CombatClock` (60 Hz frame clock from the tick, `k = tick_hz / 60`), `FrameData` + `MoveTable` loaded from `combat.ron` through the Profile hot-reload path, `Combatant` + `ActionSlot` + `request` (cancel windows, input buffer in frames), `MoveIntent.action: ActionView`; input `Action` gains Attack, Heavy, Deflect (held = guard), Dodge, LockOn
- API: proposals/combat.md §3.3–§3.4; input.md `Action`; character.md `MoveIntent`
- Deps: R-110, R-111, R-022, R-046
- Accept: config load rejects a `tick_hz` that is not a multiple of 60 with a clear error; `combat.ron` with Design's §4 tables loads, and a bad range (active past total, deflect below the 4 f floor, duplicate name) fails with the entry path; a light attack 7/3/13 started at frame F is in startup for frames F..F+6, active F+7..F+9, recovery F+10..F+22 and idle at F+23, at 60 and 120 Hz; a press that lands on the second tick of a frame starts the action on the next frame start; a cancel inside its window starts the new move and outside it buffers for the buffer length; hot reload of `combat.ron` applies between ticks
- Perf: 0 allocations per tick; `FrameData` ≤ 160 B (156 B measured, D40), `Combatant` ≤ 64 B, `CombatClock` ≤ 16 B (size asserts, performance.md §4.1 rows added)

### R-163 Combat volumes and hit resolution · L
- Status: approved 2026-12-16 (D37); milestone 2 phase P18, after the R-142 feel sign-off; may start earlier (sim only, no assets)
- Goal: analytic hurt capsules (≤ 4 per combatant, root-relative, from data) and swept hit shapes (≤ 2 per active window; capsules, plus the tate sweep's analytic sector 3.0 m / front 180° / y ≤ 0.8 m, D39; previous frame pose → current); team filter; hit-once per action and target; i-frame evade, deflect window with Design's spam rule (D39: 12 f; −4 f per non-deflecting press within 30 f of the previous press, floor 4; +4 f per 30 f without a press, up to 12; a successful deflect resets to 12), guard and `GuardRule`; contacts collected per frame then applied; `CombatEvents`; a target dummy `Combatant` with a health value (also the game-ui.md U2 target); the game crate applies HP, posture, Flow and style rank from the events
- API: proposals/combat.md §3; `combat::frame_step`, `CombatEvent`, `Contact`
- Deps: R-162, R-073, R-075
- Accept: a scripted fight (char-tsubame vs the dummy and one scripted attacker: light 7/3/13, heavy 16/4/24, a deflected 3-string 18/4/14 → 18/4/14 → 28/5/34 (D39), a dodge whose i-frames f4–f17 cover an active frame, a spammed deflect reaching the 4 f floor, a posture break) replayed at 60 and 120 Hz gives identical event logs (frame, attacker, target, move, contact kind) and identical invulnerability results, with every contact ≥ 5 cm inside or outside its volume; the tate sweep sector hits a player standing beside tate inside the 3.0 m half-disc and misses one outside it; spammed deflect presses shrink the window from the previous press, it recovers 4 f per 30 f without a press, and a success resets it to 12 f; posture break and deathblow appear as `Custom` id 0 and id 1; same-team attacks never connect; one attack never hits the same target twice; a 3-frame active light attack crossing a target at 8 m/s still connects (swept volume); trades in one frame land both ways regardless of entity order
- Perf: `frame_step` ≤ 10 µs on M1 for player + 8 attackers with all windows active (bench `combat_frame_9`), 0 physics queries, 0 allocations per tick (`assert_zero_alloc_ticks`); spike reference: 96 capsule tests 1.05 µs on the review box

### R-164 Hitstop · S
- Status: approved 2026-12-16 (D37); milestone 2 phase P18, after the R-142 feel sign-off; may start earlier (sim only, no assets)
- Goal: `character::Hitstop` per-entity tick counter; `tick<M>` skips frozen controllers (velocity kept, gravity paused); action frames, AI and Flow timers don't advance; `freeze` takes the max, never stacks; values from the tables (light 4 f, heavy 7 f, deflect 6 f, posture break 10 f); camera, UI, audio and input buffering keep running; the animator pauses clip time while frozen (presentation)
- API: proposals/combat.md §4
- Deps: R-163
- Accept: in a hit test the attacker and target each stay frozen for exactly N frames (N·k ticks) for each of light, heavy, deflect and posture break, at 60 and 120 Hz; other combatants keep moving; a press during hitstop is buffered and starts on the first free frame; the replay hash is identical across 3 runs; the camera shake and UI fade keep updating during the freeze
- Perf: ≤ 0.2 µs per tick for 9 counters; 0 allocations

## P16 — STRETCH: rail interactables (D24: R-150, R-151, R-153, R-155 approved stretch after R-142; R-152, R-154 deferred; movement.md §5.17)

### R-150 STRETCH Rail framework · approved stretch, after R-142 · L
- Status: approved stretch, after R-142 (D24)
- Goal: `Mode::Rail`, `RailPath` (Line/Arc/Tube), `RailKind`, `LaunchRule`, `RailDef` table, `SensorKind::Rail`, entry/exit with momentum rules
- API: movement.md §5.17; level.md `Rail`; physics.md `SensorKind::Rail`
- Deps: R-113, R-112, R-117, R-142
- Accept: A line rail attaches within reach, carries momentum along the path and launches by rule; the framework adds no kind-specific code outside `RailKind` params
- Perf: `RailState` ≤ 40 B; 0 queries while attached (path math only); `Mode` still ≤ 112 B

### R-151 STRETCH Swing bar · approved stretch, after R-142 · M
- Status: approved stretch, after R-142 (D24)
- Goal: hang, 360° swing, forward swing-off launch (reworked "immediate swing-off" per press), hand IK
- API: `RailKind::Bar`
- Deps: R-150, R-129
- Accept: Swing and launch visibly like 04 0:33–0:40 and 03 0:40–0:43; exit speed ≥ entry speed; FOV kick +6° on exit
- Perf: as R-150

### R-152 STRETCH Vertical pole · deferred · M
- Status: deferred (D24); not scheduled
- Goal: attach, climb or spin, directional launch
- API: `RailKind::Pole`
- Deps: R-150
- Accept: Matches 05 0:24–0:28 and 04 0:28–0:31 in structure (attach, spin, launch); no bending physics
- Perf: as R-150

### R-153 STRETCH Zipline · approved stretch, after R-142 · S
- Status: approved stretch, after R-142 (D24)
- Goal: hang and slide along a line with speed profile and release
- API: `RailKind::Zip`
- Deps: R-150
- Accept: Matches 01 0:37–0:39 in structure; speed profile data-driven
- Perf: as R-150

### R-154 STRETCH Pipe slide · deferred · M
- Status: deferred (D24); not scheduled
- Goal: enter a tube path, slide along it, exit with momentum (no swimming, no water)
- API: `RailKind::Pipe`, `RailPath::Tube`
- Deps: R-150
- Accept: Matches the tunnel run in 06 0:24–0:31 in structure; camera tight pull-in holds inside the tube
- Perf: as R-150; camera still 1 cast per frame

### R-155 STRETCH Rail accents and course zone · approved stretch, after R-142 · S
- Status: approved stretch, after R-142 (D24)
- Goal: green rail accents (R-136 palette), zone Z17 on the feel course, scenario tests for the approved kinds (swing bar, zipline)
- API: level.md `Rail`; game.md Z17
- Deps: R-136, R-140, R-142, R-151, R-153 (and R-152/R-154 only if later scheduled)
- Accept: Swing bar and zipline are reachable in Z17 and have a scenario test at 60 and 120 Hz; deferred kinds are absent from the zone
- Perf: scenarios under `assert_zero_alloc_ticks`

## P15 add-on (0.5) — after R-142

### R-144 Ghost-run overlay · S
- Status: approved, only after R-142 sign-off (D26)
- Goal: a translucent replay character (the ghost) plays a saved replay on the feel course, drawn with the existing skinned or placeholder visual, made translucent by dithered alpha-to-coverage under MSAA (no transparency sorting, no new pass); toggle from the Replay panel
- API: tooling.md `Player`, `Replay`; render.md alpha draw
- Deps: R-142, R-073, R-095
- Accept: the ghost follows the recorded path frame-accurately and never changes the live sim (replay hash identical with and without it); toggle hides it
- Perf: 1 extra draw call (≤ 150 cap holds), 0 allocations per frame, ghost pose sampled from the replay buffer, no physics

## P17 — Hair (0.10, D34)

### R-160 Spring-bone hair · after R-142 · M
- Status: approved (D34), after the R-142 feel sign-off; outside the milestone gate. Until then hair bones follow the head rigidly (bind pose)
- Goal: `HairSim` ([modules/hair.md](modules/hair.md)): read the `hair_*` chains and `rinne_hair` extras, and the `col_*` collider nodes and `rinne_collider` extras, at load; simulate once per render frame on the CPU (Verlet, distance constraints, sphere and capsule collision); write hair joint local rotations before the global and palette pass. `MAX_JOINTS` = 128 from R-093/R-094/R-096
- API: hair.md `HairSim`, `HairChain`, `HairParams`, `Collider`, `HairSim::step`; character-model.md §2.1
- Deps: R-142, R-093, R-094, R-096, R-157
- Accept: the heroine's hair swings and settles on run, wall run and air dash, and returns to rest when idle; no body penetration at the test poses (idle, run, crouch, roll, wall run l/r, air dash, hard landing); stable at 30, 60, 120 and 240 fps with the same look; a teleport or respawn resets the hair without a snap; hot reload of the GLB picks up changed `rinne_hair` values; sim unchanged (replay hash identical with hair on and off, S10); repo docs updated in the same PR (AGENTS.md, .cursor/rules/rinne.mdc and any in-repo docs that state the joint cap or hair rig: `MAX_JOINTS` = 128, `hair_*` chains, `rinne_hair` and `rinne_collider` extras, `col_*` colliders). Exception: if a 128-joint model reaches the repo before R-160, raise the cap, the validator check and its docs first as a small change on R-093/R-094, and R-160 then only adds the hair docs
- Perf: 0 allocations per frame (arrays sized at load); ≤ 20 µs per frame for 40 hair bones and 5 colliders on M1 (bench `hair_step_40`, scope `frame.hair`), counted in F3; no extra draw calls; palette 8 KiB per character

### R-161 GPU strand hair prototype · post-milestone, deferred · L
- Status: deferred (D34); not scheduled. Separate engine feature, not an upgrade of the heroine's card hair
- Goal: prototype GPU strand hair (like Unreal Groom or AMD TressFX) on its own test asset: guide curves, not glTF cards. Compute simulation of strands; strand renderer with thin-line or ribbon drawing, transparency handling and strand shadows. The anime heroine keeps spring-bone card hair
- API: none yet; a design note before scheduling
- Deps: R-160, R-094
- Accept: the test asset renders and simulates strands; the perf gate is passed before strands are used on any shipped character: measured GPU cost on M1 at 2560×1440 written down, and the 4 ms GPU budget re-planned to fit it
- Perf: estimate 1–3 ms GPU on M1 against about 0.4 ms headroom in the 4 ms budget (plan 3.59 ms), so the gate decides; 0 allocations per frame in our code

## P19 — Game UI layer (D36; after R-142)

Approved 2026-12-16 (D36): option B, egui debug-only + engine-owned `game_ui` layer. Runs after the R-142 feel sign-off. Spec: proposals/game-ui.md (kept outside the repo) §8. D39 (2026-12-16): the ground ring decal under lock-on targets is approved (R-174); the font ships as a TTF asset file in the game folder, hot-reloadable (R-172).

### R-172 Game UI core: pipeline, atlas, layout · M
- Status: approved 2026-12-16 (D36); after R-142
- Goal: L4 module `game_ui`: `ui.wgsl` in pass 4 between `fx_speed` and egui (1 instanced draw of 32 B `UiInstance`: rect, rounded rect, ring/arc SDF, triangle, glyph), 2048² R8 atlas baked with fontdue (new allowlisted crate, features `std`, `simd`), `GlyphSource` seam, `UiDrawList` (frozen 4,096), `UiLayout` (reference px at 1080p, user scale 0.8–1.2, 5 % safe rect, anchors), `ui_theme.ron` hot reload
- API: proposals/game-ui.md §8; render.md pass 4; performance.md §10.1 (fontdue)
- Deps: R-142, R-081, R-083
- Accept: text, rects, rounded rects, bars, rings and arcs draw in painter order in 1 draw call; layout tests at 16:9, 16:10 and 21:9 keep the 5 % safe area and scale 80–120 %; 28 px at 1080p renders at 37.3 px at 1440p; a theme edit hot-reloads; a screenshot test compares 28 px text against the browser concepts; `cargo tree -e features -i fontdue` shows no `parallel`; the font is a TTF asset file in the game folder (Inter, OFL), loaded through the asset system and hot-reloaded on change (re-bake the atlas, upload once), not `include_bytes!` (D39)
- Perf: 0 allocations per frame (alloc harness, HUD 600 frames); F10 ≤ 0.08 ms, G11 ≤ 0.10 ms (bench `game_ui_build`, GPU timestamp); `GpuCreations` 0 per frame

### R-173 Widgets, focus navigation, tweens · M
- Status: approved 2026-12-16 (D36); after R-172
- Goal: immediate widgets text, rect, rounded rect, bar, ring/arc, button, toggle, slider, confirm dialog (modal scope); `FocusState` geometric 4-direction navigation with per-direction overrides, hold-repeat (0.40 s delay, 0.08 s interval); `Input::ui_view` → `UiInput` with keyboard and pad parity and last-device prompts (text labels); `TweenTable<32>` fade and pulse with an alpha stack
- API: proposals/game-ui.md §8; input.md `UiInput`
- Deps: R-172, R-074
- Accept: every menu item is reachable and operable with the pad and the keyboard alone; overrides win over the geometric choice; focus cannot leave a modal and Back closes it; sliders change by step on left/right and repeat while held; prompts switch between keyboard and pad labels with the last device; a fade reaches 0 and 1 in the set time (0.15–0.25 s) and a pulse returns to 1.0; focus-graph and tween unit tests pass
- Perf: 0 allocations per frame with menus open; focus pass over ≤ 64 nodes and ≤ 32 tweens inside F10

### R-174 Game screens, HUD and world markers · M
- Status: approved 2026-12-16 (D36); after R-173
- Goal: title, pause, settings (UI scale, invert Y, volume sliders and toggles as Design lists) and confirm-quit screens; the HUD per Design's chosen concept in `game_ui`; `hud()` moves out of egui and the debug readouts (speed, mode) stay in an egui F1 panel; `project()` world anchors with on-screen and offscreen results; lock-on reticle and target bar for one target, the R-163 static target dummy; the ground ring decal under the lock-on target (D39): a depth-tested ring decal in pass 2 next to the AO contact decals, drawn only while a target is locked, look from N-E22
- API: proposals/game-ui.md §6–§8; ui.md `hud`; combat `TargetLock` (R-165)
- Deps: R-173, R-072, R-163
- Accept: title → play → pause → settings → resume and quit-with-confirm work with pad and keyboard; pause stops sim ticks and the menu keeps drawing; the HUD shows the contextual Flow element with a 0.15–0.25 s fade; the reticle and bar stay on the dummy's projected point while the camera moves and report Offscreen behind the camera; removing the game UI leaves the replay hash unchanged; HUD look uses grey, white and one accent, never the interactable neons; the ground ring appears under the locked target, follows it on the ground, is hidden by occluding geometry and disappears when the lock breaks
- Perf: 0 allocations per frame with HUD + settings open for 600 frames; F10 and G11 within budget; ring decal G12 ≤ 0.02 ms GPU

### R-175 Game UI gates · S
- Status: approved 2026-12-16 (D36); after R-174
- Goal: wire the game UI gates: zero-alloc frame test (HUD + settings, 600 frames), bench `game_ui_build` (HUD and settings variants) in perf tier 1, GPU timestamp on the ui draw, counters `UiInstances` and `UiMissingGlyphs`, size assert `UiInstance` = 32 B
- API: performance.md §2.2 F10, §2.3 G11, §7
- Deps: R-174, R-034, R-085
- Accept: all gates run in CI or locally as the tier requires; F10 and G11 measured on M1 and written into performance.md next to the estimates; the frame allocation count is 0 with the HUD and menus open
- Perf: F10 ≤ 0.08 ms CPU, G11 ≤ 0.10 ms GPU

## P18 — Combat and AI (D37; milestone 2, after R-142)

Approved 2026-12-16 (D37): milestone 2 phase after the R-142 feel sign-off. The HUD dot uses the game UI world anchors; until they land, R-165 falls back to the egui debug painter.

### R-165 Lock-on targeting and camera framing · M
- Status: approved 2026-12-16 (D37); milestone 2 phase P18, after the R-142 feel sign-off
- Goal: `world::TargetLock` and `Targetable`; `combat::update_lock` on frame ticks (toggle to the best target ≤ 20 m inside a 60° cone with LOS, Look-axis flick switches left or right, break after > 1.0 s without LOS or beyond 25 m; all in `LockTun`); attacks face the locked target; camera `LockFraming` blends 3.5 m / −12° / FOV 75 ↔ 4.5 m / −15° / FOV 70 with the existing springs, feel layer on top; HUD dot through game-ui.md `project()` (egui debug painter until game UI lands)
- API: proposals/combat.md §5; camera.md (lock-on leaves "Left out")
- Deps: R-163, R-125, R-126, R-055
- Accept: with 3 dummies at known angles, toggle picks the one nearest the view centre and ignores one at 21 m and one behind a wall; a flick right picks the next one to the right, a flick left the next to the left; the lock breaks 60 frames after LOS is lost (not at 59) and at once beyond 25 m; framing settles to locked values within 0.5 s and back on release, with no pop when the spring arm pulls in; lock state replays identically from InputFrames; the camera still adds exactly 1 shape cast per frame
- Perf: ≤ 1 ray per frame tick while locked, ≤ 16 on toggle or switch; pick ≤ 1 µs; camera F2 +0.005 ms; 0 allocations

### R-166 NPC controller and enemy movesets · M
- Status: approved 2026-12-16 (D37); milestone 2 phase P18, after the R-142 feel sign-off
- Goal: enemy `moveset!` (Ground, Airborne, Act, Perch, PerchJump, Stagger) on `Controller<M>`; NPC motor params (max_slides 2, no step-up on arena floors); enemies step once per frame with dt = 1/60, spread over the frame's ticks by slot parity; frame-clock render interpolation for these entities; steering separation (≥ 1.0 m) that moves enemies, never the player
- API: proposals/combat.md §6.6; character.md; parkour.md ("AI/NPC use" leaves "Left out")
- Deps: R-110, R-113, R-162
- Accept: 8 enemies walking scripted paths on the arena give identical positions (bit-exact) at 60 and 120 Hz; no enemy overlaps another or the player by more than 2 cm for 10 min of a random-input bot; no stuck enemy (S8 rule); enemy motion renders smoothly at a 120 Hz display (no 60 Hz judder in the interpolation test)
- Perf: ≤ 4 queries per enemy step; 8 enemies ≤ 0.04 ms per tick on M1 (bench `npc_step_8`); 0 allocations

### R-167 Enemy brains: FSM, perception, attack tokens · L
- Status: approved 2026-12-16 (D37); milestone 2 phase P18, after the R-142 feel sign-off
- Goal: `ai` module (L3, headless set): `Brain` + per-archetype FSM (enemy-ashigaru strings, enemy-tate front guard 140° (D39) and the perilous low sweep with a 30 f `Telegraph::Perilous`, enemy-karasu perch → throw → relocate → dive kick) with a weighted attack pick from `ai.ron`; perception (range, 120° cone, round-robin LOS 1 per frame tick, arena-wide alert); `AttackDirector` with 2 tokens and 1.5–3.0 s cooldowns from a seeded sim RNG; AI LOD (D37 Q7 b): enemies without a token and farther than 12 m from the player think and step every 2nd frame
- API: proposals/combat.md §6.1–§6.3, §6.7
- Deps: R-163, R-166
- Accept: with 8 ashigaru engaged, at most 2 are in an attack action on every frame of a 10 min bot run, and each enemy's gap between attempts is within 1.5–3.0 s; the ashigaru 3-string plays 18/4/14 → 18/4/14 → 28/5/34 frame-exact (D39); the tate shield bash is 14/6/30 frame-exact; tate guards lights from the front, a heavy or a hit from behind lands, and the sweep shows its telegraph exactly 30 f before active and can't be guarded or deflected; the overlay shows each brain's state; the replay hash is identical 3/3; tokenless enemies farther than 12 m update every 2nd frame and the LOD never changes the replay hash for a fixed input script
- Perf: `think` ≤ 8 µs per frame tick for 8 brains on M1 (bench `ai_think_8`), ≤ 1 query per frame tick for perception; 0 allocations

### R-168 Grid flow-field navigation · M
- Status: approved 2026-12-16 (D37); milestone 2 phase P18, after the R-142 feel sign-off
- Goal: `NavGrid` rasterized from the level's colliders at load (1 m cells, walkable + height class), `Arena` level entry; BFS flow field to the player, rebuilt when the player changes cell and time-sliced (≤ 256 cells per tick); steering samples it; "no path" falls back to hold position
- API: proposals/combat.md §6.4; level.md `Arena`
- Deps: R-041, R-166
- Accept: enemies reach the player around an L-shaped wall and through a 2 m gap on the test arena; a level hot reload rebuilds the grid; a walled-off enemy holds instead of pushing into the wall; reload twice does not grow RSS
- Perf: build ≤ 20 ms at load for a 32 × 32 m arena; ≤ 10 µs per tick time slice on M1; grid ≤ 24 KiB; 0 allocations per tick (spike: 34 µs per full 32×32 rebuild on the review box)

### R-169 Perches, perch jumps, projectiles · M
- Status: approved 2026-12-16 (D37); milestone 2 phase P18, after the R-142 feel sign-off
- Goal: level `Perch` entries (point, normal, radius) with an accent; karasu `Perch`/`PerchJump` moves (`Curve::Bezier`, 1 `fits` check on landing); dive kick as a combat action from a 4 m perch, 22 f commitment (10 f windup + 12 f flight) at 18 m/s, ending on ground contact (D39); `combat` projectile pool (≤ 32, kinematic, one world ray per projectile per frame tick, analytic swept sphere vs hurt capsules, a deflect reflects to team 0)
- API: proposals/combat.md §6.5–§6.6; level.md `Perch`
- Deps: R-117, R-163, R-167
- Accept: karasu lands on authored perches only and faces out from the wall; a 3-kunai fan at 18 m/s hits a standing player and misses one dodging with i-frames; a deflected kunai flies back and can hit karasu; kunai stop at walls; the dive kick hits once and ends on landing, with 22 f from launch commitment to the end of flight from 4 m; identical event logs at 60 and 120 Hz for a scripted karasu sequence
- Perf: ≤ 3 rays per frame tick for 3 kunai; 0 queries in flight for perch jumps; 0 allocations

### R-170 Combat arena, stress scene, budget gate · M
- Status: approved 2026-12-16 (D37); milestone 2 phase P18, after the R-142 feel sign-off
- Goal: `levels/combat-arena.ron` from Design's layout (N-E23) with spawns, perches, cover; a stress scenario: char-tsubame + 8 enemies (5 ashigaru, 2 tate, 1 karasu) all engaged; budget rows T6 (combat + lock-on) and T7 (NPCs) in performance.md, set from measurement. D37 Q7 (b): the 0.5 ms tick cap stays; AI LOD applies to tokenless enemies farther than 12 m; D21 is touched only if the measurement says so, with Ivan
- API: proposals/combat.md §7
- Deps: R-163, R-164, R-165, R-166, R-167, R-168, R-169, R-084
- Accept: the stress scenario runs 10 min with no stuck state and no NaN; tick p99, queries per tick and allocations are recorded on M1 in performance.md next to the §7 estimates; the replay hash is identical 3/3; the chosen budget option (question 7) holds
- Perf: queries per tick ≤ 64 p99; 0 allocations per tick; tick p99 within the approved cap; CPU frame ≤ 3.0 ms p99 at 120 Hz
