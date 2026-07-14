# Test Coverage Map

Living document of what is tested, what is NOT tested, and what is deliberately
deferred. Reviewers consult this during PR review instead of guessing coverage
gaps. Update when you add a test area or deliberately defer one.

**Last updated**: 2026-07-14 · **Total tests**: 216 (214 inline + 2 regression)

---

## Tested areas

### core/ — progression primitives & traits (15 tests)

| File | What's covered |
|------|---------------|
| `difficulty.rs` | `tier_from_scalar` boundaries (0.0/0.39/0.40/0.69/0.70/1.0), non-finite→Master (NaN/±Inf), `DifficultyScore` serde JSON round-trip |
| `hint.rs` | `HintResult::Ok` / `DeadEnd` equality |
| `progression.rs` | `star_from_hint_max` full table (None=3, L1/L2=2, L3=1, L4=0), `tier_multiplier` (Sprout/Artisan=1.0, Master=1.5), `deadlock_threshold` by tier, `apply_tier_mult` round-half-up (odd base 3→5, even 2→3), `hint_cost` full 3×4 table, `resolve_hint` downgrade/disable/sprout-free/L1-always-available |
| `traits.rs` | (no tests — trait definitions only, no logic) |

### meta/ — cross-game progression layer (30 tests)

| File | What's covered |
|------|---------------|
| `profile.rs` | Coin formula: first-clear +3×tier_mult, star-upgrade diff ×2×tier_mult, repeat-clear 0 (anti-grind), L4 no-reward, stars-never-downgrade, Master ×1.5 (9→14), Artisan ×1.0. Check-in: first-day +5, same-day 0, consecutive +1 streak, day-7 bonus +5, broken-streak reset. Persistence: defaults, `#[serde(default)]` missing fields, full round-trip |
| `state.rs` | `complete_level`: best-time min, L4 clears-but-no-reward. `charge_hint`: Artisan L3 deducts 3, downgrades-when-broke, Master L4 disabled (no deduction), Sprout all-free. `record_steps` min-keeping, `best_steps` independent from `best_times`. Check-in via MetaState. Language toggle |
| `map.rs` | Region unlock logic (level + stars thresholds) |

### games/tiling/ — tiling puzzle (61 tests)

| File | What's covered |
|------|---------------|
| `block.rs` | Block area conservation, rotation transformations |
| `board.rs` | Board placement, validity, pixel-to-grid snapping (proptest) |
| `solver.rs` | Solver correctness on known levels, solution count, performance <100ms |
| `state.rs` | Property tests: block area conservation (proptest), tray↔board round-trip (proptest), game state transitions |
| `difficulty.rs` | Ambiguity diagnostic clamped to [0,1], ladder tiers match spec, solution count respects cap, perf <100ms release, ladder ordering monotonic |
| `hint.rs` | L1-L4 hint results, dead-end detection |
| `persistence.rs` | Save/load round-trip |
| `mod.rs` / `input.rs` | Game plugin registration, input parsing |

### games/memory/ — memory match (35 tests)

| File | What's covered |
|------|---------------|
| `mod.rs` | Game plugin registration |
| `state.rs` | Card matching logic, pair detection, game state transitions, win condition |

### games/sokoban/ — sokoban (36 tests)

| File | What's covered |
|------|---------------|
| `level.rs` | Every shipped level parses and solves (12 levels) |
| `state.rs` | State transitions, undo/redo replay, push logic |
| `input.rs` | Arrow key input handling |
| `mod.rs` | Game plugin, level list |
| `persistence.rs` | Save/load |
| `i18n.rs` | Bilingual strings |

### games/ — cross-game integration (5 tests)

| File | What's covered |
|------|---------------|
| `victory_integration_tests.rs` | Tiling/memory/sokoban: generated puzzle solvable, not instant-win, win triggers correctly on real play sequence (CT-1 P1-1, LOG-32) |

### ui/ — iced UI state machine (26 tests)

| File | What's covered |
|------|---------------|
| `mod.rs` | Game selection (tiling/sokoban), back-to-home clears stale flags, load-game leaves home, freeplay no-award, deadlock nudge (Sprout fires, Master never), hint escalation + charge, solver token consumption, master-tier disables solution, memory→home routing, newly-registered game appears, collection home shows all games |

### regression/ — permanent regression suite (2 tests)

| Bug class | What's covered |
|-----------|---------------|
| L4 interaction sequences | L4 clear → replay without hints grants first-clear bonus; 3★ → L4 replay does not downgrade stars |

### main.rs — binary entry (2 tests)

| What's covered |
|----------------|
| `--smoke` flag detection, `build_initial_state` registers tiling + memory + sokoban |

---

## NOT tested (known gaps)

| Gap | Risk | Plan |
|-----|------|------|
| **Cross-platform test execution** | mac/win only BUILD in CI, never run `cargo test` — iced 0.13 + wgpu platform-specific paths untested | LOG-31 PR #20 (in review): expands ci.yml test job to 3-platform matrix |
| **Visual regression** | UI state snapshots (default/hover/selected/placed/solved/error) not captured — art changes have no automated backstop | P3 — deferred until visual system stabilizes (premature snapshot tests churn on every art iteration) |
| **GUI automation** | No browser/playwright equivalent for iced — real click-through flows untested | Not feasible with current tooling; manual QA covers this |
| **Audio synthesis** | rodio sound generation (place/fail/win tones) not tested | Low risk — synthesis is deterministic math; would need audio output mocking |
| **Font loading** | CJK font fallback paths (`load_cjk_font` across macOS/Linux/Windows) not tested | Low risk — path list is declarative; `--smoke` flag exercises construction |
| **Save corruption recovery** | Only `#[serde(default)]` missing-fields tested; malformed JSON (truncated, invalid types) not tested | Medium risk — add to regression suite when a real corruption bug appears |
| **Concurrency** | Async solver task (`solver_task: Option<JoinHandle>`) cancellation/token staleness tested at UI level but not under real thread contention | Low risk — solver is CPU-bound single-task; UI tests cover token lifecycle |
| **Performance benchmarks** | Solver perf <100ms tested as unit test assertion; no criterion-style benchmark suite | Not needed until solver becomes a bottleneck |

---

## Test infrastructure

| Component | Status |
|-----------|--------|
| `cargo fmt --check` | CI gate (ci.yml) |
| `cargo clippy --all-targets -- -D warnings` | CI gate (ci.yml) |
| `cargo test` | CI gate (ci.yml, ubuntu only — LOG-31 expands to 3 platforms) |
| `cargo build --release` | CI gate (ci.yml) |
| proptest | Dev-dependency, used for property tests in tiling state/board |
| `tests/` integration test directory | Not used (bin-only crate; all tests inline `#[cfg(test)] mod tests`) |
| `src/regression/` | Permanent regression suite scaffold (this PR) |

---

## Convention for adding regression tests

When fixing a bug:

1. Write a regression test in `src/regression/` that would have caught the bug.
2. Name it `regression_<bug_id_or_area>_<what_broke>`.
3. The test must fail if the bug is reintroduced (verify by reverting the fix locally).
4. Add a comment explaining the bug and why the fix is correct.

Example: `regression_l4_then_replay_grants_first_clear` — tests that L4 clear
does not consume the first-clear bonus, and a subsequent genuine replay still
gets it.
