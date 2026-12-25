use super::scope::{Diagnostics, Ring};
use super::{AllocTag, Counter, thread_stats};

#[derive(Copy, Clone, Debug)]
pub struct BudgetRow {
    pub name: &'static str,
    pub budget_ms: f32,
    pub ms: Option<f32>,
    pub over: bool,
}

#[derive(Copy, Clone)]
enum Source {
    Sum,
    Max,
    Subtract { minus: &'static str },
    FramePlusTick,
    Absent,
}

#[derive(Copy, Clone)]
struct Spec {
    name: &'static str,
    budget_ms: f32,
    source: Source,
}

const SPECS: [Spec; 17] = [
    Spec {
        name: "input.latch",
        budget_ms: 0.02,
        source: Source::Sum,
    },
    Spec {
        name: "tick.pre",
        budget_ms: 0.04,
        source: Source::Sum,
    },
    Spec {
        name: "parkour.tick",
        budget_ms: 0.12,
        source: Source::Subtract {
            minus: "physics.queries",
        },
    },
    Spec {
        name: "physics.queries",
        budget_ms: 0.25,
        source: Source::Sum,
    },
    Spec {
        name: "tick.post",
        budget_ms: 0.02,
        source: Source::Sum,
    },
    Spec {
        name: "tick",
        budget_ms: 0.45,
        source: Source::Max,
    },
    Spec {
        name: "frame.events",
        budget_ms: 0.05,
        source: Source::Sum,
    },
    Spec {
        name: "frame.update",
        budget_ms: 0.12,
        source: Source::Sum,
    },
    Spec {
        name: "animation",
        budget_ms: 0.13,
        source: Source::Absent,
    },
    Spec {
        name: "frame.audio",
        budget_ms: 0.05,
        source: Source::Sum,
    },
    Spec {
        name: "extract",
        budget_ms: 0.18,
        source: Source::Absent,
    },
    Spec {
        name: "render.encode",
        budget_ms: 0.77,
        source: Source::Sum,
    },
    Spec {
        name: "ui.draw",
        budget_ms: 0.55,
        source: Source::Sum,
    },
    Spec {
        name: "frame.diag",
        budget_ms: 0.04,
        source: Source::Sum,
    },
    Spec {
        name: "frame.fx",
        budget_ms: 0.05,
        source: Source::Sum,
    },
    Spec {
        name: "frame",
        budget_ms: 1.94,
        source: Source::Sum,
    },
    Spec {
        name: "cpu",
        budget_ms: 3.0,
        source: Source::FramePlusTick,
    },
];

const TAGS: [AllocTag; 4] = [
    AllocTag::Ours,
    AllocTag::Wgpu,
    AllocTag::Ui,
    AllocTag::Audio,
];

const FRAME_ALLOCS: [Counter; 4] = [
    Counter::FrameAllocsOurs,
    Counter::FrameAllocsWgpu,
    Counter::FrameAllocsUi,
    Counter::AudioAllocs,
];

pub(super) struct Sample {
    rows: [BudgetRow; SPECS.len()],
    pub(super) cursor: u64,
    allocs: [u64; 4],
    alloc_ready: bool,
    tick_base: u64,
    tick_sum: u64,
    pct_ns: u64,
    pct_ready: bool,
    frame_p50_ms: f32,
    frame_p99_ms: f32,
    tick_p50_ms: f32,
    tick_p99_ms: f32,
}

impl Sample {
    pub(super) const fn new() -> Self {
        Self {
            rows: initial_rows(),
            cursor: 0,
            allocs: [0; 4],
            alloc_ready: false,
            tick_base: 0,
            tick_sum: 0,
            pct_ns: 0,
            pct_ready: false,
            frame_p50_ms: 0.0,
            frame_p99_ms: 0.0,
            tick_p50_ms: 0.0,
            tick_p99_ms: 0.0,
        }
    }
}

const fn initial_rows() -> [BudgetRow; SPECS.len()] {
    let mut rows = [BudgetRow {
        name: "",
        budget_ms: 0.0,
        ms: None,
        over: false,
    }; SPECS.len()];
    let mut index = 0;
    while index < SPECS.len() {
        rows[index] = BudgetRow {
            name: SPECS[index].name,
            budget_ms: SPECS[index].budget_ms,
            ms: match SPECS[index].source {
                Source::Absent => None,
                _ => Some(0.0),
            },
            over: false,
        };
        index += 1;
    }
    rows
}

impl Diagnostics {
    pub fn latch(&mut self) {
        let now = super::scope::now_ns();
        self.publish_allocs();
        self.set(Counter::Rss, super::rss::bytes() as f64);
        self.set(Counter::TickAllocs, self.sample.tick_sum as f64);
        self.sample.tick_sum = 0;
        self.fill_rows();
        if !self.sample.pct_ready || now.saturating_sub(self.sample.pct_ns) >= 250_000_000 {
            let (frame_p50, frame_p99) = pair(&self.frame_times, &mut self.sort_scratch);
            let (tick_p50, tick_p99) = pair(&self.tick_times, &mut self.sort_scratch);
            self.sample.frame_p50_ms = frame_p50 * 1000.0;
            self.sample.frame_p99_ms = frame_p99 * 1000.0;
            self.sample.tick_p50_ms = tick_p50 * 1000.0;
            self.sample.tick_p99_ms = tick_p99 * 1000.0;
            self.sample.pct_ns = now;
            self.sample.pct_ready = true;
        }
    }

