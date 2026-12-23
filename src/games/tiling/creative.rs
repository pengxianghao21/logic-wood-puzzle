// 创意模式图案（26 套工坊剪影蓝图，分 5 大主题）

use serde::{Deserialize, Serialize};

use crate::core::Language;

/// 创意蓝图分类
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum CreativeCategory {
    Nature,
    Animals,
    Architecture,
    Vehicles,
    Workshop,
}

impl CreativeCategory {
    /// 所有创意分类（固定展示顺序）
    #[allow(dead_code)] // Consumed by Wave 2 UI creative filter tabs
    pub const fn all() -> [CreativeCategory; 5] {
        [
            CreativeCategory::Nature,
            CreativeCategory::Animals,
            CreativeCategory::Architecture,
            CreativeCategory::Vehicles,
            CreativeCategory::Workshop,
        ]
    }

    /// 分类的双语名称（零豆腐字）
    #[allow(dead_code)] // Consumed by Wave 2 UI creative filter tabs
    pub fn name(&self, lang: &Language) -> &'static str {
        match (lang, self) {
            (Language::Chinese, CreativeCategory::Nature) => "自然",
            (Language::English, CreativeCategory::Nature) => "Nature",
            (Language::Chinese, CreativeCategory::Animals) => "动物",
            (Language::English, CreativeCategory::Animals) => "Animals",
            (Language::Chinese, CreativeCategory::Architecture) => "建筑",
            (Language::English, CreativeCategory::Architecture) => "Architecture",
            (Language::Chinese, CreativeCategory::Vehicles) => "载具",
            (Language::English, CreativeCategory::Vehicles) => "Vehicles",
            (Language::Chinese, CreativeCategory::Workshop) => "工坊",
            (Language::English, CreativeCategory::Workshop) => "Workshop",
        }
    }
}

/// 创意模式图案（保留原有 5 个变体名称以确保存档与 serde 兼容，共 26 个）
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum CreativePattern {
    // Original 5 (preserved verbatim for serde backwards compatibility)
    Robot,
    Flower,
    Rocket,
    Heart,
    House,
    // Nature
    Tree,
    Pine,
    Mushroom,
    Leaf,
    Star,
    // Animals
    Butterfly,
    Cat,
    Whale,
    Owl,
    Fish,
    // Architecture
    Castle,
    Bridge,
    Lighthouse,
    // Vehicles
    Sailboat,
    Train,
    Car,
    // Workshop
    Crown,
    Anchor,
    Bell,
    Key,
    TeaCup,
}

/// Helper: convert a 6×11 ASCII mask (`#` = target cell, `.` = empty) into
/// duplicate-free `(row, col)` coordinates strictly within `0..6 × 0..11`.
fn cells_from_mask(rows: [&str; 6]) -> Vec<(usize, usize)> {
    let mut cells = Vec::new();
    for (r, line) in rows.iter().enumerate() {
        debug_assert_eq!(line.len(), 11, "creative silhouette row must be 11 columns wide");
        for (c, ch) in line.bytes().enumerate() {
            if ch == b'#' && c < 11 {
                cells.push((r, c));
            }
        }
    }
    cells
}

impl CreativePattern {
    /// 所有可用图案（26 套）
    pub fn all() -> Vec<CreativePattern> {
        vec![
            CreativePattern::Robot,
            CreativePattern::Flower,
            CreativePattern::Rocket,
            CreativePattern::Heart,
            CreativePattern::House,
            CreativePattern::Tree,
            CreativePattern::Pine,
            CreativePattern::Mushroom,
            CreativePattern::Leaf,
            CreativePattern::Star,
            CreativePattern::Butterfly,
            CreativePattern::Cat,
            CreativePattern::Whale,
            CreativePattern::Owl,
            CreativePattern::Fish,
            CreativePattern::Castle,
            CreativePattern::Bridge,
            CreativePattern::Lighthouse,
            CreativePattern::Sailboat,
            CreativePattern::Train,
            CreativePattern::Car,
            CreativePattern::Crown,
            CreativePattern::Anchor,
            CreativePattern::Bell,
            CreativePattern::Key,
            CreativePattern::TeaCup,
        ]
    }

