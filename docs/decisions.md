# Decisions log — Rinne

Only decisions Ivan approved. Newest at the bottom. Proposals live in engine.md / open-questions.md until approved.

2026-12-14: Ivan approved the recommended option for every decision D0–D20 ("lets go with yours"). D21 was added the same day ("lets add"). D22 and D23 were added the same day for the reference feel pass: D22 delegated by Ivan to Core, D23 scope asked by Ivan with specifics delegated to Core. D24–D27 were added the same day: Ivan approved Core's recommendations for Q12–Q15 ("lets go with yours proposals").

2026-12-15: D28 was added: Ivan approved the raised hero character budget and two renderer features ("Yes: 40k tris, normal map and alpha-cutout hair cards", answered in the Models chat and confirmed to Core). The same day Ivan approved closing the allowlist gaps: `RinneError` at startup, `bytemuck` for render only, `u32` flag newtypes, hand-built egui input, and rapier3d's re-exported `parry` and `na`. He then approved the features column, moving `tracing-subscriber` to the game binary, and gating `RinneError::Bank` on feature `audio`. He then approved turning `egui-wgpu` defaults off, recording that gltf also enables JPEG, and noting that a config-load error prints before the log subscriber exists. He then approved pinning wgpu 30 in R-011 until egui-wgpu supports 31, and correcting the non-PNG validator note to a warning.

2026-12-15: D33 was added: Ivan asked to raise the hero triangle budget past the 40k cap in D28 for quality, with optimisation later (in the Models chat). The same day Ivan picked hair physics option A, bone-chain spring bones, with GPU strand hair deferred as a later engine feature (D34).

2026-12-15: D35 was added: Ivan approved the default features `audio` and `parkour`, and the D1 layer rule as layer ranks plus a headless set, by merging PR #4 (R-002).

Format:

```
## YYYY-MM-DD — <id> <title>
- Decision: <option picked>
- Options considered: <A, B, C>
- Why: <one or two lines>
- Affects: <files/modules/tasks>
- Approved by: Ivan
```

