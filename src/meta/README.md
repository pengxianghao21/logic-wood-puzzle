# Meta Layer (`src/meta`)

## Overview
Provides cross-game meta-state, atomic progression persistence with corrupt-file quarantine, world-map region unlocking, daily check-ins, hint economy charging, and the runtime game plugin registry for `logic-wood-puzzle`. `MetaState` implements `crate::core::ProgressionSink` as the single entry point for recording level completions across all games; coins, stars, level/EXP, startup check-in bonus, and the interactive `Tier` switcher are surfaced in the Collection Home Meta HUD (`src/ui/mod.rs`).

## Interface
- **Module & Re-exports** `[mod.rs:map]`: Exposes `pub mod map`, `profile`, `registry`, `state` and re-exports `pub use state::MetaState`.
- **World Map & Unlock Rules** `[map.rs:UnlockReq]`, `[map.rs:LevelEntry]`, `[map.rs:Region]`, `[map.rs:WorldMap]`:
  - `UnlockReq` (`Level(u32)`, `Stars { region: u32, count: u32 }`, `And(Vec<UnlockReq>)`), `LevelEntry { key, display_name }`, `Region { id, name, unlock, levels }`.
  - `WorldMap { pub regions: Vec<Region> }` with `default_phase_a()`, `region_stars(region_id, stars)`, and `check_unlocks(level, stars) -> Vec<u32>`.
- **Player Profile & Atomic I/O** `[profile.rs:INITIAL_COINS]`, `[profile.rs:PROFILE_VERSION]`, `[profile.rs:Profile]`, `[profile.rs:write_atomic]`:
  - Constants `INITIAL_COINS = 10` and `PROFILE_VERSION = 1`; helper `pub(crate) fn write_atomic(dir, filename, contents) -> io::Result<()>`.
  - `Profile` (`version`, `coins`, `exp`, `level`, `stars`, `cleared`, `first_clear`, `last_checkin`, `checkin_streak`, `achievements`) with `Default`, `load`, `save`, `complete_level(&mut self, &CompletionReport) -> MetaDelta`, and `checkin(&mut self, NaiveDate) -> u32`.
- **Plugin Registry** `[registry.rs:Registry]`: Opaque registry holding `Vec<Box<dyn GamePlugin>>` with `new` / `Default`, `register`, `get(GameKind)`, and `all()`.
- **MetaState Orchestrator** `[state.rs:MetaState]`: Public fields (`language`, `cjk_available`, `sound_enabled`, `best_times`, `best_steps`, `show_help`, `break_reminder_at`, `show_break_reminder`, `tier`, `profile`, `map`, `registry`) and `pub(crate) data_dir`; methods `new` / `Default`, `pub(crate) with_data_dir`, `toggle_language`, `data_dir`, `data_dir_has_save`, `best_time`, `record_steps`, `best_steps`, `checkin_on`, `checkin_now`, `charge_hint`, and `impl ProgressionSink for MetaState` (`complete_level`).

## Invariants
- **World Map Unlock Derivation** `[map.rs:UnlockReq::is_met]`, `[map.rs:WorldMap::default_phase_a]`, `[map.rs:WorldMap::region_stars]`, `[map.rs:WorldMap::check_unlocks]`:
  - `default_phase_a()` ships 3 regions: Region 1 (`"Sprout Grove"`, `Level(0)`, 5 levels `ladder_Level1..ladder_Level5`), Region 2 (`"Artisan Valley"`, `Level(5)` AND Region 1 stars `>= 12`, empty levels), and Region 3 (`"Master Peak"`, `Level(12)` AND Region 2 stars `>= 18`, empty levels).
  - Unlocks are derived purely from `(level, stars)` rather than persisted, and Region `1` is always excluded (`r.id != 1`) from `check_unlocks` output.
