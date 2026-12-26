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
use super::settings::{DesktopMaterial, Settings, ThemeMode, SETTINGS_VERSION};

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
    /// Difficulty tier chosen per level. Drives Master no-spoiler challenge mode
    /// (L3/L4 disabled) and the deadlock-nudge threshold.
    pub tier: Tier,
    /// Active tabletop visual theme mode (Sunlit daytime default, Walnut opt-in evening).
    pub theme: ThemeMode,
    /// Active Craft Desktop Material skin (synced with `theme` and gated by `profile.unlocked_materials`).
    pub material: DesktopMaterial,
    /// Cross-game progression (Workshop Stamp Album, stars, unlocked materials, plus legacy fields).
    pub profile: Profile,
    /// World map for the Workshop Stamp Map / Collection Book (4 craft regions across all 4 games).
    pub map: WorldMap,
    /// Game plugin registry — holds all available GamePlugin impls.
    pub registry: Registry,
    /// Root data directory for persistence. `None` disables disk I/O (tests,
    /// headless envs without a data dir). Production uses `dirs::data_dir()`.
    pub(crate) data_dir: Option<std::path::PathBuf>,
}

impl MetaState {
    /// Create a new MetaState using the platform data directory (`cjk_available = false`).
    /// Startup callers that detect CJK font availability should prefer
    /// [`MetaState::new_with_cjk`].
    pub fn new() -> Self {
        Self::with_data_dir(Self::data_dir())
    }

    /// Create a new MetaState using the platform data directory and the detected
    /// CJK font availability. Loads `settings.json` and falls back from Chinese
    /// to English when `!cjk_available`.
    pub fn new_with_cjk(cjk_available: bool) -> Self {
        Self::with_data_dir_and_cjk(Self::data_dir(), cjk_available)
    }

    /// Build a MetaState pinned to an explicit data directory (`cjk_available = false`).
    /// `None` makes the state fully in-memory — used by tests so they never touch
    /// the developer's real `best_times.json` / `profile.json` / `settings.json`.
    pub(crate) fn with_data_dir(dir: Option<std::path::PathBuf>) -> Self {
        Self::with_data_dir_and_cjk(dir, false)
    }

    /// Build a MetaState pinned to an explicit data directory and CJK font
    /// availability. Loads `settings.json` (falling back from Chinese to English
    /// when `!cjk_available`), `profile.json`, `best_times.json`, and
    /// `best_steps.json`. `None` disables all disk I/O.
    pub(crate) fn with_data_dir_and_cjk(dir: Option<std::path::PathBuf>, cjk_available: bool) -> Self {
        let settings = Settings::load(dir.as_deref());
        let profile = Profile::load(dir.as_deref());
        let language = if !cjk_available && settings.language == Language::Chinese {
            Language::English
        } else {
            settings.language
        };
        let material = if profile.is_desktop_material_unlocked(settings.material) {
            settings.material
        } else {
            match settings.theme {
                ThemeMode::Sunlit => DesktopMaterial::SunlitBirch,
                ThemeMode::Walnut => DesktopMaterial::WarmWalnut,
            }
        };
        let theme = material.theme_mode();
        MetaState {
            language,
            cjk_available,
            sound_enabled: settings.sound_enabled,
            best_times: Self::load_best_times(dir.as_deref()),
            best_steps: Self::load_best_steps(dir.as_deref()),
            show_help: false,
            break_reminder_at: None,
            show_break_reminder: false,
            tier: settings.tier,
            theme,
            material,
            profile,
            map: WorldMap::workshop_v05(),
            registry: Registry::new(),
            data_dir: dir,
        }
    }

    fn save_settings(&self) {
        let settings = Settings {
            version: SETTINGS_VERSION,
            language: self.language,
            sound_enabled: self.sound_enabled,
            tier: self.tier,
            theme: self.theme,
            material: self.material,
        };
        settings.save(self.data_dir.as_deref());
    }

