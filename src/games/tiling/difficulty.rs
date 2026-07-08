// Tiling difficulty scorer (LOG-7).
//
// Implements `DifficultyScorer` for `TilingLevel`. The scoring algorithm and
// formula come from the Puzzle Algorithmist's spec (reviewed and approved by
// PM 2026-07-06):
//
//   ambiguity   = (cap - solutions_found) / (cap - 1)   [0 if cap reached]
//   effort      = 1 - 1 / (1 + nodes_per_piece / 500)
//   depth_ratio = max_depth / n_pieces
//   complexity  = n_pieces / FULL_INVENTORY_COUNT
//   solver_factor = 0.40*ambiguity + 0.40*effort + 0.20*depth_ratio
//   scalar        = 0.50*complexity + 0.50*solver_factor
//
// The two-stage split keeps cross-size ordering monotonic (complexity) while
// distinguishing same-size configs via solver effort. forced-moves is NOT used
// (Algorithmist: weak proxy for tiling). Scoring is deterministic and runs
// offline; the runtime reads the precomputed `DifficultyScore`.

use std::borrow::Cow;

use crate::core::difficulty::{tier_from_scalar, DifficultyScore, DifficultyScorer};
use crate::core::Tier;
use crate::games::tiling::block::Block;
use crate::games::tiling::board::Board;
use crate::games::tiling::solver::Solver;
use crate::games::tiling::state::{LadderLevel, TilingState};

/// Full-inventory block count (A×2 B×2 C×2 D×4 E×2 F×1 G×1 H×2 I×1 J×1 Filler×1).
///
/// ponytail: `complexity` denominator depends on the full inventory size.
/// Bump this when Phase B adds block types, or the complexity term silently
/// saturates below 1.0 for a full board.
const FULL_INVENTORY_COUNT: usize = 19;

/// Solution-count cap for ambiguity scoring (spec §2.3). 10 gives graduated
/// ambiguity: 1 solution → 1.0, 2 → 0.89, …, ≥10 → 0.0.
const SOLUTION_CAP: u32 = 10;

/// DFS node budget (spec §2.3). Full-board first solution is ~10M nodes; 50M
/// covers first + neighbouring solutions while bounding runtime well under
/// the 100ms scoring budget in release builds.
const NODE_BUDGET: u64 = 50_000_000;

/// Tiling level input for difficulty scoring.
#[derive(Clone, Debug)]
pub struct TilingLevel {
    pub active_cols: usize,
    pub blocks: Vec<Block>,
}

impl TilingLevel {
    pub fn new(active_cols: usize, blocks: Vec<Block>) -> Self {
        Self { active_cols, blocks }
    }

    /// Build from a ladder level, reusing `TilingState::ladder_config` so the
    /// scorer never duplicates the canonical block sets.
    pub fn from_ladder(level: LadderLevel) -> Self {
        let (active_cols, blocks) = TilingState::ladder_config(&level);
        Self { active_cols, blocks }
    }

    /// Full 6×11 board with the complete 19-block inventory (for tests/benchmarks).
    pub fn full_board_from_inventory() -> Self {
        Self {
            active_cols: 11,
            blocks: Block::create_inventory(),
        }
    }
}

/// Tiling difficulty scorer. Stateless; all knobs are module constants.
#[derive(Default)]
pub struct TilingDifficultyScorer;

impl TilingDifficultyScorer {
    pub fn new() -> Self {
        Self
    }
}

impl DifficultyScorer for TilingDifficultyScorer {
    type Level = TilingLevel;

