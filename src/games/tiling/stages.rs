// 24 handcrafted multi-shape & obstacle tiling stages across 4 chapters.
//
// Stages 0..5 reuse keys `"ladder_Level1"`..`"ladder_Level5"` and identical
// rectangular board/block configs so v0.1–v0.3 stamps carry over seamlessly.
// Stages 5..24 expand across chamfered frames, inlaid wooden pegs, and master
// architectural silhouettes, all using exact subsets of the 19-piece wooden
// inventory.

use serde::{Deserialize, Serialize};

use super::block::{Block, BlockType};
use super::board::Board;
use crate::core::Language;

/// Total number of handcrafted stages in the v0.4 workshop progression.
pub const STAGE_COUNT: usize = 24;

/// Progression chapter grouping the 24 handcrafted tiling stages (6 per chapter).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum StageChapter {
    WorkshopBasics,
    ChamferedFrames,
    PeggedBoards,
    MasterSilhouettes,
}

impl StageChapter {
    /// All four chapters in progression order.
    #[allow(dead_code)] // Consumed by Wave 2 UI stage-select chapters
    pub const fn all() -> [StageChapter; 4] {
        [
            StageChapter::WorkshopBasics,
            StageChapter::ChamferedFrames,
            StageChapter::PeggedBoards,
            StageChapter::MasterSilhouettes,
        ]
    }

    /// Crisp bilingual chapter title (zero tofu glyphs).
    #[allow(dead_code)] // Consumed by Wave 2 UI stage-select chapters
    pub fn name(&self, lang: &Language) -> &'static str {
        match (lang, self) {
            (Language::Chinese, StageChapter::WorkshopBasics) => "工坊入门",
            (Language::English, StageChapter::WorkshopBasics) => "Workshop Basics",
            (Language::Chinese, StageChapter::ChamferedFrames) => "异形木框",
            (Language::English, StageChapter::ChamferedFrames) => "Chamfered Frames",
            (Language::Chinese, StageChapter::PeggedBoards) => "木钉阵局",
            (Language::English, StageChapter::PeggedBoards) => "Pegged Boards",
            (Language::Chinese, StageChapter::MasterSilhouettes) => "匠师剪影",
            (Language::English, StageChapter::MasterSilhouettes) => "Master Silhouettes",
        }
    }
}

/// Static definition for one handcrafted tiling stage.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TilingStage {
    pub index: usize,
    pub key: &'static str,
    pub chapter: StageChapter,
    pub name_zh: &'static str,
    pub name_en: &'static str,
    pub active_cols: usize,
    pub blocked: &'static [(usize, usize)],
    pub blocks: &'static [BlockType],
}

impl TilingStage {
    /// Localized stage title (zero tofu glyphs).
    pub fn name(&self, lang: &Language) -> &'static str {
        match lang {
            Language::Chinese => self.name_zh,
            Language::English => self.name_en,
        }
    }

    /// Number of playable (non-blocked) cells in this stage.
    #[allow(dead_code)] // Consumed by Wave 2 UI stage cards
    pub const fn playable_cells(&self) -> usize {
        6 * self.active_cols - self.blocked.len()
    }

    /// Construct a fresh `Board` pre-populated with this stage's obstacle layout.
    pub fn build_board(&self) -> Board {
        Board::with_obstacles(self.active_cols, self.blocked)
    }

    /// Construct the fresh tray blocks for this stage.
    pub fn build_blocks(&self) -> Vec<Block> {
        self.blocks.iter().map(|&bt| Block::new(bt)).collect()
    }
}

use BlockType::{Filler, A, B, C, D, E, F, G, H, I, J};

