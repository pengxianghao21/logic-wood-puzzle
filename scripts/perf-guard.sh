#!/usr/bin/env bash
# Automated Performance & Payload Regression Guard for Logic Wood Puzzle.
#
# Measures:
#   1. All 4 desktop Rust engines under `--release` (`perf_suite_all_four_games_release`)
#   2. Web/WASM gzipped payload sizes (`web/dist/`)
#   3. Isolated-HOME desktop binary `--smoke` cold startup time (median of 3 runs)
#
# Compares every metric against `benchmarks/perf-baseline.json`, writes a Markdown
# scorecard (stdout + `$GITHUB_STEP_SUMMARY` + optional `--report-out <file>`),
# and exits non-zero if any metric breaches its hard ceiling or regression threshold.
#
# Usage:
#   ./scripts/perf-guard.sh [--skip-build] [--offline] [--report-out FILE] [--update-baseline]
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT_DIR"

BASELINE_FILE="$ROOT_DIR/benchmarks/perf-baseline.json"
SKIP_BUILD=0
OFFLINE_FLAG=""
REPORT_OUT=""
UPDATE_BASELINE=0

while [ $# -gt 0 ]; do
    case "$1" in
        --skip-build) SKIP_BUILD=1 ;;
        --offline) OFFLINE_FLAG="--offline" ;;
        --report-out)
            shift
            REPORT_OUT="${1:?--report-out requires a file path}"
            ;;
        --update-baseline) UPDATE_BASELINE=1 ;;
        *)
            echo "Unknown argument: $1" >&2
            exit 2
            ;;
    esac
    shift
done

if [ ! -f "$BASELINE_FILE" ]; then
    echo "Error: missing baseline file $BASELINE_FILE" >&2
    exit 1
fi

TMP_DIR="$(mktemp -d /tmp/lwp-perf-guard-XXXXXX)"
trap 'rm -rf "$TMP_DIR"' EXIT

echo "==> [1/3] Running 4-game Release performance suite..."
PERF_LOG="$TMP_DIR/perf.log"
# shellcheck disable=SC2086
cargo test --release $OFFLINE_FLAG -- perf_suite_all_four_games_release --nocapture | tee "$PERF_LOG"

if [ "$SKIP_BUILD" -eq 0 ] || [ ! -x "$ROOT_DIR/target/release/logic-wood-puzzle" ]; then
    echo "==> [2/3] Building Release desktop binary and Web/WASM bundle..."
    # shellcheck disable=SC2086
    cargo build --release $OFFLINE_FLAG
    ./scripts/build-web-demo.sh
elif [ ! -d "$ROOT_DIR/web/dist" ] || [ ! -f "$ROOT_DIR/web/dist/logic_wood_wasm.wasm" ]; then
    echo "==> [2/3] Staging missing Web/WASM bundle..."
    ./scripts/build-web-demo.sh
else
    echo "==> [2/3] Reusing existing Release binary and web/dist/ (--skip-build)..."
fi

echo "==> [3/3] Measuring isolated --smoke startup latency and gzipped payload sizes..."
python3 - "$BASELINE_FILE" "$PERF_LOG" "$ROOT_DIR" "$REPORT_OUT" "$UPDATE_BASELINE" <<'PYEOF'
import gzip
import json
import os
import re
import statistics
import subprocess
import sys
import tempfile
import time
from pathlib import Path

baseline_path = Path(sys.argv[1])
perf_log_path = Path(sys.argv[2])
root_dir = Path(sys.argv[3])
report_out = sys.argv[4]
update_baseline = sys.argv[5] == "1"

baseline_doc = json.loads(baseline_path.read_text(encoding="utf-8"))
metrics_spec = baseline_doc["metrics"]

# 1. Parse PERF_METRIC lines from cargo test --release output.
actual = {}
for line in perf_log_path.read_text(encoding="utf-8").splitlines():
    m = re.match(r"^PERF_METRIC\s+([a-zA-Z0-9_]+)=([0-9.]+)\s*$", line.strip())
    if m:
        actual[m.group(1)] = float(m.group(2))

# 2. Measure exact gzip -9 sizes for web/dist/.
def gz_size(path: Path) -> int:
    return len(gzip.compress(path.read_bytes(), compresslevel=9))

dist_dir = root_dir / "web" / "dist"
wasm_gz = gz_size(dist_dir / "logic_wood_wasm.wasm")
core_gz = sum(
    gz_size(dist_dir / name)
    for name in ("logic_wood_wasm.wasm", "index.html", "style.css", "app.js")
)
total_gz = sum(gz_size(p) for p in dist_dir.rglob("*") if p.is_file())

