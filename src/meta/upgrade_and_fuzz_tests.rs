// Golden Upgrade Compatibility Fixtures & Untrusted Input Fuzzing Suite.
//
// 1. Frozen anonymous JSON snapshots representing real user data from v0.3/v0.5
//    and v1.0 releases (`profile.json`, `settings.json`, `save.json`,
//    `best_times.json`, `best_steps.json`), plus unknown-future-field tolerance
//    and corrupt/future-version quarantine verification.
// 2. Property-based (`proptest`) untrusted-input fuzzing for external user-imported
//    parsers (`sokoban::pack::parse_xsb_pack*`, `parse_json_pack*`, and
//    `tiling::blueprint_io::CustomBlueprint::from_json`), asserting clean `Err(_)`
//    responses and zero panics across arbitrary malformed/oversized inputs.
//
// All filesystem tests run strictly inside isolated temporary directories —
// zero mutations to the developer's real OS application data directory.

use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use proptest::prelude::*;

use crate::core::{HintLevel, Language, Tier};
use crate::games::sokoban::pack::{
    parse_json_pack, parse_json_pack_with_mode, parse_xsb_pack, parse_xsb_pack_with_mode, ValidationMode,
};
use crate::games::tiling::blueprint_io::{BlueprintError, CustomBlueprint};
use crate::games::tiling::{GameMode, TilingState};

use super::profile::{MATERIAL_HONEY_CEDAR, MATERIAL_SAGE_FELT, MATERIAL_SUNLIT_BIRCH, MATERIAL_WARM_WALNUT};
use super::{DesktopMaterial, MetaState, ThemeMode};

struct IsolatedDir(PathBuf);

impl IsolatedDir {
    fn new(label: &str) -> Self {
        static SEQ: AtomicU64 = AtomicU64::new(0);
        let id = SEQ.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("lwp-upgrade-fuzz-{label}-{}-{id}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("create isolated temp dir");
        Self(dir)
    }

    fn write(&self, name: &str, body: &str) {
        std::fs::write(self.0.join(name), body).expect("write fixture file");
    }

    fn path(&self) -> PathBuf {
        self.0.clone()
    }
}

impl Drop for IsolatedDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Frozen anonymous v0.3/v0.5 profile fixture (legacy coins/exp/checkin fields,
/// NO `unlocked_materials` key — must migrate cleanly without losing stamps/stars).
const GOLDEN_V03_PROFILE_JSON: &str = r#"{
  "version": 1,
  "coins": 42,
  "exp": 180,
  "level": 1,
  "stars": {
    "ladder_Level1": 3,
    "memory_Beginner": 3,
    "sokoban_intro_1": 2
  },
  "cleared": [
    "ladder_Level1",
    "memory_Beginner",
    "sokoban_intro_1"
  ],
  "first_clear": [
    "ladder_Level1",
    "memory_Beginner",
    "sokoban_intro_1"
  ],
  "last_checkin": "2026-03-14",
  "checkin_streak": 4,
  "achievements": ["first_stamp"]
}"#;

/// Frozen anonymous v1.0 profile fixture with 12 stamps, all 4 craft materials,
/// and unknown forward-compat fields that future releases might append.
const GOLDEN_V10_PROFILE_JSON: &str = r#"{
  "version": 1,
  "coins": 99,
  "exp": 360,
  "level": 3,
  "stars": {
    "ladder_Level1": 3,
    "ladder_Level2": 3,
    "memory_Beginner": 3,
    "sokoban_intro_1": 3,
    "sudoku_4x4_1": 3,
    "sudoku_6x6_1": 2
  },
  "cleared": [
    "ladder_Level1", "ladder_Level2", "ladder_Level3", "ladder_Level4",
    "memory_Beginner", "memory_Easy",
    "sokoban_intro_1", "sokoban_intro_2", "sokoban_intro_3",
    "sudoku_4x4_1", "sudoku_6x6_1", "sudoku_9x9_1"
  ],
  "first_clear": [
    "ladder_Level1", "memory_Beginner", "sokoban_intro_1", "sudoku_4x4_1"
  ],
  "last_checkin": null,
  "checkin_streak": 0,
  "achievements": [],
  "unlocked_materials": [
    "sunlit_birch",
    "warm_walnut",
    "sage_felt",
    "honey_cedar"
  ],
  "future_extra_badge": "carved_oak_v2",
  "future_nested": { "telemetry": false }
}"#;

