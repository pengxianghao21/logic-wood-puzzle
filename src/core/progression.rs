// Progression primitives and the single completion entry point (ProgressionSink).
//
// `Tier`, `HintLevel`, `CompletionReport`, and `MetaDelta` are core-level types
// so the `ProgressionSink` trait (implemented by `MetaState`, called by games)
// can reference them without a circular core→meta dependency. The pure logic
// (`star_from_hint_max`, `tier_multiplier`, `hint_cost`, `resolve_hint`) lives
// here too: game-agnostic, fully unit-testable, no state.

use serde::{Deserialize, Serialize};

/// Hint tier. Unified across all games (LOG-9 §3.1, 07-04 delta 对账点 1).
/// L4 = auto-solve (system places every block); the game's own hint enum, if it
/// lacks L4, maps its tiers onto L1/L2/L3 and uses `auto_solved` → L4.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum HintLevel {
    /// Nudge (light highlight).
    L1,
    /// Direction (reveal one placement).
    L2,
    /// Exact (place one block / match one pair directly).
    L3,
    /// Auto-solve (play the full solution). Always 0★.
    L4,
}

/// Difficulty tier chosen per level. Drives Master no-spoiler challenge mode
/// (L3/L4 disabled) and deadlock-nudge threshold; hints are always free under
/// Craft Meta (v0.3). Not persisted in `Profile` (stars are cross-tier best).
/// Also reused as the `tier_hint` of a `DifficultyScore` (LOG-7), so it
/// serializes for offline level-data persistence.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Tier {
    /// 萌新: all hints free, short deadlock nudge (15s). Default tier.
    #[default]
    Sprout,
    /// 匠人: all hints free, standard deadlock nudge (30s).
    Artisan,
    /// 大师: optional no-spoiler challenge mode (L1/L2 free, L3/L4 disabled, no idle nudge).
    Master,
}

/// A game's completion report, fed into `ProgressionSink::complete_level`.
/// Carries everything the meta layer needs to award coins/stars/exp (LOG-9 §9).
#[derive(Clone, Debug)]
pub struct CompletionReport {
    pub level_key: String,
    pub elapsed_secs: f64,
    /// L1+L2+L3 total uses this clear (L4 not counted — it is a distinct action).
    pub hint_count: u32,
    /// Highest hint used this clear. `None` = zero hints (3★); `Some(L4)` =
    /// auto-solve clear (0★, no reward).
    pub hint_max: Option<HintLevel>,
    pub tier: Tier,
}

/// Result of `complete_level`, returned to the UI for completion ceremony feedback.
/// Primitives + IDs only — no meta-layer types, so the trait stays clean.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MetaDelta {
    /// Legacy coin delta (kept compiling for Wave 1 compatibility).
    pub coins_earned: u32,
    /// Legacy EXP delta (kept compiling for Wave 1 compatibility).
    pub exp_gained: u32,
    /// Stars earned on this clear (`0..=3`, from `star_from_hint_max`).
    pub new_stars: u8,
    /// Player's previous best stars for this level prior to this clear (`0..=3`).
    pub prev_stars: u8,
    /// Whether legacy level incremented (kept compiling for Wave 1 compatibility).
    pub leveled_up: bool,
    /// World map region IDs unlocked by `(level, stars)`.
    pub unlocked_region_ids: Vec<u32>,
    /// True iff `new_stars > prev_stars` (best star record improved).
    pub best_stars_improved: bool,
    /// True iff this clear added a brand-new stamp to `Profile::cleared`.
    pub is_new_stamp: bool,
    /// Total Workshop Stamp Album count after this clear (`Profile::total_stamps()`).
    pub total_stamps: usize,
    /// Newly unlocked tabletop craft material ID when crossing a stamp milestone
    /// (e.g. `"sage_felt"` at 6 stamps, `"honey_cedar"` at 12 stamps), if any.
    pub unlocked_material: Option<String>,
}

/// Single entry point for recording a level completion (LOG-9 §9). Implemented
/// by `MetaState`; replaces the old two-site `record_completion` duplication.
pub trait ProgressionSink {
    fn complete_level(&mut self, report: CompletionReport) -> MetaDelta;
}

