#[path = "window/debug_smoke.rs"]
mod debug_smoke;
#[path = "window/level_smoke.rs"]
mod level_smoke;
#[path = "window/orbit_smoke.rs"]
mod orbit_smoke;
#[path = "window/overlay_smoke.rs"]
mod overlay_smoke;
#[path = "window/phases_smoke.rs"]
mod phases_smoke;
#[path = "window/walk_smoke.rs"]
mod walk_smoke;

use std::io::Read;
use std::process::{Child, Command, Output, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::thread;
use std::time::{Duration, Instant};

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
    run_until(smoke, config_body, None, None, |_| {})
}

fn run_tuned(smoke: &str, tuning_body: &str) -> Output {
    run_until(smoke, None, Some(tuning_body), None, |_| {})
}

#[cfg(debug_assertions)]
fn run_fed(smoke: &str) -> Output {
    run_until(smoke, None, None, Some("glue"), |_| {})
}

fn window_lock() -> std::sync::MutexGuard<'static, ()> {
    static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
    LOCK.lock().unwrap_or_else(|err| err.into_inner())
}

fn run_until(
    smoke: &str,
    config_body: Option<&str>,
    tuning_body: Option<&str>,
    feed: Option<&str>,
    on_ready: impl FnOnce(u32),
) -> Output {
    let _one_window = window_lock();
    let mut on_ready = Some(on_ready);
    let dir = scratch(smoke);
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_test-a16277"));
    cmd.env_remove("RUST_LOG");
    cmd.env("RINNE_SMOKE", smoke);
    if let Some(name) = feed {
        cmd.env("RINNE_FEED", name);
        if name == "overlay" {
            cmd.env("RUST_LOG", "info,rinne::render::egui_pass=debug");
        }
    }
    cmd.env("RINNE_CONFIG", dir.join("rinne.ron"));
    cmd.env("RINNE_INPUT", dir.join("input.ron"));
    cmd.env("RINNE_TUNING", dir.join("tuning.ron"));
    cmd.stdout(Stdio::piped());
    cmd.stderr(Stdio::piped());
    for (name, body) in [("rinne.ron", config_body), ("tuning.ron", tuning_body)] {
        if let Some(text) = body {
            std::fs::write(dir.join(name), text).expect("write smoke file");
        }
    }
    let mut child = Reap(Some(cmd.spawn().expect("run test-a16277")));
    let stdout = child
        .0
        .as_mut()
        .expect("child")
        .stdout
        .take()
        .expect("stdout");
    let stderr = child
        .0
        .as_mut()
        .expect("child")
        .stderr
        .take()
        .expect("stderr");
    let seen = Arc::new(AtomicBool::new(false));
    let seen_reader = Arc::clone(&seen);
    let stdout_thread = thread::spawn(move || read_all(stdout));
    let stderr_thread = thread::spawn(move || read_until(stderr, b"physical_size", &seen_reader));
    let started = Instant::now();
    let status = loop {
        if seen.load(Ordering::Relaxed)
            && let Some(close) = on_ready.take()
        {
            close(child.0.as_ref().expect("child").id());
        }
        match child.0.as_mut().expect("child").try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if started.elapsed() > Duration::from_secs(20) => {
                let status = child.finish();
                let err =
                    String::from_utf8_lossy(&stderr_thread.join().expect("stderr")).into_owned();
                let _ = stdout_thread.join();
                panic!("timed out ({status}):\n{err}");
            }
            Ok(None) => thread::sleep(Duration::from_millis(20)),
            Err(err) => panic!("wait: {err}"),
        }
    };
    child.0 = None;
    Output {
        status,
        stdout: stdout_thread.join().expect("stdout"),
        stderr: stderr_thread.join().expect("stderr"),
    }
}

struct Reap(Option<Child>);

impl Reap {
    fn finish(&mut self) -> std::process::ExitStatus {
        let mut child = self.0.take().expect("child");
        let _ = child.kill();
        child.wait().expect("wait for killed test game")
    }
}