/// Frozen v0.3 settings fixture (only `theme: "Walnut"`, no `material` key).
const GOLDEN_V03_SETTINGS_JSON: &str = r#"{
  "version": 1,
  "language": "Chinese",
  "sound_enabled": false,
  "tier": "Artisan",
  "theme": "Walnut"
}"#;

/// Frozen v1.0 settings fixture with unlocked craft material & unknown forward key.
const GOLDEN_V10_SETTINGS_JSON: &str = r#"{
  "version": 1,
  "language": "English",
  "sound_enabled": true,
  "tier": "Master",
  "theme": "Sunlit",
  "material": "HoneyCedar",
  "future_ui_scale": 1.25
}"#;

const GOLDEN_BEST_TIMES_JSON: &str = r#"{
  "ladder_Level1": 34.25,
  "sudoku_4x4_1": 18.5
}"#;

const GOLDEN_BEST_STEPS_JSON: &str = r#"{
  "sokoban_intro_1": 6,
  "sokoban_beginner_1": 19
}"#;

/// Frozen legacy v0 Tiling `save.json` (no `schema_version`, no `blocked_cells`, no `max_hint_used`).
const GOLDEN_V0_SAVE_JSON: &str = r#"{
  "mode": { "Ladder": "Level1" },
  "board_active_cols": 4,
  "placed": [
    { "block_id": 0, "block_type": "C", "rotation": 0, "flipped": false, "origin_row": 0, "origin_col": 0 }
  ],
  "tray": [
    { "block_id": 1, "block_type": "C", "rotation": 0, "flipped": false },
    { "block_id": 2, "block_type": "D", "rotation": 1, "flipped": false },
    { "block_id": 3, "block_type": "D", "rotation": 0, "flipped": true },
    { "block_id": 4, "block_type": "D", "rotation": 0, "flipped": false },
    { "block_id": 5, "block_type": "D", "rotation": 0, "flipped": false },
    { "block_id": 6, "block_type": "B", "rotation": 0, "flipped": false }
  ],
  "elapsed_secs": 17.5,
  "language": "Chinese"
}"#;

/// Frozen v1 Tiling `save.json` with obstacle pegs and recorded hint level.
const GOLDEN_V1_SAVE_JSON: &str = r#"{
  "schema_version": 1,
  "mode": { "Ladder": "Level2" },
  "board_active_cols": 6,
  "blocked_cells": [[2, 2], [3, 3]],
  "placed": [
    { "block_id": 0, "block_type": "B", "rotation": 0, "flipped": false, "origin_row": 0, "origin_col": 0 }
  ],
  "tray": [
    { "block_id": 1, "block_type": "C", "rotation": 0, "flipped": false },
    { "block_id": 2, "block_type": "E", "rotation": 0, "flipped": false },
    { "block_id": 3, "block_type": "E", "rotation": 0, "flipped": false },
    { "block_id": 4, "block_type": "F", "rotation": 0, "flipped": false },
    { "block_id": 5, "block_type": "G", "rotation": 0, "flipped": false },
    { "block_id": 6, "block_type": "J", "rotation": 0, "flipped": false },
    { "block_id": 7, "block_type": "J", "rotation": 0, "flipped": false }
  ],
  "elapsed_secs": 63.25,
  "language": "English",
  "creative_pattern": null,
  "max_hint_used": "L2"
}"#;

