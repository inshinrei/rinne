//! R-003 acceptance: the binary logs its startup lines with a module target, and `RUST_LOG`
//! overrides the default filter.

use std::process::{Command, Output};
use std::sync::atomic::{AtomicU64, Ordering};

fn run(rust_log: Option<&str>) -> Output {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("rinne-r003-log-{}-{n}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("create temp dir");
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_test-a16277"));
    cmd.env_remove("RUST_LOG");
    cmd.env("RINNE_SMOKE", "1");
    cmd.env("RINNE_CONFIG", dir.join("rinne.ron"));
    cmd.env("RINNE_INPUT", dir.join("input.ron"));
    cmd.env("RINNE_TUNING", dir.join("tuning.ron"));
    if let Some(value) = rust_log {
        cmd.env("RUST_LOG", value);
    }
    cmd.output().expect("run test-a16277")
}

fn stderr(out: &Output) -> String {
    String::from_utf8_lossy(&out.stderr).into_owned()
}

#[test]
fn default_filter_logs_the_info_line_to_stderr() {
    let out = run(None);
    assert!(out.status.success());
    assert!(out.stdout.is_empty(), "logs must not go to stdout");
    let err = stderr(&out);
    assert!(
        err.contains("INFO test_a16277: test-a16277 running on rinne"),
        "{err}"
    );
    assert!(!err.contains("DEBUG"), "{err}");
}

#[test]
fn rust_log_debug_adds_the_debug_line() {
    let err = stderr(&run(Some("debug")));
    assert!(err.contains("DEBUG test_a16277: package version"), "{err}");
}

#[test]
fn rust_log_warn_silences_the_info_line() {
    // winit warns when the X server has no XSETTINGS owner. The game target stays quiet.
    let err = stderr(&run(Some("warn")));
    assert!(
        err.lines().all(|line| line.contains("WARN winit::")),
        "{err}"
    );
}

#[test]
fn empty_rust_log_uses_the_default() {
    let err = stderr(&run(Some("")));
    assert!(err.contains("INFO test_a16277:"), "{err}");
}

#[test]
fn blank_rust_log_uses_the_default() {
    let err = stderr(&run(Some("  ")));
    assert!(err.contains("INFO test_a16277:"), "{err}");
    assert!(!err.contains("is invalid"), "{err}");
}

#[test]
fn bad_rust_log_reports_and_uses_the_default() {
    let err = stderr(&run(Some("debug,garbage===")));
    assert!(
        err.contains("RUST_LOG") && err.contains("is invalid"),
        "{err}"
    );
    assert!(err.contains("INFO test_a16277:"), "{err}");
    assert!(!err.contains("DEBUG"), "{err}");
}