impl Drop for Reap {
    fn drop(&mut self) {
        if let Some(mut child) = self.0.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

fn read_all(mut pipe: impl Read) -> Vec<u8> {
    let mut buf = Vec::new();
    let _ = pipe.read_to_end(&mut buf);
    buf
}

fn read_until(mut pipe: impl Read, marker: &[u8], seen: &AtomicBool) -> Vec<u8> {
    let mut buf = Vec::new();
    let mut tmp = [0; 256];
    loop {
        match pipe.read(&mut tmp) {
            Ok(0) | Err(_) => break,
            Ok(n) => {
                buf.extend_from_slice(&tmp[..n]);
                if !seen.load(Ordering::Relaxed)
                    && buf.windows(marker.len()).any(|window| window == marker)
                {
                    seen.store(true, Ordering::Relaxed);
                }
            }
        }
    }
    buf
}

fn stderr(out: &Output) -> String {
    String::from_utf8_lossy(&out.stderr).into_owned()
}

fn shutdowns(err: &str) -> usize {
    err.lines()
        .filter(|line| line.contains("test_a16277: shutdown"))
        .count()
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

#[cfg(any(target_os = "macos", target_os = "linux"))]
fn request_platform_close(pid: u32, title: &str) {
    let deadline = Instant::now() + Duration::from_secs(8);
    let mut last = String::new();
    while Instant::now() < deadline {
        match platform_close(pid, title, deadline) {
            Ok(()) => return,
            Err(err) => last = err,
        }
        thread::sleep(Duration::from_millis(50));
    }
    panic!("could not close window {title} of pid {pid}: {last}");
}

#[cfg(target_os = "macos")]
fn platform_close(pid: u32, _title: &str, deadline: Instant) -> Result<(), String> {
    let script = r#"on run argv
  set targetPid to (item 1 of argv) as integer
  tell application "System Events"
    tell (first process whose unix id is targetPid)
      click (first button of window 1 whose subrole is "AXCloseButton")
    end tell
  end tell
end run"#;
    let mut child = Command::new("osascript")
        .arg("-")
        .arg(pid.to_string())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|err| err.to_string())?;
    use std::io::Write;
    child
        .stdin
        .take()
        .expect("osascript stdin")
        .write_all(script.as_bytes())
        .map_err(|err| err.to_string())?;
    let out = wait_until(child, deadline)?;
    if out.status.success() {
        Ok(())
    } else {
        Err(format!(
            "{}{}",
            String::from_utf8_lossy(&out.stderr),
            String::from_utf8_lossy(&out.stdout)
        ))
    }
}

#[cfg(target_os = "macos")]
fn wait_until(mut child: Child, deadline: Instant) -> Result<Output, String> {
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                let mut stdout = Vec::new();
                let mut stderr = Vec::new();
                if let Some(pipe) = child.stdout.as_mut() {
                    pipe.read_to_end(&mut stdout)
                        .map_err(|err| err.to_string())?;
                }
                if let Some(pipe) = child.stderr.as_mut() {
                    pipe.read_to_end(&mut stderr)
                        .map_err(|err| err.to_string())?;
                }
                return Ok(Output {
                    status,
                    stdout,
                    stderr,
                });
            }
            Ok(None) if Instant::now() >= deadline => {
                let _ = child.kill();
                let _ = child.wait();
                return Err("osascript timed out".to_string());
            }
            Ok(None) => thread::sleep(Duration::from_millis(20)),
            Err(err) => return Err(err.to_string()),
        }
    }
}

#[cfg(target_os = "linux")]
fn platform_close(_pid: u32, title: &str, _deadline: Instant) -> Result<(), String> {
    wm_delete::send(title)
}

#[test]
fn cursor_capture_logs_locked_or_confined() {
    let out = run("cursor", None);
    let err = stderr(&out);
    assert!(out.status.success(), "{err}");
    assert!(out.stdout.is_empty(), "logs must not go to stdout");
    assert!(
        err.contains("cursor Locked") || err.contains("cursor Confined"),
        "{err}"
    );
    assert!(!err.contains("cursor Free"), "{err}");
}

#[test]
fn look_smoke_logs_the_latched_yaw() {
    let out = run("look", None);
    let err = stderr(&out);
    assert!(out.status.success(), "{err}");
    assert!(out.stdout.is_empty(), "logs must not go to stdout");
    assert!(err.contains("look_yaw "), "{err}");
    let yaw = finite_after(&err, "look_yaw ");
    assert!(yaw.is_finite(), "{err}");
    assert!(yaw.abs() > 0.2, "{err}");
}

#[cfg(debug_assertions)]
#[test]
fn glue_smoke_checks_the_loop_look_path() {
    let out = run_fed("glue");
    let err = stderr(&out);
    assert!(out.status.success(), "{err}");
    assert!(out.stdout.is_empty(), "logs must not go to stdout");
    let samples = glue_samples(&err);
    assert_eq!(samples.len(), 7, "{err}");
    let base_yaw = samples[0][1];
    let base_fx = samples[0][3];
    assert!((samples[1][1] - base_yaw).abs() < 0.05, "{err}");
    let turned = samples[3][1] - base_yaw;
    assert!((turned - 0.8).abs() < 0.05, "{err}");
    assert!((samples[3][3] - base_fx).abs() > 0.2, "{err}");
    assert!((samples[6][1] - samples[3][1]).abs() < 0.05, "{err}");
    assert!(samples[6][4] > 0.0, "{err}");
    assert!(samples[6][2].abs() > 0.2, "{err}");
}