#[test]
fn golden_v03_legacy_profile_and_settings_migrate_with_zero_data_loss() {
    let dir = IsolatedDir::new("v03");
    dir.write("profile.json", GOLDEN_V03_PROFILE_JSON);
    dir.write("settings.json", GOLDEN_V03_SETTINGS_JSON);

    let meta = MetaState::with_data_dir_and_cjk(Some(dir.path()), true);

    // Zero quarantine on valid legacy fixtures.
    assert!(!dir.path().join("profile.json.corrupt").exists());
    assert!(!dir.path().join("settings.json.corrupt").exists());

    // Stamps, stars, and legacy fields preserved verbatim.
    assert_eq!(meta.profile.total_stamps(), 3);
    assert_eq!(meta.profile.stars.get("ladder_Level1"), Some(&3));
    assert_eq!(meta.profile.stars.get("sokoban_intro_1"), Some(&2));
    assert!(meta.profile.cleared.contains("memory_Beginner"));

    // Starter materials populated via serde default when absent in legacy JSON.
    assert!(meta
        .profile
        .unlocked_materials
        .iter()
        .any(|m| m == MATERIAL_SUNLIT_BIRCH));
    assert!(meta
        .profile
        .unlocked_materials
        .iter()
        .any(|m| m == MATERIAL_WARM_WALNUT));

    // Legacy v0.3 `theme: "Walnut"` without `material` reconciles seamlessly to WarmWalnut.
    assert_eq!(meta.language, Language::Chinese);
    assert!(!meta.sound_enabled);
    assert_eq!(meta.tier, Tier::Artisan);
    assert_eq!(meta.theme, ThemeMode::Walnut);
    assert_eq!(meta.material, DesktopMaterial::WarmWalnut);
}

#[test]
fn golden_v10_full_bundle_with_unknown_fields_and_locked_material_guard() {
    let dir = IsolatedDir::new("v10");
    dir.write("profile.json", GOLDEN_V10_PROFILE_JSON);
    dir.write("settings.json", GOLDEN_V10_SETTINGS_JSON);
    dir.write("best_times.json", GOLDEN_BEST_TIMES_JSON);
    dir.write("best_steps.json", GOLDEN_BEST_STEPS_JSON);

    let meta = MetaState::with_data_dir_and_cjk(Some(dir.path()), true);
    assert!(!dir.path().join("profile.json.corrupt").exists());
    assert!(!dir.path().join("settings.json.corrupt").exists());

    assert_eq!(meta.profile.total_stamps(), 12);
    assert_eq!(meta.profile.stars.get("sudoku_4x4_1"), Some(&3));
    assert!(meta.profile.unlocked_materials.iter().any(|m| m == MATERIAL_SAGE_FELT));
    assert!(meta
        .profile
        .unlocked_materials
        .iter()
        .any(|m| m == MATERIAL_HONEY_CEDAR));
    assert_eq!(meta.language, Language::English);
    assert!(meta.sound_enabled);
    assert_eq!(meta.tier, Tier::Master);
    assert_eq!(meta.material, DesktopMaterial::HoneyCedar);
    assert_eq!(meta.theme, ThemeMode::Sunlit);
    assert_eq!(meta.best_time("ladder_Level1"), Some(34.25));
    assert_eq!(meta.best_steps.get("sokoban_intro_1"), Some(&6));

    // Locked-material guard: if a settings file requests HoneyCedar on a fresh profile
    // that has not unlocked it yet, MetaState falls back cleanly to starter material.
    let locked_dir = IsolatedDir::new("v10-locked");
    locked_dir.write("profile.json", GOLDEN_V03_PROFILE_JSON);
    locked_dir.write("settings.json", GOLDEN_V10_SETTINGS_JSON);
    let locked_meta = MetaState::with_data_dir_and_cjk(Some(locked_dir.path()), true);
    assert_eq!(locked_meta.material, DesktopMaterial::SunlitBirch);
    assert_eq!(locked_meta.theme, ThemeMode::Sunlit);
}

