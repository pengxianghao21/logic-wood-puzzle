// Solver module: 回溯求解算法（优化版）
//
// 优化策略：
// 1. 位图底盘 (u128) — O(1) 放置/移除/验证
// 2. 预计算每个积木变体在每个锚点的位掩码
// 3. 最少变体优先排序（最受约束的积木先放）
// 4. 避免不必要的 clone
//
// 取消支持：通过 `CancelFlag`（Arc<AtomicBool>）由调用方在 DFS 内层定期轮询，
// UI 层把求解搬到后台 task 后即可中断。

use super::block::{Block, BlockType, CellOffset};
use super::board::{Board, BoardPos};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

/// Cancel flag: the UI flips this and the solver observes it inside the DFS
/// inner loop and returns promptly once the solve is moved to a background task.
pub type CancelFlag = Arc<AtomicBool>;

/// Solver outcome.
#[derive(Clone, Debug)]
pub enum SolveOutcome {
    /// A complete solution was found.
    Found(Vec<(usize, BoardPos, Block)>),
    /// The current layout has no solution.
    NoSolution,
    /// The user cancelled the solve.
    Cancelled,
}

/// Number of backtracking steps between cancel-flag checks.
/// 2048 keeps the hot-path cost near zero (one Relaxed atomic load) while
/// bounding cancellation latency to the millisecond range.
const CANCEL_POLL_INTERVAL: u32 = 2048;

/// Stats from a bounded solution-counting search (LOG-7 difficulty scoring).
///
/// Returned by `Solver::count_solutions_capped`. The scorer derives ambiguity,
/// effort, and depth metrics from these numbers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SearchStats {
    /// Number of solutions found, capped at the requested `cap`.
    pub solutions_found: u32,
    /// Total DFS nodes explored, capped at `node_budget`.
    pub nodes_explored: u64,
    /// Maximum recursion depth reached (blocks placed along one path).
    pub max_depth: usize,
    /// True if `node_budget` was exhausted before the search completed.
    pub budget_exhausted: bool,
}

