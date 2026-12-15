use std::alloc::Layout;
#[cfg(not(debug_assertions))]
use std::alloc::{GlobalAlloc, System};
use std::hint::black_box;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::process::Command;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
#[cfg(not(debug_assertions))]
use std::time::Instant;

use rinne::diag::testing::assert_zero_alloc;
use rinne::diag::{AllocTag, NoAllocGuard, alloc_scope, thread_stats};
use rinne::mem::{Pool, Scratch};

#[global_allocator]
static ALLOC: rinne::diag::CountingAlloc = rinne::diag::CountingAlloc;

#[test]
fn vec_allocation_inside_the_guard_is_detected() {
    let before = thread_stats(AllocTag::Ours);
    let grown = black_box(vec![1u32]);
    assert_eq!(grown.as_slice(), &[1]);
    let mid = thread_stats(AllocTag::Ours);
    assert_eq!(mid.allocs, before.allocs + 1);

    let caught = catch_unwind(AssertUnwindSafe(|| {
        let _guard = NoAllocGuard::new("vec growth");
        let values = black_box(vec![1u32]);
        assert_eq!(values.as_slice(), &[1]);
    }));
    let payload = caught.expect_err("guard panics on drop");
    let text = payload
        .downcast_ref::<String>()
        .map(String::as_str)
        .or_else(|| payload.downcast_ref::<&str>().copied())
        .unwrap_or("");
    assert!(text.contains("vec growth"), "{text}");
    let after = thread_stats(AllocTag::Ours);
    assert!(after.allocs > mid.allocs);
}

#[test]
fn frozen_scratch_passes_assert_zero_alloc() {
    let mut scratch = Scratch::with_capacity(4);
    scratch.freeze();
    assert_zero_alloc("scratch", 2, 2, || {
        scratch.push(7u32);
        assert_eq!(scratch.as_slice(), &[7]);
        scratch.clear();
    });
    assert!(scratch.as_slice().is_empty());
}

#[test]
fn pool_remove_after_growth_allocates_nothing() {
    const N: usize = 64;
    let mut pool = Pool::with_capacity(1);
    let mut handles = Vec::with_capacity(N);
    for value in 0..N as u32 {
        handles.push(pool.insert(value));
    }
    // No warm-up: the first removals are where an un-grown free list would allocate.
    assert_zero_alloc("pool drain", 0, 1, || {
        for handle in &handles {
            assert!(pool.remove(*handle).is_some());
        }
    });
    assert_zero_alloc("pool refill", 0, 1, || {
        for handle in &mut handles {
            *handle = pool.insert(0);
        }
    });
    assert_eq!(pool.get(handles[N - 1]).copied(), Some(0));
}

#[test]
fn warmup_may_allocate_and_the_measured_run_may_not() {
    let mut warmed = false;
    assert_zero_alloc("warmup", 1, 2, || {
        if !warmed {
            warmed = true;
            let values = black_box(vec![1u32]);
            assert_eq!(values.as_slice(), &[1]);
        }
    });
    assert!(warmed);
}

#[test]
fn another_thread_does_not_change_this_threads_stats() {
    let go = Arc::new(AtomicBool::new(false));
    let done = Arc::new(AtomicBool::new(false));
    let seen = Arc::new(AtomicU64::new(0));
    let go_child = Arc::clone(&go);
    let done_child = Arc::clone(&done);
    let seen_child = Arc::clone(&seen);
    let handle = std::thread::spawn(move || {
        while !go_child.load(Ordering::Acquire) {
            std::thread::yield_now();
        }
        let layout = Layout::from_size_align(64, 1).expect("layout");
        let ptr = black_box(unsafe { std::alloc::alloc(layout) });
        assert!(!ptr.is_null());
        unsafe { std::alloc::dealloc(black_box(ptr), layout) };
        seen_child.store(thread_stats(AllocTag::Ours).allocs, Ordering::Release);
        done_child.store(true, Ordering::Release);
    });
    // `spawn` and `join` allocate on this thread. The snapshot sits between them.
    let before = thread_stats(AllocTag::Ours);
    go.store(true, Ordering::Release);
    while !done.load(Ordering::Acquire) {
        std::thread::yield_now();
    }
    let after = thread_stats(AllocTag::Ours);
    handle.join().expect("child thread");
    assert!(seen.load(Ordering::Acquire) >= 1);
    assert_eq!(after.allocs, before.allocs);
    assert_eq!(after.deallocs, before.deallocs);
    assert_eq!(after.reallocs, before.reallocs);
    assert_eq!(after.bytes, before.bytes);
}

