// Deterministic local Daily Seed Challenge for Tiling Puzzle.
//
// Purely local and date-seeded:
// - ZERO streak counters
// - ZERO missed-day penalties
// - ZERO network calls
// - 100% deterministic for any calendar date (`chrono::NaiveDate`)
// - 100% guaranteed fast solvability via symmetry-preserving transforms and
//   bounded-budget peg perturbation with curated fallback.

use chrono::{Datelike, NaiveDate};

use super::block::{Block, BlockType};
use super::board::Board;
use super::solver::Solver;
use crate::core::Language;

/// Generated deterministic daily puzzle for a specific calendar date.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DailyPuzzle {
    /// Canonical ISO date key `"YYYY-MM-DD"`.
    pub date_key: String,
    pub title_zh: &'static str,
    pub title_en: &'static str,
    pub active_cols: usize,
    pub blocked: Vec<(usize, usize)>,
    pub blocks: Vec<BlockType>,
}

impl DailyPuzzle {
    /// Localized poetic daily title (zero tofu glyphs).
    #[allow(dead_code)] // Consumed by Wave 2 UI daily banner
    pub fn title(&self, lang: &Language) -> &'static str {
        match lang {
            Language::Chinese => self.title_zh,
            Language::English => self.title_en,
        }
    }

    /// Stable persistence / stamp key (`"tiling_daily_YYYY-MM-DD"`).
    #[allow(dead_code)] // Consumed by Wave 2 UI daily stamp lookup
    pub fn mode_key(&self) -> String {
        format!("tiling_daily_{}", self.date_key)
    }

    /// Number of playable (non-blocked) cells in this daily puzzle.
    #[allow(dead_code)] // Consumed by Wave 2 UI daily summary
    pub fn playable_cells(&self) -> usize {
        6 * self.active_cols - self.blocked.len()
    }

    /// Construct a fresh `Board` with this daily puzzle's obstacle layout.
    pub fn build_board(&self) -> Board {
        Board::with_obstacles(self.active_cols, &self.blocked)
    }

    /// Construct the fresh tray blocks for this daily puzzle.
    pub fn build_blocks(&self) -> Vec<Block> {
        self.blocks.iter().map(|&bt| Block::new(bt)).collect()
    }
}

struct DailyTemplate {
    title_zh: &'static str,
    title_en: &'static str,
    active_cols: usize,
    blocked: &'static [(usize, usize)],
    blocks: &'static [BlockType],
}

use BlockType::{Filler, A, B, C, D, E, F, G, H, I, J};

