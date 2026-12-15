# module: diag (logging, profiling, diagnostics)

Layer L0. Depends on: tracing, rust_tracy_client (feature tracy), mem. Status: APPROVED 2026-12-14 (see decisions.md). Signatures are sketches (no bodies). Allocation accounting implemented by R-006 (main `6102588`, PR #8) and profiling scopes by R-008 (PR #10); those parts of the sketch are the shipped API. The game binary, not this crate, depends on tracing-subscriber and installs it before `rinne::run`.


## Types
~~~rust
#[derive(Copy, Clone)] #[repr(u8)]
pub enum Counter { CpuFrameMs, CpuTickMs, GpuFrameMs, TickAllocs, FrameAllocsOurs, FrameAllocsWgpu, FrameAllocsUi, AudioAllocs,
                   QueriesPerTick, WallFollowRays, FxDust, FxTrailSegs, FxOverflow, DrawCalls, Instances, DebugLines, GpuCreations, ArenaTickHigh, ArenaFrameHigh, RingUsedPct,
                   CpuAssetBytes, GpuAssetBytes, Rss, OverflowDrops /* ... */ }
impl Counter { pub const COUNT: usize; }

pub struct Diagnostics { pub frame_times: Ring<f32, 8192>, pub tick_times: Ring<f32, 8192>,      // 8192 frames = 68 s at 120 Hz (S4 needs 60 s p99)
                         pub counters: [f64; Counter::COUNT], pub gpu: GpuTimings }   // spans and sort_scratch are private. !Send
impl Diagnostics {
    pub fn record_frame(&mut self, dt: f32);
    pub fn set(&mut self, c: Counter, v: f64);        // enum index, no strings
    pub fn percentile(&mut self, p: f32) -> f32;       // index round((n - 1) * p) via select_nth on sort_scratch: no allocation. Empty ring returns 0
    pub fn span_len(&self) -> usize;
    pub fn span(&self, oldest_index: usize) -> Option<SpanRec>;
}
// scope! writes into the Diagnostics most recently created on this thread. A 33rd open scope panics.

/// Fixed overwrite ring. Index 0 is the oldest sample. Generic over T and N.
pub struct Ring<T, const N: usize>;
/// Fixed ring of finished scopes; read through Diagnostics::span. Private. 4,096 SpanRecs.
pub struct SpanRing;
pub struct SpanRec { pub name: &'static str, pub start_ns: u64, pub end_ns: u64, pub depth: u8 }
pub struct GpuTimings { pub pass_ms: [f32; 8], pub valid: bool }                  // valid is false until a later task writes timestamp queries

/// ≤ 50 ns on aarch64 macOS. Records into the Diagnostics on this thread and, with feature "tracy", opens a Tracy zone. Not a tracing span.
/// Two scope! in one block nest. Siblings go in separate blocks. ScopeGuard::new(name), or new(name, zone) with tracy. The macro is the supported entry.
#[macro_export] macro_rules! scope { ($name:literal) => { let _s = $crate::diag::ScopeGuard::new($name); } }

// --- allocation accounting (R-006, shipped on main 6102588). Always compiled; the `alloc-count` feature gates which binaries install CountingAlloc ---
/// Forwards to `System` and counts the calling thread. A binary installs it with `#[global_allocator]`.
/// The `alloc-count` feature does not gate this type; it gates which binaries install it.
/// `alloc`, `alloc_zeroed`, `dealloc` and `realloc` are forwarded to `System` (so `alloc_zeroed` keeps the OS zeroed pages).
pub struct CountingAlloc;                              // unsafe impl GlobalAlloc; const thread-local counters (no lazy init, no destructor)
/// Counts for one tag on one thread.
/// `bytes` sums the requested size of alloc and realloc, not bytes still live. Dealloc leaves it unchanged.
#[derive(Copy, Clone, Debug, Default)] pub struct AllocStats { pub allocs: u64, pub deallocs: u64, pub reallocs: u64, pub bytes: u64 }
/// Who an allocation is charged to.
#[derive(Copy, Clone, Debug, PartialEq, Eq)] #[repr(u8)] pub enum AllocTag { Ours = 0, Wgpu = 1, Ui = 2, Audio = 3 }   // size 1, asserted
pub fn alloc_scope<R>(tag: AllocTag, f: impl FnOnce() -> R) -> R;                 // attributes allocations inside f to tag, then restores the previous tag (also when f panics)
pub fn thread_stats(tag: AllocTag) -> AllocStats;                                  // running totals for this thread; no total across tags and no reset yet
/// Arms this thread until drop. `#[must_use = "the guard disarms when dropped"]`. Not `Send` (compile_fail doctest pinned to E0277): it arms one thread's counters.
/// Any alloc, alloc_zeroed, dealloc or realloc while armed counts as a violation.
/// Drop disarms first, then panics `<label>: allocation while the guard was armed` when the count moved, unless this thread is already panicking.
/// Nested guards: if an inner guard saw a violation, its drop sets the depth to 0, which disarms the outer guard too (deferred, see R-046).
/// `RINNE_ALLOC_TRAP=1` (exactly "1", read with `getenv`, cached) aborts at the allocation instead of waiting for drop;
/// on unix it first writes `rinne: alloc while NoAllocGuard armed\n` to stderr with `write(2)`. Non-unix builds abort without the line.
pub struct NoAllocGuard { label: &'static str, start: u64, _thread: PhantomData<*const ()> }
impl NoAllocGuard { pub fn new(label: &'static str) -> Self; }
pub mod testing { pub fn assert_zero_alloc(label: &'static str, warmup: u32, measured: u32, mut f: impl FnMut()); }   // runs f warmup times, then measured times under a guard; tooling wraps it for Sim (R-046)
~~~

## Responsibilities
- `tracing` for logs, on cold paths. The engine crate does not depend on `tracing-subscriber`. Phase and system timing uses `scope!` (SpanRing + optional Tracy), not tracing spans: a subscriber with a formatting layer allocates per span (performance.md §7.4).
- `tracy` feature: zones stream to Tracy. Off by default. The first use of each `scope!` call site allocates the Tracy location once; later uses of that site do not. A zero-alloc harness warms every site first (R-046). `CountingAlloc` and its types are always compiled and do nothing until a binary installs `CountingAlloc` with `#[global_allocator]`. The `alloc-count` feature (off by default) only decides installation: the test game installs it under `--features alloc-count`, and `crates/rinne/tests/alloc_count.rs` always installs it.
- In-game: frame-time graph, p50/p99, ticks/frame, CPU rows vs budget, GPU pass times, allocs by tag, query count/tick, draw calls, arena high-water, RSS (shown by `ui`).

## Performance & memory
- **Hot path:** `scope!` (twice per system per tick/frame, ~30 scopes per frame), `Diagnostics::set`, `record_frame`.
- **Allocation policy:** zero. Rings, counters and the sort scratch are allocated once in `Diagnostics::new`. Counters are an enum-indexed array, not a map (a map allocates on first insert and compares strings per update). The counting allocator keeps its counters in `const` thread-locals (no lazy init, so it never allocates), and costs two thread-local increments per allocation.
- **Data layout:** `SpanRec` is 40 B on 64-bit (`&'static str` plus two `u64`s plus a `u8`). 4,096 records are 160 KiB. The frame and tick rings are 32 KiB each. Counters are 24 × 8 = 192 B. The earlier 32 B and 160 B figures do not fit these fields. A `u8` name id and a `u32` duration would be 16 B per record. About 60 records per frame is 2.4 KB of writes, so measure before shrinking it. Everything is flat arrays.
- **Budget share:** F8 = 0.04 ms per frame (0.5 %) including scopes (≤ 50 ns on aarch64 macOS × ~30 = 1.5 µs).
- **Measured by:** bench `scope_overhead` (≤ 50 ns on aarch64 macOS), test that `scope!` and `set` run under `NoAllocGuard`, overlay shows its own cost (scope `frame.diag`).

## Left out
Crash reporting, telemetry, GPU counters beyond pass timestamps (Xcode captures cover the rest).
