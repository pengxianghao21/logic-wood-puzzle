// MetaState: game-agnostic shell state.
//
// Holds fields that are NOT specific to any single game — language, sound,
// best-times, break reminder, help toggle. Reserved for #5 to add wood-coin /
// star / level progression fields.
//
// Implements ProgressionSink so `complete_level()` has a single entry point
// for recording completions (replacing the two-site record_completion dup).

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
    pub show_help: bool,
    pub break_reminder_at: Option<f64>,
    pub show_break_reminder: bool,
    /// Game plugin registry — holds all available GamePlugin impls.
    pub registry: Registry,
}

impl MetaState {
    /// Create a new MetaState with defaults (Chinese, sound on, no best times).
    pub fn new() -> Self {
        MetaState {
            language: Language::Chinese,
            cjk_available: false,
            sound_enabled: true,
            best_times: Self::load_best_times(),
            show_help: false,
            break_reminder_at: None,
            show_break_reminder: false,
            registry: Registry::new(),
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

    fn load_best_times() -> HashMap<String, f64> {
        Self::data_dir()
            .and_then(|dir| {
                let path = dir.join("best_times.json");
                std::fs::read_to_string(path).ok()
            })
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    fn save_best_times(times: &HashMap<String, f64>) {
        if let Some(dir) = Self::data_dir() {
            let _ = std::fs::create_dir_all(&dir);
            let path = dir.join("best_times.json");
            if let Ok(json) = serde_json::to_string_pretty(times) {
                let _ = std::fs::write(path, json);
            }
        }
    }

    /// Look up the best time for a given mode key.
    pub fn best_time(&self, key: &str) -> Option<f64> {
        self.best_times.get(key).copied()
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
            Self::save_best_times(&self.best_times);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_progression_sink_records_best_time() {
        let mut meta = MetaState::new();
        // Clear any loaded best times from disk so the test is deterministic.
        meta.best_times.clear();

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
        let mut meta = MetaState::new();
        assert_eq!(meta.language, Language::Chinese);
        meta.toggle_language();
        assert_eq!(meta.language, Language::English);
        meta.toggle_language();
        assert_eq!(meta.language, Language::Chinese);
    }
}
