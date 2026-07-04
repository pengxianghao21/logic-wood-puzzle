// World map skeleton (LOG-9 §8). Multi-region data structure; Phase A ships
// only region 1 playable, regions 2/3 are empty stubs with pre-seeded unlock
// conditions. Unlock is derived (not persisted) from level + region star totals.

use std::borrow::Cow;
use std::collections::HashMap;

/// Unlock requirement for a region. Composed with `And` for multi-condition gates.
#[derive(Clone, Debug)]
pub enum UnlockReq {
    /// Forest level ≥ N.
    Level(u32),
    /// Region `region` cumulative stars ≥ `count`.
    Stars { region: u32, count: u32 },
    /// All sub-conditions must hold.
    And(Vec<UnlockReq>),
}

impl UnlockReq {
    /// Evaluate against the current level and a region-star lookup.
    fn is_met(&self, level: u32, region_stars: &impl Fn(u32) -> u32) -> bool {
        match self {
            UnlockReq::Level(n) => level >= *n,
            UnlockReq::Stars { region, count } => region_stars(*region) >= *count,
            UnlockReq::And(reqs) => reqs.iter().all(|r| r.is_met(level, region_stars)),
        }
    }
}

/// A level entry in a region — meta-side display/unlock info only. The level
/// data itself is provided by the game's `GamePlugin`.
#[derive(Clone, Debug)]
pub struct LevelEntry {
    pub key: Cow<'static, str>,
    pub display_name: Cow<'static, str>,
}

/// A map region.
#[derive(Clone, Debug)]
pub struct Region {
    pub id: u32,
    pub name: Cow<'static, str>,
    pub unlock: UnlockReq,
    pub levels: Vec<LevelEntry>,
}

/// The world map: regions in unlock order. Region 1 is the default-unlocked
/// starter; later regions gate on level + cumulative stars.
#[derive(Clone, Debug)]
pub struct WorldMap {
    pub regions: Vec<Region>,
}

impl WorldMap {
    /// Phase A map: region 1 (Sprout Grove) filled with the tiling ladder levels;
    /// regions 2/3 are empty stubs with pre-seeded (non-triggerable in Phase A)
    /// unlock conditions. Thresholds tunable in Phase B.
    pub fn default_phase_a() -> Self {
        WorldMap {
            regions: vec![
                Region {
                    id: 1,
                    name: Cow::Borrowed("Sprout Grove"),
                    unlock: UnlockReq::Level(0),
                    levels: vec![
                        LevelEntry {
                            key: Cow::Borrowed("ladder_Level1"),
                            display_name: Cow::Borrowed("Lv1 (6x4)"),
                        },
                        LevelEntry {
                            key: Cow::Borrowed("ladder_Level2"),
                            display_name: Cow::Borrowed("Lv2 (6x6)"),
                        },
                        LevelEntry {
                            key: Cow::Borrowed("ladder_Level3"),
                            display_name: Cow::Borrowed("Lv3 (6x9)"),
                        },
                        LevelEntry {
                            key: Cow::Borrowed("ladder_Level4"),
                            display_name: Cow::Borrowed("Lv4 (6x10)"),
                        },
                        LevelEntry {
                            key: Cow::Borrowed("ladder_Level5"),
                            display_name: Cow::Borrowed("Lv5 (6x11)"),
                        },
                    ],
                },
                Region {
                    id: 2,
                    name: Cow::Borrowed("Artisan Valley"),
                    unlock: UnlockReq::And(vec![UnlockReq::Level(5), UnlockReq::Stars { region: 1, count: 12 }]),
                    levels: vec![],
                },
                Region {
                    id: 3,
                    name: Cow::Borrowed("Master Peak"),
                    unlock: UnlockReq::And(vec![UnlockReq::Level(12), UnlockReq::Stars { region: 2, count: 18 }]),
                    levels: vec![],
                },
            ],
        }
    }

    /// Total stars earned across a region's levels.
    pub fn region_stars(&self, region_id: u32, stars: &HashMap<String, u8>) -> u32 {
        self.regions
            .iter()
            .find(|r| r.id == region_id)
            .map(|r| {
                r.levels
                    .iter()
                    .filter_map(|e| stars.get(e.key.as_ref()).copied())
                    .map(u32::from)
                    .sum()
            })
            .unwrap_or(0)
    }

    /// Region IDs (beyond the always-unlocked region 1) whose conditions are now
    /// met. Called at the end of `complete_level`; the result feeds `MetaDelta`.
    /// Unlock is monotonic (level/stars only grow), so a region stays unlocked.
    pub fn check_unlocks(&self, level: u32, stars: &HashMap<String, u8>) -> Vec<u32> {
        let region_stars = |rid: u32| self.region_stars(rid, stars);
        self.regions
            .iter()
            .filter(|r| r.id != 1 && r.unlock.is_met(level, &region_stars))
            .map(|r| r.id)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_phase_a_has_three_regions_one_filled() {
        let map = WorldMap::default_phase_a();
        assert_eq!(map.regions.len(), 3);
        assert!(!map.regions[0].levels.is_empty(), "region 1 is playable");
        assert!(map.regions[1].levels.is_empty(), "region 2 is a stub");
        assert!(map.regions[2].levels.is_empty(), "region 3 is a stub");
    }

    #[test]
    fn region_2_unlocks_at_level_5_and_12_stars() {
        let map = WorldMap::default_phase_a();
        let mut stars = HashMap::new();
        // 12 stars across region-1 levels.
        stars.insert("ladder_Level1".to_string(), 3u8);
        stars.insert("ladder_Level2".to_string(), 3);
        stars.insert("ladder_Level3".to_string(), 3);
        stars.insert("ladder_Level4".to_string(), 3);

        // Level 4 + 12 stars → region 2 NOT yet (needs level 5).
        assert!(map.check_unlocks(4, &stars).is_empty());
        // Level 5 + 12 stars → region 2 unlocks.
        assert_eq!(map.check_unlocks(5, &stars), vec![2]);
    }

    #[test]
    fn region_stars_sums_only_that_region() {
        let map = WorldMap::default_phase_a();
        let mut stars = HashMap::new();
        stars.insert("ladder_Level1".to_string(), 3u8);
        stars.insert("ladder_Level5".to_string(), 2);
        // Region 1 has 5 levels; only 2 have stars → 5 total.
        assert_eq!(map.region_stars(1, &stars), 5);
        // Region 2 has no levels → 0 regardless of stars.
        assert_eq!(map.region_stars(2, &stars), 0);
    }
}