    /// Set the active UI language and persist settings to `settings.json`.
    /// Refuses to switch to `Language::Chinese` when `!self.cjk_available`
    /// (no-op: neither updates memory nor writes to disk).
    pub fn set_language(&mut self, lang: Language) {
        if lang == Language::Chinese && !self.cjk_available {
            return;
        }
        self.language = lang;
        self.save_settings();
    }

    /// Enable or mute sound effects and persist settings to `settings.json`.
    pub fn set_sound_enabled(&mut self, on: bool) {
        self.sound_enabled = on;
        self.save_settings();
    }

    /// Set the active difficulty tier and persist settings to `settings.json`.
    pub fn set_tier(&mut self, tier: Tier) {
        self.tier = tier;
        self.save_settings();
    }

    /// Set the active Craft Desktop Material and persist settings to `settings.json`.
    /// Refuses and returns `false` (without mutating state or writing to disk) if
    /// `material` is not unlocked in `self.profile`. Otherwise updates `self.material`,
    /// syncs `self.theme = material.theme_mode()`, persists `settings.json`, and
    /// returns `true`.
    #[allow(dead_code)] // Consumed by v0.4 Wave 2 UI desktop material switcher and tests.
    pub fn set_material(&mut self, material: DesktopMaterial) -> bool {
        if !self.profile.is_desktop_material_unlocked(material) {
            return false;
        }
        self.material = material;
        self.theme = material.theme_mode();
        self.save_settings();
        true
    }

    /// Set the active tabletop theme mode, keep `self.material` synced, and persist
    /// settings to `settings.json`. No-op on disk when `data_dir` is `None`.
    pub fn set_theme(&mut self, theme: ThemeMode) {
        self.theme = theme;
        match theme {
            ThemeMode::Walnut => {
                self.material = DesktopMaterial::WarmWalnut;
            }
            ThemeMode::Sunlit => {
                if self.material == DesktopMaterial::WarmWalnut {
                    self.material = DesktopMaterial::SunlitBirch;
                }
            }
        }
        self.save_settings();
    }