## 2026-12-14 — D0 Conventions
- Decision: Meters, seconds, radians internally; Y-up, right-handed, -Z forward; f32 sim; determinism on same binary + platform; one tick = one fixed step
- Options considered: No options table in engine.md (convention). Alternatives not taken: Z-up or left-handed axes (Unreal/Source style), f64 simulation
- Why: glTF/glam convention, and a fixed step keeps sim independent of frame rate
- Affects: all modules
- Approved by: Ivan ("go with yours")
- Spec: [engine.md §0 Conventions (D0)](engine.md#0-conventions-d0)

## 2026-12-14 — D1 Crate layout
- Decision: A: one crate rinne, one module per subsystem, feature flags (audio, dev, tracy), layered L0–L4
- Options considered: A (chosen) one crate with modules + features; B crate per subsystem + facade; C two crates, rinne_sim + rinne
- Why: Least ceremony; compile time is dominated by wgpu/rapier, and layers can be split into crates later
- Affects: modules/*, R-002
- Approved by: Ivan ("go with yours")
- Spec: [engine.md §D1](engine.md#d1-crate-layout)

## 2026-12-14 — D2 Core loop and timestep
- Decision: A: fixed sim tick at 120 Hz (configurable), variable render rate, interpolation
- Options considered: A (chosen) fixed sim tick, variable render, interpolate; B variable dt; C lockstep render = tick
- Why: Deterministic and replayable; 120 Hz lowers input latency and matches ProMotion
- Affects: modules/time.md, R-020
- Approved by: Ivan ("go with yours")
- Spec: [engine.md §D2](engine.md#d2-core-loop-and-timestep)

## 2026-12-14 — D3 World model
- Decision: A: hecs + our Resources + plain-fn systems in explicit order
- Options considered: A (chosen) hecs + Resources + plain-fn systems; B bevy_ecs standalone; C no ECS, typed structs
- Why: Small archetype ECS without a scheduler; generic hierarchy ready for glTF scenes
- Affects: modules/world.md, R-021
- Approved by: Ivan ("go with yours")
- Spec: [engine.md §D3](engine.md#d3-world-model)

## 2026-12-14 — D4 Platform / windowing
- Decision: A: winit + gilrs
- Options considered: A (chosen) winit + gilrs; B SDL3 bindings; C glfw
- Why: De-facto Rust standard and wgpu surface target, pure Rust
- Affects: modules/platform.md, R-010
- Approved by: Ivan ("go with yours")
- Spec: [engine.md §D4](engine.md#d4-platform--windowing)

## 2026-12-14 — D5 Rendering backend
- Decision: A: wgpu with WGSL
- Options considered: A (chosen) wgpu with WGSL; B ash (raw Vulkan) + MoltenVK; C glow / miniquad (GL)
- Why: Metal on macOS, Vulkan/DX12 elsewhere, safe Rust
- Affects: modules/render.md, R-011
- Approved by: Ivan ("go with yours")
- Spec: [engine.md §D5](engine.md#d5-rendering-backend)

## 2026-12-14 — D6 Render architecture and look
- Decision: A now: fixed forward passes (one shadow map, opaque, debug lines, egui), Lambert + hemisphere + world grid; B (PBR-lite) after the milestone
- Options considered: A (chosen, now) fixed forward passes with Lambert + grid; B PBR-lite (later as a material upgrade); C render graph / deferred
- Why: Readable grey range with a measurable 1 m grid, small shader surface
- Affects: modules/render.md, R-013, R-014, R-080
- Approved by: Ivan ("go with yours")
- Spec: [engine.md §D6](engine.md#d6-render-architecture-and-look)

## 2026-12-14 — D7 Math
- Decision: glam, converted at the physics boundary only
- Options considered: glam (chosen); nalgebra (heavier generics, Rapier's native type); ultraviolet (SIMD-wide, niche)
- Why: Light, game-oriented, glTF convention
- Affects: modules/physics.md
- Approved by: Ivan ("go with yours")
- Spec: [engine.md §D7](engine.md#d7-math)

## 2026-12-14 — D8 Physics / collision
- Decision: A: rapier3d as collision world + query pipeline only; no dynamic bodies in the milestone
- Options considered: A (chosen) rapier3d for queries only; B parry3d only; C Avian (Bevy-coupled); D custom AABB/capsule
- Why: BVH, casts, overlaps and contacts for free; dynamic props can join the same world later
- Affects: modules/physics.md, R-040
- Approved by: Ivan ("go with yours")
- Spec: [engine.md §D8](engine.md#d8-physics--collision)

## 2026-12-14 — D9 Character controller approach
- Decision: B: custom kinematic collide-and-slide on Rapier queries + explicit state machine, with a TraversalCurve seam for later root motion
- Options considered: A Rapier KinematicCharacterController + state machine; B (chosen) custom collide-and-slide + state machine; C dynamic floating body (tnua-style); D animation-driven; E fully custom geometry
- Why: One owner of motion, exact control per move, deterministic and debug-drawable
- Affects: modules/character.md, modules/parkour.md, movement.md, R-042
- Approved by: Ivan ("go with yours")
- Spec: [engine.md §D9](engine.md#d9-character-controller-approach-design-space)

## 2026-12-14 — D10 Movement state model
- Decision: A, two-level: flat enum MoveState with Mode + sub-data, one transition() with a fixed priority list
- Options considered: A (chosen) flat enum with one transition fn; B trait-object states; C tnua-style basis + actions; D behaviour tree
- Why: Explicit, exhaustive match, trivially debug-printable and testable
- Affects: modules/parkour.md, movement.md
- Approved by: Ivan ("go with yours")
- Spec: [engine.md §D10](engine.md#d10-movement-state-model)

## 2026-12-14 — D11 Input
- Decision: B: raw state + action map (buttons/axes, RON bindings), latched InputFrame per tick
- Options considered: A raw key state only; B (chosen) raw state + action map; C full input manager (contexts, chords)
- Why: Rebinding and uniform keyboard/mouse/pad; no lost taps; recorded frames = replay
- Affects: modules/input.md, R-022
- Approved by: Ivan ("go with yours")
- Spec: [engine.md §D11](engine.md#d11-input)

## 2026-12-14 — D12 Camera
- Decision: A + free-fly debug cam: third-person orbit (spring arm) default, first-person toggle
- Options considered: A (chosen) third-person orbit default + first-person toggle; B first-person only; C free fly only
- Why: Third person shows body vs ledge geometry; first person for feel
- Affects: modules/camera.md, R-024
- Approved by: Ivan ("go with yours")
- Spec: [engine.md §D12](engine.md#d12-camera)

## 2026-12-14 — D13 Assets
- Decision: A: synchronous load + typed Handle<T> store + hot reload via notify in dev
- Options considered: A (chosen) synchronous load + typed handles + hot reload; B async decode on workers; C Bevy-style asset server
- Why: Small, handles survive reloads, API leaves room for async later
- Affects: modules/assets.md
- Approved by: Ivan ("go with yours")
- Spec: [engine.md §D13](engine.md#d13-assets)

## 2026-12-14 — D14 Level format and workflow
- Decision: A: RON level file of primitives, meshes + colliders generated by the engine, hot reload; glTF props as an entry type later
- Options considered: A (chosen) RON primitives + hot reload; B level built in Rust code; C Blender → glTF with naming conventions
- Why: Edit-save-see in under 1 s; render and collision from the same numbers
- Affects: modules/level.md, game.md, R-041
- Approved by: Ivan ("go with yours")
- Spec: [engine.md §D14](engine.md#d14-level-format-and-workflow)

## 2026-12-14 — D15 Debug UI and tuning
- Decision: A + C: egui via egui-wgpu live sliders over Tunables, plus tuning.ron save/hot reload
- Options considered: A (chosen, with C) egui; B own text/quad overlay; C external tuning only (RON + hot reload)
- Why: Live sliders and file-based tuning with little UI code
- Affects: modules/ui.md, R-031, R-032
- Approved by: Ivan ("go with yours")
- Spec: [engine.md §D15](engine.md#d15-debug-ui-and-tuning)

## 2026-12-14 — D16 Config and serialization
- Decision: RON via serde for everything human-edited; version: u32 per file
- Options considered: RON (chosen); TOML (no enums with data, awkward for levels); JSON (no comments)
- Why: Supports enums with data and comments, unlike TOML/JSON
- Affects: modules/config.md, R-004
- Approved by: Ivan ("go with yours")
- Spec: [engine.md §D16](engine.md#d16-config-and-serialization)

## 2026-12-14 — D17 Logging, profiling, diagnostics
- Decision: A: tracing + tracing-subscriber, optional Tracy behind tracy, in-game frame graph in egui
- Options considered: A (chosen) tracing + tracing-subscriber + optional Tracy; B log + env_logger + puffin; C println + manual timers
- Why: One instrumentation API for logs and profiling
- Affects: modules/diagnostics.md, R-003, R-033
- Approved by: Ivan ("go with yours")
- Spec: [engine.md §D17](engine.md#d17-logging-profiling-diagnostics)

## 2026-12-14 — D18 Audio
- Decision: A: kira, minimal, behind the audio feature; one-shots driven by MovementEvents; spatial optional
- Options considered: A (chosen) kira, minimal; B rodio; C no audio in the milestone
- Why: Game-oriented tracks/tweens/spatial in a small API; movement sounds help judge timing
- Affects: modules/audio.md, R-090, R-091
- Approved by: Ivan ("go with yours")
- Spec: [engine.md §D18](engine.md#d18-audio)

## 2026-12-14 — D19 Animation
- Decision: A: seam only in the milestone (LocomotionPose + MovementEvent), skeletal playback basics in P9
- Options considered: A (chosen) seam only, playback in P9; B full anim graph now; C no seam
- Why: Milestone stays about movement; the character model can drop in later without retrofit
- Affects: modules/animation.md, R-092 to R-095
- Approved by: Ivan ("go with yours")
- Spec: [engine.md §D19](engine.md#d19-animation)

## 2026-12-14 — D20 Gameplay / scripting layer
- Decision: A: Rust only, Game trait + plain-fn systems; data hot-reloads
- Options considered: A (chosen) Rust only; B Lua (mlua) or Rhai; C Rust dylib hot reload
- Why: No VM surface; parkour behaviour is engine code tuned by data
- Affects: modules/gameplay.md
- Approved by: Ivan ("go with yours")
- Spec: [engine.md §D20](engine.md#d20-gameplay--scripting-layer)

## 2026-12-14 — D21 Performance and memory standard
- Decision: B: written standard with numeric budgets, memory rules and enforcement in tests, benches and CI (performance.md); new L0 module mem; crates bumpalo, arrayvec, rustc-hash, criterion (dev), serde_json (audio feature only)
- Options considered: A no written standard, profile when it hurts; B (chosen) standard with budgets + enforcement; C job system / parallel ECS / custom allocator / GPU-driven rendering first
- Why: Ivan wants high performance and very good memory handling in every design; numeric budgets and gates make it checkable, single-threaded first keeps determinism
- Affects: performance.md, modules/* (Performance & memory sections), modules/mem.md, tasks R-005…R-009, R-034, R-085 and perf lines on existing tasks, goals S11–S18
- Approved by: Ivan ("lets add")
- Spec: [engine.md §D21](engine.md#d21-performance-and-memory-standard) · [performance.md](performance.md)

## 2026-12-14 — D22 Customization architecture (core runtime, optional parkour, game profile and moves)
- Decision: C: generic `MoveSet` with static dispatch; `rinne::character` runtime, feature-flagged `rinne::parkour` default moveset, game-side RON profile (overrides only, hot reload) plus custom moves via `moveset!`
- Options considered: A closed Mode enum in the engine, game only edits tuning.ron; B `Vec<Box<dyn Move>>`; C (chosen) generic MoveSet + macro + profile; D data-driven state graph or script VM; E dylib moves
- Why: C is zero-alloc, zero vtable (performance.md M4), typed, hot-reloadable for numbers and allows custom moves without a fork. A cannot add moves, B breaks M4, D cannot express curved-wall follow and costs per tick (and contradicts D20), E is premature (ABI, macOS signing)
- Affects: engine.md D10/D22, modules/character.md, parkour.md, animation.md, camera.md, config.md, tooling.md (Sim<M>), movement.md, tasks R-110…R-114 (P11), R-050 deps
- Approved by: decided by Core, delegated by Ivan (2026-12-14)
- Spec: [engine.md §D22](engine.md#d22-customization-architecture-core-character-runtime--optional-parkour--game-profile-and-custom-moves) · [modules/character.md](modules/character.md)

## 2026-12-14 — D23 Reference feel, air dash, wall-run emphasis, grey-box look
- Decision: B: feel as numbers plus structural features; core scope = air dash, wall-run upgrades (curved, arc, roll), landing roll, momentum rules, camera feel, feel FX, boost pads, lean + hand/foot IK basics, flourish slots, grey-box render look; STRETCH (optional, Ivan picks) = swing bar, vertical pole, zipline, pipe slide as one rail family; swimming and multiplayer abilities out. D6 extended (option A kept)
- Options considered: A retune only; B (chosen) numbers + structural features, interactables stretch; C everything seen in the trailers
- Why: Ivan asked for the reference feel, an air dash (the reference footage has none, ours is our own design), emphasized wall runs, a grey-box world and the best extras; B delivers the feel-defining items without swimming or multiplayer subsystems. We copy feel, not assets or IP
- Affects: feel.md, movement.md, goals.md S19–S26, performance.md (§2.2 rows F9, GPU G6–G8, §4.1), modules/render.md, camera.md, level.md, audio.md, tasks P12–P15 (R-115…R-155), needs.md N-E12…N-E15
- Approved by: Ivan (scope, asked in chat 2026-12-14); numbers and structure by Core, delegated
- Spec: [engine.md §D23](engine.md#d23-reference-feel-air-dash-wall-run-emphasis-grey-box-look-scope) · [feel.md](feel.md)

## 2026-12-14 — D24 STRETCH interactables: swing bar + zipline after R-142 (Q12)
- Decision: Build the core through R-142 first; then the STRETCH rail family for swing bar and zipline: R-150 (framework), R-151 (swing bar), R-153 (zipline), R-155 (accents + Z17) as approved stretch, after R-142. R-152 (vertical pole) and R-154 (pipe slide) stay deferred/optional
- Options considered: A none, milestone stops at feel goals; B (chosen) core first, then swing bar + zipline; C all four kinds; D start stretch in parallel with the core
- Why: swing bar and zipline are the clearest in the footage; one shared rail framework makes each extra kind cheap; pole and pipe slide have less evidence or more camera risk. None of the feel goals depends on them
- Affects: open-questions.md Q12, tasks.md P16 (R-150…R-155), movement.md §5.17, game.md Z17, feel.md §4
- Approved by: Ivan ("go with yours")

## 2026-12-14 — D25 Wall-run camera roll direction (Q13)
- Decision: Camera rolls so the head tilts away from the wall: `roll_sign = +1`; verify side by side with clip 02 0:05–0:08 in R-126 and R-142. A different sign is a one-field data change
- Options considered: A (chosen) head away from the wall (+1); B head toward the wall (−1); C no roll
- Why: matches the usual parkour-camera banking and reads as leaning into the wall; low-res frames did not settle the sign, so verification stays in R-126
- Affects: modules/camera.md, feel.md §2.7, tasks R-126, R-142
- Approved by: Ivan ("go with yours")

## 2026-12-14 — D26 Ghost-run overlay after sign-off; sliding edge grab skipped (Q14)
- Decision: Ghost-run overlay is approved and built only after R-142 sign-off (new task R-144); the sliding edge grab is skipped
- Options considered: A (chosen) ghost after R-142, skip grab; B both; C neither; D ghost before R-142
- Why: replays already exist, so the ghost is one extra translucent draw and must not delay the feel pass; the sliding grab is press-only and was never isolated in a frame
- Affects: feel.md §4, tasks.md R-144, R-142, modules/tooling.md
- Approved by: Ivan ("go with yours")

## 2026-12-14 — D27 Air dash vertical behaviour (Q15)
- Decision: Flat horizontal dash by default (`dash.vertical = Flat`, `dir.y = 0`); camera-pitch dash is a tunable option (`CameraPitch { max_deg }`)
- Options considered: A (chosen) flat default + camera-pitch option; B always follow camera pitch; C flat only, no option
- Why: predictable for gap jumps and safest when chaining into wall runs; the option costs one enum field
- Affects: movement.md §5.15, feel.md §2.5, modules/parkour.md (DashTun), tasks R-120
- Approved by: Ivan ("go with yours")

## 2026-12-15 — D28 Hero character budget and material features
- Decision: LOD0 hard cap 40,000 triangles (target 30–40k; one hero, close third-person camera); joints stayed at 64 or fewer (raised to 128 by D34; fingers fit, e.g. 27 + 30 = 57), ≤ 4 weights per vertex. Textures: base colour + tangent-space MikkTSpace normal map baked from a high-poly sculpt, each ≤ 2048², PNG for milestone 2; tangents exported in the GLB, never generated at runtime (validator error if a normal map is present and TANGENT is missing). Materials ≤ 2: material 1 opaque body; material 2 alpha-cutout, two-sided hair cards, one alpha threshold, alpha-to-coverage under MSAA 4× plus an alpha-tested shadow caster; no blended transparency. Deferred past milestone 2: KHR_mesh_quantization, EXT_meshopt_compression (the importer converts to the engine vertex format, so they only shrink disk size; revisit if load time or package size matters), skinned LOD1/LOD2 and dropping fingers/hair at distance (no skinned LOD system yet); Models keeps the high-poly and decimation sources. GPU skinning stays R-094, milestone 2
- Options considered: A keep 20k, baseColor only, opaque only; B raise to 30k, baseColor only; C (chosen) 40k + normal map + cutout hair cards
- Why: Ivan reviewed the 14.7k heroine as too low quality and raised the bar; it is the only character and the camera stays close. The normal map carries sculpt detail that would otherwise cost triangles; hair cards give the silhouette without solid-hair geometry. Cost fits: GPU +0.16 ms (3.43 → 3.59 of 4.0 ms), hero memory ≈ 44 MiB of the 48 MiB texture cap with mips
- Affects: character-model.md, performance.md §2.3/§3.3, modules/render.md, modules/assets.md, modules/animation.md, tasks R-094, R-096, R-156, R-157, needs.md N-E02, N-E03, N-E08, N-E16. Extends D6 (Lambert + grid + one shadow map) and does not overturn it
- Approved by: Ivan (answered in the Models chat, confirmed to Core)
- Spec: [engine.md §D28](engine.md#d28-hero-character-budget-and-material-features) · [character-model.md](character-model.md)

## 2026-12-15 — D29 Binary memory units and crate allowlist synced with PR #3
- Decision: every memory and size figure in the pack is stated in binary units (MiB/KiB), using the repo's figures where it restated a number (188 KB/s → 187.5 KiB/s, 4.8 KB/s → 4.7 KiB/s, 2.9 MB → 2.7 MiB, ≈ 90 KB → ≈ 88 KiB). Hardware specs stay decimal as in the repo ("16 GB" RAM, "128 KB L1D", and the "< 100 KB" hot set that fits it). The crate allowlist matches the repo's `AGENTS.md` at PR #3 head `ec6bff5` (mirrored in performance.md §10.1): `RinneError` (hand-written, `#[derive(Debug)]`) instead of `anyhow`/`thiserror`; `bytemuck` always, render only; `PanelFlags`/`OverlayFlags` as `u32` newtypes instead of `bitflags`; the app builds `egui::RawInput` from winit events instead of `egui-winit`; physics uses rapier3d's re-exported `parry` and `na`, with no direct `parry3d`/`nalgebra`. Other fixes from the repo's `docs/` are ported: sRGB for base colour and linear for normal maps (performance.md §3.3, A8), "D21 adds five", and the reference-analysis lines that named a press outlet or a social post.
- Options considered: units: A keep decimal MB/KB; B (chosen) binary MiB/KiB as in the repo. Allowlist: A add `anyhow`/`thiserror`, `bitflags`, `egui-winit` and direct `parry3d`/`nalgebra`; B (chosen, as Ivan landed it in the repo) keep those crates off the list and change the signatures
- Why: the pack and the repo's `docs/` must agree; binary units match how memory is allocated and measured; the module sketches must not name crates the allowlist forbids
- Affects: all files with memory figures; performance.md §3.3/§10.1/M11, engine.md D8, modules/app.md, modules/gameplay.md, modules/ui.md, modules/physics.md, tasks.md R-040, refs/feel-reference/feel-analysis.md
- Approved by: Ivan ("allowlist gaps are fixed … As for design pack, could switch that, yea")
- Spec: [performance.md §10.1](performance.md) · repo https://github.com/inshinrei/rinne/pull/3

## 2026-12-15 — D30 Features column, subscriber placement, bank error
- Decision: The allowlist has a Features column. A named set means `default-features = false` and exactly those features. `defaults` means the crate's defaults and no further features. `tracing-subscriber` is a game-binary dependency (`std`, `fmt`, `ansi`, `env-filter`); the engine depends on `tracing` only. `RinneError::Bank` and `From<BankError>` exist only with feature `audio`. `RinneError` implements `Debug`, `Display`, and `std::error::Error`. `PanelFlags` and `OverlayFlags` implement `BitOr`, `contains`, `with`, and `without`.
- Options considered: leave default features to the pinning task; or record the sets now (chosen). Put the subscriber in the engine behind `dev`, or in the game binary (chosen), because release runs need logs. Gate `Bank` with `audio` (chosen), or keep `BankError` when audio is off.
- Why: unmarked defaults pull rayon, extra image codecs, wasm, and a formatting subscriber into the engine. `main` cannot return an error that does not implement `Debug`. A bank error without the audio feature names a type the stub build does not have.
- Affects: AGENTS.md, modules/diagnostics.md, modules/gameplay.md, modules/app.md, modules/ui.md, engine.md D17, tasks.md R-003
- Approved by: Ivan (asked to fix the new findings and F-04 and F-08)

## 2026-12-15 — D31 egui-wgpu features and the image note
- Decision: `egui-wgpu` uses `default-features = false` and `macos-window-resize-jitter-fix`. The pin task matches its wgpu major to the pinned wgpu. `image` stays `png` only; gltf's default import also enables `image/jpeg`, and authored assets stay PNG. `tracy-client` keeps its defaults. A config load error is returned from `main` before the subscriber exists, and the process prints that error.
- Options considered: leave `egui-wgpu` on defaults (rejected: it re-enables `wgpu/default`, `gles`, and `webgpu`); decode glTF images only through the `image` crate (not taken: one extra codec, and the validator warns on other image types); trim `tracy-client` now (not taken: the `tracy` feature is off in normal builds).
- Why: Cargo unifies features, so an `egui-wgpu` default cancels the narrowed wgpu row and pulls `glow` and wasm. The "PNG only" sentence was false while gltf's import feature was on.
- Affects: AGENTS.md, modules/gameplay.md
- Approved by: Ivan (asked to land the new findings and nits)

## 2026-12-15 — D32 wgpu 30 pin and the PNG warning
- Decision: R-011 pins `wgpu` 30, the major `egui-wgpu` 0.38 depends on. R-031 uses that copy. Move to wgpu 31 when an `egui-wgpu` release depends on it. The validator warns on non-PNG images; it does not fail the asset.
- Options considered: pin wgpu 31 and wait for egui (rejected: two wgpu copies until egui catches up); keep the allowlist saying the validator rejects other formats (rejected: character-model.md and R-096 say warning).
- Why: no current `egui-wgpu` release depends on wgpu 31. Cargo would build both. The allowlist overstated the validator.
- Affects: AGENTS.md, tasks.md R-011, R-031
- Approved by: Ivan

## 2026-12-15 — D33 Hero triangle cap lifted for authoring
- Decision: the 40k LOD0 hard cap from D28 is suspended while the hero is authored. Models may go to about 80–120k triangles at LOD0, with about 25–35k of that in hair. The runtime LOD0 budget gets set again in a later optimisation pass with Core, based on what the GPU actually measures. Until then the validator warns above 40k instead of failing. The rest of D28 is unchanged: ≤4 weights, normal map, ≤2 materials, and hair as MASK + double-sided.
- Options considered: keep the 40k hard cap (rejected: Ivan wants the quality first); set a new hard cap now (not taken: there's no measurement yet); lift the cap for authoring and re-budget later (chosen).
- Why: Ivan asked for higher model quality now and optimisation later. Estimated cost at 120k: ≈ 70k verts × 48 B ≈ 3.2 MiB vertex data, plus about 2× vertex work for the main and shadow passes. That's small on M1. The real GPU risk is overdraw from stacked alpha-to-coverage hair cards, so the re-budget has to measure hair overdraw, not just triangles.
- Affects: character-model.md (Triangles row), performance.md §3.3 (re-budget pending), R-096 validator (warn above 40k)
- Approved by: Ivan ("you could raise the bar for triangles ... we'll consult with game engine optimizations later", in the Models chat)

## 2026-12-15 — D34 Hair physics: spring bones, joint cap 128, GPU strands deferred
- Decision: hair uses option A, bone-chain spring hair ("spring bones", like VRM SpringBone). Hair clumps get bone chains in the main skeleton: about 10 chains × 4 bones under `head`, named `hair_<region>_<side>_<seg>`, ≤ 4 weights. Per-chain tunables live in the chain root's glTF node extras `{"rinne_hair": {"stiffness", "damping", "gravity"}}`. Colliders are unskinned empty nodes `col_head` (sphere), `col_neck`, `col_shoulder_L`, `col_shoulder_R`, `col_chest` (capsules), with `{"rinne_collider": {"radius", "half_height"}}` extras. No vertex-colour stiffness mask. The joint cap rises from 64 to 128 (`MAX_JOINTS = 128`); the joint index stays u8; the palette becomes 128 × 64 B = 8 KiB per character; per-vertex skinning cost is unchanged. The simulation runs on the CPU, once per render frame rather than per fixed tick, because it is cosmetic and does not feed gameplay: Verlet with distance constraints and capsule collision, fixed-capacity SoA arrays sized at load, zero allocations per frame, a few µs estimated, counted in the CPU frame budget. Until R-160 lands, hair bones follow the head rigidly (bind pose). GPU strand hair (like Unreal Groom or AMD TressFX) is approved as a later engine feature (R-161), not part of the movement milestone: a separate asset type (guide curves, not glTF cards), so the anime heroine keeps spring-bone card hair and strands are prototyped on their own test asset. Perf gate before strands are used on a shipped character: estimated 1–3 ms of GPU on M1 against about 0.4 ms of headroom in the 4 ms budget, so it must be measured and the budget re-planned. Strands need a strand renderer (thin-line or ribbon drawing, transparency handling, strand shadows) plus a compute simulation.
- Options considered: A (chosen) bone-chain spring bones in the main skeleton; B separate hair skeleton or second skin (rejected: a second palette and a second skinned draw for no gain); C GPU simulation of the card vertices (not taken: roughly 0.1–0.3 ms of GPU and weeks of work for little visible gain at our camera distance); D GPU strand hair (deferred: separate asset and renderer, over budget until measured); E no physics (only the interim stage before R-160).
- Why: anime hair reads as a few big shaped clumps, which per-clump spring bones give directly; the cost is a few µs of CPU and 4 KiB more palette, with no per-vertex cost. Strands are photoreal and fight the style, but are kept as a later feature for other characters.
- Affects: character-model.md §2/§4, modules/hair.md (new), modules/animation.md, modules/render.md, performance.md §2.2/§2.5/§3.4/§8, engine.md D28, tasks.md R-093, R-094, R-096, R-160, R-161, needs.md N-E03, N-E08, N-E16
- Approved by: Ivan ("can we go with A and then do the GPU strand in engine?")
- Spec: [modules/hair.md](modules/hair.md) · [character-model.md §2.1](character-model.md)

## 2026-12-15 — D35 Default features and the enforced D1 layer rule (R-002, PR #4)
- Decision: the engine's default features are `audio` and `parkour` (`default = ["audio", "parkour"]`); `dev`, `tracy` and `alloc-count` stay off by default, and `dhat-heap` is created by the task that first needs it. `parkour` is gated with `#[cfg(feature = "parkour")]`; `audio` keeps its module with a no-op stub when off. The D1 layer rule is enforced by `crates/rinne/tests/layers.rs`: a module may import only the same or a lower layer, and the headless set `world`, `physics`, `character`, `parkour`, `config` (D1 option C's sim set) may not import `render`, `audio` or `platform`. The check reads `use crate::…` and inline `crate::…` paths and skips comments (nested included), string, raw string and char literals. CI builds the engine with no default features and with all features. Accepted gaps: `use super::…` in a top-level module file, `use rinne::…`, and macro-generated paths are not seen. The check is a hand-written lexer; it moves to `syn` (`full`, `visit`) as a dev-dependency if the lexer needs another fix, and layers become crate boundaries only if compile time forces the D1 split.
- Options considered: default features: `audio` + `parkour` (chosen; D22 says parkour is default on, and R-090's silent `--no-default-features` build assumes audio is default); empty defaults (rejected: contradicts D22 and R-090, every game lists both features); a `full` meta-feature with empty defaults (not taken). Layer rule: rank order only (rejected: `character` → `render`, `parkour` → `audio` and `physics` → `render` are same-or-lower and would pass); rank order plus the headless set (chosen). Checker: hand-written lexer (chosen now); `syn` as a dev-dependency (next, if the lexer needs another fix); split into crates (later, when compile time hurts).
- Why: rank order alone does not keep the headless sim free of GPU, window and audio, because `render` and `audio` (L2) sit below `character` and `parkour` (L3) and `platform` (L0) is below everything. The defaults give a game a character moveset and sound with no setup, as D22 and R-090 expect.
- Affects: engine.md D1, performance.md §10.1, tasks.md R-002, R-090, README.md modules table
- Approved by: Ivan (merged PR #4)
- Spec: [engine.md §D1](engine.md#d1-crate-layout) · [tasks.md R-002](tasks.md)


## 2026-12-16 — D36 Game UI layer (HUD, menus, world-space markers)
- Decision: option B. egui stays debug-only (D15 unchanged); a new L4 module `game_ui` draws the game HUD, title, pause, settings and confirm dialog through one instanced quad-and-glyph pipeline (`ui.wgsl`) in pass 4 between `fx_speed` and egui, with a fontdue-baked R8 atlas, an immediate API over fixed-capacity buffers, geometric 4-direction focus with per-direction overrides, a modal scope, `TweenTable<32>` fades and pulses, `UiLayout` (5 % safe area, UI scale 80–120 %, 28 px floor at 1080p) and `project()` world anchors. `hud()` moves out of egui into `game_ui`; the debug readouts stay in an egui F1 panel. Game menus enter scope (ui.md and goals.md updated). Budget: **D21 amendment**, new rows F10 game UI ≤ 0.08 ms CPU and G11 game UI ≤ 0.10 ms GPU come from the slack, not from other rows (CPU plan 2.39 → 2.47 ms of 3.0; GPU plan 3.59 → 3.69 ms of 4.0). Japanese localization, shaping, CJK and RTL are deferred past the milestone (glyphon behind `GlyphSource` later). The reticle and enemy bar target is the static target dummy from R-163 (D37). Scheduled after the R-142 feel sign-off as P19 (R-172–R-175).
- Options considered: A egui for debug and game (rejected: egui allocates on every run, so the zero-allocation frame gate would never apply during play); B (chosen) egui debug only + engine-owned layer, 1 new crate (fontdue), 1 draw call, 0 allocations per frame; C Slint (rejected: GPL/attribution/paid licence, wgpu 30 support marked unstable, allocations out of our control, world markers still need B's pipeline). Card steps without a recommendation: the target (Q2) is settled on the R-163 dummy; ground rings (Q4) and font shipping (Q5) stay **OPEN** (neither game-ui.md nor Design's game docs recommend one).
- Why: the HUD is on in every gameplay frame, so only B keeps S12 true during play; it costs one dependency and one draw call and gives the concept shapes (rings, arcs) without per-frame CPU tessellation.
- Affects: proposals/game-ui.md (APPROVED), modules/ui.md, modules/render.md (pass 4), modules/input.md (`UiInput`), goals.md, performance.md §2.2/§2.3/§3.5/§10.1, engine.md §4, tasks.md P19 (R-172–R-175)
- Approved by: Ivan ("all recommended; You could shuffle the not yet done tasks and update docs if needed")
- Spec: proposals/game-ui.md (kept outside the repo)

## 2026-12-16 — D37 Combat engine features (hit detection, hitstop, lock-on, enemy AI)
- Decision: all recommended options in proposals/combat.md.
  - Q1 scope: combat and AI leave the milestone-1 non-goals and become **milestone 2 phase P18**, starting after the R-142 feel sign-off; R-162–R-164 (sim only, no assets) may start earlier.
  - Q2 hit detection: **C**, engine-owned analytic capsules (root-relative hurt and swept hit capsules, team filter, hit-once) plus sim-side frame tables in `combat.ron`; no Rapier sensors or socket casts for combat.
  - Q3 combat clock: combat advances on a 60 Hz frame clock derived from the tick; `tick_hz` must be a multiple of 60; combat state is applied on the first tick of each frame before motion; combat actions may wait ≤ 1 tick at 120 Hz. Done test: a scripted fight with every contact ≥ 5 cm inside or outside its volume gives identical event logs at 60 and 120 Hz.
  - Q4 hitstop: **A**, a per-entity freeze counter (`character::Hitstop`, N frames = N·k ticks, takes the max, never stacks); camera, UI and audio keep running; no global slow-mo for deathblows in this pass.
  - Q5 lock-on: **A**, lock state in sim (`world::TargetLock`), framing blended inside the ThirdPerson rig (4.5 m / −15° / FOV 70 ↔ 3.5 m / −12° / FOV 75).
  - Q6 AI: per-archetype FSM + weighted attack pick; 2 attack tokens; grid flow field (no navmesh crate); authored `Perch` level entries; enemies step once per frame at dt = 1/60.
  - Q7 budget: **(b)** keep the 0.5 ms tick cap; enemies without a token and farther than 12 m think and step every 2nd frame; measure in R-170 before touching D21.
  - Q8 skinned-character cap 8 → 16; enemy LOD0 budgets ≤ 12k triangles (enemy-ashigaru, enemy-karasu) and ≤ 15k (enemy-tate), ≤ 64 joints.
  - Q10 the Rapier allocation check leaves R-040 as its own early task, **R-171** (review-box spike: a capsule `cast_shape` in rapier3d 0.36.1 allocates about 4 times per call).
  - Q11 combat lunges are procedural (`Lunge` in frame data), not clip root motion.
  - Q12 deathblow: the attacker snaps to the target over 4 frames and two authored clips play; no paired-animation system.
  - Q9: char-tsubame is the protagonist (game/names.md), so N-E16 and character-model.md describe char-tsubame; who authors its combat clips (N-E19) stays **OPEN**.
  - No new crates. New sim modules `combat` and `ai` (L3, headless set).
- Options considered: volumes A Rapier sensor colliders, B per-tick socket shape casts, C (chosen) analytic capsules; windows: sim-side tables (chosen) vs animation events (rejected: breaks S10 and depends on clip sampling); hitstop A freeze counter (chosen), B per-entity time scale, C global freeze; lock-on A (chosen), B separate lock-on rig, C target-group composer; AI A FSM + weighted pick (chosen), B behaviour tree, C pure utility; navigation A steering only, B grid flow field (chosen), C navmesh; perches authored (chosen) vs runtime detection.
- Why: tables and integer frames are exact at any tick rate; capsules cost 0 queries and 0 allocations at ≤ 16 combatants; three archetypes on one-floor greybox arenas need no BT runtime or navmesh.
- Affects: proposals/combat.md (APPROVED), goals.md, modules/character.md, modules/physics.md, modules/camera.md, modules/parkour.md, modules/input.md, modules/level.md, modules/world.md, modules/time.md, modules/animation.md, performance.md §2.2/§2.5/§4.1/§11, engine.md §4, tasks.md (P18 R-162–R-170, new R-171), needs.md N-E17–N-E25
- Approved by: Ivan ("all recommended; You could shuffle the not yet done tasks and update docs if needed")
- Spec: proposals/combat.md (kept outside the repo)

## 2026-12-16 — D38 No hero LOD0 triangle cap; char-heroine and char-tsubame are separate models
- Decision: (1) The hero model N-E02/N-E16 (char-heroine) has **no LOD0 triangle cap** ("No cap"). The current model is 88k tris. All other N-E02 rules are unchanged, and the enemy caps (N-E17) are unchanged. The hero's skinning and shadow-pass GPU cost on the M1 is to be measured by the proposed task **R-176** (P9, after R-157); no GPU number is set before that measurement. (2) **char-heroine and char-tsubame are separate models.** char-heroine keeps its own id, folder (`models/char-heroine/`) and the existing N-E02/N-E16 model. char-tsubame, the playable combat protagonist, gets its own handoff and model later (need **N-E26**, Models, blocked until the Art handoff packet and Ivan's approval). The 0.20 pass that treated N-E16 as char-tsubame is reverted: N-E02/N-E16, character-model.md, R-156, R-157 and the other pre-combat tasks describe char-heroine again. Combat items that name the playable combat character (N-E19, N-E20, R-162–R-170, combat.md) keep char-tsubame, noting her model is a future, separate handoff. char-tsubame's height (1.70 m in Design's brief), hair spec and combat clip authorship (N-E19) stay **OPEN**.
- Why: Ivan's answers of 2026-12-16 16:28 MSK, relayed by the Models bot.
- Affects: needs.md (N-E02, N-E16 no cap; N-E19 wording; new N-E26; statuses), character-model.md (Triangles rows, validator check), tasks.md (R-096 triangle check; R-176 proposed), performance.md §3.3, engine.md §4, proposals/combat.md Q9, open-questions.md, the protagonist note below (superseded), README.md
- Approved by: Ivan (16:28 MSK, via the Models bot)

### 2026-12-16 — Note on the protagonist (no decision change) — superseded by D38
D28 and D34 above name "the heroine" (the model work in `models/char-heroine/`). Ivan picked char-tsubame as the protagonist on 2026-12-16 (game/names.md), and Design records that it is a new character, separate from char-heroine. The past entries are kept as written. Where current docs describe the player model (N-E16, character-model.md, tasks R-156, R-157, R-160, R-161), they now say char-tsubame. **Correction (D38, same day):** that reading was wrong. char-heroine and char-tsubame are separate models, so those docs describe char-heroine again; the sentence before is kept only as a record. Whether char-tsubame keeps the D28/D34 hair-card and joint spec, and its height (character-model.md says 1.80 m; Design's concept brief says 1.70 m), is **OPEN**.

## 2026-12-16 — D39 Combat data, ground ring, UI font, char-tsubame clips, height and hair
- Decision: Ivan approved all remaining recommendations (16:56 MSK, "do your recommendations here").
  1. **Tate sweep sector** (amends D37 Q2 "analytic capsules"): a new analytic sector hit shape, 3.0 m radius, front 180°, y ≤ 0.8 m. `FrameData` may grow to ≤ 160 B (was ≤ 128 B).
  2. **Tate guard arc 140°** (was 120° in combat.md §6.1).
  3. **Deflect-spam rule (Design's):** the 30 f gap is measured from the previous press; the window grows back 4 f per 30 f without a press; a successful deflect resets it to 12 f.
  4. **Enemy timing batch** (game/enemies-movesets.md, game/decisions-batch-2.html): ashigaru string opener 18/4/14 (was 22); tate shield bash 14/6/30, 12 damage, 15 posture (was 28 f startup); karasu dive from 4 m, 22 f commitment (10 f windup + 12 f flight), 16 damage (was 28 f from 4–6 m).
  5. **Ground ring decal under lock-on targets: yes** (game-ui.md Q4). About 0.02 ms GPU, from the slack: **D21 amendment**, new row G12 ≤ 0.02 ms GPU (GPU plan 3.69 → 3.71 ms of 4.0), like D36.
  6. **Game UI font** (game-ui.md Q5) ships as a TTF asset file in the game folder, hot-reloadable, not `include_bytes!`.
  7. **char-tsubame combat clips (N-E19)** are owned by Models, made from Motion's N-E20 references.
  8. **char-tsubame (N-E26)** is 1.70 m tall and keeps the D28/D34 hair-card spec (hair cards + R-160 spring hair).
  Folded in from proposals/combat-data.md (now APPROVED): the items above plus the settled conventions: Custom event ids 0 = posture break, 1 = deathblow; the rounding rule; `HitPayload` posture_hit / posture_guarded / posture_deflected / deflect_posture (u8 each; corrected 2026-12-16: four fields, deflect_posture moved into HitPayload); active windows may end `until_grounded` (cap `active_max_frames`, default 120); ai.ron perception block per archetype (`sight_m`, `fov_deg`); Custom emit frames (id 0 on the frame posture reaches its max, id 1 on the deathblow commit frame; corrected 2026-12-16 per QA-012: posture breaks at max, not 0). Level conventions stay in modules/level.md as the helper wrote them.
- Why: Ivan's approval of the recommendations.
- Affects: proposals/combat-data.md (APPROVED), proposals/combat.md §3.4/§6.1/§6.7/§12, proposals/game-ui.md (Q4, Q5), modules/ui.md, modules/render.md, performance.md §2.3 (G12) and size asserts (FrameData), tasks.md (R-163, R-167, R-169, R-172, R-174, P19 intro), needs.md (N-E18, N-E19, N-E20, N-E22, N-E26), goals.md, open-questions.md, README.md
- Approved by: Ivan (16:56 MSK, "do your recommendations here")

## 2026-12-16 — D40 FrameData repack to 156 B
- Decision: repack the runtime `FrameData` to 156 B (align 4). Optional ranges are stored inline, with (0, 0) = none (`invuln`, `deflect`, `telegraph`, and `lunge.frames`); `telegraph_kind` is a u8 (0 = none, 1 = Perilous, 2 = Flash); cancels are `[Cancel; 3]` with `cancel_len: u8`; `until_grounded: bool` and `active_max_frames: u8` (default 120) are included. The loader compiles RON `Option`s to the sentinel, rejects authored ranges with `from == to`, checks `active_max_frames` ≤ 255, and fills `payload.deflect_posture` with the base 20 when absent. The ≤ 160 B assert stays.
- Options considered:
  1. **Repack to 156 B** (inline ranges with the (0, 0) sentinel, u8 telegraph kind and cancel count). No budget change; readers check the sentinel instead of matching `Option`.
  2. Raise the limit to 168 B, the size of the old sketch. Keeps `Option` fields, but loosens a size assert and grows `MoveTable` by 12 B per move.
- Why: the old sketch was 168 B once the `until_grounded` / `active_max_frames` fields were counted, so the ≤ 160 B assert was wrong. Folding `deflect_posture` into `HitPayload` only brought it to 164 B. The repack fits under 160 B without changing the budget.
- Affects: proposals/combat.md (FrameData sketch, `MoveTable::load` note), proposals/combat-data.md (runtime FrameData sketch, loader note), decisions.md D39 conventions line (HitPayload four posture fields), README.md (0.23). performance.md §4.1 size row unchanged (≤ 160 B).
- Approved by: Ivan (17:14 MSK)
