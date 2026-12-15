use std::collections::BTreeMap;
use std::path::PathBuf;
use std::process::Command;

use serde::Deserialize;

#[derive(Deserialize)]
struct Baseline {
    queries: BTreeMap<String, u32>,
    sizes: BTreeMap<String, u32>,
}

fn repo_root() -> PathBuf {
    let output = Command::new("git")
        .args(["rev-parse", "--show-toplevel"])
        .output()
        .expect("git rev-parse");
    assert!(output.status.success(), "git rev-parse failed");
    PathBuf::from(String::from_utf8(output.stdout).unwrap().trim())
}

#[test]
fn baseline_file_parses() {
    let path = repo_root().join("perf/baseline.ron");
    let text = std::fs::read_to_string(&path)
        .unwrap_or_else(|err| panic!("read {}: {err}", path.display()));
    let parsed: Baseline =
        ron::from_str(&text).unwrap_or_else(|err| panic!("parse {}: {err}", path.display()));
    let _ = (parsed.queries.len(), parsed.sizes.len());
}
