// Difficulty scoring: cross-game trait + shared result type.
//
// Each game implements `DifficultyScorer` for its own level type (declared via
// the associated `Level` type). Scoring runs offline at level-generation time;
// the resulting `DifficultyScore` ships with the level data and the runtime
// only reads it. Phase B games (sudoku, sokoban) add their own impls.
//
// `Tier` is reused from `progression.rs` (Sprout/Artisan/Master = 萌新/匠人/大師).
// The scorer's `tier_hint` recommends a tier for a level; it maps onto the same
// three-tier vocabulary the player selects at play time.

use std::borrow::Cow;

use serde::{Deserialize, Serialize};

use super::progression::Tier;

/// Difficulty score produced by a `DifficultyScorer`.
///
/// `scalar` is the cross-game-comparable value (0.0–1.0); `tier_hint` is the
/// recommended tier; `diagnostics` carries per-game metrics for debugging and
/// runtime gating (e.g. an `unsolvable` flag the runtime checks before showing
/// a level).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DifficultyScore {
    /// 0.0–1.0, cross-game comparable, maps to three tiers.
    pub scalar: f32,
    /// Recommended tier (Sprout = 萌新, Artisan = 匠人, Master = 大師).
    pub tier_hint: Tier,
    /// Per-game diagnostic metrics (e.g. `solutions_found`, `nodes_explored`).
    pub diagnostics: Vec<(Cow<'static, str>, f32)>,
}

/// Difficulty scorer trait. Each game implements this for its own level type.
///
/// Called offline at level generation; the result is serialized into level
/// data. The runtime never calls the scorer — it reads the precomputed score.
///
/// The associated `Level` type is the game-specific level representation
/// (e.g. `TilingLevel`). A unified `core::Level` is not introduced here; each
/// game owns its level structure and binds it via this associated type.
pub trait DifficultyScorer {
    /// Game-specific level input for scoring.
    type Level;

    /// Score a level. Deterministic: the same level always yields the same score.
    fn score(&self, level: &Self::Level) -> DifficultyScore;
}

/// Map a scalar to a tier (spec §2.5; PM-approved for Phase A).
///
/// `< 0.40` → Sprout, `< 0.70` → Artisan, `≥ 0.70` → Master.
/// Thresholds will be recalibrated once ≥20 levels exist (Phase B).
/// Non-finite (NaN/±Inf) → Master (conservative: treat as hardest).
pub fn tier_from_scalar(scalar: f32) -> Tier {
    if !scalar.is_finite() {
        Tier::Master
    } else if scalar < TIER_SPROUT_MAX {
        Tier::Sprout
    } else if scalar < TIER_ARTISAN_MAX {
        Tier::Artisan
    } else {
        Tier::Master
    }
}

/// Scalar upper bound for `Tier::Sprout` (萌新).
pub const TIER_SPROUT_MAX: f32 = 0.40;
/// Scalar upper bound for `Tier::Artisan` (匠人). At or above this is Master.
pub const TIER_ARTISAN_MAX: f32 = 0.70;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tier_boundaries() {
        assert_eq!(tier_from_scalar(0.0), Tier::Sprout);
        assert_eq!(tier_from_scalar(0.39), Tier::Sprout);
        assert_eq!(tier_from_scalar(0.40), Tier::Artisan);
        assert_eq!(tier_from_scalar(0.69), Tier::Artisan);
        assert_eq!(tier_from_scalar(0.70), Tier::Master);
        assert_eq!(tier_from_scalar(1.0), Tier::Master);
    }

    #[test]
    fn tier_non_finite_is_master() {
        assert_eq!(tier_from_scalar(f32::NAN), Tier::Master);
        assert_eq!(tier_from_scalar(f32::INFINITY), Tier::Master);
        assert_eq!(tier_from_scalar(f32::NEG_INFINITY), Tier::Master);
    }

    #[test]
    fn score_round_trips_through_serde_json() {
        let score = DifficultyScore {
            scalar: 0.55,
            tier_hint: Tier::Artisan,
            diagnostics: vec![(Cow::Borrowed("solutions_found"), 10.0)],
        };
        let json = serde_json::to_string(&score).expect("serialize");
        let back: DifficultyScore = serde_json::from_str(&json).expect("deserialize");
        assert!((back.scalar - 0.55).abs() < 1e-6);
        assert_eq!(back.tier_hint, Tier::Artisan);
        assert_eq!(back.diagnostics[0].0, "solutions_found");
    }
}
