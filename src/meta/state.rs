// MetaState: game-agnostic shell state.
//
// Holds fields that are NOT specific to any single game — language, sound,
// best-times, best-steps, break reminder, help toggle, plus the cross-game
// progression layer (`profile` = coins/stars/exp/check-in, `map` = world map).
//
// Implements ProgressionSink so `complete_level()` is the single entry point for
// recording completions: best_times + profile (coins/stars/exp/cleared) + region
// unlock, all in one place (replaces the old two-site record_completion dup).
//
// `best_steps` is the step-scoring analogue of `best_times`: Sokoban scores by
// step count, recorded via `record_steps`. It feeds the Sokoban efficiency
// badge (LOG-9 07-04 delta) and does NOT enter star math.

use std::collections::HashMap;

use chrono::{Local, NaiveDate};

use crate::core::{hint_cost, resolve_hint, CompletionReport, HintLevel, Language, MetaDelta, ProgressionSink, Tier};

use super::map::WorldMap;
use super::profile::{write_atomic, Profile};
use super::registry::Registry;

/// Game-agnostic state shared across all games.
#[derive(Debug)]
pub struct MetaState {
    pub language: Language,
    pub cjk_available: bool,
    pub sound_enabled: bool,
    pub best_times: HashMap<String, f64>,
    /// Best (minimum) step counts for step-scored games (Sokoban). Keyed by
    /// level key. Feeds the efficiency badge; not part of star math.
    pub best_steps: HashMap<String, u32>,
    pub show_help: bool,
    pub break_reminder_at: Option<f64>,
    pub show_break_reminder: bool,
    /// Difficulty tier chosen per level (LOG-8). Drives hint cost/availability
    /// and the deadlock-nudge threshold. Default Sprout until tier-selection UI
    /// lands; `charge_hint`/`resolve_hint`/`deadlock_threshold` read this.
    pub tier: Tier,
    /// Cross-game progression (coins/stars/exp/cleared/first_clear/check-in).
    pub profile: Profile,
    /// World map skeleton (multi-region; Phase A region 1 playable).
    pub map: WorldMap,
    /// Game plugin registry — holds all available GamePlugin impls.
    pub registry: Registry,
    /// Root data directory for persistence. `None` disables disk I/O (tests,
    /// headless envs without a data dir). Production uses `dirs::data_dir()`.
    pub(crate) data_dir: Option<std::path::PathBuf>,
}

impl MetaState {
    /// Create a new MetaState with defaults (Chinese, sound on), persisting to
    /// the platform data directory.
    pub fn new() -> Self {
        Self::with_data_dir(Self::data_dir())
    }

    /// Build a MetaState pinned to an explicit data directory. `None` makes the
    /// state fully in-memory — used by tests so they never touch the developer's
    /// real `best_times.json` / `profile.json`.
    pub(crate) fn with_data_dir(dir: Option<std::path::PathBuf>) -> Self {
        MetaState {
            language: Language::Chinese,
            cjk_available: false,
            sound_enabled: true,
            best_times: Self::load_best_times(dir.as_deref()),
            best_steps: Self::load_best_steps(dir.as_deref()),
            show_help: false,
            break_reminder_at: None,
            show_break_reminder: false,
            tier: Tier::default(),
            profile: Profile::load(dir.as_deref()),
            map: WorldMap::default_phase_a(),
            registry: Registry::new(),
            data_dir: dir,
        }
    }

    /// Toggle between Chinese and English.
    pub fn toggle_language(&mut self) {
        self.language = match self.language {
            Language::Chinese => Language::English,
            Language::English => Language::Chinese,
        };
    }

    // --- best_times persistence (moved from game/persistence.rs) ---

    /// Persistent data directory shared by meta (best_times/profile) and tiling (save).
    pub fn data_dir() -> Option<std::path::PathBuf> {
        dirs::data_dir().map(|d| d.join("logic-wood-puzzle"))
    }

    /// Check whether a save file exists.
    pub fn data_dir_has_save() -> bool {
        Self::data_dir()
            .map(|dir| dir.join("save.json").exists())
            .unwrap_or(false)
    }

