use std::fs;
use std::path::Path;
use std::process::Command;

#[test]
fn only_the_physics_module_names_the_solver_crates() {
    let needles = [
        ["ra", "pier3d"].concat(),
        ["pa", "rry3d"].concat(),
        ["na", "lgebra"].concat(),
    ];
    let root = repo_root();
    let mut hits = Vec::new();
    for dir in ["crates", "games"] {
        scan(&root.join(dir), &needles, &mut hits);
    }
    assert!(
        hits.is_empty(),
        "solver crate named outside physics: {hits:?}"
    );
}

fn scan(dir: &Path, needles: &[String], hits: &mut Vec<String>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if name == "target" || name.starts_with('.') {
            continue;
        }
        if path.is_dir() {
            scan(&path, needles, hits);
            continue;
        }
        if path.extension().and_then(|ext| ext.to_str()) != Some("rs") {
            continue;
        }
        if in_physics_module(&path) {
            continue;
        }
        let Ok(text) = fs::read_to_string(&path) else {
            continue;
        };
        if needles.iter().any(|needle| text.contains(needle)) {
            hits.push(path.display().to_string());
        }
    }
}

fn in_physics_module(path: &Path) -> bool {
    let mut prev = String::new();
    for component in path.components() {
        let name = component.as_os_str().to_string_lossy();
        if prev == "src" && name == "physics" {
            return true;
        }
        prev = name.into_owned();
    }
    false
}

fn repo_root() -> std::path::PathBuf {
    let output = Command::new("git")
        .args(["rev-parse", "--show-toplevel"])
        .output()
        .expect("git rev-parse");
    assert!(output.status.success(), "git rev-parse failed");
    std::path::PathBuf::from(String::from_utf8(output.stdout).expect("utf8").trim())
}
