// World map progression (LOG-9 §8, upgraded for v0.5 Workshop Stamp Map /
// Collection Book).
//
// `WorldMap::workshop_v05()` ships 4 richly populated regions spanning all 4
// games (Tiling, Memory, Sokoban, Sudoku) with zero empty placeholder stubs,
// bilingual craft labels, and Collection Book query helpers.
// `WorldMap::default_phase_a()` is preserved intact for backwards compatibility
// and Phase A unit tests. Unlock is derived (never persisted) from level +
// region star totals.

use std::borrow::Cow;
use std::collections::{HashMap, HashSet};

use crate::core::{GameKind, Language};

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
    pub fn is_met(&self, level: u32, region_stars: &impl Fn(u32) -> u32) -> bool {
        match self {
            UnlockReq::Level(n) => level >= *n,
            UnlockReq::Stars { region, count } => region_stars(*region) >= *count,
            UnlockReq::And(reqs) => reqs.iter().all(|r| r.is_met(level, region_stars)),
        }
    }

    /// Return the primary `(region_id, required_stars)` gate inside this requirement, if any.
    #[allow(dead_code)] // Consumed by v0.5 Wave 2 Workshop Stamp Map UI and tests.
    pub fn required_region_stars(&self) -> Option<(u32, u32)> {
        match self {
            UnlockReq::Level(_) => None,
            UnlockReq::Stars { region, count } => Some((*region, *count)),
            UnlockReq::And(reqs) => reqs.iter().find_map(UnlockReq::required_region_stars),
        }
    }

    /// Evaluate only the star-based craft gates (ignoring legacy `Level(n)`).
    /// Returns `None` when this requirement contains no `Stars` gate at all.
    #[allow(dead_code)] // Consumed by `WorldMap::is_region_accessible_in_album`.
    fn star_gates_met(&self, region_stars: &impl Fn(u32) -> u32) -> Option<bool> {
        match self {
            UnlockReq::Level(_) => None,
            UnlockReq::Stars { region, count } => Some(region_stars(*region) >= *count),
            UnlockReq::And(reqs) => {
                let mut saw_star_gate = false;
                let mut all_met = true;
                for req in reqs {
                    if let Some(met) = req.star_gates_met(region_stars) {
                        saw_star_gate = true;
                        all_met &= met;
                    }
                }
                saw_star_gate.then_some(all_met)
            }
        }
    }
}

/// A level entry in a region — meta-side display/unlock info only. The level
/// data itself is provided by the game's `GamePlugin`.
#[derive(Clone, Debug)]
pub struct LevelEntry {
    pub key: Cow<'static, str>,
    pub display_name: Cow<'static, str>,
    pub display_name_zh: Cow<'static, str>,
    pub game: GameKind,
}

impl LevelEntry {
    const fn new(key: &'static str, display_name: &'static str, display_name_zh: &'static str, game: GameKind) -> Self {
        Self {
            key: Cow::Borrowed(key),
            display_name: Cow::Borrowed(display_name),
            display_name_zh: Cow::Borrowed(display_name_zh),
            game,
        }
    }

    /// Return the localized display name for `lang`.
    #[allow(dead_code)] // Consumed by v0.5 Wave 2 Workshop Stamp Map UI and tests.
    pub fn localized_name(&self, lang: &Language) -> &str {
        match lang {
            Language::Chinese => self.display_name_zh.as_ref(),
            Language::English => self.display_name.as_ref(),
        }
    }
}

/// A map region in the Workshop Stamp Map / Collection Book.
#[derive(Clone, Debug)]
pub struct Region {
    pub id: u32,
    pub name: Cow<'static, str>,
    pub name_zh: Cow<'static, str>,
    pub subtitle_en: Cow<'static, str>,
    pub subtitle_zh: Cow<'static, str>,
    pub unlock: UnlockReq,
    pub levels: Vec<LevelEntry>,
}

impl Region {
    /// Return the localized region name for `lang`.
    #[allow(dead_code)] // Consumed by v0.5 Wave 2 Workshop Stamp Map UI and tests.
    pub fn localized_name(&self, lang: &Language) -> &str {
        match lang {
            Language::Chinese => self.name_zh.as_ref(),
            Language::English => self.name.as_ref(),
        }
    }

    /// Return the localized region craft subtitle for `lang`.
    #[allow(dead_code)] // Consumed by v0.5 Wave 2 Workshop Stamp Map UI and tests.
    pub fn localized_subtitle(&self, lang: &Language) -> &str {
        match lang {
            Language::Chinese => self.subtitle_zh.as_ref(),
            Language::English => self.subtitle_en.as_ref(),
        }
    }
}

/// The world map: regions in unlock order. Region 1 is the default-unlocked
/// starter; later regions gate on cumulative stars (and legacy level in
/// `check_unlocks`).
#[derive(Clone, Debug)]
pub struct WorldMap {
    pub regions: Vec<Region>,
}

