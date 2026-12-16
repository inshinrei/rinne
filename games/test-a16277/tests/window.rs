//! R-010 acceptance: the window logs its scale, a resize reaches 800x600, and a
//! zero frame arena exits 1 instead of panicking.

use std::process::{Command, Output};
use std::sync::atomic::{AtomicU64, Ordering};

fn scratch(name: &str) -> std::path::PathBuf {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "rinne-r010-window-{name}-{n}-{}",
        std::process::id()
    ));
    std::fs::create_dir_all(&dir).expect("create temp dir");
    dir
}

fn run(smoke: &str, config_body: Option<&str>) -> Output {
    let dir = scratch(smoke);
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_test-a16277"));
    cmd.env_remove("RUST_LOG");
    cmd.env("RINNE_SMOKE", smoke);
    cmd.env("RINNE_CONFIG", dir.join("rinne.ron"));
    if let Some(body) = config_body {
        std::fs::write(dir.join("rinne.ron"), body).expect("write config");
    }
    cmd.output().expect("run test-a16277")
}

fn stderr(out: &Output) -> String {
    String::from_utf8_lossy(&out.stderr).into_owned()
}

fn finite_after(err: &str, marker: &str) -> f64 {
    let Some((_, rest)) = err.split_once(marker) else {
        panic!("{err}");
    };
    let Some(token) = rest.split_whitespace().next() else {
        panic!("{err}");
    };
    token
        .parse()
        .unwrap_or_else(|_| panic!("{token} is not a number in {err}"))
}

#[test]
fn close_logs_scale_and_size() {
    let out = run("1", None);
    let err = stderr(&out);
    assert!(out.status.success(), "{err}");
    assert!(out.stdout.is_empty(), "logs must not go to stdout");
    assert!(err.contains("scale_factor "), "{err}");
    assert!(finite_after(&err, "scale_factor ").is_finite(), "{err}");
    assert!(err.contains("physical_size "), "{err}");
    assert!(!err.contains("out of memory"), "{err}");
}

#[test]
fn resize_reaches_800_by_600() {
    let out = run("resize", None);
    let err = stderr(&out);
    assert!(out.status.success(), "{err}");
    assert!(err.contains("resized 800x600"), "{err}");
}

#[test]
fn zero_frame_arena_exits_instead_of_panicking() {
    let out = run("1", Some("(version: 1, budgets: (frame_arena_kib: 0,))"));
    let err = stderr(&out);
    assert_eq!(out.status.code(), Some(1), "{err}");
    assert!(err.contains(": frame_arena_kib: 0 out of range"), "{err}");
    assert!(!err.contains("panicked"), "{err}");
    assert!(!err.contains("out of memory"), "{err}");
}
