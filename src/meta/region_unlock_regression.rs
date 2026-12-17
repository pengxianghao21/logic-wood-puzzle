//! CT-1 P2 region-unlock integration regression (LOG-34).
//!
//! These are INTEGRATION tests of the region-unlock WIRING, not unit tests of
//! `WorldMap::check_unlocks` (those live in `map.rs`). They drive the full
//! live chain `MetaState::complete_level` → `Profile::complete_level`
//! (recomputes `profile.level = exp / EXP_PER_LEVEL`) →
//! `WorldMap::check_unlocks(profile.level, &profile.stars)` →
//! `MetaDelta.unlocked_region_ids`, asserting on the delta a real completion
//! returns.
//!
//! Why pre-seeded exp: region 2 gates on `Level(5)` (`profile.level ≥ 5`, i.e.
//! `exp ≥ 500`). Region 1 ships only 5 levels × 3★ = 15 stars = 150 exp =
//! level 1, so level 5 is unreachable via natural Phase-A region-1 play. To
//! exercise the positive unlock wiring end-to-end through `complete_level`,
//! the profile's `exp` is pre-seeded to just below the threshold and a real
//! region-1 completion pushes it over. This drives the live wiring faithfully
//! — if `check_unlocks` is passed the wrong argument source,
//! `unlocked_region_ids` is not filled, or an unlock constant is changed, the
//! suite goes red. The exp curve itself is a product decision (Game PM / Rust
//! Dev), not tested here.
//!
//! Region 1 is default-unlocked and skipped by `check_unlocks` (`id != 1`),
//! so it never appears in `unlocked_region_ids`. That property is guarded by
//! the exact-equality assertions below: any leak of region 1 into the list
//! would turn `[2]` into `[1, 2]` and fail the test.
//!
//! Acceptance: inject any wiring regression (check_unlocks called with the
//! wrong level/stars source, unlocked_region_ids left empty, a region-2 unlock
//! constant altered) and this suite turns red.

use crate::core::{CompletionReport, ProgressionSink, Tier};
use crate::meta::MetaState;

/// Build a 3★ (no-hint) Sprout completion report. `None` hint_max → 3 stars
/// (max star_gain → max exp gain), and Sprout ×1.0 keeps the economic math
/// transparent. Only `hint_max`/`tier` feed the star/exp/unlock chain.
fn clear_3star_sprout(key: &str) -> CompletionReport {
    CompletionReport {
        level_key: key.to_string(),
        elapsed_secs: 60.0,
        hint_count: 0,
        hint_max: None,
        tier: Tier::Sprout,
    }
}

/// Pre-seed region-1 ladder levels `1..=through` with 3★ each.
fn seed_region1_stars(meta: &mut MetaState, through: usize) {
    for n in 1..=through {
        meta.profile.stars.insert(format!("ladder_Level{n}"), 3);
    }
}

// ===========================================================================
// Region 2 — unlocks only when BOTH `Level(5)` AND `region-1 stars ≥ 12` hold.
// The two negative cases prove the AND gate is not collapsed to either side.
// ===========================================================================

#[test]
fn region_2_unlocks_when_level_and_region1_stars_both_met() {
    let mut meta = MetaState::with_data_dir(None);
    // 4 region-1 levels at 3★ = 12 stars (meets the region-1 star gate).
    seed_region1_stars(&mut meta, 4);
    // exp 470 → level 4. Completing Level5 3★ adds star_gain 3 → exp 500 →
    // level 5 (the level gate). Region-1 stars become 15 ≥ 12.
    meta.profile.exp = 470;

    let delta = meta.complete_level(clear_3star_sprout("ladder_Level5"));

    assert_eq!(meta.profile.level, 5, "exp 500 → level 5");
    assert_eq!(
        meta.map.region_stars(1, &meta.profile.stars),
        15,
        "region-1 stars 15 ≥ 12"
    );
    assert_eq!(
        delta.unlocked_region_ids,
        [2],
        "level 5 + region-1 15 stars → region 2 unlocks"
    );
    assert!(delta.is_new_stamp, "Level5 added a new Workshop stamp");
    assert!(delta.best_stars_improved, "Level5 improved from 0★ to 3★");
    assert_eq!(delta.total_stamps, 1, "only Level5 was recorded in cleared");
}

