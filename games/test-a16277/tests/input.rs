use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

fn scratch() -> std::path::PathBuf {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("rinne-r022-proc-{n}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("create temp dir");
    dir
}

#[test]
fn a_newer_bindings_version_exits_before_the_window() {
    let dir = scratch();
    let input = dir.join("input.ron");
    std::fs::write(&input, "(version: 2)\n").expect("write bindings");
    let out = Command::new(env!("CARGO_BIN_EXE_test-a16277"))
        .env_remove("RUST_LOG")
        .env("RINNE_CONFIG", dir.join("rinne.ron"))
        .env("RINNE_INPUT", &input)
        .env("RINNE_TUNING", dir.join("tuning.ron"))
        .output()
        .expect("run test-a16277");
    assert_eq!(out.status.code(), Some(1));
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(err.contains("found 2"), "{err}");
}
