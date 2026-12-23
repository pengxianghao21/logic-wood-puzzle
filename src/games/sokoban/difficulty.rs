// Sokoban difficulty scorer implementing `crate::core::DifficultyScorer`.
//
// Scores a Sokoban `Level` deterministically from its BFS `par()` step budget,
// box/goal count, and walkable board area into a cross-game `[0.0, 1.0]`
// scalar and `Tier` recommendation (`Sprout` / `Artisan` / `Master`).

use std::borrow::Cow;

use crate::core::difficulty::{tier_from_scalar, DifficultyScore, DifficultyScorer};
use crate::core::Tier;

use super::level::{Cell, Level};

/// Par-step normalization ceiling (`par >= 45` saturates `par_factor` to `1.0`).
const PAR_NORM: f32 = 45.0;
/// Box-count normalization ceiling (`boxes >= 6` saturates `box_factor` to `1.0`).
const BOX_NORM: f32 = 6.0;
/// Walkable-cell normalization ceiling (`walkable >= 64` saturates `board_factor` to `1.0`).
const WALKABLE_NORM: f32 = 64.0;

/// Sokoban difficulty scorer. Stateless and deterministic.
#[derive(Clone, Copy, Debug, Default)]
pub struct SokobanDifficultyScorer;

impl SokobanDifficultyScorer {
    /// Construct a new Sokoban difficulty scorer.
    pub fn new() -> Self {
        Self
    }
}

impl DifficultyScorer for SokobanDifficultyScorer {
    type Level = Level;

    fn score(&self, level: &Level) -> DifficultyScore {
        let n_boxes = level.boxes.len();
        let board_area = level.width * level.height;
        let mut walkable_cells = 0usize;
        let mut goal_count = 0usize;

        for row in &level.grid {
            for &cell in row {
                match cell {
                    Cell::Wall => {}
                    Cell::Floor => walkable_cells += 1,
                    Cell::Goal => {
                        walkable_cells += 1;
                        goal_count += 1;
                    }
                }
            }
        }

        let mut diagnostics: Vec<(Cow<'static, str>, f32)> = vec![
            (Cow::Borrowed("box_count"), n_boxes as f32),
            (Cow::Borrowed("goal_count"), goal_count as f32),
            (Cow::Borrowed("board_area"), board_area as f32),
            (Cow::Borrowed("walkable_cells"), walkable_cells as f32),
        ];

        let Some(par) = level.par() else {
            diagnostics.push((Cow::Borrowed("unsolvable"), 1.0));
            return DifficultyScore {
                scalar: 1.0,
                tier_hint: Tier::Master,
                diagnostics,
            };
        };

        let par_factor = (par as f32 / PAR_NORM).clamp(0.0, 1.0);
        let box_factor = (n_boxes as f32 / BOX_NORM).clamp(0.0, 1.0);
        let board_factor = (walkable_cells as f32 / WALKABLE_NORM).clamp(0.0, 1.0);
        let scalar = (0.50 * par_factor + 0.35 * box_factor + 0.15 * board_factor).clamp(0.0, 1.0);

        diagnostics.push((Cow::Borrowed("par"), par as f32));
        diagnostics.push((Cow::Borrowed("par_factor"), par_factor));
        diagnostics.push((Cow::Borrowed("box_factor"), box_factor));
        diagnostics.push((Cow::Borrowed("board_factor"), board_factor));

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
    use crate::games::sokoban::level::{find, library, parse_xsb, Difficulty};

    fn diag(score: &DifficultyScore, key: &str) -> f32 {
        score
            .diagnostics
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| *v)
            .unwrap_or_else(|| panic!("missing diagnostic {key}"))
    }

    #[test]
    fn scorer_is_deterministic() {
        let scorer = SokobanDifficultyScorer::new();
        let level = find("sokoban_beginner_3").expect("beginner 3 exists");
        let a = scorer.score(&level);
        let b = scorer.score(&level);
        assert_eq!(a.scalar, b.scalar);
        assert_eq!(a.tier_hint, b.tier_hint);
        assert_eq!(a.diagnostics, b.diagnostics);
    }

