use std::path::PathBuf;
use std::process::{Command, Output};

fn repo_root() -> PathBuf {
    let output = Command::new("git")
        .args(["rev-parse", "--show-toplevel"])
        .output()
        .expect("git rev-parse");
    assert!(output.status.success(), "git rev-parse failed");
    PathBuf::from(String::from_utf8(output.stdout).unwrap().trim())
}

fn check(dir: &str, ci: bool) -> Output {
    let root = repo_root();
    let mut args = vec![
        "--check".to_string(),
        format!("scripts/testdata/{dir}/base"),
        format!("scripts/testdata/{dir}/head"),
    ];
    if ci {
        args.push("--ci".to_string());
    }
    Command::new(root.join("scripts/perf.sh"))
        .args(&args)
        .current_dir(&root)
        .output()
        .unwrap_or_else(|err| panic!("scripts/perf.sh: {err}"))
}

fn dump(output: &Output) -> String {
    format!(
        "status: {}\nstdout:\n{}\nstderr:\n{}",
        output.status,
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    )
}

fn assert_bench_line(output: &Output) {
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("median"), "{}", dump(output));
    assert!(stdout.contains("gate/sample"), "{}", dump(output));
    assert!(stdout.contains("95% CI"), "{}", dump(output));
    assert!(stdout.contains("### 7.8"), "{}", dump(output));
}

#[test]
fn five_percent_overlap_passes_locally() {
    let output = check("slow5", false);
    assert!(output.status.success(), "{}", dump(&output));
    assert_bench_line(&output);
}

#[test]
fn fifteen_percent_without_overlap_fails_locally() {
    let output = check("slow15", false);
    assert!(!output.status.success(), "{}", dump(&output));
    assert_bench_line(&output);
}

#[test]
fn fifteen_percent_without_overlap_passes_in_ci() {
    let output = check("slow15", true);
    assert!(output.status.success(), "{}", dump(&output));
    assert_bench_line(&output);
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("warning:"), "{}", dump(&output));
}

#[test]
fn forty_percent_fails_in_ci() {
    let output = check("slow40", true);
    assert!(!output.status.success(), "{}", dump(&output));
    assert_bench_line(&output);
}

#[test]
fn faster_head_passes_locally() {
    let output = check("faster", false);
    assert!(output.status.success(), "{}", dump(&output));
    assert_bench_line(&output);
}

#[test]
fn fifteen_percent_with_overlap_passes_locally() {
    let output = check("overlap15", false);
    assert!(output.status.success(), "{}", dump(&output));
    assert_bench_line(&output);
}

#[test]
fn exactly_ten_percent_passes_locally() {
    let output = check("even10", false);
    assert!(output.status.success(), "{}", dump(&output));
    assert_bench_line(&output);
}

#[test]
fn bench_only_on_head_passes() {
    let output = check("head_only", false);
    assert!(output.status.success(), "{}", dump(&output));
    assert_bench_line(&output);
}

#[test]
fn bench_only_on_base_fails() {
    let output = check("base_only", false);
    assert!(!output.status.success(), "{}", dump(&output));
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("median"), "{}", dump(&output));
    assert!(stdout.contains("gate/sample"), "{}", dump(&output));
    assert!(stdout.contains("### 7.8"), "{}", dump(&output));
}

#[test]
fn criterion_change_dir_is_not_a_baseline() {
    let output = check("with_change", false);
    assert!(output.status.success(), "{}", dump(&output));
    assert_bench_line(&output);
}

#[test]
fn no_benchmarks_at_all_fails() {
    let output = check("empty", false);
    assert!(!output.status.success(), "{}", dump(&output));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("no benchmarks found"), "{}", dump(&output));
}
