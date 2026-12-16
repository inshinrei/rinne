# Rinne — architecture (0.6)

Status: every decision D0–D27 is **APPROVED 2026-12-14** (see `decisions.md`; D22 decided by Core, delegated by Ivan; D23 scope asked by Ivan, specifics by Core; D24–D27 approved by Ivan, "go with yours"). Crate versions are not pinned here; pin the latest compatible at implementation time and log it.

Milestone focus: a kinematic parkour character on a grey-box test range, with movement, animation and traversal feel matched to the reference footage (feel.md), an air dash, and wall runs emphasized. Every other subsystem exists in its smallest solid form; see `goals.md` for what "smallest" means.

## 0. Conventions (D0)
- Units: meters, seconds, radians internally (degrees only in config/UI). Mass not used by the character.
- Axes: **Y-up, right-handed, -Z forward** (glTF and glam convention; wgpu clip space is handled by the projection matrix).
- Floats: `f32` everywhere in sim. Determinism promise: same binary + same platform + same inputs = bit-identical result. No cross-platform promise.
- One tick = one fixed step. Sim code never reads frame dt.

## 1. Reference engines and what we borrow (on purpose)

| Source | Link | Borrow | Don't borrow |
|---|---|---|---|
| Bevy | https://bevy.org/ · https://github.com/bevyengine/bevy | `Transform`/`GlobalTransform` split; fixed-step + interpolation by overstep fraction (https://github.com/bevyengine/bevy/blob/main/examples/movement/physics_in_fixed_timestep.rs); wgpu as the backend | Scheduler, plugins, reflection, render graph. It's a framework; Rinne is a library |
| Fyrox | https://fyrox.rs/ · https://fyrox-book.github.io/ | Rapier wrapped behind an engine-owned physics layer | Editor, scene-graph-everything |
| Godot CharacterBody3D | https://docs.godotengine.org/en/stable/classes/class_characterbody3d.html | The ground-parameter vocabulary: `floor_max_angle`, `floor_snap_length`, `floor_stop_on_slope`, `max_slides`, `safe_margin`, `platform_on_leave` → our `GroundParams` | Node inheritance; `move_and_slide` owning velocity semantics we can't see |
| macroquad | https://github.com/not-fl3/macroquad | API minimalism: one `run(config, game)` call, no ceremony | Global state, GL backend |
| Reference footage | [refs/feel-reference/feel-analysis.md](refs/feel-reference/feel-analysis.md) | Feel numbers from reference footage (speeds, wall-run gravity curve, curved-wall following, camera lag/roll/FOV, landing roll, grey-box look with neon cues). Estimates, tuned in R-xxx; see [feel.md](feel.md) | Any asset, model, animation, sound, level layout, name or UI. We copy feel, not a product. The footage has no air dash, so ours is our own design |
| Rapier KCC | https://rapier.rs/docs/user_guides/rust/character_controller · https://docs.rs/rapier3d/latest/rapier3d/control/struct.KinematicCharacterController.html | Parameter set: `offset` (skin), `autostep`, `snap_to_ground`, `max_slope_climb_angle`, `min_slope_slide_angle`, `slide`. Its query pipeline | Its move loop as the owner of motion (D9) |
| bevy_tnua | https://github.com/idanarye/bevy-tnua · https://docs.rs/bevy-tnua/latest/bevy_tnua/ | The split "one basis (`TnuaBuiltinWalk`) + discrete actions" → our `Locomotion` + `Traversal` split | Floating dynamic body (D9 option C) |
| Unreal CharacterMovementComponent | https://dev.epicgames.com/documentation/en-us/unreal-engine/understanding-networked-movement-in-the-character-movement-component-for-unreal-engine | Movement **modes** with one physics function per mode; step-up as an explicit sweep; perch on ledge edges; walkable floor angle | Network prediction (later), 5k-line god object |
| Quake / Quake III | https://github.com/id-Software/Quake/blob/master/WinQuake/sv_user.c · https://github.com/id-Software/Quake-III-Arena/blob/master/code/game/bg_pmove.c | `PM_Accelerate` / `PM_Friction` ground model, `PM_SlideMove` clip-velocity with crease handling, `PM_StepSlideMove`, `PM_GroundTrace` | Bunny-hop air strafing (off by default; tunable) |
| Source (Half-Life 2) | https://github.com/ValveSoftware/source-sdk-2013/blob/master/src/game/shared/gamemovement.cpp · https://developer.valvesoftware.com/wiki/Player_movement | `CategorizePosition` (ground classification per tick), `TryPlayerMove`, `StepMove`, `FullLadderMove` as a separate mode | Hull-specific hacks |
| Jolt CharacterVirtual | https://jrouwe.github.io/JoltPhysics/class_character_virtual.html | `ExtendedUpdate` = move + `StickToFloor` + `WalkStairs` as distinct, optional steps | — |
| Building a Better Jump (GDC) | https://www.gdcvault.com/play/1023559/Math-for-Game-Programmers-Building | Jump specified by height + time-to-apex, gravity and v0 derived | — |
| Bunnyhopping explained | https://adrianb.io/2015/02/14/bunnyhop.html | Readable derivation of Quake acceleration | — |
| Fix Your Timestep | https://gafferongames.com/post/fix_your_timestep/ | Accumulator + clamp + render interpolation | — |
| Learn Wgpu | https://sotrh.github.io/learn-wgpu/ | Renderer bring-up order | — |

