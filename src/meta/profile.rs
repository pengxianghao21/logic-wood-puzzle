// Profile: the cross-game progression state persisted to `profile.json`.
// Independent of per-game `SaveData` (kept after load, not deleted).
//
// Under v0.3 Craft Meta, progression centers on the Workshop Stamp Album
// (`cleared` stamps, `stars`, and `unlocked_materials` craft rewards) while
// preserving legacy fields (`coins`, `exp`, `level`, `last_checkin`,
// `checkin_streak`) with `#[serde(default)]` so existing `profile.json` files
// migrate smoothly without error or quarantine.

use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};

use chrono::{Duration, NaiveDate};
use serde::{Deserialize, Serialize};

use crate::core::{apply_tier_mult, star_from_hint_max, CompletionReport, HintLevel, MetaDelta};

use super::settings::DesktopMaterial;

static ATOMIC_TMP_SEQ: AtomicU64 = AtomicU64::new(0);

/// Atomically write `contents` to `dir/filename` via a sibling temp file and rename.
/// Prevents truncated/corrupt JSON files on crash or power loss.
pub(crate) fn write_atomic(dir: &Path, filename: &str, contents: &str) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    let seq = ATOMIC_TMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let tmp_path = dir.join(format!(".{filename}.{}.{seq}.tmp", std::process::id()));
    let target_path = dir.join(filename);
    if let Err(e) = std::fs::write(&tmp_path, contents) {
        let _ = std::fs::remove_file(&tmp_path);
        return Err(e);
    }
    if let Err(e) = std::fs::rename(&tmp_path, &target_path) {
        let _ = std::fs::remove_file(&tmp_path);
        return Err(e);
    }
    Ok(())
}

/// Quarantine a corrupt or unsupported-version profile file so the next save
/// does not silently overwrite the user's damaged data.
fn quarantine_profile(path: &Path) {
    let backup = path.with_extension("json.corrupt");
    if let Err(e) = std::fs::rename(path, &backup) {
        eprintln!("profile quarantine failed for {}: {e}", path.display());
    }
}

/// Initial wood-coin balance (legacy field kept for v0.2 save compatibility).
pub const INITIAL_COINS: u32 = 10;
pub const PROFILE_VERSION: u32 = 1;
const FIRST_CLEAR_BONUS: u32 = 3;
const STAR_UPGRADE_COIN: u32 = 2;
const EXP_PER_STAR: u32 = 10;
const EXP_PER_LEVEL: u32 = 100;
const CHECKIN_COINS: u32 = 5;
const CHECKIN_STREAK_BONUS: u32 = 5;

/// Default starter tabletop material IDs (both daytime & evening themes available immediately).
pub const MATERIAL_SUNLIT_BIRCH: &str = "sunlit_birch";
pub const MATERIAL_WARM_WALNUT: &str = "warm_walnut";
/// Craft reward tabletop materials unlocked via Workshop Stamp Album milestones.
pub const MATERIAL_SAGE_FELT: &str = "sage_felt";
pub const MATERIAL_HONEY_CEDAR: &str = "honey_cedar";

/// Ordered `(stamp_count_threshold, material_id)` craft reward milestones.
const MATERIAL_MILESTONES: &[(usize, &str)] = &[(6, MATERIAL_SAGE_FELT), (12, MATERIAL_HONEY_CEDAR)];

/// Default starter craft materials for fresh profiles and migrated legacy `profile.json` files.
pub fn default_unlocked_materials() -> Vec<String> {
    vec![MATERIAL_SUNLIT_BIRCH.to_string(), MATERIAL_WARM_WALNUT.to_string()]
}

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
    /// Unlocked tabletop craft materials (starter daytime/evening themes + stamp milestones).
    #[serde(default = "default_unlocked_materials")]
    pub unlocked_materials: Vec<String>,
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
            unlocked_materials: default_unlocked_materials(),
        }
    }
}

