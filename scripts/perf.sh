#!/usr/bin/env bash
set -euo pipefail

usage() {
  echo "usage: scripts/perf.sh <base-ref> [--ci]" >&2
  echo "       scripts/perf.sh --check <base-criterion-dir> <head-criterion-dir> [--ci]" >&2
}

if ! command -v python3 >/dev/null 2>&1; then
  echo "python3 is required to read estimates.json" >&2
  exit 1
fi

ci=0
mode=run
base_ref=
base_dir=
head_dir=

if [[ "${1:-}" == "--check" ]]; then
  mode=check
  base_dir="${2:-}"
  head_dir="${3:-}"
  extra="${4:-}"
  if [[ -z "$base_dir" || -z "$head_dir" ]]; then
    usage
    exit 1
  fi
  if [[ -n "$extra" && "$extra" != "--ci" ]]; then
    usage
    exit 1
  fi
  if [[ -n "${5:-}" ]]; then
    usage
    exit 1
  fi
  if [[ "$extra" == "--ci" ]]; then
    ci=1
  fi
elif [[ -z "${1:-}" || "${1:-}" == "--ci" ]]; then
  usage
  exit 1
else
  base_ref="$1"
  extra="${2:-}"
  if [[ -n "$extra" && "$extra" != "--ci" ]]; then
    usage
    exit 1
  fi
  if [[ -n "${3:-}" ]]; then
    usage
    exit 1
  fi
  if [[ "$extra" == "--ci" ]]; then
    ci=1
  fi
fi

root=$(git rev-parse --show-toplevel)
doc="$root/docs/performance.md"
tmp=
base_wt=

cleanup() {
  if [[ -n "${base_wt:-}" && -n "${root:-}" ]]; then
    git -C "$root" worktree remove --force "$base_wt" || true
  fi
  if [[ -n "${tmp:-}" ]]; then
    rm -rf "$tmp"
  fi
}
trap cleanup EXIT

if [[ ! -f "$doc" ]]; then
  echo "missing $doc" >&2
  exit 1
fi

start=$(awk '/^### 7\.8/{print NR; exit}' "$doc")
end=$(awk '/^## 8\./{print NR; exit}' "$doc")
if [[ -z "$start" || -z "$end" || "$end" -le "$start" ]]; then
  echo "missing benchmark honesty checklist in $doc" >&2
  exit 1
fi
sed -n "${start},$((end - 1))p" "$doc"

tier3=$(awk 'index($0, "| 3 (milestone gate)") == 1 { print; exit }' "$doc")
tier2=$(awk 'index($0, "| 2 (soft gate)") == 1 { print; exit }' "$doc")
if [[ -z "$tier3" || -z "$tier2" ]]; then
  echo "missing tier 2 or tier 3 row in $doc" >&2
  exit 1
fi

pct_from() {
  local line="$1"
  local label="$2"
  if [[ "$line" =~ \+([0-9]+)[[:space:]]*% ]]; then
    printf '%s\n' "${BASH_REMATCH[1]}"
    return 0
  fi
  echo "missing +N % on the ${label} row in ${doc}" >&2
  return 1
}

local_pct=$(pct_from "$tier3" "tier 3")
ci_pct=$(pct_from "$tier2" "tier 2")
warn_pct=
if [[ "$tier2" =~ warn[[:space:]]+at[[:space:]]+\+([0-9]+)[[:space:]]*% ]]; then
  warn_pct="${BASH_REMATCH[1]}"
fi

