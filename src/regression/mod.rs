// Permanent regression suite.
//
// Convention: every bugfix lands a regression test here that would have caught
// the bug. Tests live in sub-modules organised by area (e.g. `meta_economy`,
// `ui_state`). The test name encodes the bug: `regression_<bug_id>_<what_broke>`.
//
// Why a dedicated module (not inline `#[cfg(test)] mod tests` next to the fix):
// inline tests document what the code does; regression tests document what the
// code must NEVER stop doing. Centralising them makes them discoverable during
// review and prevents old bugs from reviving as the collection grows.
//
// This module is compiled only under `#[cfg(test)]` (declared in main.rs), so
// it has zero production-binary cost.

use crate::core::{CompletionReport, HintLevel, Tier};
use crate::meta::profile::Profile;

fn report(key: &str, hint_max: Option<HintLevel>, tier: Tier) -> CompletionReport {
    CompletionReport {
        level_key: key.to_string(),
        elapsed_secs: 60.0,
        hint_count: hint_max.is_some() as u32,
        hint_max,
        tier,
    }
}

// --- meta economy: L4 interaction sequences ---
//
// Existing unit tests cover single L4 clears (no reward, no stars, no
// first_clear). They do NOT cover the *sequence* where L4 is followed by a
// genuine replay — the interaction between `first_clear` suppression and the
// subsequent genuine clear is a subtle regression risk.

/// L4 clear does not write `first_clear`; replaying the same level without
/// hints MUST still grant the first-clear bonus. If someone changes L4 to
/// write `first_clear` (or removes the `hint_max != Some(L4)` guard), the
/// replay would lose its bonus — a trust bug for children.
#[test]
fn regression_l4_then_replay_grants_first_clear() {
    let mut p = Profile::default();
    let before = p.coins;

    // 1. L4 auto-solve clear: cleared, but no reward, no first_clear.
    p.complete_level(&report("lvl1", Some(HintLevel::L4), Tier::Sprout));
    assert_eq!(p.coins, before, "L4 clear grants no coins");
    assert!(p.cleared.contains("lvl1"));
    assert!(!p.first_clear.contains("lvl1"));

    // 2. Replay without hints: this IS the first genuine clear.
    let delta = p.complete_level(&report("lvl1", None, Tier::Sprout));
    assert!(
        p.first_clear.contains("lvl1"),
        "replay after L4 must register as first genuine clear"
    );
    // base = 3 (first clear) + (3-0)*2 = 9; Sprout ×1.0 → 9.
    assert_eq!(delta.coins_earned, 9, "first-clear bonus must fire on replay");
    assert_eq!(p.stars.get("lvl1"), Some(&3));
}

/// 3★ clear followed by an L4 replay MUST NOT downgrade stars. L4 writes
/// `new_stars=0` and the `if new_stars > 0` guard skips the star write, so the
/// 3★ survives. If someone changes the guard to `>= 0` or removes it, L4
/// would overwrite 3★ with 0★ — silently punishing a player who used
/// auto-solve to see the solution then replayed.
#[test]
fn regression_stars_survive_l4_replay() {
    let mut p = Profile::default();

    // 1. Genuine 3★ clear.
    p.complete_level(&report("lvl1", None, Tier::Sprout));
    assert_eq!(p.stars.get("lvl1"), Some(&3));

    // 2. L4 auto-solve replay: 0★, must not write stars.
    p.complete_level(&report("lvl1", Some(HintLevel::L4), Tier::Sprout));
    assert_eq!(p.stars.get("lvl1"), Some(&3), "L4 replay must not downgrade 3★ to 0★");
}
