// Deterministic difficulty scorer for Wood Sudoku (`crate::core::DifficultyScorer`).
//
// Combines grid size factor, empty-cell ratio, average MRV branching/candidate
// freedom, and log-normalized MRV solver node count into a cross-game
// `[0.0, 1.0]` scalar and `Tier` recommendation (`Sprout` / `Artisan` / `Master`).

use std::borrow::Cow;

use crate::core::difficulty::{tier_from_scalar, DifficultyScore, DifficultyScorer};
use crate::core::Tier;

use super::board::SudokuSize;
use super::level::SudokuLevel;
use super::solver::analyze_puzzle;

/// Log-normalization ceiling for MRV search nodes (`nodes >= 400` saturates to `1.0`).
const NODE_NORM_CEILING: f32 = 400.0;

/// Stateless deterministic difficulty scorer for Wood Sudoku levels.
#[derive(Clone, Copy, Debug, Default)]
pub struct SudokuDifficultyScorer;

impl SudokuDifficultyScorer {
    /// Construct a new Sudoku difficulty scorer.
    pub fn new() -> Self {
        Self
    }
}

impl DifficultyScorer for SudokuDifficultyScorer {
    type Level = SudokuLevel;

    fn score(&self, level: &SudokuLevel) -> DifficultyScore {
        let dim = level.size.dim();
        let total_cells = level.size.cell_count();
        let clue_count = level.clue_count();
        let empty_count = total_cells.saturating_sub(clue_count);
        let empty_ratio = if total_cells > 0 {
            (empty_count as f32 / total_cells as f32).clamp(0.0, 1.0)
        } else {
            0.0
        };

        let metrics = analyze_puzzle(level.size, &level.clues, 2);

        let mut diagnostics: Vec<(Cow<'static, str>, f32)> = vec![
            (Cow::Borrowed("dim"), dim as f32),
            (Cow::Borrowed("clue_count"), clue_count as f32),
            (Cow::Borrowed("empty_count"), empty_count as f32),
            (Cow::Borrowed("empty_ratio"), empty_ratio),
            (Cow::Borrowed("solutions_found"), metrics.solutions_found as f32),
            (Cow::Borrowed("nodes_explored"), metrics.nodes_explored as f32),
            (Cow::Borrowed("avg_mrv_branching"), metrics.avg_mrv_branching),
            (Cow::Borrowed("initial_avg_candidates"), metrics.initial_avg_candidates),
        ];

        if metrics.solutions_found == 0 {
            diagnostics.push((Cow::Borrowed("unsolvable"), 1.0));
            return DifficultyScore {
                scalar: 1.0,
                tier_hint: Tier::Master,
                diagnostics,
            };
        }

        let size_factor = match level.size {
            SudokuSize::Mini4x4 => 0.05,
            SudokuSize::Mid6x6 => 0.48,
            SudokuSize::Classic9x9 => 0.90,
        };

        // Combine solver MRV branching (>= 1.0) with initial candidate freedom.
        let init_cand_norm = (metrics.initial_avg_candidates / dim as f32).clamp(0.0, 1.0);
        let mrv_extra = ((metrics.avg_mrv_branching - 1.0).max(0.0) / 1.5).clamp(0.0, 1.0);
        let branch_factor = (0.60 * init_cand_norm + 0.40 * mrv_extra).clamp(0.0, 1.0);

        let node_factor = ((metrics.nodes_explored as f32).ln_1p() / NODE_NORM_CEILING.ln_1p()).clamp(0.0, 1.0);

        let scalar =
            (0.50 * size_factor + 0.20 * empty_ratio + 0.15 * branch_factor + 0.15 * node_factor).clamp(0.0, 1.0);

        diagnostics.push((Cow::Borrowed("size_factor"), size_factor));
        diagnostics.push((Cow::Borrowed("branch_factor"), branch_factor));
        diagnostics.push((Cow::Borrowed("node_factor"), node_factor));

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
    use crate::games::sudoku::level::{find, library};

    #[test]
    fn scorer_is_deterministic() {
        let scorer = SudokuDifficultyScorer::new();
        let lvl = find("sudoku_6x6_3").expect("exists");
        let a = scorer.score(&lvl);
        let b = scorer.score(&lvl);
        assert_eq!(a.scalar, b.scalar);
        assert_eq!(a.tier_hint, b.tier_hint);
        assert_eq!(a.diagnostics, b.diagnostics);
    }

    #[test]
    fn shipped_levels_have_strictly_monotonic_size_averages() {
        let scorer = SudokuDifficultyScorer::new();
        let lib = library();
        assert_eq!(lib.len(), 18);

        let mut s4 = Vec::new();
        let mut s6 = Vec::new();
        let mut s9 = Vec::new();

        for lvl in &lib {
            let score = scorer.score(lvl);
            assert!(
                score.scalar.is_finite() && (0.0..=1.0).contains(&score.scalar),
                "level {} produced invalid scalar {}",
                lvl.key,
                score.scalar
            );
            assert_eq!(score.tier_hint, tier_from_scalar(score.scalar));
            match lvl.size {
                SudokuSize::Mini4x4 => s4.push(score.scalar),
                SudokuSize::Mid6x6 => s6.push(score.scalar),
                SudokuSize::Classic9x9 => s9.push(score.scalar),
            }
        }

        let avg = |v: &[f32]| v.iter().sum::<f32>() / v.len() as f32;
        let avg4 = avg(&s4);
        let avg6 = avg(&s6);
        let avg9 = avg(&s9);

        assert!(
            avg4 < avg6 && avg6 < avg9,
            "averages must be strictly monotonic: 4x4={avg4:.3}, 6x6={avg6:.3}, 9x9={avg9:.3}"
        );
    }

    #[test]
    fn unsolvable_level_reports_master_and_diagnostic() {
        let scorer = SudokuDifficultyScorer::new();
        let mut bad = find("sudoku_4x4_1").expect("exists");
        bad.clues[0] = 1;
        bad.clues[1] = 1;
        let score = scorer.score(&bad);
        assert_eq!(score.tier_hint, Tier::Master);
        assert!((score.scalar - 1.0).abs() < 1e-6);
        assert!(score.diagnostics.iter().any(|(k, v)| k == "unsolvable" && *v == 1.0));
    }
}
