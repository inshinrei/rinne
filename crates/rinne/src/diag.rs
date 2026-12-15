//! Per-thread allocation counts and profiling scopes.
//!
//! One `const` thread-local holds the counters and has no destructor, so
//! recording an allocation does not allocate.

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::{Cell, UnsafeCell};
use std::ffi::c_char;
use std::marker::PhantomData;
use std::ptr::NonNull;
use std::sync::atomic::{AtomicU8, Ordering};

/// Forwards to [`System`] and counts the calling thread.
///
/// A binary installs it with `#[global_allocator]`. The `alloc-count` feature
/// does not gate this type. It gates which binaries install it.
pub struct CountingAlloc;

unsafe impl GlobalAlloc for CountingAlloc {
    #[inline]
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        record(Event::Alloc, layout.size() as u64);
        unsafe { System.alloc(layout) }
    }

    #[inline]
    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        record(Event::Alloc, layout.size() as u64);
        unsafe { System.alloc_zeroed(layout) }
    }

    #[inline]
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        record(Event::Dealloc, 0);
        unsafe { System.dealloc(ptr, layout) }
    }

    #[inline]
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        record(Event::Realloc, new_size as u64);
        unsafe { System.realloc(ptr, layout, new_size) }
    }
}

/// Counts for one tag on one thread.
///
/// `bytes` sums the requested size of alloc and realloc, not bytes still live.
/// Dealloc leaves it unchanged.
#[derive(Copy, Clone, Debug, Default)]
pub struct AllocStats {
    pub allocs: u64,
    pub deallocs: u64,
    pub reallocs: u64,
    pub bytes: u64,
}

/// Who an allocation is charged to.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum AllocTag {
    Ours = 0,
    Wgpu = 1,
    Ui = 2,
    Audio = 3,
}

const _: () = {
    assert!(std::mem::size_of::<AllocTag>() == 1);
    assert!(AllocTag::Ours as u8 == 0);
    assert!(AllocTag::Wgpu as u8 == 1);
    assert!(AllocTag::Ui as u8 == 2);
    assert!(AllocTag::Audio as u8 == 3);
};

/// Attributes allocations inside `f` to `tag`, then restores the previous tag.
///
/// A panic inside `f` still restores the previous tag.
pub fn alloc_scope<R>(tag: AllocTag, f: impl FnOnce() -> R) -> R {
    let previous = THREAD.with(|thread| thread.tag.replace(tag));
    let _restore = RestoreTag(previous);
    f()
}

pub fn thread_stats(tag: AllocTag) -> AllocStats {
    THREAD.with(|thread| {
        let counts = &thread.by_tag[tag as usize];
        AllocStats {
            allocs: counts.allocs.get(),
            deallocs: counts.deallocs.get(),
            reallocs: counts.reallocs.get(),
            bytes: counts.bytes.get(),
        }
    })
}

/// Arms this thread until drop.
///
/// Drop panics with `label` when alloc, dealloc, or realloc ran while the guard
/// was armed, unless this thread is already panicking. Drop disarms first.
/// `panic!` allocates, and that allocation must not count and must not abort.
///
/// `RINNE_ALLOC_TRAP=1` writes `rinne: alloc while NoAllocGuard armed` to stderr
/// and aborts at the allocation instead of waiting for drop.
///
/// The guard arms one thread's counters, so it is not `Send`:
///
/// ```compile_fail,E0277
/// fn send<T: Send>(_: T) {}
/// send(rinne::diag::NoAllocGuard::new("x"));
/// ```
#[must_use = "the guard disarms when dropped"]
pub struct NoAllocGuard {
    label: &'static str,
    start: u64,
    _thread: PhantomData<*const ()>,
}

impl NoAllocGuard {
    pub fn new(label: &'static str) -> Self {
        let start = THREAD.with(|thread| {
            thread.guard.set(thread.guard.get().saturating_add(1));
            thread.violations.get()
        });
        Self {
            label,
            start,
            _thread: PhantomData,
        }
    }
}

impl Drop for NoAllocGuard {
    fn drop(&mut self) {
        let moved = THREAD.with(|thread| {
            thread.guard.set(thread.guard.get().saturating_sub(1));
            let moved = thread.violations.get() != self.start;
            if moved {
                thread.guard.set(0);
            }
            moved
        });
        if moved && !std::thread::panicking() {
            panic!("{}: allocation while the guard was armed", self.label);
        }
    }
}