impl Profile {
    /// Load from `profile.json` under `dir`. Missing files return a fresh
    /// `Profile::default()` (coins = 10). Unparseable JSON or future schema
    /// versions (`version > PROFILE_VERSION`) are quarantined to
    /// `profile.json.corrupt` instead of being silently overwritten on the next
    /// save. The file is NOT deleted after a valid load (unlike `SaveData`).
    pub fn load(dir: Option<&Path>) -> Self {
        let Some(dir) = dir else {
            return Self::default();
        };
        let path = dir.join("profile.json");
        let raw = match std::fs::read_to_string(&path) {
            Ok(s) => s,
            Err(_) => return Self::default(),
        };

        let value: serde_json::Value = match serde_json::from_str(&raw) {
            Ok(v) => v,
            Err(e) => {
                eprintln!("profile.json corrupted ({e}); quarantining to profile.json.corrupt");
                quarantine_profile(&path);
                return Self::default();
            }
        };

        // Guard against future schema versions before deserializing fields.
        if let Some(version) = value.get("version").and_then(|v| v.as_u64()) {
            if version > u64::from(PROFILE_VERSION) {
                eprintln!(
                    "profile.json schema version {version} > supported {PROFILE_VERSION}; quarantining to profile.json.corrupt"
                );
                quarantine_profile(&path);
                return Self::default();
            }
        }

        match serde_json::from_value::<Self>(value) {
            Ok(profile) => profile,
            Err(e) => {
                eprintln!("profile.json schema error ({e}); quarantining to profile.json.corrupt");
                quarantine_profile(&path);
                Self::default()
            }
        }
    }

    /// Persist atomically to `profile.json`. No-op when `dir` is `None` (in-memory/tests).
    pub fn save(&self, dir: Option<&Path>) {
        if let Some(dir) = dir {
            if let Ok(json) = serde_json::to_string_pretty(self) {
                let _ = write_atomic(dir, "profile.json", &json);
            }
        }
    }

    /// Total distinct levels stamped in the Workshop Stamp Album (`self.cleared.len()`).
    pub fn total_stamps(&self) -> usize {
        self.cleared.len()
    }

    /// Total stars earned across all levels (`sum(self.stars.values())`).
    pub fn total_stars(&self) -> u32 {
        self.stars.values().map(|&s| u32::from(s)).sum()
    }

    /// Best recorded star rating for `level_id` (`0` if unplayed or only L4-cleared).
    pub fn stars_for(&self, level_id: &str) -> u8 {
        self.stars.get(level_id).copied().unwrap_or(0)
    }

    /// Whether `level_id` has been stamped (cleared) in the Workshop Stamp Album.
    pub fn has_stamp(&self, level_id: &str) -> bool {
        self.cleared.contains(level_id)
    }

    /// Whether the craft material identified by `material_id` is unlocked.
    /// Starter materials (`required_stamps() == 0`) are always available even if
    /// omitted from a legacy or hand-edited `profile.json`.
    pub fn is_material_unlocked(&self, material_id: &str) -> bool {
        self.unlocked_materials.iter().any(|m| m == material_id)
            || DesktopMaterial::from_id(material_id).is_some_and(|m| m.required_stamps() == 0)
    }

    /// Whether `mat` is unlocked in this profile.
    pub fn is_desktop_material_unlocked(&self, mat: DesktopMaterial) -> bool {
        self.is_material_unlocked(mat.id())
    }

