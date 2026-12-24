use rinne::time::{FixedStepper, Time};

fn near(value: f32, expect: f32) {
    assert!((value - expect).abs() < 1e-4, "{value} {expect}");
}

#[test]
fn pause_holds_the_clock_and_one_step_runs_a_tick() {
    let mut time = Time::new(120);
    let mut stepper = FixedStepper::new(8);
    time.toggle_paused();
    assert!(time.paused);
    assert_eq!(stepper.advance(&mut time, 1.0), 0);
    assert_eq!(time.tick, 0);
    stepper.request_single_step();
    assert_eq!(stepper.advance(&mut time, 1.0), 1);
    assert_eq!(time.tick, 1);
    assert_eq!(stepper.advance(&mut time, 1.0), 0);
    time.toggle_paused();
    assert!(!time.paused);
}

#[test]
fn scale_clamps_and_slow_toggles_around_one() {
    let mut time = Time::new(120);
    time.toggle_slow();
    near(time.scale, 0.1);
    time.toggle_slow();
    near(time.scale, 1.0);
    time.set_scale(9.0);
    near(time.scale, 2.0);
    time.set_scale(-4.0);
    near(time.scale, 0.1);
    time.set_scale(f32::NAN);
    near(time.scale, 1.0);
    time.set_scale(f32::INFINITY);
    near(time.scale, 1.0);
    assert_eq!(std::mem::size_of::<Time>(), 48);
}
