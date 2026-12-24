use std::mem::size_of;

const _: () = assert!(size_of::<Time>() == 48 && size_of::<Timer>() == 4);

/// Sim clock. `tick_dt` is the `f32` view of `1/hz`. The stepper does not subtract it.
#[derive(Clone, Copy, Debug)]
pub struct Time {
    pub tick: u64,
    pub tick_dt: f32,
    pub frame: u64,
    pub frame_dt: f32,
    pub alpha: f32,
    pub elapsed: f64,
    /// Multiplies real time into the step. It does not change `tick_dt`.
    pub scale: f32,
    pub paused: bool,
    hz: u32,
}

impl Time {
    /// Panics when `tick_hz` is 0.
    pub fn new(tick_hz: u32) -> Self {
        assert!(tick_hz > 0, "tick_hz is 0");
        Self {
            tick: 0,
            tick_dt: (1.0 / f64::from(tick_hz)) as f32,
            frame: 0,
            frame_dt: 0.0,
            alpha: 0.0,
            elapsed: 0.0,
            scale: 1.0,
            paused: false,
            hz: tick_hz,
        }
    }

    pub fn toggle_paused(&mut self) {
        self.paused = !self.paused;
    }
    pub fn set_scale(&mut self, scale: f32) {
        self.scale = match scale.is_finite() {
            true => scale.clamp(0.1, 2.0),
            false => 1.0,
        };
    }
    pub fn toggle_slow(&mut self) {
        let slow = (self.scale - 1.0).abs() < 1e-3;
        self.scale = if slow { 0.1 } else { 1.0 };
    }
}

#[derive(Debug)]
pub struct FixedStepper {
    unspent_ticks: f64,
    max_ticks_per_frame: u32,
    dropped: u32,
    step_once: bool,
    in_burst: bool,
}

impl FixedStepper {
    pub fn new(max_ticks_per_frame: u32) -> Self {
        Self {
            unspent_ticks: 0.0,
            max_ticks_per_frame,
            dropped: 0,
            step_once: false,
            in_burst: false,
        }
    }

    /// Whole ticks discarded since this stepper was created.
    pub fn dropped_ticks(&self) -> u32 {
        self.dropped
    }

    /// The next paused `advance` runs one tick. A running clock keeps the request.
    pub fn request_single_step(&mut self) {
        self.step_once = true;
    }

    /// Runs the ticks for one frame and returns how many ran.
    ///
    /// The first frame of a run of discarded ticks logs `dropped sim time` at warn,
    /// with that frame's count and the running total. `alpha` stays below 1.
    pub fn advance(&mut self, time: &mut Time, real_dt: f64) -> u32 {
        let dt = 1.0 / f64::from(time.hz);
        let real_dt = if real_dt.is_finite() && real_dt > 0.0 {
            real_dt
        } else {
            0.0
        };
        let max = self.max_ticks_per_frame;
        time.frame_dt = real_dt.min(f64::from(max) * dt) as f32;
        time.frame = time.frame.saturating_add(1);

        if time.paused {
            self.note_drop(0);
            if self.step_once {
                self.step_once = false;
                bump(time, dt);
                time.alpha = 0.0;
                return 1;
            }
            return 0;
        }

        let scale = if time.scale.is_finite() && time.scale > 0.0 {
            f64::from(time.scale)
        } else {
            0.0
        };
        let added = real_dt * scale * f64::from(time.hz);
        if !added.is_finite() {
            self.unspent_ticks = 0.0;
            self.dropped = u32::MAX;
            time.alpha = 0.0;
            self.note_drop(u32::MAX);
            return 0;
        }
        self.unspent_ticks += added;
        if !self.unspent_ticks.is_finite() {
            self.unspent_ticks = 0.0;
            self.dropped = u32::MAX;
            time.alpha = 0.0;
            self.note_drop(u32::MAX);
            return 0;
        }

        let mut ran = 0u32;
        while ran < max {
            self.unspent_ticks = whole_tick(self.unspent_ticks);
            if self.unspent_ticks < 1.0 {
                break;
            }
            self.unspent_ticks -= 1.0;
            bump(time, dt);
            ran += 1;
        }

        let mut discarded = 0u32;
        if self.unspent_ticks >= 1.0 {
            let extra = self.unspent_ticks.floor();
            if !extra.is_finite() {
                self.unspent_ticks = 0.0;
                self.dropped = u32::MAX;
                discarded = u32::MAX;
            } else {
                self.unspent_ticks -= extra;
                discarded = if extra >= f64::from(u32::MAX) {
                    u32::MAX
                } else {
                    extra as u32
                };
                self.dropped = self.dropped.saturating_add(discarded);
            }
        }
        if !self.unspent_ticks.is_finite() || self.unspent_ticks < 0.0 || self.unspent_ticks >= 1.0
        {
            self.unspent_ticks = 0.0;
        }
        time.alpha = (self.unspent_ticks as f32).min(1.0f32.next_down());
        self.note_drop(discarded);
        ran
    }

