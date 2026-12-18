use std::path::PathBuf;
use std::process::Command;

const MAX_LINES: usize = 500;

fn newline_count(bytes: &[u8]) -> usize {
    bytes.iter().filter(|byte| **byte == b'\n').count()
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
fn newline_count_matches_a_trailing_newline() {
    assert_eq!(newline_count(b""), 0);
    assert_eq!(newline_count(b"a\n"), 1);
    assert_eq!(newline_count(b"a\nb\n"), 2);
    assert_eq!(newline_count(b"a\nb"), 1);
}

#[test]
fn rust_files_stay_under_the_line_cap() {
    let root = repo_root();
    let mut over = Vec::new();
    for args in [
        ["ls-files", "-z", "*.rs"].as_slice(),
        ["ls-files", "-z", "-o", "--exclude-standard", "*.rs"].as_slice(),
    ] {
        let output = Command::new("git")
            .args(args)
            .current_dir(&root)
            .output()
            .expect("git ls-files");
        assert!(output.status.success(), "git ls-files failed");
        for rel in output.stdout.split(|byte| *byte == 0) {
            if rel.is_empty() {
                continue;
            }
            let rel = String::from_utf8_lossy(rel);
            let bytes = match std::fs::read(root.join(rel.as_ref())) {
                Ok(bytes) => bytes,
                Err(err) if err.kind() == std::io::ErrorKind::NotFound => continue,
                Err(err) => panic!("read {rel}: {err}"),
            };
            let lines = newline_count(&bytes);
            if lines > MAX_LINES {
                over.push(format!("{rel} {lines}"));
            }
        }
    }
    over.sort();
    assert!(
        over.is_empty(),
        "a Rust file is one module, and the cap is {MAX_LINES} lines\n{}",
        over.join("\n")
    );
}
