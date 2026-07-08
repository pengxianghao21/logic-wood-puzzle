// Profile: the cross-game progression state persisted to `profile.json` (LOG-9
// §1). Independent of per-game `SaveData` (kept after load, not deleted).
//
// Holds coins / stars / exp / level / cleared / first_clear / checkin /
// achievements. The `complete_level` core (coins/stars/exp/cleared/first_clear)
// and `checkin` live here as pure self-mutating methods; `MetaState` orchestrates
// them with best_times + map unlock to implement `ProgressionSink`.

use std::collections::{HashMap, HashSet};

use chrono::{Duration, NaiveDate};
use serde::{Deserialize, Serialize};

use crate::core::{apply_tier_mult, star_from_hint_max, CompletionReport, HintLevel, MetaDelta};

/// Initial wood-coin balance (LOG-9 §2.1): lets the player try a few L2/L3 hints.
pub const INITIAL_COINS: u32 = 10;
pub const PROFILE_VERSION: u32 = 1;
const FIRST_CLEAR_BONUS: u32 = 3;
const STAR_UPGRADE_COIN: u32 = 2;
const EXP_PER_STAR: u32 = 10;
const EXP_PER_LEVEL: u32 = 100;
const CHECKIN_COINS: u32 = 5;
const CHECKIN_STREAK_BONUS: u32 = 5;

/// Cross-game progression state, persisted to `profile.json`.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Profile {
    #[serde(default)]
    pub version: u32,
    #[serde(default)]
    pub coins: u32,
    #[serde(default)]
    pub exp: u32,
    #[serde(default)]
    pub level: u32,
    #[serde(default)]
    pub stars: HashMap<String, u8>,
    #[serde(default)]
    pub cleared: HashSet<String>,
    #[serde(default)]
    pub first_clear: HashSet<String>,
    #[serde(default)]
    pub last_checkin: Option<NaiveDate>,
    #[serde(default)]
    pub checkin_streak: u32,
    #[serde(default)]
    pub achievements: Vec<String>,
}

impl Default for Profile {
    fn default() -> Self {
        Profile {
            version: PROFILE_VERSION,
            coins: INITIAL_COINS,
            exp: 0,
            level: 0,
            stars: HashMap::new(),
            cleared: HashSet::new(),
            first_clear: HashSet::new(),
            last_checkin: None,
            checkin_streak: 0,
            achievements: Vec::new(),
        }
    }
}