#[test]
fn golden_v0_and_v1_tiling_saves_migrate_and_restore_cleanly() {
    // v0 legacy save (no schema_version, no blocked_cells)
    let dir0 = IsolatedDir::new("save-v0");
    dir0.write("save.json", GOLDEN_V0_SAVE_JSON);
    let mut meta0 = MetaState::with_data_dir_and_cjk(Some(dir0.path()), true);
    let mut state0 = TilingState::new();
    assert!(state0.load_game(&mut meta0), "v0 save.json must migrate and load");
    assert_eq!(state0.board.active_cols, 4);
    assert_eq!(state0.board.placed_blocks.len(), 1);
    assert_eq!(state0.tray_blocks.len(), 6);
    assert!((state0.elapsed_secs - 17.5).abs() < 1e-6);
    assert_eq!(meta0.language, Language::Chinese);

    // v1 save with obstacle pegs and hint tracking
    let dir1 = IsolatedDir::new("save-v1");
    dir1.write("save.json", GOLDEN_V1_SAVE_JSON);
    let mut meta1 = MetaState::with_data_dir_and_cjk(Some(dir1.path()), true);
    let mut state1 = TilingState::new();
    assert!(state1.load_game(&mut meta1), "v1 save.json must load cleanly");
    assert_eq!(state1.board.active_cols, 6);
    assert!(state1.board.is_blocked(2, 2));
    assert!(state1.board.is_blocked(3, 3));
    assert_eq!(state1.board.placed_blocks.len(), 1);
    assert_eq!(state1.tray_blocks.len(), 7);
    assert_eq!(state1.max_hint_used, Some(HintLevel::L2));
    assert!((state1.elapsed_secs - 63.25).abs() < 1e-6);
    assert!(matches!(state1.mode, GameMode::Ladder(_)));
}

