// Memory Match difficulty scorer — implements `crate::core::DifficultyScorer`
// for `MemoryDifficulty`.
//
// Scores each difficulty deterministically in `[0.0, 1.0]` from its real
// gameplay parameters:
//
//   pair_space        = C(cards, 2) / C(MAX_CARDS, 2)    (weight 0.50)
//   preview_pressure  = 1 - preview_secs / MAX_PREVIEW   (weight 0.15)
//   mismatch_pressure = 1 - mismatch_secs / MAX_MISMATCH (weight 0.20)
//   hint_scarcity     = 1 - min(hint_limit, pairs)/pairs (weight 0.15; 0 if unlimited)
//
// Calibrated tier mapping via `core::difficulty::tier_from_scalar`:
//   Beginner (~0.08) -> Tier::Sprout
//   Easy     (~0.31) -> Tier::Sprout
//   Medium   (~0.66) -> Tier::Artisan
//   Hard     (~0.89) -> Tier::Master

use std::borrow::Cow;

use crate::core::difficulty::{tier_from_scalar, DifficultyScore, DifficultyScorer};

use super::state::MemoryDifficulty;

/// Maximum card count across built-in Memory Match difficulties (Hard: 5×6 = 30 cards).
const MAX_CARDS: f32 = 30.0;
/// Maximum initial full-board preview duration across built-in difficulties (Beginner: 2.0s).
const MAX_PREVIEW_SECS: f32 = 2.0;
/// Maximum mismatch viewing window across built-in difficulties (Beginner: 1.5s).
const MAX_MISMATCH_SECS: f32 = 1.5;

/// Stateless difficulty scorer for Memory Match levels.
#[derive(Clone, Copy, Debug, Default)]
pub struct MemoryDifficultyScorer;

impl MemoryDifficultyScorer {
    /// Create a new `MemoryDifficultyScorer`.
    pub fn new() -> Self {
        Self
    }
}

impl DifficultyScorer for MemoryDifficultyScorer {
    type Level = MemoryDifficulty;

    fn score(&self, level: &Self::Level) -> DifficultyScore {
        let (rows, cols) = level.grid();
        let cards = (rows * cols) as f32;
        let pairs = level.pairs();
        let preview_secs = level.preview_secs() as f32;
        let mismatch_show_secs = level.mismatch_show_secs() as f32;
        let par_secs = level.par_secs() as f32;
        let hint_limit = level.hint_limit();

        // Combinatorial pair search space C(cards, 2) normalized against Hard (30 cards).
        let pair_space = ((cards * (cards - 1.0)) / (MAX_CARDS * (MAX_CARDS - 1.0))).clamp(0.0, 1.0);

        // Cognitive pressure from shorter/absent initial preview and mismatch encoding windows.
        let preview_pressure = (1.0 - (preview_secs / MAX_PREVIEW_SECS).clamp(0.0, 1.0)).clamp(0.0, 1.0);
        let mismatch_pressure = (1.0 - (mismatch_show_secs / MAX_MISMATCH_SECS).clamp(0.0, 1.0)).clamp(0.0, 1.0);

        // Scarcity of allowed hints relative to the number of pairs to match.
        let hint_scarcity = if hint_limit == usize::MAX || pairs == 0 {
            0.0
        } else {
            (1.0 - (hint_limit as f32 / pairs as f32).clamp(0.0, 1.0)).clamp(0.0, 1.0)
        };

        let scalar = (0.50 * pair_space + 0.15 * preview_pressure + 0.20 * mismatch_pressure + 0.15 * hint_scarcity)
            .clamp(0.0, 1.0);

        let diagnostics: Vec<(Cow<'static, str>, f32)> = vec![
            (Cow::Borrowed("pairs"), pairs as f32),
            (Cow::Borrowed("cards"), cards),
            (Cow::Borrowed("preview_secs"), preview_secs),
            (Cow::Borrowed("mismatch_show_secs"), mismatch_show_secs),
            (Cow::Borrowed("par_secs"), par_secs),
            (Cow::Borrowed("pair_space"), pair_space),
            (Cow::Borrowed("preview_pressure"), preview_pressure),
            (Cow::Borrowed("mismatch_pressure"), mismatch_pressure),
            (Cow::Borrowed("hint_scarcity"), hint_scarcity),
        ];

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
    use crate::core::Tier;

    const ALL_DIFFICULTIES: [MemoryDifficulty; 4] = [
        MemoryDifficulty::Beginner,
        MemoryDifficulty::Easy,
        MemoryDifficulty::Medium,
        MemoryDifficulty::Hard,
    ];

    fn diag(score: &DifficultyScore, key: &str) -> f32 {
        score
            .diagnostics
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| *v)
            .unwrap_or_else(|| panic!("missing diagnostic {key}"))
    }

