// Settings: persisted user preferences stored in `settings.json`.
//
// Stores cross-game user preferences (`language`, `sound_enabled`, `tier`,
// `theme`, `material`) separately from progression (`profile.json`). Mirrors
// `profile.rs` atomic write and corrupt-file quarantine semantics
// (`settings.json.corrupt`).

use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::core::{Language, Tier};

use super::profile::{
    write_atomic, MATERIAL_HONEY_CEDAR, MATERIAL_SAGE_FELT, MATERIAL_SUNLIT_BIRCH, MATERIAL_WARM_WALNUT,
};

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

/// Visual tabletop theme mode persisted in `settings.json` (v0.3 Sunlit Craft Workshop).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ThemeMode {
    /// Daytime warm linen & birch wood workshop (default).
    #[default]
    Sunlit,
    /// Opt-in evening warm walnut workshop.
    Walnut,
}

/// Craft Desktop Material skin persisted in `settings.json` (v0.4).
///
/// Starter materials (`SunlitBirch`, `WarmWalnut`) are always unlocked;
/// milestone materials (`SageFelt`, `HoneyCedar`) unlock via the Workshop Stamp
/// Album (`Profile::unlocked_materials`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum DesktopMaterial {
    /// Starter daytime warm linen & birch wood tabletop (default).
    #[default]
    SunlitBirch,
    /// Starter evening warm walnut tabletop.
    WarmWalnut,
    /// Craft reward tabletop unlocked at 6 Workshop stamps.
    SageFelt,
    /// Craft reward tabletop unlocked at 12 Workshop stamps.
    HoneyCedar,
}

impl DesktopMaterial {
    /// Return all craft desktop materials in canonical display order.
    #[allow(dead_code)] // Consumed by v0.4 Wave 2 UI material selector and tests.
    pub const fn all() -> [DesktopMaterial; 4] {
        [Self::SunlitBirch, Self::WarmWalnut, Self::SageFelt, Self::HoneyCedar]
    }

