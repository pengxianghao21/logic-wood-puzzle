// Settings: persisted user preferences stored in `settings.json`.
//
// Stores cross-game user preferences (`language`, `sound_enabled`, `tier`)
// separately from progression (`profile.json`). Mirrors `profile.rs` atomic
// write and corrupt-file quarantine semantics (`settings.json.corrupt`).

use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::core::{Language, Tier};

use super::profile::write_atomic;

/// Current schema version for `settings.json`.
pub const SETTINGS_VERSION: u32 = 1;

fn default_version() -> u32 {
    SETTINGS_VERSION
}

fn default_language() -> Language {
    Language::Chinese
}

fn default_sound_enabled() -> bool {
    true
}

/// Quarantine a corrupt or unsupported-version settings file so the next save
/// does not silently overwrite the user's damaged data.
fn quarantine_settings(path: &Path) {
    let backup = path.with_extension("json.corrupt");
    if let Err(e) = std::fs::rename(path, &backup) {
        eprintln!("settings quarantine failed for {}: {e}", path.display());
    }
}

/// Persisted user preferences stored in `settings.json`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Settings {
    #[serde(default = "default_version")]
    pub version: u32,
    #[serde(default = "default_language")]
    pub language: Language,
    #[serde(default = "default_sound_enabled")]
    pub sound_enabled: bool,
    #[serde(default)]
    pub tier: Tier,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            version: SETTINGS_VERSION,
            language: Language::Chinese,
            sound_enabled: true,
            tier: Tier::default(),
        }
    }
}

impl Settings {
    /// Load user settings from `settings.json` under `dir`. Missing files (or
    /// `dir == None`) return `Settings::default()`. Invalid UTF-8, unparseable
    /// JSON, schema errors, or future schema versions (`version > SETTINGS_VERSION`)
    /// are quarantined to `settings.json.corrupt` instead of being silently
    /// overwritten on the next save.
    pub fn load(dir: Option<&Path>) -> Self {
        let Some(dir) = dir else {
            return Self::default();
        };
        let path = dir.join("settings.json");
        let raw = match std::fs::read_to_string(&path) {
            Ok(s) => s,
            Err(e) if e.kind() == std::io::ErrorKind::InvalidData => {
                eprintln!("settings.json is not valid UTF-8 ({e}); quarantining to settings.json.corrupt");
                quarantine_settings(&path);
                return Self::default();
            }
            Err(_) => return Self::default(),
        };

        let value: serde_json::Value = match serde_json::from_str(&raw) {
            Ok(v) => v,
            Err(e) => {
                eprintln!("settings.json corrupted ({e}); quarantining to settings.json.corrupt");
                quarantine_settings(&path);
                return Self::default();
            }
        };

        // Guard against future schema versions before deserializing fields.
        if let Some(version) = value.get("version").and_then(|v| v.as_u64()) {
            if version > u64::from(SETTINGS_VERSION) {
                eprintln!(
                    "settings.json schema version {version} > supported {SETTINGS_VERSION}; quarantining to settings.json.corrupt"
                );
                quarantine_settings(&path);
                return Self::default();
            }
        }

        match serde_json::from_value::<Self>(value) {
            Ok(settings) => settings,
            Err(e) => {
                eprintln!("settings.json schema error ({e}); quarantining to settings.json.corrupt");
                quarantine_settings(&path);
                Self::default()
            }
        }
    }