/// Curated pool of verified fast-solving multi-shape and pegged daily templates.
/// Every template uses an exact subset of `Block::create_inventory()` and has
/// `blocks area == 6 * active_cols - blocked.len()`.
const DAILY_TEMPLATES: &[DailyTemplate] = &[
    DailyTemplate {
        title_zh: "晨光榫卯",
        title_en: "Morning Mortise",
        active_cols: 6,
        blocked: &[(0, 0), (0, 5), (5, 0), (5, 5)],
        blocks: &[A, A, B, C, D, D, E, E, G],
    },
    DailyTemplate {
        title_zh: "胡桃木纹",
        title_en: "Walnut Grain",
        active_cols: 7,
        blocked: &[(2, 2), (3, 4)],
        blocks: &[A, A, B, C, C, D, D, E, E, F, G],
    },
    DailyTemplate {
        title_zh: "樱木小窗",
        title_en: "Cherry Lattice",
        active_cols: 7,
        blocked: &[(1, 3), (4, 1), (4, 5)],
        blocks: &[A, A, B, C, D, D, D, E, E, G, H],
    },
    DailyTemplate {
        title_zh: "松风曲尺",
        title_en: "Pine L-Frame",
        active_cols: 7,
        blocked: &[(0, 4), (0, 5), (0, 6), (1, 4), (1, 5), (1, 6), (2, 4), (2, 5), (2, 6)],
        blocks: &[A, A, B, C, C, D, D, D, E, I],
    },
    DailyTemplate {
        title_zh: "竹影双缺",
        title_en: "Bamboo Notch",
        active_cols: 8,
        blocked: &[(2, 0), (3, 0), (2, 7), (3, 7)],
        blocks: &[A, A, B, B, C, C, D, D, E, E, F, G],
    },
    DailyTemplate {
        title_zh: "青檀庭院",
        title_en: "Cedar Courtyard",
        active_cols: 8,
        blocked: &[(2, 3), (2, 4), (3, 3), (3, 4)],
        blocks: &[A, A, B, B, C, D, D, D, D, E, E, H, I],
    },
    DailyTemplate {
        title_zh: "云杉阶台",
        title_en: "Spruce Terrace",
        active_cols: 8,
        blocked: &[(0, 0), (0, 1), (1, 0), (4, 7), (5, 6), (5, 7)],
        blocks: &[A, A, B, C, D, D, D, D, E, E, G, H],
    },
    DailyTemplate {
        title_zh: "四柱清风",
        title_en: "Four-Pillar Breeze",
        active_cols: 8,
        blocked: &[(1, 2), (1, 5), (4, 2), (4, 5)],
        blocks: &[A, A, B, C, D, D, D, D, E, E, F, G, I],
    },
    DailyTemplate {
        title_zh: "八角木盘",
        title_en: "Octagon Joinery",
        active_cols: 9,
        blocked: &[(0, 0), (0, 1), (0, 7), (0, 8), (5, 0), (5, 1), (5, 7), (5, 8)],
        blocks: &[A, A, B, B, C, C, D, D, E, E, G, H, I],
    },
    DailyTemplate {
        title_zh: "梅花暗钉",
        title_en: "Plum-Peg Workshop",
        active_cols: 9,
        blocked: &[(1, 2), (1, 6), (3, 4), (4, 2), (4, 6)],
        blocks: &[A, A, B, B, C, D, D, D, E, E, F, G, J, Filler],
    },
    DailyTemplate {
        title_zh: "枫桥木拱",
        title_en: "Maple Arch",
        active_cols: 9,
        blocked: &[(4, 3), (4, 4), (4, 5), (5, 2), (5, 3), (5, 4), (5, 5), (5, 6)],
        blocks: &[A, A, B, B, C, D, D, D, D, E, E, F, G],
    },
    DailyTemplate {
        title_zh: "双井清韵",
        title_en: "Twin-Well Study",
        active_cols: 10,
        blocked: &[(2, 2), (2, 3), (3, 2), (3, 3), (2, 6), (2, 7), (3, 6), (3, 7)],
        blocks: &[A, A, B, B, C, C, D, D, D, D, E, E, F, G, I],
    },
    DailyTemplate {
        title_zh: "独钉雅居",
        title_en: "Solitary Dowel",
        active_cols: 6,
        blocked: &[(2, 3)],
        blocks: &[A, A, B, C, D, D, D, E, G, H],
    },
    DailyTemplate {
        title_zh: "错落木轩",
        title_en: "Pavilion Study",
        active_cols: 10,
        blocked: &[(0, 0), (0, 1), (1, 0), (4, 9), (5, 8), (5, 9), (2, 4), (3, 6)],
        blocks: &[A, A, B, B, C, D, D, D, D, E, E, F, G, H, I],
    },
];

