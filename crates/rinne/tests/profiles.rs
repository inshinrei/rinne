use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;

const DEV: &[(&str, &str)] = &[("opt-level", "1")];
const DEV_DEPS: &[(&str, &str)] = &[("opt-level", "3")];
const RELEASE: &[(&str, &str)] = &[
    ("opt-level", "3"),
    ("lto", "\"fat\""),
    ("codegen-units", "1"),
    ("panic", "\"abort\""),
    ("debug", "\"line-tables-only\""),
    ("strip", "\"none\""),
];
const BENCH: &[(&str, &str)] = &[("inherits", "\"release\""), ("debug", "1")];
const PROFILING: &[(&str, &str)] = &[("inherits", "\"release\""), ("debug", "true")];
const TARGET_CPU: &[(&str, &str)] = &[("rustflags", "[\"-C\", \"target-cpu=apple-m1\"]")];

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn read_to_string(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap_or_else(|err| panic!("read {}: {err}", path.display()))
}

#[test]
fn cargo_test_unwinds() {
    let caught = std::panic::catch_unwind(|| panic!("profile unwind"));
    let payload = caught.expect_err("cargo test must unwind");
    let text = payload.downcast_ref::<&str>().copied().unwrap_or("");
    assert_eq!(text, "profile unwind");
}

#[test]
fn workspace_profiles_and_target_cpu() {
    let root = repo_root();
    let manifest = read_to_string(&root.join("Cargo.toml"));
    assert_no_table(&manifest, "profile.test");
    expect_table(&manifest, "profile.dev", DEV);
    expect_table(&manifest, "profile.dev.package.\"*\"", DEV_DEPS);
    expect_table(&manifest, "profile.release", RELEASE);
    expect_table(&manifest, "profile.bench", BENCH);
    expect_table(&manifest, "profile.profiling", PROFILING);

    let config = read_to_string(&root.join(".cargo/config.toml"));
    expect_table(&config, "target.aarch64-apple-darwin", TARGET_CPU);
}

#[test]
fn resolved_release_profile() {
    if std::env::var("RINNE_RESOLVE_PROFILE").ok().as_deref() != Some("1") {
        println!("rinne: resolved release profile skipped");
        return;
    }
    let root = repo_root();
    let target = std::env::temp_dir().join(format!("rinne-profile-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&target);
    std::fs::create_dir_all(&target)
        .unwrap_or_else(|err| panic!("create {}: {err}", target.display()));
    let _cleanup = TargetDir(target.clone());

    let output = Command::new("cargo")
        .args(["build", "--release", "-p", "test-a16277", "-v"])
        .current_dir(&root)
        .env("CARGO_TARGET_DIR", &target)
        .env_remove("RUSTFLAGS")
        .env_remove("CARGO_ENCODED_RUSTFLAGS")
        .env_remove("CARGO_PROFILE_RELEASE_LTO")
        .env_remove("CARGO_PROFILE_RELEASE_CODEGEN_UNITS")
        .env_remove("CARGO_PROFILE_RELEASE_PANIC")
        .env_remove("CARGO_PROFILE_RELEASE_OPT_LEVEL")
        .output()
        .unwrap_or_else(|err| panic!("cargo build: {err}"));
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    let lines: Vec<&str> = text
        .lines()
        .filter(|line| is_crate_rustc(line, "test_a16277"))
        .collect();
    assert!(
        output.status.success(),
        "cargo build failed\n{}",
        tail(&text)
    );
    assert!(
        !lines.is_empty(),
        "no rustc line for test_a16277\n{}",
        tail(&text)
    );
    for line in &lines {
        assert!(
            has_c_flag(line, "lto=fat")
                && has_c_flag(line, "panic=abort")
                && has_c_flag(line, "codegen-units=1"),
            "resolved rustc flags: {line}"
        );
        if cfg!(all(target_arch = "aarch64", target_os = "macos")) {
            assert!(
                has_c_flag(line, "target-cpu=apple-m1"),
                "resolved rustc flags: {line}"
            );
        }
    }
    println!("rinne: resolved release profile checked");
}

struct TargetDir(PathBuf);

impl Drop for TargetDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn is_crate_rustc(line: &str, name: &str) -> bool {
    let words: Vec<&str> = line.split_whitespace().collect();
    let assigned = format!("--crate-name={name}");
    words
        .windows(2)
        .any(|pair| pair[0] == "--crate-name" && pair[1] == name)
        || words.iter().any(|word| *word == assigned)
}

fn has_c_flag(line: &str, flag: &str) -> bool {
    let words: Vec<&str> = line.split_whitespace().collect();
    words
        .windows(2)
        .any(|pair| pair[0] == "-C" && pair[1] == flag)
}

fn tail(text: &str) -> &str {
    let mut start = text.len().saturating_sub(4000);
    while start < text.len() && !text.is_char_boundary(start) {
        start += 1;
    }
    &text[start..]
}

fn expect_table(text: &str, header: &str, keys: &[(&str, &str)]) {
    let got = assignments(text, header);
    let expect: BTreeMap<String, String> = keys
        .iter()
        .map(|(key, value)| ((*key).to_string(), (*value).to_string()))
        .collect();
    assert_eq!(got, expect, "[{header}]");
}

fn assert_no_table(text: &str, header: &str) {
    for raw in text.lines() {
        let line = strip_hash_comment(raw).trim();
        assert_ne!(table_header(line), Some(header), "unexpected [{header}]");
    }
}

fn assignments(text: &str, header: &str) -> BTreeMap<String, String> {
    let mut inside = false;
    let mut saw = false;
    let mut map = BTreeMap::new();
    for raw in text.lines() {
        let line = strip_hash_comment(raw).trim();
        if line.is_empty() {
            continue;
        }
        if let Some(name) = table_header(line) {
            if inside {
                break;
            }
            inside = name == header;
            saw = saw || inside;
            continue;
        }
        if !inside {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            panic!("[{header}] expected key = value, got {line}");
        };
        let key = key.trim().to_string();
        let value = value.trim().to_string();
        assert!(
            map.insert(key.clone(), value).is_none(),
            "duplicate [{header}] {key}"
        );
    }
    assert!(saw, "missing [{header}]");
    map
}

fn table_header(line: &str) -> Option<&str> {
    if line.starts_with('[') && line.ends_with(']') && !line.starts_with("[[") {
        Some(line[1..line.len() - 1].trim())
    } else {
        None
    }
}

fn strip_hash_comment(line: &str) -> &str {
    let mut quoted = false;
    for (index, ch) in line.char_indices() {
        match ch {
            '"' => quoted = !quoted,
            '#' if !quoted => return &line[..index],
            _ => {}
        }
    }
    line
}