#[test]
fn region_2_locked_when_level_met_but_region1_stars_insufficient() {
    let mut meta = MetaState::with_data_dir(None);
    // No region-1 stars seeded → after completing Level5, region-1 stars = 3.
    meta.profile.exp = 470;

    let delta = meta.complete_level(clear_3star_sprout("ladder_Level5"));

    assert_eq!(meta.profile.level, 5, "level gate met");
    assert_eq!(
        meta.map.region_stars(1, &meta.profile.stars),
        3,
        "only Level5 contributed → 3 < 12"
    );
    assert!(
        delta.unlocked_region_ids.is_empty(),
        "level met but region-1 stars 3 < 12 → no unlock"
    );
}

#[test]
fn region_2_locked_when_region1_stars_met_but_level_insufficient() {
    let mut meta = MetaState::with_data_dir(None);
    // 4 region-1 levels at 3★ = 12 stars (meets the star gate). exp stays 0:
    // the natural Phase-A state (stars without enough exp to reach level 5).
    seed_region1_stars(&mut meta, 4);

    let delta = meta.complete_level(clear_3star_sprout("ladder_Level5"));

    // star_gain 3 → exp 30 → level 0 (exp 30 < 500). Region-1 stars 15 ≥ 12.
    assert_eq!(meta.profile.level, 0, "level gate NOT met (exp 30 → level 0)");
    assert_eq!(meta.map.region_stars(1, &meta.profile.stars), 15, "star gate met");
    assert!(
        delta.unlocked_region_ids.is_empty(),
        "stars met but level 0 < 5 → no unlock"
    );
}

// ===========================================================================
// Region 3 — never unlocks in Phase A. Region 2 ships no levels, so region-2
// stars are always 0, so region-3's `Stars { region: 2, count: 18 }` gate can
// never be met — even when its `Level(12)` gate is satisfied. This guards
// against broken wiring surfacing only after Phase B fills region-2 levels.
// ===========================================================================

#[test]
fn region_3_never_unlocks_in_phase_a_even_at_level_12_and_full_region1() {
    let mut meta = MetaState::with_data_dir(None);
    seed_region1_stars(&mut meta, 4);
    // exp 1170 → level 11. Completing Level5 3★ → exp 1200 → level 12 (meets
    // region-3's level gate). Region-1 stars become 15 (meets region-2's gate).
    meta.profile.exp = 1170;

    let delta = meta.complete_level(clear_3star_sprout("ladder_Level5"));

    assert_eq!(meta.profile.level, 12, "region-3 level gate met");
    assert_eq!(
        meta.map.region_stars(1, &meta.profile.stars),
        15,
        "region-1 full stars → region 2 unlocks"
    );
    assert_eq!(
        meta.map.region_stars(2, &meta.profile.stars),
        0,
        "region 2 has no levels → 0 stars (Phase A)"
    );
    assert_eq!(delta.unlocked_region_ids, [2], "region 2 unlocks, region 3 does not");
    assert!(
        !delta.unlocked_region_ids.contains(&3),
        "region 3 must not unlock in Phase A (region-2 stars 0 < 18)"
    );
}

// ===========================================================================
// Monotonicity — `check_unlocks` is recomputed from scratch on every
// completion, but level/stars never decrease, so once a region unlocks it
// stays unlocked. Guards against a "re-lock on replay" wiring bug.
// ===========================================================================

#[test]
fn unlock_is_monotonic_replay_does_not_relock() {
    let mut meta = MetaState::with_data_dir(None);
    // Start in the already-unlocked state: Level5 3★, level 5, region-1 15★.
    seed_region1_stars(&mut meta, 5);
    meta.profile.exp = 500; // → level 5
    meta.profile.first_clear.insert("ladder_Level5".to_string());
    assert_eq!(
        meta.map.check_unlocks(5, &meta.profile.stars),
        [2],
        "precondition: region 2 is unlocked"
    );

    // Replay Level5 (already 3★ → star_gain 0, exp unchanged, level stays 5).
    meta.profile.cleared.insert("ladder_Level5".to_string());
    let delta = meta.complete_level(clear_3star_sprout("ladder_Level5"));

    assert_eq!(meta.profile.level, 5, "level unchanged on no-star-gain replay");
    assert_eq!(
        delta.unlocked_region_ids,
        [2],
        "region 2 stays unlocked — check_unlocks is monotonic (only grows)"
    );
    assert!(!delta.is_new_stamp, "replay does not create a duplicate stamp");
    assert!(!delta.best_stars_improved, "replay at same 3★ does not improve stars");
}