    /// Toggle between Chinese and English and persist settings to `settings.json`.
    /// Switching to Chinese is a no-op when `!self.cjk_available`.
    pub fn toggle_language(&mut self) {
        let next = match self.language {
            Language::Chinese => Language::English,
            Language::English => Language::Chinese,
        };
        self.set_language(next);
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

    // --- hint availability seam (Craft Meta v0.3: free progressive hints) ---

    /// Resolve a hint request against the active difficulty tier and return the
    /// level that will fire, or `None` if disabled (Master L3/L4). Under Craft
    /// Meta (v0.3), hints are always free (`hint_cost == Some(0)`) and never
    /// deduct coins or downgrade for balance.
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
        let mut meta = MetaState::with_data_dir_and_cjk(None, true);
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
    fn charge_hint_artisan_is_free_never_deducts_or_downgrades() {
        for coins in [0, 1, 5] {
            let mut meta = MetaState::with_data_dir(None);
            meta.profile.coins = coins;
            for l in [HintLevel::L1, HintLevel::L2, HintLevel::L3, HintLevel::L4] {
                let resolved = meta.charge_hint(l, Tier::Artisan);
                assert_eq!(resolved, Some(l), "Artisan {l:?} must never downgrade at {coins} coins");
                assert_eq!(meta.profile.coins, coins, "Craft Meta hints never deduct coins");
            }
        }
    }

    #[test]
    fn charge_hint_master_disables_l3_and_l4_and_keeps_l1_l2_free() {
        let mut meta = MetaState::with_data_dir(None);
        meta.profile.coins = 0;
        assert_eq!(meta.charge_hint(HintLevel::L1, Tier::Master), Some(HintLevel::L1));
        assert_eq!(meta.charge_hint(HintLevel::L2, Tier::Master), Some(HintLevel::L2));
        assert_eq!(meta.charge_hint(HintLevel::L3, Tier::Master), None);
        assert_eq!(meta.charge_hint(HintLevel::L4, Tier::Master), None);
        assert_eq!(meta.profile.coins, 0, "no deduction on Master hints");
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

    // Integration matrix over `charge_hint` under Craft Meta (v0.3).
    // 3 tiers × 4 hint levels × 3 balance states = 36 combos. Verifies every
    // enabled hint resolves without coin-gating or coin deduction, and Master
    // L3/L4 remain disabled (`None`).
    #[test]
    fn charge_hint_matrix_36_combos_always_free_under_craft_meta() {
        const SUFFICIENT: u32 = 5;
        const LOW: u32 = 2;
        const ZERO: u32 = 0;

        // (tier, requested, initial_balance) -> expected_resolved
        let cases: &[(Tier, HintLevel, u32, Option<HintLevel>)] = &[
            // Sprout — all free, balance unchanged.
            (Tier::Sprout, HintLevel::L1, SUFFICIENT, Some(HintLevel::L1)),
            (Tier::Sprout, HintLevel::L1, LOW, Some(HintLevel::L1)),
            (Tier::Sprout, HintLevel::L1, ZERO, Some(HintLevel::L1)),
            (Tier::Sprout, HintLevel::L2, SUFFICIENT, Some(HintLevel::L2)),
            (Tier::Sprout, HintLevel::L2, LOW, Some(HintLevel::L2)),
            (Tier::Sprout, HintLevel::L2, ZERO, Some(HintLevel::L2)),
            (Tier::Sprout, HintLevel::L3, SUFFICIENT, Some(HintLevel::L3)),
            (Tier::Sprout, HintLevel::L3, LOW, Some(HintLevel::L3)),
            (Tier::Sprout, HintLevel::L3, ZERO, Some(HintLevel::L3)),
            (Tier::Sprout, HintLevel::L4, SUFFICIENT, Some(HintLevel::L4)),
            (Tier::Sprout, HintLevel::L4, LOW, Some(HintLevel::L4)),
            (Tier::Sprout, HintLevel::L4, ZERO, Some(HintLevel::L4)),
            // Artisan — all free, never coin-gated or downgraded.
            (Tier::Artisan, HintLevel::L1, SUFFICIENT, Some(HintLevel::L1)),
            (Tier::Artisan, HintLevel::L1, LOW, Some(HintLevel::L1)),
            (Tier::Artisan, HintLevel::L1, ZERO, Some(HintLevel::L1)),
            (Tier::Artisan, HintLevel::L2, SUFFICIENT, Some(HintLevel::L2)),
            (Tier::Artisan, HintLevel::L2, LOW, Some(HintLevel::L2)),
            (Tier::Artisan, HintLevel::L2, ZERO, Some(HintLevel::L2)),
            (Tier::Artisan, HintLevel::L3, SUFFICIENT, Some(HintLevel::L3)),
            (Tier::Artisan, HintLevel::L3, LOW, Some(HintLevel::L3)),
            (Tier::Artisan, HintLevel::L3, ZERO, Some(HintLevel::L3)),
            (Tier::Artisan, HintLevel::L4, SUFFICIENT, Some(HintLevel::L4)),
            (Tier::Artisan, HintLevel::L4, LOW, Some(HintLevel::L4)),
            (Tier::Artisan, HintLevel::L4, ZERO, Some(HintLevel::L4)),
            // Master — L1/L2 free, L3/L4 disabled (no-spoiler mode).
            (Tier::Master, HintLevel::L1, SUFFICIENT, Some(HintLevel::L1)),
            (Tier::Master, HintLevel::L1, LOW, Some(HintLevel::L1)),
            (Tier::Master, HintLevel::L1, ZERO, Some(HintLevel::L1)),
            (Tier::Master, HintLevel::L2, SUFFICIENT, Some(HintLevel::L2)),
            (Tier::Master, HintLevel::L2, LOW, Some(HintLevel::L2)),
            (Tier::Master, HintLevel::L2, ZERO, Some(HintLevel::L2)),
            (Tier::Master, HintLevel::L3, SUFFICIENT, None),
            (Tier::Master, HintLevel::L3, LOW, None),
            (Tier::Master, HintLevel::L3, ZERO, None),
            (Tier::Master, HintLevel::L4, SUFFICIENT, None),
            (Tier::Master, HintLevel::L4, LOW, None),
            (Tier::Master, HintLevel::L4, ZERO, None),
        ];

        assert_eq!(cases.len(), 36, "matrix must cover all 36 combos");

        for &(tier, requested, initial_balance, expected_resolved) in cases {
            let mut meta = MetaState::with_data_dir(None);
            meta.profile.coins = initial_balance;
            let resolved = meta.charge_hint(requested, tier);
            assert_eq!(
                resolved, expected_resolved,
                "charge_hint({requested:?}, {tier:?}) at balance {initial_balance} resolved wrong"
            );
            assert_eq!(
                meta.profile.coins, initial_balance,
                "Craft Meta: charge_hint({requested:?}, {tier:?}) must never deduct coins"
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

    struct TempDir(std::path::PathBuf);

    impl TempDir {
        fn new(label: &str) -> Self {
            use std::sync::atomic::{AtomicU64, Ordering};
            static SEQ: AtomicU64 = AtomicU64::new(0);
            let seq = SEQ.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir().join(format!("lwp-meta-{label}-{}-{seq}", std::process::id()));
            let _ = std::fs::remove_dir_all(&path);
            std::fs::create_dir_all(&path).expect("create temp dir");
            Self(path)
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn settings_roundtrip_all_four_fields() {
        let dir = TempDir::new("settings-rt");
        let mut meta = MetaState::with_data_dir_and_cjk(Some(dir.0.clone()), true);
        assert_eq!(meta.language, Language::Chinese);
        assert!(meta.sound_enabled);
        assert_eq!(meta.tier, Tier::Sprout);
        assert_eq!(meta.theme, ThemeMode::Sunlit);

        meta.set_language(Language::English);
        meta.set_sound_enabled(false);
        meta.set_tier(Tier::Master);
        meta.set_theme(ThemeMode::Walnut);

        let reloaded = MetaState::with_data_dir_and_cjk(Some(dir.0.clone()), true);
        assert_eq!(reloaded.language, Language::English);
        assert!(!reloaded.sound_enabled);
        assert_eq!(reloaded.tier, Tier::Master);
        assert_eq!(reloaded.theme, ThemeMode::Walnut);

        // Switch all four settings again (including back to Chinese & Sunlit) and reload.
        let mut meta2 = reloaded;
        meta2.set_language(Language::Chinese);
        meta2.set_sound_enabled(true);
        meta2.set_tier(Tier::Artisan);
        meta2.set_theme(ThemeMode::Sunlit);

        let reloaded2 = MetaState::with_data_dir_and_cjk(Some(dir.0.clone()), true);
        assert_eq!(reloaded2.language, Language::Chinese);
        assert!(reloaded2.sound_enabled);
        assert_eq!(reloaded2.tier, Tier::Artisan);
        assert_eq!(reloaded2.theme, ThemeMode::Sunlit);

        let leftover_tmps: Vec<_> = std::fs::read_dir(&dir.0)
            .unwrap()
            .filter_map(|e| e.ok())
            .filter(|e| e.file_name().to_string_lossy().ends_with(".tmp"))
            .collect();
        assert!(leftover_tmps.is_empty(), "atomic writes must not leave .tmp files");
    }

    #[test]
    fn settings_cjk_fallback_on_load_and_set_language_guard() {
        let dir = TempDir::new("settings-cjk");
        let mut writer = MetaState::with_data_dir_and_cjk(Some(dir.0.clone()), true);
        writer.set_language(Language::Chinese);
        writer.set_sound_enabled(false);
        writer.set_tier(Tier::Master);
        writer.set_theme(ThemeMode::Walnut);

        // Loading with !cjk_available falls back to English while preserving other settings.
        let no_cjk = MetaState::with_data_dir_and_cjk(Some(dir.0.clone()), false);
        assert_eq!(no_cjk.language, Language::English);
        assert!(!no_cjk.sound_enabled);
        assert_eq!(no_cjk.tier, Tier::Master);
        assert_eq!(no_cjk.theme, ThemeMode::Walnut);

        // Default with_data_dir(Some(dir)) has cjk_available = false -> also falls back.
        let default_dir = MetaState::with_data_dir(Some(dir.0.clone()));
        assert_eq!(default_dir.language, Language::English);
        assert!(!default_dir.sound_enabled);
        assert_eq!(default_dir.tier, Tier::Master);
        assert_eq!(default_dir.theme, ThemeMode::Walnut);

        // Fallback on load does not overwrite settings.json on disk.
        let with_cjk = MetaState::with_data_dir_and_cjk(Some(dir.0.clone()), true);
        assert_eq!(with_cjk.language, Language::Chinese);
        assert_eq!(with_cjk.theme, ThemeMode::Walnut);

        // set_language refuses Chinese when !cjk_available and does not write to disk.
        let guard_dir = TempDir::new("settings-cjk-guard");
        let mut guarded = MetaState::with_data_dir_and_cjk(Some(guard_dir.0.clone()), false);
        assert_eq!(guarded.language, Language::English);
        guarded.set_language(Language::Chinese);
        assert_eq!(guarded.language, Language::English);
        assert!(
            !guard_dir.0.join("settings.json").exists(),
            "refused set_language(Chinese) must be a no-op with no disk write"
        );
        guarded.toggle_language();
        assert_eq!(guarded.language, Language::English);
        assert!(!guard_dir.0.join("settings.json").exists());
    }

    #[test]
    fn settings_corrupt_file_quarantines_on_load() {
        let dir = TempDir::new("settings-corrupt");
        let raw = "{ corrupt settings";
        std::fs::write(dir.0.join("settings.json"), raw).unwrap();

        let meta = MetaState::with_data_dir_and_cjk(Some(dir.0.clone()), true);
        assert_eq!(meta.language, Language::Chinese);
        assert!(meta.sound_enabled);
        assert_eq!(meta.tier, Tier::Sprout);
        assert_eq!(meta.theme, ThemeMode::Sunlit);
        assert!(!dir.0.join("settings.json").exists());
        assert_eq!(
            std::fs::read_to_string(dir.0.join("settings.json.corrupt")).unwrap(),
            raw
        );

        // When !cjk_available, quarantined corrupt file still yields English fallback.
        let dir2 = TempDir::new("settings-corrupt-nocjk");
        std::fs::write(dir2.0.join("settings.json"), raw).unwrap();
        let meta2 = MetaState::with_data_dir(Some(dir2.0.clone()));
        assert_eq!(meta2.language, Language::English);
        assert!(meta2.sound_enabled);
        assert_eq!(meta2.tier, Tier::Sprout);
        assert_eq!(meta2.theme, ThemeMode::Sunlit);
        assert!(!dir2.0.join("settings.json").exists());
        assert_eq!(
            std::fs::read_to_string(dir2.0.join("settings.json.corrupt")).unwrap(),
            raw
        );
    }

    #[test]
    fn settings_none_data_dir_writes_are_noops() {
        let mut meta = MetaState::with_data_dir_and_cjk(None, true);
        meta.set_language(Language::English);
        meta.set_sound_enabled(false);
        meta.set_tier(Tier::Master);
        meta.set_theme(ThemeMode::Walnut);
        assert_eq!(meta.language, Language::English);
        assert!(!meta.sound_enabled);
        assert_eq!(meta.tier, Tier::Master);
        assert_eq!(meta.theme, ThemeMode::Walnut);

        let mut no_cjk = MetaState::with_data_dir(None);
        assert_eq!(no_cjk.language, Language::English);
        no_cjk.set_language(Language::Chinese);
        assert_eq!(no_cjk.language, Language::English);
        no_cjk.set_sound_enabled(false);
        no_cjk.set_tier(Tier::Artisan);
        no_cjk.set_theme(ThemeMode::Walnut);
        assert!(!no_cjk.sound_enabled);
        assert_eq!(no_cjk.tier, Tier::Artisan);
        assert_eq!(no_cjk.theme, ThemeMode::Walnut);
    }

    #[test]
    fn settings_missing_fields_use_defaults_on_load() {
        let dir = TempDir::new("settings-partial");
        std::fs::write(dir.0.join("settings.json"), r#"{"version": 1, "tier": "Artisan"}"#).unwrap();

        let with_cjk = MetaState::with_data_dir_and_cjk(Some(dir.0.clone()), true);
        assert_eq!(with_cjk.language, Language::Chinese);
        assert!(with_cjk.sound_enabled);
        assert_eq!(with_cjk.tier, Tier::Artisan);
        assert_eq!(with_cjk.theme, ThemeMode::Sunlit);

        let without_cjk = MetaState::with_data_dir(Some(dir.0.clone()));
        assert_eq!(without_cjk.language, Language::English);
        assert!(without_cjk.sound_enabled);
        assert_eq!(without_cjk.tier, Tier::Artisan);
        assert_eq!(without_cjk.theme, ThemeMode::Sunlit);
    }

    #[test]
    fn complete_level_persists_stamps_and_material_milestone_unlock() {
        let dir = TempDir::new("craft-milestones");
        let mut meta = MetaState::with_data_dir(Some(dir.0.clone()));
        for i in 1..=5 {
            let delta = meta.complete_level(report(&format!("craft_{i}"), None, Tier::Sprout));
            assert!(delta.is_new_stamp);
            assert!(delta.best_stars_improved);
            assert_eq!(delta.total_stamps, i);
            assert_eq!(delta.unlocked_material, None);
        }
        let d6 = meta.complete_level(report("craft_6", Some(HintLevel::L1), Tier::Artisan));
        assert!(d6.is_new_stamp);
        assert!(d6.best_stars_improved);
        assert_eq!(d6.new_stars, 2);
        assert_eq!(d6.prev_stars, 0);
        assert_eq!(d6.total_stamps, 6);
        assert_eq!(d6.unlocked_material.as_deref(), Some("sage_felt"));

        let reloaded = MetaState::with_data_dir(Some(dir.0.clone()));
        assert_eq!(reloaded.profile.total_stamps(), 6);
        assert_eq!(reloaded.profile.total_stars(), 17);
        assert!(reloaded.profile.has_stamp("craft_6"));
        assert_eq!(reloaded.profile.stars_for("craft_6"), 2);
        assert!(reloaded.profile.unlocked_materials.iter().any(|m| m == "sage_felt"));
    }

    #[test]
    fn legacy_v03_settings_load_reconciles_material_in_meta_state() {
        // Legacy v0.3 Sunlit without `material` -> SunlitBirch.
        let dir_sunlit = TempDir::new("v03-meta-sunlit");
        std::fs::write(
            dir_sunlit.0.join("settings.json"),
            r#"{"version":1,"language":"English","sound_enabled":true,"tier":"Sprout","theme":"Sunlit"}"#,
        )
        .unwrap();
        let meta_sunlit = MetaState::with_data_dir(Some(dir_sunlit.0.clone()));
        assert_eq!(meta_sunlit.theme, ThemeMode::Sunlit);
        assert_eq!(meta_sunlit.material, DesktopMaterial::SunlitBirch);
        assert!(!dir_sunlit.0.join("settings.json.corrupt").exists());

        // Legacy v0.3 Walnut without `material` -> WarmWalnut.
        let dir_walnut = TempDir::new("v03-meta-walnut");
        std::fs::write(
            dir_walnut.0.join("settings.json"),
            r#"{"version":1,"language":"English","sound_enabled":false,"tier":"Master","theme":"Walnut"}"#,
        )
        .unwrap();
        let meta_walnut = MetaState::with_data_dir(Some(dir_walnut.0.clone()));
        assert_eq!(meta_walnut.theme, ThemeMode::Walnut);
        assert_eq!(meta_walnut.material, DesktopMaterial::WarmWalnut);
        assert!(!dir_walnut.0.join("settings.json.corrupt").exists());
    }

    #[test]
    fn set_material_gates_locked_skins_unlocks_at_milestones_and_persists() {
        let dir = TempDir::new("material-gating");
        let mut meta = MetaState::with_data_dir(Some(dir.0.clone()));
        assert_eq!(meta.material, DesktopMaterial::SunlitBirch);
        assert_eq!(meta.theme, ThemeMode::Sunlit);

        // Locked milestone materials are refused with no state mutation or disk write.
        assert!(!meta.set_material(DesktopMaterial::SageFelt));
        assert!(!meta.set_material(DesktopMaterial::HoneyCedar));
        assert_eq!(meta.material, DesktopMaterial::SunlitBirch);
        assert_eq!(meta.theme, ThemeMode::Sunlit);
        assert!(
            !dir.0.join("settings.json").exists(),
            "refused set_material must not write settings.json"
        );

        // Starter WarmWalnut succeeds and syncs theme -> Walnut.
        assert!(meta.set_material(DesktopMaterial::WarmWalnut));
        assert_eq!(meta.material, DesktopMaterial::WarmWalnut);
        assert_eq!(meta.theme, ThemeMode::Walnut);
        let reloaded_walnut = MetaState::with_data_dir(Some(dir.0.clone()));
        assert_eq!(reloaded_walnut.material, DesktopMaterial::WarmWalnut);
        assert_eq!(reloaded_walnut.theme, ThemeMode::Walnut);

        // Earn 6 stamps -> SageFelt unlocks; selecting it syncs theme back to Sunlit and persists.
        for i in 1..=6 {
            meta.complete_level(report(&format!("mat_lvl_{i}"), None, Tier::Sprout));
        }
        assert!(meta.set_material(DesktopMaterial::SageFelt));
        assert_eq!(meta.material, DesktopMaterial::SageFelt);
        assert_eq!(meta.theme, ThemeMode::Sunlit);
        assert!(!meta.set_material(DesktopMaterial::HoneyCedar));
        assert_eq!(meta.material, DesktopMaterial::SageFelt);

        let reloaded_sage = MetaState::with_data_dir(Some(dir.0.clone()));
        assert_eq!(reloaded_sage.material, DesktopMaterial::SageFelt);
        assert_eq!(reloaded_sage.theme, ThemeMode::Sunlit);

        // Earn 6 more stamps (total 12) -> HoneyCedar unlocks and persists across reload.
        for i in 7..=12 {
            meta.complete_level(report(&format!("mat_lvl_{i}"), None, Tier::Sprout));
        }
        assert!(meta.set_material(DesktopMaterial::HoneyCedar));
        assert_eq!(meta.material, DesktopMaterial::HoneyCedar);
        assert_eq!(meta.theme, ThemeMode::Sunlit);

        let reloaded_cedar = MetaState::with_data_dir(Some(dir.0.clone()));
        assert_eq!(reloaded_cedar.material, DesktopMaterial::HoneyCedar);
        assert_eq!(reloaded_cedar.theme, ThemeMode::Sunlit);
    }

    #[test]
    fn load_falls_back_when_saved_material_is_not_unlocked_in_profile() {
        // Saved SageFelt without 6-stamp unlock -> falls back to SunlitBirch.
        let dir_sunlit = TempDir::new("locked-saved-sunlit");
        std::fs::write(
            dir_sunlit.0.join("settings.json"),
            r#"{"version":1,"theme":"Sunlit","material":"SageFelt"}"#,
        )
        .unwrap();
        let meta_sunlit = MetaState::with_data_dir(Some(dir_sunlit.0.clone()));
        assert_eq!(meta_sunlit.material, DesktopMaterial::SunlitBirch);
        assert_eq!(meta_sunlit.theme, ThemeMode::Sunlit);

        // Saved HoneyCedar with Walnut theme and no unlock -> falls back to WarmWalnut.
        let dir_walnut = TempDir::new("locked-saved-walnut");
        std::fs::write(
            dir_walnut.0.join("settings.json"),
            r#"{"version":1,"theme":"Walnut","material":"HoneyCedar"}"#,
        )
        .unwrap();
        let meta_walnut = MetaState::with_data_dir(Some(dir_walnut.0.clone()));
        assert_eq!(meta_walnut.material, DesktopMaterial::WarmWalnut);
        assert_eq!(meta_walnut.theme, ThemeMode::Walnut);
    }

    #[test]
    fn set_theme_syncs_material_and_preserves_sunlit_skins() {
        let mut meta = MetaState::with_data_dir(None);
        assert_eq!(meta.theme, ThemeMode::Sunlit);
        assert_eq!(meta.material, DesktopMaterial::SunlitBirch);

        // Sunlit <-> Walnut round-trip syncs SunlitBirch <-> WarmWalnut.
        meta.set_theme(ThemeMode::Walnut);
        assert_eq!(meta.theme, ThemeMode::Walnut);
        assert_eq!(meta.material, DesktopMaterial::WarmWalnut);

        meta.set_theme(ThemeMode::Sunlit);
        assert_eq!(meta.theme, ThemeMode::Sunlit);
        assert_eq!(meta.material, DesktopMaterial::SunlitBirch);

        // Unlock SageFelt and HoneyCedar: setting Sunlit preserves sunlit skins.
        for i in 1..=12 {
            meta.complete_level(report(&format!("theme_sync_{i}"), None, Tier::Sprout));
        }

        assert!(meta.set_material(DesktopMaterial::SageFelt));
        meta.set_theme(ThemeMode::Sunlit);
        assert_eq!(meta.theme, ThemeMode::Sunlit);
        assert_eq!(meta.material, DesktopMaterial::SageFelt);

        assert!(meta.set_material(DesktopMaterial::HoneyCedar));
        meta.set_theme(ThemeMode::Sunlit);
        assert_eq!(meta.theme, ThemeMode::Sunlit);
        assert_eq!(meta.material, DesktopMaterial::HoneyCedar);

        // Switching to Walnut switches to WarmWalnut; switching back to Sunlit uses SunlitBirch.
        meta.set_theme(ThemeMode::Walnut);
        assert_eq!(meta.theme, ThemeMode::Walnut);
        assert_eq!(meta.material, DesktopMaterial::WarmWalnut);

        meta.set_theme(ThemeMode::Sunlit);
        assert_eq!(meta.theme, ThemeMode::Sunlit);
        assert_eq!(meta.material, DesktopMaterial::SunlitBirch);
    }

    #[test]
    fn meta_state_uses_workshop_v05_world_map_and_tracks_cross_game_progress() {
        let mut meta = MetaState::with_data_dir(None);
        assert_eq!(meta.map.regions.len(), 4);
        assert_eq!(meta.map.region_stamp_progress(1, &meta.profile.cleared), (0, 12));
        assert!(!meta.map.is_region_accessible_in_album(
            2,
            &meta.profile.cleared,
            &meta.profile.stars,
            meta.profile.level
        ));

        // Clear 4 distinct Region 1 entries across all 4 games at 3★ each = 12★.
        for key in ["ladder_Level1", "memory_beginner", "sokoban_intro_1", "sudoku_4x4_1"] {
            meta.complete_level(report(key, None, Tier::Sprout));
        }

        assert_eq!(meta.map.region_stamp_progress(1, &meta.profile.cleared), (4, 12));
        assert_eq!(meta.map.region_stars(1, &meta.profile.stars), 12);
        assert!(meta.map.is_region_accessible_in_album(
            2,
            &meta.profile.cleared,
            &meta.profile.stars,
            meta.profile.level
        ));
        assert_eq!(
            meta.map
                .region_unlock_summary(2, &Language::English, &meta.profile.stars),
            None
        );
    }
}
