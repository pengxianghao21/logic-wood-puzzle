// Solver module: 回溯求解算法（优化版）
//
// 优化策略：
// 1. 位图底盘 (u128) — O(1) 放置/移除/验证
// 2. 预计算每个积木变体在每个锚点的位掩码
// 3. 最少变体优先排序（最受约束的积木先放）
// 4. 避免不必要的 clone

use super::block::{Block, BlockType, CellOffset};
use super::board::{Board, BoardPos};

/// 求解器
pub struct Solver;

/// 一个积木的唯一变换形状（去重后的 cells 集合）
#[derive(Clone, Debug)]
struct UniqueVariant {
    cells: Vec<CellOffset>,
    rotation: u8,
    flipped: bool,
}

/// 预计算的放置方案：积木变体 + 锚点 → 位掩码
#[derive(Clone, Debug)]
struct PrecomputedPlacement {
    variant_idx: usize,
    origin: BoardPos,
    mask: u128,
}

/// 求解器内部使用的积木信息
#[derive(Clone, Debug)]
struct SolverBlock {
    block_id: usize,
    block_type: BlockType,
    variants: Vec<UniqueVariant>,
    /// 按目标格子索引的预计算放置方案
    /// placements_for_cell[cell_index] = 覆盖该格子的所有放置方案
    placements_for_cell: Vec<Vec<usize>>,
    /// 所有预计算放置方案
    all_placements: Vec<PrecomputedPlacement>,
}

impl Solver {
    /// 生成一个积木的所有唯一变换（最多 8 种：4 旋转 × 2 翻转，去重）
    fn unique_variants(block: &Block) -> Vec<UniqueVariant> {
        let mut variants: Vec<UniqueVariant> = Vec::new();
        let mut seen: Vec<Vec<CellOffset>> = Vec::new();

        for &flip in &[false, true] {
            for rot in 0u8..4 {
                let mut b = Block::new(block.block_type);
                if flip {
                    b.flip_horizontal();
                }
                for _ in 0..rot {
                    b.rotate_cw();
                }
                let mut sorted = b.cells.clone();
                sorted.sort();

                if !seen.contains(&sorted) {
                    seen.push(sorted);
                    variants.push(UniqueVariant {
                        cells: b.cells,
                        rotation: rot,
                        flipped: flip,
                    });
                }
            }
        }
        variants
    }

    /// 将 (row, col) 转换为位索引
    #[inline]
    fn cell_index(row: usize, col: usize, active_cols: usize) -> usize {
        row * active_cols + col
    }

    /// 将底盘状态编码为位图
    fn board_to_bitmask(board: &Board) -> u128 {
        let mut mask: u128 = 0;
        for row in 0..board.rows {
            for col in 0..board.active_cols {
                if board.grid[row][col].is_some() {
                    mask |= 1u128 << Self::cell_index(row, col, board.active_cols);
                }
            }
        }
        mask
    }

    /// 生成完整底盘的位图（所有活跃格子为 1）
    fn full_mask(rows: usize, active_cols: usize) -> u128 {
        let total = rows * active_cols;
        if total >= 128 {
            u128::MAX
        } else {
            (1u128 << total) - 1
        }
    }

    /// 预计算一个积木在给定底盘上的所有合法放置方案
    fn precompute_placements(
        variants: &[UniqueVariant],
        rows: usize,
        active_cols: usize,
    ) -> (Vec<PrecomputedPlacement>, Vec<Vec<usize>>) {
        let total_cells = rows * active_cols;
        let mut all_placements = Vec::new();
        let mut placements_for_cell = vec![Vec::new(); total_cells];

        for (vi, variant) in variants.iter().enumerate() {
            // 对每个可能的锚点
            for origin_row in 0..rows {
                for origin_col in 0..active_cols {
                    // 检查所有 cell 是否在界内
                    let mut valid = true;
                    let mut mask: u128 = 0;
                    let mut covered_cells = Vec::new();

                    for &(dr, dc) in &variant.cells {
                        let r = origin_row as i8 + dr;
                        let c = origin_col as i8 + dc;
                        if r < 0 || r >= rows as i8 || c < 0 || c >= active_cols as i8 {
                            valid = false;
                            break;
                        }
                        let idx = Self::cell_index(r as usize, c as usize, active_cols);
                        mask |= 1u128 << idx;
                        covered_cells.push(idx);
                    }

                    if valid {
                        let placement_idx = all_placements.len();
                        all_placements.push(PrecomputedPlacement {
                            variant_idx: vi,
                            origin: BoardPos {
                                row: origin_row,
                                col: origin_col,
                            },
                            mask,
                        });
                        for cell_idx in covered_cells {
                            placements_for_cell[cell_idx].push(placement_idx);
                        }
                    }
                }
            }
        }

        (all_placements, placements_for_cell)
    }

