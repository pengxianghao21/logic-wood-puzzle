//! CT-1 P0-1 regression suite (LOG-30): meta-layer economic invariants.
//!
//! These are INTEGRATION / REGRESSION tests, not unit tests. They exercise the
//! full `MetaState` chain — `ProgressionSink::complete_level` (the single
//! earning entry point) + `charge_hint` (the spending seam) + `Profile`
//! save→reload round-trip + old-save compatibility — i.e. the trust-critical
//! path where a regression steals a child's earned coins or fails to unlock a
//! level.
//!
//! Unit tests on the pure helpers (`apply_tier_mult`, `resolve_hint`,
//! `hint_cost`, `Profile::complete_level`) live in their own modules and cover
//! the algorithm in isolation. This suite covers the gaps they cannot: the
//! orchestration chain through `MetaState`, on-disk persistence round-trip, and
//! the full hint-cost degradation matrix with a balance-never-negative
//! invariant. Acceptance: injecting any single regression into
//! `complete_level` / `charge_hint` economic math turns this suite red.

use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use chrono::NaiveDate;
use proptest::prelude::*;

use crate::core::{hint_cost, CompletionReport, HintLevel, ProgressionSink, Tier};
use crate::meta::MetaState;

/// Unique temp dir that removes itself on drop. Avoids a `tempfile` dev-dep —
/// stdlib `temp_dir` + process id + atomic counter is enough for isolated test
/// I/O, and the `Drop` impl cleans up even when a test panics (unwind).
struct TestDir(PathBuf);

static COUNTER: AtomicU64 = AtomicU64::new(0);

impl TestDir {
    fn new() -> Self {
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!("lwp-ct1-{}-{}", std::process::id(), n));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).expect("create test dir");
        TestDir(path)
    }

    fn path(&self) -> &std::path::Path {
        &self.0
    }
}