#[test]
fn innermost_scope_owns_the_allocation() {
    let ours_before = thread_stats(AllocTag::Ours);
    let wgpu_before = thread_stats(AllocTag::Wgpu);
    let ui_before = thread_stats(AllocTag::Ui);
    let audio_before = thread_stats(AllocTag::Audio);

    alloc_scope(AllocTag::Wgpu, || {
        alloc_scope(AllocTag::Ui, || heap_cycle(32));
        heap_cycle(16);
    });
    heap_cycle(8);

    let ours = thread_stats(AllocTag::Ours);
    let wgpu = thread_stats(AllocTag::Wgpu);
    let ui = thread_stats(AllocTag::Ui);
    let audio = thread_stats(AllocTag::Audio);
    assert_eq!(ui.allocs, ui_before.allocs + 1);
    assert_eq!(ui.deallocs, ui_before.deallocs + 1);
    assert_eq!(ui.bytes, ui_before.bytes + 32);
    assert_eq!(ui.reallocs, ui_before.reallocs);
    assert_eq!(wgpu.allocs, wgpu_before.allocs + 1);
    assert_eq!(wgpu.deallocs, wgpu_before.deallocs + 1);
    assert_eq!(wgpu.bytes, wgpu_before.bytes + 16);
    assert_eq!(ours.allocs, ours_before.allocs + 1);
    assert_eq!(ours.deallocs, ours_before.deallocs + 1);
    assert_eq!(ours.bytes, ours_before.bytes + 8);
    assert_eq!(audio.allocs, audio_before.allocs);
    assert_eq!(audio.bytes, audio_before.bytes);
}

#[test]
fn panicking_scope_restores_the_previous_tag() {
    let caught = catch_unwind(AssertUnwindSafe(|| {
        alloc_scope(AllocTag::Audio, || panic!("scope boom"));
    }));
    assert!(caught.is_err());
    let audio_before = thread_stats(AllocTag::Audio);
    let ours_before = thread_stats(AllocTag::Ours);
    heap_cycle(8);
    assert_eq!(thread_stats(AllocTag::Audio).allocs, audio_before.allocs);
    assert_eq!(thread_stats(AllocTag::Ours).allocs, ours_before.allocs + 1);
}

#[test]
fn direct_alloc_dealloc_and_realloc_update_stats() {
    let layout = Layout::from_size_align(64, 8).expect("layout");
    let grown = Layout::from_size_align(128, 8).expect("layout");
    let before = thread_stats(AllocTag::Ours);

    let ptr = black_box(unsafe { std::alloc::alloc(layout) });
    assert!(!ptr.is_null());
    let allocated = thread_stats(AllocTag::Ours);
    assert_eq!(allocated.allocs, before.allocs + 1);
    assert_eq!(allocated.deallocs, before.deallocs);
    assert_eq!(allocated.reallocs, before.reallocs);
    assert_eq!(allocated.bytes, before.bytes + 64);

    let ptr = black_box(unsafe { std::alloc::realloc(ptr, layout, grown.size()) });
    assert!(!ptr.is_null());
    let resized = thread_stats(AllocTag::Ours);
    assert_eq!(resized.allocs, allocated.allocs);
    assert_eq!(resized.reallocs, allocated.reallocs + 1);
    assert_eq!(resized.bytes, allocated.bytes + 128);
    assert_eq!(resized.deallocs, allocated.deallocs);

    unsafe { std::alloc::dealloc(black_box(ptr), grown) };
    let done = thread_stats(AllocTag::Ours);
    assert_eq!(done.deallocs, resized.deallocs + 1);
    assert_eq!(done.bytes, resized.bytes);
    assert_eq!(done.allocs, resized.allocs);
    assert_eq!(done.reallocs, resized.reallocs);
}

#[test]
fn alloc_zeroed_is_counted_as_one_alloc_and_is_zero() {
    let layout = Layout::from_size_align(4096, 8).expect("layout");
    let before = thread_stats(AllocTag::Ours);
    let ptr = black_box(unsafe { std::alloc::alloc_zeroed(layout) });
    assert!(!ptr.is_null());
    let bytes = unsafe { std::slice::from_raw_parts(ptr, layout.size()) };
    assert!(bytes.iter().all(|byte| *byte == 0));
    let after = thread_stats(AllocTag::Ours);
    unsafe { std::alloc::dealloc(ptr, layout) };
    assert_eq!(after.allocs, before.allocs + 1);
    assert_eq!(after.bytes, before.bytes + 4096);
    assert_eq!(after.reallocs, before.reallocs);
}