    /// 找到位图中第一个空格（最低位的 0）
    #[inline]
    fn first_empty_bit(occupied: u128, full_mask: u128) -> Option<usize> {
        let empty = !occupied & full_mask;
        if empty == 0 {
            None
        } else {
            Some(empty.trailing_zeros() as usize)
        }
    }

    /// 内部回溯搜索（位图版本）
    fn backtrack_fast(
        occupied: &mut u128,
        full_mask: u128,
        blocks: &[SolverBlock],
        used: &mut Vec<bool>,
        solution: &mut Vec<(usize, BoardPos, usize)>, // (block_idx, origin, variant_idx)
    ) -> bool {
        let target_cell = match Self::first_empty_bit(*occupied, full_mask) {
            Some(c) => c,
            None => return true, // 全部填满
        };

        for block_idx in 0..blocks.len() {
            if used[block_idx] {
                continue;
            }

            let sb = &blocks[block_idx];
            // 只尝试覆盖 target_cell 的放置方案
            for &placement_idx in &sb.placements_for_cell[target_cell] {
                let placement = &sb.all_placements[placement_idx];

                // 检查是否与已占用格子冲突
                if *occupied & placement.mask != 0 {
                    continue;
                }

                // 放置
                *occupied |= placement.mask;
                used[block_idx] = true;
                solution.push((block_idx, placement.origin, placement.variant_idx));

                if Self::backtrack_fast(occupied, full_mask, blocks, used, solution) {
                    return true;
                }

                // 回溯
                solution.pop();
                used[block_idx] = false;
                *occupied &= !placement.mask;
            }
        }
        false
    }

    /// 求解：给定当前底盘状态和剩余积木，找到一个完整解
    pub fn solve(board: &Board, remaining_blocks: &[(usize, Block)]) -> Option<Vec<(usize, BoardPos, Block)>> {
        let rows = board.rows;
        let active_cols = board.active_cols;

        // 预计算所有积木的变体和放置方案
        let mut blocks: Vec<SolverBlock> = remaining_blocks
            .iter()
            .map(|(id, block)| {
                let variants = Self::unique_variants(block);
                let (all_placements, placements_for_cell) = Self::precompute_placements(&variants, rows, active_cols);
                SolverBlock {
                    block_id: *id,
                    block_type: block.block_type,
                    variants,
                    placements_for_cell,
                    all_placements,
                }
            })
            .collect();

        // 最少放置方案优先（最受约束的积木先尝试）
        blocks.sort_by_key(|sb| sb.all_placements.len());

        let mut occupied = Self::board_to_bitmask(board);
        let full_mask = Self::full_mask(rows, active_cols);
        let mut used = vec![false; blocks.len()];
        let mut solution_indices = Vec::new();

        if Self::backtrack_fast(&mut occupied, full_mask, &blocks, &mut used, &mut solution_indices) {
            let solution = solution_indices
                .iter()
                .map(|&(block_idx, origin, variant_idx)| {
                    let sb = &blocks[block_idx];
                    let variant = &sb.variants[variant_idx];
                    let block = Block {
                        block_type: sb.block_type,
                        cells: variant.cells.clone(),
                        rotation: variant.rotation,
                        flipped: variant.flipped,
                    };
                    (sb.block_id, origin, block)
                })
                .collect();
            Some(solution)
        } else {
            None
        }
    }

