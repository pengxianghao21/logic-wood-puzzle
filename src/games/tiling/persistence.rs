// Persistence: save/load game state.
//
// save_game/load_game need both TilingState (board, tray, mode) and
// MetaState (language). best_times persistence moved to MetaState.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use super::block::{Block, BlockType};
use super::board::{Board, BoardPos};
use super::creative::CreativePattern;
use super::i18n::{I18n, I18nKey};
use super::state::{GameMode, GamePhase, TilingState};
use crate::core::{HintLevel, Language};
use crate::meta::MetaState;

/// Counter for unique temporary filenames during atomic writes.
static TMP_FILE_SEQ: AtomicU64 = AtomicU64::new(0);

/// Local serde mirror of `crate::core::HintLevel` for backward-compatible
/// save serialization without modifying `src/core/`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
enum SavedHintLevel {
    L1,
    L2,
    L3,
    L4,
}

impl From<HintLevel> for SavedHintLevel {
    fn from(level: HintLevel) -> Self {
        match level {
            HintLevel::L1 => SavedHintLevel::L1,
            HintLevel::L2 => SavedHintLevel::L2,
            HintLevel::L3 => SavedHintLevel::L3,
            HintLevel::L4 => SavedHintLevel::L4,
        }
    }
}

impl From<SavedHintLevel> for HintLevel {
    fn from(level: SavedHintLevel) -> Self {
        match level {
            SavedHintLevel::L1 => HintLevel::L1,
            SavedHintLevel::L2 => HintLevel::L2,
            SavedHintLevel::L3 => HintLevel::L3,
            SavedHintLevel::L4 => HintLevel::L4,
        }
    }
}

/// Current SaveData schema version.
///
/// Bump this constant and provide a migration step for any breaking change to:
/// - `Block` / `BlockType` shape or enum variants
/// - `GameMode` enum variants
/// - level dimensions (rows / cols)
/// - `SavedPlacement` / `SavedTrayBlock` fields
pub(super) const CURRENT_SCHEMA_VERSION: u32 = 1;

/// Persisted save data.
#[derive(Debug, Serialize, Deserialize)]
struct SaveData {
    /// Schema version; missing on old saves is treated as v0.
    #[serde(default)]
    schema_version: u32,
    mode: GameMode,
    board_active_cols: usize,
    #[serde(default)]
    blocked_cells: Vec<(usize, usize)>,
    placed: Vec<SavedPlacement>,
    tray: Vec<SavedTrayBlock>,
    elapsed_secs: f64,
    language: Language,
    #[serde(default)]
    creative_pattern: Option<CreativePattern>,
    #[serde(default)]
    max_hint_used: Option<SavedHintLevel>,
}

#[derive(Debug, Serialize, Deserialize)]
struct SavedPlacement {
    block_id: usize,
    block_type: BlockType,
    rotation: u8,
    flipped: bool,
    origin_row: usize,
    origin_col: usize,
}

#[derive(Debug, Serialize, Deserialize)]
struct SavedTrayBlock {
    block_id: usize,
    block_type: BlockType,
    rotation: u8,
    flipped: bool,
}

/// Load failure modes.
///
/// IO errors (including "file not found") short-circuit to `false` in
/// `load_game` before reaching here, so this only covers "file read but
/// content is bad" cases.
#[derive(Debug)]
enum LoadError {
    /// JSON parse failure (corrupt or malformed).
    Corrupt(String),
    /// Save version is higher than this program supports.
    UnsupportedVersion { found: u32, supported: u32 },
}

/// Current unix timestamp (seconds); injectable in tests.
fn unix_ts() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Rename the save file to `<path>.broken-<ts>` to preserve the scene and
/// prevent the next launch from reading the bad data again.
///
/// Failure is not an error (read-only disk, file already deleted, etc.) but
/// is logged to stderr.
fn quarantine(path: &Path) -> Option<PathBuf> {
    let backup = path.with_extension(format!("json.broken-{}", unix_ts()));
    match std::fs::rename(path, &backup) {
        Ok(()) => Some(backup),
        Err(e) => {
            eprintln!("save quarantine failed for {}: {}", path.display(), e);
            None
        }
    }
}

