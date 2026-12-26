//! Per-thread allocation counts and profiling scopes.
//!
//! One `const` thread-local holds the counters and has no destructor, so
//! recording an allocation does not allocate.

mod alloc;
mod budget;
mod rss;
mod scope;

pub use alloc::{
    AllocStats, AllocTag, CountingAlloc, NoAllocGuard, alloc_scope, testing, thread_stats,
};
pub use budget::BudgetRow;
#[cfg(test)]
pub(crate) use rss::bytes as resident_bytes;
#[cfg(any(debug_assertions, test))]
pub(crate) use scope::now_ns;
pub(crate) use scope::scope as latch_scope;
pub use scope::{Diagnostics, GpuTimings, Ring, ScopeGuard, SpanRec, SpanRing};

#[cfg(feature = "tracy")]
pub use scope::tracy_span;

/// Counter index into [`Diagnostics::counters`].
#[derive(Copy, Clone, Debug)]
#[repr(u8)]
pub enum Counter {
    CpuFrameMs = 0,
    CpuTickMs = 1,
    GpuFrameMs = 2,
    TickAllocs = 3,
    FrameAllocsOurs = 4,
    FrameAllocsWgpu = 5,
    FrameAllocsUi = 6,
    AudioAllocs = 7,
    QueriesPerTick = 8,
    WallFollowRays = 9,
    FxDust = 10,
    FxTrailSegs = 11,
    FxOverflow = 12,
    DrawCalls = 13,
    Instances = 14,
    DebugLines = 15,
    GpuCreations = 16,
    ArenaTickHigh = 17,
    ArenaFrameHigh = 18,
    RingUsedPct = 19,
    CpuAssetBytes = 20,
    GpuAssetBytes = 21,
    Rss = 22,
    OverflowDrops = 23,
}

impl Counter {
    pub const COUNT: usize = 24;
}

const _: () = assert!(Counter::OverflowDrops as usize + 1 == Counter::COUNT);

const SCOPE_NAMES: &[&str] = &[
    "input.latch",
    "tick.pre",
    "parkour.tick",
    "physics.queries",
    "tick.post",
    "tick",
    "frame.events",
    "frame.update",
    "frame.audio",
    "render.encode",
    "ui.draw",
    "frame.diag",
    "frame.fx",
    "frame",
];

#[doc(hidden)]
pub const fn assert_scope_name(name: &str) {
    let mut index = 0;
    while index < SCOPE_NAMES.len() {
        if same_name(name, SCOPE_NAMES[index]) {
            return;
        }
        index += 1;
    }
    panic!("unknown scope name");
}

const fn same_name(left: &str, right: &str) -> bool {
    let left = left.as_bytes();
    let right = right.as_bytes();
    if left.len() != right.len() {
        return false;
    }
    let mut index = 0;
    while index < left.len() {
        if left[index] != right[index] {
            return false;
        }
        index += 1;
    }
    true
}