impl Profile {
    /// Load from `profile.json` under `dir`. A missing or unparseable file
    /// yields a fresh `Profile::default()` (coins = 10). The file is NOT deleted
    /// after load (unlike `SaveData`).
    pub fn load(dir: Option<&std::path::Path>) -> Self {
        dir.and_then(|d| std::fs::read_to_string(d.join("profile.json")).ok())
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    /// Persist to `profile.json`. No-op when `dir` is `None` (in-memory/tests).
    pub fn save(&self, dir: Option<&std::path::Path>) {
        if let Some(dir) = dir {
            let _ = std::fs::create_dir_all(dir);
            if let Ok(json) = serde_json::to_string_pretty(self) {
                let _ = std::fs::write(dir.join("profile.json"), json);
            }
        }
    }

    /// Core completion logic (LOG-9 §9.2): stars/coins/exp/cleared/first_clear.
    /// `MetaState` wraps this with best_times + region unlock to form the full
    /// `MetaDelta`. Returns a `MetaDelta` with `unlocked_region_ids` empty (filled
    /// by the orchestrator).
    pub fn complete_level(&mut self, report: &CompletionReport) -> MetaDelta {
        let key = &report.level_key;
        let prev_stars = self.stars.get(key).copied().unwrap_or(0);
        let new_stars = star_from_hint_max(report.hint_max);

        // 1. cleared (incl. L4 — drives next-level unlock).
        self.cleared.insert(key.clone());

        // 2. stars (never downgrades; L4 does not write).
        if new_stars > 0 {
            self.stars.insert(key.clone(), prev_stars.max(new_stars));
        }

        // 3. first_clear (first *non-L4* clear).
        let is_first_genuine = !self.first_clear.contains(key) && report.hint_max != Some(HintLevel::L4);
        if is_first_genuine {
            self.first_clear.insert(key.clone());
        }

        // 4. coins (anti-grind: first-clear one-time + star-upgrade diff).
        let star_gain = (new_stars as i32 - prev_stars as i32).max(0) as u32;
        let base = (if is_first_genuine { FIRST_CLEAR_BONUS } else { 0 }) + star_gain * STAR_UPGRADE_COIN;
        let coins_earned = apply_tier_mult(base, report.tier);
        self.coins = self.coins.saturating_add(coins_earned);

        // 5. experience (star-upgrade portion only) + level.
        let exp_gained = star_gain * EXP_PER_STAR;
        let prev_level = self.level;
        self.exp = self.exp.saturating_add(exp_gained);
        self.level = self.exp / EXP_PER_LEVEL;
        let leveled_up = self.level > prev_level;

        MetaDelta {
            coins_earned,
            exp_gained,
            new_stars,
            prev_stars,
            leveled_up,
            unlocked_region_ids: vec![],
        }
    }

    /// Daily check-in (LOG-9 §7). Returns coins awarded (0 = same-day restart).
    /// Cross-day detection uses the supplied local date; the caller passes
    /// `Local::now().date_naive()`.
    pub fn checkin(&mut self, today: NaiveDate) -> u32 {
        let (award, new_streak) = match self.last_checkin {
            None => (CHECKIN_COINS, 1),
            Some(d) if d == today => (0, self.checkin_streak),
            Some(d) if today == d + Duration::days(1) => {
                let streak = self.checkin_streak + 1;
                let bonus = if streak.is_multiple_of(7) {
                    CHECKIN_STREAK_BONUS
                } else {
                    0
                };
                (CHECKIN_COINS + bonus, streak)
            }
            Some(_) => (CHECKIN_COINS, 1),
        };
        self.checkin_streak = new_streak;
        if award > 0 {
            self.last_checkin = Some(today);
            self.coins = self.coins.saturating_add(award);
        }
        award
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::Tier;

    fn report(key: &str, hint_max: Option<HintLevel>, tier: Tier) -> CompletionReport {
        CompletionReport {
            level_key: key.to_string(),
            elapsed_secs: 60.0,
            hint_count: hint_max.is_some() as u32,
            hint_max,
            tier,
        }
    }

    // --- coin formula ---

    #[test]
    fn first_clear_3star_sprout_awards_first_clear_plus_star_upgrade() {
        let mut p = Profile::default();
        let delta = p.complete_level(&report("lvl1", None, Tier::Sprout));
        // base = 3 (first clear) + (3-0)*2 = 9; Sprout ×1.0 → 9.
        assert_eq!(delta.coins_earned, 9);
        assert_eq!(delta.exp_gained, 30);
        assert_eq!(delta.new_stars, 3);
        assert_eq!(p.coins, INITIAL_COINS + 9);
        assert_eq!(p.stars.get("lvl1"), Some(&3));
        assert!(p.first_clear.contains("lvl1"));
        assert!(p.cleared.contains("lvl1"));
    }

    #[test]
    fn repeat_clear_no_star_improvement_grants_nothing() {
        let mut p = Profile::default();
        p.complete_level(&report("lvl1", None, Tier::Sprout)); // 3★ first
        let before = p.coins;
        let delta = p.complete_level(&report("lvl1", None, Tier::Sprout)); // 3★ again
        assert_eq!(delta.coins_earned, 0, "no star gain → no coin");
        assert_eq!(delta.exp_gained, 0);
        assert_eq!(p.coins, before);
    }

    #[test]
    fn star_upgrade_from_1_to_3_awards_diff_only() {
        let mut p = Profile::default();
        // First clear with L3 → 1★.
        p.complete_level(&report("lvl1", Some(HintLevel::L3), Tier::Sprout));
        let after_1star = p.coins;
        // Replay with no hints → 3★. star_gain = 3-1 = 2.
        let delta = p.complete_level(&report("lvl1", None, Tier::Sprout));
        // base = 0 (not first clear) + 2*2 = 4; Sprout → 4.
        assert_eq!(delta.coins_earned, 4);
        assert_eq!(delta.exp_gained, 20);
        assert_eq!(p.coins, after_1star + 4);
        assert_eq!(p.stars.get("lvl1"), Some(&3), "stars upgraded to 3");
    }

    #[test]
    fn l4_clear_no_reward_but_cleared_and_unlocks() {
        let mut p = Profile::default();
        let before = p.coins;
        let delta = p.complete_level(&report("lvl1", Some(HintLevel::L4), Tier::Sprout));
        assert_eq!(delta.coins_earned, 0);
        assert_eq!(delta.exp_gained, 0);
        assert_eq!(delta.new_stars, 0);
        assert_eq!(p.coins, before, "no coin earned");
        assert!(p.cleared.contains("lvl1"), "cleared drives unlock");
        assert!(!p.first_clear.contains("lvl1"), "L4 is not a genuine first clear");
        assert!(!p.stars.contains_key("lvl1"), "L4 does not write stars");
    }

    #[test]
    fn stars_never_downgrade() {
        let mut p = Profile::default();
        p.complete_level(&report("lvl1", None, Tier::Sprout)); // 3★
                                                               // Replay with L3 (1★) — stored star must stay 3, no reward.
        let delta = p.complete_level(&report("lvl1", Some(HintLevel::L3), Tier::Sprout));
        assert_eq!(p.stars.get("lvl1"), Some(&3));
        assert_eq!(delta.coins_earned, 0);
        assert_eq!(delta.new_stars, 1, "this clear was 1★, but stored stays 3");
        assert_eq!(delta.prev_stars, 3);
    }

    #[test]
    fn master_tier_1_5x_multiplier() {
        let mut p = Profile::default();
        let delta = p.complete_level(&report("lvl1", None, Tier::Master));
        // base = 3 + 6 = 9; ×1.5 = 13.5 → round → 14.
        assert_eq!(delta.coins_earned, 14);
        assert_eq!(p.coins, INITIAL_COINS + 14);
    }

    #[test]
    fn artisan_same_multiplier_as_sprout() {
        let mut p = Profile::default();
        let delta = p.complete_level(&report("lvl1", None, Tier::Artisan));
        assert_eq!(delta.coins_earned, 9, "Artisan ×1.0 like Sprout");
    }

    // --- check-in ---

    #[test]
    fn checkin_first_day_awards_5_and_sets_streak_1() {
        let mut p = Profile::default();
        let d = NaiveDate::from_ymd_opt(2026, 7, 4).unwrap();
        assert_eq!(p.checkin(d), 5);
        assert_eq!(p.checkin_streak, 1);
        assert_eq!(p.last_checkin, Some(d));
        assert_eq!(p.coins, INITIAL_COINS + 5);
    }

    #[test]
    fn checkin_same_day_no_award() {
        let mut p = Profile::default();
        let d = NaiveDate::from_ymd_opt(2026, 7, 4).unwrap();
        p.checkin(d);
        let before = p.coins;
        assert_eq!(p.checkin(d), 0, "same-day restart → no award");
        assert_eq!(p.coins, before);
        assert_eq!(p.checkin_streak, 1, "streak unchanged");
    }

    #[test]
    fn checkin_consecutive_day_increments_streak() {
        let mut p = Profile::default();
        let d1 = NaiveDate::from_ymd_opt(2026, 7, 4).unwrap();
        let d2 = d1 + Duration::days(1);
        p.checkin(d1);
        assert_eq!(p.checkin(d2), 5);
        assert_eq!(p.checkin_streak, 2);
    }

    #[test]
    fn checkin_day_7_awards_bonus() {
        let mut p = Profile::default();
        let mut d = NaiveDate::from_ymd_opt(2026, 7, 4).unwrap();
        for _ in 0..6 {
            p.checkin(d);
            d += Duration::days(1);
        }
        // 7th consecutive day → streak becomes 7 → 5 + 5 = 10.
        assert_eq!(p.checkin_streak, 6);
        assert_eq!(p.checkin(d), 10);
        assert_eq!(p.checkin_streak, 7);
    }

    #[test]
    fn checkin_broken_streak_resets_to_1() {
        let mut p = Profile::default();
        let d1 = NaiveDate::from_ymd_opt(2026, 7, 4).unwrap();
        p.checkin(d1);
        // Skip a day (gap > 1) → broken streak.
        let d3 = d1 + Duration::days(2);
        assert_eq!(p.checkin(d3), 5);
        assert_eq!(p.checkin_streak, 1, "broken streak resets to 1, not 0");
    }

    // --- persistence compat ---

    #[test]
    fn default_has_version_1_and_initial_coins() {
        let p = Profile::default();
        assert_eq!(p.version, 1);
        assert_eq!(p.coins, INITIAL_COINS);
        assert!(p.stars.is_empty());
        assert!(p.cleared.is_empty());
        assert!(p.first_clear.is_empty());
        assert_eq!(p.last_checkin, None);
    }

    #[test]
    fn serde_omitting_fields_uses_defaults() {
        // An old/minimal save missing most fields must deserialize via defaults.
        let json = r#"{"version":1}"#;
        let p: Profile = serde_json::from_str(json).unwrap();
        assert_eq!(p.version, 1);
        assert_eq!(p.coins, 0, "missing coins → serde default 0 (not initial 10)");
        assert!(p.stars.is_empty());
        assert!(p.cleared.is_empty());
        assert_eq!(p.last_checkin, None);
    }

    #[test]
    fn serde_roundtrip_preserves_state() {
        let mut p = Profile::default();
        p.complete_level(&report("lvl1", None, Tier::Master));
        p.checkin(NaiveDate::from_ymd_opt(2026, 7, 4).unwrap());
        let json = serde_json::to_string(&p).unwrap();
        let q: Profile = serde_json::from_str(&json).unwrap();
        assert_eq!(q.coins, p.coins);
        assert_eq!(q.stars, p.stars);
        assert_eq!(q.first_clear, p.first_clear);
        assert_eq!(q.checkin_streak, p.checkin_streak);
        assert_eq!(q.last_checkin, p.last_checkin);
    }
}