- **Profile Defaults, Schema Guard & Quarantine** `[profile.rs:Profile::default]`, `[profile.rs:Profile::load]`: `Profile::default()` sets `version = 1` and `coins = 10`, while every serialized field uses `#[serde(default)]` so legacy JSON files omitting fields deserialize cleanly with type defaults (`0` for omitted integers). `Profile::load` rejects future schema versions (`version > PROFILE_VERSION`), renames corrupt or unsupported files to `profile.json.corrupt` instead of silently overwriting them, and falls back to `Profile::default()` on missing `dir` or read errors without deleting valid `profile.json`.
- **Progression & Anti-Grind Economy** `[profile.rs:Profile::complete_level]`, `[state.rs:MetaState::complete_level]`:
  - Always inserts `report.level_key` into `cleared` (including `HintLevel::L4`); records stars only when `star_from_hint_max(report.hint_max) > 0` using `prev_stars.max(new_stars)` so stars never regress and `L4` writes no star entry.
  - Marks `first_clear` only once per key and never for `Some(HintLevel::L4)`; awards `coins_earned = apply_tier_mult((3 if first genuine clear else 0) + star_gain * 2, report.tier)` and `exp_gained = star_gain * 10` (`level = exp / 100`) using `saturating_add`.
  - `MetaState::complete_level` skips `best_times` updates when `report.hint_max == Some(HintLevel::L4)` or `elapsed_secs` is negative/non-finite, and populates `MetaDelta.unlocked_region_ids` via `self.map.check_unlocks(...)` after updating `profile`.
- **Daily Check-In Streak & Backwards-Clock Guard** `[profile.rs:Profile::checkin]`: Same-day or backwards-clock (`today <= d`) check-in awards `0` with no state change (preserving `checkin_streak` and `last_checkin`); consecutive-day check-in (`today == d + 1`) increments `checkin_streak` and awards `10` coins on multiples of 7 (`5 + 5` streak bonus) or `5` otherwise; first or non-consecutive forward check-ins reset `checkin_streak` to `1` and award `5`.
- **Registry Lookup & Ordering** `[registry.rs:Registry::get]`: `register()` does not deduplicate; `get()` returns the first plugin matching `GameKind` and `all()` preserves insertion order.
- **Defaults, Language Toggle, Best Records & Hint Charging** `[state.rs:MetaState::with_data_dir]`, `[state.rs:MetaState::toggle_language]`, `[state.rs:MetaState::record_steps]`, `[state.rs:MetaState::charge_hint]`, `[state.rs:MetaState::complete_level]`:
  - `with_data_dir(None)` disables all disk I/O; defaults are `Language::Chinese`, `cjk_available = false`, `sound_enabled = true`, `Tier::default()`; `toggle_language` flips `Chinese <-> English` unconditionally (UI callers guard on `cjk_available`).
  - `best_times` (non-L4 completions) and `best_steps` retain strictly smaller values (or first entry) independently of star counts.
  - `charge_hint` resolves through `crate::core::resolve_hint(level, tier, self.profile.coins)` using the explicit `tier` argument, deducting coins with `saturating_sub` and saving only when `hint_cost(actual, tier)` is `Some(cost > 0)`.

## Side Effects
- **Filesystem Reads & Quarantine** `[state.rs:MetaState::with_data_dir]`, `[state.rs:MetaState::data_dir]`, `[state.rs:MetaState::data_dir_has_save]`, `[profile.rs:Profile::load]`: Queries `dirs::data_dir()/logic-wood-puzzle`; loads `best_times.json`, `best_steps.json`, and `profile.json` when `data_dir` is `Some` (quarantining corrupt/unsupported `profile.json` to `profile.json.corrupt`); `data_dir_has_save` probes `save.json` existence.
- **Atomic Filesystem Writes** `[profile.rs:write_atomic]`, `[profile.rs:Profile::save]`, `[state.rs:MetaState::record_steps]`, `[state.rs:MetaState::checkin_on]`, `[state.rs:MetaState::charge_hint]`, `[state.rs:MetaState::complete_level]`: Creates `data_dir` via `std::fs::create_dir_all` and atomically writes (sibling temp file + `std::fs::rename`) pretty-printed JSON (`profile.json`, `best_times.json`, `best_steps.json`) when `data_dir` is `Some`, silently ignoring I/O and serialization errors. `complete_level` always persists `profile.json` and writes `best_times.json` only on a new non-L4 record; `record_steps` writes `best_steps.json` only on a new minimum; `checkin_on` and `charge_hint` write `profile.json` only on positive coin award/charge.
- **Local Clock Access** `[state.rs:MetaState::checkin_now]`: Reads local system date via `chrono::Local::now().date_naive()` before delegating to `checkin_on` (invoked on GUI startup via `PuzzleApp::run_startup_checkin()`).
- **In-Memory Mutations** `[profile.rs:Profile::complete_level]`, `[profile.rs:Profile::checkin]`, `[registry.rs:Registry::register]`, `[state.rs:MetaState::toggle_language]`, `[state.rs:MetaState::complete_level]`, `[state.rs:MetaState::record_steps]`, `[state.rs:MetaState::charge_hint]`: Mutate profile progression/economy fields, plugin list, language, and record maps (`best_times`, `best_steps`).

## Verification
- Run: `cargo test`