impl Drop for TestDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Build a `CompletionReport`. `hint_count` is derived from `hint_max` (the
/// economic math only consumes `hint_max` + `tier`, never `hint_count`).
fn report(key: &str, hint_max: Option<HintLevel>, tier: Tier) -> CompletionReport {
    CompletionReport {
        level_key: key.to_string(),
        elapsed_secs: 60.0,
        hint_count: hint_max.is_some() as u32,
        hint_max,
        tier,
    }
}

// ===========================================================================
// Earning chain — ProgressionSink::complete_level via MetaState
// ===========================================================================

#[test]
fn earning_first_clear_3star_sprout_full_chain() {
    let mut meta = MetaState::with_data_dir(None);
    let delta = meta.complete_level(report("lvl_a", None, Tier::Sprout));
    // base = 3 (first clear) + (3-0)*2 = 9; Sprout ×1.0 → 9.
    assert_eq!(delta.coins_earned, 9);
    assert_eq!(delta.exp_gained, 30);
    assert_eq!(delta.new_stars, 3);
    assert_eq!(meta.profile.coins, 19, "initial 10 + 9");
    assert_eq!(meta.profile.stars.get("lvl_a"), Some(&3));
    assert!(meta.profile.first_clear.contains("lvl_a"));
    assert!(meta.profile.cleared.contains("lvl_a"));
    assert_eq!(meta.profile.exp, 30);
    assert_eq!(meta.profile.level, 0);
}

#[test]
fn earning_master_odd_base_rounds_half_up() {
    // 3★ first clear: base 9 ×1.5 = 13.5 → 14 (player-friendly round-half-up).
    let mut m = MetaState::with_data_dir(None);
    let d = m.complete_level(report("a", None, Tier::Master));
    assert_eq!(d.coins_earned, 14);
    assert_eq!(m.profile.coins, 10 + 14);

    // 1★ first clear (L3): base 3 + 2 = 5 ×1.5 = 7.5 → 8.
    let mut m = MetaState::with_data_dir(None);
    let d = m.complete_level(report("b", Some(HintLevel::L3), Tier::Master));
    assert_eq!(d.coins_earned, 8);

    // 2★ first clear (L1): base 3 + 4 = 7 ×1.5 = 10.5 → 11.
    let mut m = MetaState::with_data_dir(None);
    let d = m.complete_level(report("c", Some(HintLevel::L1), Tier::Master));
    assert_eq!(d.coins_earned, 11);
}

#[test]
fn earning_star_upgrade_awards_diff_only_no_first_clear() {
    let mut meta = MetaState::with_data_dir(None);
    // First clear 1★ (L3): base 3 + 2 = 5.
    let d1 = meta.complete_level(report("lvl", Some(HintLevel::L3), Tier::Sprout));
    assert_eq!(d1.coins_earned, 5);
    let after_first = meta.profile.coins;
    // Replay 3★: NOT first clear; star_gain = 3-1 = 2 → base 0 + 2*2 = 4.
    let d2 = meta.complete_level(report("lvl", None, Tier::Sprout));
    assert_eq!(d2.coins_earned, 4, "no first-clear bonus on replay");
    assert_eq!(d2.exp_gained, 20);
    assert_eq!(meta.profile.coins, after_first + 4);
    assert_eq!(meta.profile.stars.get("lvl"), Some(&3));
}

#[test]
fn earning_anti_grind_replay_same_stars_zero_reward() {
    let mut meta = MetaState::with_data_dir(None);
    meta.complete_level(report("lvl", None, Tier::Sprout));
    let before = meta.profile.coins;
    let delta = meta.complete_level(report("lvl", None, Tier::Sprout));
    assert_eq!(delta.coins_earned, 0);
    assert_eq!(delta.exp_gained, 0);
    assert_eq!(meta.profile.coins, before, "no coin/exp on same-star replay");
}

#[test]
fn earning_anti_grind_tier_change_does_not_regrant_first_clear() {
    let mut meta = MetaState::with_data_dir(None);
    // Sprout 3★ first clear sets first_clear + awards 9.
    meta.complete_level(report("lvl", None, Tier::Sprout));
    let before = meta.profile.coins;
    // Master 3★ replay: first_clear already set, no star gain → 0 reward.
    let delta = meta.complete_level(report("lvl", None, Tier::Master));
    assert_eq!(delta.coins_earned, 0, "tier change must not re-grant first-clear");
    assert_eq!(meta.profile.coins, before);
}

#[test]
fn earning_l4_clears_but_no_reward() {
    let mut meta = MetaState::with_data_dir(None);
    let before = meta.profile.coins;
    let delta = meta.complete_level(report("lvl", Some(HintLevel::L4), Tier::Sprout));
    assert_eq!(delta.coins_earned, 0);
    assert_eq!(delta.exp_gained, 0);
    assert_eq!(delta.new_stars, 0);
    assert_eq!(meta.profile.coins, before, "L4 gives no coin");
    assert!(meta.profile.cleared.contains("lvl"), "cleared drives unlock");
    assert!(
        !meta.profile.first_clear.contains("lvl"),
        "L4 is not a genuine first clear"
    );
    assert!(!meta.profile.stars.contains_key("lvl"), "L4 does not write stars");
}

#[test]
fn earning_artisan_multiplier_same_as_sprout() {
    let mut meta = MetaState::with_data_dir(None);
    let delta = meta.complete_level(report("lvl", None, Tier::Artisan));
    assert_eq!(delta.coins_earned, 9, "Artisan ×1.0 == Sprout ×1.0");
}

#[test]
fn earning_multiple_levels_accumulate_and_cross_level_boundary() {
    let mut meta = MetaState::with_data_dir(None);
    for i in 0..3_u8 {
        let d = meta.complete_level(report(&format!("lvl{i}"), None, Tier::Sprout));
        assert!(!d.leveled_up, "90 exp < 100, no level-up yet");
    }
    assert_eq!(meta.profile.exp, 90);
    assert_eq!(meta.profile.level, 0);
    assert_eq!(meta.profile.coins, 10 + 27);
    // 4th 3★ clear → exp 120 → level 1.
    let d = meta.complete_level(report("lvl3", None, Tier::Sprout));
    assert_eq!(meta.profile.exp, 120);
    assert_eq!(meta.profile.level, 1);
    assert!(d.leveled_up, "120 / 100 = level 1");
}

// ===========================================================================
// Spending chain — MetaState::charge_hint full degradation matrix
// ===========================================================================

#[test]
fn charge_matrix_l1_free_on_all_tiers() {
    for tier in [Tier::Sprout, Tier::Artisan, Tier::Master] {
        let mut meta = MetaState::with_data_dir(None);
        meta.profile.coins = 5;
        assert_eq!(meta.charge_hint(HintLevel::L1, tier), Some(HintLevel::L1));
        assert_eq!(meta.profile.coins, 5, "L1 free on every tier");
    }
}

#[test]
fn charge_matrix_l2_sprout_free() {
    let mut meta = MetaState::with_data_dir(None);
    meta.profile.coins = 5;
    assert_eq!(meta.charge_hint(HintLevel::L2, Tier::Sprout), Some(HintLevel::L2));
    assert_eq!(meta.profile.coins, 5);
}

#[test]
fn charge_matrix_l2_artisan_minus_1() {
    let mut meta = MetaState::with_data_dir(None);
    meta.profile.coins = 5;
    assert_eq!(meta.charge_hint(HintLevel::L2, Tier::Artisan), Some(HintLevel::L2));
    assert_eq!(meta.profile.coins, 4);
}

#[test]
fn charge_matrix_l2_master_minus_1() {
    let mut meta = MetaState::with_data_dir(None);
    meta.profile.coins = 5;
    assert_eq!(meta.charge_hint(HintLevel::L2, Tier::Master), Some(HintLevel::L2));
    assert_eq!(meta.profile.coins, 4);
}

#[test]
fn charge_matrix_l3_artisan_minus_3() {
    let mut meta = MetaState::with_data_dir(None);
    meta.profile.coins = 5;
    assert_eq!(meta.charge_hint(HintLevel::L3, Tier::Artisan), Some(HintLevel::L3));
    assert_eq!(meta.profile.coins, 2);
}

#[test]
fn charge_matrix_l3_master_disabled_downgrades_not_l3() {
    let mut meta = MetaState::with_data_dir(None);
    meta.profile.coins = 5;
    assert_eq!(meta.charge_hint(HintLevel::L3, Tier::Master), Some(HintLevel::L2));
    assert_eq!(meta.profile.coins, 4, "L2 cost 1 deducted");
}

#[test]
fn charge_matrix_l4_artisan_free() {
    let mut meta = MetaState::with_data_dir(None);
    meta.profile.coins = 5;
    assert_eq!(meta.charge_hint(HintLevel::L4, Tier::Artisan), Some(HintLevel::L4));
    assert_eq!(meta.profile.coins, 5, "L4 Artisan free (0★)");
}

#[test]
fn charge_matrix_l4_master_disabled() {
    let mut meta = MetaState::with_data_dir(None);
    meta.profile.coins = 5;
    assert_eq!(meta.charge_hint(HintLevel::L4, Tier::Master), None);
    assert_eq!(meta.profile.coins, 5);
}

#[test]
fn charge_downgrade_l3_artisan_to_l2_when_insufficient() {
    let mut meta = MetaState::with_data_dir(None);
    meta.profile.coins = 1;
    // Request L3 (cost 3) with 1 coin → downgrade to L2 (cost 1).
    assert_eq!(meta.charge_hint(HintLevel::L3, Tier::Artisan), Some(HintLevel::L2));
    assert_eq!(meta.profile.coins, 0, "1 - 1 = 0");
}

#[test]
fn charge_downgrade_l3_artisan_to_l1_when_zero() {
    let mut meta = MetaState::with_data_dir(None);
    meta.profile.coins = 0;
    assert_eq!(meta.charge_hint(HintLevel::L3, Tier::Artisan), Some(HintLevel::L1));
    assert_eq!(meta.profile.coins, 0, "L1 free");
}

#[test]
fn charge_downgrade_l2_artisan_to_l1_when_zero() {
    let mut meta = MetaState::with_data_dir(None);
    meta.profile.coins = 0;
    assert_eq!(meta.charge_hint(HintLevel::L2, Tier::Artisan), Some(HintLevel::L1));
    assert_eq!(meta.profile.coins, 0);
}

#[test]
fn charge_downgrade_l3_master_disabled_to_l2_with_one_coin() {
    let mut meta = MetaState::with_data_dir(None);
    meta.profile.coins = 1;
    // Master L3 disabled → downgrade to L2 (cost 1).
    assert_eq!(meta.charge_hint(HintLevel::L3, Tier::Master), Some(HintLevel::L2));
    assert_eq!(meta.profile.coins, 0);
}

#[test]
fn charge_downgrade_l3_master_disabled_to_l1_when_zero() {
    let mut meta = MetaState::with_data_dir(None);
    meta.profile.coins = 0;
    assert_eq!(meta.charge_hint(HintLevel::L3, Tier::Master), Some(HintLevel::L1));
    assert_eq!(meta.profile.coins, 0);
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(500))]

    /// Balance invariant: for ANY (hint level, tier, coin balance) combination,
    /// charge_hint must never leave the balance higher than it started, and the
    /// deduction must exactly match the resolved level's cost. A disabled hint
    /// (None) must deduct nothing. Catches: wrong cost table, wrong resolve,
    /// missing/double deduction, and underflow (saturating_sub → wrapping_sub).
    #[test]
    fn charge_balance_invariant(level in 0u8..4, tier in 0u8..3, coins in 0u32..50) {
        let hint = match level {
            0 => HintLevel::L1,
            1 => HintLevel::L2,
            2 => HintLevel::L3,
            _ => HintLevel::L4,
        };
        let t = match tier {
            0 => Tier::Sprout,
            1 => Tier::Artisan,
            _ => Tier::Master,
        };
        let mut meta = MetaState::with_data_dir(None);
        meta.profile.coins = coins;
        let resolved = meta.charge_hint(hint, t);

        // Balance never increases (no accidental credit).
        prop_assert!(meta.profile.coins <= coins);

        if let Some(actual) = resolved {
            let cost = hint_cost(actual, t).expect("resolved level must have a cost");
            prop_assert_eq!(meta.profile.coins, coins.saturating_sub(cost));
        } else {
            // Disabled: no deduction at all.
            prop_assert_eq!(meta.profile.coins, coins);
        }
    }
}