/// SplitMix64 mixer: deterministic across all platforms and Rust versions.
fn splitmix64(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut z = x;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// Deterministic 64-bit seed derived solely from `(year, month, day)`.
fn date_seed(date: NaiveDate) -> u64 {
    let packed = ((date.year() as i64 as u64) << 16) ^ ((date.month() as u64) << 8) ^ (date.day() as u64);
    splitmix64(packed ^ 0x574F_4F44_4441_5934) // "WOODDAY4"
}

/// Apply one of the 4 dihedral symmetries of a `6 × active_cols` rectangle.
/// Because every tiling block can rotate and flip freely, all 4 symmetries
/// strictly preserve solvability and solution count.
fn transform_obstacles(blocked: &[(usize, usize)], active_cols: usize, symmetry: u64) -> Vec<(usize, usize)> {
    let flip_h = (symmetry & 1) != 0;
    let flip_v = (symmetry & 2) != 0;
    let mut out: Vec<(usize, usize)> = blocked
        .iter()
        .map(|&(r, c)| {
            let nr = if flip_v { 5 - r } else { r };
            let nc = if flip_h { active_cols - 1 - c } else { c };
            (nr, nc)
        })
        .collect();
    out.sort_unstable();
    out.dedup();
    out
}

/// Bounded DFS budget for verifying optional extra-peg perturbation in `< 2ms`.
const PERTURB_VERIFY_NODE_BUDGET: u64 = 8_000;

/// Perturbed obstacle coordinates paired with their matching block inventory.
type PerturbedBoard = (Vec<(usize, usize)>, Vec<BlockType>);

/// Attempt to deterministically add 2 symmetric interior obstacle pegs by
/// trading away a 2-cell `I` block (or 1 interior peg by trading away `Filler`),
/// accepting the variant ONLY if the solver finds a solution within the fast
/// bounded node budget. Guarantees `< 20ms` generation time and 100% solvability.
fn try_peg_perturbation(
    active_cols: usize,
    base_blocked: &[(usize, usize)],
    base_blocks: &[BlockType],
    seed: u64,
) -> Option<PerturbedBoard> {
    // Only perturb boards with interior room and a removable `I` (2 cells) or `Filler` (1 cell).
    if active_cols < 7 {
        return None;
    }

    if let Some(i_pos) = base_blocks.iter().position(|&bt| bt == BlockType::I) {
        let mut perturbed_blocks = base_blocks.to_vec();
        perturbed_blocks.remove(i_pos);

        // Try up to 3 deterministic symmetric interior peg pairs.
        for attempt in 0..3u64 {
            let h = splitmix64(seed ^ attempt.wrapping_mul(0xD1B5_4A32_D192_ED03));
            let r = 1 + ((h as usize) % 4); // rows 1..=4
            let c = 1 + (((h >> 16) as usize) % (active_cols - 2)); // cols 1..active_cols-1
            let pair_a = (r, c);
            let pair_b = (5 - r, active_cols - 1 - c);
            if pair_a == pair_b || base_blocked.contains(&pair_a) || base_blocked.contains(&pair_b) {
                continue;
            }
            let mut blocked = base_blocked.to_vec();
            blocked.push(pair_a);
            blocked.push(pair_b);
            blocked.sort_unstable();

            let board = Board::with_obstacles(active_cols, &blocked);
            let solver_blocks: Vec<(usize, Block)> = perturbed_blocks
                .iter()
                .enumerate()
                .map(|(id, &bt)| (id, Block::new(bt)))
                .collect();
            let stats = Solver::count_solutions_capped(&board, &solver_blocks, 1, PERTURB_VERIFY_NODE_BUDGET);
            if stats.solutions_found >= 1 {
                return Some((blocked, perturbed_blocks));
            }
        }
    } else if let Some(f_pos) = base_blocks.iter().position(|&bt| bt == BlockType::Filler) {
        let mut perturbed_blocks = base_blocks.to_vec();
        perturbed_blocks.remove(f_pos);

        for attempt in 0..3u64 {
            let h = splitmix64(seed ^ attempt.wrapping_mul(0x94D0_49BB_1331_11EB));
            let r = 1 + ((h as usize) % 4);
            let c = 1 + (((h >> 16) as usize) % (active_cols - 2));
            let peg = (r, c);
            if base_blocked.contains(&peg) {
                continue;
            }
            let mut blocked = base_blocked.to_vec();
            blocked.push(peg);
            blocked.sort_unstable();

            let board = Board::with_obstacles(active_cols, &blocked);
            let solver_blocks: Vec<(usize, Block)> = perturbed_blocks
                .iter()
                .enumerate()
                .map(|(id, &bt)| (id, Block::new(bt)))
                .collect();
            let stats = Solver::count_solutions_capped(&board, &solver_blocks, 1, PERTURB_VERIFY_NODE_BUDGET);
            if stats.solutions_found >= 1 {
                return Some((blocked, perturbed_blocks));
            }
        }
    }

    None
}

/// Generate the deterministic local daily puzzle for `date`.
///
/// Always produces a 100% solvable board with exact area match and zero
/// external/network dependencies.
pub fn daily_puzzle_for_date(date: NaiveDate) -> DailyPuzzle {
    let seed = date_seed(date);
    let template_idx = (seed as usize) % DAILY_TEMPLATES.len();
    let symmetry = splitmix64(seed ^ 0xA5A5_5A5A_1234_5678) & 3;
    let perturb_seed = splitmix64(seed ^ 0xCAFE_BABE_DEAD_BEEF);
    let do_perturb = (perturb_seed & 1) == 1;

    let template = &DAILY_TEMPLATES[template_idx];
    let transformed = transform_obstacles(template.blocked, template.active_cols, symmetry);

    let (blocked, blocks) = if do_perturb {
        try_peg_perturbation(template.active_cols, &transformed, template.blocks, perturb_seed)
            .unwrap_or_else(|| (transformed, template.blocks.to_vec()))
    } else {
        (transformed, template.blocks.to_vec())
    };

    DailyPuzzle {
        date_key: date.format("%Y-%m-%d").to_string(),
        title_zh: template.title_zh,
        title_en: template.title_en,
        active_cols: template.active_cols,
        blocked,
        blocks,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::games::tiling::solver::SolveOutcome;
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
    fn daily_puzzle_is_deterministic_for_same_date() {
        let d = NaiveDate::from_ymd_opt(2026, 7, 15).unwrap();
        let a = daily_puzzle_for_date(d);
        let b = daily_puzzle_for_date(d);
        assert_eq!(a, b);
        assert_eq!(a.date_key, "2026-07-15");
        assert_eq!(a.mode_key(), "tiling_daily_2026-07-15");
    }

    #[test]
    fn daily_puzzle_varies_across_dates_and_all_30_consecutive_dates_are_solvable() {
        let start_date = NaiveDate::from_ymd_opt(2026, 6, 1).unwrap();
        let cancel = AtomicBool::new(false);
        let max_counts = inventory_counts();
        let mut distinct_layouts = HashSet::new();

        for offset in 0..30 {
            let date = start_date + chrono::Days::new(offset);
            let gen_start = Instant::now();
            let puzzle = daily_puzzle_for_date(date);
            let gen_elapsed = gen_start.elapsed();
            assert!(
                gen_elapsed < Duration::from_millis(200),
                "daily generation for {date} took {gen_elapsed:?}"
            );

            assert_crisp_text("daily zh", puzzle.title(&Language::Chinese));
            assert_crisp_text("daily en", puzzle.title(&Language::English));
            assert_eq!(puzzle.date_key, date.format("%Y-%m-%d").to_string());
            assert_eq!(puzzle.mode_key(), format!("tiling_daily_{}", puzzle.date_key));

            // Subset of inventory.
            let mut used: HashMap<BlockType, usize> = HashMap::new();
            for &bt in &puzzle.blocks {
                *used.entry(bt).or_insert(0) += 1;
            }
            for (bt, cnt) in used {
                assert!(cnt <= *max_counts.get(&bt).unwrap_or(&0));
            }

            // Area conservation.
            let board = puzzle.build_board();
            let blocks: Vec<(usize, Block)> = puzzle.build_blocks().into_iter().enumerate().collect();
            let area: usize = blocks.iter().map(|(_, b)| b.cells.len()).sum();
            assert_eq!(area, board.playable_cell_count());
            assert_eq!(puzzle.playable_cells(), board.playable_cell_count());

            distinct_layouts.insert((puzzle.active_cols, puzzle.blocked.clone(), puzzle.blocks.clone()));

            // 100% solver solvability.
            let sol = match Solver::solve_cancellable(&board, &blocks, &cancel) {
                SolveOutcome::Found(s) => s,
                other => panic!("daily puzzle for {date} must be solvable, got {other:?}"),
            };
            let mut verify = board.clone();
            for (id, pos, blk) in &sol {
                assert!(verify.try_place(*id, blk, *pos));
            }
            assert!(verify.is_full(), "daily solution for {date} must fill playable cells");
        }

        assert!(
            distinct_layouts.len() >= 10,
            "expected rich variation across 30 consecutive dates, got {} unique layouts",
            distinct_layouts.len()
        );
    }

    #[test]
    fn all_curated_daily_templates_have_crisp_titles_and_are_solvable() {
        let cancel = AtomicBool::new(false);
        for (idx, t) in DAILY_TEMPLATES.iter().enumerate() {
            assert_crisp_text(&format!("template {idx} zh"), t.title_zh);
            assert_crisp_text(&format!("template {idx} en"), t.title_en);
            let board = Board::with_obstacles(t.active_cols, t.blocked);
            let blocks: Vec<(usize, Block)> = t
                .blocks
                .iter()
                .enumerate()
                .map(|(i, &bt)| (i, Block::new(bt)))
                .collect();
            let area: usize = blocks.iter().map(|(_, b)| b.cells.len()).sum();
            assert_eq!(area, board.playable_cell_count(), "template {idx} area mismatch");
            assert!(
                matches!(
                    Solver::solve_cancellable(&board, &blocks, &cancel),
                    SolveOutcome::Found(_)
                ),
                "template {idx} ({}) must be solvable",
                t.title_en
            );
        }
    }
}
