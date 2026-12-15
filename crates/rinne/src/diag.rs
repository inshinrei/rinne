//! Per-thread allocation counts.
//!
//! One `const` thread-local holds the counters and has no destructor, so
//! recording an allocation does not allocate.

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::ffi::c_char;
use std::marker::PhantomData;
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
