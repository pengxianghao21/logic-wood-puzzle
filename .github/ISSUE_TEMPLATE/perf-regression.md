---
name: Performance / Payload Regression
about: Track and resolve a latency, memory, or bundle-size regression flagged by perf-guard.sh
title: "[Perf Regression] "
labels: ["perf-regression"]
---

## Affected Metric(s)
- Metric name (from `benchmarks/perf-baseline.json`):
- Baseline vs Actual:
- Commit / PR / Workflow Run URL:

## Local Reproduction
```bash
./scripts/perf-guard.sh
```

## Root Cause & Resolution Checklist
- [ ] Profiled root cause (algorithmic blow-up, extra allocation/render pass, or asset growth)
- [ ] Added regression test / benchmark guard preventing recurrence
- [ ] Verified `./scripts/perf-guard.sh` returns PASS
- [ ] If intentional content growth justifies a new baseline, independent reviewer approved `./scripts/perf-guard.sh --update-baseline`