    /// 按分类筛选创意图案
    #[allow(dead_code)] // Consumed by Wave 2 UI creative gallery
    pub fn by_category(category: CreativeCategory) -> Vec<CreativePattern> {
        Self::all().into_iter().filter(|p| p.category() == category).collect()
    }

    /// 图案所属分类
    #[allow(dead_code)] // Consumed by Wave 2 UI creative gallery
    pub const fn category(&self) -> CreativeCategory {
        match self {
            CreativePattern::Flower
            | CreativePattern::Tree
            | CreativePattern::Pine
            | CreativePattern::Mushroom
            | CreativePattern::Leaf
            | CreativePattern::Star => CreativeCategory::Nature,
            CreativePattern::Butterfly
            | CreativePattern::Cat
            | CreativePattern::Whale
            | CreativePattern::Owl
            | CreativePattern::Fish => CreativeCategory::Animals,
            CreativePattern::House
            | CreativePattern::Castle
            | CreativePattern::Bridge
            | CreativePattern::Lighthouse => CreativeCategory::Architecture,
            CreativePattern::Rocket | CreativePattern::Sailboat | CreativePattern::Train | CreativePattern::Car => {
                CreativeCategory::Vehicles
            }
            CreativePattern::Robot
            | CreativePattern::Heart
            | CreativePattern::Crown
            | CreativePattern::Anchor
            | CreativePattern::Bell
            | CreativePattern::Key
            | CreativePattern::TeaCup => CreativeCategory::Workshop,
        }
    }