    /// Persist atomically to `settings.json`. No-op when `dir` is `None`.
    pub fn save(&self, dir: Option<&Path>) {
        if let Some(dir) = dir {
            if let Ok(json) = serde_json::to_string_pretty(self) {
                let _ = write_atomic(dir, "settings.json", &json);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicU64, Ordering};

    use super::*;

    struct TempDir(std::path::PathBuf);

    impl TempDir {
        fn new(label: &str) -> Self {
            static TEST_SEQ: AtomicU64 = AtomicU64::new(0);
            let seq = TEST_SEQ.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir().join(format!("lwp-settings-{label}-{}-{seq}", std::process::id()));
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
    fn default_has_expected_values() {
        let s = Settings::default();
        assert_eq!(s.version, SETTINGS_VERSION);
        assert_eq!(s.language, Language::Chinese);
        assert!(s.sound_enabled);
        assert_eq!(s.tier, Tier::Sprout);
    }

    #[test]
    fn serde_missing_fields_use_defaults() {
        let empty: Settings = serde_json::from_str("{}").unwrap();
        assert_eq!(empty, Settings::default());

        let version_only: Settings = serde_json::from_str(r#"{"version":1}"#).unwrap();
        assert_eq!(version_only, Settings::default());

        let partial: Settings = serde_json::from_str(r#"{"version":1,"tier":"Master"}"#).unwrap();
        assert_eq!(partial.version, 1);
        assert_eq!(partial.language, Language::Chinese);
        assert!(partial.sound_enabled);
        assert_eq!(partial.tier, Tier::Master);

        let sound_only: Settings = serde_json::from_str(r#"{"sound_enabled":false}"#).unwrap();
        assert_eq!(sound_only.version, SETTINGS_VERSION);
        assert_eq!(sound_only.language, Language::Chinese);
        assert!(!sound_only.sound_enabled);
        assert_eq!(sound_only.tier, Tier::Sprout);
    }

    #[test]
    fn save_and_load_roundtrip_writes_atomically_without_tmp_files() {
        let dir = TempDir::new("atomic");
        let saved = Settings {
            version: SETTINGS_VERSION,
            language: Language::English,
            sound_enabled: false,
            tier: Tier::Master,
        };
        saved.save(Some(&dir.0));

        let loaded = Settings::load(Some(&dir.0));
        assert_eq!(loaded, saved);

        let entries: Vec<String> = std::fs::read_dir(&dir.0)
            .unwrap()
            .filter_map(|e| e.ok())
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(entries, vec!["settings.json"]);
    }

    #[test]
    fn load_quarantines_corrupt_json_and_preserves_backup() {
        let dir = TempDir::new("corrupt");
        let raw = "{ not valid json";
        std::fs::write(dir.0.join("settings.json"), raw).unwrap();

        let loaded = Settings::load(Some(&dir.0));
        assert_eq!(loaded, Settings::default());
        assert!(!dir.0.join("settings.json").exists(), "corrupt file must be moved");
        assert_eq!(
            std::fs::read_to_string(dir.0.join("settings.json.corrupt")).unwrap(),
            raw,
            "corrupt contents must be preserved in .corrupt backup"
        );

        // Subsequent save writes fresh settings.json without wiping the backup.
        loaded.save(Some(&dir.0));
        assert!(dir.0.join("settings.json").exists());
        assert_eq!(
            std::fs::read_to_string(dir.0.join("settings.json.corrupt")).unwrap(),
            raw
        );
    }

    #[test]
    fn load_quarantines_future_version_schema_error_and_invalid_utf8() {
        // Future schema version.
        let dir = TempDir::new("future-ver");
        let raw = r#"{"version": 99, "sound_enabled": false, "tier": "Master"}"#;
        std::fs::write(dir.0.join("settings.json"), raw).unwrap();
        let loaded = Settings::load(Some(&dir.0));
        assert_eq!(loaded, Settings::default());
        assert!(!dir.0.join("settings.json").exists());
        assert_eq!(
            std::fs::read_to_string(dir.0.join("settings.json.corrupt")).unwrap(),
            raw
        );

        // Invalid enum value / schema error.
        let dir_schema = TempDir::new("bad-schema");
        let bad_schema = r#"{"version": 1, "tier": "Grandmaster"}"#;
        std::fs::write(dir_schema.0.join("settings.json"), bad_schema).unwrap();
        let loaded = Settings::load(Some(&dir_schema.0));
        assert_eq!(loaded, Settings::default());
        assert!(!dir_schema.0.join("settings.json").exists());
        assert_eq!(
            std::fs::read_to_string(dir_schema.0.join("settings.json.corrupt")).unwrap(),
            bad_schema
        );

        // Non-UTF-8 bytes.
        let dir_bytes = TempDir::new("bad-utf8");
        let bad_bytes = [0xff_u8, 0xfe, 0x00];
        std::fs::write(dir_bytes.0.join("settings.json"), bad_bytes).unwrap();
        let loaded = Settings::load(Some(&dir_bytes.0));
        assert_eq!(loaded, Settings::default());
        assert!(!dir_bytes.0.join("settings.json").exists());
        assert_eq!(
            std::fs::read(dir_bytes.0.join("settings.json.corrupt")).unwrap(),
            bad_bytes
        );
    }

    #[test]
    fn none_dir_load_and_save_are_noops() {
        let loaded = Settings::load(None);
        assert_eq!(loaded, Settings::default());
        loaded.save(None);
    }
}