// ===========================================================================
// Save/load round-trip — complete→save→restart→load consistency
// ===========================================================================

#[test]
fn roundtrip_profile_after_complete_level_and_checkin_matches() {
    let dir = TestDir::new();
    let data_dir = Some(dir.path().to_path_buf());

    let mut meta = MetaState::with_data_dir(data_dir.clone());
    // A mixed session: a 3★ clear, an L4 clear (no reward), and a daily check-in.
    meta.complete_level(report("lvl_a", None, Tier::Master));
    meta.complete_level(report("lvl_b", Some(HintLevel::L4), Tier::Artisan));
    meta.checkin_on(NaiveDate::from_ymd_opt(2026, 7, 13).unwrap());

    // Snapshot the in-memory profile after the play session.
    let before = meta.profile.clone();

    // Simulate restart: a fresh MetaState loads profile.json from the same dir.
    let reloaded = MetaState::with_data_dir(data_dir);

    assert_eq!(reloaded.profile.coins, before.coins);
    assert_eq!(reloaded.profile.stars, before.stars);
    assert_eq!(reloaded.profile.cleared, before.cleared);
    assert_eq!(reloaded.profile.first_clear, before.first_clear);
    assert_eq!(reloaded.profile.exp, before.exp);
    assert_eq!(reloaded.profile.level, before.level);
    assert_eq!(reloaded.profile.checkin_streak, before.checkin_streak);
    assert_eq!(reloaded.profile.last_checkin, before.last_checkin);
    assert_eq!(reloaded.profile.version, before.version);
}