    /// Canonical snake_case material ID matching `Profile::unlocked_materials`.
    pub const fn id(self) -> &'static str {
        match self {
            Self::SunlitBirch => MATERIAL_SUNLIT_BIRCH,
            Self::WarmWalnut => MATERIAL_WARM_WALNUT,
            Self::SageFelt => MATERIAL_SAGE_FELT,
            Self::HoneyCedar => MATERIAL_HONEY_CEDAR,
        }
    }

    /// Parse a canonical material ID (as stored in `Profile::unlocked_materials`).
    pub fn from_id(id: &str) -> Option<Self> {
        match id {
            MATERIAL_SUNLIT_BIRCH => Some(Self::SunlitBirch),
            MATERIAL_WARM_WALNUT => Some(Self::WarmWalnut),
            MATERIAL_SAGE_FELT => Some(Self::SageFelt),
            MATERIAL_HONEY_CEDAR => Some(Self::HoneyCedar),
            _ => None,
        }
    }

    /// Minimum Workshop stamps required to unlock this desktop material.
    pub const fn required_stamps(self) -> usize {
        match self {
            Self::SunlitBirch | Self::WarmWalnut => 0,
            Self::SageFelt => 6,
            Self::HoneyCedar => 12,
        }
    }

    /// Base light/dark `ThemeMode` paired with this desktop material.
    pub const fn theme_mode(self) -> ThemeMode {
        match self {
            Self::WarmWalnut => ThemeMode::Walnut,
            Self::SunlitBirch | Self::SageFelt | Self::HoneyCedar => ThemeMode::Sunlit,
        }
    }

    /// Whether this desktop material uses the dark evening workshop palette.
    #[allow(dead_code)] // Consumed by v0.4 Wave 2 UI material selector and tests.
    pub const fn is_dark(self) -> bool {
        matches!(self, Self::WarmWalnut)
    }

    /// Localized display name for UI labels (pure CJK / ASCII, zero tofu glyphs).
    #[allow(dead_code)] // Consumed by v0.4 Wave 2 UI material selector and tests.
    pub const fn display_name(self, lang: &Language) -> &'static str {
        match (self, lang) {
            (Self::SunlitBirch, Language::Chinese) => "日光桦木",
            (Self::SunlitBirch, Language::English) => "Sunlit Birch",
            (Self::WarmWalnut, Language::Chinese) => "深胡桃夜色",
            (Self::WarmWalnut, Language::English) => "Warm Walnut",
            (Self::SageFelt, Language::Chinese) => "鼠尾草毛毡",
            (Self::SageFelt, Language::English) => "Sage Felt",
            (Self::HoneyCedar, Language::Chinese) => "蜂蜜雪松",
            (Self::HoneyCedar, Language::English) => "Honey Cedar",
        }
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
    #[serde(default)]
    pub theme: ThemeMode,
    #[serde(default)]
    pub material: DesktopMaterial,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            version: SETTINGS_VERSION,
            language: Language::Chinese,
            sound_enabled: true,
            tier: Tier::default(),
            theme: ThemeMode::default(),
            material: DesktopMaterial::default(),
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

        // Check whether `"material"` was explicitly present before deserialization so
        // legacy v0.3 files with `"theme": "Walnut"` and no `"material"` key reconcile
        // seamlessly to `DesktopMaterial::WarmWalnut`.
        let has_material = value.as_object().is_some_and(|obj| obj.contains_key("material"));

        match serde_json::from_value::<Self>(value) {
            Ok(mut settings) => {
                if !has_material && settings.theme == ThemeMode::Walnut {
                    settings.material = DesktopMaterial::WarmWalnut;
                }
                settings
            }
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
        assert_eq!(s.theme, ThemeMode::Sunlit);
        assert_eq!(s.material, DesktopMaterial::SunlitBirch);
    }

    #[test]
    fn desktop_material_metadata_and_id_roundtrip() {
        assert_eq!(
            DesktopMaterial::all(),
            [
                DesktopMaterial::SunlitBirch,
                DesktopMaterial::WarmWalnut,
                DesktopMaterial::SageFelt,
                DesktopMaterial::HoneyCedar,
            ]
        );
        assert_eq!(DesktopMaterial::default(), DesktopMaterial::SunlitBirch);

        let expected = [
            (
                DesktopMaterial::SunlitBirch,
                "sunlit_birch",
                0,
                ThemeMode::Sunlit,
                false,
                "日光桦木",
                "Sunlit Birch",
            ),
            (
                DesktopMaterial::WarmWalnut,
                "warm_walnut",
                0,
                ThemeMode::Walnut,
                true,
                "深胡桃夜色",
                "Warm Walnut",
            ),
            (
                DesktopMaterial::SageFelt,
                "sage_felt",
                6,
                ThemeMode::Sunlit,
                false,
                "鼠尾草毛毡",
                "Sage Felt",
            ),
            (
                DesktopMaterial::HoneyCedar,
                "honey_cedar",
                12,
                ThemeMode::Sunlit,
                false,
                "蜂蜜雪松",
                "Honey Cedar",
            ),
        ];

        for (mat, id, stamps, mode, dark, zh, en) in expected {
            assert_eq!(mat.id(), id);
            assert_eq!(DesktopMaterial::from_id(id), Some(mat));
            assert_eq!(mat.required_stamps(), stamps);
            assert_eq!(mat.theme_mode(), mode);
            assert_eq!(mat.is_dark(), dark);
            assert_eq!(mat.display_name(&Language::Chinese), zh);
            assert_eq!(mat.display_name(&Language::English), en);
        }

        assert_eq!(DesktopMaterial::from_id(""), None);
        assert_eq!(DesktopMaterial::from_id("obsidian"), None);
        assert_eq!(DesktopMaterial::from_id("SunlitBirch"), None);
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
        assert_eq!(partial.theme, ThemeMode::Sunlit);

        let sound_only: Settings = serde_json::from_str(r#"{"sound_enabled":false}"#).unwrap();
        assert_eq!(sound_only.version, SETTINGS_VERSION);
        assert_eq!(sound_only.language, Language::Chinese);
        assert!(!sound_only.sound_enabled);
        assert_eq!(sound_only.tier, Tier::Sprout);
        assert_eq!(sound_only.theme, ThemeMode::Sunlit);

        // Legacy v0.2 settings.json without `theme` migrates smoothly to ThemeMode::Sunlit.
        let legacy: Settings =
            serde_json::from_str(r#"{"version":1,"language":"English","sound_enabled":false,"tier":"Artisan"}"#)
                .unwrap();
        assert_eq!(legacy.language, Language::English);
        assert!(!legacy.sound_enabled);
        assert_eq!(legacy.tier, Tier::Artisan);
        assert_eq!(legacy.theme, ThemeMode::Sunlit);
    }

    #[test]
    fn save_and_load_roundtrip_writes_atomically_without_tmp_files() {
        let dir = TempDir::new("atomic");
        let saved = Settings {
            version: SETTINGS_VERSION,
            language: Language::English,
            sound_enabled: false,
            tier: Tier::Master,
            theme: ThemeMode::Walnut,
            material: DesktopMaterial::WarmWalnut,
        };
        saved.save(Some(&dir.0));

        let loaded = Settings::load(Some(&dir.0));
        assert_eq!(loaded, saved);
        assert_eq!(loaded.theme, ThemeMode::Walnut);
        assert_eq!(loaded.material, DesktopMaterial::WarmWalnut);

        let entries: Vec<String> = std::fs::read_dir(&dir.0)
            .unwrap()
            .filter_map(|e| e.ok())
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(entries, vec!["settings.json"]);
    }

    #[test]
    fn legacy_v03_settings_without_material_reconciles_sunlit_and_walnut() {
        // Legacy v0.3 Sunlit without `material` -> SunlitBirch, no quarantine.
        let dir_sunlit = TempDir::new("v03-sunlit");
        let raw_sunlit =
            r#"{"version":1,"language":"English","sound_enabled":false,"tier":"Artisan","theme":"Sunlit"}"#;
        std::fs::write(dir_sunlit.0.join("settings.json"), raw_sunlit).unwrap();
        let loaded_sunlit = Settings::load(Some(&dir_sunlit.0));
        assert!(!dir_sunlit.0.join("settings.json.corrupt").exists());
        assert_eq!(loaded_sunlit.theme, ThemeMode::Sunlit);
        assert_eq!(loaded_sunlit.material, DesktopMaterial::SunlitBirch);
        assert_eq!(loaded_sunlit.language, Language::English);
        assert!(!loaded_sunlit.sound_enabled);
        assert_eq!(loaded_sunlit.tier, Tier::Artisan);

        // Legacy v0.3 Walnut without `material` -> WarmWalnut, no quarantine.
        let dir_walnut = TempDir::new("v03-walnut");
        let raw_walnut = r#"{"version":1,"language":"Chinese","sound_enabled":true,"tier":"Master","theme":"Walnut"}"#;
        std::fs::write(dir_walnut.0.join("settings.json"), raw_walnut).unwrap();
        let loaded_walnut = Settings::load(Some(&dir_walnut.0));
        assert!(!dir_walnut.0.join("settings.json.corrupt").exists());
        assert_eq!(loaded_walnut.theme, ThemeMode::Walnut);
        assert_eq!(loaded_walnut.material, DesktopMaterial::WarmWalnut);
        assert_eq!(loaded_walnut.language, Language::Chinese);
        assert!(loaded_walnut.sound_enabled);
        assert_eq!(loaded_walnut.tier, Tier::Master);
    }

    #[test]
    fn desktop_material_serde_and_disk_roundtrip() {
        let dir = TempDir::new("material-rt");
        for material in DesktopMaterial::all() {
            let saved = Settings {
                theme: material.theme_mode(),
                material,
                ..Settings::default()
            };
            saved.save(Some(&dir.0));
            let loaded = Settings::load(Some(&dir.0));
            assert_eq!(loaded.material, material);
            assert_eq!(loaded.theme, material.theme_mode());
        }

        // Invalid material enum value quarantines settings.json and falls back to defaults.
        let dir_bad = TempDir::new("material-bad");
        let bad = r#"{"version":1,"theme":"Sunlit","material":"Obsidian"}"#;
        std::fs::write(dir_bad.0.join("settings.json"), bad).unwrap();
        let loaded = Settings::load(Some(&dir_bad.0));
        assert_eq!(loaded, Settings::default());
        assert!(!dir_bad.0.join("settings.json").exists());
        assert_eq!(
            std::fs::read_to_string(dir_bad.0.join("settings.json.corrupt")).unwrap(),
            bad
        );
    }

    #[test]
    fn theme_mode_serde_and_disk_roundtrip() {
        let dir = TempDir::new("theme-rt");
        for mode in [ThemeMode::Sunlit, ThemeMode::Walnut] {
            let saved = Settings {
                theme: mode,
                ..Settings::default()
            };
            saved.save(Some(&dir.0));
            let loaded = Settings::load(Some(&dir.0));
            assert_eq!(loaded.theme, mode);
        }

        // Invalid theme enum value quarantines settings.json and falls back to Sunlit.
        let dir_bad = TempDir::new("theme-bad");
        let bad = r#"{"version":1,"theme":"Midnight"}"#;
        std::fs::write(dir_bad.0.join("settings.json"), bad).unwrap();
        let loaded = Settings::load(Some(&dir_bad.0));
        assert_eq!(loaded, Settings::default());
        assert_eq!(loaded.theme, ThemeMode::Sunlit);
        assert!(!dir_bad.0.join("settings.json").exists());
        assert_eq!(
            std::fs::read_to_string(dir_bad.0.join("settings.json.corrupt")).unwrap(),
            bad
        );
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
