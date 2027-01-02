# Performance and memory standard (D21)

Status: APPROVED 2026-12-14 (see `decisions.md`, D21). **0.6 (2026-12-15, D28):** hero budget raised to 40k triangles with a normal map and cutout hair; GPU rows G9/G10 and the shadow note in §2.3, asset memory in §3.3. Applies to every design, spec and PR in Rinne. Rules are numbered so reviews can cite them (M3, C2, E4). Terms: **gate** = a test or CI check fails the build. **target** = a number to verify on the baseline machine; if reality differs, change the number here in the same PR and log why.

Ground: hecs, Rapier for queries only, wgpu, glam, fixed 120 Hz tick, single `rinne` crate, macOS first on Apple Silicon (D1–D9). Nothing here adds a subsystem: it fixes how existing ones allocate, lay out data and prove their cost.

## 1. Baseline and conditions

| Item | Value |
|---|---|
| Baseline machine | Apple M1 (8-core GPU), 16 GB, macOS current, plugged in, display at 120 Hz (ProMotion) when available |
| Window | 2560×1440 physical pixels, MSAA 4×, vsync on for pacing tests, off for throughput tests |
| Build | `--release` with the profile in §7.7 (lto, 1 codegen unit); never debug numbers |
| Scene | Grey-box range (game.md) + one character; "stress" = range + 2,000-box field |
| Statistic | p99 over ≥ 60 s (≥ 7,200 frames) after a 60 s thermal warm-up; medians for benches |
| Fanless Macs | Throttle after minutes: run the 60 s warm-up, report if p99 drifts > 10 % between the first and last 10 s |

All numbers below are **targets to verify** unless marked gate. R-084 and R-102 record the measured values next to them.

## 2. Budgets

### 2.1 Frame math
At 120 Hz one frame = one tick = 8.33 ms. At a 60 Hz display, two ticks per frame (16.67 ms). CPU and GPU overlap (2 frames in flight), so they are budgeted separately, each well under the frame period:

- **CPU main thread ≤ 3.0 ms p99** (36 % of 8.33): leaves ≥ 5 ms for the OS, driver and compositor jitter, and holds with 2 ticks per frame.
- **GPU ≤ 4.0 ms p99** at 2560×1440 (48 %): leaves headroom for thermal throttling and ProMotion pacing.
- **Audio callback ≤ 0.25 ms p99** per 5.33 ms buffer (256 frames at 48 kHz), 5 %.
- Existing gate S4 (goals.md) stays: frame p99 ≤ 8.3 ms on the range, ≤ 16.6 ms on the stress field.

### 2.2 CPU budget per subsystem (target scene, UI hidden unless noted)

| # | Phase (module) | Runs | Budget p99 | Share of 8.33 ms | Measured by |
|---|---|---|---|---|---|
| T1 | Input latch (input) | per tick | 0.02 ms | 0.2 % | scope `input.latch` |
| T2 | `store_prev` + `game.fixed_update` (world, gameplay) | per tick | 0.04 ms | 0.5 % | scope `tick.pre` |
| T3 | Character move runtime + moveset + momentum rules + motor, excluding queries (character, parkour) | per tick | 0.12 ms | 1.4 % | scope `parkour.tick` minus `physics.queries`; bench `parkour_tick` |
| T4 | Physics queries (physics): ≤ 64 per tick. Medians: ray 0.102 µs, capsule cast 0.630 µs, overlap 0.062 µs, contacts 0.142 µs | per tick | 0.25 ms | 3.0 % | scope `physics.queries`, counter `QueriesPerTick` |
| T5 | Sensors (pads, later rails), event buffer (physics, character) | per tick | 0.02 ms | 0.2 % | scope `tick.post` |
| | **Tick total** | per tick | **0.45 ms** (cap 0.5) | 5.4 % (cap 6 %) | scope `tick` |
| F1 | Platform event pump, frame input view (platform, input) | per frame | 0.05 ms | 0.6 % | scope `frame.events` |
| F2 | `game.update`, camera + feel layer (1 sphere cast), transform propagate (camera, world) | per frame | 0.12 ms | 1.4 % | scope `frame.update` |
| F3 | Animation: placeholder 0.01 ms; one skinned character, up to 128 joints (D34, was 64), 2 clips, lean + 4 IK chains, spring-bone hair after R-160 (≤ 20 µs) (animation, hair) | per frame | 0.13 ms | 1.6 % | bench `anim_advance_64` |
| F4 | Audio, main thread: events → cues, ≤ 4 plays (audio) | per frame | 0.05 ms | 0.6 % | scope `frame.audio` |
| F5 | Render prep: extract, sort, merge into instanced runs, ≤ 600 items (render) | per frame | 0.18 ms | 2.2 % | bench `extract_600` |
| F6 | Render encode + submit: 3 passes, ≤ 150 draw calls total incl. 4 FX draws (render) | per frame | 0.77 ms | 9.2 % | scope `render.encode` |
| F7 | Debug draw + egui, panels open (ui) | per frame | 0.55 ms | 6.6 % | scope `ui.draw` (0 when hidden) |
| F8 | Diagnostics, hot-reload poll | per frame | 0.04 ms | 0.5 % | scope `frame.diag` |
| F9 | FX sim: dust ring, 4 trails, speed-line intensity (render) | per frame | 0.05 ms | 0.6 % | bench `fx_step`, scope `frame.fx` |
| | **Frame total, excluding ticks** | per frame | 1.94 ms | 23 % | scope `frame` |
| | **CPU total** (1 tick + frame) | | **2.39 ms**; cap **3.0 ms** | 29 %; cap 36 % | `Counter::CpuFrame` |

**0.4 re-plan (D23).** Feel work adds T3 +0.02, F2 +0.02, F3 +0.03 and the new F9 0.05 (+0.12 ms). It is paid for inside the same table, not from the slack: T2 −0.01, T5 −0.01, F5 −0.02, F6 −0.03, F7 −0.05, F8 −0.01 (−0.13). The trims are real: T2 has 1 dynamic entity, T5 handles ≤ 8 sensors, F5/F6 shrink because the 0.3 numbers were measured-in-the-head with 20 % margin, and F7 is only with panels open. If R-006 baselines show a trim is wrong, the PR that proves it buys the ms back from another row (rule above). Tick total stays 0.45 ms; CPU total moves 2.40 → 2.39.

The 0.61 ms between 2.39 and the 3.0 cap is deliberate slack, not a pool to spend. A subsystem that wants more must buy it from another row in the same PR.

**0.20 game UI (D36, D21 amendment).** New row **F10 game UI ≤ 0.08 ms** per frame (scope `ui.game`), taken from the slack by Ivan's amendment: CPU plan 2.39 → 2.47 ms of 3.0 (slack 0.53 ms). Game UI is on in every gameplay frame, and it allocates nothing; "UI hidden" in §3.1 means the egui debug panels are hidden.

**0.20 combat (D37, milestone 2).** Planned rows for combat scenes: **T6** combat + lock-on ≤ 0.01 ms and **T7** NPCs (AI, motor, nav, projectiles) ≤ 0.06 ms per tick. Worst case (char-tsubame + 8 enemies) ≈ 0.52 ms per tick against the 0.5 ms cap; D37 keeps the cap and updates enemies without a token and farther than 12 m every 2nd frame. R-170 measures and sets the rows.

### 2.3 GPU budget (2560×1440, MSAA 4×, M1)

