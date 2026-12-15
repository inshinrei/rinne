# module: diag (logging, profiling, diagnostics)

Layer L0. Depends on: tracing, rust_tracy_client (feature tracy), mem. Status: APPROVED 2026-12-14 (see decisions.md). Signatures are sketches (no bodies). The game binary, not this crate, depends on tracing-subscriber and installs it before `rinne::run`.


## Types
~~~rust
#[derive(Copy, Clone)] #[repr(u8)]
pub enum Counter { CpuFrameMs, CpuTickMs, GpuFrameMs, TickAllocs, FrameAllocsOurs, FrameAllocsWgpu, FrameAllocsUi, AudioAllocs,
                   QueriesPerTick, WallFollowRays, FxDust, FxTrailSegs, FxOverflow, DrawCalls, Instances, DebugLines, GpuCreations, ArenaTickHigh, ArenaFrameHigh, RingUsedPct,
                   CpuAssetBytes, GpuAssetBytes, Rss, OverflowDrops /* ... */ }
impl Counter { pub const COUNT: usize; }

pub struct Diagnostics { pub frame_times: Ring<f32, 8192>, pub tick_times: Ring<f32, 8192>,      // 8192 frames = 68 s at 120 Hz (S4 needs 60 s p99)
                         pub counters: [f64; Counter::COUNT], pub spans: SpanRing, pub gpu: GpuTimings, sort_scratch: Box<[f32; 8192]> }
impl Diagnostics {
    pub fn record_frame(&mut self, dt: f32);
    pub fn set(&mut self, c: Counter, v: f64);        // enum index, no strings
    pub fn percentile(&mut self, p: f32) -> f32;       // select_nth on sort_scratch: no allocation
}

/// Fixed ring of finished scopes; read by the overlay and by CI.
pub struct SpanRing { buf: Box<[SpanRec; 4096]>, head: usize }
pub struct SpanRec { pub name: &'static str, pub start_ns: u64, pub end_ns: u64, pub depth: u8 }
pub struct GpuTimings { pub pass_ms: [f32; 8], pub valid: bool }                  // from timestamp queries, 2-3 frames late

/// ≤ 50 ns. Records into SpanRing and, with feature "tracy", opens a Tracy zone. Not a tracing span.
#[macro_export] macro_rules! scope { ($name:literal) => { let _s = $crate::diag::ScopeGuard::new($name); } }

// --- allocation accounting (R-006, shipped). The types are always compiled; the `alloc-count` feature gates which binaries install CountingAlloc ---
pub struct CountingAlloc;                              // unsafe impl GlobalAlloc: wraps System; const thread-local counters
#[derive(Copy, Clone, Debug, Default)] pub struct AllocStats { pub allocs: u64, pub deallocs: u64, pub reallocs: u64, pub bytes: u64 }
#[derive(Copy, Clone, Debug, PartialEq, Eq)] #[repr(u8)] pub enum AllocTag { Ours = 0, Wgpu = 1, Ui = 2, Audio = 3 }
pub fn alloc_scope<R>(tag: AllocTag, f: impl FnOnce() -> R) -> R;                 // attributes allocations inside f to tag
pub fn thread_stats(tag: AllocTag) -> AllocStats;
pub struct NoAllocGuard { /* arms this thread, !Send; any alloc, dealloc or realloc while armed counts; Drop panics with the label when the count moved (not while already panicking); RINNE_ALLOC_TRAP=1 (exactly "1") aborts at the allocation site */ }
impl NoAllocGuard { pub fn new(label: &'static str) -> Self; }
pub mod testing { pub fn assert_zero_alloc(label: &'static str, warmup: u32, measured: u32, f: impl FnMut()); }   // generic closure form (R-006); tooling wraps it for Sim (R-046)
~~~

## Responsibilities
- `tracing` for logs, on cold paths. The engine crate does not depend on `tracing-subscriber`. Phase and system timing uses `scope!` (SpanRing + optional Tracy), not tracing spans: a subscriber with a formatting layer allocates per span (performance.md §7.4).
- `tracy` feature: zones stream to Tracy. Off by default. `alloc-count` feature: counting allocator, installed by each binary with `#[global_allocator]`.
- In-game: frame-time graph, p50/p99, ticks/frame, CPU rows vs budget, GPU pass times, allocs by tag, query count/tick, draw calls, arena high-water, RSS (shown by `ui`).

## Performance & memory
- **Hot path:** `scope!` (twice per system per tick/frame, ~30 scopes per frame), `Diagnostics::set`, `record_frame`.
- **Allocation policy:** zero. Rings, counters and the sort scratch are allocated once in `Diagnostics::new`. Counters are an enum-indexed array, not a map (a map allocates on first insert and compares strings per update). The counting allocator keeps its counters in `const` thread-locals (no lazy init, so it never allocates), and costs two thread-local increments per allocation.
- **Data layout:** `SpanRec` 32 B × 4,096 = 128 KiB; rings 32 KiB each; counters 160 B. Everything is flat arrays.
- **Budget share:** F8 = 0.04 ms per frame (0.5 %) including scopes (≤ 50 ns × ~30 = 1.5 µs).
- **Measured by:** bench `scope_overhead` (≤ 50 ns), test that `scope!` and `set` run under `NoAllocGuard`, overlay shows its own cost (scope `frame.diag`).

## Left out
Crash reporting, telemetry, GPU counters beyond pass timestamps (Xcode captures cover the rest).
