use std::path::PathBuf;
use std::process::Command;

fn needles() -> Vec<String> {
    vec![
        ["engine", "-y"].concat(),
        ["tach", "yon"].concat(),
        ["/", "work", "space"].concat(),
    ]
}

fn hit(hay: &[u8]) -> Option<String> {
    for needle in needles() {
        let bytes = needle.as_bytes();
        if bytes.is_empty() {
            continue;
        }
        if hay
            .windows(bytes.len())
            .any(|window| window.eq_ignore_ascii_case(bytes))
        {
            return Some(needle);
        }
    }
    None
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
fn banned_name_pieces_match_only_when_joined() {
    let built = needles();
    assert!(built.iter().all(|needle| !needle.is_empty()));
    for needle in &built {
        assert!(hit(needle.as_bytes()).is_some());
        let mut broken = needle.clone();
        broken.insert(needle.len() / 2, ' ');
        assert!(hit(broken.as_bytes()).is_none());
    }
}

#[test]
fn tracked_files_omit_banned_names() {
    let root = repo_root();
    let output = Command::new("git")
        .args(["ls-files", "-z"])
        .current_dir(&root)
        .output()
        .expect("git ls-files");
    assert!(output.status.success(), "git ls-files failed");
    let mut found = Vec::new();
    for rel in output.stdout.split(|byte| *byte == 0) {
        if rel.is_empty() {
            continue;
        }
        if let Some(needle) = hit(rel) {
            found.push(format!("{}: {needle}", String::from_utf8_lossy(rel)));
            continue;
        }
        let rel = String::from_utf8_lossy(rel);
        let bytes = std::fs::read(root.join(rel.as_ref()))
            .unwrap_or_else(|err| panic!("read {rel}: {err}"));
        if let Some(needle) = hit(&bytes) {
            found.push(format!("{rel}: {needle}"));
        }
    }
    assert!(found.is_empty(), "{found:?}");
}