impl WorldMap {
    /// Phase A map: region 1 (Sprout Grove) filled with the tiling ladder levels;
    /// regions 2/3 are empty stubs with pre-seeded (non-triggerable in Phase A)
    /// unlock conditions. Preserved intact for backwards compatibility and unit tests.
    #[allow(dead_code)] // Preserved for Phase A backwards compatibility and unit tests.
    pub fn default_phase_a() -> Self {
        WorldMap {
            regions: vec![
                Region {
                    id: 1,
                    name: Cow::Borrowed("Sprout Grove"),
                    name_zh: Cow::Borrowed("萌芽木坊"),
                    subtitle_en: Cow::Borrowed("First Mortise \u{00B7} Gentle Workshop Basics"),
                    subtitle_zh: Cow::Borrowed("初试木榫 \u{00B7} 四艺启蒙长凳"),
                    unlock: UnlockReq::Level(0),
                    levels: vec![
                        LevelEntry::new("ladder_Level1", "Lv1 (6x4)", "第 1 关 (6\u{00D7}4)", GameKind::Tiling),
                        LevelEntry::new("ladder_Level2", "Lv2 (6x6)", "第 2 关 (6\u{00D7}6)", GameKind::Tiling),
                        LevelEntry::new("ladder_Level3", "Lv3 (6x9)", "第 3 关 (6\u{00D7}9)", GameKind::Tiling),
                        LevelEntry::new("ladder_Level4", "Lv4 (6x10)", "第 4 关 (6\u{00D7}10)", GameKind::Tiling),
                        LevelEntry::new("ladder_Level5", "Lv5 (6x11)", "第 5 关 (6\u{00D7}11)", GameKind::Tiling),
                    ],
                },
                Region {
                    id: 2,
                    name: Cow::Borrowed("Artisan Valley"),
                    name_zh: Cow::Borrowed("匠心山谷"),
                    subtitle_en: Cow::Borrowed("Chamfered Frames \u{00B7} Steady Joinery"),
                    subtitle_zh: Cow::Borrowed("异形木框 \u{00B7} 稳步打磨技艺"),
                    unlock: UnlockReq::And(vec![UnlockReq::Level(5), UnlockReq::Stars { region: 1, count: 12 }]),
                    levels: vec![],
                },
                Region {
                    id: 3,
                    name: Cow::Borrowed("Master Peak"),
                    name_zh: Cow::Borrowed("大师工坊"),
                    subtitle_en: Cow::Borrowed("Pegged Boards \u{00B7} Precision Craft"),
                    subtitle_zh: Cow::Borrowed("木钉阵局 \u{00B7} 精工进阶挑战"),
                    unlock: UnlockReq::And(vec![UnlockReq::Level(12), UnlockReq::Stars { region: 2, count: 18 }]),
                    levels: vec![],
                },
            ],
        }
    }

