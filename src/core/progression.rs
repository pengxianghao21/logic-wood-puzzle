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

/// Difficulty tier chosen per level (LOG-9 §5). Drives earn multiplier and hint
/// cost/availability. Not persisted in `Profile` (stars are cross-tier best).
/// Also reused as the `tier_hint` of a `DifficultyScore` (LOG-7), so it
/// serializes for offline level-data persistence.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Tier {
    /// 萌新: all hints free, ×1.0 earn. Default until tier-selection UI lands.
    #[default]
    Sprout,
    /// 匠人: standard economy, ×1.0 earn.
    Artisan,
    /// 大师: hardcore, L3/L4 disabled, ×1.5 earn.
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

/// Result of `complete_level`, returned to the UI for completion feedback.
/// Primitives + region IDs only — no meta-layer types, so the trait stays clean.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MetaDelta {
    pub coins_earned: u32,
    pub exp_gained: u32,
    pub new_stars: u8,
    pub prev_stars: u8,
    pub leveled_up: bool,
    pub unlocked_region_ids: Vec<u32>,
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

/// Hint cost in wood coins for a level+tier (LOG-9 §2.2). `None` = disabled at
/// this tier (Master L3/L4).
pub fn hint_cost(level: HintLevel, tier: Tier) -> Option<u32> {
    match (level, tier) {
        (HintLevel::L1, _) => Some(0),
        (HintLevel::L2, Tier::Sprout) => Some(0),
        (HintLevel::L2, _) => Some(1),
        (HintLevel::L3, Tier::Sprout) => Some(0),
        (HintLevel::L3, Tier::Artisan) => Some(3),
        (HintLevel::L3, Tier::Master) => None,
        (HintLevel::L4, Tier::Sprout | Tier::Artisan) => Some(0),
        (HintLevel::L4, Tier::Master) => None,
    }
}