pub mod testing {
    /// Runs `f` `warmup` times, then runs `f` `measured` times with a guard armed.
    pub fn assert_zero_alloc(label: &'static str, warmup: u32, measured: u32, mut f: impl FnMut()) {
        for _ in 0..warmup {
            f();
        }
        let _guard = super::NoAllocGuard::new(label);
        for _ in 0..measured {
            f();
        }
    }
}

struct RestoreTag(AllocTag);

impl Drop for RestoreTag {
    fn drop(&mut self) {
        THREAD.with(|thread| thread.tag.set(self.0));
    }
}

struct TagCounts {
    allocs: Cell<u64>,
    deallocs: Cell<u64>,
    reallocs: Cell<u64>,
    bytes: Cell<u64>,
}

impl TagCounts {
    const fn new() -> Self {
        Self {
            allocs: Cell::new(0),
            deallocs: Cell::new(0),
            reallocs: Cell::new(0),
            bytes: Cell::new(0),
        }
    }
}

struct ThreadAlloc {
    by_tag: [TagCounts; 4],
    tag: Cell<AllocTag>,
    guard: Cell<u32>,
    violations: Cell<u64>,
}

impl ThreadAlloc {
    const fn new() -> Self {
        Self {
            by_tag: [
                TagCounts::new(),
                TagCounts::new(),
                TagCounts::new(),
                TagCounts::new(),
            ],
            tag: Cell::new(AllocTag::Ours),
            guard: Cell::new(0),
            violations: Cell::new(0),
        }
    }
}

const _: () = assert!(!std::mem::needs_drop::<ThreadAlloc>());

thread_local! {
    static THREAD: ThreadAlloc = const { ThreadAlloc::new() };
}

enum Event {
    Alloc,
    Dealloc,
    Realloc,
}

#[inline]
fn record(event: Event, bytes: u64) {
    THREAD.with(|thread| {
        let counts = &thread.by_tag[thread.tag.get() as usize];
        match event {
            Event::Alloc => {
                counts.allocs.set(counts.allocs.get().wrapping_add(1));
                counts.bytes.set(counts.bytes.get().wrapping_add(bytes));
            }
            Event::Dealloc => {
                counts.deallocs.set(counts.deallocs.get().wrapping_add(1));
            }
            Event::Realloc => {
                counts.reallocs.set(counts.reallocs.get().wrapping_add(1));
                counts.bytes.set(counts.bytes.get().wrapping_add(bytes));
            }
        }
        if thread.guard.get() > 0 {
            thread
                .violations
                .set(thread.violations.get().wrapping_add(1));
            if trap_enabled() {
                abort_armed();
            }
        }
    });
}

const TRAP_UNKNOWN: u8 = 0;
const TRAP_OFF: u8 = 1;
const TRAP_ON: u8 = 2;

static TRAP: AtomicU8 = AtomicU8::new(TRAP_UNKNOWN);

unsafe extern "C" {
    fn getenv(name: *const c_char) -> *mut c_char;
    #[cfg(unix)]
    fn write(fd: i32, buf: *const std::ffi::c_void, count: usize) -> isize;
}

fn abort_armed() -> ! {
    // `writeln!` allocates. The allocator cannot call it.
    #[cfg(unix)]
    unsafe {
        let message = b"rinne: alloc while NoAllocGuard armed\n";
        let _ = write(2, message.as_ptr().cast(), message.len());
    }
    std::process::abort();
}

fn trap_enabled() -> bool {
    match TRAP.load(Ordering::Relaxed) {
        TRAP_OFF => false,
        TRAP_ON => true,
        _ => {
            let on = trap_from_env();
            TRAP.store(if on { TRAP_ON } else { TRAP_OFF }, Ordering::Relaxed);
            on
        }
    }
}

fn trap_from_env() -> bool {
    // `std::env::var` allocates. The allocator cannot call it.
    let value = unsafe { getenv(c"RINNE_ALLOC_TRAP".as_ptr()) };
    if value.is_null() {
        return false;
    }
    // SAFETY: a non-null `getenv` result is a C string. Read the second byte only
    // after the first is `1`, so the read stays inside the string.
    unsafe {
        if *value != b'1' as c_char {
            return false;
        }
        *value.add(1) == 0
    }
}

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