    #[test]
    fn scoring_is_deterministic_and_bounded() {
        let scorer = MemoryDifficultyScorer::new();
        for diff in ALL_DIFFICULTIES {
            let a = scorer.score(&diff);
            let b = scorer.score(&diff);
            assert_eq!(a.scalar, b.scalar);
            assert_eq!(a.tier_hint, b.tier_hint);
            assert_eq!(a.diagnostics, b.diagnostics);
            assert!(a.scalar.is_finite(), "{diff:?} scalar must be finite");
            assert!(
                (0.0..=1.0).contains(&a.scalar),
                "{diff:?} scalar {} must lie in [0.0, 1.0]",
                a.scalar
            );
            assert_eq!(a.tier_hint, tier_from_scalar(a.scalar));
        }
    }

    #[test]
    fn difficulties_are_strictly_monotonic() {
        let scorer = MemoryDifficultyScorer::new();
        let scores: Vec<f32> = ALL_DIFFICULTIES.iter().map(|d| scorer.score(d).scalar).collect();
        for i in 0..(scores.len() - 1) {
            assert!(
                scores[i] < scores[i + 1],
                "{:?} ({}) must score strictly lower than {:?} ({})",
                ALL_DIFFICULTIES[i],
                scores[i],
                ALL_DIFFICULTIES[i + 1],
                scores[i + 1]
            );
        }
    }

    #[test]
    fn tier_mapping_is_calibrated_across_all_tiers() {
        let scorer = MemoryDifficultyScorer::new();
        assert_eq!(scorer.score(&MemoryDifficulty::Beginner).tier_hint, Tier::Sprout);
        assert_eq!(scorer.score(&MemoryDifficulty::Easy).tier_hint, Tier::Sprout);
        assert_eq!(scorer.score(&MemoryDifficulty::Medium).tier_hint, Tier::Artisan);
        assert_eq!(scorer.score(&MemoryDifficulty::Hard).tier_hint, Tier::Master);
    }

    #[test]
    fn diagnostics_include_all_formula_inputs() {
        let scorer = MemoryDifficultyScorer::new();
        let score = scorer.score(&MemoryDifficulty::Medium);
        for key in [
            "pairs",
            "cards",
            "preview_secs",
            "mismatch_show_secs",
            "par_secs",
            "pair_space",
            "preview_pressure",
            "mismatch_pressure",
            "hint_scarcity",
        ] {
            assert!(
                score.diagnostics.iter().any(|(k, _)| k == key),
                "missing diagnostic {key}"
            );
        }
        assert_eq!(diag(&score, "pairs"), 12.0);
        assert_eq!(diag(&score, "cards"), 24.0);
        assert_eq!(diag(&score, "preview_pressure"), 1.0);
        assert!((diag(&score, "hint_scarcity") - 0.75).abs() < 1e-6);

        // Beginner unlimited hints yields 0.0 hint_scarcity.
        let beginner = scorer.score(&MemoryDifficulty::Beginner);
        assert_eq!(diag(&beginner, "hint_scarcity"), 0.0);
        assert_eq!(diag(&beginner, "preview_pressure"), 0.0);
        assert_eq!(diag(&beginner, "mismatch_pressure"), 0.0);
    }

    #[test]
    fn difficulty_score_round_trips_through_json() {
        let scorer = MemoryDifficultyScorer::new();
        let score = scorer.score(&MemoryDifficulty::Hard);
        let json = serde_json::to_string(&score).expect("serialize DifficultyScore");
        let parsed: DifficultyScore = serde_json::from_str(&json).expect("deserialize DifficultyScore");
        assert!((parsed.scalar - score.scalar).abs() < 1e-6);
        assert_eq!(parsed.tier_hint, score.tier_hint);
        assert_eq!(parsed.diagnostics.len(), score.diagnostics.len());
    }
}