| # | Pass | Budget p99 | Notes |
|---|---|---|---|
| G1 | Shadow, 2048² depth, ≤ 600 casters, instanced | 0.43 ms | 0.6: includes +0.03 for the hero's alpha-tested hair caster (skinned depth + alpha sample, two-sided; was 0.40) |
| G2 | Opaque: Lambert + hemisphere + triplanar grid + crease AO + fog + emissive accent + 3×3 PCF, MSAA 4× | 2.10 ms | dominant; fill-rate bound (0.4: +0.10 for grid/AO/fog/accent) |
| G3 | Debug lines + x-ray pass | 0.15 ms | ≤ 16k lines |
| G4 | MSAA resolve + present | 0.30 ms | |
| G5 | egui | 0.25 ms | panels open |
| G6 | FX draws: trail ribbons + dust billboards, additive/alpha, no depth write | 0.10 ms | 0.4; ≤ 192 particles, 4 × 24 ribbon segments |
| G7 | Speed lines: fullscreen procedural triangle | 0.08 ms | 0.4; 1 draw, ALU only |
| G8 | AO contact decals: ≤ 128 instanced quads, multiply | 0.05 ms | 0.4 |
| G9 | Hero body: GPU skinning ≈ 25k verts (48 B skinned vertex) + normal-mapped Lambert shading, MSAA 4× | 0.08 ms | 0.6 (D28); ≤ 40k tris at the time, now no LOD0 cap (D38, current model 88k tris; measured by R-176, proposed). Skinning ≈ 0.03, shading ≈ 0.05 (estimate: character ≤ ~4 % of 2560×1440 pixels at the 4 m camera, ×4 samples) |
| G10 | Hero hair: alpha-cutout, two-sided, alpha test + alpha-to-coverage, ≈ 3× overdraw | 0.05 ms | 0.6 (D28); hair ≈ 1–2 % of pixels × 3 layers × 4 samples; `discard` disables early-Z for those draws |
| | **GPU total** | **3.59 ms**, cap **4.0 ms** | 0.6: was 3.43 (+0.16: G1 +0.03, G9 0.08, G10 0.05). Headroom 0.41 ms. Stress field: cap 6.0 ms (FX + decals off in the stress field) |
| G11 | Game UI: 1 instanced draw in pass 4, swapchain, no MSAA (game_ui; D36) | 0.10 ms | 0.20: from the slack (D21 amendment); GPU plan 3.59 → 3.69 ms of 4.0, headroom 0.31 ms. Combat enemies add ≈ 0.21 ms (estimate, D37), plan ≈ 3.90 ms |
| G12 | Ground ring decal under the lock-on target: 1 instanced depth-tested decal in pass 2 (D39) | 0.02 ms | 0.22: from the slack (D21 amendment, like D36); GPU plan 3.69 → 3.71 ms of 4.0, headroom 0.29 ms |

Measured with per-pass timestamp queries (§7.5). Apple's GPU tools (Xcode Metal debugger / GPU counters, https://developer.apple.com/documentation/xcode/optimizing-gpu-performance) are for investigation, not for the gate.

### 2.4 Audio thread

≤ 32 voices, mix ≤ 0.25 ms p99 per 256-frame callback. Decode everything at load (no decode in the callback, no file I/O in the callback).

### 2.5 Counts that bound the cost (gate unless stated)

| Counter | Typical | Cap p99 | Hard limit (debug assert / error) |
|---|---|---|---|
| Physics queries per tick | ≤ 24 (wall run on a curved wall: ≤ 28, rays ≤ 4 for the wall follow) | 64 | 128 |
| Draw calls per frame, all passes (after instance merge) | ≤ 80 | 150 (stress 300) | 1,024 |
| Instances (draw items) | ≤ 600 | 2,100 (stress) | 4,096 |
| Entities | ≤ 3,000 | 4,096 | 16,384 |
| Static colliders | ≤ 700 | 2,100 (stress) | 4,096 |
| Debug lines per frame | ≤ 2,000 | 8,000 | 16,384 (overflow dropped and counted) |
| Movement events per frame | ≤ 8 | 32 | 128 (overflow dropped and counted) |
| FX: dust particles / trail segments / speed-line streaks | ≤ 96 / ≤ 48 / 48 | 192 / 96 / 48 | fixed pools; overflow overwrites oldest, counted `FxOverflow` |
| Momentum rules / moveset moves | ≤ 24 / ≤ 12 | 64 / 16 | `ArrayVec` capacity; load fails above |
| Voices | ≤ 6 | 16 | 32 |
| Skinned characters / joints each | 1 / 128 | 8 / 128; combat scenes 16 / 128 (D37) | 8 / 128; combat scenes 16 (D37: player + 8 enemies = 9; enemies ≤ 64 joints) |
| Combatants / hurt capsules each / hit capsules per window | ≤ 9 / ≤ 4 / ≤ 2 | 16 / 4 / 2 | 16 (`hitmask` is u16), D37 |
| Combat events per frame | ≤ 8 | 32 | 64 (`EventBuf<CombatEvent, 64>`), D37 |
| Projectiles | ≤ 3 | 16 | 32, D37 |
| Game UI instances per frame | ≤ 512 | 2,048 | 4,096, D36 |

## 3. Memory rules

### 3.1 Where allocation is allowed