Performance and memory comparisons (Bevy, Godot, Fyrox, macroquad) and what we borrow for speed: `performance.md` §9.

## 2. Decisions

Each: options → recommendation → why. All **APPROVED 2026-12-14** (see `decisions.md`).

### D1. Crate layout
| Option | Tradeoff |
|---|---|
| A. One crate `rinne`, one module per subsystem, feature flags (`audio`, `dev`, `tracy`; plus `alloc-count` and `parkour`) | Least ceremony. Compile time is dominated by wgpu/rapier deps, not our code. Layering enforced by `tests/layers.rs` (R-002, D35) |
| B. Crate per subsystem (`rinne_render`, `rinne_physics`, …) + facade | Hard layering, parallel compile. 15 Cargo.tomls, version churn, premature |
| C. Two crates: `rinne_sim` (no GPU/window: world, physics, character, parkour, config) + `rinne` (everything) | Headless sim tests guaranteed GPU-free; one extra boundary |

**Recommend A.** Split later along the layer lines below if compile time hurts; C is the first split to make. Headless tests still work in A because the headless set `world`, `physics`, `character`, `parkour`, `config` may not import `render`, `audio` or `platform` (enforced by `tests/layers.rs`, R-002, D35).

Layers (a module may only `use` the same or lower layer; enforced with the headless rule above, D35):
~~~
L4  app · level · ui · game_ui · tooling   (game_ui: D36, after R-142)
L3  character · parkour · animation · combat · ai   (combat, ai: D37, milestone 2; headless set)
L2  physics · render · audio · camera
L1  world · assets · input
L0  time · platform · config · diag · mem · math (glam re-export)
~~~
`camera` reads character state through `world` components, not by importing `parkour`. `games/test-a16277` depends on `rinne` only.

**Default features (D35):** `default = ["audio", "parkour"]`; `dev`, `tracy` and `alloc-count` are off by default. The layer check sees `use crate::…` and inline `crate::…` paths; `use super::…` in a top-level module file and `use rinne::…` are accepted gaps (move to `syn` if the lexer needs another fix).

### D2. Core loop and timestep
| Option | Tradeoff |
|---|---|
| A. Fixed sim tick, variable render, interpolate | Deterministic, replayable, physics-stable. Needs prev/curr transforms |
| B. Variable dt | Simplest; jump height varies with fps; non-deterministic. Rejected |
| C. Lockstep render = tick | Stutters on refresh mismatch (ProMotion 120 Hz vs 60) |

**Recommend A at 120 Hz** (configurable). One character costs nothing per tick; 120 Hz halves input-to-motion latency vs 60 and matches ProMotion. Accumulator clamp: max 8 ticks/frame, then drop time (log a warning). Tunables are dt-independent; scenario tests run at 60 and 120 Hz to catch dt bugs.