compare() {
  python3 - "$1" "$2" "$local_pct" "$ci_pct" "$warn_pct" "$ci" <<'PY'
import json
import sys
from pathlib import Path

base_root = Path(sys.argv[1])
head_root = Path(sys.argv[2])
local_pct = int(sys.argv[3])
ci_pct = int(sys.argv[4])
warn_pct = int(sys.argv[5]) if sys.argv[5] else None
ci_mode = sys.argv[6] == "1"


def fail(message):
    sys.stderr.write(message + "\n")
    sys.exit(1)


def fmt(number):
    text = f"{number:.6f}".rstrip("0").rstrip(".")
    if text == "-0":
        return "0"
    return text


def exceeds(head, base, pct):
    return head * 100.0 > base * (100.0 + pct)


def read_median(path):
    try:
        data = json.loads(path.read_text())
    except json.JSONDecodeError as err:
        fail(f"{path}: {err}")
    median = data.get("median") if isinstance(data, dict) else None
    if not isinstance(median, dict):
        fail(f"{path}: missing median")
    try:
        point = float(median["point_estimate"])
        interval = median["confidence_interval"]
        low = float(interval["lower_bound"])
        high = float(interval["upper_bound"])
    except (KeyError, TypeError, ValueError) as err:
        fail(f"{path}: {err}")
    return (point, low, high)


def collect(root):
    if not root.is_dir():
        fail(f"not a directory: {root}")
    grouped = {}
    for path in sorted(root.rglob("estimates.json")):
        parts = path.relative_to(root).parts
        if len(parts) < 3:
            fail(f"unexpected estimates path: {path}")
        baseline = parts[-2]
        ident = "/".join(parts[:-2])
        if baseline == "change":
            continue
        grouped.setdefault(ident, []).append((baseline, read_median(path), path))
    records = {}
    for ident, items in grouped.items():
        saved = [item for item in items if item[0] != "new"]
        chosen = saved if saved else items
        first = chosen[0][1]
        for _, rec, path in chosen[1:]:
            if rec != first:
                fail(f"{ident}: estimates disagree ({path})")
        records[ident] = first
    return records


def overlaps(left, right):
    return left[1] <= right[2] and right[1] <= left[2]


base = collect(base_root)
head = collect(head_root)
failed = False
if not base and not head:
    fail("no benchmarks found")
for ident in sorted(set(base) | set(head)):
    if ident not in head:
        point, _low, _high = base[ident]
        print(f"{ident} missing on head (fail), base median {fmt(point)} ns")
        failed = True
        continue
    hpoint, hlow, hhigh = head[ident]
    if ident not in base:
        print(
            f"{ident} median {fmt(hpoint)} ns, 95% CI {fmt(hlow)} ns to {fmt(hhigh)} ns (head only), no base median"
        )
        continue
    bpoint, blow, bhigh = base[ident]
    if ci_mode:
        bad = exceeds(hpoint, bpoint, ci_pct)
    else:
        bad = exceeds(hpoint, bpoint, local_pct) and not overlaps(
            (bpoint, blow, bhigh), (hpoint, hlow, hhigh)
        )
    if ci_mode and warn_pct is not None and exceeds(hpoint, bpoint, warn_pct):
        if bpoint == 0:
            ratio = "inf" if hpoint > 0 else "1"
        else:
            ratio = fmt(hpoint / bpoint)
        detail = f"{ident} ratio {ratio} exceeds warn at +{warn_pct} %"
        print(f"warning: {detail}")
        print(f"::warning::{detail}")
    verdict = "fail" if bad else "ok"
    print(
        f"{ident} median {fmt(hpoint)} ns, 95% CI {fmt(hlow)} ns to {fmt(hhigh)} ns ({verdict}), base median {fmt(bpoint)} ns"
    )
    if bad:
        failed = True

sys.exit(1 if failed else 0)
PY
}

list_bench_exes() {
  local manifest="$1"
  local target="$2"
  # RUSTFLAGS replaces .cargo/config.toml rustflags, so repeat target-cpu on Apple Silicon.
  local host
  local rustflags
  host=$(rustc --print host-tuple)
  rustflags="${RUSTFLAGS:-}"
  if [[ "$host" == "aarch64-apple-darwin" && "$rustflags" != *target-cpu=* ]]; then
    rustflags="${rustflags:+$rustflags }-C target-cpu=apple-m1"
  fi
  if [[ "$rustflags" != *align-all-functions=6* ]]; then
    rustflags="${rustflags:+$rustflags }-C llvm-args=-align-all-functions=6"
  fi
  CARGO_TARGET_DIR="$target" RUSTFLAGS="$rustflags" cargo bench -p rinne --locked --no-run --message-format=json --manifest-path "$manifest" \
    | python3 -c "$(cat <<'PY'
import json
import sys

seen = []
for line in sys.stdin:
    line = line.strip()
    if not line.startswith("{"):
        continue
    try:
        msg = json.loads(line)
    except json.JSONDecodeError:
        continue
    if msg.get("reason") != "compiler-artifact":
        continue
    target = msg.get("target") or {}
    kinds = target.get("kind") or []
    exe = msg.get("executable")
    if "bench" in kinds and exe and exe not in seen:
        seen.append(exe)
if not seen:
    sys.stderr.write("could not find a bench executable\n")
    sys.exit(1)
for exe in seen:
    print(exe)
PY
)"
}