    #[test]
    fn all_shipped_levels_score_cleanly_with_monotonic_chapter_progression() {
        let scorer = SokobanDifficultyScorer::new();
        let lib = library();
        assert_eq!(lib.len(), 54);

        let mut intro_scores = Vec::new();
        let mut beginner_scores = Vec::new();
        let mut intermediate_scores = Vec::new();
        let mut advanced_scores = Vec::new();

        for level in &lib {
            let s = scorer.score(level);
            assert!(
                s.scalar.is_finite() && (0.0..=1.0).contains(&s.scalar),
                "level {} produced invalid scalar {}",
                level.key,
                s.scalar
            );
            assert!(
                s.scalar > 0.0,
                "solvable non-trivial level {} must have positive scalar",
                level.key
            );
            assert_eq!(s.tier_hint, tier_from_scalar(s.scalar));
            assert_eq!(diag(&s, "box_count"), level.boxes.len() as f32);
            assert_eq!(diag(&s, "par"), level.par().unwrap() as f32);

            match level.difficulty {
                Difficulty::Intro => intro_scores.push(s.scalar),
                Difficulty::Beginner => beginner_scores.push(s.scalar),
                Difficulty::Intermediate => intermediate_scores.push(s.scalar),
                Difficulty::Advanced => advanced_scores.push(s.scalar),
            }
        }

        assert_eq!(intro_scores.len(), 12);
        assert_eq!(beginner_scores.len(), 14);
        assert_eq!(intermediate_scores.len(), 14);
        assert_eq!(advanced_scores.len(), 14);

        let avg = |v: &[f32]| v.iter().sum::<f32>() / v.len() as f32;
        let intro_avg = avg(&intro_scores);
        let beginner_avg = avg(&beginner_scores);
        let intermediate_avg = avg(&intermediate_scores);
        let advanced_avg = avg(&advanced_scores);

        assert!(
            intro_avg < beginner_avg && beginner_avg < intermediate_avg && intermediate_avg < advanced_avg,
            "chapter averages must be strictly monotonic: Intro={intro_avg:.3}, Beginner={beginner_avg:.3}, Intermediate={intermediate_avg:.3}, Advanced={advanced_avg:.3}"
        );
    }

    #[test]
    fn simple_intro_is_sprout_and_unsolvable_is_master() {
        let scorer = SokobanDifficultyScorer::new();
        let intro1 = find("sokoban_intro_1").expect("intro 1 exists");
        let s1 = scorer.score(&intro1);
        assert_eq!(s1.tier_hint, Tier::Sprout);

        // Unsolvable level: box stuck against a corner with no goal.
        let dead_xsb = "#####\n#   #\n#$  #\n#@ .#\n#####";
        let dead_lvl = parse_xsb("dead", "Dead", Difficulty::Intro, dead_xsb).expect("parses");
        let s_dead = scorer.score(&dead_lvl);
        assert_eq!(s_dead.tier_hint, Tier::Master);
        assert!((s_dead.scalar - 1.0).abs() < 1e-6);
        assert_eq!(diag(&s_dead, "unsolvable"), 1.0);
    }

    #[test]
    fn more_boxes_and_longer_par_increase_score() {
        let scorer = SokobanDifficultyScorer::new();
        let easy = find("sokoban_intro_3").expect("intro 3 exists");
        let harder = find("sokoban_beginner_6").expect("beginner 6 exists");
        let s_easy = scorer.score(&easy);
        let s_harder = scorer.score(&harder);
        assert!(
            s_easy.scalar < s_harder.scalar,
            "intro 3 ({}) must score lower than beginner 6 ({})",
            s_easy.scalar,
            s_harder.scalar
        );
    }
}