/// Atomically writes `content` to `path` via a temporary file in the same
/// directory followed by `std::fs::rename`.
fn write_atomic(path: &Path, content: &str) -> std::io::Result<()> {
    let seq = TMP_FILE_SEQ.fetch_add(1, Ordering::Relaxed);
    let tmp = path.with_extension(format!("json.tmp-{}-{}", std::process::id(), seq));
    std::fs::write(&tmp, content)?;
    if let Err(e) = std::fs::rename(&tmp, path) {
        let _ = std::fs::remove_file(&tmp);
        return Err(e);
    }
    Ok(())
}

/// Parse raw JSON into SaveData and migrate it to the current schema version.
///
/// Factored out so unit tests don't touch the filesystem.
fn parse_and_migrate(raw: &str) -> Result<SaveData, LoadError> {
    // Probe the version first via Value; old saves lack schema_version -> v0.
    let value: serde_json::Value = serde_json::from_str(raw).map_err(|e| LoadError::Corrupt(e.to_string()))?;
    let version = value
        .get("schema_version")
        .and_then(|v| v.as_u64())
        .map(|n| n as u32)
        .unwrap_or(0);

    if version > CURRENT_SCHEMA_VERSION {
        return Err(LoadError::UnsupportedVersion {
            found: version,
            supported: CURRENT_SCHEMA_VERSION,
        });
    }

    // Deserialize the body. Any missing/type-mismatched field counts as corrupt.
    let mut data: SaveData = serde_json::from_value(value).map_err(|e| LoadError::Corrupt(e.to_string()))?;

    if !(1..=12).contains(&data.board_active_cols) {
        return Err(LoadError::Corrupt(format!(
            "board_active_cols {} out of valid range 1..=12",
            data.board_active_cols
        )));
    }
    if !data.elapsed_secs.is_finite() || data.elapsed_secs < 0.0 {
        return Err(LoadError::Corrupt(format!(
            "elapsed_secs {} must be finite and non-negative",
            data.elapsed_secs
        )));
    }
    for &(r, c) in &data.blocked_cells {
        if r >= 6 || c >= data.board_active_cols {
            return Err(LoadError::Corrupt(format!(
                "blocked cell ({r}, {c}) out of 6x{} bounds",
                data.board_active_cols
            )));
        }
    }

    // Migrate (currently v0 -> v1 is "accept as-is", just stamp the new version).
    data = migrate(data, version, CURRENT_SCHEMA_VERSION)?;
    Ok(data)
}

/// Migrate SaveData from version `from` to version `to`.
///
/// Future-proof scaffold: each schema change adds a `vX -> v(X+1)` match arm.
fn migrate(mut data: SaveData, from: u32, to: u32) -> Result<SaveData, LoadError> {
    if from == to {
        data.schema_version = to;
        return Ok(data);
    }
    // Only v0 -> v1 today; v0 means "field layout matches v1 but lacks the
    // schema_version field", so accept as-is.
    if from == 0 && to == 1 {
        data.schema_version = 1;
        return Ok(data);
    }
    // Should not reach here -- UnsupportedVersion is caught by the caller --
    // but keep a fallback for future-proofing.
    Err(LoadError::UnsupportedVersion {
        found: from,
        supported: to,
    })
}

impl TilingState {
    /// Save game state atomically to `<meta.data_dir>/save.json`.
    /// No-op when `meta.data_dir` is `None` (in-memory/tests).
    pub fn save_game(&self, meta: &MetaState) {
        let Some(dir) = meta.data_dir.as_deref() else {
            return;
        };
        let _ = std::fs::create_dir_all(dir);
        let save = SaveData {
            schema_version: CURRENT_SCHEMA_VERSION,
            mode: self.mode,
            board_active_cols: self.board.active_cols,
            blocked_cells: self.board.blocked_cells(),
            placed: self
                .board
                .placed_blocks
                .iter()
                .map(|pb| SavedPlacement {
                    block_id: pb.block_id,
                    block_type: pb.block.block_type,
                    rotation: pb.block.rotation,
                    flipped: pb.block.flipped,
                    origin_row: pb.origin.row,
                    origin_col: pb.origin.col,
                })
                .collect(),
            tray: self
                .tray_blocks
                .iter()
                .map(|(id, b)| SavedTrayBlock {
                    block_id: *id,
                    block_type: b.block_type,
                    rotation: b.rotation,
                    flipped: b.flipped,
                })
                .collect(),
            elapsed_secs: self.elapsed_secs,
            language: meta.language,
            creative_pattern: self.creative_pattern.clone(),
            max_hint_used: self.max_hint_used.map(SavedHintLevel::from),
        };
        let path = dir.join("save.json");
        if let Ok(json) = serde_json::to_string_pretty(&save) {
            let _ = write_atomic(&path, &json);
        }
    }