collect_exes() {
  found_exes=()
  local line
  while IFS= read -r line; do
    found_exes+=("$line")
  done < <(list_bench_exes "$1" "$2")
  if [[ ${#found_exes[@]} -eq 0 ]]; then
    echo "could not find a bench executable for $1" >&2
    exit 1
  fi
}

print_cpu() {
  local cpu
  cpu=$(sysctl -n machdep.cpu.brand_string 2>/dev/null || true)
  if [[ -z "$cpu" && -r /proc/cpuinfo ]]; then
    cpu=$(awk -F: '/model name/ { gsub(/^ /,"",$2); print $2; exit }' /proc/cpuinfo)
  fi
  if [[ -z "$cpu" ]]; then
    cpu=unknown
  fi
  echo "cpu: $cpu"
}

print_arena_align() {
  local label="$1"
  local exe="$2"
  local base syms line addr sym
  base=$(basename "$exe")
  # Read nm to completion. Exiting awk at the first hit closes the pipe and bash
  # aborts on nm's SIGPIPE under set -o pipefail.
  syms=$(nm "$exe" 2>/dev/null | awk '/Bencher4iter/ && !seen[$NF] { seen[$NF] = 1; print $1, $NF }' || true)
  if [[ -z "$syms" ]]; then
    echo "$base iter $label: symbol not found"
    return
  fi
  while IFS= read -r line; do
    [[ -z "$line" ]] && continue
    addr=${line%% *}
    sym=${line#* }
    echo "$base $sym iter $label addr mod 64 = $((16#$addr % 64))"
  done <<< "$syms"
}

print_align_exes() {
  local label="$1"
  shift
  local exe
  for exe in "$@"; do
    print_arena_align "$label" "$exe"
  done
}

# Benchmark ids in base order, then ids that exist only on head.
collect_ids() {
  local be="$1"
  local he="$2"
  local -a seen
  local seen_n=0
  local exe line i which=0
  for exe in "$be" "$he"; do
    which=$((which + 1))
    [[ -z "$exe" ]] && continue
    if [[ $which -eq 2 && "$exe" == "$be" ]]; then
      continue
    fi
    while IFS= read -r line; do
      [[ -z "$line" ]] && continue
      i=0
      while [[ $i -lt $seen_n ]]; do
        if [[ "${seen[$i]}" == "$line" ]]; then
          continue 2
        fi
        i=$((i + 1))
      done
      seen[$seen_n]=$line
      seen_n=$((seen_n + 1))
      printf '%s\n' "$line"
    done < <("$exe" --list 2>/dev/null | awk -F': ' '$2 == "benchmark" { print $1 }' || true)
  done
}

run_one() {
  local target="$1"
  local baseline="$2"
  local exe="$3"
  local id="$4"
  if [[ -z "$exe" ]]; then
    return 0
  fi
  if [[ -n "$id" ]]; then
    env -u CRITERION_HOME CARGO_TARGET_DIR="$target" "$exe" --bench --save-baseline "$baseline" --exact "$id"
  else
    env -u CRITERION_HOME CARGO_TARGET_DIR="$target" "$exe" --bench --save-baseline "$baseline"
  fi
}

run_id() {
  local first="$1"
  local be="$2"
  local he="$3"
  local id="$4"
  if [[ "$first" == "base" ]]; then
    run_one "$base_target" base "$be" "$id"
    run_one "$head_target" head "$he" "$id"
  else
    run_one "$head_target" head "$he" "$id"
    run_one "$base_target" base "$be" "$id"
  fi
}

run_critcmp() {
  local merged="$1"
  if ! command -v critcmp >/dev/null 2>&1; then
    echo "critcmp is not on PATH"
    return 0
  fi
  set +e
  local critcmp_out
  critcmp_out=$(env -u CARGO_TARGET_DIR critcmp --target-dir "$merged" base head 2>&1)
  local critcmp_status=$?
  set -e
  if [[ "$critcmp_status" -eq 0 ]]; then
    printf '%s\n' "$critcmp_out"
  else
    echo "critcmp exited ${critcmp_status}"
    if [[ -n "$critcmp_out" ]]; then
      printf '%s\n' "$critcmp_out"
    fi
  fi
}

if [[ "$mode" == "check" ]]; then
  compare "$base_dir" "$head_dir"
  exit $?
fi

tmp=$(mktemp -d)
base_wt="$tmp/base"
base_target="$tmp/target-base"
head_target="$tmp/target-head"
git -C "$root" worktree add --detach "$base_wt" "$base_ref"

collect_exes "$base_wt/Cargo.toml" "$base_target"
base_exes=("${found_exes[@]}")
collect_exes "$root/Cargo.toml" "$head_target"
head_exes=("${found_exes[@]}")
print_cpu
print_align_exes base "${base_exes[@]}"
print_align_exes head "${head_exes[@]}"
run_pair() {
  local first="$1"
  rm -rf "$base_target/criterion" "$head_target/criterion"
  local i n m max
  n=${#base_exes[@]}
  m=${#head_exes[@]}
  max=$n
  if [[ $m -gt $max ]]; then
    max=$m
  fi
  local be he id
  local -a ids
  for ((i = 0; i < max; i++)); do
    be=""
    he=""
    if [[ $i -lt $n ]]; then
      be="${base_exes[$i]}"
    fi
    if [[ $i -lt $m ]]; then
      he="${head_exes[$i]}"
    fi
    ids=()
    while IFS= read -r id; do
      [[ -n "$id" ]] && ids+=("$id")
    done < <(collect_ids "$be" "$he")
    if [[ ${#ids[@]} -eq 0 ]]; then
      run_id "$first" "$be" "$he" ""
      continue
    fi
    for id in "${ids[@]}"; do
      run_id "$first" "$be" "$he" "$id"
    done
  done
  if [[ ! -d "$base_target/criterion" || ! -d "$head_target/criterion" ]]; then
    echo "criterion output missing after the bench run" >&2
    exit 1
  fi
}

run_pair base

merged="$tmp/merged-target"
mkdir -p "$merged/criterion"
cp -R "$base_target/criterion/." "$merged/criterion/"
cp -R "$head_target/criterion/." "$merged/criterion/"
run_critcmp "$merged"

if compare "$base_target/criterion" "$head_target/criterion"; then
  exit 0
fi
if [[ "$ci" -eq 0 ]]; then
  exit 1
fi

echo "ci: first compare failed, rerunning with head before base"
run_pair head
compare "$base_target/criterion" "$head_target/criterion"
exit $?