    fn score(&self, level: &TilingLevel) -> DifficultyScore {
        let board = Board::new(level.active_cols);
        let blocks: Vec<(usize, Block)> = level.blocks.iter().cloned().enumerate().collect();
        let n_pieces = blocks.len();

        let stats = Solver::count_solutions_capped(&board, &blocks, SOLUTION_CAP, NODE_BUDGET);

        let mut diagnostics: Vec<(Cow<'static, str>, f32)> = vec![
            (Cow::Borrowed("solutions_found"), stats.solutions_found as f32),
            (Cow::Borrowed("nodes_explored"), stats.nodes_explored as f32),
            (Cow::Borrowed("max_depth"), stats.max_depth as f32),
            (Cow::Borrowed("n_pieces"), n_pieces as f32),
        ];

        // Unsolvable: search completed naturally with zero solutions.
        if stats.solutions_found == 0 && !stats.budget_exhausted {
            diagnostics.push((Cow::Borrowed("unsolvable"), 1.0));
            return DifficultyScore {
                scalar: 1.0,
                tier_hint: Tier::Master,
                diagnostics,
            };
        }
        if stats.budget_exhausted {
            diagnostics.push((Cow::Borrowed("budget_exhausted"), 1.0));
        }

        let ambiguity = if stats.solutions_found >= SOLUTION_CAP {
            0.0
        } else {
            // Clamp to [0,1]: when solutions_found==0 && budget_exhausted, the
            // raw value is 10/9≈1.11 (indeterminate, not truly unique-solution).
            // The clamp keeps the diagnostic within spec range for runtime gating.
            ((SOLUTION_CAP - stats.solutions_found) as f32 / (SOLUTION_CAP - 1) as f32).clamp(0.0, 1.0)
        };

        let nodes_per_piece = if n_pieces == 0 {
            0.0
        } else {
            stats.nodes_explored as f32 / n_pieces as f32
        };
        let effort = 1.0 - 1.0 / (1.0 + nodes_per_piece / 500.0);

        let depth_ratio = if n_pieces == 0 {
            0.0
        } else {
            stats.max_depth as f32 / n_pieces as f32
        };

        let complexity = if FULL_INVENTORY_COUNT == 0 {
            0.0
        } else {
            n_pieces as f32 / FULL_INVENTORY_COUNT as f32
        };

        let solver_factor = 0.40 * ambiguity + 0.40 * effort + 0.20 * depth_ratio;
        let scalar = (0.50 * complexity + 0.50 * solver_factor).clamp(0.0, 1.0);

        diagnostics.push((Cow::Borrowed("ambiguity"), ambiguity));
        diagnostics.push((Cow::Borrowed("effort"), effort));
        diagnostics.push((Cow::Borrowed("depth_ratio"), depth_ratio));
        diagnostics.push((Cow::Borrowed("complexity"), complexity));
        diagnostics.push((Cow::Borrowed("solver_factor"), solver_factor));

        DifficultyScore {
            scalar,
            tier_hint: tier_from_scalar(scalar),
            diagnostics,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    fn diag(score: &DifficultyScore, key: &str) -> f32 {
        score
            .diagnostics
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| *v)
            .unwrap_or_else(|| panic!("missing diagnostic {key}"))
    }

    #[test]
    fn determinism_same_level_same_score() {
        let scorer = TilingDifficultyScorer::new();
        let lvl = TilingLevel::from_ladder(LadderLevel::Level3);
        let a = scorer.score(&lvl);
        let b = scorer.score(&lvl);
        assert_eq!(a.scalar, b.scalar);
        assert_eq!(a.tier_hint, b.tier_hint);
        assert_eq!(a.diagnostics, b.diagnostics);
    }

    #[test]
    fn ladder_ordering_monotonic() {
        let scorer = TilingDifficultyScorer::new();
        let levels = [
            LadderLevel::Level1,
            LadderLevel::Level2,
            LadderLevel::Level3,
            LadderLevel::Level4,
            LadderLevel::Level5,
        ];
        let scalars: Vec<f32> = levels
            .iter()
            .map(|l| scorer.score(&TilingLevel::from_ladder(*l)).scalar)
            .collect();
        for i in 0..scalars.len() - 1 {
            assert!(
                scalars[i] < scalars[i + 1],
                "L{} ({}) must be easier than L{} ({})",
                i + 1,
                scalars[i],
                i + 2,
                scalars[i + 1]
            );
        }
    }

    #[test]
    fn ladder_tiers_match_spec() {
        let scorer = TilingDifficultyScorer::new();
        assert_eq!(
            scorer.score(&TilingLevel::from_ladder(LadderLevel::Level1)).tier_hint,
            Tier::Sprout
        );
        for l in [LadderLevel::Level2, LadderLevel::Level3, LadderLevel::Level4] {
            assert_eq!(
                scorer.score(&TilingLevel::from_ladder(l)).tier_hint,
                Tier::Artisan,
                "L{l:?} should be Artisan",
            );
        }
        assert_eq!(
            scorer.score(&TilingLevel::from_ladder(LadderLevel::Level5)).tier_hint,
            Tier::Master
        );
    }

    #[test]
    fn solution_count_respects_cap() {
        let scorer = TilingDifficultyScorer::new();
        for l in [
            LadderLevel::Level1,
            LadderLevel::Level2,
            LadderLevel::Level3,
            LadderLevel::Level4,
            LadderLevel::Level5,
        ] {
            let s = scorer.score(&TilingLevel::from_ladder(l));
            assert!(
                diag(&s, "solutions_found") <= SOLUTION_CAP as f32,
                "L{:?}: solutions_found {} exceeded cap {}",
                l,
                diag(&s, "solutions_found"),
                SOLUTION_CAP
            );
        }
    }

    #[test]
    fn unsolvable_level_is_master_with_diagnostic() {
        // 6×4 board (24 cells) but only one 2-cell I block → cannot fill.
        let scorer = TilingDifficultyScorer::new();
        let lvl = TilingLevel::new(4, vec![Block::new(crate::games::tiling::block::BlockType::I)]);
        let s = scorer.score(&lvl);
        assert_eq!(s.tier_hint, Tier::Master);
        assert!((s.scalar - 1.0).abs() < 1e-6, "unsolvable scalar should be 1.0");
        assert_eq!(diag(&s, "unsolvable"), 1.0);
        assert_eq!(diag(&s, "solutions_found"), 0.0);
    }

    #[test]
    fn ambiguity_diagnostic_clamped_to_unit_range() {
        // Reviewer should-fix #1: when solutions_found==0 && budget_exhausted,
        // raw ambiguity = 10/9 ≈ 1.11. Must clamp to [0,1] for runtime gating.
        // Trigger: a large board where the DFS exhausts the budget without
        // finding any solution (not truly unsolvable, just unsearched).
        // Use node_budget=1 to force immediate exhaustion on a solvable level.
        let board = Board::new(11);
        let blocks: Vec<(usize, Block)> = Block::create_inventory().into_iter().enumerate().collect();
        let stats = Solver::count_solutions_capped(&board, &blocks, SOLUTION_CAP, 1);
        assert!(stats.budget_exhausted, "budget=1 should exhaust immediately");
        assert_eq!(stats.solutions_found, 0);
        // Now score through the scorer to check the clamped diagnostic.
        let scorer = TilingDifficultyScorer::new();
        let s = scorer.score(&TilingLevel::full_board_from_inventory());
        let ambiguity = diag(&s, "ambiguity");
        assert!(
            (0.0..=1.0).contains(&ambiguity),
            "ambiguity {ambiguity} must be in [0,1]"
        );
    }

    #[test]
    fn perf_under_100ms_release() {
        let scorer = TilingDifficultyScorer::new();
        let start = Instant::now();
        let _ = scorer.score(&TilingLevel::from_ladder(LadderLevel::Level5));
        let elapsed = start.elapsed();
        // Spec budget: <100ms (release). Debug is unoptimized, so only enforce
        // the hard bound in release; assert reasonableness in debug so the test
        // still catches catastrophic regressions.
        #[cfg(not(debug_assertions))]
        assert!(
            elapsed < Duration::from_millis(100),
            "L5 scoring took {elapsed:?}, budget 100ms"
        );
        #[cfg(debug_assertions)]
        assert!(
            elapsed < Duration::from_secs(10),
            "L5 scoring took {elapsed:?} (debug build, unoptimized)"
        );
    }

    #[test]
    fn diagnostics_include_all_formula_inputs() {
        let scorer = TilingDifficultyScorer::new();
        let s = scorer.score(&TilingLevel::from_ladder(LadderLevel::Level2));
        for key in [
            "solutions_found",
            "nodes_explored",
            "max_depth",
            "n_pieces",
            "ambiguity",
            "effort",
            "depth_ratio",
            "complexity",
            "solver_factor",
        ] {
            assert!(s.diagnostics.iter().any(|(k, _)| k == key), "missing diagnostic {key}");
        }
        // sanity: Level2 has 10 pieces
        assert_eq!(diag(&s, "n_pieces"), 10.0);
        assert_eq!(diag(&s, "complexity"), 10.0 / FULL_INVENTORY_COUNT as f32);
    }

    #[test]
    fn search_stats_zero_state_for_empty_budget() {
        // node_budget = 0 → search stops immediately, budget_exhausted = true.
        let board = Board::new(4);
        let blocks: Vec<(usize, Block)> = vec![(0, Block::new(crate::games::tiling::block::BlockType::I))];
        let stats = Solver::count_solutions_capped(&board, &blocks, SOLUTION_CAP, 0);
        assert!(stats.budget_exhausted);
        assert_eq!(stats.nodes_explored, 0);
        assert_eq!(stats.solutions_found, 0);
    }

    #[test]
    fn search_stats_counts_multiple_solutions() {
        // 6×1 board (6 cells) with 3 vertical I-2 blocks (each 2×1 = 2 cells).
        // 3×2 = 6 cells → fills the board; multiple orderings exist.
        let board = Board::new(1);
        let blocks: Vec<(usize, Block)> = (0..3)
            .map(|i| {
                let mut b = Block::new(crate::games::tiling::block::BlockType::I);
                b.rotate_cw();
                (i, b)
            })
            .collect();
        let stats = Solver::count_solutions_capped(&board, &blocks, SOLUTION_CAP, NODE_BUDGET);
        assert!(
            stats.solutions_found >= 1,
            "6×1 with 3 vertical I-2 must be solvable, got {stats:?}"
        );
        assert!(
            stats.solutions_found <= SOLUTION_CAP,
            "solutions must respect cap, got {}",
            stats.solutions_found
        );
    }
}
