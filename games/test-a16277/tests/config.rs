use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU64, Ordering};

fn scratch(name: &str) -> PathBuf {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let dir =
        std::env::temp_dir().join(format!("rinne-r004-game-{name}-{n}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("create temp dir");
    dir
}

fn run(config: Option<&Path>, rust_log: Option<&str>, cwd: Option<&Path>) -> Output {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_test-a16277"));
    if let Some(dir) = cwd {
        cmd.current_dir(dir);
    }
    cmd.env_remove("RUST_LOG");
    cmd.env_remove("RINNE_CONFIG");
    if let Some(path) = config {
        cmd.env("RINNE_CONFIG", path);
    }
    if let Some(value) = rust_log {
        cmd.env("RUST_LOG", value);
    }
    cmd.output().expect("run test-a16277")
}

fn stderr(out: &Output) -> String {
    String::from_utf8_lossy(&out.stderr).into_owned()
}

fn assert_ok(out: &Output) -> String {
    let err = stderr(out);
    assert!(out.status.success(), "{err}");
    assert!(out.stdout.is_empty(), "logs must not go to stdout");
    err
}

fn write_config(name: &str, body: &str) -> PathBuf {
    let path = scratch(name).join("rinne.ron");
    std::fs::write(&path, body).expect("write config");
    path
}

#[test]
fn config_is_beside_the_executable_not_the_working_directory() {
    let dir = scratch("exe-cwd");
    let out = run(None, None, Some(&dir));
    assert_ok(&out);
    assert!(!dir.join("rinne.ron").exists());
    let beside = Path::new(env!("CARGO_BIN_EXE_test-a16277"))
        .parent()
        .expect("binary has a parent")
        .join("rinne.ron");
    assert!(
        beside.is_file(),
        "expected {} after the run",
        beside.display()
    );
}

#[test]
fn missing_private_config_is_created() {
    let path = scratch("missing").join("rinne.ron");
    assert!(!path.exists());
    let err = assert_ok(&run(Some(&path), None, None));
    assert!(
        err.contains("INFO test_a16277: test-a16277 running on rinne"),
        "{err}"
    );
    let body = std::fs::read_to_string(&path).unwrap();
    assert!(body.contains("log_filter"), "{body}");
}

#[test]
fn typo_field_fails_and_keeps_the_file() {
    let body = "(version: 1,\n    not_a_field: true)";
    let path = write_config("typo", body);
    let before = std::fs::read(&path).unwrap();
    let out = run(Some(&path), None, None);
    assert_eq!(out.status.code(), Some(1));
    assert!(out.stdout.is_empty(), "logs must not go to stdout");
    let err = stderr(&out);
    let marker = format!("{}:2:", path.display());
    let Some(after) = err.split(&marker).nth(1) else {
        panic!("{err}");
    };
    let col: String = after.chars().take_while(|c| c.is_ascii_digit()).collect();
    assert!(!col.is_empty(), "{err}");
    assert!(err.contains(&format!("{marker}{col}:")), "{err}");
    assert_eq!(std::fs::read(&path).unwrap(), before);
}

#[test]
fn log_filter_debug_prints_the_debug_line() {
    let path = write_config("debug-filter", "(version: 1, log_filter: \"debug\")");
    let err = assert_ok(&run(Some(&path), None, None));
    assert!(err.contains("DEBUG test_a16277: package version"), "{err}");
}

#[test]
fn bad_log_filter_falls_back_to_info() {
    let path = write_config(
        "bad-filter",
        "(version: 1, log_filter: \"not a filter ===\")",
    );
    let err = assert_ok(&run(Some(&path), None, None));
    assert!(
        err.contains("log_filter") && err.contains("is invalid"),
        "{err}"
    );
    assert!(err.contains("INFO test_a16277:"), "{err}");
    assert!(!err.contains("DEBUG"), "{err}");
}

#[test]
fn empty_log_filter_uses_info() {
    let path = write_config("empty-filter", "(version: 1, log_filter: \"\")");
    let err = assert_ok(&run(Some(&path), None, None));
    assert!(err.contains("log_filter is empty"), "{err}");
    assert!(err.contains("INFO test_a16277:"), "{err}");
    assert!(!err.contains("DEBUG"), "{err}");
}

#[test]
fn blank_log_filter_uses_info() {
    let path = write_config("blank-filter", "(version: 1, log_filter: \"  \")");
    let err = assert_ok(&run(Some(&path), None, None));
    assert!(err.contains("log_filter is empty"), "{err}");
    assert!(err.contains("INFO test_a16277:"), "{err}");
    assert!(!err.contains("DEBUG"), "{err}");
}

#[test]
fn rust_log_warn_overrides_debug_filter() {
    let path = write_config("override-warn", "(version: 1, log_filter: \"debug\")");
    let err = assert_ok(&run(Some(&path), Some("warn"), None));
    assert!(err.is_empty(), "{err}");
}

#[test]
fn rust_log_debug_overrides_warn_filter() {
    let path = write_config("override-debug", "(version: 1, log_filter: \"warn\")");
    let err = assert_ok(&run(Some(&path), Some("debug"), None));
    assert!(err.contains("DEBUG test_a16277: package version"), "{err}");
}
