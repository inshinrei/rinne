use std::path::PathBuf;
use std::process::{Command, Output};
use std::sync::{Mutex, MutexGuard};

/// Writing an executable while another thread forks makes the child inherit the open file, and
/// the next exec fails with "Text file busy". Every test that writes or spawns holds this lock.
static SPAWN: Mutex<()> = Mutex::new(());

fn lock() -> MutexGuard<'static, ()> {
    SPAWN
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn check(dir: &str, ci: bool) -> Output {
    let _guard = lock();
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
    assert!(
        stdout.contains("::warning::gate/sample ratio"),
        "{}",
        dump(&output)
    );
    assert!(!stdout.contains("::warning::warning:"), "{}", dump(&output));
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

#[cfg(unix)]
mod run_mode {
    use std::fs;
    use std::os::unix::fs::PermissionsExt;
    use std::path::{Path, PathBuf};
    use std::process::{Command, Output};

    use super::{dump, lock, repo_root};

    struct Sandbox {
        dir: PathBuf,
    }

    impl Drop for Sandbox {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.dir);
        }
    }

    fn write_exe(path: &Path, body: &str) {
        fs::write(path, format!("#!/usr/bin/env bash\n{body}")).unwrap();
        fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
    }

    fn git(dir: &Path, args: &[&str]) {
        let status = Command::new("git")
            .args(["-c", "user.name=t", "-c", "user.email=t@t.invalid"])
            .args(["-c", "commit.gpgsign=false"])
            .args(args)
            .current_dir(dir)
            .status()
            .unwrap();
        assert!(status.success(), "git {args:?}");
    }

    /// A throwaway git repo plus fake `cargo` and `nm`. The fake bench executable
    /// lists two ids and writes one criterion estimate per id and baseline, so
    /// `perf.sh <ref>` runs end to end without compiling anything.
    fn sandbox(name: &str) -> Sandbox {
        sandbox_with(name, false)
    }

    fn sandbox_with(name: &str, extra_exe: bool) -> Sandbox {
        sandbox_host(name, extra_exe, "aarch64-apple-darwin")
    }

    fn sandbox_host(name: &str, extra_exe: bool, host: &str) -> Sandbox {
        let _guard = lock();
        let dir = std::env::temp_dir().join(format!("rinne-perf-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let repo = dir.join("repo");
        let bin = dir.join("bin");
        fs::create_dir_all(repo.join("docs")).unwrap();
        fs::create_dir_all(&bin).unwrap();
        fs::copy(
            repo_root().join("docs/performance.md"),
            repo.join("docs/performance.md"),
        )
        .unwrap();
        fs::write(repo.join("Cargo.toml"), "").unwrap();
        git(&repo, &["init", "-q"]);
        git(&repo, &["add", "."]);
        git(&repo, &["commit", "-q", "-m", "x"]);

        let exe = dir.join("bench-exe");
        let exe_b = dir.join("bench-exe-b");
        let bench = r#"if [[ "${1:-}" == "--list" ]]; then
  printf '%s\n' "arena_alloc/arena_alloc: benchmark" "pool_insert_remove/pool_insert_remove: benchmark"
  exit 0
fi
name=base
id=arena_alloc
prev=
for arg in "$@"; do
  if [[ "$prev" == "--save-baseline" ]]; then name="$arg"; fi
  if [[ "$prev" == "--exact" ]]; then id="$arg"; fi
  prev="$arg"
done
echo "$name" >> "$FAKE_LOG"
ns=1000
if [[ "$name" == head ]]; then
  ns="$HEAD_NS"
  if [[ -n "${HEAD_SLOW_FIRST_ONLY:-}" && $(grep -c head "$FAKE_LOG") -gt 1 ]]; then ns=1000; fi
fi
d="$CARGO_TARGET_DIR/criterion/$id/$name"
mkdir -p "$d"
echo '{"median":{"point_estimate":'"$ns"',"confidence_interval":{"lower_bound":'"$ns"',"upper_bound":'"$ns"'}}}' > "$d/estimates.json"
"#;
        write_exe(&exe, bench);
        let mut cargo = format!(
            "echo \"$RUSTFLAGS\" >> \"$FAKE_RUSTFLAGS\"\necho '{{\"reason\":\"compiler-artifact\",\"target\":{{\"kind\":[\"bench\"]}},\"executable\":\"{}\"}}'\n",
            exe.display()
        );
        if extra_exe {
            write_exe(&exe_b, bench);
            cargo.push_str(&format!(
                "echo '{{\"reason\":\"compiler-artifact\",\"target\":{{\"kind\":[\"bench\"]}},\"executable\":\"{}\"}}'\n",
                exe_b.display()
            ));
        }
        write_exe(&bin.join("cargo"), &cargo);
        write_exe(
            &bin.join("rustc"),
            &format!(
                r#"if [[ "${{1:-}}" == "--print" && "${{2:-}}" == "host-tuple" ]]; then
  printf '%s\n' {host}
  exit 0
fi
printf 'unexpected rustc args: %s\n' "$*" >&2
exit 1
"#
            ),
        );
        // The arena symbol is repeated. A large filler follows, like nm on a real bench binary.
        write_exe(
            &bin.join("nm"),
            r#"echo "0000000000000030 t _RIBencher4iteruNCarena_alloc0E"
echo "0000000000000030 t _RIBencher4iteruNCarena_alloc0E"
echo "0000000000000040 t _RIBencher4iteruNCpool_insert_remove0E"
yes "0000000000000040 t _Rfiller" | head -n 60000
"#,
        );
        Sandbox { dir }
    }

    fn run(
        sb: &Sandbox,
        head_ns: &str,
        args: &[&str],
        slow_first_only: bool,
        apple: bool,
    ) -> (Output, String) {
        let _guard = lock();
        let log = sb.dir.join("exe.log");
        let flags = sb.dir.join("rustflags.log");
        let path = format!(
            "{}:{}",
            sb.dir.join("bin").display(),
            std::env::var("PATH").unwrap()
        );
        let mut cmd = Command::new(repo_root().join("scripts/perf.sh"));
        cmd.args(args)
            .current_dir(sb.dir.join("repo"))
            .env("PATH", path)
            .env_remove("RUSTFLAGS")
            .env("HEAD_NS", head_ns)
            .env("FAKE_LOG", &log)
            .env("FAKE_RUSTFLAGS", &flags);
        if slow_first_only {
            cmd.env("HEAD_SLOW_FIRST_ONLY", "1");
        }
        let output = cmd.output().unwrap();
        let order = fs::read_to_string(&log)
            .unwrap_or_default()
            .replace('\n', " ");
        let flags = fs::read_to_string(&flags).unwrap_or_default();
        assert_invocation_flags(&flags, apple);
        (output, order.trim().to_string())
    }

    fn assert_invocation_flags(flags: &str, apple: bool) {
        let lines: Vec<&str> = flags.lines().filter(|line| !line.is_empty()).collect();
        assert!(
            lines.len() >= 2,
            "expected a RUSTFLAGS line for base and head: {flags:?}"
        );
        for line in lines {
            assert!(
                line.contains("align-all-functions=6"),
                "align flag missing: {line:?}"
            );
            assert_eq!(
                line.contains("target-cpu=apple-m1"),
                apple,
                "target-cpu flag: {line:?}"
            );
        }
    }

    #[test]
    fn run_mode_survives_large_nm_output_and_prints_alignment() {
        let sb = sandbox_with("nm", true);
        let (out, order) = run(&sb, "1000", &["HEAD"], false, true);
        assert!(out.status.success(), "{}", dump(&out));
        let stdout = String::from_utf8_lossy(&out.stdout);
        for line in [
            "bench-exe _RIBencher4iteruNCarena_alloc0E iter base addr mod 64 = 48",
            "bench-exe _RIBencher4iteruNCpool_insert_remove0E iter base addr mod 64 = 0",
            "bench-exe _RIBencher4iteruNCarena_alloc0E iter head addr mod 64 = 48",
            "bench-exe-b _RIBencher4iteruNCarena_alloc0E iter base addr mod 64 = 48",
            "bench-exe-b _RIBencher4iteruNCpool_insert_remove0E iter head addr mod 64 = 0",
        ] {
            assert_eq!(stdout.matches(line).count(), 1, "{line}\n{}", dump(&out));
        }
        assert_eq!(order, "base head base head base head base head");
    }

    #[test]
    fn run_mode_fails_a_doubled_bench_locally_and_in_ci() {
        let sb = sandbox("double");
        let (out, order) = run(&sb, "2000", &["HEAD"], false, true);
        assert!(!out.status.success(), "{}", dump(&out));
        assert_eq!(order, "base head base head");
        let (out, order) = run(&sb, "2000", &["HEAD", "--ci"], false, true);
        assert!(!out.status.success(), "{}", dump(&out));
        assert!(
            String::from_utf8_lossy(&out.stdout).contains("rerunning with head before base"),
            "{}",
            dump(&out)
        );
        assert_eq!(
            order,
            "base head base head base head base head head base head base"
        );
    }

    #[test]
    fn run_mode_omits_target_cpu_off_apple_silicon() {
        let sb = sandbox_host("linux", false, "x86_64-unknown-linux-gnu");
        let (out, _) = run(&sb, "1000", &["HEAD"], false, false);
        assert!(out.status.success(), "{}", dump(&out));
    }

    #[test]
    fn ci_reverse_order_rerun_can_clear_a_first_round_failure() {
        let sb = sandbox("rerun");
        let (out, order) = run(&sb, "2000", &["HEAD", "--ci"], true, true);
        assert!(out.status.success(), "{}", dump(&out));
        assert_eq!(order, "base head base head head base head base");
    }
}