enum SearchResult {
    Found,
    Exhausted,
    Cancelled,
}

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
    /// Map each `BlockType` variant to a distinct bit for O(1) per-node
    /// identical-block symmetry pruning in `backtrack_fast`.
    #[inline]
    fn block_type_bit(block_type: BlockType) -> u32 {
        match block_type {
            BlockType::A => 1 << 0,
            BlockType::B => 1 << 1,
            BlockType::C => 1 << 2,
            BlockType::D => 1 << 3,
            BlockType::E => 1 << 4,
            BlockType::F => 1 << 5,
            BlockType::G => 1 << 6,
            BlockType::H => 1 << 7,
            BlockType::I => 1 << 8,
            BlockType::J => 1 << 9,
            BlockType::Filler => 1 << 10,
        }
    }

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

    /// 将底盘状态编码为位图（已放置积木和永久障碍格均标记为 1）
    fn board_to_bitmask(board: &Board) -> u128 {
        let mut mask: u128 = 0;
        for row in 0..board.rows {
            for col in 0..board.active_cols {
                if board.blocked[row][col] || board.grid[row][col].is_some() {
                    mask |= 1u128 << Self::cell_index(row, col, board.active_cols);
                }
            }
        }
        mask
    }

    /// 将底盘永久障碍格编码为位图
    fn blocked_bitmask(board: &Board) -> u128 {
        let mut mask: u128 = 0;
        for row in 0..board.rows {
            for col in 0..board.active_cols {
                if board.blocked[row][col] {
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

    /// 预计算一个积木在给定底盘上的所有合法放置方案（自动剔除覆盖障碍格的方案）
    fn precompute_placements(
        variants: &[UniqueVariant],
        rows: usize,
        active_cols: usize,
        blocked_mask: u128,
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

                    if valid && (mask & blocked_mask == 0) {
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

    /// 内部回溯搜索（位图版本，支持取消）
    ///
    /// `poll_counter` 累计回溯调用次数，每 `CANCEL_POLL_INTERVAL` 次检查一次 cancel
    /// 标志（Relaxed atomic load 在热路径上接近零开销）。
    fn backtrack_fast(
        occupied: &mut u128,
        full_mask: u128,
        blocks: &[SolverBlock],
        used: &mut Vec<bool>,
        solution: &mut Vec<(usize, BoardPos, usize)>,
        cancel: &AtomicBool,
        poll_counter: &mut u32,
    ) -> SearchResult {
        *poll_counter = poll_counter.wrapping_add(1);
        if (*poll_counter).is_multiple_of(CANCEL_POLL_INTERVAL) && cancel.load(Ordering::Relaxed) {
            return SearchResult::Cancelled;
        }

        let target_cell = match Self::first_empty_bit(*occupied, full_mask) {
            Some(c) => c,
            None => return SearchResult::Found,
        };

        let mut seen_types: u32 = 0;
        for block_idx in 0..blocks.len() {
            if used[block_idx] {
                continue;
            }

            let sb = &blocks[block_idx];
            // Identical-block symmetry pruning: all unused blocks of the same
            // `BlockType` share identical orientations and placements, so
            // branching on a second copy at the same decision node only
            // explores isomorphic permutations.
            let type_bit = Self::block_type_bit(sb.block_type);
            if seen_types & type_bit != 0 {
                continue;
            }
            seen_types |= type_bit;

            for &placement_idx in &sb.placements_for_cell[target_cell] {
                let placement = &sb.all_placements[placement_idx];

                if *occupied & placement.mask != 0 {
                    continue;
                }

                *occupied |= placement.mask;
                used[block_idx] = true;
                solution.push((block_idx, placement.origin, placement.variant_idx));

                match Self::backtrack_fast(occupied, full_mask, blocks, used, solution, cancel, poll_counter) {
                    SearchResult::Found => return SearchResult::Found,
                    SearchResult::Cancelled => {
                        solution.pop();
                        used[block_idx] = false;
                        *occupied &= !placement.mask;
                        return SearchResult::Cancelled;
                    }
                    SearchResult::Exhausted => {
                        solution.pop();
                        used[block_idx] = false;
                        *occupied &= !placement.mask;
                    }
                }
            }
        }
        SearchResult::Exhausted
    }

    /// Bounded solution-counting DFS (LOG-7 difficulty scoring).
    ///
    /// Mirrors `backtrack_fast` but counts solutions up to `cap` instead of
    /// stopping at the first, tracks nodes/depth, and stops on `node_budget`.
    /// No cancel flag: the budget bounds runtime. Returns `true` to signal the
    /// caller to stop (cap reached or budget exhausted).
    ///
    // ponytail: counts k! permutations of identical blocks as distinct solutions.
    // Invisible while all levels hit SOLUTION_CAP=10, but inflates counts for
    // Phase B unique-solution levels. Fix: canonical-order pruning (only try the
    // first unused block of each type). Tracked as reviewer should-fix #2.
    #[allow(clippy::too_many_arguments)] // recursive DFS helper; mirrors backtrack_fast's shape
    fn backtrack_count(
        occupied: &mut u128,
        full_mask: u128,
        blocks: &[SolverBlock],
        used: &mut [bool],
        depth: usize,
        cap: u32,
        node_budget: u64,
        stats: &mut SearchStats,
    ) -> bool {
        if stats.nodes_explored >= node_budget {
            stats.budget_exhausted = true;
            return true;
        }
        stats.nodes_explored += 1;
        if depth > stats.max_depth {
            stats.max_depth = depth;
        }

        let target_cell = match Self::first_empty_bit(*occupied, full_mask) {
            Some(c) => c,
            None => {
                stats.solutions_found += 1;
                return stats.solutions_found >= cap;
            }
        };

        for block_idx in 0..blocks.len() {
            if used[block_idx] {
                continue;
            }
            let sb = &blocks[block_idx];
            for &placement_idx in &sb.placements_for_cell[target_cell] {
                let placement = &sb.all_placements[placement_idx];
                if *occupied & placement.mask != 0 {
                    continue;
                }
                *occupied |= placement.mask;
                used[block_idx] = true;
                let stop = Self::backtrack_count(occupied, full_mask, blocks, used, depth + 1, cap, node_budget, stats);
                *occupied &= !placement.mask;
                used[block_idx] = false;
                if stop {
                    return true;
                }
            }
        }
        false
    }

    /// Count solutions up to `cap`, tracking search-effort metrics for the
    /// difficulty scorer (LOG-7). Offline entry point: no cancel flag, bounded
    /// by `node_budget`. Does not affect `solve_cancellable` / `hint_cancellable`.
    pub fn count_solutions_capped(board: &Board, blocks: &[(usize, Block)], cap: u32, node_budget: u64) -> SearchStats {
        let rows = board.rows;
        let active_cols = board.active_cols;
        let blocked_mask = Self::blocked_bitmask(board);

        let mut blocks: Vec<SolverBlock> = blocks
            .iter()
            .map(|(id, block)| {
                let variants = Self::unique_variants(block);
                let (all_placements, placements_for_cell) =
                    Self::precompute_placements(&variants, rows, active_cols, blocked_mask);
                SolverBlock {
                    block_id: *id,
                    block_type: block.block_type,
                    variants,
                    placements_for_cell,
                    all_placements,
                }
            })
            .collect();

        blocks.sort_by_key(|sb| sb.all_placements.len());

        let mut occupied = Self::board_to_bitmask(board);
        let full_mask = Self::full_mask(rows, active_cols);
        let mut used = vec![false; blocks.len()];
        let mut stats = SearchStats {
            solutions_found: 0,
            nodes_explored: 0,
            max_depth: 0,
            budget_exhausted: false,
        };
        Self::backtrack_count(
            &mut occupied,
            full_mask,
            &blocks,
            &mut used,
            0,
            cap,
            node_budget,
            &mut stats,
        );
        stats
    }

    /// 求解（可中断）：给定当前底盘状态和剩余积木，找到一个完整解。
    ///
    /// `cancel` 翻转为 true 后，DFS 会尽快返回 [`SolveOutcome::Cancelled`]。
    /// 跨线程共享时把 [`CancelFlag`] (`Arc<AtomicBool>`) 解引用为 `&AtomicBool` 传入。
    pub fn solve_cancellable(board: &Board, remaining_blocks: &[(usize, Block)], cancel: &AtomicBool) -> SolveOutcome {
        if cancel.load(Ordering::Relaxed) {
            return SolveOutcome::Cancelled;
        }
        let rows = board.rows;
        let active_cols = board.active_cols;
        let blocked_mask = Self::blocked_bitmask(board);

        let mut blocks: Vec<SolverBlock> = remaining_blocks
            .iter()
            .map(|(id, block)| {
                let variants = Self::unique_variants(block);
                let (all_placements, placements_for_cell) =
                    Self::precompute_placements(&variants, rows, active_cols, blocked_mask);
                SolverBlock {
                    block_id: *id,
                    block_type: block.block_type,
                    variants,
                    placements_for_cell,
                    all_placements,
                }
            })
            .collect();

        blocks.sort_by_key(|sb| sb.all_placements.len());

        let mut occupied = Self::board_to_bitmask(board);
        let full_mask = Self::full_mask(rows, active_cols);
        let mut used = vec![false; blocks.len()];
        let mut solution_indices = Vec::new();
        let mut poll_counter: u32 = 0;

        match Self::backtrack_fast(
            &mut occupied,
            full_mask,
            &blocks,
            &mut used,
            &mut solution_indices,
            cancel,
            &mut poll_counter,
        ) {
            SearchResult::Found => {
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
                SolveOutcome::Found(solution)
            }
            SearchResult::Exhausted => SolveOutcome::NoSolution,
            SearchResult::Cancelled => SolveOutcome::Cancelled,
        }
    }

    /// 提示（可中断）：找到下一步有效放置。
    pub fn hint_cancellable(board: &Board, remaining_blocks: &[(usize, Block)], cancel: &AtomicBool) -> SolveOutcome {
        match Self::solve_cancellable(board, remaining_blocks, cancel) {
            SolveOutcome::Found(mut sol) if !sol.is_empty() => SolveOutcome::Found(vec![sol.swap_remove(0)]),
            other => other,
        }
    }

    /// Constrainedness analysis for L1/L2 hints (LOG-8). Pure precompute —
    /// runs `unique_variants` + `precompute_placements` + a non-conflict count,
    /// but NEVER calls `backtrack_fast`. O(variants × anchors), <5ms on the
    /// largest board (same order as `precompute_placements`).
    ///
    /// For each empty cell: how many remaining-block placements still cover it
    /// (0 = dead cell → unsolvable). For each remaining block: how many of its
    /// placements do not conflict with occupied cells (0 = block has nowhere to
    /// go → unsolvable). Both feed the L1 (most-constrained cell) and L2
    /// (most-constrained block) heuristics and DeadEnd detection.
    pub fn constrainedness_analysis(board: &Board, remaining_blocks: &[(usize, Block)]) -> ConstrainednessReport {
        let rows = board.rows;
        let active_cols = board.active_cols;
        let occupied = Self::board_to_bitmask(board);
        let blocked_mask = Self::blocked_bitmask(board);
        let full_mask = Self::full_mask(rows, active_cols);

        let mut cell_counts = vec![0usize; rows * active_cols];
        let mut block_viability: Vec<(usize, usize)> = Vec::with_capacity(remaining_blocks.len());
        let mut has_dead_cell = false;

        for (id, block) in remaining_blocks.iter() {
            let variants = Self::unique_variants(block);
            let (all_placements, _placements_for_cell) =
                Self::precompute_placements(&variants, rows, active_cols, blocked_mask);

            let mut viable = 0usize;
            for placement in &all_placements {
                if occupied & placement.mask == 0 {
                    viable += 1;
                    let mut bits = placement.mask & !occupied & full_mask;
                    while bits != 0 {
                        let idx = bits.trailing_zeros() as usize;
                        cell_counts[idx] += 1;
                        bits &= bits - 1;
                    }
                }
            }
            block_viability.push((*id, viable));
        }

        let cell_coverage: Vec<(usize, usize, usize)> = (0..rows)
            .flat_map(|r| (0..active_cols).map(move |c| (r, c)))
            .map(|(r, c)| {
                let idx = r * active_cols + c;
                let count = cell_counts[idx];
                let is_empty = (occupied >> idx) & 1 == 0;
                if is_empty && count == 0 {
                    has_dead_cell = true;
                }
                (r, c, count)
            })
            .collect();

        ConstrainednessReport {
            cell_coverage,
            block_viability,
            has_dead_cell,
        }
    }
}

/// Output of [`Solver::constrainedness_analysis`]. Drives L1/L2 hints and
/// DeadEnd detection without running the backtracking solver.
#[derive(Clone, Debug)]
pub struct ConstrainednessReport {
    /// `(row, col, count)` for every cell: how many non-conflicting placements
    /// of the remaining blocks cover it. Occupied cells keep their count (it is
    /// meaningless for them; callers filter on `board.grid[r][c].is_none()`).
    pub cell_coverage: Vec<(usize, usize, usize)>,
    /// `(block_id, count)` for each remaining block: non-conflicting placements.
    /// 0 = that block has nowhere legal to go → structural dead end.
    pub block_viability: Vec<(usize, usize)>,
    /// True iff some empty cell has zero covering placements → unsolvable now.
    pub has_dead_cell: bool,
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

    /// Helper: 同步求解（用于不关心取消的测试场景）
    fn solve_sync(board: &Board, blocks: &[(usize, Block)]) -> Option<Vec<(usize, BoardPos, Block)>> {
        let cancel = AtomicBool::new(false);
        match Solver::solve_cancellable(board, blocks, &cancel) {
            SolveOutcome::Found(sol) => Some(sol),
            _ => None,
        }
    }

    /// Helper: 同步取一个 hint
    fn hint_sync(board: &Board, blocks: &[(usize, Block)]) -> Option<(usize, BoardPos, Block)> {
        solve_sync(board, blocks)?.into_iter().next()
    }

    // Property 10: Hint Validity
    // **Validates: Requirements 10.1**
    proptest! {
        #![proptest_config(ProptestConfig::with_cases(100))]

        #[test]
        fn prop_hint_validity(_seed in 0u32..100) {
            let (board, blocks) = small_solvable_setup();

            if let Some((block_id, pos, block)) = hint_sync(&board, &blocks) {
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

            if let Some(solution) = solve_sync(&board, &blocks) {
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
        let solution = solve_sync(&board, &blocks);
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
        let solution = solve_sync(&board, &blocks);
        assert!(solution.is_none(), "Should return None for unsolvable config");
    }

    #[test]
    fn test_hint_returns_valid_placement() {
        let (board, blocks) = small_solvable_setup();
        let hint = hint_sync(&board, &blocks);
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
        let hint = hint_sync(&board, &blocks);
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

    #[test]
    fn test_solve_cancellable_returns_found_when_solvable() {
        let (board, blocks) = small_solvable_setup();
        let cancel = Arc::new(AtomicBool::new(false));
        let outcome = Solver::solve_cancellable(&board, &blocks, &cancel);
        assert!(matches!(outcome, SolveOutcome::Found(_)));
    }

    #[test]
    fn test_solve_cancellable_returns_no_solution_when_unsolvable() {
        let (board, blocks) = unsolvable_setup();
        let cancel = Arc::new(AtomicBool::new(false));
        let outcome = Solver::solve_cancellable(&board, &blocks, &cancel);
        assert!(matches!(outcome, SolveOutcome::NoSolution));
    }

    #[test]
    fn test_solve_cancellable_returns_cancelled_when_flag_preset() {
        // 用满盘 6×11（19 个标准积木）— 即使被快速求出，poll 会在第一次 2048 节点时
        // 命中预设的 cancel 标志，确保返回 Cancelled。
        let board = Board::new(11);
        let blocks: Vec<(usize, Block)> = Block::create_inventory().into_iter().enumerate().collect();
        let cancel = Arc::new(AtomicBool::new(true));
        let outcome = Solver::solve_cancellable(&board, &blocks, &cancel);
        assert!(
            matches!(outcome, SolveOutcome::Cancelled),
            "Expected Cancelled, got {outcome:?}"
        );
    }

    #[test]
    fn test_hint_cancellable_returns_cancelled_when_flag_preset() {
        let board = Board::new(11);
        let blocks: Vec<(usize, Block)> = Block::create_inventory().into_iter().enumerate().collect();
        let cancel = Arc::new(AtomicBool::new(true));
        let outcome = Solver::hint_cancellable(&board, &blocks, &cancel);
        assert!(matches!(outcome, SolveOutcome::Cancelled));
    }

    #[test]
    fn test_solve_cancellable_from_thread_returns_cancelled() {
        // 集成测试：在后台线程跑求解，主线程在 0us / 1us / 2us / ... 之后翻转 cancel；
        // 通过递减启动延迟保证至少一次 race 命中 backtrack 早期阶段，从而真正观察到
        // SolveOutcome::Cancelled —— 否则在快机器上 solver 可能总是先 Found 再被取消。
        use std::thread;
        use std::time::{Duration, Instant};

        const ATTEMPTS: usize = 8;
        let board = Board::new(11);
        let blocks: Vec<(usize, Block)> = Block::create_inventory().into_iter().enumerate().collect();

        let mut saw_cancelled = false;
        for attempt in 0..ATTEMPTS {
            let cancel = Arc::new(AtomicBool::new(false));
            let cancel_clone = Arc::clone(&cancel);
            let board_clone = board.clone();
            let blocks_clone = blocks.clone();

            let started = Instant::now();
            let handle = thread::spawn(move || Solver::solve_cancellable(&board_clone, &blocks_clone, &cancel_clone));

            // 第一次 0 延迟（争取在 spawn 立即被 cancel），后续递增到几毫秒
            let delay_us = (attempt as u64) * 250;
            if delay_us > 0 {
                thread::sleep(Duration::from_micros(delay_us));
            }
            cancel.store(true, Ordering::Relaxed);

            let outcome = handle.join().expect("solver thread panicked");
            let elapsed = started.elapsed();

            assert!(
                elapsed < Duration::from_secs(5),
                "Solver did not return promptly after cancel: {elapsed:?}"
            );
            assert!(
                !matches!(outcome, SolveOutcome::NoSolution),
                "Full board with full inventory must be either Found or Cancelled, got {outcome:?}"
            );

            if matches!(outcome, SolveOutcome::Cancelled) {
                saw_cancelled = true;
                break;
            }
        }

        assert!(
            saw_cancelled,
            "Solver never returned Cancelled across {ATTEMPTS} attempts — cancel signal might be ignored",
        );
    }

    #[test]
    fn test_constrainedness_analysis_counts_empty_board() {
        let (board, blocks) = small_solvable_setup();
        let report = Solver::constrainedness_analysis(&board, &blocks);
        assert!(!report.has_dead_cell, "fresh solvable board has no dead cell");
        for &(r, c, count) in &report.cell_coverage {
            assert!(count > 0, "cell ({r},{c}) has zero coverage on fresh board");
        }
        for &(_id, count) in &report.block_viability {
            assert!(count > 0, "block has zero viable placements on fresh board");
        }
    }

    #[test]
    fn test_constrainedness_analysis_detects_dead_cell() {
        // 6×3 board. Place an I-2 across (0,0)-(0,1) and a vertical I-2 across
        // (1,2)-(2,2). Cell (0,2) is now empty and uncoverable: a horizontal I-2
        // would run off the board, a vertical I-2 would overlap (1,2).
        let mut board = Board::new(3);
        let h = Block::new(BlockType::I);
        assert!(board.try_place(0, &h, BoardPos { row: 0, col: 0 }));
        let mut v = Block::new(BlockType::I);
        v.rotate_cw();
        assert!(board.try_place(1, &v, BoardPos { row: 1, col: 2 }));
        let remaining = vec![(2, Block::new(BlockType::I))];
        let report = Solver::constrainedness_analysis(&board, &remaining);
        assert!(report.has_dead_cell, "cell (0,2) is isolated and uncoverable");
    }

    #[test]
    fn test_constrainedness_analysis_block_viability_zero_when_nowhere() {
        // Fill a 6×2 board completely; the last remaining I-2 has nowhere to go.
        let mut board = Board::new(2);
        let h = Block::new(BlockType::I);
        for row in 0..6 {
            assert!(board.try_place(row, &h, BoardPos { row, col: 0 }));
        }
        let remaining = vec![(6, Block::new(BlockType::I))];
        let report = Solver::constrainedness_analysis(&board, &remaining);
        let (_, viable) = report.block_viability[0];
        assert_eq!(viable, 0, "no placement fits on a full board");
        assert!(!report.has_dead_cell, "full board has no empty cell to flag");
    }

    #[test]
    fn test_symmetry_pruning_rejects_unsolvable_identical_blocks_quickly() {
        // 6x3 board (18 cells) with 7 identical 3-cell D blocks (21 cells total)
        // and an isolated dead cell at (0,2): unsolvable, and without symmetry
        // pruning DFS explores 7! redundant permutations of identical D pieces.
        let mut board = Board::new(3);
        let h = Block::new(BlockType::I);
        assert!(board.try_place(100, &h, BoardPos { row: 0, col: 0 }));
        let mut v = Block::new(BlockType::I);
        v.rotate_cw();
        assert!(board.try_place(101, &v, BoardPos { row: 1, col: 2 }));

        let blocks: Vec<(usize, Block)> = (0..7).map(|id| (id, Block::new(BlockType::D))).collect();
        let cancel = AtomicBool::new(false);
        let outcome = Solver::solve_cancellable(&board, &blocks, &cancel);
        assert!(
            matches!(outcome, SolveOutcome::NoSolution),
            "expected NoSolution with isolated dead cell, got {outcome:?}"
        );
    }

    #[test]
    fn test_symmetry_pruning_preserves_distinct_ids_on_solvable_identical_blocks() {
        // 6x4 board with repeated C (x2) and D (x4) pieces plus one B piece.
        let board = Board::new(4);
        let blocks: Vec<(usize, Block)> = vec![
            Block::new(BlockType::C),
            Block::new(BlockType::C),
            Block::new(BlockType::D),
            Block::new(BlockType::D),
            Block::new(BlockType::D),
            Block::new(BlockType::D),
            Block::new(BlockType::B),
        ]
        .into_iter()
        .enumerate()
        .collect();

        let solution = solve_sync(&board, &blocks).expect("6x4 ladder level 1 must be solvable");
        let mut seen_ids = std::collections::HashSet::new();
        let mut test_board = board.clone();
        for (block_id, origin, block) in &solution {
            assert!(
                seen_ids.insert(*block_id),
                "duplicate block_id {block_id} in solver solution"
            );
            assert!(
                test_board.try_place(*block_id, block, *origin),
                "invalid placement for block {block_id} at {origin:?}"
            );
        }
        assert!(test_board.is_full(), "solution must fill the board");
    }

    #[test]
    fn test_solver_and_constrainedness_respect_blocked_obstacles() {
        // 6×4 board with 4 chamfered corners blocked → 20 playable cells.
        // Fill with C×2 (8) + A×2 (6) + D×2 (6) = 20 cells.
        let blocked = [(0, 0), (0, 3), (5, 0), (5, 3)];
        let board = Board::with_obstacles(4, &blocked);
        let mask = Solver::board_to_bitmask(&board);
        for &(r, c) in &blocked {
            let idx = r * 4 + c;
            assert_eq!((mask >> idx) & 1, 1, "blocked cell ({r},{c}) must be set in bitmask");
        }

        let blocks: Vec<(usize, Block)> = vec![
            Block::new(BlockType::C),
            Block::new(BlockType::C),
            Block::new(BlockType::A),
            Block::new(BlockType::A),
            Block::new(BlockType::D),
            Block::new(BlockType::D),
        ]
        .into_iter()
        .enumerate()
        .collect();

        let report = Solver::constrainedness_analysis(&board, &blocks);
        assert!(
            !report.has_dead_cell,
            "blocked corners must not be flagged as dead cells"
        );
        for &(r, c, count) in &report.cell_coverage {
            if board.is_blocked(r, c) {
                assert_eq!(count, 0, "no placement may cover blocked cell ({r},{c})");
            } else {
                assert!(count > 0, "playable cell ({r},{c}) must be coverable");
            }
        }

        let sol = solve_sync(&board, &blocks).expect("chamfered 6×4 board must be solvable");
        let mut test_board = board.clone();
        for (id, origin, block) in &sol {
            assert!(
                test_board.try_place(*id, block, *origin),
                "placement for block {id} at {origin:?} must not hit blocked cells"
            );
        }
        assert!(test_board.is_full(), "solution must fill all playable cells");
        for &(r, c) in &blocked {
            assert_eq!(test_board.grid[r][c], None, "blocked cell ({r},{c}) remains empty");
        }
    }
}
