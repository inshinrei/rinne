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
    cmd.env("RINNE_SMOKE", "1");
    cmd.env("RINNE_INPUT", scratch("input").join("input.ron"));
    cmd.env("RINNE_TUNING", scratch("tuning").join("tuning.ron"));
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
    // Run a copy of the binary from a private directory, so the test never reads or writes
    // the `rinne.ron` a developer keeps beside `target/debug/test-a16277`.
    let root = scratch("exe-cwd");
    let exe_dir = root.join("bin");
    let cwd = root.join("cwd");
    std::fs::create_dir_all(&exe_dir).unwrap();
    std::fs::create_dir_all(&cwd).unwrap();
    let exe = exe_dir.join(
        Path::new(env!("CARGO_BIN_EXE_test-a16277"))
            .file_name()
            .unwrap(),
    );
    std::fs::copy(env!("CARGO_BIN_EXE_test-a16277"), &exe).unwrap();
    let mut cmd = Command::new(&exe);
    cmd.current_dir(&cwd)
        .env_remove("RUST_LOG")
        .env_remove("RINNE_CONFIG")
        .env("RINNE_SMOKE", "1")
        .env("RINNE_INPUT", root.join("input.ron"))
        .env("RINNE_TUNING", root.join("tuning.ron"));
    let out = cmd.output().expect("run the copied binary");
    assert_ok(&out);
    assert!(!cwd.join("rinne.ron").exists());
    assert!(exe_dir.join("rinne.ron").is_file());
    assert!(root.join("tuning.ron").is_file());
    assert!(!exe_dir.join("tuning.ron").exists());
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
    // winit warns when the X server has no XSETTINGS owner. The game target stays quiet.
    let err = assert_ok(&run(Some(&path), Some("warn"), None));
    assert!(
        err.lines().all(|line| line.contains("WARN winit::")),
        "{err}"
    );
}

#[test]
fn rust_log_debug_overrides_warn_filter() {
    let path = write_config("override-debug", "(version: 1, log_filter: \"warn\")");
    let err = assert_ok(&run(Some(&path), Some("debug"), None));
    assert!(err.contains("DEBUG test_a16277: package version"), "{err}");
}

#[test]
fn unwritable_directory_warns_and_continues() {
    let dir = scratch("unwritable").join("ro");
    std::fs::create_dir(&dir).unwrap();
    let mut perms = std::fs::metadata(&dir).unwrap().permissions();
    perms.set_readonly(true);
    std::fs::set_permissions(&dir, perms).unwrap();
    let path = dir.join("rinne.ron");
    let out = run(Some(&path), None, None);
    let err = assert_ok(&out);
    assert!(err.contains("could not create the file"), "{err}");
    assert!(err.contains("using defaults"), "{err}");
    assert!(
        err.contains("INFO test_a16277: test-a16277 running on rinne"),
        "{err}"
    );
    assert!(!path.exists());
}

#[test]
fn missing_config_directory_exits() {
    let path = scratch("missing-dir").join("nope").join("rinne.ron");
    let out = run(Some(&path), None, None);
    assert_eq!(out.status.code(), Some(1), "{}", stderr(&out));
    assert!(out.stdout.is_empty(), "logs must not go to stdout");
    let err = stderr(&out);
    assert!(err.contains("No such file"), "{err}");
    assert!(!err.contains("using defaults"), "{err}");
    assert!(!err.contains("INFO"), "{err}");
    assert!(!path.exists());
}