    fn load_best_times(dir: Option<&std::path::Path>) -> HashMap<String, f64> {
        dir.and_then(|d| std::fs::read_to_string(d.join("best_times.json")).ok())
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    fn load_best_steps(dir: Option<&std::path::Path>) -> HashMap<String, u32> {
        dir.and_then(|d| std::fs::read_to_string(d.join("best_steps.json")).ok())
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    fn save_best_times(&self, times: &HashMap<String, f64>) {
        if let Some(dir) = &self.data_dir {
            if let Ok(json) = serde_json::to_string_pretty(times) {
                let _ = write_atomic(dir, "best_times.json", &json);
            }
        }
    }

    fn save_best_steps(&self, steps: &HashMap<String, u32>) {
        if let Some(dir) = &self.data_dir {
            if let Ok(json) = serde_json::to_string_pretty(steps) {
                let _ = write_atomic(dir, "best_steps.json", &json);
            }
        }
    }

    /// Look up the best time for a given mode key.
    pub fn best_time(&self, key: &str) -> Option<f64> {
        self.best_times.get(key).copied()
    }

    /// Record a step-count completion for a step-scored game (Sokoban), keeping
    /// the minimum. Persists to `best_steps.json` when a data dir is configured.
    pub fn record_steps(&mut self, key: &str, steps: u32) {
        let is_best = match self.best_steps.get(key) {
            Some(&prev) => steps < prev,
            None => true,
        };
        if is_best {
            self.best_steps.insert(key.to_string(), steps);
            self.save_best_steps(&self.best_steps);
        }
    }

    /// Look up the best (minimum) step count for a level key.
    pub fn best_steps(&self, key: &str) -> Option<u32> {
        self.best_steps.get(key).copied()
    }

    // --- check-in ---

    /// Run the daily check-in against a specific local date (LOG-9 §7). Returns
    /// coins awarded (0 = same-day restart). Persists profile when awarded.
    pub fn checkin_on(&mut self, today: NaiveDate) -> u32 {
        let award = self.profile.checkin(today);
        if award > 0 {
            self.profile.save(self.data_dir.as_deref());
        }
        award
    }

    /// Run the daily check-in using the current local date (app start). Returns
    /// coins awarded (0 = same-day restart).
    pub fn checkin_now(&mut self) -> u32 {
        self.checkin_on(Local::now().date_naive())
    }

    // --- hint cost seam (LOG-9 §10) ---
    //
    // ponytail: tier-selection UI does not exist yet, so the live RequestHint
    // handler still passes Sprout (free). This seam + its unit tests verify the
    // cost/downgrade logic; it activates the moment a tier is chosen.

    /// Resolve a hint request against the current balance and tier, deduct the
    /// resolved level's cost, and return the level that will actually fire
    /// (after downgrade), or `None` if unavailable (e.g. Master L4). Persists
    /// profile when a deduction occurred.
    pub fn charge_hint(&mut self, level: HintLevel, tier: Tier) -> Option<HintLevel> {
        let resolved = resolve_hint(level, tier, self.profile.coins);
        if let Some(actual) = resolved {
            if let Some(cost) = hint_cost(actual, tier) {
                if cost > 0 {
                    self.profile.coins = self.profile.coins.saturating_sub(cost);
                    self.profile.save(self.data_dir.as_deref());
                }
            }
        }
        resolved
    }
}

impl Default for MetaState {
    fn default() -> Self {
        Self::new()
    }
}

impl ProgressionSink for MetaState {
    /// Single entry point for level completion (LOG-9 §9). Updates best_times,
    /// profile (coins/stars/exp/cleared/first_clear), and region unlocks; returns
    /// a `MetaDelta` for UI feedback.
    fn complete_level(&mut self, report: CompletionReport) -> MetaDelta {
        // best_times (min) — only record genuine clears (L4 auto-solve must not
        // overwrite human speed records).
        if report.hint_max != Some(HintLevel::L4) && report.elapsed_secs.is_finite() && report.elapsed_secs >= 0.0 {
            let is_best = match self.best_times.get(&report.level_key) {
                Some(&prev) => report.elapsed_secs < prev,
                None => true,
            };
            if is_best {
                self.best_times.insert(report.level_key.clone(), report.elapsed_secs);
                self.save_best_times(&self.best_times);
            }
        }

        // profile core: stars / coins / exp / cleared / first_clear.
        let mut delta = self.profile.complete_level(&report);

        // region unlock (derived from level + stars; never persisted).
        delta.unlocked_region_ids = self.map.check_unlocks(self.profile.level, &self.profile.stars);

        self.profile.save(self.data_dir.as_deref());
        delta
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn report(key: &str, hint_max: Option<HintLevel>, tier: Tier) -> CompletionReport {
        CompletionReport {
            level_key: key.to_string(),
            elapsed_secs: 60.0,
            hint_count: hint_max.is_some() as u32,
            hint_max,
            tier,
        }
    }

    #[test]
    fn complete_level_records_best_time_and_awards() {
        let mut meta = MetaState::with_data_dir(None);
        let delta = meta.complete_level(report("test_mode", None, Tier::Sprout));
        assert_eq!(meta.best_time("test_mode"), Some(60.0));
        assert_eq!(delta.coins_earned, 9, "first-clear 3★ Sprout = 3 + 6");
        assert_eq!(meta.profile.coins, 10 + 9);
        assert_eq!(meta.profile.stars.get("test_mode"), Some(&3));
    }

    #[test]
    fn complete_level_best_time_keeps_minimum() {
        let mut meta = MetaState::with_data_dir(None);
        meta.complete_level(report("test_mode", None, Tier::Sprout));
        meta.complete_level(report("test_mode", Some(HintLevel::L3), Tier::Sprout));
        assert_eq!(meta.best_time("test_mode"), Some(60.0), "worse time not overwritten");
    }

    #[test]
    fn complete_level_l4_clears_but_no_reward() {
        let mut meta = MetaState::with_data_dir(None);
        let before = meta.profile.coins;
        let delta = meta.complete_level(report("test_mode", Some(HintLevel::L4), Tier::Sprout));
        assert_eq!(delta.coins_earned, 0);
        assert_eq!(meta.profile.coins, before);
        assert!(meta.profile.cleared.contains("test_mode"));
        assert!(!meta.profile.first_clear.contains("test_mode"));
        assert!(!meta.profile.stars.contains_key("test_mode"));
    }

    #[test]
    fn toggle_language() {
        let mut meta = MetaState::with_data_dir(None);
        assert_eq!(meta.language, Language::Chinese);
        meta.toggle_language();
        assert_eq!(meta.language, Language::English);
        meta.toggle_language();
        assert_eq!(meta.language, Language::Chinese);
    }

    #[test]
    fn record_steps_keeps_minimum() {
        let mut meta = MetaState::with_data_dir(None);
        assert_eq!(meta.best_steps("sokoban_intro_1"), None);
        meta.record_steps("sokoban_intro_1", 10);
        assert_eq!(meta.best_steps("sokoban_intro_1"), Some(10));
        meta.record_steps("sokoban_intro_1", 20);
        assert_eq!(meta.best_steps("sokoban_intro_1"), Some(10));
        meta.record_steps("sokoban_intro_1", 3);
        assert_eq!(meta.best_steps("sokoban_intro_1"), Some(3));
    }

    #[test]
    fn best_steps_independent_from_best_times() {
        let mut meta = MetaState::with_data_dir(None);
        meta.complete_level(report("shared_key", None, Tier::Sprout));
        meta.record_steps("shared_key", 5);
        assert_eq!(meta.best_time("shared_key"), Some(60.0));
        assert_eq!(meta.best_steps("shared_key"), Some(5));
    }

    #[test]
    fn checkin_on_first_day_awards_5() {
        let mut meta = MetaState::with_data_dir(None);
        let d = NaiveDate::from_ymd_opt(2026, 7, 4).unwrap();
        assert_eq!(meta.checkin_on(d), 5);
        assert_eq!(meta.profile.coins, 10 + 5);
        assert_eq!(meta.profile.checkin_streak, 1);
    }

    #[test]
    fn checkin_on_same_day_no_award() {
        let mut meta = MetaState::with_data_dir(None);
        let d = NaiveDate::from_ymd_opt(2026, 7, 4).unwrap();
        meta.checkin_on(d);
        let before = meta.profile.coins;
        assert_eq!(meta.checkin_on(d), 0);
        assert_eq!(meta.profile.coins, before);
    }

    #[test]
    fn charge_hint_artisan_l3_deducts_3() {
        let mut meta = MetaState::with_data_dir(None);
        meta.profile.coins = 5;
        let resolved = meta.charge_hint(HintLevel::L3, Tier::Artisan);
        assert_eq!(resolved, Some(HintLevel::L3));
        assert_eq!(meta.profile.coins, 2, "5 - 3 = 2");
    }

    #[test]
    fn charge_hint_downgrades_when_broke() {
        let mut meta = MetaState::with_data_dir(None);
        meta.profile.coins = 1;
        // Request L3 (cost 3) with 1 coin → downgrade to L2 (cost 1).
        let resolved = meta.charge_hint(HintLevel::L3, Tier::Artisan);
        assert_eq!(resolved, Some(HintLevel::L2));
        assert_eq!(meta.profile.coins, 0, "1 - 1 = 0");
    }

    #[test]
    fn charge_hint_master_l4_disabled() {
        let mut meta = MetaState::with_data_dir(None);
        meta.profile.coins = 100;
        assert_eq!(meta.charge_hint(HintLevel::L4, Tier::Master), None);
        assert_eq!(meta.profile.coins, 100, "no deduction when disabled");
    }

    #[test]
    fn charge_hint_sprout_free_no_deduction() {
        let mut meta = MetaState::with_data_dir(None);
        meta.profile.coins = 3;
        for l in [HintLevel::L1, HintLevel::L2, HintLevel::L3, HintLevel::L4] {
            assert_eq!(meta.charge_hint(l, Tier::Sprout), Some(l));
        }
        assert_eq!(meta.profile.coins, 3, "Sprout: all free, no deduction");
    }

    // LOG-33 CT-1 P1-2: integration matrix over the charge_hint spending path.
    // 3 tiers × 4 hint levels × 3 balance states = 36 combos. For each combo it
    // verifies the resolved level, the EXACT deduction, and that balance NEVER
    // goes negative (扣费正确). The resolved-level/downgrade/disable expectations
    // mirror `hint_matrix_covers_all_36_combos` in core::progression; this test
    // adds the spending invariant (balance after charge == balance − cost).
    #[test]
    fn charge_hint_matrix_36_combos_never_negative_balance() {
        const SUFFICIENT: u32 = 5;
        const INSUFFICIENT: u32 = 2;
        const ZERO: u32 = 0;

        // (tier, requested, initial_balance) -> (expected_resolved, expected_cost)
        let cases: &[(Tier, HintLevel, u32, Option<HintLevel>, u32)] = &[
            // Sprout — all free, balance unchanged.
            (Tier::Sprout, HintLevel::L1, SUFFICIENT, Some(HintLevel::L1), 0),
            (Tier::Sprout, HintLevel::L1, INSUFFICIENT, Some(HintLevel::L1), 0),
            (Tier::Sprout, HintLevel::L1, ZERO, Some(HintLevel::L1), 0),
            (Tier::Sprout, HintLevel::L2, SUFFICIENT, Some(HintLevel::L2), 0),
            (Tier::Sprout, HintLevel::L2, INSUFFICIENT, Some(HintLevel::L2), 0),
            (Tier::Sprout, HintLevel::L2, ZERO, Some(HintLevel::L2), 0),
            (Tier::Sprout, HintLevel::L3, SUFFICIENT, Some(HintLevel::L3), 0),
            (Tier::Sprout, HintLevel::L3, INSUFFICIENT, Some(HintLevel::L3), 0),
            (Tier::Sprout, HintLevel::L3, ZERO, Some(HintLevel::L3), 0),
            (Tier::Sprout, HintLevel::L4, SUFFICIENT, Some(HintLevel::L4), 0),
            (Tier::Sprout, HintLevel::L4, INSUFFICIENT, Some(HintLevel::L4), 0),
            (Tier::Sprout, HintLevel::L4, ZERO, Some(HintLevel::L4), 0),
            // Artisan — L1 free, L2 −1, L3 −3, L4 free; downgrades when broke.
            (Tier::Artisan, HintLevel::L1, SUFFICIENT, Some(HintLevel::L1), 0),
            (Tier::Artisan, HintLevel::L1, INSUFFICIENT, Some(HintLevel::L1), 0),
            (Tier::Artisan, HintLevel::L1, ZERO, Some(HintLevel::L1), 0),
            (Tier::Artisan, HintLevel::L2, SUFFICIENT, Some(HintLevel::L2), 1),
            (Tier::Artisan, HintLevel::L2, INSUFFICIENT, Some(HintLevel::L2), 1),
            (Tier::Artisan, HintLevel::L2, ZERO, Some(HintLevel::L1), 0), // downgrade
            (Tier::Artisan, HintLevel::L3, SUFFICIENT, Some(HintLevel::L3), 3),
            (Tier::Artisan, HintLevel::L3, INSUFFICIENT, Some(HintLevel::L2), 1), // downgrade
            (Tier::Artisan, HintLevel::L3, ZERO, Some(HintLevel::L1), 0),         // downgrade
            (Tier::Artisan, HintLevel::L4, SUFFICIENT, Some(HintLevel::L4), 0),
            (Tier::Artisan, HintLevel::L4, INSUFFICIENT, Some(HintLevel::L4), 0),
            (Tier::Artisan, HintLevel::L4, ZERO, Some(HintLevel::L4), 0),
            // Master — L3/L4 never fire; L2 −1.
            (Tier::Master, HintLevel::L1, SUFFICIENT, Some(HintLevel::L1), 0),
            (Tier::Master, HintLevel::L1, INSUFFICIENT, Some(HintLevel::L1), 0),
            (Tier::Master, HintLevel::L1, ZERO, Some(HintLevel::L1), 0),
            (Tier::Master, HintLevel::L2, SUFFICIENT, Some(HintLevel::L2), 1),
            (Tier::Master, HintLevel::L2, INSUFFICIENT, Some(HintLevel::L2), 1),
            (Tier::Master, HintLevel::L2, ZERO, Some(HintLevel::L1), 0), // downgrade
            (Tier::Master, HintLevel::L3, SUFFICIENT, Some(HintLevel::L2), 1), // L3 disabled → L2
            (Tier::Master, HintLevel::L3, INSUFFICIENT, Some(HintLevel::L2), 1), // L3 disabled → L2
            (Tier::Master, HintLevel::L3, ZERO, Some(HintLevel::L1), 0), // L3 disabled → L1
            (Tier::Master, HintLevel::L4, SUFFICIENT, None, 0),          // L4 disabled, no deduction
            (Tier::Master, HintLevel::L4, INSUFFICIENT, None, 0),
            (Tier::Master, HintLevel::L4, ZERO, None, 0),
        ];

        assert_eq!(cases.len(), 36, "matrix must cover all 36 combos");

        for &(tier, requested, initial_balance, expected_resolved, expected_cost) in cases {
            assert!(
                expected_cost <= initial_balance,
                "test table bug: cost {expected_cost} > balance {initial_balance} for ({requested:?}, {tier:?})"
            );
            let mut meta = MetaState::with_data_dir(None);
            meta.profile.coins = initial_balance;
            let resolved = meta.charge_hint(requested, tier);
            assert_eq!(
                resolved, expected_resolved,
                "charge_hint({requested:?}, {tier:?}) at balance {initial_balance} resolved wrong"
            );
            let expected_final = initial_balance - expected_cost;
            assert_eq!(
                meta.profile.coins, expected_final,
                "charge_hint({requested:?}, {tier:?}) at balance {initial_balance}: deduction wrong (expected {initial_balance} − {expected_cost} = {expected_final}, got {})",
                meta.profile.coins
            );
            // Balance never goes negative and never increases from a charge.
            assert!(
                meta.profile.coins <= initial_balance,
                "balance increased after charge ({requested:?}, {tier:?}): {initial_balance} → {}",
                meta.profile.coins
            );
        }
    }

    #[test]
    fn complete_level_l4_does_not_record_or_overwrite_best_time() {
        let mut meta = MetaState::with_data_dir(None);
        // L4 clear on an unplayed level must not create a best_time entry.
        meta.complete_level(CompletionReport {
            level_key: "lvl_l4".to_string(),
            elapsed_secs: 2.0,
            hint_count: 0,
            hint_max: Some(HintLevel::L4),
            tier: Tier::Sprout,
        });
        assert_eq!(meta.best_time("lvl_l4"), None, "L4 auto-solve must not set best_time");

        // Genuine clear sets best_time = 60.0; faster L4 clear must not overwrite it.
        meta.complete_level(report("lvl_l4", None, Tier::Sprout));
        assert_eq!(meta.best_time("lvl_l4"), Some(60.0));
        meta.complete_level(CompletionReport {
            level_key: "lvl_l4".to_string(),
            elapsed_secs: 1.5,
            hint_count: 0,
            hint_max: Some(HintLevel::L4),
            tier: Tier::Sprout,
        });
        assert_eq!(
            meta.best_time("lvl_l4"),
            Some(60.0),
            "L4 auto-solve must not overwrite genuine best_time"
        );
    }

    #[test]
    fn best_times_and_steps_persist_atomically_without_tmp_files() {
        use std::sync::atomic::{AtomicU64, Ordering};
        static SEQ: AtomicU64 = AtomicU64::new(0);
        let dir = std::env::temp_dir().join(format!(
            "lwp-meta-atomic-{}-{}",
            std::process::id(),
            SEQ.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("create temp dir");

        let mut meta = MetaState::with_data_dir(Some(dir.clone()));
        meta.complete_level(report("ladder_Level1", None, Tier::Sprout));
        meta.record_steps("sokoban_intro_1", 7);

        let reloaded = MetaState::with_data_dir(Some(dir.clone()));
        assert_eq!(reloaded.best_time("ladder_Level1"), Some(60.0));
        assert_eq!(reloaded.best_steps("sokoban_intro_1"), Some(7));

        let leftover_tmps: Vec<_> = std::fs::read_dir(&dir)
            .unwrap()
            .filter_map(|e| e.ok())
            .filter(|e| e.file_name().to_string_lossy().ends_with(".tmp"))
            .collect();
        assert!(leftover_tmps.is_empty(), "atomic writes must not leave .tmp files");

        let _ = std::fs::remove_dir_all(&dir);
    }
}
