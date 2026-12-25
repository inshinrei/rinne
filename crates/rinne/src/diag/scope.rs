use std::cell::{Cell, UnsafeCell};
use std::marker::PhantomData;
use std::ptr::NonNull;

use super::Counter;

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
    written: u64,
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
            written: 0,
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

    pub(super) fn oldest_start(&self) -> usize {
        if self.body().len == N {
            self.body().head
        } else {
            0
        }
    }

    pub(super) fn sample(&self, start: usize, offset: usize) -> T {
        self.body().buf[(start + offset) % N]
    }

    fn fold_written(&self, cursor: &mut u64, mut each: impl FnMut(T)) {
        let body = self.body();
        let written = body.written;
        let seen = *cursor;
        *cursor = written;
        if written <= seen || body.len == 0 {
            return;
        }
        let count = (written - seen).min(body.len as u64) as usize;
        let newest = body.head.wrapping_sub(1) % N;
        for age in (0..count).rev() {
            each(body.buf[(newest + N - age) % N]);
        }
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
        self.written += 1;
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
    pub(super) sort_scratch: Box<[f32; 8192]>,
    pub(super) sample: super::budget::Sample,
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
            sample: super::budget::Sample::new(),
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

    pub(super) fn fold_new_spans(&mut self, mut each: impl FnMut(SpanRec)) {
        let mut cursor = self.sample.cursor;
        {
            let ticks = &mut self.tick_times;
            let ring = self.spans.get_mut();
            ring.records.fold_written(&mut cursor, |span| {
                if span.name == "tick" {
                    let ns = span.end_ns.saturating_sub(span.start_ns);
                    ticks.push(ns as f32 / 1e9_f32);
                }
                each(span);
            });
        }
        self.sample.cursor = cursor;
    }

    #[cfg(test)]
    pub(super) fn push_span(&mut self, span: SpanRec) {
        self.spans.get_mut().records.push(span);
    }
}

impl Drop for Diagnostics {
    fn drop(&mut self) {
        clear_ring(self.spans.get_mut().body_ptr());
    }
}

/// Not `Send`. The open-scope stack belongs to the thread that created the guard.
#[must_use = "the guard ends the scope when dropped"]
pub struct ScopeGuard {
    #[cfg(feature = "tracy")]
    _zone: tracy_client::Span,
    _thread: PhantomData<*const ()>,
}

impl ScopeGuard {
    #[inline]
    #[doc(hidden)]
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
            $crate::diag::tracy_span!($name, 0),
        );
    };
}

pub(crate) use scope;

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
pub(crate) fn now_ns() -> u64 {
    #[cfg(all(target_arch = "aarch64", not(miri)))]
    {
        use std::sync::atomic::{AtomicU64, Ordering};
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
        // u64 division. `ticks as u128 * 1e9 / freq` emits `___udivti3`.
        let whole = ticks / freq;
        let frac = (ticks % freq) * 1_000_000_000 / freq;
        whole * 1_000_000_000 + frac
    }
    #[cfg(any(not(target_arch = "aarch64"), miri))]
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