| Phase | Heap allocation |
|---|---|
| Tick (sim: input latch, parkour, motor, queries, sensors) | **Forbidden.** Gate: 0 allocs per tick after warm-up (§7.1) |
| Frame, our code (update, camera, propagate, animation, extract, debug draw, encode calls) | **Forbidden** with the UI hidden. Gate: 0 outside tagged scopes |
| Inside wgpu calls (`AllocTag::Wgpu`: encoder, submit, present) | Counted, not zero. Target ≤ 150 allocs per frame, ratchet down; baseline measured in R-006 |
| Inside egui with panels open (`AllocTag::Ui`) | Counted; cap = measured baseline + 10 % (R-034). UI hidden: 0 |
| Audio `play` (`AllocTag::Audio`, kira) | Counted; ≤ 8 allocs per play, ≤ 4 plays per frame typical |
| Startup, asset load, hot reload, level load/reload, warm-up | Allowed. Must pre-size everything the steady state will use |
| Another thread (watcher, audio callback) | Counted per thread; the audio callback must not allocate (kira's own guarantee; verify) |

### 3.2 Rules

- **M1. Transient data lives in an arena.** Per-tick scratch in `Arenas.tick` (256 KiB), per-frame scratch in `Arenas.frame` (4 MiB), both bumpalo (https://github.com/fitzgen/bumpalo) wrapped in `FrameArena` (modules/mem.md). `begin()` takes `&mut self`, so the borrow checker proves nothing from last frame is still referenced. Only `T: Copy` goes in (no Drop is run on reset). Capacity is pre-touched at init; a frame that outgrows it is a gate failure (bumpalo would silently malloc a new chunk). Gate: high-water ≤ 50 % of capacity in the scenario suite.
- **M2. Recurring objects use a pool, not allocate/free.** `Pool<T>` (generational slab with a free list, modules/mem.md) backs assets, sound voices and GPU resource maps. Handles are `Handle<T>` = {index: u32, gen: u32}, 8 bytes, Copy. A stale handle yields `None`, never UB. No `Rc`/`Arc`/`RefCell` graphs in engine state; `Arc` is allowed only for foreign API ownership (winit window, wgpu device handles) and for immutable shared data created at load.
- **M3. Hot components are plain, small, Copy data in the ECS** (hecs archetypes are SoA: one array per component). Size table in §4.1; size asserts are gates.
- **M4. No `Box<dyn Trait>` in a per-tick or per-frame path.** Use an enum (closed set) or a generic (open set, static dispatch). `Game` is already generic. Examples in this design: `Curve` enum replaces `Box<dyn TraversalCurve>`; `Visual` enum replaces a boxed animator. A trait object is acceptable at load/reload/UI-event granularity, never inside a tick.
- **M5. Reuse, never rebuild.** Every Vec used per tick or per frame is created once with capacity from `MemBudgets`, then `clear()`ed (capacity kept), never dropped and re-created. Use `Scratch<T>` (a Vec with a frozen capacity: a push beyond it panics in debug and tests, grows with a warning in release) or `ArrayVec<T, N>` when N is a design constant. Gate: capacity-freeze check (§7.1).
- **M6. No String formatting or `String` in hot paths.** Forbidden in tick and in frame code with the debug UI hidden: `format!`, `to_string()`, `String::new`, `Vec<String>`, tracing events above `trace`. Allowed: logging in cold paths; labels as `&'static str` or interned ids; overlay text formatted into the frame arena or an `ArrayString<N>` **only when the overlay is visible**. Components never hold `String` (cold names are interned ids).
- **M7. Sorting and hashing.** Use `sort_unstable*` (in-place; `sort` allocates a merge buffer). No std `HashMap` (SipHash, random order) in tick or frame code: index `Vec`s by handle/collider index; where a map is unavoidable use `FxHashMap` (rustc-hash) and never iterate it in sim code (order is an input to determinism).
- **M8. Structural ECS changes are deferred.** Spawn/despawn/insert/remove during a tick or while iterating goes through `World::commands()` (hecs `CommandBuffer`, https://docs.rs/hecs/latest/hecs/struct.CommandBuffer.html), flushed at a fixed point (end of tick / end of frame). No archetype churn per frame: toggling state uses a field, not add/remove of a component, unless it is rare (spawn, mode with long life).
- **M9. Pre-size the world.** `World::with_capacity(&MemBudgets)` reserves entity ids and the archetypes the game uses (`hecs::World::reserve`). Entity budget: 16,384 hard, 4,096 cap.
- **M10. Size and layout asserts are code.** `const _: () = assert!(size_of::<Transform>() == 48);` in the owning module for every type in §4.1. A change that grows a hot type must change the table in the same PR.
- **M11. Errors are cheap in hot paths.** Hot fns return `Option` or a small `Copy` enum. Startup returns `RinneError`. Load paths do not return `Box<dyn Error>`. Fallible, allocating errors belong to load paths.
- **M12. Hot-path panics are bugs, not control flow.** `debug_assert!` liberally; no `unwrap()` on data that can legitimately be absent (stale handle → `Option`).

### 3.3 Asset memory

| Budget (milestone, hard cap) | Value |
|---|---|
| Textures on GPU | ≤ 48 MiB (e.g. 2 × 2048² or 8 × 1024², RGBA8 with mips = +33 %; sRGB for colour textures, linear for normal maps); single texture ≤ 2048² |
| Meshes on GPU | ≤ 16 MiB; static vertex 32 B (pos f32×3, normal f32×3, uv f32×2), skinned vertex 48 B (pos f32×3, normal f32×3, uv f32×2, tangent Snorm16×4, joints Uint8×4, weights Unorm8×4; 0.6, was 40 B); index u32 (u16 when ≤ 65,535 verts) |
| Character | No LOD0 triangle cap (D38, 2026-12-16; char-heroine, current model 88k tris; was ≤ 40k, D28). 40k tris / ≈ 25k verts = 1.14 MiB vertex (48 B) + 0.23 MiB index (u16) ≈ 1.4 MiB. Textures: base colour + normal map, 2 × 2048² RGBA8 = 32.0 MiB without mips, 42.7 MiB with mips (+33 %). **Hero total on GPU ≈ 33.4 MiB without mips, ≈ 44.0 MiB with mips**: inside the 48 MiB texture cap and 16 MiB mesh cap, but with mips only ≈ 5.3 MiB of the texture cap is left for anything else |
| CPU asset cache (decoded, not yet uploaded or kept on purpose) | ≤ 32 MiB |
| Decoded audio | ≤ 24 MiB (48 kHz mono f32 = 187.5 KiB per second ⇒ ~130 s total); one clip ≤ 5 s, loops ≤ 30 s |
| Process footprint (RSS) | ≤ 512 MiB on the range and on the stress field (§3.5) |

Rules:
- **A1.** One unit mesh per primitive kind (cuboid, wedge, cylinder, capsule); sizes come from `Transform.scale`. 2,000 boxes = 1 mesh, ~8 materials, not 2,000 meshes. Stairs and glTF are the only per-entry meshes.
- **A2.** After GPU upload and collider build, the CPU copy of a mesh/texture is freed (`Assets::release_cpu`) unless loaded with `keep_cpu`. Gate: CPU asset bytes after level load ≤ 25 % of loaded bytes.
- **A3.** Loads that exceed a cap fail with `AssetError::Budget {kind, used, cap}`. No silent growth; tests panic.
- **A4.** Ownership is by scope, not refcount: a level owns the handles it loaded (`LevelHandle`) and unloads them together. `Assets::unload` bumps the generation; stale handles read as absent.
- **A5.** Unload and GPU drops happen between frames (end of `update`), never inside a tick or while a frame references the resource. wgpu keeps a dropped resource alive until the GPU is done with it.
- **A6.** Hot reload replaces in place and frees the old data immediately; peak = old + new for one asset. A failed reload keeps the old asset.
- **A7. Streaming is not in the milestone.** When added: decode on a worker thread, upload ≤ 8 MiB or ≤ 0.5 ms per frame on the main thread, handles gain a `Loading` state. Until then every load is synchronous and happens at startup, level load or a reload key.
- **A8.** Texture formats: RGBA8 now, sRGB for base colour, linear (Unorm) for normal maps. BC7/ASTC via KTX2 (4× smaller) is the first memory lever after the milestone.


**0.6 hero memory notes (D28):**
- Mips: normal maps and base colour use mips (no shimmer at distance), so plan with the 42.7 MiB figure. Mips are generated at load (allowed phase) if the GLB has none.
- CPU cache (≤ 32 MiB): two decoded 2048² RGBA8 images are exactly 32.0 MiB before mip generation, plus the CPU mesh (≈ 2–3 MiB of f32 attributes). Decode, upload and `release_cpu` **one texture at a time** so the peak stays ≈ 16 MiB + mesh; decoding both first would exceed the 32 MiB cap and fail with `AssetError::Budget`. Gate A2 still applies after load.
- PNG on disk: two 2048² PNGs are roughly 5–15 MiB together (content-dependent, unverified); decode time is part of the ≤ 50 ms skinned load target in R-096 and must be measured there.
- Compression on disk (quantization, meshopt) and skinned LODs are deferred (character-model.md §6); they would not change GPU memory, because the importer converts to the 48 B format.

### 3.4 GPU buffer management

- **G-1. Never create GPU buffers, textures, bind groups or pipelines per frame.** All creation goes through `GpuFactory` (counts creations). Gate: `GpuCreations` counter is 0 per frame in steady state; creation is allowed in init, asset upload, resize and shader reload.
- **G-2. Persistent ring buffers.** Per-frame data (draw transforms, debug line vertices, skin palettes, frame uniforms) is written into a persistent `FrameRing`: one GPU buffer sized for N frames in flight (N = 2), sub-allocated per frame with a bump offset, written through a staging belt (`wgpu::util::StagingBelt`, https://docs.rs/wgpu/latest/wgpu/util/struct.StagingBelt.html) or `queue.write_buffer` (wgpu pools its staging internally; measure both in R-012 and keep the cheaper). Bind groups over the rings are created once per slot at init.
- **G-3. Capacities are fixed from `MemBudgets`:** transforms 4,096 × 48 B (192 KiB per frame slot); debug lines 16,384 lines × 2 verts × 16 B (512 KiB); skin palettes 8 × 128 × 64 B (64 KiB; D34, was 8 × 64 × 64 B = 32 KiB); uniforms 16 KiB. Overflow clamps and counts (`OverflowDrops`); it never reallocates mid-frame. Growth happens between frames with a logged warning (tests: failure).
- **G-4. Draw items are sorted and merged:** sort key = (pass, pipeline, material, mesh), runs of equal (mesh, material) become one instanced draw (`first_instance` indexes the transform ring). Without this 2,000 boxes is ~2,000 draw calls ≈ several ms of wgpu CPU; with it, ~10–20. Gate: draw calls ≤ the table in §2.5.
- **G-5. Render targets are allocated at init/resize only.** At 1440p: MSAA colour 59 MiB + MSAA depth 59 MiB + resolve 15 MiB + shadow 16 MiB ≈ 150 MiB (unified memory counts in RSS). At 4K the MSAA targets are ~2.3× larger: make MSAA a config switch (`EngineConfig.msaa`), budget accordingly.
- **G-6. Meshes:** one shared vertex buffer and one index buffer per vertex format with sub-allocation by (offset, count); a mesh handle resolves to a range. No buffer per mesh once total mesh count > 64 (R-012 may start with one buffer per mesh; R-082 moves to shared buffers).
- **G-7. Readback is asynchronous.** GPU timestamp resolve uses a 3-slot readback ring (`map_async` on a previous frame's slot); never block the frame on GPU data.

### 3.5 Process memory budget (range, 1440p, M1)

| Component | Cap |
|---|---|
| Process baseline (binary, wgpu/Metal driver and caches) | 120 MiB (verify) |
| Render targets | 150 MiB |
| Textures | 48 MiB |
| GPU meshes | 16 MiB |
| CPU asset cache | 32 MiB |
| Decoded audio | 24 MiB |
| ECS + physics (4,096 colliders, BVH) | 16 MiB |
| Arenas (4 MiB + 256 KiB) + GPU rings | 8 MiB |
| Replay/trace buffers (10 min at 120 Hz) | 8 MiB |
| egui + diagnostics rings | 16 MiB |
| Game UI (D36): CPU ≤ 256 KiB; GPU atlas 4 MiB + instance ring 3 × 128 KiB | 6 MiB |
| **Sum of caps** | **438 MiB** (444 MiB with game UI, D36; still under the 512 MiB RSS target) |
| **RSS target** | **≤ 512 MiB**; growth after warm-up ≤ 1 MiB per 10 min (leak gate) |

**R-041 level memory (main `6c3ac9d`, PR #38):** `LevelHandle` owns the level root, its colliders, and its stair meshes. The per-level `GreyboxCache` owns the shared unit meshes, the materials, and the retained `LevelPlan`. A reload parses, validates, and uploads the new stair meshes and materials while the old level still exists, so peak memory includes the old level plus the new plan and new GPU resources; only then are the old entities, colliders, and stair meshes removed. The renderer retains 0 CPU mesh bytes after upload.

The reload test runs in a child process because RSS is process-wide. Five trials each compare a warmed reload with the next reload of 2,000 boxes. Every trial asserts that the live `Ours` allocation count is unchanged; the quietest trial must grow RSS by at most two pages (16 KiB pages on Apple Silicon, 4 KiB elsewhere).

## 4. Data layout and cache

Apple M-series CPU cache lines are 128 bytes (`sysctl hw.cachelinesize`; x86 is 64). Lay out for 128; never assume 64. P-core L1D is 128 KB on M1 (verify), so a 600-instance hot set (< 100 KB) fits L1.

### 4.1 Component and type sizes (asserted, M10)

| Type | Size | Notes |
|---|---|---|
| `Entity` (hecs) | 8 B | |
| `Handle<T>` | 8 B | index u32, gen u32 |
| `Transform` {rot: Quat, pos: Vec3, scale: Vec3} | 48 B | align 16 (Quat); rot first so padding is 8 B at the tail. Non-uniform scale is needed for unit-mesh boxes |
| `PrevTransform` | 48 B | sim entities only; level (`Static`) entities have none |
| `GlobalTransform` (Affine3A) | 64 B | glam `Affine3A` is 64 B (3 × `Vec3A` matrix + translation), asserted in R-012; 0.26 fixes 48 B |
| `MeshRenderer` | 20 B | two handles + flag, packed |
| `Visible` | 1 B | |
| `DrawItem` | ≤ 72 B | model 48 (`ModelRows`) + handles 16 + flags/palette base 8; no stored sort key (D41, R-012 asserts 72 B) |
| GPU per-instance transform | 48 B | three vec4 rows, not mat4 |
| `InputFrame` | 40 B | Copy; 4.7 KiB/s recorded |
| `MovementEvent` | ≤ 48 B | Copy |
| `Character` | ≤ 512 B | one entity; no SoA gain, just don't bloat |
| `LocomotionPose` | ≤ 224 B | Copy (0.4: dash, wall normal, heading rate, predicted airtime) |
| `Mode` (default ParkourSet) | ≤ 112 B | Copy enum; largest variant Traversal |
| `Controller<ParkourSet>` / `CharCore` | ≤ 512 B / ≤ 288 B | one entity; runtime + local state |
| `Rule` (momentum) / `Momentum` | ≤ 24 B / ≤ 12 B | table is `ArrayVec<Rule, 64>` ≤ 1.6 KiB |
| `FeelState` / `AnimOut` | ≤ 80 B / ≤ 160 B | Copy, stack |
| `Dust` / `TrailPoint` | 40 B / 20 B | pools: 7.5 KiB, 2 KiB |
| `Contact` / `SlideHit` / `RayHit` | ≤ 32 B / 32 B / 40 B | `SlideHit` asserted 32 B in R-042, 0 padding |
| `DebugLine` | 32 B (a: Vec3, b: Vec3, color: u32 + pad) | GPU vertex 16 B |
| `FrameData` / `Combatant` / `CombatClock` | ≤ 160 B / ≤ 64 B / ≤ 16 B | D37, R-162; `FrameData` ≤ 160 B since D39 (was ≤ 128 B: sector shape, projectile, deflect_posture) |
| `CombatEvent` / `Hitstop` / `TargetLock` / `Brain` | ≤ 48 B / 2 B / ≤ 24 B / ≤ 64 B | D37 |
| `UiInstance` | 32 B | Pod, D36 |
| `level::Solid` | 192 B | R-041, align 16; measured, not asserted; 2,000 solids = 384,000 B |
| `level::LevelPlan` / `GreyboxCache` / `LevelHandle` | 152 B / 224 B / 104 B | R-041, measured; other level types are listed in `modules/level.md` |
| `assets::LevelWatch` | 72 B; 112 B with `dev` | R-041, measured |
| `character::Body` / `MoveResult` | 12 B / 284 B | R-042; `Body` is Copy; `MoveResult` is asserted 284 B, Clone not Copy, with 8 inline hits |

### 4.2 Rules

- **L1. Hot/cold split.** Components iterated every frame carry only what that loop reads. Names, paths, debug info, glTF node names and CPU mesh data are cold: separate component, separate struct or interned id. If a struct has a field no hot fn touches, move it out.
- **L2. SoA where it pays.** Anything iterated over > ~1,000 elements per frame (render instances, static colliders, debug lines, skin joints) is stored column-wise (ECS columns, `Vec<Mat4>` palettes, parallel arrays). Single-instance state (the character) stays an ordinary struct: layout there is about readability.
- **L3. Query shape.** Iterate with `query_mut`/`query` over exactly the components needed; never `world.get::<T>(entity)` per element inside a loop (a lookup per entity). Repeated queries use `hecs::PreparedQuery` (https://docs.rs/hecs/latest/hecs/struct.PreparedQuery.html), stored in the owning system's state. Order: iterate archetypes (the ECS does) and do not sort entities by id for determinism; gameplay-visible order comes from explicit indices.
- **L4. Static vs dynamic.** `Static` marker entities (level) have no `PrevTransform` and are skipped by `store_prev` and `propagate_transforms`; their `GlobalTransform` is written at spawn. Dynamic entities (character, camera, props later) are few. The 2,000-box stress field must cost ~0 CPU per frame outside extract.
- **L5. Small indices.** u32 indices and handles, u16 joint indices (u8 on GPU), f32 everywhere in sim. `Option<Handle<T>>` is 12 B: use a sentinel (`Handle::NONE`) in hot arrays.
- **L6. Enums:** hot enums are fieldless or carry ≤ 3 words; box nothing. `Mode`, `Curve`, `MovementEvent` are Copy and size-asserted.
- **L7. Alignment and padding:** order fields large → small; use `#[repr(C)]` only for GPU-visible structs; GPU structs get a layout test against the WGSL struct size.
- **L8. Iteration of buffers is linear:** ring buffers and Vecs, not linked lists, not per-element Boxes.

## 5. Ownership and copies

- **O1. Borrow over clone.** Hot fns take `&T`/`&mut T`. `.clone()` of anything that owns heap data (`Vec`, `String`, `Tunables`, `LevelDesc`, `MeshData`) in a tick or frame is a review blocker. Copy types are fine to pass by value up to 64 B (math types, `InputFrame`, handles, events).
- **O2. Math types are Copy** (glam `Vec3`/`Quat`/`Affine3A`). Do not pass them by reference "to save a copy": a 12–64 B copy is cheaper than the indirection.
- **O3. No large data crosses systems by value.** Systems exchange *views* (`&RenderFrame`, `&[MovementEvent]`, `&LocomotionPose`) or handles. Producers own the buffer and reuse it (`extract(.., out: &mut RenderFrame)`).
- **O4. One owner per piece of state** (already in each module's invariants). Presentation reads sim output; it never writes it.
- **O5. Narrow borrows.** Hot systems take the fields they use (`&mut Character, &Tunables, &mut Queries`), not `&mut Ctx`. This also keeps the door open for parallel systems (§6). `&mut Ctx` is for glue (`tick_all`).
- **O6. Deferred structural changes** use `CommandBuffer` (M8); deferred asset/GPU drops use end-of-frame flush (A5).
- **O7. Returning data:** return handles, small Copy structs or write into a caller-provided buffer (`out: &mut ContactBuf`). Do not return `Vec` from a hot fn.

## 6. Concurrency

Single-threaded first: sim, camera, animation, extract and encode run on the main thread in a fixed order (app.md). Threads that exist in the milestone: main (winit, sim, render), audio (kira), file watcher (notify, dev only). No locks on the hot path.

Path to parallel (not built now, nothing blocks it):
1. **J1 presentation jobs:** animation sampling, extract, and encode of independent passes (shadow vs opaque) are read-only over sim output, so they can run as scoped jobs. Each worker gets its own arena and `QueryScratch`. Presentation does not feed sim (S10), so job order may vary.
2. **J2 many characters:** sim jobs over character chunks, only with a fixed partition (by entity index), per-entity RNG seeded from (tick, entity), results merged in index order.
3. **J3 async load/decode** on a worker, handed over through a channel; the main thread only swaps handles.

Preconditions we keep now: no global mutable state; thread-locals only for the allocation counters; `PhysicsWorld` is read-only during a tick (queries via a scratch-owning `Queries`, one per worker later); hot systems take narrow borrows (O5); `Queries` and arenas are per-thread objects by construction.

**Must stay deterministic** (same binary + platform + inputs ⇒ same bits, D0): input latch, parkour, motor, physics queries, sensors, timers, event order, replay hash. Rules: no unordered float reductions (no parallel sum), no atomics-as-accumulators, no iteration over hash maps, no wall-clock reads, no thread-count-dependent partitioning, fixed query order. **May vary:** animation, audio, camera smoothing, extract, encode, UI.

## 7. Measurement and enforcement

### 7.1 Counting allocator and zero-alloc harness (R-006)
- `diag::CountingAlloc` wraps `System` and counts allocs, deallocs, reallocs and bytes per thread in `const` thread-locals (no lazy init, no destructor, so the allocator never allocates). Always compiled; it does nothing until a binary installs it. The `alloc-count` feature gates which binaries install it (the test game under `--features alloc-count`, the zero-alloc test binary always), and release builds leave it uninstalled.
- Each binary installs it: `#[global_allocator] static A: rinne::diag::CountingAlloc = rinne::diag::CountingAlloc;` (a global allocator is per binary: the test game, the zero-alloc test binary, benches).
- `AllocTag` (Ours, Wgpu, Ui, Audio) is set with `alloc_scope(tag, || ..)` around calls into foreign code; counts are attributed to the innermost tag. Overlay and CI report each tag separately.
- `NoAllocGuard::new(label)` arms the current thread; any alloc, dealloc, or realloc while armed increments a violation counter and, with `RINNE_ALLOC_TRAP=1`, writes `rinne: alloc while NoAllocGuard armed` to stderr and aborts at the allocation site. `Drop` asserts the counter is 0. `AllocStats.bytes` is requested size, not bytes still live.
- `tooling::testing::assert_zero_alloc_ticks(sim, script, warmup_ticks = 240, measured_ticks)` runs the headless `Sim`, arms the guard for the measured part only, then runs the **capacity-freeze check**: snapshot every `Scratch`/`Vec` capacity registered with `Freeze` after warm-up and require equality at the end (catches growth that a count misses).
- Every scenario test (R-075) and the 10-minute random-input bot (S8) run under the harness. Gate: 0 allocations per tick.
- Frame-side: a headless frame harness (no GPU) covers camera, propagate, animation, extract, debug draw, audio mapping; the GPU encode part is measured locally on Metal and reported with the `Wgpu` tag.
- R-041: an unchanged `LevelWatch::poll_reload` allocates 0. The test game's allocation smoke (`games/test-a16277/src/budget.rs`) takes four samples after warm-up and logs the minimum for `Ours`, `Ui`, and `Audio` as `frame_allocs_*`, and the number of nonzero samples as `frame_spikes_*`. Each minimum must be 0. macOS allows one nonzero sample per tag, because AppKit `resetCursorRects` can allocate; other targets allow none.
- R-042: `move_and_slide` keeps planes, ignored and skipped colliders, contacts, and hits on the stack. `move_and_slide_allocates_nothing` asserts 0 allocations, reallocations, and deallocations for 8 wall and crease iterations after 4 warm-up iterations.
- R-043 (main `ac29654`, PR #40): `probe_and_snap_allocate_nothing` uses that same warmup. The measured calls are a floor probe, a snap from 0.20 m, a beam probe, a missed snap from 0.50 m, a 46° ramp probe, a stair-lip probe, a 60° ramp probe and snap, and a probe under a ceiling. `overhead_and_steep_faces_allocate_nothing` adds a ceiling whose top sits between `radius` and `height`, ceilings at 3, 7, 8, 8.45, and 9 m, six slabs, 60°, 85°, and 89° ramps, and a tilted slab whose low corner is under the floor. Each allocates 0. A downward ray finds the surface. The capsule lift follows that normal, with `cos` at least 0.05, so a steeper face does not start in intersection and a flat floor starts one skin width up. A hit with `normal.y` at most 0, or a point more than `radius` above the feet, is set aside, up to 8 colliders. A cuboid restarts the ray under that face by its vertical span. A sheet or a hull restarts under the hit, or under the far side of that solid along the vertical. `a_tilted_sheet_and_hull_allocate_nothing` covers a 60° sheet and a 60° hull whose low corner is under the floor, and each allocates 0. A shape hit with `normal.y` at most 1e-4 is dropped. A flatter contact more than `radius` above the feet, on the same collider, keeps the ray face.
- R-045: capsule `contacts` query the core segment with GJK and do not run EPA. `capsule_contacts_allocate_nothing` records 0 for a capsule sunk 0.05 m in the floor and 0.30 m into a cuboid, a hull, and a trimesh. `recover_tick_allocates_nothing` records 0 on the recover tick, including depenetrate, Reset, and `kill_y`.
- R-044: `step_up_allocates_nothing` warms up 4 times and measures 8 calls. Each call climbs a 0.35 m box, refuses a 0.40 m stair, refuses a ceiling at 2.15 m, climbs under a ceiling at 2.17 m, refuses an overhang at 2.05 m, steps a 0.60 m slot and a 0.72 m slot, refuses a trimesh ceiling at 2.15 m, climbs under a trimesh ceiling at 2.17 m, and climbs under a 20° ceiling centered at y=2.3. Each records 0 allocations. `stair_flights_allocate_nothing` records 0 allocations on solid flights of 0.15 m by 0.30 m, 0.35 m by 0.25 m, and 0.18 m by 0.30 m at 120 Hz, and on a 0.15 m by 0.25 m flight, solid and with separate treads, at 120 Hz. A slot whose walls start at z=0.5 records 0. Half-widths 0.30 m and 0.34 m stop on the wall. A half-width of 0.36 m steps. An overhang with its front at z=1.2 and its underside at 2.05 m steps and records 0. The stair-flight walk snaps whenever vertical speed is at most 1e-3 and the probe is grounded. `snap_to_ground` takes the wish as travel. A lip in front of that travel keeps the first hit. A lip behind it adopts the lower surface. A flat contact with normal y above 0.99, more than one skin off the feet, stops one skin above the contact. A point under the feet, or within one skin horizontally, keeps the full drop. `step_up_allocates_nothing` starts at y=0 and records 0, including the ceilings at 2.15 m and 2.17 m. A 60 Hz walk and a 120 Hz walk at 1 m/s climb a flight of rise 0.25 m and run 0.30 m, solid and with separate treads, under that snap. A separate flight of rise 0.35 m and run 0.25 m climbs at 60 Hz and 1 m/s. At 1 m/s the feet stay within a skin of the flight top on a 120 Hz rise of 0.15 m with runs of 0.20 m and 0.25 m, on a rise of 0.18 m with a run of 0.25 m at 60 Hz and 120 Hz, and on a rise of 0.25 m with runs of 0.25 m and 0.30 m at 60 Hz and 120 Hz, solid and with separate treads. A solid 0.15 m by 0.30 m flight at 60 Hz and 1 m/s records 0. The up sweep reaches one skin past the step. The down sweep starts one skin above the rise. A start within 1e-4 of a surface sends Parry through EPA, and that allocates.
- Heap investigations (who allocates, how much) use dhat (https://github.com/nnethercote/dhat-rs) behind a `dhat-heap` feature; the idea of trapping on allocation follows assert_no_alloc (https://github.com/Windfisch/rust-assert-no-alloc), but we need per-thread counts and tags, so we write ~150 lines instead of adding the crate.

### 7.2 Benchmarks (criterion, R-007)
Criterion (https://github.com/bheisler/criterion.rs) in `crates/rinne/benches/` (dev-dependency, `harness = false`; no extra crate). Benches use the range level and recorded replays, not empty worlds.

| Bench | Scenario | Target (M1, release, median) |
|---|---|---|
| `move_and_slide` | open floor, wall slide, crease, stairs | ≤ 20 µs; ≤ 6 queries |
| `probe_ground` | flat, slope, edge | ≤ 8 µs |
| `parkour_tick` | walk, sprint, vault detect, wall run, ledge | ≤ 50 µs; vault detect ≤ 80 µs |
| `queries` | raycast, capsule cast, overlap, contacts on the range | 0.102 / 0.630 / 0.062 / 0.142 µs |
| `extract_600`, `extract_2000` | extract + sort + merge | ≤ 0.20 ms; ≤ 0.35 ms |
| `anim_advance_64` | up to 128 joints (D34; bench name kept), 2 clips, palette | ≤ 0.05 ms |
| `hair_step_40` | 40 hair bones, 5 colliders, 0.10 D34 (R-160) | ≤ 20 µs |
| `events_to_sounds` | 32 events through the bank | ≤ 5 µs |

R-040 measured `queries` on 700 static cuboids (half-extent 0.5, spacing 4 m), one hitting query per iteration, `update_queries` outside the loop. Apple M1 Pro, 10 cores, 32 GiB, bench profile, 100 samples. Five batches stayed within about 1%. The confirmation run, after the `live` flag, was load 6.80 / 13.29 / 15.04: ray 101.661 ns (95% CI 101.378 to 101.812), capsule cast 630.176 ns (627.871 to 633.543), overlap 61.664 ns (61.578 to 61.893), contacts 142.173 ns (141.709 to 143.178). The table uses those medians in µs. The old ceilings were 1 / 5 / 3 / 8 µs. CI does not assert the times. R-171 measured 0 allocations per query on that scene.

R-042 (main `3c35859`, PR #39) measured `move_and_slide` on an Apple M1 Pro, 10 cores, 32 GiB, load 5.35 / 10.32 / 8.41, bench profile, 100 samples, 3 s warmup. The world is built outside the timed loop. The open floor starts at y=1, so the horizontal cast misses. Open floor 78.879 ns (95% CI 78.579 to 79.308), wall 1.8633 µs (1.8621 to 1.8662), crease 4.4447 µs (4.4315 to 4.4522), stairs 5.8990 µs (5.8935 to 5.9057). All four sit under 20 µs. Each interval is under 1% of its median. CV is 2.16%, 1.92%, 1.51%, and 1.78%. The limiter is the shape cast. A miss of the single floor cuboid is cheaper than a hit, so the open floor is faster than the wall. Crease and stairs take several casts. The query ceiling of 6 is a unit test on all four scenes; the zero-allocation unit test covers wall and crease. CI does not assert the times. A cuboid face snap reads that collider's pose on a hit. It adds no query and no allocation. These medians were not remeasured after cuboid face snapping was added. Load during that change was 17.46 / 8.50 / 7.13. The benches in `crates/rinne/benches/perf.rs` use `max_slides = 4` and a capsule of radius 0.35 m, height 1.8 m, and skin 0.02 m. `open_floor` moves 1 m horizontally; `wall` and `crease` move diagonally into one or two walls; `stairs` moves into three separate cuboid steps.

R-043 (main `ac29654`, PR #40) measured `probe_ground` again after a tilted sheet or hull restarts under its face. Apple M1 Pro, 10 cores, 32 GiB, MacBookPro18,1, bench profile, 100 samples, 3 s warmup. One run, after the bench binary was already built. Load before the run was 10.38 / 11.47 / 9.61. Load at the end was 12.67 / 11.84 / 9.80. The world is built outside the timed loop, and the warmup probe asserts a hit. The printed point is the OLS slope. Flat 628.81 ns (95% CI 622.91 to 635.73), slope 1.5330 µs (1.5275 to 1.5398), edge 687.10 ns (684.34 to 690.09). Sample medians are 617.29 ns, 1.5247 µs, and 682.40 ns. CV is 2.63%, 3.22%, and 1.47%. High outliers were 7%, 11%, and 6% of the samples. Slope and edge each had 1% low mild outliers. All three sit under 8 µs. CI does not assert the times. Flat and slope each take one ray, one shape cast, and no contact. Flat is an axis-aligned floor. Slope is one cuboid rotated to 46°, with the feet on that face. There is no CPU profile of the cast. `GroundParams` is 12 B, `GroundInfo` is 60 B, and `GroundSnap` is 72 B, const-asserted in `character/ground.rs`, and not added to §4.1 or `perf/baseline.ron`. This run replaces the earlier published times. It is not a comparison with that run.

R-044 did not add a bench. The existing slide benches pass `Step::NONE`. On a 0.35 m box one call uses 4 shape casts, and the same call with `Step::NONE` uses 1. A 0.40 m box uses 1 either way, because the contact sits above the step height. A 60 Hz walk and a 120 Hz walk climb the 0.35 m stair and stop at 0.40 m. Eight-step flights at 120 Hz climb rise 0.15 m run 0.30 m, rise 0.18 m run 0.30 m, rise 0.25 m run 0.25 m, rise 0.25 m run 0.30 m, rise 0.35 m run 0.25 m, and rise 0.35 m run 0.30 m. The solid 0.15 m by 0.30 m flight also climbs at 60 Hz. The solid flights of 0.15 m by 0.30 m, 0.35 m by 0.25 m, and 0.18 m by 0.30 m, the 0.15 m by 0.25 m flight with solid and separate treads, and the 20° ceiling centered at y=2.3, record 0 allocations. A slot whose walls start at z=0.5, at half-widths 0.30 m, 0.34 m, and 0.36 m, records 0. An overhang with its front at z=1.2 and its underside at 2.05 m records 0. The forward search reaches at least radius plus skin on a short tick. The body of that tick moves forward by at most the wish and rises by the blocking face. The tick is spent. A full snap climbs the flights. A missed raised sweep drops half a radius ahead. A missing witness lands at the height the down cast found. That climbs a rise of 0.25 m and run of 0.30 m at 60 Hz and 120 Hz at 1 m/s, and a separate rise of 0.35 m and run of 0.25 m at 60 Hz and 1 m/s. At 1 m/s the feet stay within a skin of the flight top on a 120 Hz rise of 0.15 m with runs of 0.20 m and 0.25 m, on a rise of 0.18 m with a run of 0.25 m at 60 Hz and 120 Hz, and on a rise of 0.25 m with runs of 0.25 m and 0.30 m at 60 Hz and 120 Hz, solid and with separate treads. `step_up_allocates_nothing` starts at y=0 and records 0. A call whose wish covers the lip still lands on it. On a 0.35 m box a 120 Hz tick at 4 m/s and a 60 Hz tick at 8 m/s each move forward by at most that tick's wish. `Step` is 8 B and `MoveResult` is 288 B. CI does not assert a time for the step.

The other rows above arrive with their modules.

Shipped in R-007 (main `2f4fab4`, PR #9), plus `scope_overhead` with `scope!` in R-008. All of them live in `crates/rinne/benches/perf.rs` (`[[bench]] name = "perf"`). `[profile.bench]` inherits `release` with `debug = 1`. Criterion reports each id as `<group>/<function>`, so the ids are doubled (`arena_alloc/arena_alloc`).

| Bench (shipped) | Measures | Gate |
|---|---|---|
| `arena_alloc` | `FrameArena::begin` plus 1024 `alloc(1u32)` calls in a 256 KiB arena; throughput reported per 1024 allocs | ≤ 10 ns per small alloc (modules/mem.md) |
| `pool_insert_remove` | one `Pool<u32>::insert` + `remove` on a pool of capacity 1, so the same slot is reused: the best case | no absolute target; compared base vs head by `scripts/perf.sh` |
| `pool_churn_1024` | `remove` + `insert` cycling through 1024 live slots (setup outside the timed loop) | no absolute target; compared base vs head by `scripts/perf.sh` |
| `scope_overhead` | one `scope!` | ≤ 50 ns on aarch64 macOS |

`scripts/perf.sh` as shipped:
- `scripts/perf.sh <base-ref> [--ci]` (run mode): makes a fresh temp dir, checks out `<base-ref>` into a detached git worktree inside it, builds the bench executables of base and head with `cargo bench -p rinne --locked --no-run` into separate target dirs, then runs each benchmark id on base and then on head before the next id (`--bench --save-baseline <side> --exact <id>`, ids from `<exe> --list`). A bench present on only one side still runs. In `--ci`, a failed compare runs once more with head before base for each id, and the job fails only when that second compare fails. One process per id adds process startup. Criterion already warms up and measures each bench on its own, so the sample count stays the same. The worktree and temp dir are removed on exit.
- Both bench builds append `-C llvm-args=-align-all-functions=6` to `RUSTFLAGS`. Every function starts on a 64-byte boundary, so an unchanged loop keeps one offset in the cache line when other code changes size. The script prints the CPU and, for every bench executable, each `Bencher4iter` symbol's entry address modulo 64. That address is the function entry. The flag puts the entry at 0, so the line does not show a loop that moved inside the function. Release builds do not get the flag, so absolute times are for the aligned layout; only the ratio is the gate. `RUSTFLAGS` replaces any rustflags in `.cargo/config.toml`, so R-009 must repeat its flags in the script.
- `scripts/perf.sh --check <base-criterion-dir> <head-criterion-dir> [--ci]` compares two existing criterion dirs without building. Criterion `change/` dirs are ignored. Two dirs with no benches fail with `no benchmarks found`.
- Both modes first print the §7.8 honesty checklist from this file. The thresholds are read from the §7.6 table: tier 3 (+10 %) for local, tier 2 (+30 %, warn at +10 %) for `--ci`. `python3` is required.
- Output per bench: `<id> median <n> ns, 95% CI <lo> ns to <hi> ns (ok|fail), base median <n> ns`. Local mode fails when the head median is > +10 % above base and the 95 % CIs do not overlap. `--ci` fails when the head median is > +30 % above base, and prints `warning: <id> ratio <r> exceeds warn at +10 %` plus a GitHub annotation `::warning::<id> ratio …` when it is above +10 %. A bench present on base but missing on head fails; a bench only on head is printed and passes.
- The critcmp table is printed only when `critcmp` is on `PATH`; CI does not install it.
- `perf-tier2` CI job: pull requests only, `ubuntu-latest`, `timeout-minutes: 20`, full history, runs `scripts/perf.sh <PR base sha> --ci`.
- `perf/baseline.ron` holds `queries` and `sizes` maps, both empty for now, plus `ui_allocs` from R-034, parsed with `#[serde(deny_unknown_fields)]` by `crates/rinne/tests/baseline.rs` and `crates/rinne/tests/sizes.rs`.
- Only the ratio within one session means anything: the same base code measured 1083 ns in one session and 1459 ns in the next on the review box (+35 %). Compare base and head from the same run, never absolute numbers across sessions.

**R-041 level load:** the release test `two_thousand_boxes_load_in_the_release_budget` plans and spawns 2,000 repeated boxes from an already parsed description and asserts a median ≤ 100 ms. PR #38 recorded min 1.459 ms, median 1.467 ms, and max 1.638 ms over five samples after one warm-up; the limiter is entity spawn and `set_parent`, then one `update_queries`.

### 7.3 In-game overlay (R-034)
The Stats panel (ui.md) shows: frame/tick p50 p99 and a 240-sample graph, CPU vs budget (§2.2 rows as bars), GPU pass times, allocs per tick and per frame by tag, arena high-water, ring usage, draw calls, instances, queries per tick, asset bytes (CPU/GPU), RSS, overflow drops. A row turns red when over budget.

### 7.4 Profiling scopes (R-008, R-033)
`scope!("name")` records into a fixed `SpanRing` (name `&'static str`, start/end ns; ≤ 50 ns on aarch64 macOS) and, with feature `tracy`, a Tracy zone (rust_tracy_client, https://github.com/wolfpld/tracy). Scopes wrap every phase and system in §2.2. `tracing` remains for logs; tracing *spans* are not used in the tick because a subscriber with a formatting layer allocates per span. puffin (https://github.com/EmbarkStudios/puffin) was rejected in D17.

### 7.5 GPU timing (R-085)
Per-pass timestamp queries (`RenderPassDescriptor.timestamp_writes`, wgpu `QuerySet` https://docs.rs/wgpu/latest/wgpu/struct.QuerySet.html), resolved into the readback ring (G-7), feature-gated by `wgpu::Features::TIMESTAMP_QUERY`; without support the overlay shows "n/a" and the GPU budget is checked with Xcode captures. Verify support on M1 in R-085.

### 7.6 CI and regression checks

| Tier | Where | What | Fails when |
|---|---|---|---|
| 1 (gate) | hosted macOS + Linux CI, every PR | zero allocs per tick across scenarios; size asserts; capacity freeze; arena high-water ≤ 50 %; query count per scenario vs `perf/baseline.ron`; draw-call and instance counts on the stress level (headless extract); a grep that fails on `Box<dyn` in the `character`, `parkour`, `physics` and `render` hot files | any alloc, any size change not in §4.1, > +10 % queries vs baseline (update the baseline in the PR with a reason) |
| 2 (soft gate) | hosted CI, same job: build base and head, run both, `critcmp` | criterion medians | > +30 % on any bench (hosted runners are noisy); warn at +10 % |
| 3 (milestone gate) | local M-series via `scripts/perf.sh`, before merging controller/render/physics changes and at R-102 | benches, 60 s frame-time run, GPU pass timings, RSS | > +10 % median with non-overlapping 95 % CIs; any §2.2/§2.3 row over budget; p99 over cap; RSS growth > 1 MiB / 10 min. Results saved to `perf/results/<date>-<sha>.md` |

Hosted runners give no stable timings across days, so only same-job A/B is trusted there. Absolute numbers come from tier 3 only.

### 7.7 Build profiles
~~~toml
# Cargo.toml (workspace root)
[profile.dev]
opt-level = 1                 # playable debug builds
[profile.dev.package."*"]
opt-level = 3                 # glam, rapier, wgpu, egui stay fast in dev

[profile.release]
opt-level = 3
lto = "fat"
codegen-units = 1
panic = "abort"               # no unwinding tables, smaller and faster; a panic is a crash report, never control flow
debug = "line-tables-only"    # symbols for Instruments/Tracy without bloating codegen
strip = "none"

[profile.bench]
inherits = "release"          # same codegen as shipped; debug = 1 for symbols
debug = 1

[profile.profiling]
inherits = "release"
debug = true                  # full DWARF for Instruments / samply
~~~
~~~toml
# .cargo/config.toml
[target.aarch64-apple-darwin]
rustflags = ["-C", "target-cpu=apple-m1"]   # baseline for all Apple Silicon; no -native in shared builds
~~~
Notes: tests and benches that need unwinding (`catch_unwind` in the harness) run with the test profile (panic = unwind), which cargo does regardless of the release setting. glam uses NEON on aarch64 by default; Rust does not contract multiply-add, so results stay bit-stable (D0). Verify `lto = "fat"` vs `"thin"` build time/benefit once in R-009.

### 7.8 Benchmark honesty checklist
1. Release-equivalent profile (§7.7); never debug numbers.
2. Warm-up ≥ 3 s per bench (criterion default) and ≥ 60 s thermal warm-up for frame-time runs.
3. ≥ 100 samples; report **median and 95 % CI**, plus CV; rerun if CV > 3 %.
4. Same machine, same power state (plugged in, same power mode), other apps closed; no mixing numbers from different days.
5. A/B means interleaved or back-to-back runs of base and head binaries in one session.
6. `black_box` on inputs and outputs; real data (range level, Z11 replay), not an empty world.
7. State cold or warm cache. Do not average different scenarios.
8. macOS cannot pin cores: check in Instruments that the bench thread stays on P-cores, and run ≥ 5 batches.
9. A speedup claim names the number it moved, with before/after medians and the bench name. "Faster" without a number is not accepted.
10. For allocation claims, show the counter (allocs per tick), not a timing.

## 8. Review checklist (every PR answers; "n/a" is an answer)

1. Does this add or change anything in the tick or per-frame path? Which phase row (§2.2) does it belong to?
2. Allocations: where does each Vec/arena/pool come from, how is it pre-sized, which test shows 0 per tick?
3. Layout: what is the size of each new hot type, is it in §4.1 with an assert, what is hot vs cold?
4. Dispatch: any `Box<dyn>`, `Rc`/`Arc`, hash map or string in a hot path? If yes, why is it not an enum, a handle or an index?
5. Copies: any clone of an owning type, or a Vec returned from a hot fn?
6. Budget: new cost in ms (bench or scope) and which row it takes from; any row over its budget?
7. GPU: any per-frame buffer/texture/bind-group creation; ring capacity; draw calls and instances after merge?
8. Determinism: does it touch sim ordering, floats reduced across threads, hash iteration, or time?
9. Evidence: the benchmark checklist items that apply (§7.8); the before/after numbers.
10. Naming: `cargo test --test names -p rinne` passes; no tracked file or path carries the old codename, the reference game name or a local absolute workspace path (guard adopted in PR #6). Docs copied from the design pack count.

## 9. What other engines do and what we borrow

| Engine | What they do (source) | Borrow on purpose | Don't borrow |
|---|---|---|---|
| Bevy https://bevy.org/ | ECS stores components in tables or sparse sets per component (https://docs.rs/bevy_ecs/latest/bevy_ecs/component/enum.StorageType.html); deferred changes via Commands (https://github.com/bevyengine/bevy/blob/main/crates/bevy_ecs/README.md); built-in tracing spans with a Tracy workflow, Chrome traces and Xcode Metal debugger notes (https://github.com/bevyengine/bevy/blob/main/docs/profiling.md) | Deferred structural changes (hecs `CommandBuffer`); a span around every system, Tracy as the viewer; a separate extracted render copy | Parallel scheduler and per-system tracing spans in the tick (spans allocate with a formatting subscriber) |
| Godot https://godotengine.org/ | Servers bypass the scene tree for speed and lower memory when nodes become the bottleneck (https://github.com/godotengine/godot-docs/blob/master/tutorials/performance/using_servers.rst); the performance guide sorts rendering work to avoid per-object state changes (https://github.com/godotengine/godot-docs/blob/master/tutorials/performance/index.rst); thread-safety rules per API (https://github.com/godotengine/godot-docs/blob/master/tutorials/performance/thread_safe_apis.rst) | Sort and merge draws by material/mesh (G-4); a thin data boundary between sim and renderer (our `RenderFrame`); state which APIs are thread-safe up front (§6) | Object-per-node scene tree; per-node overhead |
| Fyrox https://fyrox.rs/ | Generational `Pool<T>` with `Handle<T>` for engine objects (https://docs.rs/fyrox-core/latest/fyrox_core/pool/struct.Pool.html), book at https://fyrox-book.github.io/ | `Pool<T>` + `Handle<T>` for assets, voices, GPU maps (M2) | Scene graph in a pool as the world model (we use hecs) |
| macroquad https://github.com/not-fl3/macroquad | Minimal dependencies and fast clean builds; automatic geometry batching (README) | Few dependencies (D21 adds five); batching as the default, not an optimization pass | Global state; GL backend |

Other references used: Mike Acton, "Data-Oriented Design and C++" (https://www.youtube.com/watch?v=rX0ItVEVjHc); The Rust Performance Book (https://nnethercote.github.io/perf-book/); Cargo profiles (https://doc.rust-lang.org/cargo/reference/profiles.html); Fix Your Timestep (https://gafferongames.com/post/fix_your_timestep/).

## 10. Dependencies D21 adds (all small, no transitive surprises)
`bumpalo` (arena; feature `collections`), `arrayvec` (fixed-capacity buffers), `rustc-hash` (FxHashMap for cold maps keyed by handle/path), `criterion` (dev only), `serde_json` (only for `bank.json`, feature `audio`). `smallvec` stays for cold, rarely-spilling lists (`Children`). Nothing else; R-001 adds them to the allowed list in AGENTS.md and .cursor/rules/rinne.mdc.

### 10.1 Crate allowlist (synced with the repo, main `f41e3e1`, D29–D32, D35)
Mirrors the "Dependencies" section of the repo's `AGENTS.md`.

Add a crate only when this list names it. Shared dependencies belong in the workspace `Cargo.toml`. The task that first uses a crate pins its version, runs `cargo tree -e features -i <crate>`, and does not widen the Features cell.

A cell that lists feature names means `default-features = false` and exactly those features. `defaults` means the crate's own defaults and no further features.

| Crate | Gate | Features | Decision |
| --- | --- | --- | --- |
| arrayvec | always | defaults | D21 |
| bumpalo | always | `collections` | D21 |
| bytemuck | always, render only | defaults | render.md `FrameRing::push` |
| criterion | dev-dependency | `cargo_bench_support` | D21 |
| dhat | feature `dhat-heap` | defaults | D21, performance.md section 7.1 |
| egui | always | defaults | D15 |
| egui-wgpu | always | `macos-window-resize-jitter-fix` | D15 |
| gilrs | always | defaults | D4 |
| glam | always | `std` | D7 |
| gltf | always | defaults | D13 |
| hecs | always | defaults | D3 |
| image | always | `png` | D13 |
| kira | feature `audio` | `cpal`, `ogg`, `vorbis` | D18 |
| notify `=9.0.1` | feature `dev` | defaults | D13; enabled by R-041 (PR #38) |
| rapier3d | always | `dim3`, `f32`, `std` | D8 |
| ron | always | defaults | D16 |
| rustc-hash | always | defaults | D21 |
| serde | always | `std`, `derive` | D16 |
| serde_json | feature `audio` | defaults | D21 |
| smallvec | always | defaults | D21, performance.md section 10 |
| tracy-client | feature `tracy` | defaults | D17 |
| tracing | always | defaults | D17 |
| tracing-subscriber | game binary | `std`, `fmt`, `ansi`, `env-filter` | D17 |
| wgpu | always | `std`, `metal`, `dx12`, `vulkan`, `wgsl` | D5 |
| winit | always | defaults | D4 |

Approved by D36 (2026-12-16), not yet in the repo's AGENTS.md: **fontdue** 0.9.5 (game_ui glyph atlas; features `std`, `simd`, no `parallel`). R-172 adds it to the repo allowlist and verifies with `cargo tree -e features -i fontdue`.
- `serde_json` parses `bank.json` only. Human-edited files stay RON.
- `smallvec` is for cold lists that rarely spill. `Children` is the example in the design.
- `tracing` is for logs. Tick and frame code does not open tracing spans. The engine crate does not depend on `tracing-subscriber`. The game binary installs that subscriber before `run`.
- `image` itself enables `png` only. gltf's default import also enables `image/jpeg`. Authored assets stay PNG, and the validator warns on other formats. `kira` decodes OGG Vorbis and plays through `cpal`. `criterion` does not enable `plotters` or `rayon`. It pulls `clap`, `serde_json`, `tinytemplate`, `ciborium`, and `criterion-plot`, among others, into the dev tree. Those are dev-only transitive crates, not direct dependencies, and `serde_json` stays allowlisted only for `bank.json`. `glam` is the f32 types in `std`; `all-types` stays off. `rapier3d` does not enable `parallel`. Its `std` feature turns on `thiserror` transitively, which is not a direct dependency. `wgpu` is the native backends for macOS, Linux, and Windows. `gles` stays off because it pulls `glow`. `webgpu` stays off because it pulls wasm. `egui-wgpu` defaults turn `wgpu/default` and `wgpu/webgl` back on, so its defaults are off too. R-011 pins `wgpu` 30, the major `egui-wgpu` 0.38 depends on, so the build has one `wgpu`. Move to 31 when an `egui-wgpu` release depends on it. Do not enable `egui`'s `rayon` feature. `tracy-client` keeps its defaults; they are compiled only with the `tracy` feature.
- `rapier3d` is the collision world and the query pipeline. The milestone does not simulate dynamic bodies. Physics uses rapier3d's re-exported `parry` and `na` modules.
- `bytemuck` is for `Pod` casts when render writes GPU rings. Other modules do not use it.
- The app builds `egui::RawInput` from winit events. `Game::init` and `run` return `RinneError`. `PanelFlags` and `OverlayFlags` are `u32` newtypes.
- `tracy-client` is the crates.io name of the `rust_tracy_client` repository named in D17.
- `ron`'s default features pull `bitflags`, `typeid`, `serde_derive`, and `serde_core` transitively, which are not direct dependencies.
- Do not add a direct dependency on `anyhow`, `assert_no_alloc`, `ash`, `avian`, `bevy_ecs`, `bitflags`, `egui-winit`, `env_logger`, `glow`, `hot-lib-reloader`, `mlua`, `nalgebra`, `parry3d`, `puffin`, `rhai`, `rodio`, `thiserror`, or `ultraviolet`. Do not add an SDL or glfw binding.
- Feature flags `audio`, `dev`, `tracy`, `dhat-heap`, `alloc-count`, and `parkour` are gates on this list. `audio` and `parkour` are on by default (D35). R-002 creates `audio`, `dev`, `tracy`, `alloc-count`, and `parkour`. The task that first needs `dhat-heap` creates it.

## 11. Verify first (risks to the numbers)
1. **Rapier/parry queries may allocate internally** (best-first BVH traversal can use a heap). R-171 measured rapier3d 0.36.1 through `PhysicsWorld` on 700 static cuboids (half-extent 0.5, spacing 4 m) plus 18 sensor capsules. After one warm-up, 10,000 calls each of raycast, capsule `shape_cast`, sphere `shape_cast`, `overlap_any`, `contacts`, and `sensors_at` were 0 allocations, 0 reallocations, and 0 deallocations. The cold first ray and the cold first capsule cast were also 0. The cold ray returned a hit. A review-box spike on 2026-12-16 saw a capsule `cast_shape` allocate about 4 times per call, and moving 18 sensor capsules plus `detect_collisions` allocate 16 times per call (rays and overlaps 0). That spike does not reproduce here. parry's traversal stack is a `SmallVec` of 32 and did not spill, so the query path stays. `set_pose` writes the rigid pose of a cuboid, capsule, or sphere and, once `update_queries` has placed the leaf, calls `BroadPhaseBvh::set_aabb`. `ConvexHull` and `TriMesh` return without writing. The first `set_pose` after that update is 1 allocation and 32 bytes. The update after it is 1 allocation and 16 bytes. Eighteen `set_pose` calls are then 1 allocation, 3 reallocations, and 480 bytes, and the following `update_queries` is 1 allocation, 3 reallocations, and 240 bytes. The next 18 `set_pose` calls are 1 allocation and 16 bytes, and that update is 0. `BroadPhaseBvh::update` optimizes a subtree when `frame_index % 8 == 0` and enough leaves changed. One probe measured that pass at 2 allocations, 8 reallocations, and 95984 bytes, then 0 on the following updates. Debug and release match. The sensor-move test warms up 8 calls and then asserts 0 allocations across 10,000 moves of 18 capsules plus `update_queries`. `ColliderSet::take_removed` still drops its buffer. The first `remove` is 1 allocation and 32 bytes, and a `remove` after that take is 32 bytes again. An update after those removes is 1 allocation and 16 bytes. The 0-alloc query gate holds. The remove buffer stays inside Rapier.
2. **wgpu allocates inside encoders and submit.** Budgeted as the `Wgpu` tag (§3.1), not hidden.
3. **kira allocates when starting a sound** (handles). Counted under `Audio`; the cap is the measured baseline.
4. **Timestamp queries on Apple GPUs** (pass-boundary only vs inside passes): verify features on M1 in R-085.
5. **CPU numbers (µs per query, ms per encode) are estimates** from experience, not measurements. R-040, R-042, R-084 replace them with measured values, edited in this file. R-040 and R-042 have recorded their measurements in §7.2; R-084 remains.
6. **128 B cache line and 128 KB L1D** are as reported for M1; verify with `sysctl`.
