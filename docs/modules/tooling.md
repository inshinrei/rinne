# module: tooling (editor-less workflow, replay, scenarios)

Layer L4. Depends on: input, character, level, config. Status: APPROVED 2026-12-14 (see decisions.md); **0.4: `Sim` and `Replay` are generic over the MoveSet (`Sim<M: MoveSet>`) and store the active profile name + hash.** Signatures are sketches (no bodies).


## Types
```rust
#[derive(Serialize, Deserialize)] pub struct Replay { pub version: u32, pub tick_hz: u32, pub level: String, pub tuning: Tunables,
                                                       pub start: Spawn, pub frames: Vec<InputFrame> }
pub struct Recorder { frames: Vec<InputFrame> }   impl Recorder { pub fn with_capacity(ticks: usize) -> Self; /* 10 min at 120 Hz = 72,000 frames = 2.7 MiB */ pub fn push(&mut self, f: InputFrame); pub fn finish(self, meta: ReplayMeta) -> Replay; }
pub struct Player { replay: Replay, cursor: usize } impl Player { pub fn next(&mut self) -> Option<InputFrame>; }

/// Headless: no window, no GPU. Used by cargo test.
pub struct Sim { /* 0.4: Sim<M: MoveSet = ParkourSet> */ pub physics: PhysicsWorld, pub character: Character /* Controller<M> */, pub tun: Tunables /* + Profile<M::Tun> */, pub tick_hz: u32, pub events: MoveEvents, pub trace: Vec<TraceRow> /* pre-reserved: Sim::with_trace_capacity */, pub scratch: QueryScratch }
impl Sim {
    pub fn from_level(desc: &LevelDesc, spawn: Spawn, tun: Tunables, tick_hz: u32) -> Self;
    pub fn step(&mut self, input: InputFrame);
    pub fn run_script(&mut self, script: &[ScriptStep]) -> &[TraceRow];
}
pub enum ScriptStep { Hold { move_axis: Vec2, actions: ActionSet, ticks: u32 }, Press(Action), Wait(u32), Look(f32) }
pub struct TraceRow { pub tick: u64, pub pos: Vec3, pub vel: Vec3, pub mode: ModeTag }
/// FNV-1a 64 over the f32 bit patterns and tags: stable across Rust versions (DefaultHasher is not guaranteed to be). Used by S3/S10.
pub fn trace_hash(rows: &[TraceRow]) -> u64;

pub mod testing {   // feature "dev"; used by cargo test and benches
    /// Warm up, then run the script with NoAllocGuard armed. Fails on any allocation or any Scratch/Vec capacity change (capacity-freeze check).
    pub fn assert_zero_alloc_ticks(sim: &mut Sim, script: &[ScriptStep], warmup_ticks: u32, measured_ticks: u32);
}
```
## CLI flags (test game)
`--level <path>` · `--zone <name>` (spawn there) · `--record <file>` · `--replay <file>` · `--tick-hz <n>` · `--headless-replay <file>` (prints final hash; determinism check).

## Scenario tests (`tests/moves.rs` in rinne)
One per move, built from small inline `LevelDesc`s: e.g. "sprint 2 s at a 1.0 m box, press jump → TraversalStart{Vault} within 3 ticks, ends Grounded beyond box". Each runs at 60 and 120 Hz. Determinism test: same replay twice → identical trace hash.

## Left out
Editor, gizmo-based level editing, asset browser, CI perf gates (manual for now).

## Performance & memory
- **Hot path:** Sim::step (one parkour tick, same code as the game), Recorder::push, Player::next. The scenario and bot runs execute millions of ticks, so Sim must be as lean as the game tick.
- **Allocation policy:** Sim::step allocates nothing (events in MoveEvents, queries through its QueryScratch); trace and recorder buffers are pre-reserved (with_trace_capacity, Recorder::with_capacity) and a trace that would outgrow its capacity stops recording with a counter. Replay load and level build allocate (cold). assert_zero_alloc_ticks is the one entry point for the zero-alloc gate and is called by every scenario in tests/moves.rs and by the 10-minute bot (S8).
- **Data layout:** TraceRow 48 B, InputFrame 40 B, both Copy and contiguous; the replay file is a flat array of InputFrame (header format decided in R-073; the in-memory form is fixed).
- **Budget share:** n/a at runtime; test budget: a 10-minute simulated bot (72,000 ticks) finishes in <= 10 s in release (about 0.14 ms per tick including queries, target).
- **Measured by:** tier-1 gates (alloc, capacity-freeze, query counts per scenario vs perf/baseline.ron), criterion benches use Sim::step on the range, the trace_hash determinism test (S3).