actual["wasm_gzip_bytes"] = float(wasm_gz)
actual["web_core_gzip_bytes"] = float(core_gz)
actual["web_total_gzip_bytes"] = float(total_gz)

# 3. Measure isolated-HOME desktop binary --smoke startup (median of 3 runs).
bin_path = root_dir / "target" / "release" / "logic-wood-puzzle"
if os.name == "nt" and not bin_path.exists():
    bin_path = bin_path.with_suffix(".exe")

smoke_samples = []
for _ in range(3):
    with tempfile.TemporaryDirectory(prefix="lwp-smoke-") as tmp_home:
        env = os.environ.copy()
        env["HOME"] = tmp_home
        t0 = time.perf_counter()
        res = subprocess.run(
            [str(bin_path), "--smoke"],
            env=env,
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            check=True,
        )
        elapsed_ms = (time.perf_counter() - t0) * 1000.0
        assert b"smoke: core state constructed OK" in res.stdout, res.stdout
        smoke_samples.append(elapsed_ms)

actual["desktop_smoke_ms"] = round(statistics.median(smoke_samples), 2)

# Optional baseline update mode (explicit maintainer action only).
if update_baseline:
    for key, spec in metrics_spec.items():
        if key in actual:
            val = actual[key]
            spec["baseline"] = int(val) if spec["unit"] != "ms" else round(val, 2)
    baseline_doc["updated_at"] = time.strftime("%Y-%m-%d")
    baseline_path.write_text(json.dumps(baseline_doc, indent=2) + "\n", encoding="utf-8")
    print(f"Updated baseline values in {baseline_path}")

def fmt_val(val: float, unit: str) -> str:
    if unit == "B":
        return f"{val / 1024.0:.2f} KiB"
    if unit == "ms":
        return f"{val:.2f} ms"
    return f"{int(round(val))} {unit}"

rows = []
warnings = []
failures = []

for key, spec in metrics_spec.items():
    if key not in actual:
        failures.append(f"Missing measured metric: `{key}`")
        rows.append((spec["label"], "-", "MISSING", "-", fmt_val(spec["hard_max"], spec["unit"]), "FAIL"))
        continue

    val = actual[key]
    base = float(spec["baseline"])
    hard_max = float(spec["hard_max"])
    min_delta = float(spec["min_delta"])
    warn_pct = float(spec["warn_pct"])
    fail_pct = float(spec["fail_pct"])
    unit = spec["unit"]

    delta = val - base
    delta_pct = (delta / base * 100.0) if base > 0 else 0.0
    delta_str = f"{delta_pct:+.1f}%"

    if val > hard_max:
        status = "FAIL (budget)"
        failures.append(f"{spec['label']}: {fmt_val(val, unit)} exceeded hard budget {fmt_val(hard_max, unit)}")
    elif delta > min_delta and delta_pct > fail_pct:
        status = "FAIL (regression)"
        failures.append(
            f"{spec['label']}: {fmt_val(val, unit)} regressed {delta_str} vs baseline {fmt_val(base, unit)} (limit +{fail_pct:.0f}%)"
        )
    elif delta > min_delta and delta_pct > warn_pct:
        status = "WARN"
        warnings.append(
            f"{spec['label']}: {fmt_val(val, unit)} drifted {delta_str} vs baseline {fmt_val(base, unit)}"
        )
    else:
        status = "PASS"

    rows.append((
        spec["label"],
        fmt_val(base, unit),
        fmt_val(val, unit),
        delta_str,
        fmt_val(hard_max, unit),
        status,
    ))

md_lines = [
    "## Performance & Payload Guard Scorecard",
    "",
    "| Metric | Baseline | Actual | Delta | Hard Max | Status |",
    "|---|---:|---:|---:|---:|---|",
]
for r in rows:
    md_lines.append(f"| {r[0]} | {r[1]} | {r[2]} | {r[3]} | {r[4]} | **{r[5]}** |")

md_lines.append("")
if failures:
    md_lines.append("### Regressions / Budget Breaches")
    for f in failures:
        md_lines.append(f"- **FAIL**: {f}")
if warnings:
    md_lines.append("### Drift Warnings")
    for w in warnings:
        md_lines.append(f"- **WARN**: {w}")
if not failures and not warnings:
    md_lines.append("All metrics within baseline tolerance and hard budgets.")

report_md = "\n".join(md_lines) + "\n"
print("\n" + report_md)

summary_file = os.environ.get("GITHUB_STEP_SUMMARY")
if summary_file:
    with open(summary_file, "a", encoding="utf-8") as fh:
        fh.write(report_md + "\n")

if report_out:
    Path(report_out).write_text(report_md, encoding="utf-8")

if failures:
    sys.exit(1)
PYEOF