#[cfg(unix)]
#[test]
fn trap_child_aborts_on_alloc() {
    // `RINNE_ALLOC_TRAP=1` for a whole `cargo test` run aborts at the first guard violation, including this test.
    let trap = std::env::var_os("RINNE_ALLOC_TRAP");
    if trap.as_deref() != Some(std::ffi::OsStr::new("1")) {
        return;
    }
    let _guard = NoAllocGuard::new("trap");
    let layout = Layout::from_size_align(8, 1).expect("layout");
    let ptr = black_box(unsafe { std::alloc::alloc(layout) });
    let _ = ptr;
    panic!("trap did not abort");
}

#[cfg(unix)]
#[test]
fn trap_aborts_instead_of_unwinding() {
    let exe = std::env::current_exe().expect("test executable");
    let output = Command::new(exe)
        .args(["--exact", "trap_child_aborts_on_alloc"])
        .env("RINNE_ALLOC_TRAP", "1")
        .output()
        .expect("spawn child");
    assert!(
        output.status.code().is_none(),
        "abort has no exit code, got {}",
        output.status
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("rinne: alloc while NoAllocGuard armed"),
        "{stderr}"
    );
}

#[cfg(not(debug_assertions))]
#[test]
fn counting_overhead_is_at_most_25ns() {
    const N: u64 = 100_000;
    const TRIALS: usize = 5;
    let layout = Layout::from_size_align(1, 1).expect("layout");
    black_box(time_counting(layout, N));
    black_box(time_system(layout, N));

    let mut deltas = [0i128; TRIALS];
    for trial in 0..TRIALS {
        let (counting, system) = if trial % 2 == 0 {
            let counting = time_counting(layout, N);
            let system = time_system(layout, N);
            (counting, system)
        } else {
            let system = time_system(layout, N);
            let counting = time_counting(layout, N);
            (counting, system)
        };
        deltas[trial] = counting as i128 - system as i128;
    }
    let mut ordered = deltas;
    ordered.sort_unstable();
    let median = ordered[TRIALS / 2];
    let min = ordered[0];
    let max = ordered[TRIALS - 1];
    eprintln!(
        "alloc overhead median {} ns min..max {}..{} N {N} trials {TRIALS} samples {:?}",
        tenth_ns(median, N),
        tenth_ns(min, N),
        tenth_ns(max, N),
        deltas.map(|delta| tenth_ns(delta, N)),
    );
    assert!(
        median <= 25 * N as i128,
        "median {} ns exceeds 25 ns per alloc+dealloc",
        tenth_ns(median, N),
    );
}

#[cfg(not(debug_assertions))]
fn time_counting(layout: Layout, n: u64) -> u128 {
    let before = thread_stats(AllocTag::Ours);
    let start = Instant::now();
    for _ in 0..n {
        let ptr = unsafe { std::alloc::alloc(layout) };
        black_box(ptr);
        unsafe { std::alloc::dealloc(ptr, layout) };
    }
    let elapsed = start.elapsed().as_nanos();
    let after = thread_stats(AllocTag::Ours);
    assert_eq!(after.allocs - before.allocs, n);
    assert_eq!(after.deallocs - before.deallocs, n);
    assert_eq!(after.bytes - before.bytes, n);
    assert_eq!(after.reallocs, before.reallocs);
    elapsed
}

#[cfg(not(debug_assertions))]
fn time_system(layout: Layout, n: u64) -> u128 {
    let before = thread_stats(AllocTag::Ours);
    let start = Instant::now();
    for _ in 0..n {
        let ptr = unsafe { System.alloc(layout) };
        black_box(ptr);
        unsafe { System.dealloc(ptr, layout) };
    }
    let elapsed = start.elapsed().as_nanos();
    let after = thread_stats(AllocTag::Ours);
    assert_eq!(after.allocs, before.allocs);
    assert_eq!(after.deallocs, before.deallocs);
    assert_eq!(after.bytes, before.bytes);
    elapsed
}

#[cfg(not(debug_assertions))]
fn tenth_ns(delta: i128, n: u64) -> String {
    let tenths = delta * 10 / n as i128;
    let sign = if tenths < 0 { "-" } else { "" };
    let tenths = tenths.abs();
    format!("{sign}{}.{}", tenths / 10, tenths % 10)
}

fn heap_cycle(size: usize) {
    let layout = Layout::from_size_align(size, 1).expect("layout");
    let ptr = black_box(unsafe { std::alloc::alloc(layout) });
    assert!(!ptr.is_null());
    unsafe { std::alloc::dealloc(black_box(ptr), layout) };
}