    /// 图案双语名称（零豆腐字）
    pub fn name(&self, lang: &Language) -> &'static str {
        match (lang, self) {
            (Language::Chinese, CreativePattern::Robot) => "机器人",
            (Language::English, CreativePattern::Robot) => "Robot",
            (Language::Chinese, CreativePattern::Flower) => "小花",
            (Language::English, CreativePattern::Flower) => "Flower",
            (Language::Chinese, CreativePattern::Rocket) => "火箭",
            (Language::English, CreativePattern::Rocket) => "Rocket",
            (Language::Chinese, CreativePattern::Heart) => "爱心",
            (Language::English, CreativePattern::Heart) => "Heart",
            (Language::Chinese, CreativePattern::House) => "小屋",
            (Language::English, CreativePattern::House) => "House",
            (Language::Chinese, CreativePattern::Tree) => "大树",
            (Language::English, CreativePattern::Tree) => "Tree",
            (Language::Chinese, CreativePattern::Pine) => "松树",
            (Language::English, CreativePattern::Pine) => "Pine",
            (Language::Chinese, CreativePattern::Mushroom) => "蘑菇",
            (Language::English, CreativePattern::Mushroom) => "Mushroom",
            (Language::Chinese, CreativePattern::Leaf) => "树叶",
            (Language::English, CreativePattern::Leaf) => "Leaf",
            (Language::Chinese, CreativePattern::Star) => "星星",
            (Language::English, CreativePattern::Star) => "Star",
            (Language::Chinese, CreativePattern::Butterfly) => "蝴蝶",
            (Language::English, CreativePattern::Butterfly) => "Butterfly",
            (Language::Chinese, CreativePattern::Cat) => "小猫",
            (Language::English, CreativePattern::Cat) => "Cat",
            (Language::Chinese, CreativePattern::Whale) => "鲸鱼",
            (Language::English, CreativePattern::Whale) => "Whale",
            (Language::Chinese, CreativePattern::Owl) => "猫头鹰",
            (Language::English, CreativePattern::Owl) => "Owl",
            (Language::Chinese, CreativePattern::Fish) => "小鱼",
            (Language::English, CreativePattern::Fish) => "Fish",
            (Language::Chinese, CreativePattern::Castle) => "城堡",
            (Language::English, CreativePattern::Castle) => "Castle",
            (Language::Chinese, CreativePattern::Bridge) => "拱桥",
            (Language::English, CreativePattern::Bridge) => "Bridge",
            (Language::Chinese, CreativePattern::Lighthouse) => "灯塔",
            (Language::English, CreativePattern::Lighthouse) => "Lighthouse",
            (Language::Chinese, CreativePattern::Sailboat) => "帆船",
            (Language::English, CreativePattern::Sailboat) => "Sailboat",
            (Language::Chinese, CreativePattern::Train) => "火车",
            (Language::English, CreativePattern::Train) => "Train",
            (Language::Chinese, CreativePattern::Car) => "汽车",
            (Language::English, CreativePattern::Car) => "Car",
            (Language::Chinese, CreativePattern::Crown) => "皇冠",
            (Language::English, CreativePattern::Crown) => "Crown",
            (Language::Chinese, CreativePattern::Anchor) => "船锚",
            (Language::English, CreativePattern::Anchor) => "Anchor",
            (Language::Chinese, CreativePattern::Bell) => "铃铛",
            (Language::English, CreativePattern::Bell) => "Bell",
            (Language::Chinese, CreativePattern::Key) => "钥匙",
            (Language::English, CreativePattern::Key) => "Key",
            (Language::Chinese, CreativePattern::TeaCup) => "茶杯",
            (Language::English, CreativePattern::TeaCup) => "Tea Cup",
        }
    }

    /// 图案的目标格子（在 6×11 底盘上的坐标）
    /// 返回需要填充的 (row, col) 列表
    pub fn target_cells(&self) -> Vec<(usize, usize)> {
        match self {
            CreativePattern::Robot => {
                // 机器人造型 (43 格)
                let mut cells = Vec::new();
                for c in 3..=7 {
                    cells.push((0, c));
                    cells.push((1, c));
                }
                for r in 2..=4 {
                    for c in 2..=8 {
                        cells.push((r, c));
                    }
                }
                for c in 3..=4 {
                    cells.push((5, c));
                }
                for c in 6..=7 {
                    cells.push((5, c));
                }
                for r in 2..=3 {
                    cells.push((r, 0));
                    cells.push((r, 1));
                }
                for r in 2..=3 {
                    cells.push((r, 9));
                    cells.push((r, 10));
                }
                cells
            }
            CreativePattern::Flower => {
                // 花朵造型 (28 格)
                let mut cells = Vec::new();
                for c in 4..=6 {
                    cells.push((0, c));
                    cells.push((1, c));
                }
                for r in 2..=3 {
                    for c in 2..=3 {
                        cells.push((r, c));
                    }
                }
                for r in 2..=3 {
                    for c in 4..=6 {
                        cells.push((r, c));
                    }
                }
                for r in 2..=3 {
                    for c in 7..=8 {
                        cells.push((r, c));
                    }
                }
                for c in 4..=6 {
                    cells.push((4, c));
                }
                cells.push((5, 5));
                cells.push((5, 3));
                cells.push((5, 4));
                cells.push((5, 6));
                cells.push((5, 7));
                cells
            }
            CreativePattern::Rocket => {
                // 火箭造型 (30 格)
                let mut cells = Vec::new();
                for c in 4..=6 {
                    cells.push((0, c));
                }
                for r in 1..=3 {
                    for c in 3..=7 {
                        cells.push((r, c));
                    }
                }
                for c in 2..=8 {
                    cells.push((4, c));
                }
                for c in 4..=6 {
                    cells.push((5, c));
                }
                cells.push((4, 1));
                cells.push((4, 9));
                cells
            }
            CreativePattern::Heart => {
                // 爱心造型 (44 格)
                let mut cells = Vec::new();
                for c in 1..=3 {
                    cells.push((0, c));
                }
                for c in 6..=8 {
                    cells.push((0, c));
                }
                for c in 0..=9 {
                    cells.push((1, c));
                }
                for c in 0..=9 {
                    cells.push((2, c));
                }
                for c in 1..=8 {
                    cells.push((3, c));
                }
                for c in 2..=7 {
                    cells.push((4, c));
                }
                for c in 3..=6 {
                    cells.push((5, c));
                }
                cells
            }
            CreativePattern::House => {
                // 小屋造型 (46 格)
                let mut cells = Vec::new();
                for c in 4..=6 {
                    cells.push((0, c));
                }
                for c in 2..=8 {
                    cells.push((1, c));
                }
                for r in 2..=4 {
                    for c in 1..=9 {
                        cells.push((r, c));
                    }
                }
                for c in 1..=9 {
                    cells.push((5, c));
                }
                cells
            }
            CreativePattern::Tree => cells_from_mask([
                "...#####...",
                "..#######..",
                ".#########.",
                "..#######..",
                "....###....",
                "...#####...",
            ]),
            CreativePattern::Pine => cells_from_mask([
                ".....#.....",
                "....###....",
                "...#####...",
                "..#######..",
                ".#########.",
                "....###....",
            ]),
            CreativePattern::Mushroom => cells_from_mask([
                "...#####...",
                ".#########.",
                "###########",
                "....###....",
                "....###....",
                "...#####...",
            ]),
            CreativePattern::Leaf => cells_from_mask([
                ".....#####.",
                "...########",
                "..########.",
                ".########..",
                "..#####....",
                ".##........",
            ]),
            CreativePattern::Star => cells_from_mask([
                ".....#.....",
                "....###....",
                "###########",
                "..#######..",
                "..###.###..",
                ".##.....##.",
            ]),
            CreativePattern::Butterfly => cells_from_mask([
                ".##.....##.",
                "####...####",
                ".#########.",
                ".#########.",
                "####...####",
                ".##.....##.",
            ]),
            CreativePattern::Cat => cells_from_mask([
                "..##...##..",
                "..#######..",
                "..#######..",
                "...#####...",
                "..########.",
                "..######.##",
            ]),
            CreativePattern::Whale => cells_from_mask([
                "..#####...#",
                ".#######.##",
                "##########.",
                "##########.",
                ".#######.##",
                "..#####....",
            ]),
            CreativePattern::Owl => cells_from_mask([
                "..##...##..",
                "..#######..",
                ".#########.",
                ".#########.",
                "..#######..",
                "...##.##...",
            ]),
            CreativePattern::Fish => cells_from_mask([
                "....###...#",
                "..######.##",
                ".#########.",
                ".#########.",
                "..######.##",
                "....###...#",
            ]),
            CreativePattern::Castle => cells_from_mask([
                "##..###..##",
                "##..###..##",
                "###########",
                "###########",
                "####...####",
                "####...####",
            ]),
            CreativePattern::Bridge => cells_from_mask([
                "...#####...",
                ".#########.",
                "###########",
                "###.....###",
                "###.....###",
                "###.....###",
            ]),
            CreativePattern::Lighthouse => cells_from_mask([
                "....###....",
                "...#####...",
                "....###....",
                "...#####...",
                "...#####...",
                "..#######..",
            ]),
            CreativePattern::Sailboat => cells_from_mask([
                "....##.....",
                "....###....",
                "...#####...",
                "..#######..",
                "###########",
                "..#######..",
            ]),
            CreativePattern::Train => cells_from_mask([
                "..##...####",
                "..##...####",
                ".##########",
                "###########",
                "###########",
                ".##.##.##..",
            ]),
            CreativePattern::Car => cells_from_mask([
                "...#####...",
                "..#######..",
                "###########",
                "###########",
                ".##.....##.",
                ".##.....##.",
            ]),
            CreativePattern::Crown => cells_from_mask([
                "#....#....#",
                "##..###..##",
                "###.###.###",
                "###########",
                "###########",
                ".#########.",
            ]),
            CreativePattern::Anchor => cells_from_mask([
                "....###....",
                ".....#.....",
                "..#######..",
                ".....#.....",
                "##...#...##",
                ".#########.",
            ]),
            CreativePattern::Bell => cells_from_mask([
                "....###....",
                "...#####...",
                "..#######..",
                "..#######..",
                ".#########.",
                "....###....",
            ]),
            CreativePattern::Key => cells_from_mask([
                ".###.......",
                "##.##......",
                "###########",
                "###########",
                ".###...#.##",
                ".......#.##",
            ]),
            CreativePattern::TeaCup => cells_from_mask([
                ".#######...",
                ".##########",
                ".#######..#",
                ".##########",
                "..#####....",
                ".#########.",
            ]),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    fn assert_crisp_text(context: &str, text: &str) {
        assert!(!text.is_empty(), "{context} must not be empty");
        for ch in text.chars() {
            assert!(
                (ch as u32) < 0x1F000,
                "{context} contains emoji U+{:04X} ({ch})",
                ch as u32
            );
            let crisp = ch.is_ascii()
                || matches!(
                    ch as u32,
                    0x3000..=0x303F | 0x4E00..=0x9FFF | 0xFF00..=0xFFEF
                );
            assert!(crisp, "{context} contains non-crisp glyph U+{:04X} ({ch})", ch as u32);
        }
    }

    #[test]
    fn all_26_patterns_have_valid_area_in_bounds_distinct_targets() {
        let patterns = CreativePattern::all();
        assert_eq!(patterns.len(), 26, "must ship exactly 26 creative blueprints");

        let mut unique_variants = HashSet::new();
        for pattern in &patterns {
            assert!(unique_variants.insert(pattern.clone()), "duplicate pattern {pattern:?}");
            let cells = pattern.target_cells();
            assert!(!cells.is_empty(), "{pattern:?} must have target cells");
            assert!(
                (20..=56).contains(&cells.len()),
                "{pattern:?} area {} must be in 20..=56",
                cells.len()
            );

            let mut seen = HashSet::with_capacity(cells.len());
            for &(r, c) in &cells {
                assert!(r < 6 && c < 11, "{pattern:?} cell ({r}, {c}) out of 6x11 bounds");
                assert!(seen.insert((r, c)), "{pattern:?} contains duplicate cell ({r}, {c})");
            }
        }
    }

    #[test]
    fn all_26_patterns_and_categories_have_distinct_crisp_bilingual_names() {
        let patterns = CreativePattern::all();
        for lang in [Language::Chinese, Language::English] {
            let mut names = HashSet::new();
            for pattern in &patterns {
                let name = pattern.name(&lang);
                assert_crisp_text(&format!("{pattern:?} ({lang:?})"), name);
                assert!(
                    names.insert(name),
                    "duplicate creative pattern name '{name}' for {lang:?}"
                );
            }

            let mut cat_names = HashSet::new();
            for cat in CreativeCategory::all() {
                let name = cat.name(&lang);
                assert_crisp_text(&format!("{cat:?} ({lang:?})"), name);
                assert!(cat_names.insert(name), "duplicate category name '{name}' for {lang:?}");
                assert!(
                    !CreativePattern::by_category(cat).is_empty(),
                    "category {cat:?} must contain at least one pattern"
                );
            }
        }

        // Partition completeness: sum across categories == 26.
        let partitioned: usize = CreativeCategory::all()
            .iter()
            .map(|&cat| CreativePattern::by_category(cat).len())
            .sum();
        assert_eq!(partitioned, 26);
    }

    #[test]
    fn creative_patterns_round_trip_through_serde_and_preserve_legacy_names() {
        for pattern in CreativePattern::all() {
            let json = serde_json::to_string(&pattern).expect("serialize creative pattern");
            let parsed: CreativePattern = serde_json::from_str(&json).expect("deserialize creative pattern");
            assert_eq!(parsed, pattern);
        }

        // Legacy v0.1-v0.3 serde names remain identical.
        for (raw, expected) in [
            ("\"Robot\"", CreativePattern::Robot),
            ("\"Flower\"", CreativePattern::Flower),
            ("\"Rocket\"", CreativePattern::Rocket),
            ("\"Heart\"", CreativePattern::Heart),
            ("\"House\"", CreativePattern::House),
        ] {
            let parsed: CreativePattern = serde_json::from_str(raw).expect("parse legacy variant");
            assert_eq!(parsed, expected);
        }
    }
}