    /// 提示：找到下一步有效放置
    pub fn hint(board: &Board, remaining_blocks: &[(usize, Block)]) -> Option<(usize, BoardPos, Block)> {
        let solution = Self::solve(board, remaining_blocks)?;
        solution.into_iter().next()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::games::tiling::block::{Block, BlockType};
    use crate::games::tiling::board::Board;
    use proptest::prelude::*;

    /// Helper: create a small board and matching blocks for testing
    /// 6×1 board (6 cells) with 3 I-2 blocks (each 1×2, rotated to 2×1)
    fn small_solvable_setup() -> (Board, Vec<(usize, Block)>) {
        let board = Board::new(1);
        let blocks: Vec<(usize, Block)> = (0..3)
            .map(|i| {
                let mut b = Block::new(BlockType::I); // I-2: 1×2
                b.rotate_cw(); // becomes 2×1 vertical
                (i, b)
            })
            .collect();
        (board, blocks)
    }

    /// Helper: create an unsolvable configuration
    fn unsolvable_setup() -> (Board, Vec<(usize, Block)>) {
        let board = Board::new(1); // 6 cells
        let blocks = vec![(0, Block::new(BlockType::I))]; // 2 cells — can't fill 6
        (board, blocks)
    }

    // Property 10: Hint Validity
    // **Validates: Requirements 10.1**
    proptest! {
        #![proptest_config(ProptestConfig::with_cases(100))]

        #[test]
        fn prop_hint_validity(_seed in 0u32..100) {
            let (board, blocks) = small_solvable_setup();

            if let Some((block_id, pos, block)) = Solver::hint(&board, &blocks) {
                prop_assert!(
                    board.is_valid_placement(&block, pos),
                    "Hint placement should be valid: block_id={}, pos={:?}", block_id, pos
                );
                prop_assert!(
                    blocks.iter().any(|(id, _)| *id == block_id),
                    "Hint block_id {} should be in remaining blocks", block_id
                );
            }
        }
    }

    // Property 11: Solution Completeness
    // **Validates: Requirements 10.2**
    proptest! {
        #![proptest_config(ProptestConfig::with_cases(100))]

        #[test]
        fn prop_solution_completeness(_seed in 0u32..100) {
            let (board, blocks) = small_solvable_setup();

            if let Some(solution) = Solver::solve(&board, &blocks) {
                let mut test_board = board.clone();
                for (block_id, pos, block) in &solution {
                    prop_assert!(
                        test_board.is_valid_placement(block, *pos),
                        "Solution step should be valid: block_id={}, pos={:?}", block_id, pos
                    );
                    test_board.try_place(*block_id, block, *pos);
                }
                prop_assert!(
                    test_board.is_full(),
                    "Board should be full after applying complete solution"
                );
            }
        }
    }

    // === Unit Tests ===
    // **Validates: Requirements 10.1, 10.2, 10.3**

    #[test]
    fn test_solve_small_solvable() {
        let (board, blocks) = small_solvable_setup();
        let solution = Solver::solve(&board, &blocks);
        assert!(solution.is_some(), "Should find a solution for solvable config");

        let solution = solution.unwrap();
        let mut test_board = board.clone();
        for (block_id, pos, block) in &solution {
            assert!(
                test_board.try_place(*block_id, block, *pos),
                "Each solution step should succeed"
            );
        }
        assert!(test_board.is_full(), "Board should be full after solution");
    }

    #[test]
    fn test_solve_unsolvable_returns_none() {
        let (board, blocks) = unsolvable_setup();
        let solution = Solver::solve(&board, &blocks);
        assert!(solution.is_none(), "Should return None for unsolvable config");
    }

    #[test]
    fn test_hint_returns_valid_placement() {
        let (board, blocks) = small_solvable_setup();
        let hint = Solver::hint(&board, &blocks);
        assert!(hint.is_some(), "Should return a hint for solvable config");

        let (block_id, pos, block) = hint.unwrap();
        assert!(
            board.is_valid_placement(&block, pos),
            "Hint should be a valid placement"
        );
        assert!(
            blocks.iter().any(|(id, _)| *id == block_id),
            "Hint block_id should be in remaining blocks"
        );
    }

    #[test]
    fn test_hint_unsolvable_returns_none() {
        let (board, blocks) = unsolvable_setup();
        let hint = Solver::hint(&board, &blocks);
        assert!(hint.is_none(), "Should return None for unsolvable config");
    }

    #[test]
    fn test_unique_variants_dedup() {
        let block = Block::new(BlockType::C);
        let variants = Solver::unique_variants(&block);
        assert_eq!(variants.len(), 1, "Square block should have 1 unique variant");

        let block = Block::new(BlockType::I);
        let variants = Solver::unique_variants(&block);
        assert_eq!(variants.len(), 2, "I-2 block should have 2 unique variants");

        let block = Block::new(BlockType::Filler);
        let variants = Solver::unique_variants(&block);
        assert_eq!(variants.len(), 1, "Filler block should have 1 unique variant");
    }

    #[test]
    fn test_bitmask_roundtrip() {
        let mut board = Board::new(4); // 6×4
        board.grid[0][0] = Some(1);
        board.grid[2][3] = Some(2);
        let mask = Solver::board_to_bitmask(&board);
        // cell (0,0) = bit 0, cell (2,3) = bit 2*4+3 = bit 11
        assert_eq!(mask & 1, 1);
        assert_eq!((mask >> 11) & 1, 1);
        // other bits should be 0
        assert_eq!(mask & !(1u128 | (1u128 << 11)), 0);
    }

    #[test]
    fn test_full_mask() {
        assert_eq!(Solver::full_mask(6, 4), (1u128 << 24) - 1);
        assert_eq!(Solver::full_mask(6, 11), (1u128 << 66) - 1);
    }
}