/// Resolve a hint request against balance and tier (LOG-9 §2.3). Returns the
/// level that will actually fire after downgrade, or `None` if unavailable.
///
/// L4 never downgrades (free or disabled). L1/L2/L3 walk down L3→L2→L1 to the
/// highest level the balance can afford; L1 is always free so a non-L4 request
/// never returns `None`.
pub fn resolve_hint(requested: HintLevel, tier: Tier, coins: u32) -> Option<HintLevel> {
    if requested == HintLevel::L4 {
        return match tier {
            Tier::Master => None,
            _ => Some(HintLevel::L4),
        };
    }
    let mut level = requested;
    loop {
        if let Some(cost) = hint_cost(level, tier) {
            if coins >= cost {
                return Some(level);
            }
        }
        // Disabled (None cost) or unaffordable → keep downgrading.
        if level == HintLevel::L1 {
            return Some(HintLevel::L1);
        }
        // L3 → L2 → L1. L1/L4 are unreachable here (L4 handled above, L1 returns).
        level = match level {
            HintLevel::L3 => HintLevel::L2,
            _ => HintLevel::L1,
        };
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
    fn hint_cost_full_table() {
        // L1 always free.
        for t in [Tier::Sprout, Tier::Artisan, Tier::Master] {
            assert_eq!(hint_cost(HintLevel::L1, t), Some(0));
        }
        // L2: free on Sprout, 1 elsewhere.
        assert_eq!(hint_cost(HintLevel::L2, Tier::Sprout), Some(0));
        assert_eq!(hint_cost(HintLevel::L2, Tier::Artisan), Some(1));
        assert_eq!(hint_cost(HintLevel::L2, Tier::Master), Some(1));
        // L3: free on Sprout, 3 on Artisan, disabled on Master.
        assert_eq!(hint_cost(HintLevel::L3, Tier::Sprout), Some(0));
        assert_eq!(hint_cost(HintLevel::L3, Tier::Artisan), Some(3));
        assert_eq!(hint_cost(HintLevel::L3, Tier::Master), None);
        // L4: free on Sprout/Artisan, disabled on Master.
        assert_eq!(hint_cost(HintLevel::L4, Tier::Sprout), Some(0));
        assert_eq!(hint_cost(HintLevel::L4, Tier::Artisan), Some(0));
        assert_eq!(hint_cost(HintLevel::L4, Tier::Master), None);
    }

    #[test]
    fn resolve_l4_master_disabled_elsewhere_free() {
        assert_eq!(resolve_hint(HintLevel::L4, Tier::Master, 100), None);
        assert_eq!(resolve_hint(HintLevel::L4, Tier::Artisan, 0), Some(HintLevel::L4));
        assert_eq!(resolve_hint(HintLevel::L4, Tier::Sprout, 0), Some(HintLevel::L4));
    }

    #[test]
    fn resolve_l3_artisan_downgrades_when_broke() {
        // Afford L3 (cost 3).
        assert_eq!(resolve_hint(HintLevel::L3, Tier::Artisan, 3), Some(HintLevel::L3));
        // 2 coins: downgrade to L2 (cost 1).
        assert_eq!(resolve_hint(HintLevel::L3, Tier::Artisan, 2), Some(HintLevel::L2));
        assert_eq!(resolve_hint(HintLevel::L3, Tier::Artisan, 1), Some(HintLevel::L2));
        // 0 coins: downgrade all the way to L1 (free).
        assert_eq!(resolve_hint(HintLevel::L3, Tier::Artisan, 0), Some(HintLevel::L1));
    }

    #[test]
    fn resolve_l3_master_disabled_downgrades_to_affordable() {
        // Master: L3 disabled. With 1 coin → L2; with 0 → L1.
        assert_eq!(resolve_hint(HintLevel::L3, Tier::Master, 1), Some(HintLevel::L2));
        assert_eq!(resolve_hint(HintLevel::L3, Tier::Master, 0), Some(HintLevel::L1));
    }

    #[test]
    fn resolve_l2_artisan_downgrades_to_l1_when_broke() {
        assert_eq!(resolve_hint(HintLevel::L2, Tier::Artisan, 1), Some(HintLevel::L2));
        assert_eq!(resolve_hint(HintLevel::L2, Tier::Artisan, 0), Some(HintLevel::L1));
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

    // LOG-33 CT-1 P1-2: the full difficulty × hint × balance combination matrix.
    // 3 tiers (Sprout/Artisan/Master) × 4 hint levels (L1/L2/L3/L4) × 3 balance
    // states (sufficient/insufficient/zero) = 36 combos. Pins the resolve_hint +
    // hint_cost contract across all four assertion categories:
    //   - 扣费正确 (cost): resolved level's hint_cost matches the table.
    //   - 降级正确 (downgrade): insufficient balance → highest affordable level.
    //   - 禁用正确 (disable): Master never resolves to L3/L4.
    //   - 反匮乏 (anti-starvation): non-L4 requests never return None; L4 on
    //     Sprout/Artisan always available (never-lock guarantee).
    // Change any tier/hint/cost constant in `hint_cost`/`resolve_hint` and the
    // corresponding combo goes red.
    #[test]
    fn hint_matrix_covers_all_36_combos() {
        // SUFFICIENT affords the max cost (3); INSUFFICIENT affords L2 (1) but
        // not L3 (3); ZERO is 0 coins.
        const SUFFICIENT: u32 = 5;
        const INSUFFICIENT: u32 = 2;
        const ZERO: u32 = 0;

        // (tier, requested, balance) -> (expected_resolved, expected_cost)
        let cases: &[(Tier, HintLevel, u32, Option<HintLevel>, u32)] = &[
            // --- Sprout: everything free, no downgrade ever ---
            (Tier::Sprout, HintLevel::L1, SUFFICIENT, Some(HintLevel::L1), 0),
            (Tier::Sprout, HintLevel::L1, INSUFFICIENT, Some(HintLevel::L1), 0),
            (Tier::Sprout, HintLevel::L1, ZERO, Some(HintLevel::L1), 0),
            (Tier::Sprout, HintLevel::L2, SUFFICIENT, Some(HintLevel::L2), 0),
            (Tier::Sprout, HintLevel::L2, INSUFFICIENT, Some(HintLevel::L2), 0),
            (Tier::Sprout, HintLevel::L2, ZERO, Some(HintLevel::L2), 0),
            (Tier::Sprout, HintLevel::L3, SUFFICIENT, Some(HintLevel::L3), 0),
            (Tier::Sprout, HintLevel::L3, INSUFFICIENT, Some(HintLevel::L3), 0),
            (Tier::Sprout, HintLevel::L3, ZERO, Some(HintLevel::L3), 0),
            (Tier::Sprout, HintLevel::L4, SUFFICIENT, Some(HintLevel::L4), 0),
            (Tier::Sprout, HintLevel::L4, INSUFFICIENT, Some(HintLevel::L4), 0),
            (Tier::Sprout, HintLevel::L4, ZERO, Some(HintLevel::L4), 0),
            // --- Artisan: L1 free, L2 −1, L3 −3, L4 free ---
            (Tier::Artisan, HintLevel::L1, SUFFICIENT, Some(HintLevel::L1), 0),
            (Tier::Artisan, HintLevel::L1, INSUFFICIENT, Some(HintLevel::L1), 0),
            (Tier::Artisan, HintLevel::L1, ZERO, Some(HintLevel::L1), 0),
            (Tier::Artisan, HintLevel::L2, SUFFICIENT, Some(HintLevel::L2), 1),
            (Tier::Artisan, HintLevel::L2, INSUFFICIENT, Some(HintLevel::L2), 1),
            (Tier::Artisan, HintLevel::L2, ZERO, Some(HintLevel::L1), 0), // downgrade L2→L1
            (Tier::Artisan, HintLevel::L3, SUFFICIENT, Some(HintLevel::L3), 3),
            (Tier::Artisan, HintLevel::L3, INSUFFICIENT, Some(HintLevel::L2), 1), // downgrade L3→L2
            (Tier::Artisan, HintLevel::L3, ZERO, Some(HintLevel::L1), 0),         // downgrade L3→L1
            (Tier::Artisan, HintLevel::L4, SUFFICIENT, Some(HintLevel::L4), 0),
            (Tier::Artisan, HintLevel::L4, INSUFFICIENT, Some(HintLevel::L4), 0),
            (Tier::Artisan, HintLevel::L4, ZERO, Some(HintLevel::L4), 0),
            // --- Master: L1 free, L2 −1, L3/L4 disabled (never resolve to L3/L4) ---
            (Tier::Master, HintLevel::L1, SUFFICIENT, Some(HintLevel::L1), 0),
            (Tier::Master, HintLevel::L1, INSUFFICIENT, Some(HintLevel::L1), 0),
            (Tier::Master, HintLevel::L1, ZERO, Some(HintLevel::L1), 0),
            (Tier::Master, HintLevel::L2, SUFFICIENT, Some(HintLevel::L2), 1),
            (Tier::Master, HintLevel::L2, INSUFFICIENT, Some(HintLevel::L2), 1),
            (Tier::Master, HintLevel::L2, ZERO, Some(HintLevel::L1), 0), // downgrade L2→L1
            (Tier::Master, HintLevel::L3, SUFFICIENT, Some(HintLevel::L2), 1), // L3 disabled → L2
            (Tier::Master, HintLevel::L3, INSUFFICIENT, Some(HintLevel::L2), 1), // L3 disabled → L2
            (Tier::Master, HintLevel::L3, ZERO, Some(HintLevel::L1), 0), // L3 disabled, L2 unaffordable → L1
            (Tier::Master, HintLevel::L4, SUFFICIENT, None, 0),          // L4 disabled
            (Tier::Master, HintLevel::L4, INSUFFICIENT, None, 0),
            (Tier::Master, HintLevel::L4, ZERO, None, 0),
        ];

        assert_eq!(cases.len(), 36, "matrix must cover all 36 combos");

        for &(tier, requested, balance, expected_resolved, expected_cost) in cases {
            let resolved = resolve_hint(requested, tier, balance);
            assert_eq!(
                resolved, expected_resolved,
                "resolve_hint({requested:?}, {tier:?}, {balance}): resolved level mismatch"
            );
            // Cost of the resolved level matches the table (0 when disabled/None).
            let actual_cost = resolved.and_then(|l| hint_cost(l, tier)).unwrap_or(0);
            assert_eq!(
                actual_cost, expected_cost,
                "hint_cost for resolved {resolved:?} at {tier:?}: cost mismatch"
            );
            // A resolved level must always be affordable (balance never negative).
            if let Some(level) = resolved {
                let cost = hint_cost(level, tier).expect("resolved level must have a cost");
                assert!(
                    balance >= cost,
                    "resolve_hint returned {level:?} (cost {cost}) but balance {balance} can't afford it"
                );
            }
            // Disable: Master never resolves to L3 or L4.
            if tier == Tier::Master {
                assert!(
                    !matches!(resolved, Some(HintLevel::L3) | Some(HintLevel::L4)),
                    "Master must never resolve to L3/L4 (got {resolved:?})"
                );
            }
            // Anti-starvation: non-L4 requests never return None (player always
            // gets at least the free L1 nudge).
            if requested != HintLevel::L4 {
                assert!(
                    resolved.is_some(),
                    "anti-starvation: {requested:?} request on {tier:?} at balance {balance} returned None"
                );
            }
            // Never-lock: L4 on Sprout/Artisan is always available.
            if requested == HintLevel::L4 && tier != Tier::Master {
                assert_eq!(
                    resolved,
                    Some(HintLevel::L4),
                    "L4 must always be available on {tier:?} (never-lock guarantee)"
                );
            }
        }
    }
}
