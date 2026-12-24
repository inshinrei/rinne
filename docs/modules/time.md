# module: time

Layer L0. Depends on: std. Status: APPROVED 2026-12-14 (see decisions.md). Signatures are sketches (no bodies).

R-031 adds `toggle_paused`, `set_scale`, and `toggle_slow`. `set_scale` clamps a finite value into 0.1..=2 and forces a non-finite value to 1. `toggle_slow` switches between 1 and 0.1. `scale` still multiplies real time into the accumulator and does not change `tick_dt`. Desktop supplied the 48-byte layout line below. Desktop was not edited.


## Types
```rust
#[derive(Clone, Copy, Debug)]
pub struct Time {
    pub tick: u64,              // fixed ticks since start
    pub tick_dt: f32,           // 1/tick_hz (default 1/120)
    pub frame: u64,
    pub frame_dt: f32,          // real, clamped to max_frame_dt
    pub alpha: f32,             // accumulator / tick_dt, render interpolation
    pub elapsed: f64,           // sim time
    pub scale: f32,             // 1.0; debug slow-mo 0.1..2.0
    pub paused: bool,
}

pub struct FixedStepper { acc: f64, max_ticks_per_frame: u32 }
impl FixedStepper {
    pub fn new(max_ticks_per_frame: u32) -> Self;
    /// Returns how many ticks to run this frame and updates alpha.
    pub fn advance(&mut self, time: &mut Time, real_dt: f64) -> u32;
    pub fn request_single_step(&mut self);   // when paused: run exactly one tick
}

pub struct Timer { pub remaining: f32 }      // sim timers (coyote, buffer, cooldowns)
impl Timer { pub fn start(&mut self, s: f32); pub fn tick(&mut self, dt: f32); pub fn active(&self) -> bool; }
```

## Responsibilities / invariants
- `scale` multiplies real time fed into the accumulator, never `tick_dt` (slow-mo stays deterministic).
- Pause + single step (key `F6`/`F7`) are first-class: the main movement debugging tool.
- Dropped time when `max_ticks_per_frame` is hit is logged at `warn`.

## Combat clock (0.20, D37)
`time` is unchanged. Combat derives a 60 Hz frame clock from the tick (`combat::CombatClock`, `k = tick_hz / 60`); `tick_hz` must be a multiple of 60 (config load rejects others). Per-entity hitstop is `character::Hitstop`, not a time scale; `scale` stays debug-only.

## Left out
Wall-clock timers, async timers, per-system rates.

## Performance & memory
- **Hot path:** FixedStepper::advance once per frame; Timer::tick per timer per tick (about 8 timers).
- **Allocation policy:** none. Everything is Copy value data; the stepper owns two numbers.
- **Data layout:** Time is 48 B (align 8, Copy; passed by value or reference freely), as shipped in R-020; it stores a private `hz: u32`. Timer is 4 B.
- **Budget share:** under 0.005 ms per frame (part of F1/T2). max_ticks_per_frame = 8 is also the CPU worst-case guard: 8 ticks at 0.45 ms = 3.6 ms, then time is dropped (logged once per drop burst, not per frame) instead of spiralling.
- **Measured by:** unit tests under NoAllocGuard; the overlay shows ticks/frame and dropped-time count (Counter::OverflowDrops).
