use std::hint::black_box;
use std::panic::{AssertUnwindSafe, catch_unwind};

use rinne::diag::testing::assert_zero_alloc;
use rinne::diag::{Counter, Diagnostics};
use rinne::scope;

#[global_allocator]
static A: rinne::diag::CountingAlloc = rinne::diag::CountingAlloc;

#[test]
fn nested_scope_records_inner_then_outer() {
    let diag = Diagnostics::new();
    {
        scope!("tick");
        {
            scope!("input.latch");
        }
    }
    assert_eq!(diag.span_len(), 2);
    let inner = diag.span(0).expect("inner");
    let outer = diag.span(1).expect("outer");
    assert_eq!(inner.name, "input.latch");
    assert_eq!(inner.depth, 1);
    assert!(inner.end_ns >= inner.start_ns);
    assert_eq!(outer.name, "tick");
    assert_eq!(outer.depth, 0);
    assert!(outer.end_ns >= outer.start_ns);
}

#[test]
fn sibling_blocks_record_two_depth_zero_scopes() {
    let diag = Diagnostics::new();
    {
        scope!("tick");
    }
    {
        scope!("frame");
    }
    assert_eq!(diag.span_len(), 2);
    let first = diag.span(0).expect("first");
    let second = diag.span(1).expect("second");
    assert_eq!(first.name, "tick");
    assert_eq!(first.depth, 0);
    assert_eq!(second.name, "frame");
    assert_eq!(second.depth, 0);
    assert!(first.end_ns <= second.start_ns);
}

#[test]
fn panicked_scope_is_recorded_and_the_next_depth_is_zero() {
    let diag = Diagnostics::new();
    let caught = catch_unwind(AssertUnwindSafe(|| {
        scope!("tick");
        panic!("scope boom");
    }));
    assert!(caught.is_err());
    assert_eq!(diag.span_len(), 1);
    let record = diag.span(0).expect("panicked scope");
    assert_eq!(record.name, "tick");
    assert_eq!(record.depth, 0);
    assert!(record.end_ns >= record.start_ns);
    {
        scope!("frame");
    }
    let next = diag.span(1).expect("next scope");
    assert_eq!(next.name, "frame");
    assert_eq!(next.depth, 0);
}

#[test]
fn the_33rd_open_scope_panics_and_the_depth_recovers() {
    let diag = Diagnostics::new();
    let caught = catch_unwind(AssertUnwindSafe(|| nest(33)));
    assert!(caught.is_err());
    assert_eq!(diag.span_len(), 32);
    {
        scope!("frame");
    }
    let next = diag.span(32).expect("next scope");
    assert_eq!(next.name, "frame");
    assert_eq!(next.depth, 0);
}

fn nest(remaining: u32) {
    scope!("tick");
    if remaining > 1 {
        nest(remaining - 1);
    }
}

#[test]
fn scope_without_diagnostics_does_not_panic_or_allocate() {
    assert_zero_alloc("no diagnostics", 1, 1, || {
        for _ in 0..40 {
            scope!("tick");
        }
    });
}

#[test]
fn set_stores_the_counter() {
    let mut diag = Diagnostics::new();
    diag.set(Counter::DrawCalls, 12.0);
    assert_eq!(diag.counters[Counter::DrawCalls as usize], 12.0);
}

#[test]
fn percentile_rounds_the_index_and_empty_is_zero() {
    let mut diag = Diagnostics::new();
    assert_eq!(diag.percentile(0.5), 0.0);
    for sample in [1.0_f32, 3.0, 2.0, 4.0] {
        diag.record_frame(sample);
    }
    assert_eq!(diag.percentile(0.0), 1.0);
    assert_eq!(diag.percentile(0.5), 3.0);
    assert_eq!(diag.percentile(1.0), 4.0);
}

#[test]
fn frame_ring_keeps_the_newest_8192_samples() {
    let mut diag = Diagnostics::new();
    for sample in 0..8193 {
        diag.record_frame(sample as f32);
    }
    assert_eq!(diag.frame_times.len(), 8192);
    assert_eq!(diag.frame_times.get(0), Some(1.0));
    assert_eq!(diag.frame_times.get(8191), Some(8192.0));
}

#[test]
fn span_ring_keeps_the_newest_4096_records() {
    let diag = Diagnostics::new();
    for index in 0..4097 {
        open_cycled(index);
    }
    assert_eq!(diag.span_len(), 4096);
    assert_eq!(diag.span(0).expect("oldest").name, "tick.pre");
    assert_eq!(diag.span(4095).expect("newest").name, "frame.audio");
}

#[test]
fn dropping_an_older_diagnostics_leaves_the_newer_ring() {
    let older = Diagnostics::new();
    {
        scope!("tick");
    }
    assert_eq!(older.span_len(), 1);
    let newer = Diagnostics::new();
    drop(older);
    {
        scope!("frame");
    }
    assert_eq!(newer.span_len(), 1);
    assert_eq!(newer.span(0).expect("newer").name, "frame");
}

#[test]
fn scope_set_and_percentile_allocate_nothing() {
    let mut diag = Diagnostics::new();
    for sample in [1.0_f32, 2.0, 3.0, 4.0] {
        diag.record_frame(sample);
    }
    assert_zero_alloc("scope set percentile", 2, 4, || {
        {
            scope!("tick");
            {
                scope!("input.latch");
            }
        }
        diag.set(Counter::TickAllocs, 1.0);
        black_box(diag.percentile(0.5));
    });
    assert_eq!(diag.counters[Counter::TickAllocs as usize], 1.0);
}

fn open_cycled(index: usize) {
    match index % 14 {
        0 => {
            scope!("input.latch");
        }
        1 => {
            scope!("tick.pre");
        }
        2 => {
            scope!("parkour.tick");
        }
        3 => {
            scope!("physics.queries");
        }
        4 => {
            scope!("tick.post");
        }
        5 => {
            scope!("tick");
        }
        6 => {
            scope!("frame.events");
        }
        7 => {
            scope!("frame.update");
        }
        8 => {
            scope!("frame.audio");
        }
        9 => {
            scope!("render.encode");
        }
        10 => {
            scope!("ui.draw");
        }
        11 => {
            scope!("frame.diag");
        }
        12 => {
            scope!("frame.fx");
        }
        13 => {
            scope!("frame");
        }
        _ => unreachable!(),
    }
}