/// Canonical 24 handcrafted stages across 4 chapters.
pub const STAGES: [TilingStage; STAGE_COUNT] = [
    // =========================================================================
    // Chapter 1: Workshop Basics (0 obstacles — stages 0..5 match LadderLevel)
    // =========================================================================
    TilingStage {
        index: 0,
        key: "ladder_Level1",
        chapter: StageChapter::WorkshopBasics,
        name_zh: "初试木榫",
        name_en: "First Mortise",
        active_cols: 4,
        blocked: &[],
        blocks: &[C, C, D, D, D, D, B],
    },
    TilingStage {
        index: 1,
        key: "ladder_Level2",
        chapter: StageChapter::WorkshopBasics,
        name_zh: "方寸工坊",
        name_en: "Square Tray",
        active_cols: 6,
        blocked: &[],
        blocks: &[A, A, C, C, E, E, F, G, J, Filler],
    },
    TilingStage {
        index: 2,
        key: "ladder_Level3",
        chapter: StageChapter::WorkshopBasics,
        name_zh: "九列匠心",
        name_en: "Nine-Column Joinery",
        active_cols: 9,
        blocked: &[],
        blocks: &[A, A, B, B, C, C, D, D, E, E, F, G, H, H, I],
    },
    TilingStage {
        index: 3,
        key: "ladder_Level4",
        chapter: StageChapter::WorkshopBasics,
        name_zh: "十列长盘",
        name_en: "Ten-Column Frame",
        active_cols: 10,
        blocked: &[],
        blocks: &[A, A, B, B, C, C, D, D, E, E, F, G, H, H, I, J, Filler],
    },
    TilingStage {
        index: 4,
        key: "ladder_Level5",
        chapter: StageChapter::WorkshopBasics,
        name_zh: "满盘宗师",
        name_en: "Full Workshop Board",
        active_cols: 11,
        blocked: &[],
        blocks: &[A, A, B, B, C, C, D, D, D, D, E, E, F, G, H, H, I, J, Filler],
    },
    TilingStage {
        index: 5,
        key: "tiling_stage_06",
        chapter: StageChapter::WorkshopBasics,
        name_zh: "七列巧拼",
        name_en: "Seven-Column Bench",
        active_cols: 7,
        blocked: &[],
        blocks: &[A, A, B, C, C, D, D, E, E, F, G, I],
    },
    // =========================================================================
    // Chapter 2: Chamfered Frames (corners, L, T, notches, steps, octagon)
    // =========================================================================
    TilingStage {
        index: 6,
        key: "tiling_stage_07",
        chapter: StageChapter::ChamferedFrames,
        name_zh: "斜角相框",
        name_en: "Chamfered Corners",
        active_cols: 6,
        blocked: &[(0, 0), (0, 5), (5, 0), (5, 5)],
        blocks: &[A, A, B, C, D, D, E, E, G],
    },
    TilingStage {
        index: 7,
        key: "tiling_stage_08",
        chapter: StageChapter::ChamferedFrames,
        name_zh: "曲尺木盘",
        name_en: "Carpenter's L-Frame",
        active_cols: 7,
        blocked: &[(0, 4), (0, 5), (0, 6), (1, 4), (1, 5), (1, 6), (2, 4), (2, 5), (2, 6)],
        blocks: &[A, A, B, C, C, D, D, D, E, I],
    },
    TilingStage {
        index: 8,
        key: "tiling_stage_09",
        chapter: StageChapter::ChamferedFrames,
        name_zh: "丁字榫槽",
        name_en: "T-Shaped Mortise",
        active_cols: 7,
        blocked: &[
            (3, 0),
            (3, 1),
            (4, 0),
            (4, 1),
            (5, 0),
            (5, 1),
            (3, 5),
            (3, 6),
            (4, 5),
            (4, 6),
            (5, 5),
            (5, 6),
        ],
        blocks: &[A, A, B, C, D, D, D, D, E],
    },
    TilingStage {
        index: 9,
        key: "tiling_stage_10",
        chapter: StageChapter::ChamferedFrames,
        name_zh: "双缺窗棂",
        name_en: "Side-Notched Frame",
        active_cols: 8,
        blocked: &[(2, 0), (3, 0), (2, 7), (3, 7)],
        blocks: &[A, A, B, B, C, C, D, D, E, E, F, G],
    },
    TilingStage {
        index: 10,
        key: "tiling_stage_11",
        chapter: StageChapter::ChamferedFrames,
        name_zh: "阶梯木台",
        name_en: "Stepped Terrace",
        active_cols: 8,
        blocked: &[(0, 0), (0, 1), (1, 0), (4, 7), (5, 6), (5, 7)],
        blocks: &[A, A, B, C, D, D, D, D, E, E, G, H],
    },
    TilingStage {
        index: 11,
        key: "tiling_stage_12",
        chapter: StageChapter::ChamferedFrames,
        name_zh: "八角托盘",
        name_en: "Octagonal Tray",
        active_cols: 9,
        blocked: &[(0, 0), (0, 1), (0, 7), (0, 8), (5, 0), (5, 1), (5, 7), (5, 8)],
        blocks: &[A, A, B, B, C, C, D, D, E, E, G, H, I],
    },
    // =========================================================================
    // Chapter 3: Pegged Boards (1 to 6 inlaid wooden pegs)
    // =========================================================================
    TilingStage {
        index: 12,
        key: "tiling_stage_13",
        chapter: StageChapter::PeggedBoards,
        name_zh: "独木钉",
        name_en: "Single Center Peg",
        active_cols: 6,
        blocked: &[(2, 3)],
        blocks: &[A, A, B, C, D, D, D, E, G, H],
    },
    TilingStage {
        index: 13,
        key: "tiling_stage_14",
        chapter: StageChapter::PeggedBoards,
        name_zh: "双子木钉",
        name_en: "Twin Dowels",
        active_cols: 7,
        blocked: &[(2, 2), (3, 4)],
        blocks: &[A, A, B, C, C, D, D, E, E, F, G],
    },
    TilingStage {
        index: 14,
        key: "tiling_stage_15",
        chapter: StageChapter::PeggedBoards,
        name_zh: "三星木桩",
        name_en: "Three-Star Pegs",
        active_cols: 7,
        blocked: &[(1, 3), (4, 1), (4, 5)],
        blocks: &[A, A, B, C, D, D, D, E, E, G, H],
    },
    TilingStage {
        index: 15,
        key: "tiling_stage_16",
        chapter: StageChapter::PeggedBoards,
        name_zh: "四柱回廊",
        name_en: "Four Pillars",
        active_cols: 8,
        blocked: &[(1, 2), (1, 5), (4, 2), (4, 5)],
        blocks: &[A, A, B, C, D, D, D, D, E, E, F, G, I],
    },
    TilingStage {
        index: 16,
        key: "tiling_stage_17",
        chapter: StageChapter::PeggedBoards,
        name_zh: "梅花五钉",
        name_en: "Plum-Blossom Pegs",
        active_cols: 9,
        blocked: &[(1, 2), (1, 6), (3, 4), (4, 2), (4, 6)],
        blocks: &[A, A, B, B, C, D, D, D, E, E, F, G, J, Filler],
    },
    TilingStage {
        index: 17,
        key: "tiling_stage_18",
        chapter: StageChapter::PeggedBoards,
        name_zh: "六星棋盘",
        name_en: "Six-Peg Loom",
        active_cols: 10,
        blocked: &[(1, 2), (1, 5), (1, 8), (4, 1), (4, 4), (4, 7)],
        blocks: &[A, A, B, B, C, D, D, D, D, E, E, F, G, H, H],
    },
    // =========================================================================
    // Chapter 4: Master Silhouettes (courtyard, bridge, twin-well, asymmetric)
    // =========================================================================
    TilingStage {
        index: 18,
        key: "tiling_stage_19",
        chapter: StageChapter::MasterSilhouettes,
        name_zh: "四合庭院",
        name_en: "Courtyard Frame",
        active_cols: 8,
        blocked: &[(2, 3), (2, 4), (3, 3), (3, 4)],
        blocks: &[A, A, B, B, C, D, D, D, D, E, E, H, I],
    },
    TilingStage {
        index: 19,
        key: "tiling_stage_20",
        chapter: StageChapter::MasterSilhouettes,
        name_zh: "拱桥凌波",
        name_en: "Arch Bridge",
        active_cols: 9,
        blocked: &[(4, 3), (4, 4), (4, 5), (5, 2), (5, 3), (5, 4), (5, 5), (5, 6)],
        blocks: &[A, A, B, B, C, D, D, D, D, E, E, F, G],
    },
    TilingStage {
        index: 20,
        key: "tiling_stage_21",
        chapter: StageChapter::MasterSilhouettes,
        name_zh: "双井天井",
        name_en: "Twin Courtyards",
        active_cols: 10,
        blocked: &[(2, 2), (2, 3), (3, 2), (3, 3), (2, 6), (2, 7), (3, 6), (3, 7)],
        blocks: &[A, A, B, B, C, C, D, D, D, D, E, E, F, G, I],
    },
    TilingStage {
        index: 21,
        key: "tiling_stage_22",
        chapter: StageChapter::MasterSilhouettes,
        name_zh: "错落亭台",
        name_en: "Asymmetric Pavilion",
        active_cols: 10,
        blocked: &[(0, 0), (0, 1), (1, 0), (4, 9), (5, 8), (5, 9), (2, 4), (3, 6)],
        blocks: &[A, A, B, B, C, D, D, D, D, E, E, F, G, H, I],
    },
    TilingStage {
        index: 22,
        key: "tiling_stage_23",
        chapter: StageChapter::MasterSilhouettes,
        name_zh: "回字木雕",
        name_en: "Lantern Lattice",
        active_cols: 11,
        blocked: &[
            (0, 0),
            (0, 10),
            (5, 0),
            (5, 10),
            (2, 4),
            (2, 5),
            (2, 6),
            (3, 4),
            (3, 5),
            (3, 6),
        ],
        blocks: &[A, A, B, B, C, C, D, D, D, D, E, E, F, G, H, I],
    },
    TilingStage {
        index: 23,
        key: "tiling_stage_24",
        chapter: StageChapter::MasterSilhouettes,
        name_zh: "匠师冠冕",
        name_en: "Master's Crown",
        active_cols: 11,
        blocked: &[(0, 0), (0, 5), (0, 10), (2, 3), (2, 7), (5, 2), (5, 8)],
        blocks: &[A, A, B, B, C, C, D, D, D, D, E, E, F, G, H, J],
    },
];