/// Fixed overwrite ring. Index 0 is the oldest sample.
///
/// The body is allocated once and never moves. The ring owns it through a raw
/// pointer, not a `Box`, because `scope!` keeps a second raw pointer to the
/// span ring's body. Moving a `Box` asserts it is unique and invalidates that
/// pointer.
pub struct Ring<T, const N: usize> {
    body: NonNull<RingBody<T, N>>,
    _owns: PhantomData<RingBody<T, N>>,
}

struct RingBody<T, const N: usize> {
    head: usize,
    len: usize,
    buf: Box<[T; N]>,
}

// SAFETY: the ring owns its body exclusively, like a `Box`.
unsafe impl<T: Send, const N: usize> Send for Ring<T, N> {}
// SAFETY: shared access only reads the body.
unsafe impl<T: Sync, const N: usize> Sync for Ring<T, N> {}

impl<T, const N: usize> Drop for Ring<T, N> {
    fn drop(&mut self) {
        // SAFETY: `body` came from `Box::leak` in `Ring::new` and is freed once.
        drop(unsafe { Box::from_raw(self.body.as_ptr()) });
    }
}

impl<T: Copy, const N: usize> Ring<T, N> {
    fn new(fill: T) -> Self {
        let body = Box::new(RingBody {
            head: 0,
            len: 0,
            buf: boxed_array(fill),
        });
        Self {
            body: NonNull::from(Box::leak(body)),
            _owns: PhantomData,
        }
    }

    fn body(&self) -> &RingBody<T, N> {
        // SAFETY: `body` is live until drop, and `&self` rules out a writer.
        unsafe { self.body.as_ref() }
    }

    fn body_mut(&mut self) -> &mut RingBody<T, N> {
        // SAFETY: `body` is live until drop, and `&mut self` is exclusive.
        unsafe { self.body.as_mut() }
    }

    pub fn len(&self) -> usize {
        self.body().len
    }

    pub fn is_empty(&self) -> bool {
        self.body().len == 0
    }

    pub fn get(&self, oldest_index: usize) -> Option<T> {
        if oldest_index >= self.body().len {
            return None;
        }
        Some(self.sample(self.oldest_start(), oldest_index))
    }

    #[inline]
    pub fn push(&mut self, value: T) {
        self.body_mut().push(value);
    }

    fn oldest_start(&self) -> usize {
        if self.body().len == N {
            self.body().head
        } else {
            0
        }
    }

    fn sample(&self, start: usize, offset: usize) -> T {
        self.body().buf[(start + offset) % N]
    }
}

impl<T: Copy, const N: usize> RingBody<T, N> {
    #[inline]
    fn push(&mut self, value: T) {
        self.buf[self.head] = value;
        self.head += 1;
        if self.head == N {
            self.head = 0;
        }
        if self.len < N {
            self.len += 1;
        }
    }
}

#[derive(Copy, Clone, Debug)]
pub struct SpanRec {
    pub name: &'static str,
    pub start_ns: u64,
    pub end_ns: u64,
    pub depth: u8,
}

#[cfg(target_pointer_width = "64")]
const _: () = assert!(std::mem::size_of::<SpanRec>() == 40);

const EMPTY_SPAN: SpanRec = SpanRec {
    name: "",
    start_ns: 0,
    end_ns: 0,
    depth: 0,
};

pub struct SpanRing {
    records: Ring<SpanRec, 4096>,
}

impl SpanRing {
    fn new() -> Self {
        Self {
            records: Ring::new(EMPTY_SPAN),
        }
    }

    fn len(&self) -> usize {
        self.records.len()
    }

    fn get(&self, oldest_index: usize) -> Option<SpanRec> {
        self.records.get(oldest_index)
    }

    fn body_ptr(&mut self) -> *mut RingBody<SpanRec, 4096> {
        self.records.body.as_ptr()
    }
}

/// GPU pass times. `valid` is false.
pub struct GpuTimings {
    pub pass_ms: [f32; 8],
    pub valid: bool,
}

/// Frame diagnostics for this thread.
///
/// `scope!` records into the `Diagnostics` most recently created on the calling
/// thread. Drop disconnects that pointer only when it still points here.
pub struct Diagnostics {
    pub frame_times: Ring<f32, 8192>,
    pub tick_times: Ring<f32, 8192>,
    pub counters: [f64; Counter::COUNT],
    spans: UnsafeCell<SpanRing>,
    pub gpu: GpuTimings,
    sort_scratch: Box<[f32; 8192]>,
    _thread: PhantomData<*const ()>,
}

