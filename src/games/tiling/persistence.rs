// Persistence: save/load game state.
//
// save_game/load_game need both TilingState (board, tray, mode) and
// MetaState (language). best_times persistence moved to MetaState.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use super::block::{Block, BlockType};
use super::board::{Board, BoardPos};
use super::i18n::{I18n, I18nKey};
use super::state::{GameMode, GamePhase, TilingState};
use crate::core::Language;
use crate::meta::MetaState;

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
    placed: Vec<SavedPlacement>,
    tray: Vec<SavedTrayBlock>,
    elapsed_secs: f64,
    language: Language,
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
    /// Save game state to disk.
    pub fn save_game(&self, meta: &MetaState) {
        if let Some(dir) = MetaState::data_dir() {
            let _ = std::fs::create_dir_all(&dir);
            let save = SaveData {
                schema_version: CURRENT_SCHEMA_VERSION,
                mode: self.mode,
                board_active_cols: self.board.active_cols,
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
                language: meta.language.clone(),
            };
            let path = dir.join("save.json");
            if let Ok(json) = serde_json::to_string_pretty(&save) {
                let _ = std::fs::write(path, json);
            }
        }
    }

    /// Load game state from disk.
    ///
    /// Failure modes:
    /// - File missing -> return false, no side effect.
    /// - JSON corrupt -> rename to `save.json.broken-<ts>`, set a one-shot
    ///   `status_message`, return false.
    /// - Version too new -> same as corrupt, but with a distinct message.
    /// - Old version (missing `schema_version`) -> migrate and load successfully.
    pub fn load_game(&mut self, meta: &mut MetaState) -> bool {
        let Some(dir) = MetaState::data_dir() else {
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

        self.mode = save.mode;
        self.phase = GamePhase::Playing;
        self.board = Board::new(save.board_active_cols);
        meta.language = save.language;
        self.elapsed_secs = save.elapsed_secs;
        self.start_time = Some(Instant::now() - std::time::Duration::from_secs_f64(save.elapsed_secs));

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

        self.undo_stack.clear();
        self.redo_stack.clear();
        self.dragging = None;
        self.hint_highlight = None;
        self.hint_level = 0;
        self.solution_anim = None;
        self.status_message = None;

        if let Some(dir) = MetaState::data_dir() {
            let _ = std::fs::remove_file(dir.join("save.json"));
        }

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
            placed: vec![],
            tray: vec![],
            elapsed_secs: 3.5,
            language: Language::Chinese,
        };
        let json = serde_json::to_string(&original).unwrap();
        let parsed = parse_and_migrate(&json).expect("round-trip should succeed");
        assert_eq!(parsed.schema_version, CURRENT_SCHEMA_VERSION);
        assert_eq!(parsed.board_active_cols, 11);
        assert!((parsed.elapsed_secs - 3.5).abs() < f64::EPSILON);
    }
}