    pub fn rows(&self) -> &[BudgetRow] {
        &self.sample.rows
    }

    pub fn frame_p50_ms(&self) -> f32 {
        self.sample.frame_p50_ms
    }

    pub fn frame_p99_ms(&self) -> f32 {
        self.sample.frame_p99_ms
    }

    pub fn tick_p50_ms(&self) -> f32 {
        self.sample.tick_p50_ms
    }

    pub fn tick_p99_ms(&self) -> f32 {
        self.sample.tick_p99_ms
    }

    pub fn begin_tick_allocs(&mut self) {
        self.sample.tick_base = total_allocs();
    }

    pub fn end_tick_allocs(&mut self) {
        let now = total_allocs();
        self.sample.tick_sum = self
            .sample
            .tick_sum
            .saturating_add(now.saturating_sub(self.sample.tick_base));
    }

    fn publish_allocs(&mut self) {
        if !self.sample.alloc_ready {
            for (index, tag) in TAGS.iter().enumerate() {
                self.sample.allocs[index] = thread_stats(*tag).allocs;
                self.set(FRAME_ALLOCS[index], 0.0);
            }
            self.sample.alloc_ready = true;
            return;
        }
        for (index, tag) in TAGS.iter().enumerate() {
            let now = thread_stats(*tag).allocs;
            let delta = now.saturating_sub(self.sample.allocs[index]);
            self.sample.allocs[index] = now;
            self.set(FRAME_ALLOCS[index], delta as f64);
        }
    }

    fn fill_rows(&mut self) {
        let mut sum = [0.0f32; SPECS.len()];
        let mut max_ms = [0.0f32; SPECS.len()];
        self.fold_new_spans(|span| {
            let ms = span.end_ns.saturating_sub(span.start_ns) as f32 / 1e6_f32;
            for (index, spec) in SPECS.iter().enumerate() {
                if span.name == spec.name {
                    sum[index] += ms;
                    if ms > max_ms[index] {
                        max_ms[index] = ms;
                    }
                    break;
                }
            }
        });
        let frame = named(&sum, "frame");
        let tick = named(&max_ms, "tick");
        self.set(Counter::CpuFrameMs, (frame + tick) as f64);
        self.set(Counter::CpuTickMs, tick as f64);
        for (index, spec) in SPECS.iter().enumerate() {
            let ms = match spec.source {
                Source::Sum => Some(sum[index]),
                Source::Max => Some(max_ms[index]),
                Source::Subtract { minus } => Some(sum[index] - named(&sum, minus)),
                Source::FramePlusTick => Some(frame + tick),
                Source::Absent => None,
            };
            self.sample.rows[index] = BudgetRow {
                name: spec.name,
                budget_ms: spec.budget_ms,
                ms,
                over: ms.is_some_and(|value| value > spec.budget_ms),
            };
        }
    }
}

fn named(values: &[f32; SPECS.len()], name: &str) -> f32 {
    for (index, spec) in SPECS.iter().enumerate() {
        if spec.name == name {
            return values[index];
        }
    }
    0.0
}

fn total_allocs() -> u64 {
    let mut sum = 0u64;
    for tag in TAGS {
        sum = sum.saturating_add(thread_stats(tag).allocs);
    }
    sum
}

fn pair(ring: &Ring<f32, 8192>, scratch: &mut [f32; 8192]) -> (f32, f32) {
    let n = ring.len();
    if n == 0 {
        return (0.0, 0.0);
    }
    let start = ring.oldest_start();
    for (offset, slot) in scratch.iter_mut().enumerate().take(n) {
        *slot = ring.sample(start, offset);
    }
    let slice = &mut scratch[..n];
    (rank(slice, 0.5), rank(slice, 0.99))
}

fn rank(samples: &mut [f32], p: f32) -> f32 {
    let n = samples.len();
    let p = p.clamp(0.0, 1.0);
    let mut index = (((n - 1) as f32) * p).round() as usize;
    if index >= n {
        index = n - 1;
    }
    let (_, value, _) = samples.select_nth_unstable_by(index, f32::total_cmp);
    *value
}

#[cfg(test)]
mod tests {
    use super::super::scope::now_ns;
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
}