/// Star rating from the highest hint used (LOG-9 §3.1, unified across games).
pub fn star_from_hint_max(h: Option<HintLevel>) -> u8 {
    match h {
        None => 3,
        Some(HintLevel::L1) | Some(HintLevel::L2) => 2,
        Some(HintLevel::L3) => 1,
        Some(HintLevel::L4) => 0,
    }
}

/// Earn multiplier for a tier (LOG-9 §2.1). Applies to earning, never to cost.
pub fn tier_multiplier(tier: Tier) -> f64 {
    match tier {
        Tier::Sprout | Tier::Artisan => 1.0,
        Tier::Master => 1.5,
    }
}

/// Idle seconds before a behavioral deadlock nudge fires (LOG-8 §3.2).
/// `None` = never (Master: hardcore players decide for themselves).
pub fn deadlock_threshold(tier: Tier) -> Option<f64> {
    match tier {
        Tier::Sprout => Some(15.0),
        Tier::Artisan => Some(30.0),
        Tier::Master => None,
    }
}

/// Round a coin base by the tier multiplier (round-half-up, player-friendly).
/// The only fractional case is Master ×1.5 on an odd base (e.g. 3 → 5).
pub fn apply_tier_mult(base: u32, tier: Tier) -> u32 {
    ((base as f64) * tier_multiplier(tier)).round() as u32
}

/// Hint cost for a level+tier under Craft Meta (v0.3).
///
/// Hints are NEVER coin-gated: every enabled hint costs `Some(0)`.
/// `None` = disabled at this tier (`Tier::Master` L3/L4 optional no-spoiler
/// challenge mode).
pub fn hint_cost(level: HintLevel, tier: Tier) -> Option<u32> {
    match (level, tier) {
        (HintLevel::L3 | HintLevel::L4, Tier::Master) => None,
        _ => Some(0),
    }
}

