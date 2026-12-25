use std::collections::BTreeMap;
use std::path::PathBuf;

use serde::Deserialize;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Baseline {
    queries: BTreeMap<String, u32>,
    sizes: BTreeMap<String, u32>,
    ui_allocs: u32,
}

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

#[test]
fn baseline_file_parses() {
    let path = repo_root().join("perf/baseline.ron");
    let text = std::fs::read_to_string(&path)
        .unwrap_or_else(|err| panic!("read {}: {err}", path.display()));
    let parsed: Baseline =
        ron::from_str(&text).unwrap_or_else(|err| panic!("parse {}: {err}", path.display()));
    let _ = (parsed.queries.len(), parsed.sizes.len(), parsed.ui_allocs);
}
