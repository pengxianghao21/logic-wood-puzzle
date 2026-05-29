// 持久化：存档和最佳成绩

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use crate::block::{Block, BlockType};
use crate::board::{Board, BoardPos};

use super::{GameMode, GamePhase, GameState, I18n, I18nKey, Language};

/// 当前 SaveData schema 版本。
///
/// 任何与下列字段相关的破坏性改动都需要 bump 这个常量并提供迁移：
/// - `Block` / `BlockType` 形状或枚举值
/// - `GameMode` 枚举值
/// - 关卡尺寸（rows / cols）
/// - `SavedPlacement` / `SavedTrayBlock` 字段
pub(super) const CURRENT_SCHEMA_VERSION: u32 = 1;

/// 存档数据结构
#[derive(Debug, Serialize, Deserialize)]
struct SaveData {
    /// schema 版本号；缺失（旧存档）按 v0 处理。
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

/// 加载存档时可能出现的失败模式。
///
/// IO 错误（包括「文件不存在」）在 `load_game` 早期就 `return false` 不进入这里，
/// 所以这里只覆盖「文件读到了但内容有问题」的两种情况。
#[derive(Debug)]
enum LoadError {
    /// JSON 解析失败（损坏或非法格式）。
    Corrupt(String),
    /// 存档版本高于当前程序支持的版本。
    UnsupportedVersion { found: u32, supported: u32 },
}

/// 当前 unix 时间戳（秒）；测试可注入。
fn unix_ts() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// 把存档文件改名为 `<path>.broken-<ts>` 以保留现场，避免下次启动再读到坏数据。
///
/// 失败不算错误（磁盘只读、文件已被删除等），但会通过 stderr 记录。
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

/// 把 raw JSON 解析为 SaveData，并按 schema_version 迁移到当前版本。
///
/// 抽出来便于单元测试（不需要触摸文件系统）。
fn parse_and_migrate(raw: &str) -> Result<SaveData, LoadError> {
    // 先用 Value 探一下版本号；旧存档没有 schema_version → v0。
    let value: serde_json::Value =
        serde_json::from_str(raw).map_err(|e| LoadError::Corrupt(e.to_string()))?;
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

    // 反序列化主体。任何字段缺失/类型不符都视为 corrupt。
    let mut data: SaveData = serde_json::from_value(value).map_err(|e| LoadError::Corrupt(e.to_string()))?;

    // 迁移（目前 v0 → v1 是「原样接受」，仅写入新版本号）。
    data = migrate(data, version, CURRENT_SCHEMA_VERSION)?;
    Ok(data)
}

/// 把 SaveData 从 `from` 版本迁到 `to` 版本。
///
/// 为未来留好框架：每次 schema 变动新增 `vX → v(X+1)` 一段 match。
fn migrate(mut data: SaveData, from: u32, to: u32) -> Result<SaveData, LoadError> {
    if from == to {
        data.schema_version = to;
        return Ok(data);
    }
    // 当前只有 v0 → v1；v0 即「字段布局与 v1 一致但缺 schema_version 字段」，原样接受即可。
    if from == 0 && to == 1 {
        data.schema_version = 1;
        return Ok(data);
    }
    // 不应该到这里 —— UnsupportedVersion 应该在调用方拦掉了，
    // 但为了 future-proof 保留一条 fallback。
    Err(LoadError::UnsupportedVersion {
        found: from,
        supported: to,
    })
}

impl GameState {
    /// 获取持久化目录
    fn data_dir() -> Option<std::path::PathBuf> {
        dirs::data_dir().map(|d| d.join("logic-wood-puzzle"))
    }

    /// 检查是否有存档
    pub fn data_dir_has_save() -> bool {
        Self::data_dir()
            .map(|dir| dir.join("save.json").exists())
            .unwrap_or(false)
    }

    /// 加载最佳成绩
    pub(super) fn load_best_times() -> std::collections::HashMap<String, f64> {
        Self::data_dir()
            .and_then(|dir| {
                let path = dir.join("best_times.json");
                std::fs::read_to_string(path).ok()
            })
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    /// 保存最佳成绩
    pub(super) fn save_best_times(times: &std::collections::HashMap<String, f64>) {
        if let Some(dir) = Self::data_dir() {
            let _ = std::fs::create_dir_all(&dir);
            let path = dir.join("best_times.json");
            if let Ok(json) = serde_json::to_string_pretty(times) {
                let _ = std::fs::write(path, json);
            }
        }
    }

    /// 保存游戏状态
    pub fn save_game(&self) {
        if let Some(dir) = Self::data_dir() {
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
                language: self.language.clone(),
            };
            let path = dir.join("save.json");
            if let Ok(json) = serde_json::to_string_pretty(&save) {
                let _ = std::fs::write(path, json);
            }
        }
    }

    /// 加载游戏状态。
    ///
    /// 失败模式：
    /// - 文件不存在 → 返回 false，无副作用。
    /// - JSON 损坏 → 把原文件改名为 `save.json.broken-<ts>`，在 `status_message` 里写上一次性提示，返回 false。
    /// - 版本过新 → 同上，但提示文案区分。
    /// - 旧版本 (`schema_version` 缺失) → 走迁移路径，加载成功。
    pub fn load_game(&mut self) -> bool {
        let Some(dir) = Self::data_dir() else { return false };
        let path = dir.join("save.json");

        let raw = match std::fs::read_to_string(&path) {
            Ok(s) => s,
            // 文件不存在或不可读：保持安静，跟历史行为一致。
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
                self.status_message = Some(I18n::t(&self.language, I18nKey::SaveCorrupted).to_string());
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
                self.status_message =
                    Some(I18n::t(&self.language, I18nKey::SaveVersionUnsupported).to_string());
                return false;
            }
        };

        self.mode = save.mode;
        self.phase = GamePhase::Playing;
        self.board = Board::new(save.board_active_cols);
        self.language = save.language;
        self.elapsed_secs = save.elapsed_secs;
        // 恢复 start_time 使计时器从保存的时间继续
        self.start_time = Some(Instant::now() - std::time::Duration::from_secs_f64(save.elapsed_secs));

        // 恢复已放置的积木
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

        // 恢复托盘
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

        // 删除存档文件
        if let Some(dir) = Self::data_dir() {
            let _ = std::fs::remove_file(dir.join("save.json"));
        }

        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 构造一份合法的 v1 SaveData JSON 字符串。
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

    /// 构造一份 v0 风格（缺 schema_version 字段）的 JSON 字符串。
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
        // 字段类型不对：board_active_cols 应该是 usize。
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
        // 保证 SaveData 的序列化结果能再被解析回来 —— 用于守住「字段重命名忘了改测试」类回归。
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
