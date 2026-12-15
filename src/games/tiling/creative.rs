// 创意模式图案

use serde::{Deserialize, Serialize};

use crate::core::Language;

/// 创意模式图案
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum CreativePattern {
    Robot,
    Flower,
    Rocket,
    Heart,
    House,
}

impl CreativePattern {
    /// 所有可用图案
    pub fn all() -> Vec<CreativePattern> {
        vec![
            CreativePattern::Robot,
            CreativePattern::Flower,
            CreativePattern::Rocket,
            CreativePattern::Heart,
            CreativePattern::House,
        ]
    }

    /// 图案名称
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
        }
    }

    /// 图案的目标格子（在 6×11 底盘上的坐标）
    /// 返回需要填充的 (row, col) 列表
    pub fn target_cells(&self) -> Vec<(usize, usize)> {
        match self {
            CreativePattern::Robot => {
                // 机器人造型 (约 50 格)
                // 头部 (rows 0-1, cols 3-7)
                let mut cells = Vec::new();
                for c in 3..=7 {
                    cells.push((0, c));
                    cells.push((1, c));
                }
                // 身体 (rows 2-4, cols 2-8)
                for r in 2..=4 {
                    for c in 2..=8 {
                        cells.push((r, c));
                    }
                }
                // 腿 (row 5, cols 3-4 and 6-7)
                for c in 3..=4 {
                    cells.push((5, c));
                }
                for c in 6..=7 {
                    cells.push((5, c));
                }
                // 手臂 (rows 2-3, cols 0-1 and 9-10)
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
                // 花朵造型 (约 45 格)
                let mut cells = Vec::new();
                // 花瓣上 (rows 0-1, cols 4-6)
                for c in 4..=6 {
                    cells.push((0, c));
                    cells.push((1, c));
                }
                // 花瓣左 (rows 2-3, cols 2-3)
                for r in 2..=3 {
                    for c in 2..=3 {
                        cells.push((r, c));
                    }
                }
                // 花心 (rows 2-3, cols 4-6)
                for r in 2..=3 {
                    for c in 4..=6 {
                        cells.push((r, c));
                    }
                }
                // 花瓣右 (rows 2-3, cols 7-8)
                for r in 2..=3 {
                    for c in 7..=8 {
                        cells.push((r, c));
                    }
                }
                // 花瓣下 (rows 4, cols 4-6)
                for c in 4..=6 {
                    cells.push((4, c));
                }
                // 茎 (row 5, col 5)
                cells.push((5, 5));
                // 叶子 (row 5, cols 3-4 and 6-7)
                cells.push((5, 3));
                cells.push((5, 4));
                cells.push((5, 6));
                cells.push((5, 7));
                cells
            }
            CreativePattern::Rocket => {
                // 火箭造型 (约 42 格)
                let mut cells = Vec::new();
                // 尖头 (row 0, cols 4-6)
                for c in 4..=6 {
                    cells.push((0, c));
                }
                // 机身 (rows 1-3, cols 3-7)
                for r in 1..=3 {
                    for c in 3..=7 {
                        cells.push((r, c));
                    }
                }
                // 尾翼 (row 4, cols 2-8)
                for c in 2..=8 {
                    cells.push((4, c));
                }
                // 火焰 (row 5, cols 4-6)
                for c in 4..=6 {
                    cells.push((5, c));
                }
                // 侧翼 (row 4, cols 1 and 9)
                cells.push((4, 1));
                cells.push((4, 9));
                cells
            }
            CreativePattern::Heart => {
                // 爱心造型 (约 40 格)
                let mut cells = Vec::new();
                // 上部两个弧 (row 0, cols 1-3 and 6-8)
                for c in 1..=3 {
                    cells.push((0, c));
                }
                for c in 6..=8 {
                    cells.push((0, c));
                }
                // 中上 (row 1, cols 0-9)
                for c in 0..=9 {
                    cells.push((1, c));
                }
                // 中 (row 2, cols 0-9)
                for c in 0..=9 {
                    cells.push((2, c));
                }
                // 收窄 (row 3, cols 1-8)
                for c in 1..=8 {
                    cells.push((3, c));
                }
                // 再收窄 (row 4, cols 2-7)
                for c in 2..=7 {
                    cells.push((4, c));
                }
                // 尖底 (row 5, cols 3-6)
                for c in 3..=6 {
                    cells.push((5, c));
                }
                cells
            }
            CreativePattern::House => {
                // 小屋造型 (约 48 格)
                let mut cells = Vec::new();
                // 屋顶尖 (row 0, cols 4-6)
                for c in 4..=6 {
                    cells.push((0, c));
                }
                // 屋顶 (row 1, cols 2-8)
                for c in 2..=8 {
                    cells.push((1, c));
                }
                // 墙壁 (rows 2-4, cols 1-9)
                for r in 2..=4 {
                    for c in 1..=9 {
                        cells.push((r, c));
                    }
                }
                // Foundation (row 5, cols 1-9)
                for c in 1..=9 {
                    cells.push((5, c));
                }
                cells
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn all_patterns_have_non_empty_in_bounds_distinct_targets() {
        let patterns = CreativePattern::all();
        assert_eq!(patterns.len(), 5);

        for pattern in &patterns {
            let cells = pattern.target_cells();
            assert!(!cells.is_empty(), "{pattern:?} must have target cells");
            assert!(
                cells.len() <= 6 * 11,
                "{pattern:?} target count {} must fit within 6x11 board",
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
    fn all_patterns_have_distinct_bilingual_names() {
        let patterns = CreativePattern::all();
        for lang in [Language::Chinese, Language::English] {
            let mut names = HashSet::new();
            for pattern in &patterns {
                let name = pattern.name(&lang);
                assert!(!name.is_empty(), "{pattern:?} name must not be empty for {lang:?}");
                assert!(
                    names.insert(name),
                    "duplicate creative pattern name '{name}' for {lang:?}"
                );
            }
        }
    }

    #[test]
    fn creative_patterns_round_trip_through_serde() {
        for pattern in CreativePattern::all() {
            let json = serde_json::to_string(&pattern).expect("serialize creative pattern");
            let parsed: CreativePattern = serde_json::from_str(&json).expect("deserialize creative pattern");
            assert_eq!(parsed, pattern);
        }
    }
}
