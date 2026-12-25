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
    Tick,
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
        source: Source::Tick,
    },
    Spec {
        name: "tick.pre",
        budget_ms: 0.04,
        source: Source::Tick,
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
        source: Source::Tick,
    },
    Spec {
        name: "tick.post",
        budget_ms: 0.02,
        source: Source::Tick,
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
        let mut in_tick = [0.0f32; SPECS.len()];
        let mut worst_tick = [0.0f32; SPECS.len()];
        let mut query_ms = 0.0f32;
        let mut query_lo = u64::MAX;
        let mut query_hi = 0u64;
        self.fold_new_spans(|span| {
            let ms = span.end_ns.saturating_sub(span.start_ns) as f32 / 1e6_f32;
            if span.name == "physics.queries" {
                query_ms += ms;
                query_lo = query_lo.min(span.start_ns);
                query_hi = query_hi.max(span.end_ns);
            } else if span.name == "tick" {
                keep_worst(&mut in_tick, &mut worst_tick);
            }
            for (index, spec) in SPECS.iter().enumerate() {
                if span.name != spec.name {
                    continue;
                }
                let value = match spec.source {
                    Source::Subtract { minus } => {
                        let inside = minus == "physics.queries"
                            && query_ms > 0.0
                            && query_lo >= span.start_ns
                            && query_hi <= span.end_ns;
                        let net = if inside { (ms - query_ms).max(0.0) } else { ms };
                        query_ms = 0.0;
                        query_lo = u64::MAX;
                        query_hi = 0;
                        net
                    }
                    _ => ms,
                };
                sum[index] += value;
                if value > max_ms[index] {
                    max_ms[index] = value;
                }
                if matches!(spec.source, Source::Tick | Source::Subtract { .. }) {
                    in_tick[index] += value;
                }
                break;
            }
        });
        keep_worst(&mut in_tick, &mut worst_tick);
        let frame = named(&sum, "frame");
        let tick = named(&max_ms, "tick");
        self.set(Counter::CpuFrameMs, (frame + tick) as f64);
        self.set(Counter::CpuTickMs, tick as f64);
        for (index, spec) in SPECS.iter().enumerate() {
            let ms = match spec.source {
                Source::Sum => Some(sum[index]),
                Source::Max => Some(max_ms[index]),
                Source::Tick | Source::Subtract { .. } => Some(worst_tick[index]),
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

fn keep_worst(current: &mut [f32; SPECS.len()], worst: &mut [f32; SPECS.len()]) {
    for index in 0..SPECS.len() {
        if current[index] > worst[index] {
            worst[index] = current[index];
        }
        current[index] = 0.0;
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
mod tests;
