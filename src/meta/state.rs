// MetaState: game-agnostic shell state.
//
// Holds fields that are NOT specific to any single game — language, sound,
// best-times, best-steps, break reminder, help toggle, plus the collection-
// wide progression layer: per-level stars, the wood-shavings hint currency,
// and a derived unlock predicate (Sokoban unlocks after Tiling Lv3 or Memory
// beginner is completed).
//
// Implements ProgressionSink so `complete_level()` has a single entry point
// for recording completions (replacing the two-site record_completion dup).
//
// `best_steps` is the step-scoring analogue of `best_times`: Sokoban scores by
// step count, so it records here via `record_steps` rather than through
// `ProgressionSink::record_completion` (which is time-based). Stars are
// recorded via `ProgressionSink::record_stars` and kept as a per-level maximum
// (undo/reset never deduct stars — only a better run overwrites).

use std::collections::HashMap;

use crate::core::{GameKind, Language, ProgressionSink};

use super::registry::Registry;

/// Initial wood-shavings balance for a fresh profile (LOG-25).
pub const INITIAL_WOOD_SHAVINGS: u32 = 10;

/// Hint cost in wood shavings (LOG-25). L1 is free; L4 auto-solve cost is
/// deferred to LOG-8 (HintProvider).
pub const HINT_COST_L2: u32 = 1;
pub const HINT_COST_L3: u32 = 3;

/// Reward for the first 3★ clear of a level (LOG-25 star-milestone earning).
pub const THREE_STAR_REWARD: u32 = 5;