#[cfg(debug_assertions)]
fn glue_samples(err: &str) -> Vec<[f64; 5]> {
    let mut out = Vec::new();
    for line in err.lines() {
        let Some((_, rest)) = line.split_once("glue ") else {
            continue;
        };
        let mut nums = [0.0; 5];
        let mut count = 0;
        for token in rest.split_whitespace() {
            if count == 5 {
                break;
            }
            let Ok(value) = token.parse::<f64>() else {
                break;
            };
            nums[count] = value;
            count += 1;
        }
        if count == 5 {
            out.push(nums);
        }
    }
    out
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
    assert_eq!(shutdowns(&err), 1, "{err}");
    assert!(!err.contains("out of memory"), "{err}");
    assert!(!err.contains("glue "), "{err}");
}

fn assert_resize(body: &str, present: &str) {
    let out = run("resize", Some(body));
    let err = stderr(&out);
    assert!(out.status.success(), "{err}");
    assert!(out.stdout.is_empty(), "logs must not go to stdout");
    assert!(err.contains("resized 800x600"), "{err}");
    let ends = |suffix: &str| err.lines().any(|line| line.ends_with(suffix));
    assert!(ends("drawn 800x600"), "{err}");
    assert!(ends(present), "{err}");
    assert!(ends("gpu_creations 0"), "{err}");
}

#[test]
fn resize_reaches_800_by_600() {
    assert_resize(
        "(version: 1, window: (size: (1280, 720), vsync: true,))",
        "present_mode Fifo",
    );
}

#[test]
fn resize_without_vsync_reports_auto_no_vsync() {
    assert_resize(
        "(version: 1, window: (size: (1280, 720), vsync: false,))",
        "present_mode AutoNoVsync",
    );
}

#[test]
fn surface_second_draw_creates_nothing_and_zero_size_keeps_config() {
    let out = run("surface", None);
    let err = stderr(&out);
    assert!(out.status.success(), "{err}");
    assert!(out.stdout.is_empty(), "logs must not go to stdout: {err}");
    assert!(
        err.lines().any(|line| line.ends_with("frame_creations 0")),
        "{err}"
    );
    assert!(
        err.lines()
            .any(|line| line.ends_with("same_size_creations 0")),
        "{err}"
    );
    assert!(
        err.lines()
            .any(|line| line.ends_with("new_size_creations 2")),
        "{err}"
    );
    let before = size_after(&err, "configured_before");
    let after = size_after(&err, "configured_after");
    assert_eq!(before, after, "{err}");
    assert!(before.0 > 0 && before.1 > 0, "{err}");
}

#[cfg(feature = "alloc-count")]
#[test]
fn alloc_frames_charge_wgpu_not_ours() {
    let out = run("alloc", None);
    let err = stderr(&out);
    assert!(out.status.success(), "{err}");
    assert!(out.stdout.is_empty(), "logs must not go to stdout: {err}");
    assert!(
        err.lines().any(|line| line.ends_with("ours_allocs 0")),
        "{err}"
    );
    let line = err
        .lines()
        .find(|line| line.contains("wgpu_allocs "))
        .unwrap_or_else(|| panic!("wgpu_allocs missing in {err}"));
    let count: u64 = line
        .split_whitespace()
        .next_back()
        .unwrap_or_else(|| panic!("{line}"))
        .parse()
        .unwrap_or_else(|_| panic!("{line}"));
    assert!(count > 0 && count <= 150, "{err}");
    for marker in ["frame_allocs_ours", "frame_allocs_ui", "frame_allocs_audio"] {
        let line = err
            .lines()
            .find(|line| line.contains(marker))
            .unwrap_or_else(|| panic!("{marker} missing in {err}"));
        assert!(line.ends_with(" 0"), "{line}");
    }
}

fn size_after(err: &str, marker: &str) -> (u32, u32) {
    let line = err
        .lines()
        .find(|line| line.contains(marker))
        .unwrap_or_else(|| panic!("{marker} missing in {err}"));
    let token = line
        .split_whitespace()
        .next_back()
        .unwrap_or_else(|| panic!("{line}"));
    let (w, h) = token
        .split_once('x')
        .unwrap_or_else(|| panic!("{token} in {err}"));
    (
        w.parse().unwrap_or_else(|_| panic!("{token} in {err}")),
        h.parse().unwrap_or_else(|_| panic!("{token} in {err}")),
    )
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
#[test]
fn window_manager_close_runs_shutdown_once() {
    let title = format!("rinne-close-{}-{}", std::process::id(), line!());
    let body = format!("(version: 1, window: (title: {title:?}, size: (800, 600)),)");
    let out = run_until("stay", Some(&body), None, None, |pid| {
        request_platform_close(pid, &title)
    });
    let err = stderr(&out);
    assert!(out.status.success(), "{err}");
    assert_eq!(shutdowns(&err), 1, "{err}");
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

/// Sends `WM_DELETE_WINDOW` to every X window with this title.
///
/// `xdotool windowclose` destroys the window, and `wmctrl -c` needs a window
/// manager. winit turns this client message into `CloseRequested`.
#[cfg(target_os = "linux")]
#[path = "window/wm_delete.rs"]
mod wm_delete;
