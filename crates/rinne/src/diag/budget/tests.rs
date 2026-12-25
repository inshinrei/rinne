use super::super::scope::{SpanRec, now_ns};
use super::Diagnostics;
use crate::diag::Counter;
use crate::diag::latch_scope as scope;

fn counter(diag: &Diagnostics, which: Counter) -> f64 {
    diag.counters[which as usize]
}

#[test]
fn a_slow_frame_diag_is_over_and_an_idle_row_is_not() {
    let mut diag = Diagnostics::new();
    {
        scope!("frame.diag");
        let start = now_ns();
        while now_ns().saturating_sub(start) <= 50_000 {
            std::hint::spin_loop();
        }
    }
    diag.latch();
    let frame_diag = diag
        .rows()
        .iter()
        .find(|row| row.name == "frame.diag")
        .unwrap();
    assert!(
        frame_diag.ms.is_some_and(|ms| ms > 0.05),
        "{:?}",
        frame_diag.ms
    );
    assert!(frame_diag.over);
    let input = diag
        .rows()
        .iter()
        .find(|row| row.name == "input.latch")
        .unwrap();
    assert_eq!(input.ms, Some(0.0));
    assert!(!input.over);
    let animation = diag
        .rows()
        .iter()
        .find(|row| row.name == "animation")
        .unwrap();
    assert!(animation.ms.is_none());
    assert!(!animation.over);
}

#[test]
fn latch_caches_percentiles_of_a_filled_ring() {
    let mut diag = Diagnostics::new();
    for value in 0..8192 {
        let sample = value as f32;
        diag.record_frame(sample);
        diag.tick_times.push(sample);
    }
    let frame_p50 = diag.percentile(0.5);
    let frame_p99 = diag.percentile(0.99);
    diag.latch();
    assert_eq!(diag.frame_p50_ms(), frame_p50 * 1000.0);
    assert_eq!(diag.frame_p99_ms(), frame_p99 * 1000.0);
    assert_eq!(diag.tick_p50_ms(), frame_p50 * 1000.0);
    assert_eq!(diag.tick_p99_ms(), frame_p99 * 1000.0);
    diag.record_frame(1_000_000.0);
    diag.latch();
    assert_eq!(diag.frame_p50_ms(), frame_p50 * 1000.0);
    assert_eq!(diag.frame_p99_ms(), frame_p99 * 1000.0);
}

#[test]
fn frame_alloc_deltas_count_one_vec_then_zero() {
    let mut diag = Diagnostics::new();
    diag.latch();
    assert_eq!(counter(&diag, Counter::FrameAllocsOurs), 0.0);
    let held = vec![1u8];
    diag.latch();
    assert_eq!(counter(&diag, Counter::FrameAllocsOurs), 1.0);
    drop(held);
    diag.latch();
    assert_eq!(counter(&diag, Counter::FrameAllocsOurs), 0.0);
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
#[test]
fn rss_reads_a_resident_size() {
    let mut diag = Diagnostics::new();
    diag.latch();
    let rss = counter(&diag, Counter::Rss);
    assert!(rss > 1024.0 * 1024.0, "{rss}");
    assert!(rss < 64.0 * 1024.0 * 1024.0 * 1024.0, "{rss}");
}

#[test]
fn tick_brackets_sum_allocs_until_latch() {
    let mut diag = Diagnostics::new();
    diag.latch();
    diag.begin_tick_allocs();
    let first = vec![1u8];
    diag.end_tick_allocs();
    diag.begin_tick_allocs();
    let second = vec![2u8];
    diag.end_tick_allocs();
    diag.latch();
    assert_eq!(counter(&diag, Counter::TickAllocs), 2.0);
    drop(first);
    drop(second);
    diag.latch();
    assert_eq!(counter(&diag, Counter::TickAllocs), 0.0);
}

#[test]
fn per_tick_rows_keep_the_worst_tick_and_parkour_drops_queries() {
    let mut diag = Diagnostics::new();
    let mut outer = [0u64; 2];
    for slot in &mut outer {
        let start = now_ns();
        {
            scope!("tick");
            {
                scope!("input.latch");
                let spin = now_ns();
                while now_ns().saturating_sub(spin) < 200_000 {
                    std::hint::spin_loop();
                }
            }
        }
        *slot = now_ns().saturating_sub(start);
    }
    {
        scope!("parkour.tick");
        {
            scope!("physics.queries");
            let spin = now_ns();
            while now_ns().saturating_sub(spin) < 2_000_000 {
                std::hint::spin_loop();
            }
        }
    }
    diag.latch();
    let input = row_ms(&diag, "input.latch");
    let max_ms = *outer.iter().max().unwrap() as f32 / 1e6;
    let sum_ms = (outer[0] + outer[1]) as f32 / 1e6;
    assert!(
        (input - max_ms).abs() < (input - sum_ms).abs(),
        "{input} {max_ms} {sum_ms}"
    );
    let queries = row_ms(&diag, "physics.queries");
    let parkour = row_ms(&diag, "parkour.tick");
    assert!(queries > 1.5, "{queries}");
    assert!(parkour >= 0.0, "{parkour}");
    assert!(parkour + 1.0 < queries, "{parkour} {queries}");
}

#[test]
fn queries_outside_parkour_stay_out_of_that_row() {
    let mut diag = Diagnostics::new();
    diag.push_span(span("physics.queries", 0, 2_000_000));
    diag.push_span(span("parkour.tick", 3_000_000, 3_250_000));
    diag.latch();
    assert_eq!(row_ms(&diag, "physics.queries"), 2.0);
    assert_eq!(row_ms(&diag, "parkour.tick"), 0.25);
}

#[test]
fn overlapping_queries_inside_parkour_clamp_at_zero() {
    let mut diag = Diagnostics::new();
    diag.push_span(span("physics.queries", 0, 8_000_000));
    diag.push_span(span("physics.queries", 1_000_000, 9_000_000));
    diag.push_span(span("parkour.tick", 0, 10_000_000));
    diag.push_span(span("parkour.tick", 20_000_000, 27_000_000));
    diag.latch();
    assert_eq!(row_ms(&diag, "parkour.tick"), 7.0);
}

fn span(name: &'static str, start_ns: u64, end_ns: u64) -> SpanRec {
    SpanRec {
        name,
        start_ns,
        end_ns,
        depth: 0,
    }
}

fn row_ms(diag: &Diagnostics, name: &str) -> f32 {
    diag.rows()
        .iter()
        .find(|row| row.name == name)
        .unwrap()
        .ms
        .unwrap()
}