/// Return all 24 handcrafted stages in order.
pub fn all_stages() -> &'static [TilingStage] {
    &STAGES
}

/// Look up a stage by its 0-based index (`0..24`).
pub fn stage_by_index(index: usize) -> Option<&'static TilingStage> {
    STAGES.get(index)
}

/// Return all stages belonging to `chapter` in progression order.
#[allow(dead_code)] // Consumed by Wave 2 UI stage-select chapters
pub fn stages_in_chapter(chapter: StageChapter) -> Vec<&'static TilingStage> {
    STAGES.iter().filter(|s| s.chapter == chapter).collect()
}

/// Look up a stage's 0-based index by its stable persistence key.
#[allow(dead_code)] // Consumed by Wave 2 UI stage lookup
pub fn stage_index_by_key(key: &str) -> Option<usize> {
    STAGES.iter().position(|s| s.key == key)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::games::tiling::solver::{SolveOutcome, Solver};
    use crate::games::tiling::state::{LadderLevel, TilingState};
    use std::collections::{HashMap, HashSet};
    use std::sync::atomic::AtomicBool;
    use std::time::{Duration, Instant};

    fn assert_crisp_text(context: &str, text: &str) {
        assert!(!text.is_empty(), "{context} must not be empty");
        for ch in text.chars() {
            assert!(
                (ch as u32) < 0x1F000,
                "{context} contains emoji U+{:04X} ({ch})",
                ch as u32
            );
            let crisp = ch.is_ascii()
                || matches!(
                    ch as u32,
                    0x3000..=0x303F | 0x4E00..=0x9FFF | 0xFF00..=0xFFEF
                );
            assert!(crisp, "{context} contains non-crisp glyph U+{:04X} ({ch})", ch as u32);
        }
    }

    fn inventory_counts() -> HashMap<BlockType, usize> {
        let mut counts = HashMap::new();
        for block in Block::create_inventory() {
            *counts.entry(block.block_type).or_insert(0) += 1;
        }
        counts
    }

    #[test]
    fn all_24_stages_metadata_area_inventory_and_keys_are_valid() {
        let stages = all_stages();
        assert_eq!(stages.len(), 24);
        let max_counts = inventory_counts();

        let mut seen_keys = HashSet::new();
        let mut seen_zh = HashSet::new();
        let mut seen_en = HashSet::new();

        for (i, stage) in stages.iter().enumerate() {
            assert_eq!(stage.index, i, "stage index mismatch at {i}");
            assert!(seen_keys.insert(stage.key), "duplicate stage key {}", stage.key);
            assert_eq!(stage_index_by_key(stage.key), Some(i));

            if i < 5 {
                let expected = format!("ladder_Level{}", i + 1);
                assert_eq!(stage.key, expected, "stages 0..5 must preserve v0.3 ladder keys");
                assert!(stage.blocked.is_empty(), "chapter 1 stage {i} must have 0 obstacles");
            } else {
                let expected = format!("tiling_stage_{:02}", i + 1);
                assert_eq!(stage.key, expected, "stage {i} key mismatch");
            }

            assert!(
                (4..=11).contains(&stage.active_cols),
                "stage {} active_cols {} must be in 4..=11",
                stage.key,
                stage.active_cols
            );

            assert_crisp_text(&format!("stage {} zh", stage.key), stage.name_zh);
            assert_crisp_text(&format!("stage {} en", stage.key), stage.name_en);
            assert!(seen_zh.insert(stage.name_zh), "duplicate zh name {}", stage.name_zh);
            assert!(seen_en.insert(stage.name_en), "duplicate en name {}", stage.name_en);

            // Obstacle coordinates must be strictly in-bounds and duplicate-free.
            let mut obs_seen = HashSet::new();
            for &(r, c) in stage.blocked {
                assert!(
                    r < 6 && c < stage.active_cols,
                    "stage {} blocked ({r},{c}) out of 6x{}",
                    stage.key,
                    stage.active_cols
                );
                assert!(
                    obs_seen.insert((r, c)),
                    "stage {} duplicate blocked cell ({r},{c})",
                    stage.key
                );
            }

            // Chapter-specific obstacle invariants.
            match stage.chapter {
                StageChapter::WorkshopBasics => assert!(stage.blocked.is_empty()),
                StageChapter::ChamferedFrames => assert!(!stage.blocked.is_empty()),
                StageChapter::PeggedBoards => assert!((1..=6).contains(&stage.blocked.len())),
                StageChapter::MasterSilhouettes => assert!(!stage.blocked.is_empty()),
            }

            // Exact subset of Block::create_inventory().
            let mut used_counts: HashMap<BlockType, usize> = HashMap::new();
            for &bt in stage.blocks {
                *used_counts.entry(bt).or_insert(0) += 1;
            }
            for (bt, used) in used_counts {
                let limit = *max_counts.get(&bt).unwrap_or(&0);
                assert!(
                    used <= limit,
                    "stage {} uses {used} of {bt:?}, inventory has only {limit}",
                    stage.key
                );
            }

            // Exact area conservation.
            let board = stage.build_board();
            let blocks = stage.build_blocks();
            let block_area: usize = blocks.iter().map(|b| b.cells.len()).sum();
            assert_eq!(
                block_area,
                board.playable_cell_count(),
                "stage {} block area {block_area} != playable {}",
                stage.key,
                board.playable_cell_count()
            );
            assert_eq!(stage.playable_cells(), board.playable_cell_count());
        }

        // Chapter names are crisp & non-empty, 6 stages per chapter.
        for chapter in StageChapter::all() {
            for lang in [Language::Chinese, Language::English] {
                assert_crisp_text(&format!("{chapter:?} ({lang:?})"), chapter.name(&lang));
            }
            assert_eq!(stages_in_chapter(chapter).len(), 6);
        }

        // Stages 0..5 match LadderLevel::Level1..=Level5 exactly.
        let ladder_levels = [
            LadderLevel::Level1,
            LadderLevel::Level2,
            LadderLevel::Level3,
            LadderLevel::Level4,
            LadderLevel::Level5,
        ];
        for (i, lvl) in ladder_levels.iter().enumerate() {
            let (cols, blocks) = TilingState::ladder_config(lvl);
            let stage = &stages[i];
            assert_eq!(stage.active_cols, cols);
            let stage_types: Vec<BlockType> = stage.blocks.to_vec();
            let ladder_types: Vec<BlockType> = blocks.iter().map(|b| b.block_type).collect();
            assert_eq!(stage_types, ladder_types, "stage {i} must match {lvl:?} blocks");
        }
    }

    #[test]
    fn all_24_stages_are_solved_fast_by_solver() {
        let cancel = AtomicBool::new(false);
        let suite_start = Instant::now();

        for stage in all_stages() {
            let board = stage.build_board();
            let blocks: Vec<(usize, Block)> = stage.build_blocks().into_iter().enumerate().collect();
            assert!(!board.is_full(), "stage {} must not start full", stage.key);

            let t0 = Instant::now();
            let solution = match Solver::solve_cancellable(&board, &blocks, &cancel) {
                SolveOutcome::Found(sol) => sol,
                other => panic!("stage {} ({}) must be solvable, got {other:?}", stage.index, stage.key),
            };
            let dt = t0.elapsed();

            let mut verify = board.clone();
            let mut seen_ids = HashSet::new();
            for (id, pos, block) in &solution {
                assert!(seen_ids.insert(*id), "stage {} duplicate block id {id}", stage.key);
                assert!(
                    verify.try_place(*id, block, *pos),
                    "stage {} invalid solver step for block {id} at {pos:?}",
                    stage.key
                );
            }
            assert!(
                verify.is_full(),
                "stage {} solver solution must fill all playable cells (took {dt:?})",
                stage.key
            );
            for &(r, c) in stage.blocked {
                assert_eq!(
                    verify.grid[r][c], None,
                    "stage {} placed on obstacle ({r},{c})",
                    stage.key
                );
            }
        }

        // Strict < 500ms budget in release builds; debug builds run unoptimized alongside
        // 530+ parallel tests, so use a generous 15s anti-hang ceiling to prevent CI flakes.
        let budget = if cfg!(debug_assertions) {
            Duration::from_secs(15)
        } else {
            Duration::from_millis(500)
        };
        let total = suite_start.elapsed();
        assert!(
            total < budget,
            "full 24-stage solvability test took {total:?}, budget < {budget:?}"
        );
    }
}