/// Resolve a hint request against difficulty tier under Craft Meta (v0.3).
///
/// Hints are always free and NEVER downgrade for coins:
/// - `Tier::Sprout` and `Tier::Artisan`: L1, L2, L3, and L4 all resolve to
///   `Some(requested)` at 0 cost regardless of `_coins`.
/// - `Tier::Master`: L1 and L2 resolve to `Some(requested)` at 0 cost, while
///   L3 and L4 return `None` (disabled no-spoiler challenge mode).
pub fn resolve_hint(requested: HintLevel, tier: Tier, _coins: u32) -> Option<HintLevel> {
    match (requested, tier) {
        (HintLevel::L3 | HintLevel::L4, Tier::Master) => None,
        _ => Some(requested),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn star_from_hint_max_table() {
        assert_eq!(star_from_hint_max(None), 3);
        assert_eq!(star_from_hint_max(Some(HintLevel::L1)), 2);
        assert_eq!(star_from_hint_max(Some(HintLevel::L2)), 2);
        assert_eq!(star_from_hint_max(Some(HintLevel::L3)), 1);
        assert_eq!(star_from_hint_max(Some(HintLevel::L4)), 0);
    }

    #[test]
    fn tier_multiplier_values() {
        assert_eq!(tier_multiplier(Tier::Sprout), 1.0);
        assert_eq!(tier_multiplier(Tier::Artisan), 1.0);
        assert_eq!(tier_multiplier(Tier::Master), 1.5);
    }

    #[test]
    fn deadlock_threshold_by_tier() {
        assert_eq!(deadlock_threshold(Tier::Sprout), Some(15.0));
        assert_eq!(deadlock_threshold(Tier::Artisan), Some(30.0));
        assert_eq!(deadlock_threshold(Tier::Master), None);
    }

    #[test]
    fn apply_tier_mult_rounds_half_up() {
        // Master ×1.5: odd base rounds up (3 → 4.5 → 5).
        assert_eq!(apply_tier_mult(3, Tier::Master), 5);
        // Even base is exact (2 → 3).
        assert_eq!(apply_tier_mult(2, Tier::Master), 3);
        // Non-master: identity.
        assert_eq!(apply_tier_mult(3, Tier::Sprout), 3);
        assert_eq!(apply_tier_mult(3, Tier::Artisan), 3);
        assert_eq!(apply_tier_mult(0, Tier::Master), 0);
    }

    #[test]
    fn hint_cost_full_table_free_craft_meta() {
        // Under Craft Meta, hints are never coin-gated: all enabled hints cost 0.
        for t in [Tier::Sprout, Tier::Artisan, Tier::Master] {
            assert_eq!(hint_cost(HintLevel::L1, t), Some(0));
            assert_eq!(hint_cost(HintLevel::L2, t), Some(0));
        }
        // L3/L4: free on Sprout/Artisan, disabled (None) on Master no-spoiler mode.
        for l in [HintLevel::L3, HintLevel::L4] {
            assert_eq!(hint_cost(l, Tier::Sprout), Some(0));
            assert_eq!(hint_cost(l, Tier::Artisan), Some(0));
            assert_eq!(hint_cost(l, Tier::Master), None);
        }
    }

    #[test]
    fn resolve_l4_master_disabled_elsewhere_free() {
        assert_eq!(resolve_hint(HintLevel::L4, Tier::Master, 100), None);
        assert_eq!(resolve_hint(HintLevel::L4, Tier::Artisan, 0), Some(HintLevel::L4));
        assert_eq!(resolve_hint(HintLevel::L4, Tier::Sprout, 0), Some(HintLevel::L4));
    }

    #[test]
    fn resolve_artisan_never_downgrades_for_coins() {
        for coins in [0, 1, 2, 3, 100] {
            for l in [HintLevel::L1, HintLevel::L2, HintLevel::L3, HintLevel::L4] {
                assert_eq!(resolve_hint(l, Tier::Artisan, coins), Some(l));
            }
        }
    }

    #[test]
    fn resolve_master_disables_l3_and_l4_and_keeps_l1_l2_free() {
        for coins in [0, 1, 100] {
            assert_eq!(resolve_hint(HintLevel::L1, Tier::Master, coins), Some(HintLevel::L1));
            assert_eq!(resolve_hint(HintLevel::L2, Tier::Master, coins), Some(HintLevel::L2));
            assert_eq!(resolve_hint(HintLevel::L3, Tier::Master, coins), None);
            assert_eq!(resolve_hint(HintLevel::L4, Tier::Master, coins), None);
        }
    }

    #[test]
    fn resolve_sprout_everything_free() {
        for l in [HintLevel::L1, HintLevel::L2, HintLevel::L3, HintLevel::L4] {
            assert_eq!(resolve_hint(l, Tier::Sprout, 0), Some(l));
        }
    }

    #[test]
    fn resolve_l1_always_available() {
        // L1 is free on every tier, even at 0 balance.
        for t in [Tier::Sprout, Tier::Artisan, Tier::Master] {
            assert_eq!(resolve_hint(HintLevel::L1, t, 0), Some(HintLevel::L1));
        }
    }

    // Full difficulty × hint × balance combination matrix under Craft Meta (v0.3).
    // 3 tiers (Sprout/Artisan/Master) × 4 hint levels (L1/L2/L3/L4) × 3 balance
    // states (sufficient/low/zero) = 36 combos. Pins the Craft Meta contract:
    //   - Free hints: every resolved hint has cost == 0 regardless of balance.
    //   - No coin-gating: Sprout/Artisan L1..L4 and Master L1..L2 never downgrade.
    //   - No-spoiler challenge: Master L3/L4 always return None (disabled).
    #[test]
    fn hint_matrix_covers_all_36_combos() {
        const SUFFICIENT: u32 = 5;
        const LOW: u32 = 2;
        const ZERO: u32 = 0;

        // (tier, requested, balance) -> (expected_resolved, expected_cost)
        let cases: &[(Tier, HintLevel, u32, Option<HintLevel>, u32)] = &[
            // --- Sprout: all hints free, never downgraded ---
            (Tier::Sprout, HintLevel::L1, SUFFICIENT, Some(HintLevel::L1), 0),
            (Tier::Sprout, HintLevel::L1, LOW, Some(HintLevel::L1), 0),
            (Tier::Sprout, HintLevel::L1, ZERO, Some(HintLevel::L1), 0),
            (Tier::Sprout, HintLevel::L2, SUFFICIENT, Some(HintLevel::L2), 0),
            (Tier::Sprout, HintLevel::L2, LOW, Some(HintLevel::L2), 0),
            (Tier::Sprout, HintLevel::L2, ZERO, Some(HintLevel::L2), 0),
            (Tier::Sprout, HintLevel::L3, SUFFICIENT, Some(HintLevel::L3), 0),
            (Tier::Sprout, HintLevel::L3, LOW, Some(HintLevel::L3), 0),
            (Tier::Sprout, HintLevel::L3, ZERO, Some(HintLevel::L3), 0),
            (Tier::Sprout, HintLevel::L4, SUFFICIENT, Some(HintLevel::L4), 0),
            (Tier::Sprout, HintLevel::L4, LOW, Some(HintLevel::L4), 0),
            (Tier::Sprout, HintLevel::L4, ZERO, Some(HintLevel::L4), 0),
            // --- Artisan: all hints free, never coin-gated or downgraded ---
            (Tier::Artisan, HintLevel::L1, SUFFICIENT, Some(HintLevel::L1), 0),
            (Tier::Artisan, HintLevel::L1, LOW, Some(HintLevel::L1), 0),
            (Tier::Artisan, HintLevel::L1, ZERO, Some(HintLevel::L1), 0),
            (Tier::Artisan, HintLevel::L2, SUFFICIENT, Some(HintLevel::L2), 0),
            (Tier::Artisan, HintLevel::L2, LOW, Some(HintLevel::L2), 0),
            (Tier::Artisan, HintLevel::L2, ZERO, Some(HintLevel::L2), 0),
            (Tier::Artisan, HintLevel::L3, SUFFICIENT, Some(HintLevel::L3), 0),
            (Tier::Artisan, HintLevel::L3, LOW, Some(HintLevel::L3), 0),
            (Tier::Artisan, HintLevel::L3, ZERO, Some(HintLevel::L3), 0),
            (Tier::Artisan, HintLevel::L4, SUFFICIENT, Some(HintLevel::L4), 0),
            (Tier::Artisan, HintLevel::L4, LOW, Some(HintLevel::L4), 0),
            (Tier::Artisan, HintLevel::L4, ZERO, Some(HintLevel::L4), 0),
            // --- Master: L1/L2 free, L3/L4 disabled (no-spoiler mode) ---
            (Tier::Master, HintLevel::L1, SUFFICIENT, Some(HintLevel::L1), 0),
            (Tier::Master, HintLevel::L1, LOW, Some(HintLevel::L1), 0),
            (Tier::Master, HintLevel::L1, ZERO, Some(HintLevel::L1), 0),
            (Tier::Master, HintLevel::L2, SUFFICIENT, Some(HintLevel::L2), 0),
            (Tier::Master, HintLevel::L2, LOW, Some(HintLevel::L2), 0),
            (Tier::Master, HintLevel::L2, ZERO, Some(HintLevel::L2), 0),
            (Tier::Master, HintLevel::L3, SUFFICIENT, None, 0),
            (Tier::Master, HintLevel::L3, LOW, None, 0),
            (Tier::Master, HintLevel::L3, ZERO, None, 0),
            (Tier::Master, HintLevel::L4, SUFFICIENT, None, 0),
            (Tier::Master, HintLevel::L4, LOW, None, 0),
            (Tier::Master, HintLevel::L4, ZERO, None, 0),
        ];

        assert_eq!(cases.len(), 36, "matrix must cover all 36 combos");

        for &(tier, requested, balance, expected_resolved, expected_cost) in cases {
            let resolved = resolve_hint(requested, tier, balance);
            assert_eq!(
                resolved, expected_resolved,
                "resolve_hint({requested:?}, {tier:?}, {balance}): resolved level mismatch"
            );
            let actual_cost = resolved.and_then(|l| hint_cost(l, tier)).unwrap_or(0);
            assert_eq!(
                actual_cost, expected_cost,
                "hint_cost for resolved {resolved:?} at {tier:?}: cost mismatch"
            );
            if let Some(level) = resolved {
                assert_eq!(
                    hint_cost(level, tier),
                    Some(0),
                    "Craft Meta: resolved hint {level:?} on {tier:?} must always cost 0"
                );
            }
            if tier == Tier::Master {
                assert!(
                    !matches!(resolved, Some(HintLevel::L3) | Some(HintLevel::L4)),
                    "Master must never resolve to L3/L4 (got {resolved:?})"
                );
            } else {
                assert_eq!(
                    resolved,
                    Some(requested),
                    "{tier:?} must never downgrade or block {requested:?} at balance {balance}"
                );
            }
        }
    }
}