#[test]
fn corrupt_and_future_version_files_quarantine_safely_without_panic() {
    let corrupt_dir = IsolatedDir::new("corrupt");
    corrupt_dir.write("profile.json", "{ broken json");
    corrupt_dir.write("settings.json", "[not an object]");
    corrupt_dir.write("save.json", "<<<not json>>>");
    corrupt_dir.write("best_times.json", "{ bad");
    corrupt_dir.write("best_steps.json", "oops");

    let mut meta = MetaState::with_data_dir_and_cjk(Some(corrupt_dir.path()), true);
    assert!(corrupt_dir.path().join("profile.json.corrupt").exists());
    assert!(corrupt_dir.path().join("settings.json.corrupt").exists());
    assert_eq!(meta.profile.total_stamps(), 0);
    assert_eq!(meta.material, DesktopMaterial::SunlitBirch);
    assert!(meta.best_times.is_empty());
    assert!(meta.best_steps.is_empty());

    let mut tiling = TilingState::new();
    assert!(!tiling.load_game(&mut meta));
    assert!(tiling.status_message.is_some());
    let has_broken_save = std::fs::read_dir(corrupt_dir.path())
        .unwrap()
        .filter_map(|e| e.ok())
        .any(|e| e.file_name().to_string_lossy().starts_with("save.json.broken-"));
    assert!(has_broken_save, "corrupt save.json must be quarantined");

    // Future schema versions must also quarantine rather than silently overwrite.
    let future_dir = IsolatedDir::new("future");
    future_dir.write("profile.json", r#"{"version": 999}"#);
    future_dir.write("settings.json", r#"{"version": 999}"#);
    future_dir.write("save.json", r#"{"schema_version": 999}"#);

    let mut f_meta = MetaState::with_data_dir_and_cjk(Some(future_dir.path()), true);
    assert!(future_dir.path().join("profile.json.corrupt").exists());
    assert!(future_dir.path().join("settings.json.corrupt").exists());
    let mut f_tiling = TilingState::new();
    assert!(!f_tiling.load_game(&mut f_meta));
    assert!(f_tiling.status_message.is_some());
}

#[test]
fn untrusted_adversarial_blueprint_and_pack_payloads_return_clean_errors() {
    // Adversarial CustomBlueprint JSON payloads
    let bad_blueprints = [
        ("", "empty"),
        ("null", "null"),
        (r#"{"schema_version":99,"name":"X","cells":[[0,0]]}"#, "future_version"),
        (r#"{"schema_version":1,"name":"   ","cells":[[0,0]]}"#, "blank_name"),
        (
            r#"{"schema_version":1,"name":"bad\u0007bell","cells":[[0,0]]}"#,
            "ctrl_char",
        ),
        (r#"{"schema_version":1,"name":"X","cells":[]}"#, "empty_cells"),
        (r#"{"schema_version":1,"name":"X","cells":[[6,0]]}"#, "row_oob"),
        (r#"{"schema_version":1,"name":"X","cells":[[0,11]]}"#, "col_oob"),
        (r#"{"schema_version":1,"name":"X","cells":[[-1,0]]}"#, "negative_coord"),
        (
            r#"{"schema_version":1,"name":"X","cells":[[999999999,999999999]]}"#,
            "huge_coord",
        ),
    ];
    for (raw, label) in bad_blueprints {
        let res = CustomBlueprint::from_json(raw);
        assert!(res.is_err(), "blueprint case '{label}' must return Err");
        if label == "future_version" {
            assert!(matches!(res, Err(BlueprintError::UnsupportedVersion { .. })));
        }
    }

    // Adversarial Sokoban JSON & XSB payloads
    let bad_json_packs = [
        "",
        "{}",
        r#"{"pack_name":"","levels":[]}"#,
        r#"{"pack_name":"Empty","levels":[]}"#,
        r######"{"pack_name":"Dup","levels":[{"key":"a","xsb":"#####\n#.$@#\n#####"},{"key":"a","xsb":"#####\n#.$@#\n#####"}]}"######,
        r######"{"pack_name":"BadDiff","levels":[{"difficulty":"impossible_tier","xsb":"#####\n#.$@#\n#####"}]}"######,
        r######"{"pack_name":"NoPlayer","levels":[{"xsb":"#####\n#.$ #\n#####"}]}"######,
    ];
    for raw in bad_json_packs {
        assert!(parse_json_pack(raw).is_err(), "bad JSON pack must return Err: {raw}");
    }

    assert!(parse_xsb_pack("", "Empty").is_err());
    assert!(parse_xsb_pack("; comment only\n// another comment\n", "Comments").is_err());
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(128))]

    #[test]
    fn fuzz_sokoban_xsb_pack_parser_never_panics(
        raw in "[# .$@*+\\n;:/A-Za-z0-9_-]{0,384}",
        pack_name in ".{0,48}"
    ) {
        let _ = parse_xsb_pack(&raw, &pack_name);
        let _ = parse_xsb_pack_with_mode(&raw, &pack_name, ValidationMode::SkipInvalid);
    }

    #[test]
    fn fuzz_sokoban_json_pack_parser_never_panics(raw in ".{0,384}") {
        let _ = parse_json_pack(&raw);
        let _ = parse_json_pack_with_mode(&raw, ValidationMode::SkipInvalid);
    }

    #[test]
    fn fuzz_tiling_blueprint_json_parser_never_panics(raw in ".{0,384}") {
        let _ = CustomBlueprint::from_json(&raw);
    }

    #[test]
    fn fuzz_tiling_blueprint_structured_fields_never_panic(
        version in 0u32..5,
        name in ".{0,72}",
        note in ".{0,180}",
        cells in prop::collection::vec((0usize..16, 0usize..20), 0..40)
    ) {
        let payload = serde_json::json!({
            "schema_version": version,
            "name": name,
            "author_note": note,
            "cells": cells,
        })
        .to_string();
        let res = CustomBlueprint::from_json(&payload);
        if let Ok(bp) = res {
            // Any accepted blueprint MUST satisfy strict domain bounds.
            assert!(bp.schema_version <= 1);
            assert!(!bp.cells.is_empty());
            assert!(bp.cells.iter().all(|&(r, c)| r < 6 && c < 11));
        }
    }
}