/// Game-agnostic state shared across all games.
#[derive(Debug)]
pub struct MetaState {
    pub language: Language,
    pub cjk_available: bool,
    pub sound_enabled: bool,
    pub best_times: HashMap<String, f64>,
    /// Best (minimum) step counts for step-scored games (Sokoban). Keyed by
    /// level key, e.g. "sokoban_intro_1".
    pub best_steps: HashMap<String, u32>,
    /// Per-level star rating (0–3). Keyed identically to best_times/best_steps.
    /// Stored as a maximum: a worse run never lowers an earned star count
    /// (undo/reset do not deduct stars — LOG-25).
    pub stars: HashMap<String, u8>,
    /// Wood-shavings balance — the hint currency shared across games. L2 costs
    /// `HINT_COST_L2`, L3 costs `HINT_COST_L3`; earned via star milestones.
    pub wood_shavings: u32,
    pub show_help: bool,
    pub break_reminder_at: Option<f64>,
    pub show_break_reminder: bool,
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
    /// real `best_times.json`.
    pub(crate) fn with_data_dir(dir: Option<std::path::PathBuf>) -> Self {
        let wood_shavings = dir
            .as_deref()
            .and_then(|d| std::fs::read_to_string(d.join("wood_shavings.json")).ok())
            .and_then(|s| serde_json::from_str::<u32>(&s).ok())
            .unwrap_or(INITIAL_WOOD_SHAVINGS);
        MetaState {
            language: Language::Chinese,
            cjk_available: false,
            sound_enabled: true,
            best_times: Self::load_best_times(dir.as_deref()),
            best_steps: Self::load_best_steps(dir.as_deref()),
            stars: Self::load_stars(dir.as_deref()),
            wood_shavings,
            show_help: false,
            break_reminder_at: None,
            show_break_reminder: false,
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

    /// Persistent data directory shared by meta (best_times) and tiling (save).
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

    fn load_stars(dir: Option<&std::path::Path>) -> HashMap<String, u8> {
        dir.and_then(|d| std::fs::read_to_string(d.join("stars.json")).ok())
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    fn save_best_times(&self, times: &HashMap<String, f64>) {
        Self::save_json(&self.data_dir, "best_times.json", times);
    }

    fn save_best_steps(&self, steps: &HashMap<String, u32>) {
        Self::save_json(&self.data_dir, "best_steps.json", steps);
    }

    fn save_stars(&self, stars: &HashMap<String, u8>) {
        Self::save_json(&self.data_dir, "stars.json", stars);
    }

    fn save_wood_shavings(&self) {
        if let Some(dir) = &self.data_dir {
            let _ = std::fs::create_dir_all(dir);
            if let Ok(json) = serde_json::to_string_pretty(&self.wood_shavings) {
                let _ = std::fs::write(dir.join("wood_shavings.json"), json);
            }
        }
    }

    // ponytail: collapse the four per-file save bodies into one helper. The
    // prior best_times/best_steps save fns each duplicated create_dir_all +
    // to_string_pretty + write; this keeps the persistence pattern uniform as
    // stars/wood_shavings join it.
    fn save_json<T: serde::Serialize>(dir: &Option<std::path::PathBuf>, name: &str, value: &T) {
        if let Some(dir) = dir {
            let _ = std::fs::create_dir_all(dir);
            if let Ok(json) = serde_json::to_string_pretty(value) {
                let _ = std::fs::write(dir.join(name), json);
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

    // --- stars (LOG-25) ---

    /// Look up the earned star rating for a level key (0 if unplayed).
    pub fn stars(&self, key: &str) -> u8 {
        self.stars.get(key).copied().unwrap_or(0)
    }

    // --- wood shavings (LOG-25) ---

    /// Current wood-shavings balance.
    pub fn wood_shavings(&self) -> u32 {
        self.wood_shavings
    }

    /// Try to spend `cost` shavings. Returns `true` and deducts on success;
    /// `false` (no mutation) when the balance is too low — the caller then
    /// downgrades or disables the hint.
    pub fn spend_shavings(&mut self, cost: u32) -> bool {
        if self.wood_shavings >= cost {
            self.wood_shavings -= cost;
            self.save_wood_shavings();
            true
        } else {
            false
        }
    }

    /// Charge the wood-shavings cost for a hint tier. L2 costs
    /// `HINT_COST_L2`, L3 costs `HINT_COST_L3`; any other tier (L1, or the
    /// not-yet-priced L4) is free. Returns `false` without mutating the
    /// balance when the player cannot afford the tier — the caller then
    /// downgrades or disables the hint.
    pub fn charge_hint(&mut self, tier: u8) -> bool {
        let cost = match tier {
            2 => HINT_COST_L2,
            3 => HINT_COST_L3,
            _ => 0,
        };
        if cost == 0 {
            return true;
        }
        self.spend_shavings(cost)
    }

    /// Add shavings to the balance (star-milestone reward). Persists.
    pub fn earn_shavings(&mut self, amount: u32) {
        self.wood_shavings = self.wood_shavings.saturating_add(amount);
        self.save_wood_shavings();
    }

    // --- progressive unlock (LOG-25) ---
    //
    // Derived from the existing best_times completion records rather than a
    // stored set: it can never drift out of sync with what the player has
    // actually cleared, and it needs no separate persistence file. Tiling and
    // Memory are the entry games and are always unlocked; Sokoban unlocks once
    // Tiling Lv3 ("ladder_Level3") OR Memory beginner ("memory_beginner") is
    // completed.

    /// Whether `kind` is unlocked for play.
    pub fn is_unlocked(&self, kind: GameKind) -> bool {
        match kind {
            GameKind::Tiling | GameKind::Memory => true,
            GameKind::Sudoku | GameKind::Sokoban => {
                self.best_times.contains_key("ladder_Level3") || self.best_times.contains_key("memory_beginner")
            }
        }
    }
}

impl Default for MetaState {
    fn default() -> Self {
        Self::new()
    }
}

impl ProgressionSink for MetaState {
    fn record_completion(&mut self, key: &str, elapsed_secs: f64) {
        let is_best = match self.best_times.get(key) {
            Some(&prev) => elapsed_secs < prev,
            None => true,
        };
        if is_best {
            self.best_times.insert(key.to_string(), elapsed_secs);
            self.save_best_times(&self.best_times);
        }
    }

    fn record_stars(&mut self, key: &str, stars: u8) {
        let prev = self.stars.get(key).copied().unwrap_or(0);
        if stars > prev {
            if prev < 3 && stars == 3 {
                self.earn_shavings(THREE_STAR_REWARD);
            }
            self.stars.insert(key.to_string(), stars);
            self.save_stars(&self.stars);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_progression_sink_records_best_time() {
        // with_data_dir(None) ⇒ fully in-memory: the test never reads or
        // overwrites the developer's real best_times.json.
        let mut meta = MetaState::with_data_dir(None);

        meta.record_completion("test_mode", 60.0);
        assert_eq!(meta.best_time("test_mode"), Some(60.0));

        // A worse time should NOT overwrite.
        meta.record_completion("test_mode", 120.0);
        assert_eq!(meta.best_time("test_mode"), Some(60.0));

        // A better time SHOULD overwrite.
        meta.record_completion("test_mode", 30.0);
        assert_eq!(meta.best_time("test_mode"), Some(30.0));
    }

    #[test]
    fn test_toggle_language() {
        let mut meta = MetaState::with_data_dir(None);
        assert_eq!(meta.language, Language::Chinese);
        meta.toggle_language();
        assert_eq!(meta.language, Language::English);
        meta.toggle_language();
        assert_eq!(meta.language, Language::Chinese);
    }

    #[test]
    fn test_record_steps_keeps_minimum() {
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
    fn test_best_steps_independent_from_best_times() {
        let mut meta = MetaState::with_data_dir(None);
        meta.record_completion("shared_key", 60.0);
        meta.record_steps("shared_key", 5);
        assert_eq!(meta.best_time("shared_key"), Some(60.0));
        assert_eq!(meta.best_steps("shared_key"), Some(5));
    }

    // --- LOG-25: stars ---

    #[test]
    fn test_record_stars_keeps_maximum() {
        let mut meta = MetaState::with_data_dir(None);
        assert_eq!(meta.stars("sokoban_intro_1"), 0);
        meta.record_stars("sokoban_intro_1", 1);
        assert_eq!(meta.stars("sokoban_intro_1"), 1);
        // A worse run does not lower the earned star count.
        meta.record_stars("sokoban_intro_1", 0);
        assert_eq!(meta.stars("sokoban_intro_1"), 1);
        // A better run raises it.
        meta.record_stars("sokoban_intro_1", 3);
        assert_eq!(meta.stars("sokoban_intro_1"), 3);
        // Re-recording 3 does not lower it.
        meta.record_stars("sokoban_intro_1", 2);
        assert_eq!(meta.stars("sokoban_intro_1"), 3);
    }

    #[test]
    fn test_record_stars_independent_per_level() {
        let mut meta = MetaState::with_data_dir(None);
        meta.record_stars("sokoban_intro_1", 3);
        meta.record_stars("sokoban_intro_2", 2);
        assert_eq!(meta.stars("sokoban_intro_1"), 3);
        assert_eq!(meta.stars("sokoban_intro_2"), 2);
        assert_eq!(meta.stars("sokoban_intro_3"), 0);
    }

    #[test]
    fn test_record_stars_via_sink() {
        let mut meta = MetaState::with_data_dir(None);
        ProgressionSink::record_stars(&mut meta, "memory_easy", 2);
        assert_eq!(meta.stars("memory_easy"), 2);
    }

    // --- LOG-25: wood shavings ---

    #[test]
    fn test_initial_wood_shavings_balance() {
        let meta = MetaState::with_data_dir(None);
        assert_eq!(meta.wood_shavings(), INITIAL_WOOD_SHAVINGS);
        assert_eq!(meta.wood_shavings(), 10);
    }

    #[test]
    fn test_spend_shavings_l2_l3_costs() {
        let mut meta = MetaState::with_data_dir(None);
        assert_eq!(HINT_COST_L2, 1);
        assert_eq!(HINT_COST_L3, 3);
        // L2 hint: 10 -> 9.
        assert!(meta.spend_shavings(HINT_COST_L2));
        assert_eq!(meta.wood_shavings(), 9);
        // L3 hint: 9 -> 6.
        assert!(meta.spend_shavings(HINT_COST_L3));
        assert_eq!(meta.wood_shavings(), 6);
    }

    #[test]
    fn test_spend_shavings_insufficient_returns_false() {
        let mut meta = MetaState::with_data_dir(None);
        // Burn down to 2 shavings, then an L3 (cost 3) must fail without
        // mutating the balance — the caller downgrades or disables the hint.
        while meta.wood_shavings() > 2 {
            assert!(meta.spend_shavings(1));
        }
        assert_eq!(meta.wood_shavings(), 2);
        assert!(!meta.spend_shavings(HINT_COST_L3));
        assert_eq!(meta.wood_shavings(), 2, "failed spend must not mutate balance");
    }

    #[test]
    fn test_charge_hint_tier_costs() {
        let mut meta = MetaState::with_data_dir(None);
        // L1 (and any non-L2/L3 tier) is free — always succeeds, no deduction.
        assert!(meta.charge_hint(1));
        assert_eq!(meta.wood_shavings(), INITIAL_WOOD_SHAVINGS);
        // L2 costs 1, L3 costs 3.
        assert!(meta.charge_hint(2));
        assert_eq!(meta.wood_shavings(), INITIAL_WOOD_SHAVINGS - HINT_COST_L2);
        assert!(meta.charge_hint(3));
        assert_eq!(
            meta.wood_shavings(),
            INITIAL_WOOD_SHAVINGS - HINT_COST_L2 - HINT_COST_L3
        );
    }

    #[test]
    fn test_charge_hint_insufficient_downgrades_or_disables() {
        let mut meta = MetaState::with_data_dir(None);
        // Burn down to 2 shavings — an L3 (cost 3) must fail without mutating.
        while meta.wood_shavings() > 2 {
            assert!(meta.charge_hint(2));
        }
        assert_eq!(meta.wood_shavings(), 2);
        assert!(!meta.charge_hint(3));
        assert_eq!(meta.wood_shavings(), 2, "failed charge must not mutate balance");
        // An L2 (cost 1) still succeeds — the caller can downgrade L3→L2.
        assert!(meta.charge_hint(2));
        assert_eq!(meta.wood_shavings(), 1);
    }

    #[test]
    fn test_earn_shavings() {
        let mut meta = MetaState::with_data_dir(None);
        let before = meta.wood_shavings();
        meta.earn_shavings(5);
        assert_eq!(meta.wood_shavings(), before + 5);
    }

    #[test]
    fn test_first_three_star_awards_shavings() {
        let mut meta = MetaState::with_data_dir(None);
        let before = meta.wood_shavings();
        // First 3★ clear awards the milestone reward.
        meta.record_stars("sokoban_intro_1", 3);
        assert_eq!(meta.wood_shavings(), before + THREE_STAR_REWARD);
        // Re-recording 3★ on the same level does NOT re-award.
        meta.record_stars("sokoban_intro_1", 3);
        assert_eq!(meta.wood_shavings(), before + THREE_STAR_REWARD);
    }

    #[test]
    fn test_below_three_stars_does_not_award_shavings() {
        let mut meta = MetaState::with_data_dir(None);
        let before = meta.wood_shavings();
        meta.record_stars("sokoban_intro_1", 2);
        assert_eq!(meta.wood_shavings(), before, "only 3★ triggers the reward");
        // Later upgrading to 3★ does award it.
        meta.record_stars("sokoban_intro_1", 3);
        assert_eq!(meta.wood_shavings(), before + THREE_STAR_REWARD);
    }

    // --- LOG-25: progressive unlock ---

    #[test]
    fn test_sokoban_locked_until_prerequisite_completed() {
        let meta = MetaState::with_data_dir(None);
        // Entry games are always unlocked.
        assert!(meta.is_unlocked(GameKind::Tiling));
        assert!(meta.is_unlocked(GameKind::Memory));
        // Sokoban starts locked.
        assert!(!meta.is_unlocked(GameKind::Sokoban));
    }

    #[test]
    fn test_sokoban_unlocks_after_tiling_level3() {
        let mut meta = MetaState::with_data_dir(None);
        // Tiling Lv2 does not unlock; only Lv3 does.
        meta.record_completion("ladder_Level2", 120.0);
        assert!(!meta.is_unlocked(GameKind::Sokoban));
        meta.record_completion("ladder_Level3", 90.0);
        assert!(meta.is_unlocked(GameKind::Sokoban));
    }

    #[test]
    fn test_sokoban_unlocks_after_memory_beginner() {
        let mut meta = MetaState::with_data_dir(None);
        // A harder Memory tier does not unlock; only Beginner does.
        meta.record_completion("memory_hard", 200.0);
        assert!(!meta.is_unlocked(GameKind::Sokoban));
        meta.record_completion("memory_beginner", 45.0);
        assert!(meta.is_unlocked(GameKind::Sokoban));
    }

    #[test]
    fn test_unlock_predicate_needs_no_data_dir() {
        // with_data_dir(None) is fully in-memory; the predicate derives from
        // best_times, which record_completion mutates in memory.
        let mut meta = MetaState::with_data_dir(None);
        assert!(!meta.is_unlocked(GameKind::Sokoban));
        meta.record_completion("memory_beginner", 30.0);
        assert!(meta.is_unlocked(GameKind::Sokoban));
    }
}