    /// Core completion logic: updates Workshop Stamp Album (`cleared`, `stars`,
    /// `unlocked_materials`) alongside legacy compatibility fields (`coins`,
    /// `exp`, `level`, `first_clear`). `MetaState` wraps this with `best_times`
    /// and region unlock to form the full `MetaDelta`. Returns a `MetaDelta` with
    /// `unlocked_region_ids` empty (filled by the orchestrator).
    pub fn complete_level(&mut self, report: &CompletionReport) -> MetaDelta {
        let key = &report.level_key;
        let prev_stars = self.stars.get(key).copied().unwrap_or(0);
        let new_stars = star_from_hint_max(report.hint_max);
        let best_stars_improved = new_stars > prev_stars;

        // 1. Workshop Stamp Album / cleared (incl. L4 — drives next-level unlock).
        let is_new_stamp = self.cleared.insert(key.clone());
        let total_stamps = self.total_stamps();

        // 2. stars (never downgrades; L4 does not write).
        if new_stars > 0 {
            self.stars.insert(key.clone(), prev_stars.max(new_stars));
        }

        // 3. first_clear (first *non-L4* clear).
        let is_first_genuine = !self.first_clear.contains(key) && report.hint_max != Some(HintLevel::L4);
        if is_first_genuine {
            self.first_clear.insert(key.clone());
        }

        // 4. Craft material milestones (6 stamps -> "sage_felt", 12 stamps -> "honey_cedar").
        let mut unlocked_material = None;
        for &(threshold, material) in MATERIAL_MILESTONES {
            if total_stamps >= threshold && !self.unlocked_materials.iter().any(|m| m == material) {
                self.unlocked_materials.push(material.to_string());
                unlocked_material = Some(material.to_string());
            }
        }

        // 5. legacy coins (anti-grind: first-clear one-time + star-upgrade diff).
        let star_gain = (new_stars as i32 - prev_stars as i32).max(0) as u32;
        let base = (if is_first_genuine { FIRST_CLEAR_BONUS } else { 0 }) + star_gain * STAR_UPGRADE_COIN;
        let coins_earned = apply_tier_mult(base, report.tier);
        self.coins = self.coins.saturating_add(coins_earned);

        // 6. legacy experience (star-upgrade portion only) + level.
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
            best_stars_improved,
            is_new_stamp,
            total_stamps,
            unlocked_material,
        }
    }

    /// Daily check-in (LOG-9 §7). Returns coins awarded (0 = same-day or
    /// backwards-clock date). Cross-day detection uses the supplied local date;
    /// the caller passes `Local::now().date_naive()`.
    pub fn checkin(&mut self, today: NaiveDate) -> u32 {
        let (award, new_streak) = match self.last_checkin {
            None => (CHECKIN_COINS, 1),
            Some(d) if today <= d => (0, self.checkin_streak),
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
    fn default_has_version_1_initial_coins_and_starter_materials() {
        let p = Profile::default();
        assert_eq!(p.version, 1);
        assert_eq!(p.coins, INITIAL_COINS);
        assert!(p.stars.is_empty());
        assert!(p.cleared.is_empty());
        assert!(p.first_clear.is_empty());
        assert_eq!(p.last_checkin, None);
        assert_eq!(
            p.unlocked_materials,
            vec![MATERIAL_SUNLIT_BIRCH.to_string(), MATERIAL_WARM_WALNUT.to_string()]
        );
        assert_eq!(p.total_stamps(), 0);
        assert_eq!(p.total_stars(), 0);
        assert_eq!(p.stars_for("lvl1"), 0);
        assert!(!p.has_stamp("lvl1"));
    }

    #[test]
    fn serde_omitting_fields_uses_defaults() {
        // An old/minimal save missing most fields must deserialize via defaults
        // and receive the default starter tabletop materials without error.
        let json = r#"{"version":1}"#;
        let p: Profile = serde_json::from_str(json).unwrap();
        assert_eq!(p.version, 1);
        assert_eq!(p.coins, 0, "missing coins → serde default 0 (not initial 10)");
        assert!(p.stars.is_empty());
        assert!(p.cleared.is_empty());
        assert_eq!(p.last_checkin, None);
        assert_eq!(
            p.unlocked_materials,
            vec![MATERIAL_SUNLIT_BIRCH.to_string(), MATERIAL_WARM_WALNUT.to_string()]
        );
    }

    #[test]
    fn legacy_v02_profile_json_migrates_without_quarantine() {
        let dir = TempDir::new("legacy-v02");
        let legacy_json = r#"{
            "version": 1,
            "coins": 42,
            "exp": 90,
            "level": 0,
            "stars": { "ladder_Level1": 3, "ladder_Level2": 2 },
            "cleared": ["ladder_Level1", "ladder_Level2"],
            "first_clear": ["ladder_Level1", "ladder_Level2"],
            "last_checkin": "2026-07-04",
            "checkin_streak": 3,
            "achievements": []
        }"#;
        std::fs::write(dir.0.join("profile.json"), legacy_json).unwrap();

        let loaded = Profile::load(Some(&dir.0));
        assert!(
            !dir.0.join("profile.json.corrupt").exists(),
            "legacy profile.json must migrate cleanly without quarantine"
        );
        assert_eq!(loaded.coins, 42);
        assert_eq!(loaded.exp, 90);
        assert_eq!(loaded.checkin_streak, 3);
        assert_eq!(loaded.last_checkin, NaiveDate::from_ymd_opt(2026, 7, 4));
        assert_eq!(loaded.total_stamps(), 2);
        assert_eq!(loaded.total_stars(), 5);
        assert_eq!(loaded.stars_for("ladder_Level1"), 3);
        assert_eq!(loaded.stars_for("ladder_Level2"), 2);
        assert_eq!(loaded.stars_for("unplayed"), 0);
        assert!(loaded.has_stamp("ladder_Level1"));
        assert!(!loaded.has_stamp("unplayed"));
        assert_eq!(
            loaded.unlocked_materials,
            vec![MATERIAL_SUNLIT_BIRCH.to_string(), MATERIAL_WARM_WALNUT.to_string()]
        );
    }

    #[test]
    fn stamp_album_helpers_and_meta_delta_ceremony_fields() {
        let mut p = Profile::default();

        // First clear with L3 (1★): new stamp + best stars improved (0 -> 1).
        let d1 = p.complete_level(&report("lvl_1", Some(HintLevel::L3), Tier::Artisan));
        assert!(d1.is_new_stamp);
        assert!(d1.best_stars_improved);
        assert_eq!(d1.prev_stars, 0);
        assert_eq!(d1.new_stars, 1);
        assert_eq!(d1.total_stamps, 1);
        assert_eq!(d1.unlocked_material, None);
        assert!(p.has_stamp("lvl_1"));
        assert_eq!(p.stars_for("lvl_1"), 1);
        assert_eq!(p.total_stamps(), 1);
        assert_eq!(p.total_stars(), 1);

        // Replay improving to 3★: not a new stamp, but best_stars_improved = true.
        let d2 = p.complete_level(&report("lvl_1", None, Tier::Artisan));
        assert!(!d2.is_new_stamp);
        assert!(d2.best_stars_improved);
        assert_eq!(d2.prev_stars, 1);
        assert_eq!(d2.new_stars, 3);
        assert_eq!(d2.total_stamps, 1);
        assert_eq!(p.stars_for("lvl_1"), 3);
        assert_eq!(p.total_stars(), 3);

        // Replay with L2 (2★ < 3★): neither new stamp nor best_stars_improved.
        let d3 = p.complete_level(&report("lvl_1", Some(HintLevel::L2), Tier::Artisan));
        assert!(!d3.is_new_stamp);
        assert!(!d3.best_stars_improved);
        assert_eq!(d3.prev_stars, 3);
        assert_eq!(d3.new_stars, 2);
        assert_eq!(p.stars_for("lvl_1"), 3);

        // First clear via L4 auto-solve: stamps the level (0★), best_stars_improved = false.
        let d4 = p.complete_level(&report("lvl_2", Some(HintLevel::L4), Tier::Sprout));
        assert!(d4.is_new_stamp);
        assert!(!d4.best_stars_improved);
        assert_eq!(d4.prev_stars, 0);
        assert_eq!(d4.new_stars, 0);
        assert_eq!(d4.total_stamps, 2);
        assert!(p.has_stamp("lvl_2"));
        assert_eq!(p.stars_for("lvl_2"), 0);
        assert_eq!(p.total_stamps(), 2);
        assert_eq!(p.total_stars(), 3);

        // Subsequent genuine L1 clear on lvl_2: not new stamp, best_stars_improved = true (0 -> 2).
        let d5 = p.complete_level(&report("lvl_2", Some(HintLevel::L1), Tier::Sprout));
        assert!(!d5.is_new_stamp);
        assert!(d5.best_stars_improved);
        assert_eq!(d5.prev_stars, 0);
        assert_eq!(d5.new_stars, 2);
        assert_eq!(p.stars_for("lvl_2"), 2);
        assert_eq!(p.total_stars(), 5);
    }

    #[test]
    fn stamp_milestones_unlock_sage_felt_at_6_and_honey_cedar_at_12() {
        let mut p = Profile::default();
        for i in 1..=5 {
            let d = p.complete_level(&report(&format!("stamp_{i}"), None, Tier::Sprout));
            assert!(d.is_new_stamp);
            assert_eq!(d.total_stamps, i);
            assert_eq!(d.unlocked_material, None);
        }
        assert_eq!(p.unlocked_materials.len(), 2);

        // 6th distinct stamp unlocks "sage_felt".
        let d6 = p.complete_level(&report("stamp_6", None, Tier::Sprout));
        assert!(d6.is_new_stamp);
        assert_eq!(d6.total_stamps, 6);
        assert_eq!(d6.unlocked_material.as_deref(), Some(MATERIAL_SAGE_FELT));
        assert!(p.unlocked_materials.iter().any(|m| m == MATERIAL_SAGE_FELT));

        // Replaying an existing level must NOT re-trigger or duplicate "sage_felt".
        let replay = p.complete_level(&report("stamp_1", None, Tier::Sprout));
        assert!(!replay.is_new_stamp);
        assert_eq!(replay.total_stamps, 6);
        assert_eq!(replay.unlocked_material, None);
        assert_eq!(
            p.unlocked_materials
                .iter()
                .filter(|m| m.as_str() == MATERIAL_SAGE_FELT)
                .count(),
            1
        );

        for i in 7..=11 {
            let d = p.complete_level(&report(&format!("stamp_{i}"), None, Tier::Sprout));
            assert_eq!(d.total_stamps, i);
            assert_eq!(d.unlocked_material, None);
        }

        // 12th distinct stamp unlocks "honey_cedar".
        let d12 = p.complete_level(&report("stamp_12", None, Tier::Sprout));
        assert!(d12.is_new_stamp);
        assert_eq!(d12.total_stamps, 12);
        assert_eq!(d12.unlocked_material.as_deref(), Some(MATERIAL_HONEY_CEDAR));
        assert_eq!(
            p.unlocked_materials,
            vec![
                MATERIAL_SUNLIT_BIRCH.to_string(),
                MATERIAL_WARM_WALNUT.to_string(),
                MATERIAL_SAGE_FELT.to_string(),
                MATERIAL_HONEY_CEDAR.to_string(),
            ]
        );
    }

    #[test]
    fn material_unlock_helpers_respect_starters_and_milestones() {
        let mut p = Profile::default();
        assert!(p.is_material_unlocked(MATERIAL_SUNLIT_BIRCH));
        assert!(p.is_material_unlocked(MATERIAL_WARM_WALNUT));
        assert!(!p.is_material_unlocked(MATERIAL_SAGE_FELT));
        assert!(!p.is_material_unlocked(MATERIAL_HONEY_CEDAR));
        assert!(!p.is_material_unlocked("nonexistent"));

        assert!(p.is_desktop_material_unlocked(DesktopMaterial::SunlitBirch));
        assert!(p.is_desktop_material_unlocked(DesktopMaterial::WarmWalnut));
        assert!(!p.is_desktop_material_unlocked(DesktopMaterial::SageFelt));
        assert!(!p.is_desktop_material_unlocked(DesktopMaterial::HoneyCedar));

        // Even if `unlocked_materials` is cleared in a hand-edited JSON, starter
        // materials (required_stamps == 0) remain available.
        let empty_mats: Profile = serde_json::from_str(r#"{"version":1,"unlocked_materials":[]}"#).unwrap();
        assert!(empty_mats.is_material_unlocked(MATERIAL_SUNLIT_BIRCH));
        assert!(empty_mats.is_material_unlocked(MATERIAL_WARM_WALNUT));
        assert!(empty_mats.is_desktop_material_unlocked(DesktopMaterial::SunlitBirch));
        assert!(empty_mats.is_desktop_material_unlocked(DesktopMaterial::WarmWalnut));
        assert!(!empty_mats.is_desktop_material_unlocked(DesktopMaterial::SageFelt));
        assert!(!empty_mats.is_desktop_material_unlocked(DesktopMaterial::HoneyCedar));

        // Unlocking 6 then 12 stamps unlocks SageFelt then HoneyCedar.
        for i in 1..=6 {
            p.complete_level(&report(&format!("mat_{i}"), None, Tier::Sprout));
        }
        assert!(p.is_material_unlocked(MATERIAL_SAGE_FELT));
        assert!(p.is_desktop_material_unlocked(DesktopMaterial::SageFelt));
        assert!(!p.is_desktop_material_unlocked(DesktopMaterial::HoneyCedar));

        for i in 7..=12 {
            p.complete_level(&report(&format!("mat_{i}"), None, Tier::Sprout));
        }
        assert!(p.is_material_unlocked(MATERIAL_HONEY_CEDAR));
        assert!(p.is_desktop_material_unlocked(DesktopMaterial::HoneyCedar));
    }

    #[test]
    fn serde_roundtrip_preserves_state() {
        let mut p = Profile::default();
        for i in 1..=6 {
            p.complete_level(&report(&format!("lvl{i}"), None, Tier::Master));
        }
        p.checkin(NaiveDate::from_ymd_opt(2026, 7, 4).unwrap());
        let json = serde_json::to_string(&p).unwrap();
        let q: Profile = serde_json::from_str(&json).unwrap();
        assert_eq!(q.coins, p.coins);
        assert_eq!(q.stars, p.stars);
        assert_eq!(q.first_clear, p.first_clear);
        assert_eq!(q.checkin_streak, p.checkin_streak);
        assert_eq!(q.last_checkin, p.last_checkin);
        assert_eq!(q.unlocked_materials, p.unlocked_materials);
        assert_eq!(q.total_stamps(), 6);
    }

    #[test]
    fn checkin_backwards_clock_returns_zero_and_preserves_streak() {
        let mut p = Profile::default();
        let d1 = NaiveDate::from_ymd_opt(2026, 7, 4).unwrap();
        let d2 = d1 + Duration::days(1);
        let d3 = d2 + Duration::days(1);

        assert_eq!(p.checkin(d1), 5);
        assert_eq!(p.checkin(d2), 5);
        assert_eq!(p.checkin_streak, 2);
        let coins_after_d2 = p.coins;

        // Clock moved backwards to d1 or earlier: no reward, streak & last_checkin intact.
        assert_eq!(p.checkin(d1), 0);
        assert_eq!(p.checkin(d1 - Duration::days(10)), 0);
        assert_eq!(p.coins, coins_after_d2);
        assert_eq!(p.checkin_streak, 2);
        assert_eq!(p.last_checkin, Some(d2));

        // Next genuine day still continues the streak normally.
        assert_eq!(p.checkin(d3), 5);
        assert_eq!(p.checkin_streak, 3);
    }

    struct TempDir(std::path::PathBuf);

    impl TempDir {
        fn new(label: &str) -> Self {
            static TEST_SEQ: AtomicU64 = AtomicU64::new(0);
            let seq = TEST_SEQ.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir().join(format!("lwp-profile-{label}-{}-{seq}", std::process::id()));
            let _ = std::fs::remove_dir_all(&path);
            std::fs::create_dir_all(&path).expect("create temp dir");
            Self(path)
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn save_atomic_writes_cleanly_without_leftover_tmp_files() {
        let dir = TempDir::new("atomic");
        let p = Profile {
            coins: 77,
            ..Profile::default()
        };
        p.save(Some(&dir.0));

        let loaded = Profile::load(Some(&dir.0));
        assert_eq!(loaded.coins, 77);
        let entries: Vec<String> = std::fs::read_dir(&dir.0)
            .unwrap()
            .filter_map(|e| e.ok())
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(entries, vec!["profile.json"]);
    }

    #[test]
    fn load_quarantines_corrupt_profile_instead_of_overwriting() {
        let dir = TempDir::new("corrupt");
        let raw = "{ this is not valid json";
        std::fs::write(dir.0.join("profile.json"), raw).unwrap();

        let loaded = Profile::load(Some(&dir.0));
        assert_eq!(loaded.version, PROFILE_VERSION);
        assert_eq!(loaded.coins, INITIAL_COINS);
        assert!(!dir.0.join("profile.json").exists(), "corrupt file must be moved");
        assert_eq!(
            std::fs::read_to_string(dir.0.join("profile.json.corrupt")).unwrap(),
            raw,
            "corrupt contents must be preserved in .corrupt backup"
        );

        // Subsequent save creates a fresh profile.json without wiping the backup.
        loaded.save(Some(&dir.0));
        assert!(dir.0.join("profile.json").exists());
        assert_eq!(
            std::fs::read_to_string(dir.0.join("profile.json.corrupt")).unwrap(),
            raw
        );
    }

    #[test]
    fn load_rejects_future_schema_version_and_quarantines() {
        let dir = TempDir::new("future-ver");
        let raw = r#"{"version": 99, "coins": 999}"#;
        std::fs::write(dir.0.join("profile.json"), raw).unwrap();

        let loaded = Profile::load(Some(&dir.0));
        assert_eq!(loaded.version, PROFILE_VERSION);
        assert_eq!(loaded.coins, INITIAL_COINS);
        assert!(!dir.0.join("profile.json").exists());
        assert_eq!(
            std::fs::read_to_string(dir.0.join("profile.json.corrupt")).unwrap(),
            raw
        );
    }
}
