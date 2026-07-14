// Block module: 积木形状定义、旋转翻转变换

use iced::Color;
use serde::{Deserialize, Serialize};

/// 积木形状的单元格偏移量 (row, col)
pub type CellOffset = (i8, i8);

/// 积木类型枚举
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum BlockType {
    A,      // I-3 bar 1×3, terracotta
    B,      // I-4 bar 1×4, amber
    C,      // O square 2×2, honey
    D,      // small-L 3 cells, sage
    E,      // large-L 4 cells, teal
    F,      // T tetromino 4 cells, cobalt
    G,      // Z tetromino 4 cells, amethyst
    H,      // small-bump 4 cells, rose
    I,      // I-2 bar 1×2, natural wood
    J,      // U pentomino 5 cells, navy
    Filler, // single cell 1×1, ivory
}

/// Grain orientation for a wood-cell texture signature (spec §2).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum GrainDirection {
    Horizontal,
    Vertical,
    Diagonal,
}

/// Notch corner mark for a wood-cell texture signature (spec §2).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum NotchPos {
    None,
    TopLeft,
    BottomRight,
}

/// Per-type texture signature — a third redundancy layer alongside hue and
/// block geometry so color-blind players can distinguish all 11 block types
/// without relying on hue alone (spec §2/§5). Each BlockType maps to a
/// pairwise-distinct combination of grain direction, knot count, and notch.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct TextureSig {
    pub grain: GrainDirection,
    pub knots: u8, // 0, 1, or 2 knot dots drawn on the primary grain line
    pub notch: NotchPos,
}

impl TextureSig {
    /// Plain signature for non-block wood cells (board background, memory
    /// cards, sokoban tiles). Renders identically to the original uniform
    /// grain, so non-tiling surfaces keep their existing look.
    pub const fn plain() -> Self {
        TextureSig {
            grain: GrainDirection::Horizontal,
            knots: 0,
            notch: NotchPos::None,
        }
    }
}

/// 积木实例（含变换状态）
#[derive(Clone, Debug, PartialEq)]
pub struct Block {
    pub block_type: BlockType,
    pub cells: Vec<CellOffset>,
    pub rotation: u8, // 0, 1, 2, 3 (×90°)
    pub flipped: bool,
}

impl Block {
    /// 创建一个新的积木实例
    pub fn new(block_type: BlockType) -> Self {
        let cells = Self::base_shape(block_type);
        Block {
            block_type,
            cells,
            rotation: 0,
            flipped: false,
        }
    }

    /// 获取指定积木类型的基础形状
    pub fn base_shape(block_type: BlockType) -> Vec<CellOffset> {
        match block_type {
            BlockType::A => vec![(0, 0), (0, 1), (0, 2)],
            BlockType::B => vec![(0, 0), (0, 1), (0, 2), (0, 3)],
            BlockType::C => vec![(0, 0), (0, 1), (1, 0), (1, 1)],
            BlockType::D => vec![(0, 0), (0, 1), (1, 0)],
            BlockType::E => vec![(0, 0), (1, 0), (2, 0), (2, 1)],
            BlockType::F => vec![(0, 0), (0, 1), (0, 2), (1, 1)],
            BlockType::G => vec![(0, 0), (0, 1), (1, 1), (1, 2)],
            BlockType::H => vec![(0, 1), (1, 0), (1, 1), (1, 2)],
            BlockType::I => vec![(0, 0), (0, 1)],
            BlockType::J => vec![(0, 0), (0, 2), (1, 0), (1, 1), (1, 2)],
            BlockType::Filler => vec![(0, 0)],
        }
    }

    /// Block colors calibrated to the warm wood palette (logo.svg wood tones).
    /// Each type uses a distinct hue but all share wood-compatible saturation/luminance
    /// so pieces read as carved wood, not glass. Per-type distinguishability for
    /// color-blind players comes from hue + block geometry (cell count + shape),
    /// not from the uniform decorative grain in draw_wood_cell.
    pub fn color(block_type: BlockType) -> Color {
        match block_type {
            BlockType::A => Color::from_rgb(0.851, 0.380, 0.310), // #D9614F terracotta
            BlockType::B => Color::from_rgb(0.878, 0.541, 0.235), // #E08A3C amber
            BlockType::C => Color::from_rgb(0.910, 0.769, 0.290), // #E8C44A honey
            BlockType::D => Color::from_rgb(0.435, 0.682, 0.353), // #6FAE5A sage
            BlockType::E => Color::from_rgb(0.310, 0.659, 0.627), // #4FA8A0 teal
            BlockType::F => Color::from_rgb(0.302, 0.486, 0.769), // #4D7CC4 cobalt
            BlockType::G => Color::from_rgb(0.573, 0.408, 0.753), // #9268C0 amethyst
            BlockType::H => Color::from_rgb(0.878, 0.541, 0.659), // #E08AA8 rose
            BlockType::I => Color::from_rgb(0.753, 0.576, 0.353), // #C0935A natural
            BlockType::J => Color::from_rgb(0.227, 0.353, 0.549), // #3A5A8C navy
            BlockType::Filler => Color::from_rgb(0.910, 0.878, 0.816), // #E8E0D0 ivory
        }
    }

