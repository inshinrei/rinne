use rinne::config::{ConfigErrorKind, EngineConfig};
use rinne::{Game, RinneError, run};

struct Idle;

impl Game for Idle {}

#[test]
fn run_rejects_a_hand_built_zero_frame_arena() {
    let mut config = EngineConfig::default();
    config.budgets.frame_arena_kib = 0;
    let err = run(config, Idle).expect_err("zero frame arena");
    let RinneError::Config(err) = err else {
        panic!("expected a config error");
    };
    assert_eq!(err.kind, ConfigErrorKind::Range);
    assert_eq!(err.line, None);
    assert_eq!(err.col, None);
    assert_eq!(err.to_string(), "config: frame_arena_kib: 0 out of range");
}

#[test]
fn run_rejects_a_hand_built_zero_window_side() {
    let mut config = EngineConfig::default();
    config.window.size = (0, 720);
    let err = run(config, Idle).expect_err("zero window side");
    let RinneError::Config(err) = err else {
        panic!("expected a config error");
    };
    assert_eq!(err.kind, ConfigErrorKind::Range);
    assert_eq!(err.to_string(), "config: size: 0 out of range");
}