impl Diagnostics {
    pub fn new() -> Self {
        let mut spans = UnsafeCell::new(SpanRing::new());
        let ptr = spans.get_mut().body_ptr();
        install_ring(ptr);
        Self {
            frame_times: Ring::new(0.0),
            tick_times: Ring::new(0.0),
            counters: [0.0; Counter::COUNT],
            spans,
            gpu: GpuTimings {
                pass_ms: [0.0; 8],
                valid: false,
            },
            sort_scratch: boxed_array(0.0),
            _thread: PhantomData,
        }
    }
}

impl Default for Diagnostics {
    fn default() -> Self {
        Self::new()
    }
}

impl Diagnostics {
    pub fn record_frame(&mut self, dt: f32) {
        self.frame_times.push(dt);
    }

    pub fn set(&mut self, counter: Counter, value: f64) {
        self.counters[counter as usize] = value;
    }

    /// The sample at index `round((n - 1) * p)` of the sorted frame times, so `p = 0.5`
    /// of four samples is the third. `p` is a fraction clamped to 0..=1.
    ///
    /// An empty ring returns 0.
    pub fn percentile(&mut self, p: f32) -> f32 {
        let n = self.frame_times.len();
        if n == 0 {
            return 0.0;
        }
        let p = p.clamp(0.0, 1.0);
        let start = self.frame_times.oldest_start();
        for offset in 0..n {
            self.sort_scratch[offset] = self.frame_times.sample(start, offset);
        }
        let rank = (((n - 1) as f32) * p).round() as usize;
        let rank = rank.min(n - 1);
        let (_, value, _) = self.sort_scratch[..n].select_nth_unstable_by(rank, f32::total_cmp);
        *value
    }

    pub fn span_len(&self) -> usize {
        self.span_ring().len()
    }

    pub fn span(&self, oldest_index: usize) -> Option<SpanRec> {
        self.span_ring().get(oldest_index)
    }

    fn span_ring(&self) -> &SpanRing {
        // SAFETY: only this thread writes the ring, and `Diagnostics` is not `Send`.
        // The shared reference does not escape this call.
        unsafe { &*self.spans.get() }
    }
}

impl Drop for Diagnostics {
    fn drop(&mut self) {
        clear_ring(self.spans.get_mut().body_ptr());
    }
}

/// Ends the scope on drop.
///
/// Not `Send`. The open-scope stack belongs to the thread that created the guard.
#[must_use = "the guard ends the scope when dropped"]
pub struct ScopeGuard {
    #[cfg(feature = "tracy")]
    _zone: tracy_client::Span,
    _thread: PhantomData<*const ()>,
}

impl ScopeGuard {
    #[inline]
    pub fn new(name: &'static str, #[cfg(feature = "tracy")] _zone: tracy_client::Span) -> Self {
        open_scope(name);
        Self {
            #[cfg(feature = "tracy")]
            _zone,
            _thread: PhantomData,
        }
    }
}

impl Drop for ScopeGuard {
    #[inline]
    fn drop(&mut self) {
        close_scope();
    }
}

#[cfg(feature = "tracy")]
#[doc(hidden)]
pub fn start_tracy() {
    use std::sync::Once;
    static START: Once = Once::new();
    START.call_once(|| {
        let _started = tracy_client::Client::start();
    });
}

#[cfg(feature = "tracy")]
#[doc(hidden)]
pub use tracy_client::span as tracy_span;

/// Opens a profiling scope until the end of the block.
///
/// Two `scope!` in one block nest, because the guard lives to the end of the
/// block. Siblings go in separate blocks. The name has to be one of the phase
/// names in performance.md section 2.2.
///
/// ```compile_fail
/// rinne::scope!("not-a-phase");
/// ```
#[cfg(not(feature = "tracy"))]
#[macro_export]
macro_rules! scope {
    ($name:literal) => {
        let _s = $crate::diag::ScopeGuard::new({
            const _: () = $crate::diag::assert_scope_name($name);
            $name
        });
    };
}

