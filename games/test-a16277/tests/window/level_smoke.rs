use std::io::Read;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

#[test]
fn level_reload_keeps_the_count_across_a_bad_save() {
    let _one_window = super::window_lock();
    let dir = super::scratch("level");
    let path = dir.join("level.ron");
    replace(&path, &level_text(1));
    let mut child = super::Reap(Some(spawn(&dir, &path)));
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
    let log = Arc::new(Mutex::new(String::new()));
    let stderr_log = Arc::clone(&log);
    let stderr_thread = thread::spawn(move || drain(stderr, &stderr_log));
    let stdout_thread = thread::spawn(move || read_stdout(stdout));
    let text = wait(&mut child, &log, Duration::from_secs(15), |text| {
        last_count(text).is_some()
    });
    let first = last_count(&text).unwrap_or_else(|| panic!("no level_entities in {text}"));
    replace(&path, &level_text(2));
    let added = first + 1;
    let text = wait(&mut child, &log, Duration::from_secs(1), |text| {
        last_count(text) == Some(added)
    });
    assert_eq!(last_count(&text), Some(added), "{text}");
    replace(&path, "(");
    let text = wait(&mut child, &log, Duration::from_secs(1), |text| {
        text.contains("level_error")
    });
    assert!(text.contains("level_error"), "{text}");
    assert_eq!(last_count(&text), Some(added), "{text}");
    replace(&path, &level_text(3));
    let grown = first + 2;
    let text = wait(&mut child, &log, Duration::from_secs(1), |text| {
        last_count(text) == Some(grown)
    });
    assert_eq!(last_count(&text), Some(grown), "{text}");
    drop(child);
    let out = stdout_thread.join().expect("stdout");
    let _ = stderr_thread.join();
    assert!(out.is_empty(), "logs must not go to stdout: {out:?}");
}

fn spawn(dir: &Path, level: &Path) -> std::process::Child {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_test-a16277"));
    cmd.env_remove("RUST_LOG");
    cmd.env("RINNE_SMOKE", "level");
    cmd.env("RINNE_LEVEL", level);
    cmd.env("RINNE_CONFIG", dir.join("rinne.ron"));
    cmd.env("RINNE_INPUT", dir.join("input.ron"));
    cmd.env("RINNE_TUNING", dir.join("tuning.ron"));
    cmd.stdout(Stdio::piped());
    cmd.stderr(Stdio::piped());
    cmd.spawn().expect("run test-a16277")
}

fn replace(path: &Path, body: &str) {
    let before = std::fs::metadata(path)
        .and_then(|meta| meta.modified())
        .ok();
    write_over(path, body);
    let after = std::fs::metadata(path)
        .and_then(|meta| meta.modified())
        .ok();
    if before == after {
        thread::sleep(Duration::from_millis(20));
        write_over(path, body);
    }
}

fn write_over(path: &Path, body: &str) {
    let tmp = path.with_extension("ron.tmp");
    std::fs::write(&tmp, body).expect("write temp level");
    std::fs::rename(&tmp, path).expect("replace level");
}

fn level_text(boxes: u32) -> String {
    let mut entries = String::new();
    for index in 0..boxes {
        let x = index as f32 * 1.5;
        entries.push_str(&format!(
            "Box(at: ({x:.1}, 0.5, -8.0), size: (1.0, 1.0, 1.0), rot_deg: (0.0, 0.0, 0.0), mat: \"grey\"),"
        ));
    }
    format!(
        "(
            version: 1,
            name: \"probe\",
            spawn: (pos: (0.0, 2.0, 2.0), yaw_deg: 0.0),
            sun: (dir: (0.0, -1.0, 0.0), color: (1.0, 1.0, 1.0), intensity: 1.0),
            materials: {{ \"grey\": (base_color: (0.5, 0.5, 0.5, 1.0)) }},
            entries: [{entries}],
        )"
    )
}

fn wait(
    child: &mut super::Reap,
    log: &Mutex<String>,
    limit: Duration,
    ready: impl Fn(&str) -> bool,
) -> String {
    let start = Instant::now();
    loop {
        let text = log.lock().unwrap_or_else(|err| err.into_inner()).clone();
        if ready(&text) {
            return text;
        }
        if start.elapsed() >= limit {
            return text;
        }
        match child.0.as_mut().expect("child").try_wait() {
            Ok(Some(status)) => panic!("exited {status}: {text}"),
            Ok(None) => thread::sleep(Duration::from_millis(20)),
            Err(err) => panic!("wait: {err}: {text}"),
        }
    }
}

fn last_count(text: &str) -> Option<u32> {
    text.lines().rev().find_map(|line| {
        let token = line
            .rsplit_once("level_entities ")?
            .1
            .split_whitespace()
            .next()?;
        token.parse().ok()
    })
}

fn drain(mut pipe: impl Read, log: &Mutex<String>) {
    let mut tmp = [0; 256];
    loop {
        match pipe.read(&mut tmp) {
            Ok(0) | Err(_) => break,
            Ok(n) => {
                let chunk = String::from_utf8_lossy(&tmp[..n]);
                log.lock()
                    .unwrap_or_else(|err| err.into_inner())
                    .push_str(&chunk);
            }
        }
    }
}

fn read_stdout(mut pipe: impl Read) -> Vec<u8> {
    let mut buf = Vec::new();
    let _ = pipe.read_to_end(&mut buf);
    buf
}
