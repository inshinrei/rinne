# module: app (core loop)

Layer L4. Depends on: everything below; winit via platform. Status: APPROVED 2026-12-14 (see decisions.md). Signatures below the shipped note are still sketches.

R-010 ships `RinneError::Config` and `RinneError::Window`, `Game` (`init`, `fixed_update`, `update`, `shutdown`), `Ctx` (`config`, `window`, `mem`, `diag`, and `request_close`), and `run`. `run` calls `MemBudgets::check` before `Arenas::from_budgets`. The loop uses `ControlFlow::Wait` and does not poll. `shutdown` runs once on close. `fixed_update` is not called. There is no `ui` method, no asset, level, render, or bank error, and no phase loop.

R-011 (main `64824d1`, PR #15) adds `RinneError::Render(RenderError)` with `From<RenderError>`, and `Ctx` gains `renderer: Renderer`. `run` creates the `Renderer` after the window and requests the first redraw; a renderer error exits. On `Resized`, the app calls `renderer.resize` and requests a redraw. On `RedrawRequested`, it records `take_creations()` in `Counter::GpuCreations` and `take_overflow_drops()` in `Counter::OverflowDrops`, reconfigures from the window's current size after `Outdated`, and requests a redraw after `Timeout` or `Outdated`. A draw error becomes `RinneError::Render` and shuts down once. `Occluded` does not request a redraw. There is still no phase loop.

R-013 adds `frame: RenderFrame` on `Ctx`. `run` sizes that frame from `MemBudgets.max_draw_items` and freezes the draw scratch before `Game::init`. The redraw calls `renderer.draw(&ctx.frame)`.

R-022 (main `ec5c748`, PR #22) adds public `input: Input` and `input_frame: InputFrame` on `Ctx`, both default at start (`Input::default()` uses the default bindings; the test game loads `input.ron` with `Input::load_or_create` and moves it into `ctx.input` in `init`, and `RINNE_INPUT` overrides that path). Window events that translate to `PlatformEvent::Input` go to `input.handle`, `Focus` goes to `input.set_focused`, and `device_event` sends raw mouse motion through `translate_device` to `input.handle`. Each tick runs `ctx.input_frame = ctx.input.latch(0.0, 0.0)` before `store_prev` (yaw and pitch stay 0 until R-023). After `game.update`, `input.finish_frame` clears the mouse delta and wheel.

R-023 keeps the capture flag on the loop. A left press while the cursor is free calls `set_cursor_captured(true)`. Escape while captured, and focus loss, call it with `false`. Focus gain does not capture again: the flag becomes `focused && captured`. Window input and focus go through one `PlatformEvent` dispatch. A debug build with `RINNE_FEED=glue` feeds that same dispatch: free motion does not turn, captured motion does, focus loss then focus gain leaves the cursor free. A release build does not read `RINNE_FEED`.

R-024 stores `CameraRig` on the world. After `Game::init`, `ensure` spawns a rig from `render_api.camera.rot` only when `init` did not. `step_frame` calls `aim` with the capture flag and `frame_view().look_delta`, and each tick latches the returned yaw and pitch. `frame_camera` calls `propagate_transforms`, then `update_camera` with `Time.alpha`. That writes `render_api.camera.rot` and, when the rig has a target, `render_api.camera.eye`. Fov, near, and far stay put. Desktop `modules/app.md` had no spec delta beyond the R-023 shipped note. Desktop was not edited.

R-030 calls `DebugDraw::begin_frame` with the frame's real delta before the tick loop. `game.update` records lines. After `extract`, `load_lines` copies them for the draw. Desktop `modules/app.md` matched. Desktop was not edited.

R-031 adds `Game::ui` with an empty default. The loop owns `DebugUi` and one egui context. `step_frame` records the frame time, then takes ToggleUi, Pause, Step, and SlowMo before `advance`. Opening the overlay releases the cursor. While it is open, a click does not capture. Paint runs after the close check and before `renderer.draw`. A hidden frame clears the pending paint and does not enter egui. An open frame tessellates under `AllocTag::Ui` and asks for one more redraw. The loop stays on `ControlFlow::Wait`. Desktop `modules/app.md` matched. Desktop was not edited.

R-032 adds `tuning: TuningFile` on `Ctx` when `parkour` is on. `resumed` starts it as `TuningFile::memory(Tunables::default())`. The test game loads `tuning.ron` before `run` and moves that value onto `ctx.tuning` in `init`. `step_frame` calls `DebugUi::poll_tuning` after `advance` and before the tick loop. That calls `poll`, and a true result clears `tuning_dirty`. The walk step passes `&ctx.tuning.values.ground` to `tick`. With `parkour` off, the overlay draws `NoTune`. Desktop `modules/app.md` matched before this paragraph. Desktop was not edited.

R-033 moves `step_frame` to `app/phases.rs` and wraps the phases that already run. `frame` and `tick` are siblings at depth 0. `frame` is several spans because the tick loop sits between them, and performance.md §2.2 sums those spans. `frame.diag` wraps `record_frame`, and when `parkour` is on it also wraps `poll_tuning`. `frame.update` wraps `aim`, and later `game.update`, `finish_frame`, and `frame_camera`. `tick` wraps each tick. `Input::latch` still opens `input.latch`. `tick.pre` wraps `store_prev` and `fixed_update`. The test game opens `parkour.tick` in `walk::step`, so that span nests under `tick.pre`. `frame.events` wraps window translation, including a `RedrawRequested` that translates to nothing, and it wraps a raw mouse event. `render.encode` wraps `renderer.draw`. After the draw, `frame.diag` records GPU creations, overflow drops, and debug lines. Extract and `load_lines` stay inside `frame` with no child name. `physics.queries`, `tick.post`, `frame.audio`, and `frame.fx` do not run, so they are not opened. `ui.draw` stays inside `DebugUi::draw` and is absent while the overlay is hidden. No new scope name was added. The game forwards feature `tracy` to the engine. It is not a default feature. Desktop `modules/app.md` matched before this paragraph. Desktop was not edited.

R-034 calls `Diagnostics::latch` at the start of the first `frame.diag`, after `record_frame`. Each tick is bracketed, and `TickAllocs` is the allocs during those ticks. After the draw, `frame.diag` also records arena high water, draw calls, instances, and ring percent. `Window::request_redraw` stores a flag. `about_to_wait` presents when that flag is set, because a winit redraw request allocates on macOS. It then polls while another redraw is already pending and waits otherwise. A `RedrawRequested` event reaches egui once, from `present_frame`. Desktop `modules/app.md` matched before this paragraph. Desktop was not edited.

R-041 adds `physics: PhysicsWorld` on `Ctx`, created with `PhysicsWorld::with_capacity` beside the world. `RinneError::Level` carries the message and has no source. `show_debug_overlay` makes the next paint show the overlay. `PanelFlags::LEVEL` stays off. The test game owns the level session and calls `poll_reload` from `Game::update`. The session opens the watch before the read. A watcher report always attempts a reload. The sun copied onto the renderer is the sun stored on the level handle. Desktop `modules/app.md` matched before this paragraph. Desktop was not edited.

## Types
```rust
#[derive(Debug)]
pub enum RinneError {
    Config(ConfigError),
    Asset(AssetError),
    Level(LevelError),
    Render(RenderError),
    #[cfg(feature = "audio")]
    Bank(BankError),
}
// `From` for each wrapped error, so `?` works at startup.
// `From<BankError>` exists only with feature `audio`.
// Also implements `Display` and `std::error::Error`; `main` returns it, and `Termination` needs `Debug`.

pub trait Game: 'static {
    fn init(&mut self, ctx: &mut Ctx) -> Result<(), RinneError>;
    fn fixed_update(&mut self, ctx: &mut Ctx) {}          // once per tick, before engine sim systems
    fn update(&mut self, ctx: &mut Ctx) {}                // once per frame
    fn ui(&mut self, ctx: &mut Ctx, ui: &egui::Context) {}
    fn shutdown(&mut self, ctx: &mut Ctx) {}
}

pub struct Ctx {                       // the only handle games get; no globals
    pub world: World,
    pub assets: Assets,
    pub input: Input,
    pub physics: PhysicsWorld,
    pub render: RenderApi,             // camera, sun, debug draw; never wgpu types
    pub audio: Audio,                  // no-op stub without feature "audio"
    pub time: Time,
    pub config: EngineConfig,
    pub diag: Diagnostics,
    pub mem: Arenas,                   // tick + frame bump arenas, reset at the start of each tick / frame (mem.md)
    pub events: MoveEvents,            // movement events of this frame's ticks; cleared after audio/animation consumed them
}

pub fn run<G: Game>(config: EngineConfig, game: G) -> Result<(), RinneError>;
```

## Responsibilities
- Owns the winit `ApplicationHandler`, the accumulator, and the phase order (engine.md D2).
- Fills `egui::RawInput` from those winit events for `Game::ui`.
- Engine sim systems per tick, fixed order: `mem.tick.begin()` → `world::store_prev` → `input::latch` → `game.fixed_update` → `parkour::tick_all` → `physics::sync_sensors`. Events accumulate in `ctx.events` across the frame's ticks (cap 128, overflow counted).
- Per frame: `mem.frame.begin()` → `game.update` → `camera::update` → `animation::advance` → `audio::sync` → `ctx.events.clear()` → `assets::poll_reload` → `world::propagate_transforms` → `render::extract` (into the reused `RenderFrame`) → `render::draw` → end-of-frame flush (command buffer, deferred unloads).

## Invariants
- Systems are plain functions; order lives in one function you can read top to bottom. Glue (`tick_all`) takes `&mut Ctx`; hot systems take only the fields they use (`&mut Character, &Tunables, &mut Queries`).
- Nothing in a tick reads frame time.
- A panic in `Game` propagates; no catch-unwind magic.

## Left out
Plugins, schedules, parallel systems, multiple windows, `Box<dyn Game>` (generic is enough).

## Performance & memory
- **Hot path:** the phase loop itself (one tick + one frame per 8.33 ms): it owns the CPU total of 2.39 ms (cap 3.0 ms) from performance.md §2.2.
- **Allocation policy:** Ctx is built once in run(); Ctx::new pre-sizes every pool, arena, ring and Scratch from EngineConfig.budgets, then runs a warm-up (240 ticks, 60 frames, flagged in the overlay). After warm-up the allocation gates are armed: 0 per tick, 0 per frame outside the Wgpu/Ui/Audio tags. No Box<dyn Game> (generic), no per-frame closures that capture by Box.
- **Data layout:** Ctx fields are separate owners so systems can borrow them disjointly (performance.md O5). ctx.mem holds the two arenas; ctx.events is a fixed 128-slot buffer.
- **Budget share:** this module adds nothing itself; it enforces the table: each phase is wrapped in scope!, and the overlay marks a row red when over budget.
- **Measured by:** scopes tick, frame and each row's scope name; Counter::CpuFrameMs / CpuTickMs; tier-1 zero-alloc harness; R-084 and R-102 record the measured table.