    /// v0.5 Workshop Stamp Map / Collection Book: 4 richly populated craft
    /// regions spanning Tiling, Memory Match, Sokoban, and Wood Sudoku with
    /// zero empty placeholder stubs.
    pub fn workshop_v05() -> Self {
        WorldMap {
            regions: vec![
                Region {
                    id: 1,
                    name: Cow::Borrowed("Sprout Grove"),
                    name_zh: Cow::Borrowed("萌芽木坊"),
                    subtitle_en: Cow::Borrowed("First Mortise \u{00B7} Gentle Workshop Basics"),
                    subtitle_zh: Cow::Borrowed("初试木榫 \u{00B7} 四艺启蒙长凳"),
                    unlock: UnlockReq::Level(0),
                    levels: vec![
                        LevelEntry::new(
                            "ladder_Level1",
                            "First Mortise (6\u{00D7}4)",
                            "初试木榫 (6\u{00D7}4)",
                            GameKind::Tiling,
                        ),
                        LevelEntry::new(
                            "ladder_Level2",
                            "Square Tray (6\u{00D7}6)",
                            "方寸工坊 (6\u{00D7}6)",
                            GameKind::Tiling,
                        ),
                        LevelEntry::new(
                            "ladder_Level3",
                            "Nine-Column Joinery (6\u{00D7}9)",
                            "九列匠心 (6\u{00D7}9)",
                            GameKind::Tiling,
                        ),
                        LevelEntry::new(
                            "ladder_Level4",
                            "Ten-Column Frame (6\u{00D7}10)",
                            "十列长盘 (6\u{00D7}10)",
                            GameKind::Tiling,
                        ),
                        LevelEntry::new(
                            "ladder_Level5",
                            "Full Workshop Board (6\u{00D7}11)",
                            "满盘宗师 (6\u{00D7}11)",
                            GameKind::Tiling,
                        ),
                        LevelEntry::new(
                            "memory_beginner",
                            "Memory 4\u{00D7}3 \u{00B7} Beginner",
                            "记忆入门 (4\u{00D7}3)",
                            GameKind::Memory,
                        ),
                        LevelEntry::new("sokoban_intro_1", "Sokoban Intro 1", "推箱入门 1", GameKind::Sokoban),
                        LevelEntry::new("sokoban_intro_2", "Sokoban Intro 2", "推箱入门 2", GameKind::Sokoban),
                        LevelEntry::new("sokoban_intro_3", "Sokoban Intro 3", "推箱入门 3", GameKind::Sokoban),
                        LevelEntry::new(
                            "sudoku_4x4_1",
                            "Wood Sudoku 4\u{00D7}4 #1",
                            "木质数独 4\u{00D7}4 #1",
                            GameKind::Sudoku,
                        ),
                        LevelEntry::new(
                            "sudoku_4x4_2",
                            "Wood Sudoku 4\u{00D7}4 #2",
                            "木质数独 4\u{00D7}4 #2",
                            GameKind::Sudoku,
                        ),
                        LevelEntry::new(
                            "sudoku_4x4_3",
                            "Wood Sudoku 4\u{00D7}4 #3",
                            "木质数独 4\u{00D7}4 #3",
                            GameKind::Sudoku,
                        ),
                    ],
                },
                Region {
                    id: 2,
                    name: Cow::Borrowed("Artisan Valley"),
                    name_zh: Cow::Borrowed("匠心山谷"),
                    subtitle_en: Cow::Borrowed("Chamfered Frames \u{00B7} Steady Joinery"),
                    subtitle_zh: Cow::Borrowed("异形木框 \u{00B7} 稳步打磨技艺"),
                    unlock: UnlockReq::And(vec![UnlockReq::Level(5), UnlockReq::Stars { region: 1, count: 12 }]),
                    levels: vec![
                        LevelEntry::new("tiling_stage_07", "Chamfered Corners", "斜角相框", GameKind::Tiling),
                        LevelEntry::new("tiling_stage_08", "Carpenter's L-Frame", "曲尺木盘", GameKind::Tiling),
                        LevelEntry::new("tiling_stage_09", "T-Shaped Mortise", "丁字榫槽", GameKind::Tiling),
                        LevelEntry::new("tiling_stage_10", "Side-Notched Frame", "双缺窗棂", GameKind::Tiling),
                        LevelEntry::new("tiling_stage_11", "Stepped Terrace", "阶梯木台", GameKind::Tiling),
                        LevelEntry::new("tiling_stage_12", "Octagonal Tray", "八角托盘", GameKind::Tiling),
                        LevelEntry::new(
                            "memory_easy",
                            "Memory 4\u{00D7}4 \u{00B7} Easy",
                            "记忆初级 (4\u{00D7}4)",
                            GameKind::Memory,
                        ),
                        LevelEntry::new(
                            "memory_medium",
                            "Memory 6\u{00D7}4 \u{00B7} Medium",
                            "记忆中级 (6\u{00D7}4)",
                            GameKind::Memory,
                        ),
                        LevelEntry::new(
                            "sokoban_beginner_1",
                            "Sokoban Beginner 1",
                            "推箱初级 1",
                            GameKind::Sokoban,
                        ),
                        LevelEntry::new(
                            "sokoban_beginner_2",
                            "Sokoban Beginner 2",
                            "推箱初级 2",
                            GameKind::Sokoban,
                        ),
                        LevelEntry::new(
                            "sokoban_beginner_3",
                            "Sokoban Beginner 3",
                            "推箱初级 3",
                            GameKind::Sokoban,
                        ),
                        LevelEntry::new(
                            "sokoban_beginner_4",
                            "Sokoban Beginner 4",
                            "推箱初级 4",
                            GameKind::Sokoban,
                        ),
                        LevelEntry::new(
                            "sudoku_6x6_1",
                            "Wood Sudoku 6\u{00D7}6 #1",
                            "木质数独 6\u{00D7}6 #1",
                            GameKind::Sudoku,
                        ),
                        LevelEntry::new(
                            "sudoku_6x6_2",
                            "Wood Sudoku 6\u{00D7}6 #2",
                            "木质数独 6\u{00D7}6 #2",
                            GameKind::Sudoku,
                        ),
                        LevelEntry::new(
                            "sudoku_6x6_3",
                            "Wood Sudoku 6\u{00D7}6 #3",
                            "木质数独 6\u{00D7}6 #3",
                            GameKind::Sudoku,
                        ),
                        LevelEntry::new(
                            "sudoku_6x6_4",
                            "Wood Sudoku 6\u{00D7}6 #4",
                            "木质数独 6\u{00D7}6 #4",
                            GameKind::Sudoku,
                        ),
                    ],
                },
                Region {
                    id: 3,
                    name: Cow::Borrowed("Master Peak"),
                    name_zh: Cow::Borrowed("大师工坊"),
                    subtitle_en: Cow::Borrowed("Pegged Boards \u{00B7} Precision Craft"),
                    subtitle_zh: Cow::Borrowed("木钉阵局 \u{00B7} 精工进阶挑战"),
                    unlock: UnlockReq::And(vec![UnlockReq::Level(12), UnlockReq::Stars { region: 2, count: 18 }]),
                    levels: vec![
                        LevelEntry::new("tiling_stage_13", "Single Center Peg", "独木钉", GameKind::Tiling),
                        LevelEntry::new("tiling_stage_14", "Twin Dowels", "双子木钉", GameKind::Tiling),
                        LevelEntry::new("tiling_stage_15", "Three-Star Pegs", "三星木桩", GameKind::Tiling),
                        LevelEntry::new("tiling_stage_16", "Four Pillars", "四柱回廊", GameKind::Tiling),
                        LevelEntry::new("tiling_stage_17", "Plum-Blossom Pegs", "梅花五钉", GameKind::Tiling),
                        LevelEntry::new("tiling_stage_18", "Six-Peg Loom", "六星棋盘", GameKind::Tiling),
                        LevelEntry::new(
                            "full",
                            "Full Board (6\u{00D7}11)",
                            "经典满盘 (6\u{00D7}11)",
                            GameKind::Tiling,
                        ),
                        LevelEntry::new(
                            "memory_hard",
                            "Memory 6\u{00D7}5 \u{00B7} Hard",
                            "记忆高级 (6\u{00D7}5)",
                            GameKind::Memory,
                        ),
                        LevelEntry::new(
                            "sokoban_intermediate_1",
                            "Sokoban Intermediate 1",
                            "推箱中级 1",
                            GameKind::Sokoban,
                        ),
                        LevelEntry::new(
                            "sokoban_intermediate_2",
                            "Sokoban Intermediate 2",
                            "推箱中级 2",
                            GameKind::Sokoban,
                        ),
                        LevelEntry::new(
                            "sokoban_intermediate_3",
                            "Sokoban Intermediate 3",
                            "推箱中级 3",
                            GameKind::Sokoban,
                        ),
                        LevelEntry::new(
                            "sokoban_intermediate_4",
                            "Sokoban Intermediate 4",
                            "推箱中级 4",
                            GameKind::Sokoban,
                        ),
                        LevelEntry::new(
                            "sudoku_9x9_1",
                            "Wood Sudoku 9\u{00D7}9 #1",
                            "木质数独 9\u{00D7}9 #1",
                            GameKind::Sudoku,
                        ),
                        LevelEntry::new(
                            "sudoku_9x9_2",
                            "Wood Sudoku 9\u{00D7}9 #2",
                            "木质数独 9\u{00D7}9 #2",
                            GameKind::Sudoku,
                        ),
                        LevelEntry::new(
                            "sudoku_9x9_3",
                            "Wood Sudoku 9\u{00D7}9 #3",
                            "木质数独 9\u{00D7}9 #3",
                            GameKind::Sudoku,
                        ),
                        LevelEntry::new(
                            "sudoku_9x9_4",
                            "Wood Sudoku 9\u{00D7}9 #4",
                            "木质数独 9\u{00D7}9 #4",
                            GameKind::Sudoku,
                        ),
                    ],
                },
                Region {
                    id: 4,
                    name: Cow::Borrowed("Craft Sanctuary"),
                    name_zh: Cow::Borrowed("典藏秘境"),
                    subtitle_en: Cow::Borrowed("Master Silhouettes \u{00B7} Heirloom Trials"),
                    subtitle_zh: Cow::Borrowed("匠师剪影 \u{00B7} 典藏终章试炼"),
                    unlock: UnlockReq::And(vec![UnlockReq::Level(18), UnlockReq::Stars { region: 3, count: 24 }]),
                    levels: vec![
                        LevelEntry::new("tiling_stage_19", "Courtyard Frame", "四合庭院", GameKind::Tiling),
                        LevelEntry::new("tiling_stage_20", "Arch Bridge", "拱桥凌波", GameKind::Tiling),
                        LevelEntry::new("tiling_stage_21", "Twin Courtyards", "双井天井", GameKind::Tiling),
                        LevelEntry::new("tiling_stage_22", "Asymmetric Pavilion", "错落亭台", GameKind::Tiling),
                        LevelEntry::new("tiling_stage_23", "Lantern Lattice", "回字木雕", GameKind::Tiling),
                        LevelEntry::new("tiling_stage_24", "Master's Crown", "匠师冠冕", GameKind::Tiling),
                        LevelEntry::new(
                            "sokoban_advanced_1",
                            "Sokoban Advanced 1",
                            "推箱高级 1",
                            GameKind::Sokoban,
                        ),
                        LevelEntry::new(
                            "sokoban_advanced_2",
                            "Sokoban Advanced 2",
                            "推箱高级 2",
                            GameKind::Sokoban,
                        ),
                        LevelEntry::new(
                            "sokoban_advanced_3",
                            "Sokoban Advanced 3",
                            "推箱高级 3",
                            GameKind::Sokoban,
                        ),
                        LevelEntry::new(
                            "sokoban_advanced_4",
                            "Sokoban Advanced 4",
                            "推箱高级 4",
                            GameKind::Sokoban,
                        ),
                        LevelEntry::new(
                            "sudoku_9x9_5",
                            "Wood Sudoku 9\u{00D7}9 #5",
                            "木质数独 9\u{00D7}9 #5",
                            GameKind::Sudoku,
                        ),
                        LevelEntry::new(
                            "sudoku_9x9_6",
                            "Wood Sudoku 9\u{00D7}9 #6",
                            "木质数独 9\u{00D7}9 #6",
                            GameKind::Sudoku,
                        ),
                    ],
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

    /// Whether `region_id` is strictly unlocked under `UnlockReq::is_met`.
    /// Region 1 is always unlocked (when present); unknown region IDs return `false`.
    #[allow(dead_code)] // Consumed by v0.5 Wave 2 Workshop Stamp Map UI and tests.
    pub fn is_region_unlocked(&self, region_id: u32, level: u32, stars: &HashMap<String, u8>) -> bool {
        let Some(region) = self.regions.iter().find(|r| r.id == region_id) else {
            return false;
        };
        if region.id == 1 {
            return true;
        }
        let region_stars = |rid: u32| self.region_stars(rid, stars);
        region.unlock.is_met(level, &region_stars)
    }

    /// Stamp progress `(stamped_in_region, total_in_region)` for `region_id`.
    /// Unknown region IDs return `(0, 0)`.
    #[allow(dead_code)] // Consumed by v0.5 Wave 2 Workshop Stamp Map UI and tests.
    pub fn region_stamp_progress(&self, region_id: u32, cleared: &HashSet<String>) -> (usize, usize) {
        self.regions
            .iter()
            .find(|r| r.id == region_id)
            .map(|r| {
                let stamped = r.levels.iter().filter(|e| cleared.contains(e.key.as_ref())).count();
                (stamped, r.levels.len())
            })
            .unwrap_or((0, 0))
    }

    /// Maximum attainable stars in `region_id` (`levels.len() as u32 * 3`).
    /// Unknown region IDs return `0`.
    #[allow(dead_code)] // Consumed by v0.5 Wave 2 Workshop Stamp Map UI and tests.
    pub fn region_max_stars(&self, region_id: u32) -> u32 {
        self.regions
            .iter()
            .find(|r| r.id == region_id)
            .map(|r| r.levels.len() as u32 * 3)
            .unwrap_or(0)
    }

    /// Crisp bilingual craft-framed unlock goal string for a locked region in
    /// the Workshop Collection Book, or `None` when the region is already open
    /// (Region 1, craft star gate already met, or unknown region ID).
    ///
    /// Uses pure craft star framing (e.g. `"需在萌芽木坊累计 12★ (当前 6/12★)"`
    /// / `"Earn 12★ in Sprout Grove (6/12★)"`) with zero F2P `EXP`/`Lv.` jargon
    /// and only verified crisp glyphs.
    #[allow(dead_code)] // Consumed by v0.5 Wave 2 Workshop Stamp Map UI and tests.
    pub fn region_unlock_summary(
        &self,
        region_id: u32,
        lang: &Language,
        stars: &HashMap<String, u8>,
    ) -> Option<String> {
        let region = self.regions.iter().find(|r| r.id == region_id)?;
        if region.id == 1 {
            return None;
        }
        let (prereq_id, required) = region.unlock.required_region_stars()?;
        let earned = self.region_stars(prereq_id, stars);
        if earned >= required {
            return None;
        }
        let prereq_name: Cow<'_, str> = self
            .regions
            .iter()
            .find(|r| r.id == prereq_id)
            .map(|r| Cow::Borrowed(r.localized_name(lang)))
            .unwrap_or_else(|| match lang {
                Language::Chinese => Cow::Owned(format!("第 {prereq_id} 区域")),
                Language::English => Cow::Owned(format!("Region {prereq_id}")),
            });
        Some(match lang {
            Language::Chinese => {
                format!("需在{prereq_name}累计 {required}\u{2605} (当前 {earned}/{required}\u{2605})")
            }
            Language::English => {
                format!("Earn {required}\u{2605} in {prereq_name} ({earned}/{required}\u{2605})")
            }
        })
    }

    /// Craft-friendly accessibility check for the Workshop Collection Book.
    ///
    /// Region 1 is always accessible. Later regions unlock in the Collection
    /// Book when EITHER `is_region_unlocked` holds OR the region's craft star
    /// gate is met (`12★` in Region 1 -> Region 2, `18★` in Region 2 -> Region 3,
    /// `24★` in Region 3 -> Region 4), allowing pure Craft players to explore
    /// later regions naturally without grinding legacy `exp` while keeping
    /// `check_unlocks` 100% exact for legacy progression tests.
    #[allow(dead_code)] // Consumed by v0.5 Wave 2 Workshop Stamp Map UI and tests.
    pub fn is_region_accessible_in_album(
        &self,
        region_id: u32,
        _cleared: &HashSet<String>,
        stars: &HashMap<String, u8>,
        level: u32,
    ) -> bool {
        let Some(region) = self.regions.iter().find(|r| r.id == region_id) else {
            return false;
        };
        if region.id == 1 {
            return true;
        }
        if self.is_region_unlocked(region_id, level, stars) {
            return true;
        }
        let region_stars = |rid: u32| self.region_stars(rid, stars);
        region.unlock.star_gates_met(&region_stars).unwrap_or(false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Mirrors `src/ui/mod.rs`'s verified crisp glyph predicate (macOS PingFang SC + iced).
    fn is_verified_crisp_glyph(ch: char) -> bool {
        if ch.is_ascii() {
            return true;
        }
        if matches!(
            ch,
            '\u{2190}' | '\u{2192}' | '\u{2191}' | '\u{2193}' | '\u{2605}' | '\u{00B7}' | '\u{00D7}' | '\u{2014}'
        ) {
            return true;
        }
        matches!(
            ch as u32,
            0x3000..=0x303F | 0x4E00..=0x9FFF | 0xFF00..=0xFFEF
        )
    }

    fn assert_no_tofu_glyphs(context: &str, s: &str) {
        assert!(!s.is_empty(), "{context}: string must not be empty");
        for ch in s.chars() {
            assert!(
                (ch as u32) < 0x1F000,
                "{context}: emoji codepoint U+{:04X} ({ch}) in {s:?}",
                ch as u32
            );
            assert!(
                is_verified_crisp_glyph(ch),
                "{context}: tofu-prone/unverified glyph U+{:04X} ({ch}) in {s:?}",
                ch as u32
            );
        }
    }

    fn assert_no_f2p_jargon(context: &str, s: &str) {
        let lower = s.to_ascii_lowercase();
        for forbidden in ["exp", "lv.", "xp", "coin", "经验", "等级", "金币"] {
            assert!(
                !lower.contains(forbidden),
                "{context}: contains forbidden F2P term {forbidden:?} in {s:?}"
            );
        }
    }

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

    #[test]
    fn workshop_v05_has_four_populated_regions_unique_keys_and_all_four_games() {
        let map = WorldMap::workshop_v05();
        assert_eq!(map.regions.len(), 4);

        let expected_ids = [1, 2, 3, 4];
        let expected_counts = [12, 16, 16, 12];
        let mut seen_keys = HashSet::new();
        let mut seen_games = HashSet::new();

        for (idx, region) in map.regions.iter().enumerate() {
            assert_eq!(region.id, expected_ids[idx]);
            assert!(!region.levels.is_empty(), "region {} must not be empty", region.id);
            assert_eq!(region.levels.len(), expected_counts[idx]);
            assert_eq!(map.region_max_stars(region.id), expected_counts[idx] as u32 * 3);

            for entry in &region.levels {
                assert!(
                    seen_keys.insert(entry.key.as_ref()),
                    "duplicate level key {:?} in region {}",
                    entry.key,
                    region.id
                );
                seen_games.insert(entry.game);

                // Verify GameKind matches the key prefix.
                let k = entry.key.as_ref();
                match entry.game {
                    GameKind::Tiling => assert!(
                        k.starts_with("ladder_Level") || k.starts_with("tiling_stage_") || k == "full",
                        "unexpected tiling key {k}"
                    ),
                    GameKind::Memory => assert!(k.starts_with("memory_"), "unexpected memory key {k}"),
                    GameKind::Sokoban => assert!(k.starts_with("sokoban_"), "unexpected sokoban key {k}"),
                    GameKind::Sudoku => assert!(k.starts_with("sudoku_"), "unexpected sudoku key {k}"),
                }
            }
        }

        assert_eq!(seen_keys.len(), 56);
        assert_eq!(map.region_max_stars(99), 0);
        assert!(seen_games.contains(&GameKind::Tiling));
        assert!(seen_games.contains(&GameKind::Memory));
        assert!(seen_games.contains(&GameKind::Sokoban));
        assert!(seen_games.contains(&GameKind::Sudoku));
    }

    #[test]
    fn workshop_v05_all_bilingual_strings_are_tofu_free_and_craft_framed() {
        let map = WorldMap::workshop_v05();
        let empty_stars = HashMap::new();
        let mut partial_stars = HashMap::new();
        partial_stars.insert("ladder_Level1".to_string(), 3);
        partial_stars.insert("ladder_Level2".to_string(), 3);
        partial_stars.insert("tiling_stage_07".to_string(), 3);
        partial_stars.insert("tiling_stage_13".to_string(), 3);

        for region in &map.regions {
            assert_ne!(
                region.localized_name(&Language::English),
                region.localized_name(&Language::Chinese)
            );
            assert_ne!(
                region.localized_subtitle(&Language::English),
                region.localized_subtitle(&Language::Chinese)
            );

            for lang in [Language::Chinese, Language::English] {
                let rname = region.localized_name(&lang);
                let rsub = region.localized_subtitle(&lang);
                assert_no_tofu_glyphs(&format!("region {} name ({lang:?})", region.id), rname);
                assert_no_f2p_jargon(&format!("region {} name ({lang:?})", region.id), rname);
                assert_no_tofu_glyphs(&format!("region {} subtitle ({lang:?})", region.id), rsub);
                assert_no_f2p_jargon(&format!("region {} subtitle ({lang:?})", region.id), rsub);

                for stars in [&empty_stars, &partial_stars] {
                    if let Some(summary) = map.region_unlock_summary(region.id, &lang, stars) {
                        assert_no_tofu_glyphs(&format!("region {} summary ({lang:?})", region.id), &summary);
                        assert_no_f2p_jargon(&format!("region {} summary ({lang:?})", region.id), &summary);
                    }
                }
            }

            for entry in &region.levels {
                assert_ne!(
                    entry.localized_name(&Language::English),
                    entry.localized_name(&Language::Chinese)
                );
                for lang in [Language::Chinese, Language::English] {
                    let lname = entry.localized_name(&lang);
                    assert_no_tofu_glyphs(&format!("level {} ({lang:?})", entry.key), lname);
                    assert_no_f2p_jargon(&format!("level {} ({lang:?})", entry.key), lname);
                }
            }
        }
    }

    #[test]
    fn region_stamp_progress_tracks_only_levels_in_target_region() {
        let map = WorldMap::workshop_v05();
        let mut cleared = HashSet::new();

        assert_eq!(map.region_stamp_progress(1, &cleared), (0, 12));
        assert_eq!(map.region_stamp_progress(2, &cleared), (0, 16));
        assert_eq!(map.region_stamp_progress(3, &cleared), (0, 16));
        assert_eq!(map.region_stamp_progress(4, &cleared), (0, 12));
        assert_eq!(map.region_stamp_progress(99, &cleared), (0, 0));

        cleared.insert("ladder_Level1".to_string());
        cleared.insert("memory_beginner".to_string());
        cleared.insert("sudoku_4x4_1".to_string());
        cleared.insert("unrelated_custom_level".to_string());
        cleared.insert("tiling_stage_07".to_string());

        assert_eq!(map.region_stamp_progress(1, &cleared), (3, 12));
        assert_eq!(map.region_stamp_progress(2, &cleared), (1, 16));
        assert_eq!(map.region_stamp_progress(3, &cleared), (0, 16));

        for entry in &map.regions[3].levels {
            cleared.insert(entry.key.to_string());
        }
        assert_eq!(map.region_stamp_progress(4, &cleared), (12, 12));
    }

    #[test]
    fn region_unlock_summary_reports_exact_bilingual_star_goals_until_met() {
        let map = WorldMap::workshop_v05();
        let mut stars = HashMap::new();

        // Region 1 is always unlocked.
        assert_eq!(map.region_unlock_summary(1, &Language::Chinese, &stars), None);
        assert_eq!(map.region_unlock_summary(1, &Language::English, &stars), None);
        assert_eq!(map.region_unlock_summary(99, &Language::English, &stars), None);

        // Region 2 at 6/12 stars in Sprout Grove.
        stars.insert("ladder_Level1".to_string(), 3);
        stars.insert("sudoku_4x4_1".to_string(), 3);
        assert_eq!(
            map.region_unlock_summary(2, &Language::Chinese, &stars).as_deref(),
            Some("需在萌芽木坊累计 12\u{2605} (当前 6/12\u{2605})")
        );
        assert_eq!(
            map.region_unlock_summary(2, &Language::English, &stars).as_deref(),
            Some("Earn 12\u{2605} in Sprout Grove (6/12\u{2605})")
        );

        // Once 12★ earned in Sprout Grove, summary clears to None.
        stars.insert("memory_beginner".to_string(), 3);
        stars.insert("sokoban_intro_1".to_string(), 3);
        assert_eq!(map.region_unlock_summary(2, &Language::Chinese, &stars), None);
        assert_eq!(map.region_unlock_summary(2, &Language::English, &stars), None);

        // Region 3 locked at 0/18 in Artisan Valley, clears at 18★.
        assert_eq!(
            map.region_unlock_summary(3, &Language::Chinese, &stars).as_deref(),
            Some("需在匠心山谷累计 18\u{2605} (当前 0/18\u{2605})")
        );
        assert_eq!(
            map.region_unlock_summary(3, &Language::English, &stars).as_deref(),
            Some("Earn 18\u{2605} in Artisan Valley (0/18\u{2605})")
        );
        for key in [
            "tiling_stage_07",
            "tiling_stage_08",
            "memory_easy",
            "sokoban_beginner_1",
            "sudoku_6x6_1",
            "sudoku_6x6_2",
        ] {
            stars.insert(key.to_string(), 3);
        }
        assert_eq!(map.region_unlock_summary(3, &Language::English, &stars), None);

        // Region 4 locked at 0/24 in Master Peak, clears at 24★.
        assert_eq!(
            map.region_unlock_summary(4, &Language::Chinese, &stars).as_deref(),
            Some("需在大师工坊累计 24\u{2605} (当前 0/24\u{2605})")
        );
        assert_eq!(
            map.region_unlock_summary(4, &Language::English, &stars).as_deref(),
            Some("Earn 24\u{2605} in Master Peak (0/24\u{2605})")
        );
        for key in [
            "tiling_stage_13",
            "tiling_stage_14",
            "tiling_stage_15",
            "full",
            "memory_hard",
            "sokoban_intermediate_1",
            "sudoku_9x9_1",
            "sudoku_9x9_2",
        ] {
            stars.insert(key.to_string(), 3);
        }
        assert_eq!(map.region_unlock_summary(4, &Language::English, &stars), None);
    }

    #[test]
    fn is_region_unlocked_and_album_accessibility_progression() {
        let map = WorldMap::workshop_v05();
        let cleared = HashSet::new();
        let mut stars = HashMap::new();

        // Region 1 is always unlocked & accessible; unknown region is never accessible.
        assert!(map.is_region_unlocked(1, 0, &stars));
        assert!(map.is_region_accessible_in_album(1, &cleared, &stars, 0));
        assert!(!map.is_region_unlocked(99, 100, &stars));
        assert!(!map.is_region_accessible_in_album(99, &cleared, &stars, 100));

        // 11★ in Region 1: Region 2 still locked even at level 5.
        stars.insert("ladder_Level1".to_string(), 3);
        stars.insert("ladder_Level2".to_string(), 3);
        stars.insert("memory_beginner".to_string(), 3);
        stars.insert("sudoku_4x4_1".to_string(), 2);
        assert_eq!(map.region_stars(1, &stars), 11);
        assert!(!map.is_region_unlocked(2, 5, &stars));
        assert!(!map.is_region_accessible_in_album(2, &cleared, &stars, 5));

        // 12★ in Region 1 at level 0: strict `is_region_unlocked` stays false
        // (preserving legacy Level(5) gate), while Collection Book opens Region 2!
        stars.insert("sudoku_4x4_1".to_string(), 3);
        assert_eq!(map.region_stars(1, &stars), 12);
        assert!(!map.is_region_unlocked(2, 0, &stars));
        assert!(map.is_region_unlocked(2, 5, &stars));
        assert!(map.is_region_accessible_in_album(2, &cleared, &stars, 0));
        assert!(map.is_region_accessible_in_album(2, &cleared, &stars, 5));

        // Region 3 needs 18★ in Region 2 (17★ stays locked, 18★ opens at level 0).
        for key in [
            "tiling_stage_07",
            "tiling_stage_08",
            "tiling_stage_09",
            "memory_easy",
            "sokoban_beginner_1",
        ] {
            stars.insert(key.to_string(), 3);
        }
        stars.insert("sudoku_6x6_1".to_string(), 2);
        assert_eq!(map.region_stars(2, &stars), 17);
        assert!(!map.is_region_accessible_in_album(3, &cleared, &stars, 12));
        stars.insert("sudoku_6x6_1".to_string(), 3);
        assert_eq!(map.region_stars(2, &stars), 18);
        assert!(!map.is_region_unlocked(3, 0, &stars));
        assert!(map.is_region_unlocked(3, 12, &stars));
        assert!(map.is_region_accessible_in_album(3, &cleared, &stars, 0));

        // Region 4 needs 24★ in Region 3 (23★ stays locked, 24★ opens at level 0).
        for key in [
            "tiling_stage_13",
            "tiling_stage_14",
            "tiling_stage_15",
            "tiling_stage_16",
            "full",
            "memory_hard",
            "sokoban_intermediate_1",
        ] {
            stars.insert(key.to_string(), 3);
        }
        stars.insert("sudoku_9x9_1".to_string(), 2);
        assert_eq!(map.region_stars(3, &stars), 23);
        assert!(!map.is_region_accessible_in_album(4, &cleared, &stars, 18));
        stars.insert("sudoku_9x9_1".to_string(), 3);
        assert_eq!(map.region_stars(3, &stars), 24);
        assert!(!map.is_region_unlocked(4, 0, &stars));
        assert!(map.is_region_unlocked(4, 18, &stars));
        assert!(map.is_region_accessible_in_album(4, &cleared, &stars, 0));
        assert_eq!(map.check_unlocks(18, &stars), vec![2, 3, 4]);
    }
}