    /// Per-type texture signature. All 11 types map to pairwise-distinct sigs
    /// so deuteranopia/protanopia players can tell types apart from texture
    /// alone (spec §2/§5). The three closest-hue pairs flagged by the designer
    /// — A/B (warm), D/E (green-cyan), F/J (blue) — all differ on grain and/or
    /// notch, not just hue.
    pub fn texture_sig(block_type: BlockType) -> TextureSig {
        match block_type {
            BlockType::A => TextureSig {
                grain: GrainDirection::Horizontal,
                knots: 0,
                notch: NotchPos::None,
            },
            BlockType::B => TextureSig {
                grain: GrainDirection::Vertical,
                knots: 0,
                notch: NotchPos::None,
            },
            BlockType::C => TextureSig {
                grain: GrainDirection::Diagonal,
                knots: 0,
                notch: NotchPos::None,
            },
            BlockType::D => TextureSig {
                grain: GrainDirection::Horizontal,
                knots: 1,
                notch: NotchPos::None,
            },
            BlockType::E => TextureSig {
                grain: GrainDirection::Vertical,
                knots: 1,
                notch: NotchPos::None,
            },
            BlockType::F => TextureSig {
                grain: GrainDirection::Diagonal,
                knots: 1,
                notch: NotchPos::None,
            },
            BlockType::G => TextureSig {
                grain: GrainDirection::Horizontal,
                knots: 2,
                notch: NotchPos::None,
            },
            BlockType::H => TextureSig {
                grain: GrainDirection::Vertical,
                knots: 2,
                notch: NotchPos::None,
            },
            BlockType::I => TextureSig {
                grain: GrainDirection::Diagonal,
                knots: 2,
                notch: NotchPos::None,
            },
            BlockType::J => TextureSig {
                grain: GrainDirection::Horizontal,
                knots: 0,
                notch: NotchPos::TopLeft,
            },
            BlockType::Filler => TextureSig {
                grain: GrainDirection::Vertical,
                knots: 0,
                notch: NotchPos::TopLeft,
            },
        }
    }

    /// 生成 19 块积木的完整清单（按产品说明书配置）
    /// A×2, B×2, C×2, D×4, E×2, F×1, G×1, H×2, I×1, J×1, Filler×1 = 19, 总面积=66
    pub fn create_inventory() -> Vec<Block> {
        let counts = [
            (BlockType::A, 2),
            (BlockType::B, 2),
            (BlockType::C, 2),
            (BlockType::D, 4),
            (BlockType::E, 2),
            (BlockType::F, 1),
            (BlockType::G, 1),
            (BlockType::H, 2),
            (BlockType::I, 1),
            (BlockType::J, 1),
            (BlockType::Filler, 1),
        ];
        let mut inventory = Vec::new();
        for (bt, count) in &counts {
            for _ in 0..*count {
                inventory.push(Block::new(*bt));
            }
        }
        inventory
    }

    /// 顺时针旋转 90°：(r, c) → (c, -r) + 归一化
    pub fn rotate_cw(&mut self) {
        self.rotation = (self.rotation + 1) % 4;
        self.cells = self.cells.iter().map(|&(r, c)| (c, -r)).collect();
        Self::normalize(&mut self.cells);
    }

    /// 水平翻转：(r, c) → (r, -c) + 归一化
    pub fn flip_horizontal(&mut self) {
        self.flipped = !self.flipped;
        self.cells = self.cells.iter().map(|&(r, c)| (r, -c)).collect();
        Self::normalize(&mut self.cells);
    }

    /// 根据 rotation 和 flipped 状态从基础形状重新计算 cells
    pub fn apply_transform(&mut self) {
        let mut cells = Self::base_shape(self.block_type);
        if self.flipped {
            cells = cells.iter().map(|&(r, c)| (r, -c)).collect();
            Self::normalize(&mut cells);
        }
        for _ in 0..self.rotation {
            cells = cells.iter().map(|&(r, c)| (c, -r)).collect();
            Self::normalize(&mut cells);
        }
        self.cells = cells;
    }

    /// 将偏移量归一化（最小坐标归零）
    pub fn normalize(cells: &mut [CellOffset]) {
        if cells.is_empty() {
            return;
        }
        let min_r = cells.iter().map(|c| c.0).min().expect("block must have cells");
        let min_c = cells.iter().map(|c| c.1).min().expect("block must have cells");
        for cell in cells.iter_mut() {
            cell.0 -= min_r;
            cell.1 -= min_c;
        }
    }

    /// 返回排序后的 cells 用于比较
    pub fn sorted_cells(&self) -> Vec<CellOffset> {
        let mut cells = self.cells.clone();
        cells.sort();
        cells
    }
}