/// Opens a profiling scope until the end of the block.
///
/// Two `scope!` in one block nest, because the guard lives to the end of the
/// block. Siblings go in separate blocks. The name has to be one of the phase
/// names in performance.md section 2.2. With feature `tracy`, the guard also
/// holds a Tracy zone.
///
/// ```compile_fail
/// rinne::scope!("not-a-phase");
/// ```
#[cfg(feature = "tracy")]
#[macro_export]
macro_rules! scope {
    ($name:literal) => {
        let _s = $crate::diag::ScopeGuard::new(
            {
                const _: () = $crate::diag::assert_scope_name($name);
                $name
            },
            {
                $crate::diag::start_tracy();
                $crate::diag::tracy_span!($name, 0)
            },
        );
    };
}

fn boxed_array<T: Copy, const N: usize>(fill: T) -> Box<[T; N]> {
    vec![fill; N]
        .into_boxed_slice()
        .try_into()
        .unwrap_or_else(|_| unreachable!("length is N"))
}

#[inline]
fn install_ring(ring: *mut RingBody<SpanRec, 4096>) {
    SCOPES.with(|tls| tls.ring.set(ring));
}

#[inline]
fn clear_ring(ring: *mut RingBody<SpanRec, 4096>) {
    SCOPES.with(|tls| {
        if tls.ring.get() == ring {
            tls.ring.set(std::ptr::null_mut());
        }
    });
}

#[inline]
fn open_scope(name: &'static str) {
    SCOPES.with(|tls| {
        let depth = tls.depth.get();
        if depth == 32 {
            panic!("scope nested deeper than 32");
        }
        tls.open[depth as usize].set(OpenScope {
            name,
            start_ns: now_ns(),
        });
        tls.depth.set(depth + 1);
    });
}

#[inline]
fn close_scope() {
    SCOPES.with(|tls| {
        let depth = tls.depth.get();
        if depth == 0 {
            return;
        }
        let depth = depth - 1;
        tls.depth.set(depth);
        let open = tls.open[depth as usize].get();
        let record = SpanRec {
            name: open.name,
            start_ns: open.start_ns,
            end_ns: now_ns(),
            depth,
        };
        let ring = tls.ring.get();
        if ring.is_null() {
            return;
        }
        // SAFETY: `ring` points at the heap body of a `Diagnostics` still on this
        // thread. Drop clears the pointer before that body is freed.
        unsafe { (*ring).push(record) };
    });
}

#[inline]
fn now_ns() -> u64 {
    #[cfg(target_arch = "aarch64")]
    {
        use std::sync::atomic::AtomicU64;
        static CNTFRQ: AtomicU64 = AtomicU64::new(0);
        let cached = CNTFRQ.load(Ordering::Relaxed);
        let ticks: u64;
        let freq = unsafe {
            // SAFETY: `cntvct_el0` and `cntfrq_el0` are read-only system registers.
            std::arch::asm!(
                "mrs {ticks}, cntvct_el0",
                ticks = out(reg) ticks,
                options(nostack, preserves_flags),
            );
            if cached == 0 {
                let freq: u64;
                std::arch::asm!(
                    "mrs {freq}, cntfrq_el0",
                    freq = out(reg) freq,
                    options(nostack, preserves_flags),
                );
                freq
            } else {
                cached
            }
        };
        if cached == 0 {
            CNTFRQ.store(freq, Ordering::Relaxed);
        }
        ((ticks as u128 * 1_000_000_000) / freq as u128) as u64
    }
    #[cfg(not(target_arch = "aarch64"))]
    {
        use std::sync::OnceLock;
        use std::time::Instant;
        static BASE: OnceLock<Instant> = OnceLock::new();
        BASE.get_or_init(Instant::now).elapsed().as_nanos() as u64
    }
}

#[derive(Copy, Clone)]
struct OpenScope {
    name: &'static str,
    start_ns: u64,
}

struct ScopeTls {
    ring: Cell<*mut RingBody<SpanRec, 4096>>,
    depth: Cell<u8>,
    open: [Cell<OpenScope>; 32],
}

impl ScopeTls {
    const fn new() -> Self {
        Self {
            ring: Cell::new(std::ptr::null_mut()),
            depth: Cell::new(0),
            open: [const {
                Cell::new(OpenScope {
                    name: "",
                    start_ns: 0,
                })
            }; 32],
        }
    }
}

const _: () = assert!(!std::mem::needs_drop::<ScopeTls>());

thread_local! {
    static SCOPES: ScopeTls = const { ScopeTls::new() };
}
