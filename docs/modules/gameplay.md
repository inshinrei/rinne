# module: gameplay layer (scripting)

Layer game crate. Depends on: rinne, tracing-subscriber. Status: APPROVED 2026-12-14 (see decisions.md). Signatures are sketches (no bodies).


Decision D20: **Rust only**. No VM.
```rust
// games/test-a16277/src/main.rs
struct TestRange { player: Entity, level: LevelHandle, bank: MovementSoundBank, ui: DebugUi }
impl rinne::Game for TestRange {
    fn init(&mut self, ctx: &mut Ctx) -> Result<(), RinneError>;     // load config/level/tuning, spawn player + camera
    fn fixed_update(&mut self, ctx: &mut Ctx);                   // reset/kill-volume/zone triggers
    fn update(&mut self, ctx: &mut Ctx);                         // sounds from events, hot reload reactions
    fn ui(&mut self, ctx: &mut Ctx, e: &egui::Context);          // DebugUi + HUD
}
fn main() -> Result<(), rinne::RinneError> {
    let loaded = rinne::config::EngineConfig::load_or_create(&config_path()?)?; // rinne.ron beside the executable, or $RINNE_CONFIG; a load error is before the subscriber; main prints it and exits 1. A permission failure on the first write is a warning: main prints it and continues with the defaults. A missing directory is an error.
    if let Some(warning) = &loaded.warning { eprintln!("{warning}"); }
    init_logging(&loaded.config.log_filter); // tracing-subscriber, this binary only. RUST_LOG overrides.
    rinne::run(loaded.config, TestRange::default())
}
fn init_logging(default: &str); // fmt + env-filter, writes to stderr; colour only when stderr is a terminal. RUST_LOG overrides `default`; an unset, empty, blank or invalid RUST_LOG uses `default` (the config's `log_filter`; an empty, blank or invalid `log_filter` prints a message and uses `info`). Not an engine function. Called as init_logging(&loaded.config.log_filter) since R-004.
```
- Gameplay code = plain functions over `Ctx`. Zone triggers come from `physics::Sensor::Zone(id)`.
- Iteration speed comes from data hot reload (level, tuning, bindings, shaders).
## Alternatives kept on file
Lua (mlua), Rhai, dylib hot reload — see engine.md D20. Seam if ever needed: a `ScriptHost` called from `fixed_update`.

## Performance & memory
- **Hot path:** fixed_update (per tick), update (per frame), ui (per frame, only when visible). Game code follows the same rules as engine code (performance.md §3.2, §5): no allocation, no clone of owning data, no Box<dyn>.
- **Allocation policy:** TestRange pre-allocates in init (level, player, camera, bank). Zone triggers use sensor ids and a fixed [ZoneState; 16]; labels are &'static str or interned ids; the lap timer prints through the HUD's ArrayString. fixed_update runs inside the zero-alloc tick gate.
- **Data layout:** game state is a plain struct (TestRange) plus ECS components from the engine; no Resources lookups per tick.
- **Budget share:** T2 = 0.04 ms per tick for engine pre-work plus game.fixed_update; F2 holds game.update.
- **Measured by:** scopes tick.pre and frame.update; the scenario harness runs the real fixed_update through the headless Sim where possible; the review checklist (performance.md §8) applies to game code.
