use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use rinne::config::{ConfigError, ConfigErrorKind, EngineConfig, WindowConfig, load, save};

fn scratch(name: &str) -> PathBuf {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("rinne-r004-{name}-{n}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("create temp dir");
    dir
}

fn expect_config(path: &Path) -> EngineConfig {
    let loaded = EngineConfig::load_or_create(path).expect("load");
    assert!(
        loaded.warning.is_none(),
        "{}",
        loaded.warning.as_ref().unwrap()
    );
    loaded.config
}

fn assert_parse_at(err: &ConfigError, path: &Path, line: usize) {
    assert_eq!(err.kind, ConfigErrorKind::Parse);
    let col = err.col.expect("parse error has a column");
    let shown = err.to_string();
    let prefix = format!("{}:{line}:{col}: ", path.display());
    assert!(shown.starts_with(&prefix), "{shown}");
    assert!(shown.contains(&path.display().to_string()), "{shown}");
}

#[test]
fn round_trip_defaults() {
    let path = scratch("round-trip").join("engine.ron");
    save(&path, &EngineConfig::default()).unwrap();
    assert!(path.is_file());
    assert_eq!(expect_config(&path), EngineConfig::default());
}

#[test]
fn missing_log_filter_defaults_to_info() {
    let path = scratch("missing-filter").join("engine.ron");
    std::fs::write(&path, "(version: 1,)").unwrap();
    let loaded = load::<EngineConfig>(&path).unwrap();
    assert_eq!(loaded.log_filter, "info");
    assert_eq!(loaded, EngineConfig::default());
}

#[test]
fn empty_struct_uses_defaults() {
    let path = scratch("empty").join("engine.ron");
    std::fs::write(&path, "()").unwrap();
    let loaded = load::<EngineConfig>(&path).unwrap();
    assert_eq!(loaded.version, 1);
    assert_eq!(loaded.log_filter, "info");
}

#[test]
fn unknown_field_is_a_parse_error_and_keeps_the_file() {
    let path = scratch("unknown").join("engine.ron");
    let body = "(version: 1,\n    not_a_field: true)";
    std::fs::write(&path, body).unwrap();
    let before = std::fs::read(&path).unwrap();
    let err = load::<EngineConfig>(&path).unwrap_err();
    assert_parse_at(&err, &path, 2);
    let err = EngineConfig::load_or_create(&path).unwrap_err();
    assert_eq!(err.kind, ConfigErrorKind::Parse);
    assert_eq!(std::fs::read(&path).unwrap(), before);
}

#[test]
fn missing_file_is_not_found_until_load_or_create() {
    let path = scratch("missing").join("engine.ron");
    let err = load::<EngineConfig>(&path).unwrap_err();
    assert_eq!(err.kind, ConfigErrorKind::NotFound);
    assert!(!path.exists());
    let first = expect_config(&path);
    assert_eq!(first, EngineConfig::default());
    assert!(path.is_file());
    let second = expect_config(&path);
    assert_eq!(second, first);
}

#[test]
fn wrong_version_is_reported_and_kept() {
    let path = scratch("version").join("engine.ron");
    let body = "(version: 99, log_filter: \"info\")";
    std::fs::write(&path, body).unwrap();
    let before = std::fs::read(&path).unwrap();
    let loaded = load::<EngineConfig>(&path).unwrap();
    assert_eq!(loaded.version, 99);
    let err = EngineConfig::load_or_create(&path).unwrap_err();
    assert_eq!(err.kind, ConfigErrorKind::Version);
    let shown = err.to_string();
    assert!(shown.contains(&path.display().to_string()), "{shown}");
    assert!(shown.contains("expected version 1, found 99"), "{shown}");
    assert_eq!(std::fs::read(&path).unwrap(), before);
}

#[test]
fn newer_file_with_new_fields_reports_its_version() {
    let path = scratch("newer").join("engine.ron");
    let body = "(version: 2, log_filter: \"info\", new_field: 1)";
    std::fs::write(&path, body).unwrap();
    let err = EngineConfig::load_or_create(&path).unwrap_err();
    assert_eq!(err.kind, ConfigErrorKind::Version);
    assert!(err.to_string().contains("found 2"), "{err}");
    assert_eq!(std::fs::read(&path).unwrap(), body.as_bytes());
}

#[test]
fn unknown_field_at_the_current_version_stays_a_parse_error() {
    let path = scratch("same-version").join("engine.ron");
    std::fs::write(&path, "(version: 1, new_field: 1)").unwrap();
    let err = EngineConfig::load_or_create(&path).unwrap_err();
    assert_eq!(err.kind, ConfigErrorKind::Parse);
}

#[test]
fn overlapping_creates_leave_a_readable_file() {
    let path = scratch("overlap").join("engine.ron");
    let mut handles = Vec::new();
    for _ in 0..8 {
        let path = path.clone();
        handles.push(std::thread::spawn(move || expect_config(&path)));
    }
    for handle in handles {
        assert_eq!(handle.join().expect("thread"), EngineConfig::default());
    }
    assert_eq!(
        load::<EngineConfig>(&path).unwrap(),
        EngineConfig::default()
    );
}

#[test]
fn utf8_bom_is_ignored() {
    let path = scratch("bom").join("engine.ron");
    std::fs::write(&path, "\u{feff}(version: 1, log_filter: \"info\")").unwrap();
    assert_eq!(
        load::<EngineConfig>(&path).unwrap(),
        EngineConfig::default()
    );

    let newer = scratch("bom-newer").join("engine.ron");
    let body = "\u{feff}(version: 2, log_filter: \"info\", new_field: 1)";
    std::fs::write(&newer, body).unwrap();
    let err = EngineConfig::load_or_create(&newer).unwrap_err();
    assert_eq!(err.kind, ConfigErrorKind::Version);
    assert!(err.to_string().contains("found 2"), "{err}");
    assert_eq!(std::fs::read(&newer).unwrap(), body.as_bytes());
}

#[test]
fn failed_create_returns_defaults_and_a_warning() {
    let dir = scratch("unwritable").join("ro");
    std::fs::create_dir(&dir).unwrap();
    let mut perms = std::fs::metadata(&dir).unwrap().permissions();
    perms.set_readonly(true);
    std::fs::set_permissions(&dir, perms).unwrap();
    let path = dir.join("engine.ron");
    let loaded = EngineConfig::load_or_create(&path).unwrap();
    assert_eq!(loaded.config, EngineConfig::default());
    let warning = loaded.warning.expect("create failure is a warning");
    assert_eq!(warning.kind, ConfigErrorKind::Io);
    let shown = warning.to_string();
    assert!(shown.contains("could not create the file"), "{shown}");
    assert!(shown.contains("using defaults"), "{shown}");
    assert!(!path.exists());
}

#[test]
fn missing_parent_directory_is_an_error() {
    let path = scratch("missing-parent").join("nope").join("engine.ron");
    let err = EngineConfig::load_or_create(&path).unwrap_err();
    assert_eq!(err.kind, ConfigErrorKind::NotFound);
    let shown = err.to_string();
    assert!(shown.contains("No such file"), "{shown}");
    assert!(!shown.contains("using defaults"), "{shown}");
    assert!(!path.exists());
}

#[test]
fn missing_vsync_and_fullscreen_keep_their_defaults() {
    let path = scratch("window-defaults").join("engine.ron");
    std::fs::write(&path, "(version: 1, window: (size: (1280, 720),))").unwrap();
    let loaded = expect_config(&path);
    assert!(loaded.window.vsync);
    assert!(!loaded.window.fullscreen);
}

#[test]
fn vsync_and_fullscreen_round_trip() {
    let path = scratch("window-flags").join("engine.ron");
    let mut config = EngineConfig::default();
    config.window.vsync = true;
    config.window.fullscreen = true;
    save(&path, &config).unwrap();
    let loaded = expect_config(&path);
    assert!(loaded.window.vsync);
    assert!(loaded.window.fullscreen);

    let path = scratch("window-vsync-off").join("engine.ron");
    std::fs::write(
        &path,
        "(version: 1, window: (size: (800, 600), vsync: false, fullscreen: true,))",
    )
    .unwrap();
    let loaded = expect_config(&path);
    assert!(!loaded.window.vsync);
    assert!(loaded.window.fullscreen);
    assert_eq!(loaded.window.size, (800, 600));
}

#[test]
fn old_file_with_version_and_log_filter_uses_the_default_window() {
    let path = scratch("old-window").join("engine.ron");
    std::fs::write(&path, "(version: 1, log_filter: \"info\")").unwrap();
    let loaded = expect_config(&path);
    assert_eq!(loaded.window, WindowConfig::default());
    assert_eq!(loaded.log_filter, "info");
}

fn assert_out_of_range(body: &str, field: &str, value: u32) {
    let path = scratch("range").join("engine.ron");
    std::fs::write(&path, body).unwrap();
    let before = std::fs::read(&path).unwrap();
    let err = EngineConfig::load_or_create(&path).unwrap_err();
    assert_eq!(err.kind, ConfigErrorKind::Range);
    assert_eq!(err.line, None);
    assert_eq!(err.col, None);
    let shown = err.to_string();
    let prefix = format!("{}: {field}: {value} out of range", path.display());
    assert!(shown.starts_with(&prefix), "{shown}");
    assert_eq!(std::fs::read(&path).unwrap(), before);
}

#[test]
fn zero_frame_arena_is_out_of_range_and_keeps_the_file() {
    assert_out_of_range(
        "(version: 1, budgets: (frame_arena_kib: 0,))",
        "frame_arena_kib",
        0,
    );
}

#[test]
fn max_frame_arena_is_out_of_range_and_keeps_the_file() {
    assert_out_of_range(
        "(version: 1, budgets: (frame_arena_kib: 4294967295,))",
        "frame_arena_kib",
        u32::MAX,
    );
}

#[test]
fn zero_window_width_is_out_of_range_and_keeps_the_file() {
    assert_out_of_range("(version: 1, window: (size: (0, 720),))", "size", 0);
}

#[test]
fn tall_window_is_out_of_range_and_keeps_the_file() {
    assert_out_of_range(
        "(version: 1, window: (size: (800, 16385),))",
        "size",
        16_385,
    );
}

#[test]
fn max_window_side_loads() {
    let path = scratch("window-max").join("engine.ron");
    std::fs::write(&path, "(version: 1, window: (size: (1, 16384),))").unwrap();
    let loaded = expect_config(&path);
    assert_eq!(loaded.window.size, (1, 16_384));
}

#[test]
fn load_parses_a_zero_window_side() {
    let path = scratch("load-window-zero").join("engine.ron");
    std::fs::write(&path, "(version: 1, window: (size: (0, 720),))").unwrap();
    let loaded = load::<EngineConfig>(&path).unwrap();
    assert_eq!(loaded.window.size, (0, 720));
}

#[test]
fn frame_arena_of_128_kib_loads() {
    let path = scratch("arena-128").join("engine.ron");
    std::fs::write(&path, "(version: 1, budgets: (frame_arena_kib: 128,))").unwrap();
    let loaded = expect_config(&path);
    assert_eq!(loaded.budgets.frame_arena_kib, 128);
}

#[test]
fn load_parses_a_zero_frame_arena() {
    let path = scratch("load-zero").join("engine.ron");
    let body = "(version: 1, budgets: (frame_arena_kib: 0,))";
    std::fs::write(&path, body).unwrap();
    let loaded = load::<EngineConfig>(&path).unwrap();
    assert_eq!(loaded.budgets.frame_arena_kib, 0);
}

#[test]
fn save_twice_leaves_the_file_and_no_tmp() {
    let dir = scratch("save-twice");
    let path = dir.join("engine.ron");
    save(&path, &EngineConfig::default()).unwrap();
    save(&path, &EngineConfig::default()).unwrap();
    let mut names: Vec<_> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect();
    names.sort();
    assert_eq!(names, vec![std::ffi::OsString::from("engine.ron")]);
    assert_eq!(
        load::<EngineConfig>(&path).unwrap(),
        EngineConfig::default()
    );
}
