// MetaState: game-agnostic shell state.
//
// Holds fields that are NOT specific to any single game — language, sound,
// best-times, best-steps, break reminder, help toggle. Reserved for #5 to add
// wood-coin / star / level progression fields.
//
// Implements ProgressionSink so `complete_level()` has a single entry point
// for recording completions (replacing the two-site record_completion dup).
//
// `best_steps` is the step-scoring analogue of `best_times`: Sokoban scores by
// step count, so it records here via `record_steps` rather than through
// `ProgressionSink::record_completion` (which is time-based).

use std::collections::HashMap;

use crate::core::{Language, ProgressionSink};

use super::registry::Registry;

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
        MetaState {
            language: Language::Chinese,
            cjk_available: false,
            sound_enabled: true,
            best_times: Self::load_best_times(dir.as_deref()),
            best_steps: Self::load_best_steps(dir.as_deref()),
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

    fn save_best_times(&self, times: &HashMap<String, f64>) {
        if let Some(dir) = &self.data_dir {
            let _ = std::fs::create_dir_all(dir);
            let path = dir.join("best_times.json");
            if let Ok(json) = serde_json::to_string_pretty(times) {
                let _ = std::fs::write(path, json);
            }
        }
    }

    fn save_best_steps(&self, steps: &HashMap<String, u32>) {
        if let Some(dir) = &self.data_dir {
            let _ = std::fs::create_dir_all(dir);
            let path = dir.join("best_steps.json");
            if let Ok(json) = serde_json::to_string_pretty(steps) {
                let _ = std::fs::write(path, json);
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
}