#[test]
fn roundtrip_profile_after_charge_hint_matches() {
    let dir = TestDir::new();
    let data_dir = Some(dir.path().to_path_buf());

    let mut meta = MetaState::with_data_dir(data_dir.clone());
    meta.profile.coins = 10;
    meta.charge_hint(HintLevel::L3, Tier::Artisan); // −3 → 7, persisted.

    let reloaded = MetaState::with_data_dir(data_dir);
    assert_eq!(reloaded.profile.coins, 7, "deducted balance survives restart");
}

// ===========================================================================
// Old save compatibility — missing fields → #[serde(default)], no data loss
// ===========================================================================

#[test]
fn old_save_missing_all_fields_loads_without_error() {
    let dir = TestDir::new();
    std::fs::write(dir.path().join("profile.json"), r#"{"version":1}"#).unwrap();
    let meta = MetaState::with_data_dir(Some(dir.path().to_path_buf()));
    assert_eq!(meta.profile.version, 1);
    assert_eq!(meta.profile.coins, 0, "missing coins → serde default 0, NOT initial 10");
    assert!(meta.profile.stars.is_empty());
    assert!(meta.profile.cleared.is_empty());
    assert!(meta.profile.first_clear.is_empty());
    assert_eq!(meta.profile.exp, 0);
    assert_eq!(meta.profile.level, 0);
    assert_eq!(meta.profile.checkin_streak, 0);
    assert_eq!(meta.profile.last_checkin, None);
}

#[test]
fn old_save_empty_object_loads_with_defaults() {
    let dir = TestDir::new();
    std::fs::write(dir.path().join("profile.json"), "{}").unwrap();
    let meta = MetaState::with_data_dir(Some(dir.path().to_path_buf()));
    assert_eq!(meta.profile.version, 0, "missing version → serde default 0");
    assert_eq!(meta.profile.coins, 0);
    assert!(meta.profile.stars.is_empty());
    assert!(meta.profile.cleared.is_empty());
}

#[test]
fn old_save_preserves_present_fields_defaults_missing() {
    let dir = TestDir::new();
    // A partial save: has version + coins + stars but is missing cleared /
    // first_clear / exp / level / checkin fields.
    std::fs::write(
        dir.path().join("profile.json"),
        r#"{"version":1,"coins":42,"stars":{"lvl_a":2}}"#,
    )
    .unwrap();
    let meta = MetaState::with_data_dir(Some(dir.path().to_path_buf()));
    assert_eq!(meta.profile.version, 1);
    assert_eq!(meta.profile.coins, 42, "present field preserved");
    assert_eq!(meta.profile.stars.get("lvl_a"), Some(&2), "present stars preserved");
    assert!(meta.profile.cleared.is_empty(), "missing field defaulted");
    assert!(meta.profile.first_clear.is_empty());
    assert_eq!(meta.profile.exp, 0);
    assert_eq!(meta.profile.checkin_streak, 0);
}