/// 所有积木类型的列表（用于测试遍历）
#[cfg(test)]
pub const ALL_BLOCK_TYPES: [BlockType; 11] = [
    BlockType::A,
    BlockType::B,
    BlockType::C,
    BlockType::D,
    BlockType::E,
    BlockType::F,
    BlockType::G,
    BlockType::H,
    BlockType::I,
    BlockType::J,
    BlockType::Filler,
];

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn arb_block_type() -> impl Strategy<Value = BlockType> {
        (0usize..11).prop_map(|i| ALL_BLOCK_TYPES[i])
    }

    // Property 1: Transform Round-Trip
    // 4 次顺时针旋转回到原始形状
    // **Validates: Requirements 2.4, 2.5**
    proptest! {
        #![proptest_config(ProptestConfig::with_cases(100))]

        #[test]
        fn prop_four_rotations_round_trip(bt in arb_block_type()) {
            let original = Block::new(bt);
            let mut block = original.clone();
            for _ in 0..4 {
                block.rotate_cw();
            }
            prop_assert_eq!(block.sorted_cells(), original.sorted_cells());
        }

        #[test]
        fn prop_two_flips_round_trip(bt in arb_block_type()) {
            let original = Block::new(bt);
            let mut block = original.clone();
            block.flip_horizontal();
            block.flip_horizontal();
            prop_assert_eq!(block.sorted_cells(), original.sorted_cells());
        }
    }

    // === Unit Tests ===
    // **Validates: Requirements 2.1, 2.2, 2.3**

    #[test]
    fn test_base_shapes_correct() {
        // Verify each block type has the expected number of cells
        assert_eq!(Block::base_shape(BlockType::A).len(), 3);
        assert_eq!(Block::base_shape(BlockType::B).len(), 4);
        assert_eq!(Block::base_shape(BlockType::C).len(), 4);
        assert_eq!(Block::base_shape(BlockType::D).len(), 3);
        assert_eq!(Block::base_shape(BlockType::E).len(), 4);
        assert_eq!(Block::base_shape(BlockType::F).len(), 4);
        assert_eq!(Block::base_shape(BlockType::G).len(), 4);
        assert_eq!(Block::base_shape(BlockType::H).len(), 4);
        assert_eq!(Block::base_shape(BlockType::I).len(), 2);
        assert_eq!(Block::base_shape(BlockType::J).len(), 5);
        assert_eq!(Block::base_shape(BlockType::Filler).len(), 1);
    }

    #[test]
    fn test_color_mapping() {
        // Each block type should return a distinct non-default color
        let colors: Vec<Color> = ALL_BLOCK_TYPES.iter().map(|&bt| Block::color(bt)).collect();
        // All colors should be valid (non-zero RGB for non-white blocks)
        for (i, c) in colors.iter().enumerate() {
            assert!(
                c.r > 0.0 || c.g > 0.0 || c.b > 0.0,
                "Block type {:?} has zero color",
                ALL_BLOCK_TYPES[i]
            );
        }
    }

    #[test]
    fn test_inventory_count_and_area() {
        let inventory = Block::create_inventory();
        assert_eq!(inventory.len(), 19, "Total blocks should be 19");
        let total_area: usize = inventory.iter().map(|b| b.cells.len()).sum();
        assert_eq!(total_area, 66, "Total area should be 66 cells (6×11)");
    }

    // Regression lock for LOG-36: all 11 block types must map to pairwise-
    // distinct TextureSig values so color-blind players can distinguish types
    // from texture alone (hue + geometry + texture triple encoding).
    #[test]
    fn test_texture_sig_distinct() {
        let sigs: Vec<TextureSig> = ALL_BLOCK_TYPES.iter().map(|&bt| Block::texture_sig(bt)).collect();
        for i in 0..sigs.len() {
            for j in (i + 1)..sigs.len() {
                assert_ne!(
                    sigs[i], sigs[j],
                    "BlockType {:?} and {:?} share texture sig {:?}",
                    ALL_BLOCK_TYPES[i], ALL_BLOCK_TYPES[j], sigs[i]
                );
            }
        }
        // Explicitly verify the three closest-hue pairs flagged by the designer.
        assert_ne!(
            Block::texture_sig(BlockType::A),
            Block::texture_sig(BlockType::B),
            "A/B must differ"
        );
        assert_ne!(
            Block::texture_sig(BlockType::D),
            Block::texture_sig(BlockType::E),
            "D/E must differ"
        );
        assert_ne!(
            Block::texture_sig(BlockType::F),
            Block::texture_sig(BlockType::J),
            "F/J must differ"
        );
    }

    // Property 2: Rotation Transform Correctness
    // 旋转变换产生数学正确的坐标: (r, c) → (c, -r) + normalize
    // **Validates: Requirements 2.6**
    proptest! {
        #![proptest_config(ProptestConfig::with_cases(100))]

        #[test]
        fn prop_rotation_transform_correctness(bt in arb_block_type()) {
            let block = Block::new(bt);
            let original_cells = block.cells.clone();

            // Manually compute expected rotation: (r, c) → (c, -r) then normalize
            let mut expected: Vec<CellOffset> = original_cells.iter().map(|&(r, c)| (c, -r)).collect();
            Block::normalize(&mut expected);
            expected.sort();

            // Apply rotate_cw and compare
            let mut rotated = block.clone();
            rotated.rotate_cw();
            let mut actual = rotated.cells.clone();
            actual.sort();

            prop_assert_eq!(actual, expected);
        }
    }
}