    /// Load game state from `<meta.data_dir>/save.json`.
    ///
    /// Failure modes:
    /// - `meta.data_dir` is `None` or file missing -> return false, no side effect.
    /// - JSON corrupt or invalid field bounds -> rename to `save.json.broken-<ts>`,
    ///   set a one-shot `status_message`, return false.
    /// - Version too new -> same as corrupt, but with a distinct message.
    /// - Old version (missing `schema_version`) -> migrate and load successfully.
    pub fn load_game(&mut self, meta: &mut MetaState) -> bool {
        let Some(dir) = meta.data_dir.as_deref() else {
            return false;
        };
        let path = dir.join("save.json");

        let raw = match std::fs::read_to_string(&path) {
            Ok(s) => s,
            // File missing or unreadable: stay quiet, matching historical behavior.
            Err(_) => return false,
        };

        let save = match parse_and_migrate(&raw) {
            Ok(s) => s,
            Err(LoadError::Corrupt(reason)) => {
                let backup = quarantine(&path);
                eprintln!(
                    "save corrupted, backed up to {:?}: {}",
                    backup.as_ref().map(|p| p.display().to_string()),
                    reason
                );
                self.status_message = Some(I18n::t(&meta.language, I18nKey::SaveCorrupted).to_string());
                return false;
            }
            Err(LoadError::UnsupportedVersion { found, supported }) => {
                let backup = quarantine(&path);
                eprintln!(
                    "save version {} unsupported (max {}), backed up to {:?}",
                    found,
                    supported,
                    backup.as_ref().map(|p| p.display().to_string())
                );
                self.status_message = Some(I18n::t(&meta.language, I18nKey::SaveVersionUnsupported).to_string());
                return false;
            }
        };

        self.archive_session_play_time();
        self.mode = save.mode;
        self.phase = GamePhase::Playing;
        self.board = Board::with_obstacles(save.board_active_cols, &save.blocked_cells);
        meta.language = if !meta.cjk_available && save.language == Language::Chinese {
            Language::English
        } else {
            save.language
        };

        let now = Instant::now();
        self.elapsed_secs = save.elapsed_secs;
        self.break_baseline_secs = save.elapsed_secs;
        match Duration::try_from_secs_f64(save.elapsed_secs)
            .ok()
            .and_then(|d| now.checked_sub(d))
        {
            Some(adjusted) => {
                self.start_time = Some(adjusted);
                self.timer_offset_secs = 0.0;
            }
            None => {
                // Elapsed time exceeds OS monotonic uptime: saturate start_time to
                // `now` and preserve the saved duration via `timer_offset_secs`.
                self.start_time = Some(now);
                self.timer_offset_secs = save.elapsed_secs;
            }
        }

        for sp in &save.placed {
            let mut block = Block::new(sp.block_type);
            block.rotation = sp.rotation;
            block.flipped = sp.flipped;
            block.apply_transform();
            let origin = BoardPos {
                row: sp.origin_row,
                col: sp.origin_col,
            };
            self.board.try_place(sp.block_id, &block, origin);
        }

        self.tray_blocks = save
            .tray
            .iter()
            .map(|st| {
                let mut block = Block::new(st.block_type);
                block.rotation = st.rotation;
                block.flipped = st.flipped;
                block.apply_transform();
                (st.block_id, block)
            })
            .collect();

        self.creative_pattern = save.creative_pattern;
        self.max_hint_used = save.max_hint_used.map(HintLevel::from);
        self.undo_stack.clear();
        self.redo_stack.clear();
        self.dragging = None;
        self.hint_highlight = None;
        self.hint_level = 0;
        self.solution_anim = None;
        self.place_anim = None;
        self.win_anim = None;
        self.status_message = None;
        self.last_input_time = Some(now);
        self.deadlock_nudge_shown = false;
        self.show_deadlock_nudge = false;

        let _ = std::fs::remove_file(&path);

        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Build a valid v1 SaveData JSON string.
    fn sample_v1_json() -> String {
        serde_json::json!({
            "schema_version": 1,
            "mode": "FreePlay",
            "board_active_cols": 11,
            "placed": [],
            "tray": [],
            "elapsed_secs": 0.0,
            "language": "Chinese",
        })
        .to_string()
    }

    /// Build a v0-style JSON string (missing the schema_version field).
    fn sample_v0_json() -> String {
        serde_json::json!({
            "mode": "FreePlay",
            "board_active_cols": 11,
            "placed": [],
            "tray": [],
            "elapsed_secs": 12.5,
            "language": "English",
        })
        .to_string()
    }

    #[test]
    fn parse_corrupt_json_is_rejected() {
        let raw = "this is not json {{{";
        let err = parse_and_migrate(raw).expect_err("garbage should not parse");
        assert!(matches!(err, LoadError::Corrupt(_)), "got {err:?}");
    }

    #[test]
    fn parse_partial_json_is_rejected() {
        // Wrong field type: board_active_cols should be usize.
        let raw = serde_json::json!({
            "schema_version": 1,
            "mode": "FreePlay",
            "board_active_cols": "eleven",
            "placed": [],
            "tray": [],
            "elapsed_secs": 0.0,
            "language": "Chinese",
        })
        .to_string();
        let err = parse_and_migrate(&raw).expect_err("type-mismatched JSON should not parse");
        assert!(matches!(err, LoadError::Corrupt(_)), "got {err:?}");
    }

    #[test]
    fn parse_missing_schema_version_migrates_to_current() {
        let raw = sample_v0_json();
        let data = parse_and_migrate(&raw).expect("v0 should auto-migrate");
        assert_eq!(data.schema_version, CURRENT_SCHEMA_VERSION);
        assert_eq!(data.board_active_cols, 11);
        assert!((data.elapsed_secs - 12.5).abs() < f64::EPSILON);
    }

    #[test]
    fn parse_current_schema_version_round_trips() {
        let raw = sample_v1_json();
        let data = parse_and_migrate(&raw).expect("v1 should parse");
        assert_eq!(data.schema_version, CURRENT_SCHEMA_VERSION);
    }

    #[test]
    fn parse_future_schema_version_is_rejected() {
        let raw = serde_json::json!({
            "schema_version": CURRENT_SCHEMA_VERSION + 7,
            "mode": "FreePlay",
            "board_active_cols": 11,
            "placed": [],
            "tray": [],
            "elapsed_secs": 0.0,
            "language": "Chinese",
        })
        .to_string();
        let err = parse_and_migrate(&raw).expect_err("future version should be rejected");
        match err {
            LoadError::UnsupportedVersion { found, supported } => {
                assert_eq!(found, CURRENT_SCHEMA_VERSION + 7);
                assert_eq!(supported, CURRENT_SCHEMA_VERSION);
            }
            other => panic!("expected UnsupportedVersion, got {other:?}"),
        }
    }

    #[test]
    fn current_save_round_trips_through_serde() {
        // Guard against "renamed a field but forgot to update the test" regressions.
        let original = SaveData {
            schema_version: CURRENT_SCHEMA_VERSION,
            mode: GameMode::FreePlay,
            board_active_cols: 11,
            blocked_cells: vec![(0, 0), (5, 10)],
            placed: vec![],
            tray: vec![],
            elapsed_secs: 3.5,
            language: Language::Chinese,
            creative_pattern: Some(CreativePattern::Rocket),
            max_hint_used: Some(SavedHintLevel::L2),
        };
        let json = serde_json::to_string(&original).unwrap();
        let parsed = parse_and_migrate(&json).expect("round-trip should succeed");
        assert_eq!(parsed.schema_version, CURRENT_SCHEMA_VERSION);
        assert_eq!(parsed.board_active_cols, 11);
        assert_eq!(parsed.blocked_cells, vec![(0, 0), (5, 10)]);
        assert!((parsed.elapsed_secs - 3.5).abs() < f64::EPSILON);
        assert_eq!(parsed.creative_pattern, Some(CreativePattern::Rocket));
        assert_eq!(parsed.max_hint_used, Some(SavedHintLevel::L2));
    }

    struct TestDir(PathBuf);

    static TEST_DIR_SEQ: AtomicU64 = AtomicU64::new(0);

    impl TestDir {
        fn new() -> Self {
            let n = TEST_DIR_SEQ.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir().join(format!("lwp-tiling-save-{}-{}", std::process::id(), n));
            let _ = std::fs::remove_dir_all(&path);
            std::fs::create_dir_all(&path).expect("create test dir");
            TestDir(path)
        }

        fn path(&self) -> PathBuf {
            self.0.clone()
        }
    }

    impl Drop for TestDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn parse_rejects_negative_elapsed_and_out_of_range_active_cols() {
        let neg_elapsed = serde_json::json!({
            "schema_version": 1,
            "mode": "FullBoard",
            "board_active_cols": 11,
            "placed": [],
            "tray": [],
            "elapsed_secs": -5.0,
            "language": "English",
        })
        .to_string();
        assert!(matches!(parse_and_migrate(&neg_elapsed), Err(LoadError::Corrupt(_))));

        for bad_cols in [0usize, 13usize, 999usize] {
            let raw = serde_json::json!({
                "schema_version": 1,
                "mode": "FullBoard",
                "board_active_cols": bad_cols,
                "placed": [],
                "tray": [],
                "elapsed_secs": 1.0,
                "language": "English",
            })
            .to_string();
            assert!(
                matches!(parse_and_migrate(&raw), Err(LoadError::Corrupt(_))),
                "board_active_cols={bad_cols} must be rejected"
            );
        }
    }

    #[test]
    fn filesystem_save_and_load_round_trip_preserves_creative_hints_and_input_time() {
        let dir = TestDir::new();
        let mut meta = MetaState::with_data_dir(Some(dir.path()));
        meta.cjk_available = true;
        meta.language = Language::Chinese;

        let mut state = TilingState::new();
        state.start_creative(CreativePattern::Flower);
        let (id, block) = state.tray_blocks.remove(0);
        assert!(state.board.try_place(id, &block, BoardPos { row: 0, col: 0 }));
        state.elapsed_secs = 42.5;
        state.record_hint_used(HintLevel::L3);

        state.save_game(&meta);
        assert!(dir.path().join("save.json").exists(), "save.json must be written");

        // Atomic write must leave no temporary files behind.
        let tmp_leftovers = std::fs::read_dir(dir.path())
            .unwrap()
            .filter_map(|e| e.ok())
            .filter(|e| e.file_name().to_string_lossy().contains(".tmp-"))
            .count();
        assert_eq!(tmp_leftovers, 0, "atomic write must clean up temp files");

        let mut loaded = TilingState::new();
        assert!(loaded.load_game(&mut meta), "load_game should succeed");
        assert!(!dir.path().join("save.json").exists(), "save.json removed after load");
        assert_eq!(loaded.mode, GameMode::FreePlay);
        assert_eq!(loaded.creative_pattern, Some(CreativePattern::Flower));
        assert_eq!(loaded.max_hint_used, Some(HintLevel::L3));
        assert_eq!(loaded.board.placed_blocks.len(), 1);
        assert_eq!(loaded.tray_blocks.len(), 18);
        assert!((loaded.elapsed_secs - 42.5).abs() < 1e-6);
        assert!(loaded.last_input_time.is_some(), "last_input_time must be restored");
        assert_eq!(meta.language, Language::Chinese);
    }

    #[test]
    fn load_game_respects_cjk_unavailable_and_in_memory_data_dir() {
        // data_dir = None must be a complete no-op.
        let mut mem_meta = MetaState::with_data_dir(None);
        let mut state = TilingState::new();
        state.start_game(GameMode::FullBoard);
        state.save_game(&mem_meta);
        assert!(!state.load_game(&mut mem_meta));

        // Chinese save loaded when !cjk_available must stay English.
        let dir = TestDir::new();
        let mut save_meta = MetaState::with_data_dir(Some(dir.path()));
        save_meta.cjk_available = true;
        save_meta.language = Language::Chinese;
        state.save_game(&save_meta);

        let mut load_meta = MetaState::with_data_dir(Some(dir.path()));
        load_meta.cjk_available = false;
        load_meta.language = Language::English;
        let mut loaded = TilingState::new();
        assert!(loaded.load_game(&mut load_meta));
        assert_eq!(
            load_meta.language,
            Language::English,
            "Chinese save must not switch language when CJK font is unavailable"
        );
    }

    #[test]
    fn load_game_handles_elapsed_exceeding_os_uptime_without_panic() {
        let dir = TestDir::new();
        let huge_elapsed = 1e12_f64; // ~31,700 years: guaranteed > OS monotonic uptime
        let raw = serde_json::json!({
            "schema_version": 1,
            "mode": "FullBoard",
            "board_active_cols": 11,
            "placed": [],
            "tray": [],
            "elapsed_secs": huge_elapsed,
            "language": "English",
        })
        .to_string();
        std::fs::write(dir.path().join("save.json"), raw).unwrap();

        let mut meta = MetaState::with_data_dir(Some(dir.path()));
        let mut loaded = TilingState::new();
        assert!(loaded.load_game(&mut meta), "huge valid elapsed_secs must not panic");
        assert!(loaded.start_time.is_some());
        loaded.tick_timer(&mut meta);
        assert!(
            loaded.elapsed_secs >= huge_elapsed,
            "elapsed_secs should be preserved via timer_offset_secs, got {}",
            loaded.elapsed_secs
        );
        // Historical loaded elapsed_secs must not immediately trigger a break reminder.
        assert!(!meta.show_break_reminder);
    }

    #[test]
    fn load_game_quarantines_negative_elapsed_and_bad_cols() {
        let dir = TestDir::new();
        let bad = serde_json::json!({
            "schema_version": 1,
            "mode": "FullBoard",
            "board_active_cols": 99,
            "placed": [],
            "tray": [],
            "elapsed_secs": -1.0,
            "language": "English",
        })
        .to_string();
        std::fs::write(dir.path().join("save.json"), bad).unwrap();

        let mut meta = MetaState::with_data_dir(Some(dir.path()));
        let mut loaded = TilingState::new();
        assert!(!loaded.load_game(&mut meta));
        assert!(!dir.path().join("save.json").exists(), "corrupt save must be moved");
        let broken_count = std::fs::read_dir(dir.path())
            .unwrap()
            .filter_map(|e| e.ok())
            .filter(|e| e.file_name().to_string_lossy().starts_with("save.json.broken-"))
            .count();
        assert_eq!(broken_count, 1, "corrupt save must be quarantined");
    }

    #[test]
    fn stage_and_daily_saves_round_trip_with_blocked_obstacles() {
        let dir = TestDir::new();
        let mut meta = MetaState::with_data_dir(Some(dir.path()));
        meta.cjk_available = true;
        meta.language = Language::English;

        // 1. Stage with chamfered obstacles round-trips cleanly.
        let mut state = TilingState::new();
        state.start_stage(6); // 6x6 with 4 corner obstacles
        let expected_blocked = state.board.blocked_cells();
        assert_eq!(expected_blocked.len(), 4);
        state.save_game(&meta);

        let mut loaded = TilingState::new();
        assert!(loaded.load_game(&mut meta));
        assert_eq!(loaded.mode, GameMode::Stage(6));
        assert_eq!(loaded.board.blocked_cells(), expected_blocked);
        assert_eq!(loaded.board.playable_cell_count(), 32);

        // 2. Daily challenge round-trips cleanly.
        let date = chrono::NaiveDate::from_ymd_opt(2026, 8, 20).unwrap();
        state.start_daily(date);
        let daily_blocked = state.board.blocked_cells();
        let daily_cols = state.board.active_cols;
        state.save_game(&meta);

        let mut loaded_daily = TilingState::new();
        assert!(loaded_daily.load_game(&mut meta));
        assert_eq!(loaded_daily.mode, GameMode::Daily(date));
        assert_eq!(loaded_daily.board.active_cols, daily_cols);
        assert_eq!(loaded_daily.board.blocked_cells(), daily_blocked);
    }

    #[test]
    fn parse_rejects_out_of_bounds_blocked_cells() {
        let raw = serde_json::json!({
            "schema_version": 1,
            "mode": "FullBoard",
            "board_active_cols": 6,
            "blocked_cells": [[0, 6]],
            "placed": [],
            "tray": [],
            "elapsed_secs": 0.0,
            "language": "English",
        })
        .to_string();
        assert!(matches!(parse_and_migrate(&raw), Err(LoadError::Corrupt(_))));
    }
}