    fn note_drop(&mut self, discarded: u32) {
        if discarded > 0 {
            if !self.in_burst {
                tracing::warn!(
                    dropped = discarded,
                    total = self.dropped,
                    "dropped sim time"
                );
                self.in_burst = true;
            }
        } else {
            self.in_burst = false;
        }
    }
}

/// Sim timer. Callers pass the sim step, not frame time.
#[derive(Clone, Copy, Debug)]
pub struct Timer {
    pub remaining: f32,
}

impl Timer {
    pub fn start(&mut self, seconds: f32) {
        self.remaining = if seconds.is_finite() && seconds > 0.0 {
            seconds
        } else {
            0.0
        };
    }
    pub fn tick(&mut self, dt: f32) {
        if dt.is_finite() && dt > 0.0 {
            self.remaining = (self.remaining - dt).max(0.0);
        }
    }
    pub fn active(&self) -> bool {
        self.remaining > 0.0
    }
}

fn bump(time: &mut Time, dt: f64) {
    time.tick = time.tick.saturating_add(1);
    time.elapsed = time.tick as f64 * dt;
}

/// A fraction that rounds up to 1 as `f32` is one tick.
fn whole_tick(unspent: f64) -> f64 {
    if unspent < 1.0 && unspent as f32 >= 1.0 {
        1.0
    } else {
        unspent
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicU32, Ordering};
    use std::sync::{Mutex, MutexGuard};

    use tracing::field::{Field, Visit};
    use tracing::span::{Attributes, Id, Record};
    use tracing::{Event, Metadata, Subscriber};

    use super::{FixedStepper, Time, Timer};

    /// The warn callsite is process-global, so advances run one test at a time.
    fn step_lock() -> MutexGuard<'static, ()> {
        static LOCK: Mutex<()> = Mutex::new(());
        LOCK.lock().unwrap_or_else(|err| err.into_inner())
    }

    fn pair(hz: u32, max: u32) -> (Time, FixedStepper) {
        (Time::new(hz), FixedStepper::new(max))
    }

    #[test]
    fn two_seconds_at_120_hz_run_240_ticks() {
        let _guard = step_lock();
        let (mut time, mut step) = pair(120, 8);
        for _ in 0..240 {
            step.advance(&mut time, 1.0 / 120.0);
        }
        assert_eq!(time.tick, 240);
        assert_eq!(time.elapsed, 2.0);
        assert_eq!(time.alpha, 0.0);
        assert_eq!(step.dropped_ticks(), 0);
    }

    #[test]
    fn one_second_in_one_advance_runs_120_ticks() {
        let _guard = step_lock();
        let (mut time, mut step) = pair(120, 120);
        assert_eq!(step.advance(&mut time, 1.0), 120);
        assert_eq!(time.tick, 120);
        assert_eq!(time.elapsed, 1.0);
    }

    #[test]
    fn a_one_second_hitch_keeps_eight_ticks() {
        let _guard = step_lock();
        let (mut time, mut step) = pair(120, 8);
        assert_eq!(step.advance(&mut time, 1.0), 8);
        assert_eq!(time.tick, 8);
        assert_eq!(time.alpha, 0.0);
        assert_eq!(step.dropped_ticks(), 112);
        assert_eq!(time.frame_dt, (8.0 / 120.0) as f32);
    }

    #[test]
    fn half_steps_set_alpha_then_tick() {
        let _guard = step_lock();
        let (mut time, mut step) = pair(120, 8);
        assert_eq!(step.advance(&mut time, 0.5 / 120.0), 0);
        assert_eq!(time.alpha, 0.5);
        assert_eq!(step.advance(&mut time, 0.5 / 120.0), 1);
        assert_eq!(time.alpha, 0.0);
        assert_eq!(time.tick, 1);
    }

    #[test]
    fn half_scale_runs_half_the_ticks() {
        let _guard = step_lock();
        let (mut time, mut step) = pair(120, 8);
        let tick_dt = time.tick_dt;
        time.scale = 0.5;
        for _ in 0..120 {
            step.advance(&mut time, 1.0 / 120.0);
        }
        assert_eq!(time.tick, 60);
        assert_eq!(time.tick_dt, tick_dt);
        assert_eq!(time.elapsed, 0.5);
    }

    #[test]
    fn pause_holds_and_one_step_runs_one_tick() {
        let _guard = step_lock();
        let (mut time, mut step) = pair(120, 8);
        time.paused = true;
        for _ in 0..10 {
            assert_eq!(step.advance(&mut time, 1.0 / 120.0), 0);
        }
        assert_eq!(time.tick, 0);
        step.request_single_step();
        assert_eq!(step.advance(&mut time, 0.0), 1);
        assert_eq!(time.alpha, 0.0);
        assert_eq!(time.elapsed, 1.0 / 120.0);
        assert_eq!(step.advance(&mut time, 1.0 / 120.0), 0);
        assert_eq!(time.tick, 1);

        time.paused = false;
        step.request_single_step();
        assert_eq!(step.advance(&mut time, 1.0 / 120.0), 1);
        assert_eq!(time.tick, 2);
        time.paused = true;
        assert_eq!(step.advance(&mut time, 0.0), 1);
        assert_eq!(time.tick, 3);
    }

    #[test]
    fn a_fraction_past_the_cap_stays_in_alpha() {
        let _guard = step_lock();
        let (mut time, mut step) = pair(120, 8);
        assert_eq!(step.advance(&mut time, 8.5 / 120.0), 8);
        assert_eq!(step.dropped_ticks(), 0);
        assert_eq!(time.alpha, 0.5);
    }

    #[test]
    fn a_ninth_tick_is_dropped() {
        let _guard = step_lock();
        let (mut time, mut step) = pair(120, 8);
        assert_eq!(step.advance(&mut time, 9.0 / 120.0), 8);
        assert_eq!(step.dropped_ticks(), 1);
        assert_eq!(time.alpha, 0.0);
    }

    #[test]
    fn frames_at_144_fps_keep_alpha_below_one() {
        let _guard = step_lock();
        let (mut time, mut step) = pair(120, 8);
        for frame in 1..=144 {
            step.advance(&mut time, 1.0 / 144.0);
            assert!(time.alpha < 1.0, "frame {frame}");
            assert_eq!(time.tick, frame * 120 / 144, "frame {frame}");
        }
        assert_eq!(time.alpha, 0.0);
        assert_eq!(step.dropped_ticks(), 0);
    }

    #[test]
    fn a_near_tick_past_the_cap_stays_below_one() {
        let _guard = step_lock();
        let (mut time, mut step) = pair(120, 8);
        let residue = 1.0 - f64::from(2.0f32.powi(-25));
        assert_eq!(step.advance(&mut time, (8.0 + residue) / 120.0), 8);
        assert_eq!(step.dropped_ticks(), 0);
        assert_eq!(time.alpha, 1.0f32.next_down());
    }

    struct Warns;

    impl Subscriber for Warns {
        fn enabled(&self, _: &Metadata<'_>) -> bool {
            true
        }

        fn max_level_hint(&self) -> Option<tracing::level_filters::LevelFilter> {
            Some(tracing::level_filters::LevelFilter::TRACE)
        }

        fn new_span(&self, _: &Attributes<'_>) -> Id {
            Id::from_u64(1)
        }

        fn record(&self, _: &Id, _: &Record<'_>) {}
        fn record_follows_from(&self, _: &Id, _: &Id) {}

        fn event(&self, event: &Event<'_>) {
            let meta = event.metadata();
            if *meta.level() == tracing::Level::WARN && meta.target() == "rinne::time" {
                warn_count().fetch_add(1, Ordering::Relaxed);
                event.record(&mut WarnFields);
            }
        }

        fn enter(&self, _: &Id) {}

        fn exit(&self, _: &Id) {}
    }

    fn warn_count() -> &'static AtomicU32 {
        static COUNT: AtomicU32 = AtomicU32::new(0);
        &COUNT
    }

    fn warn_dropped() -> &'static AtomicU32 {
        static DROPPED: AtomicU32 = AtomicU32::new(0);
        &DROPPED
    }

    fn warn_total() -> &'static AtomicU32 {
        static TOTAL: AtomicU32 = AtomicU32::new(0);
        &TOTAL
    }

    struct WarnFields;

    impl Visit for WarnFields {
        fn record_u64(&mut self, field: &Field, value: u64) {
            match field.name() {
                "dropped" => warn_dropped().store(value as u32, Ordering::SeqCst),
                "total" => warn_total().store(value as u32, Ordering::SeqCst),
                _ => {}
            }
        }

        fn record_debug(&mut self, _: &Field, _: &dyn std::fmt::Debug) {}
    }

    #[test]
    fn a_drop_burst_warns_once() {
        let _guard = step_lock();
        warn_count().store(0, Ordering::SeqCst);
        warn_dropped().store(0, Ordering::SeqCst);
        warn_total().store(0, Ordering::SeqCst);
        tracing::subscriber::with_default(Warns, || {
            tracing::callsite::rebuild_interest_cache();
            let (mut time, mut step) = pair(120, 8);
            step.advance(&mut time, 1.0);
            assert_eq!(warn_count().load(Ordering::SeqCst), 1);
            assert_eq!(warn_dropped().load(Ordering::SeqCst), 112);
            assert_eq!(warn_total().load(Ordering::SeqCst), 112);
            step.advance(&mut time, 1.0);
            assert_eq!(warn_count().load(Ordering::SeqCst), 1);
            assert_eq!(warn_dropped().load(Ordering::SeqCst), 112);
            assert_eq!(step.dropped_ticks(), 224);
            step.advance(&mut time, 1.0 / 120.0);
            assert_eq!(warn_count().load(Ordering::SeqCst), 1);
            step.advance(&mut time, 1.0);
            assert_eq!(warn_count().load(Ordering::SeqCst), 2);
            assert_eq!(warn_dropped().load(Ordering::SeqCst), 112);
            assert_eq!(warn_total().load(Ordering::SeqCst), 336);
        });
    }

    #[test]
    fn timer_ends_when_the_steps_are_spent() {
        let dt = (1.0f64 / 120.0) as f32;
        let mut timer = Timer { remaining: 0.0 };
        timer.start(dt * 2.0);
        timer.tick(dt);
        assert!(timer.active());
        timer.tick(dt);
        assert!(!timer.active());
        assert_eq!(timer.remaining, 0.0);
        timer.tick(dt);
        assert_eq!(timer.remaining, 0.0);

        timer.start(0.0);
        assert!(!timer.active());
        timer.start(f32::NAN);
        assert!(!timer.active());
    }

    #[test]
    fn stepper_and_timer_allocate_nothing() {
        let _guard = step_lock();
        let (mut time, mut step) = pair(120, 8);
        let mut timer = Timer { remaining: 0.0 };
        timer.start(1.0);
        let dt = (1.0f64 / 120.0) as f32;
        crate::diag::testing::assert_zero_alloc("time", 1, 8, || {
            step.advance(&mut time, 1.0 / 120.0);
            timer.tick(dt);
        });
    }

    #[test]
    #[should_panic(expected = "tick_hz is 0")]
    fn tick_hz_zero_panics() {
        let _ = Time::new(0);
    }

    #[test]
    fn a_bad_real_dt_does_not_move_the_tick() {
        let _guard = step_lock();
        let (mut time, mut step) = pair(120, 8);
        step.advance(&mut time, f64::NAN);
        step.advance(&mut time, -1.0);
        assert_eq!(time.tick, 0);
        assert_eq!(step.advance(&mut time, 1.0 / 120.0), 1);
        assert_eq!(time.tick, 1);
    }
}