Frame:
1. Pump platform events → `InputState` (edges accumulate until consumed by a tick).
2. `while acc >= dt`: latch `InputFrame` → `game.fixed_update` → character/parkour tick → events. Copy `Transform` → `PrevTransform` first.
3. `game.update(frame_dt)`: camera, UI, animation advance, audio sync, hot-reload poll.
4. Extract `RenderFrame` (interpolated by `alpha`).
5. Render: shadow → opaque → debug lines → egui → present.

### D3. World model
| Option | Tradeoff |
|---|---|
| A. hecs (https://github.com/Ralith/hecs) + our `Resources` + plain-fn systems in explicit order | Small archetype ECS, no scheduler, no macros. We add ~200 lines (hierarchy, resources) |
| B. bevy_ecs standalone (https://github.com/bevyengine/bevy/tree/main/crates/bevy_ecs) | Change detection, schedules, events. Big surface, Bevy-flavoured APIs, slower builds; we'd regrow Bevy |
| C. No ECS: typed structs (`Level { solids: Vec<Solid> }`, `Player`) | Smallest for the milestone. Every new thing (props, triggers, glTF scenes) needs a new Vec and new extract code; no generic hierarchy |

**Recommend A.** C would be enough for the range but not for "a real engine" with glTF scenes and hierarchy; A costs little and keeps systems as plain functions (easy to move to bevy_ecs later).

### D4. Platform / windowing
| Option | Tradeoff |
|---|---|
| A. winit (https://github.com/rust-windowing/winit) + gilrs (https://gitlab.com/gilrs-project/gilrs) | De-facto Rust standard, wgpu surface target, pure Rust. Gamepad is a separate crate |
| B. SDL3 bindings | Window+pad+audio in one; C dependency to build/ship on 3 OSes |
| C. glfw | C dep, no advantage |

**Recommend A.** Cursor lock: winit's `CursorGrabMode::Locked` isn't available everywhere and `Confined` isn't on macOS → try Locked, fall back to Confined, and read raw `DeviceEvent::MouseMotion` for look. Handle Retina scale factor (render at physical pixels).

### D5. Rendering backend
| Option | Tradeoff |
|---|---|
| A. wgpu (https://github.com/gfx-rs/wgpu), WGSL | Metal on macOS, Vulkan/DX12 elsewhere, safe Rust, Bevy-proven. API moves between releases |
| B. ash (raw Vulkan) + MoltenVK | 10× code, macOS second-class |
| C. glow / miniquad (GL) | GL deprecated on macOS; weak storage buffers |

**Recommend A.**

### D6. Render architecture and look
*Extended by D23 for the grey-box look and by D28 for the hero character (normal-mapped skinned meshes, alpha-tested cutout); the option is unchanged.*
| Option | Tradeoff |
|---|---|
| A. Fixed forward pass list: shadow (1 map) → opaque → debug lines → egui. Lambert + hemisphere ambient + world-space grid for greybox | ~1.5k lines. Readable grey range with 1 m grid (distance reading matters for parkour) |
| B. Same passes, PBR-lite (GGX, metallic/roughness, no IBL) | Correct glTF look for the future character; more shader to debug now |
| C. Render graph / deferred | Overkill |

**0.4 extension (D23):** A stays. We add inside the same passes: 1 m / 4 m triplanar grid, neon emissive accent per interactable type, flat sky, optional exp2 fog, crease AO from a per-instance face mask (SSAO rejected: ≈ 0.5 ms and a depth/normal prepass), and small FX pools (speed lines, 4 trails, dust). No new pass, no render graph. Palette, costs and the AO options table: modules/render.md.

**Recommend A now, B as a material upgrade after the milestone** (`Material` already carries `roughness`/`metallic`; shader ignores them in A). Shadows: one 2048² directional shadow map fit to a 60 m box around the camera, 3×3 PCF. Cheap, and shadows are the main depth cue for jumps. MSAA 4×.

### D7. Math
glam (https://github.com/bitshifter/glam-rs). Alternatives: nalgebra (heavier generics, Rapier's native type), ultraviolet (SIMD-wide, niche). **Recommend glam**; convert at the physics boundary only.

### D8. Physics / collision
| Option | Tradeoff |
|---|---|
| A. rapier3d (https://github.com/dimforge/rapier) used as collision world + query pipeline; no dynamic bodies in the milestone | BVH, ray/shape casts, overlaps, contact manifolds for free; dynamic props later in the same world |
| B. parry3d only (https://github.com/dimforge/parry) | Same query math, no pipeline/broadphase; we'd write our own BVH and later dynamics |
| C. Avian (https://github.com/Jondolf/avian) | Bevy-coupled; doesn't fit a non-Bevy engine |
| D. Custom AABB/capsule | No arbitrary meshes; reinventing parry |

**Recommend A.** The character is *not* a Rapier body; it's a capsule we sweep with queries (D9). Static level colliders + sensor volumes (ladders, zones) live in Rapier. Types never leak past `rinne::physics`. Query code uses rapier3d's re-exported `parry` and `na` modules.

### D9. Character controller approach (design space)
| Option | How | Pros | Cons |
|---|---|---|---|
| A. Rapier `KinematicCharacterController` + our state machine | Call `move_shape` each tick for grounded/air moves; states for traversal | Least code day one; slope/step/snap done | Two owners of motion; limited hooks (perch, step rules, per-state skin); harder to debug/replay exactly what happened |
| B. **Custom kinematic collide-and-slide** on Rapier queries + explicit state machine | Quake/Source/Unreal lineage: shape-cast, clip velocity, iterate ≤4; explicit ground probe, step-up, snap, depenetration | One owner of motion; every move gets exact control; deterministic and fully debug-drawable; ~400 lines | We own the edge cases (creases, steps, perch) |
| C. Dynamic rigid body (tnua-style floating spring) | Forces/impulses on a capsule body held up by a spring ray | Natural interaction with dynamic props, slopes "for free" | Tuning by forces fights precise parkour timings; solver jitter; traversal moves need body to be made kinematic anyway |
| D. Animation-driven (root motion + motion warping) | Clips drive position; physics just validates | Best-looking traversal (AAA parkour) | Needs animations we don't have; untestable until Models/Motion deliver |
| E. Fully custom geometry (no physics lib) | Our own capsule-vs-box | Zero deps | Only boxes; dies the day a glTF mesh collider arrives |

**Recommend B**, with D's seam built in: traversal moves (vault, mantle, climb-up) follow a `TraversalCurve` that is procedural now and can be sourced from an animation's root track later. We borrow Rapier KCC's parameters, Quake's accel/friction + clip-velocity, Unreal's mode-per-physics-function and perch, Jolt's stair/stick split.

### D10. Movement state model
*Runtime generalized by D22; the default mode list and priority list below still hold.*
| Option | Tradeoff |
|---|---|
| A. Flat `enum MoveState { … }` with per-state data + one `transition()` fn with a fixed priority list | Explicit, exhaustive `match`, trivially debug-printable and testable |
| B. Trait-object states (`Box<dyn State>`) | Extensible; scatters transitions, hides data, allocation per change |
| C. tnua-style basis + actions | Good composition; actions run concurrently with the basis, more rules to reason about |
| D. Behaviour tree | Built for AI decisions, not physics modes |

**Recommend A, two-level**: `Mode` (Grounded, Airborne, WallRun, WallClimb, Ledge, Ladder, Traversal) with sub-data (e.g. Grounded{ stance: Stand|Crouch|Slide }). Unreal-style: one physics function per mode. Full spec in `movement.md`.

### D11. Input
| Option | Tradeoff |
|---|---|
| A. Raw key state only | No rebinding, game hardcodes keys |
| B. Raw state + action map (actions: buttons and axes; bindings in RON) | ~250 lines; keyboard/mouse/pad uniform; enables replay |
| C. Full input manager (contexts, chords, leafwing-style) | Overkill |

**Recommend B.** Sim consumes a latched `InputFrame` per tick (pressed/released edges accumulated since last tick so a 1-frame tap is never lost). Recording `InputFrame`s = replay.

### D12. Camera
| Option | Tradeoff |
|---|---|
| A. Third-person orbit (spring arm with collision) default + first-person toggle | Third person shows the whole capsule (needed to judge vault/ledge geometry); FP shows what parkour games feel like |
| B. First-person only | Simplest; hides body/ledge relation |
| C. Free fly only (debug) | Always needed as a debug cam anyway |

**Recommend A + free-fly debug cam.** Camera is presentation: updated per frame from the interpolated character transform; never feeds back into sim except as `look_yaw` inside `InputFrame`.

### D13. Assets
| Option | Tradeoff |
|---|---|
| A. Synchronous load + typed `Handle<T>` store + hot reload via file watcher (notify https://github.com/notify-rs/notify) in `dev` | Small; handles stay valid across reloads |
| B. Async decode on worker threads, Loading/Ready states | Needed for big worlds, not for a range |
| C. Bevy-style asset server (processors, meta files) | Overkill |

**Recommend A**, API shaped so B can slot in (`Assets::get` returns `Option`). Formats: glTF 2.0/.glb (https://github.com/gltf-rs/gltf), PNG, WGSL, RON (https://github.com/ron-rs/ron) for config/level/tuning/bindings, OGG/WAV for audio.

### D14. Level format and workflow
| Option | Tradeoff |
|---|---|
| A. RON level file of primitives (box, ramp, stairs, cylinder, ladder volume, beam, spawn, zone label) → meshes + colliders generated by the engine; hot reload | Edit-save-see in <1 s without recompiling; same params produce render + collision, no mismatch |
| B. Level built in Rust code | Compile-checked, but every tweak is a rebuild |
| C. Blender → glTF with collider naming conventions | Real art pipeline; slow loop for grey-boxing, needs a convention spec |

**Recommend A**, with glTF props allowed as an entry type (C later). No editor: hot reload + debug overlay + teleport-to-zone is the "editor-less workflow".

### D15. Debug UI and tuning
| Option | Tradeoff |
|---|---|
| A. egui (https://github.com/emilk/egui) via egui-wgpu | Immediate-mode panels, sliders, plots out of the box |
| B. Own text/quad overlay | Days of work for worse UI |
| C. External tuning (RON file + hot reload only) | No live sliders, but zero UI code |

**Recommend A + C**: sliders edit `Tunables` live; "Save" writes `tuning.ron`; editing the file hot-reloads too. Game HUD (crosshair, speedometer) is drawn with egui's painter for now.

### D16. Config and serialization
serde (https://github.com/serde-rs/serde) + RON for everything human-edited. Alternatives: TOML (no enums with data, awkward for levels), JSON (no comments). **Recommend RON.** Every file has a `version: u32` field; unknown fields are an error in dev.

### D17. Logging, profiling, diagnostics
| Option | Tradeoff |
|---|---|
| A. tracing (https://github.com/tokio-rs/tracing) + tracing-subscriber; spans per phase; optional Tracy via rust_tracy_client (https://github.com/nagisa/rust_tracy_client) behind `tracy` feature; in-game frame graph in egui | One instrumentation API for logs and profiling |
| B. log + env_logger, puffin (https://github.com/EmbarkStudios/puffin) for profiling | Two APIs |
| C. println + manual timers | No |

**Recommend A.** D21 narrows how: `scope!` records into a fixed span ring (and a Tracy zone with the `tracy` feature) instead of opening a tracing span, because a subscriber with a formatting layer allocates per span; tracing stays for logs. The engine crate depends on `tracing` only. `tracing-subscriber` is a dependency of the game binary, installed before `run`.

### D18. Audio
| Option | Tradeoff |
|---|---|
| A. kira (https://github.com/tesselode/kira) | Game-oriented: tracks, tweens, spatial. Small API |
| B. rodio (https://github.com/RustAudio/rodio) | Simple playback; spatial/mixing is DIY |
| C. None in the milestone | Subtract max; but footstep/land sounds help judge timing |

**Recommend A, minimal, behind `audio` feature**: one-shots driven by `MovementEvent`s (footstep, jump, land, slide loop). Spatial is optional (listener = camera).

### D19. Animation
| Option | Tradeoff |
|---|---|
| A. Seam only in the milestone (`LocomotionPose` + `MovementEvent` stream), skeletal playback as a later phase: glTF skin + clip sampling + 2-clip crossfade + GPU skinning | Milestone stays about movement; character model can drop in later |
| B. Full anim graph (state machine, blend spaces, IK) now | Nothing to animate yet |
| C. No seam | Retrofit pain when the model arrives |

**Recommend A.** Playback tasks exist (Phase 9) and are tested on a Khronos sample (https://github.com/KhronosGroup/glTF-Sample-Assets) until our character exists. Bevy's `bevy_animation` (https://github.com/bevyengine/bevy/tree/main/crates/bevy_animation) is the reference for clip/curve layout.

### D20. Gameplay / scripting layer
| Option | Tradeoff |
|---|---|
| A. Rust only: `Game` trait + plain-fn systems; data (level, tuning, bindings) hot-reloads | Zero VM surface; iteration via data reload |
| B. Lua via mlua (https://github.com/mlua-rs/mlua) or Rhai (https://github.com/rhaiscript/rhai) | Fast logic iteration; binding layer to maintain |
| C. Rust dylib hot reload (https://github.com/rksm/hot-lib-reloader-rs) | Real language, fast loop; fragile ABI/state |

**Recommend A.** Parkour behaviour is engine code tuned by data; the test game has almost no logic. Revisit B when a real game needs designer scripting.

### D21. Performance and memory standard
| Option | Tradeoff |
|---|---|
| A. No written standard; profile when something hurts | Zero upfront cost. Allocation habits, layout and dispatch choices made in the first weeks are expensive to undo across 20 modules; regressions are found late |
| B. **Written standard with numeric budgets, memory rules and enforcement in tests, benches and CI** (see `performance.md`) | Harness work up front (R-005…R-009, R-034, R-085); every module carries a budget; gates fail builds. Single-threaded now, with a defined path to jobs |
| C. Heavy machinery first: job system, parallel ECS (bevy_ecs), custom allocator, GPU-driven rendering | Throughput we do not need for one character; contradicts D1 and D3; harder determinism (D0) |

**Recommend B.** Ivan asked for high performance and very good memory handling in every design and spec; B makes that checkable. Core of the standard (full text in [performance.md](performance.md)):
- Budgets at 120 Hz (8.33 ms): tick ≤ 0.5 ms, CPU frame ≤ 3.0 ms, GPU ≤ 4.0 ms at 2560×1440 on an M1, audio callback ≤ 0.25 ms, RSS ≤ 512 MiB; per-subsystem rows in §2.2 and §2.3 (targets to verify on hardware).
- Zero heap allocations per tick and per frame in steady state (counting allocator, `NoAllocGuard`, capacity-freeze test); wgpu, egui and kira allocations are tagged and capped separately.
- Per-tick and per-frame bump arenas (bumpalo), generational pools and handles, fixed-capacity buffers, no `Box<dyn>` or strings in hot paths, SoA through hecs for hot components, persistent GPU ring buffers, instanced draw merging.
- Single-threaded first; sim stays deterministic; presentation can go parallel later.
- Enforcement: criterion benches, overlay, Tracy/span scopes, three CI tiers, a PR review checklist.

Additions: a new L0 module `mem` (modules/mem.md), crates `bumpalo`, `arrayvec`, `rustc-hash`, `criterion` (dev), `serde_json` (audio feature only). Signature changes that follow from the standard (physics `Queries`, `QueryShape`, `Curve` enum, `MoveEvents`, `extract(.., out)`, `Counter` enum, ids instead of strings in animation) are listed per module in its "Performance & memory" section. They refine the approved APIs; D1–D20 choices are unchanged. `Resources` in D3 is demoted to cold-path use and may be deleted at R-021 if unused.

### D22. Customization architecture: core character runtime + optional parkour + game profile and custom moves
Question: how does a game change the movement (tune it, add a move, remove one) without editing the engine, and without paying runtime cost?

| Option | Tradeoff |
|---|---|
| A. Keep 0.3: one closed `Mode` enum and one `transition()` in the engine, all moves in `rinne::parkour`, game only edits `tuning.ron` | Simplest. Games can retune but cannot add a move or drop one without forking the engine |
| B. `Vec<Box<dyn Move>>` plugin list | Open. Allocation at build, vtable call per tick, hides state size; breaks M4. **Lost** |
| C. **Generic `MoveSet` (static dispatch): `Move` trait per move, `moveset!` macro generates the `Mode` enum + priority list; `rinne::character` is the runtime; `rinne::parkour` is the default moveset; the game supplies a RON profile (overrides only) and optionally its own moves** | Zero cost (monomorphized, enum match), zero allocation, hot-reloadable numbers, typed custom moves. Cost: a macro and generic params on `Controller<M>`, `Sim<M>` |
| D. Data-driven state graph in RON (or a script VM) | Fully hot-reloadable logic, but curved-wall following, momentum curves and probes need real code; a VM contradicts D20 and costs per tick. **Lost** |
| E. Moves as dylibs, hot-reloaded | Hot-swappable code; ABI, unsafe, platform quirks (macOS codesign). Premature. **Lost** |

**Chosen: C** (decided by Core, delegated by Ivan, 2026-12-14). Layers:
1. `rinne::character` (core, always on): motor, `CharCore`, `Controller<M: MoveSet>`, `Move`/`MoveSet` traits, `MoveCtx` with a shared `Senses` probe cache, timers/buffers, the **momentum rule table**, `Profile<T>`. Mentions no concrete move.
2. `rinne::parkour` (feature `parkour`, default on): the moves (Ground, Jump, WallRun, WallJump, WallClimb, Ledge, Traversal, Ladder, AirDash) and `ParkourSet`. Switch it off and the engine still builds a character from your own set.
3. Game crate (`games/test-a16277`): `profiles/feel.ron` (overrides on top of engine defaults, hot reload, between ticks) and, when needed, its own `Move` impls composed with `moveset!`.
Key signatures (full in modules/character.md): `trait Move { type State: Copy; type Tun; fn enter(..)->Option<Enter<State>>; fn step(..)->Flow; fn exit(..); fn pose(..) }`, `trait MoveSet { type Mode: Copy (≤112 B); const ORDER: &[ModeTag]; fn try_enter/step/exit/pose }`, `enum Momentum { Keep, Scale, Floor, Cap, Redirect, Set }`, `pub fn tick<M: MoveSet>(&mut Controller<M>, &M, &Profile<M::Tun>, &MoveIntent, &mut Queries, dt, &mut MoveEvents, &mut DebugDraw)`. Animation bridge events: `MovementEvent` + `LocomotionPose` → `AnimBridge` (modules/animation.md Part 3). Performance: no `Box<dyn>`, 0 allocs per tick, Mode ≤ 112 B asserted, each probe at most once per tick via `Senses`.

### D23. Reference feel, air dash, wall-run emphasis, grey-box look (scope)
Scope Ivan asked for (2026-12-14): movement, animation and traversal feel matching the reference footage; grey-box polygon world; air dash (our design, the reference footage has none); wall runs emphasized; the best extra things from the trailers; tasks so all of it lands inside the current scope. Specifics are Core's, delegated.

| Option | Tradeoff |
|---|---|
| A. Feel as a retune of 0.3 (numbers only) | Cheap. Misses structural pieces: momentum rules, curved-wall follow, camera roll, air dash |
| B. **Feel as numbers + a small set of structural features (curved-wall follow, momentum rules, air dash, camera feel layer, landing roll, boost pads, flourish slots, grey-box look), core in scope, interactables STRETCH** | Matches what the footage shows without chasing everything. 26 new core tasks (P11–P15) plus 6 STRETCH (P16) |
| C. Everything seen (swing bars, poles, zip lines, pipes, swimming, wallruns on any surface, multiplayer abilities) | Months of work; swimming and multiplayer need subsystems we explicitly exclude. **Lost** |

**Chosen: B.** Core scope: air dash, wall-run feel (curved walls, arc, roll), landing roll, momentum rules, camera feel, feel FX, boost pads, procedural lean + hand/foot IK basics, flourish slots, grey-box render look. STRETCH (D24): swing bar + zipline approved stretch after R-142; vertical pole and pipe slide deferred (one generic rail family, types sketched in movement.md §5.17). Out: swimming, multiplayer tag/abilities. Numbers: [feel.md](feel.md) (derived from reference footage estimates, tune in R-xxx). D6 is extended, not overturned.

### D28. Hero character budget and material features
Question: how much detail does the one hero character get, and which material features does the renderer add for it? Ivan reviewed the first heroine pass (14.7k triangles) as too low quality and approved the raise on 2026-12-15.

| Option | Tradeoff |
|---|---|
| A. Keep 20k triangles, baseColor only, opaque only | No renderer change. Detail must be geometry; hair is solid geometry or a helmet. **Lost** |
| B. Raise to 30k triangles, baseColor only | More silhouette detail, but surface detail still costs triangles; no renderer change. **Lost** |
| C. **40k triangles + tangent-space normal map + alpha-cutout hair cards** | Sculpt detail comes from one 2048² normal map; hair gets a real silhouette with cards. Cost: tangent attribute (+8 B per skinned vertex), a `lit_skinned_normal` variant, a cutout pipeline with alpha-to-coverage and an alpha-tested shadow caster. GPU ≈ +0.16 ms, hero textures ≈ 42.7 MiB with mips |

**Chosen: C.** Limits: LOD0 ≤ 40,000 triangles at D28 (no LOD0 triangle cap since D38, 2026-12-16); joint cap 64 at D28 (now 128, D34); ≤ 4 weights per vertex; ≤ 2 materials (1 opaque body, 2 cutout two-sided hair with one alpha threshold); base colour + MikkTSpace normal map, each ≤ 2048², PNG. Tangents are exported in the GLB; the engine does not generate them at runtime, and the validator errors when a normal map is present without TANGENT.

**Extends D6, does not overturn it.** D6 option A stays: fixed forward passes, Lambert + hemisphere + world grid, one 2048² shadow map, MSAA 4×. D28 adds, inside the same passes and only for skinned meshes: a tangent attribute and a normal-map sample in a `lit_skinned` variant, and a cutout variant for hair (alpha test, two-sided, alpha-to-coverage; the shadow pass discards below the same threshold). No PBR, no specular model change, no new pass, no blended transparency. The level stays grey-box and untextured (game.md).

Deferred past milestone 2: KHR_mesh_quantization and EXT_meshopt_compression (our importer converts to the engine vertex format, so they only shrink the file on disk; revisit if load time or package size matters); skinned LOD1/LOD2 and dropping fingers or hair at distance (no skinned LOD system yet). GPU skinning is R-094 and stays in milestone 2. Details: [character-model.md](character-model.md), [modules/render.md](modules/render.md), [performance.md](performance.md).

## 3. Data flow (one tick)
~~~
InputFrame ─► character::tick::<M>(controller, set, profile, intent, &mut Queries)   [D22]
                 │ senses (each probe once): ground, walls L/R/ahead, ledge
                 │ priority list → enter/step the active Move → momentum rule on every change
                 ▼
             move.step → velocity / curve
                 ▼
             character::Motor::move_and_slide → new pos, GroundInfo, hits
                 ▼
   writes: Transform, CharacterState (component), Vec<MovementEvent>
                 ▼ (per frame)
   camera · animation(seam) · audio · ui read state/events; render extracts
~~~

## 4. What's deliberately out
Editor, networking, web/mobile/console, async assets, render graph, IBL/GI, general post-FX (only the speed-lines draw), a general particle system (fixed dust and trail pools only), dynamic rigid bodies for the player, moving platforms (interface reserved), swimming, a general IK solver (only lean and 4 two-bone chains), scripting VM, multiplayer abilities, localization, save games. Moved out of this list on 2026-12-16: game menus and game UI (D36, P19 after R-142); combat and AI (D37, milestone 2 phase P18 after R-142). STRETCH: swing bar and zipline approved after R-142 (D24); vertical pole and pipe slide deferred. Sliding edge grab skipped (D26).
