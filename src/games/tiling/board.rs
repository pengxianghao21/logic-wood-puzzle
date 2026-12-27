// Board module: 底盘网格管理、放置验证

use super::block::Block;

/// 底盘上的坐标
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct BoardPos {
    pub row: usize,
    pub col: usize,
}

/// 放置在底盘上的积木记录
#[derive(Clone, Debug)]
pub struct PlacedBlock {
    pub block_id: usize,
    pub block: Block,
    pub origin: BoardPos,
}

/// 底盘状态
#[derive(Clone, Debug)]
pub struct Board {
    pub rows: usize,
    pub cols: usize,
    pub active_cols: usize,
    pub grid: [[Option<usize>; 12]; 6],
    /// Permanent obstacle / cutout cells (`true` = blocked, unplayable).
    pub blocked: [[bool; 12]; 6],
    pub placed_blocks: Vec<PlacedBlock>,
}

/// Backing grid row count.
const BOARD_ROWS: usize = 6;
/// Backing grid maximum column count.
const BOARD_MAX_COLS: usize = 12;

impl Board {
    /// Creates an empty board with `active_cols` clamped to `1..=12` so grid
    /// indexing and coordinate snapping can never go out of bounds.
    pub fn new(active_cols: usize) -> Self {
        let active_cols = active_cols.clamp(1, BOARD_MAX_COLS);
        Board {
            rows: BOARD_ROWS,
            cols: BOARD_MAX_COLS,
            active_cols,
            grid: [[None; BOARD_MAX_COLS]; BOARD_ROWS],
            blocked: [[false; BOARD_MAX_COLS]; BOARD_ROWS],
            placed_blocks: Vec::new(),
        }
    }

    /// Creates an empty board with permanent obstacle/cutout cells marked blocked.
    /// Coordinates outside `0..rows × 0..active_cols` are ignored safely.
    pub fn with_obstacles(active_cols: usize, blocked_cells: &[(usize, usize)]) -> Self {
        let mut board = Self::new(active_cols);
        for &(row, col) in blocked_cells {
            if row < board.rows && col < board.active_cols {
                board.blocked[row][col] = true;
            }
        }
        board
    }

    /// Returns true if `(row, col)` is within the active region and marked blocked.
    pub fn is_blocked(&self, row: usize, col: usize) -> bool {
        row < self.rows && col < self.active_cols && self.blocked[row][col]
    }

    /// Returns all blocked `(row, col)` coordinates in the active region in row-major order.
    pub fn blocked_cells(&self) -> Vec<(usize, usize)> {
        let mut cells = Vec::new();
        for (row, blocked_row) in self.blocked.iter().enumerate().take(self.rows) {
            for (col, &is_blocked) in blocked_row.iter().enumerate().take(self.active_cols) {
                if is_blocked {
                    cells.push((row, col));
                }
            }
        }
        cells
    }

    /// Number of playable (non-blocked) cells in the active board area.
    pub fn playable_cell_count(&self) -> usize {
        let mut count = 0;
        for blocked_row in self.blocked.iter().take(self.rows) {
            for &is_blocked in blocked_row.iter().take(self.active_cols) {
                if !is_blocked {
                    count += 1;
                }
            }
        }
        count
    }

    /// 重置底盘（清除已放置积木，但保留永久障碍格）
    pub fn clear(&mut self) {
        self.grid = [[None; 12]; 6];
        self.placed_blocks.clear();
    }

    /// 获取所有可放置的空格位置（排除障碍格）
    pub fn empty_cells(&self) -> Vec<BoardPos> {
        let mut cells = Vec::new();
        for row in 0..self.rows {
            for col in 0..self.active_cols {
                if !self.blocked[row][col] && self.grid[row][col].is_none() {
                    cells.push(BoardPos { row, col });
                }
            }
        }
        cells
    }

    /// 检查放置是否合法（不越界、不重叠、不覆盖障碍格）
    pub fn is_valid_placement(&self, block: &Block, origin: BoardPos) -> bool {
        for &(dr, dc) in &block.cells {
            let r = origin.row as i8 + dr;
            let c = origin.col as i8 + dc;
            if r < 0 || r >= self.rows as i8 || c < 0 || c >= self.active_cols as i8 {
                return false;
            }
            let ru = r as usize;
            let cu = c as usize;
            if self.blocked[ru][cu] || self.grid[ru][cu].is_some() {
                return false;
            }
        }
        true
    }

    /// 尝试放置积木，返回是否成功
    pub fn try_place(&mut self, block_id: usize, block: &Block, origin: BoardPos) -> bool {
        if !self.is_valid_placement(block, origin) {
            return false;
        }
        for &(dr, dc) in &block.cells {
            let r = (origin.row as i8 + dr) as usize;
            let c = (origin.col as i8 + dc) as usize;
            self.grid[r][c] = Some(block_id);
        }
        self.placed_blocks.push(PlacedBlock {
            block_id,
            block: block.clone(),
            origin,
        });
        true
    }

    /// 移除已放置的积木
    pub fn remove_block(&mut self, block_id: usize) -> Option<PlacedBlock> {
        let idx = self.placed_blocks.iter().position(|pb| pb.block_id == block_id)?;
        let placed = self.placed_blocks.remove(idx);
        for &(dr, dc) in &placed.block.cells {
            let r = (placed.origin.row as i8 + dr) as usize;
            let c = (placed.origin.col as i8 + dc) as usize;
            self.grid[r][c] = None;
        }
        Some(placed)
    }

    /// 检查是否所有活跃区域的可玩格子都被填满（障碍格视作已封闭）
    pub fn is_full(&self) -> bool {
        for row in 0..self.rows {
            for col in 0..self.active_cols {
                if !self.blocked[row][col] && self.grid[row][col].is_none() {
                    return false;
                }
            }
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::games::tiling::block::{BlockType, ALL_BLOCK_TYPES};
    use proptest::prelude::*;

    fn arb_block_type() -> impl Strategy<Value = BlockType> {
        (0usize..11).prop_map(|i| ALL_BLOCK_TYPES[i])
    }

    fn arb_rotation() -> impl Strategy<Value = u8> {
        0u8..4
    }

    fn arb_flipped() -> impl Strategy<Value = bool> {
        proptest::bool::ANY
    }

    fn arb_active_cols() -> impl Strategy<Value = usize> {
        4usize..=12
    }

    fn make_block(bt: BlockType, rotation: u8, flipped: bool) -> Block {
        let mut b = Block::new(bt);
        if flipped {
            b.flip_horizontal();
        }
        for _ in 0..rotation {
            b.rotate_cw();
        }
        b
    }

    fn arb_origin() -> impl Strategy<Value = (usize, usize)> {
        (0usize..6, 0usize..12)
    }

    // Property 6: Placement Validation Correctness
    // is_valid_placement returns true iff all cells in-bounds AND no overlap
    // **Validates: Requirements 5.1, 5.2**
    proptest! {
        #![proptest_config(ProptestConfig::with_cases(200))]

        #[test]
        fn prop_placement_validation_correctness(
            bt in arb_block_type(),
            rotation in arb_rotation(),
            flipped in arb_flipped(),
            active_cols in arb_active_cols(),
            origin in arb_origin(),
        ) {
            let block = make_block(bt, rotation, flipped);
            let board = Board::new(active_cols);
            let pos = BoardPos { row: origin.0, col: origin.1 };

            let result = board.is_valid_placement(&block, pos);

            // Manually check: all cells in bounds and no overlap
            let mut expected = true;
            for &(dr, dc) in &block.cells {
                let r = pos.row as i8 + dr;
                let c = pos.col as i8 + dc;
                if !(0..6).contains(&r) || !(0..active_cols as i8).contains(&c) {
                    expected = false;
                    break;
                }
                if board.grid[r as usize][c as usize].is_some() {
                    expected = false;
                    break;
                }
            }

            prop_assert_eq!(result, expected,
                "block={:?} origin={:?} active_cols={}", bt, pos, active_cols);
        }
    }

    // Property 4: Valid Placement Updates Board
    // After try_place on a valid position, all block cells are marked with block_id
    // **Validates: Requirements 3.3**
    proptest! {
        #![proptest_config(ProptestConfig::with_cases(200))]

        #[test]
        fn prop_valid_placement_updates_board(
            bt in arb_block_type(),
            rotation in arb_rotation(),
            flipped in arb_flipped(),
            active_cols in arb_active_cols(),
            origin in arb_origin(),
        ) {
            let block = make_block(bt, rotation, flipped);
            let mut board = Board::new(active_cols);
            let pos = BoardPos { row: origin.0, col: origin.1 };

            if board.is_valid_placement(&block, pos) {
                let block_id = 42;
                let placed = board.try_place(block_id, &block, pos);
                prop_assert!(placed, "try_place should succeed for valid placement");

                // Every cell of the block should be marked with block_id
                for &(dr, dc) in &block.cells {
                    let r = (pos.row as i8 + dr) as usize;
                    let c = (pos.col as i8 + dc) as usize;
                    prop_assert_eq!(board.grid[r][c], Some(block_id),
                        "cell ({},{}) should be occupied by block_id {}", r, c, block_id);
                }
            }
        }
    }

    // Property 5: Invalid Placement Preserves State
    // Attempting try_place on invalid position leaves board unchanged
    // **Validates: Requirements 3.4**
    proptest! {
        #![proptest_config(ProptestConfig::with_cases(200))]

        #[test]
        fn prop_invalid_placement_preserves_state(
            bt in arb_block_type(),
            rotation in arb_rotation(),
            flipped in arb_flipped(),
            active_cols in arb_active_cols(),
            origin in arb_origin(),
        ) {
            let block = make_block(bt, rotation, flipped);
            let mut board = Board::new(active_cols);
            let pos = BoardPos { row: origin.0, col: origin.1 };

            if !board.is_valid_placement(&block, pos) {
                let grid_before = board.grid;
                let placed_count_before = board.placed_blocks.len();

                let result = board.try_place(99, &block, pos);
                prop_assert!(!result, "try_place should fail for invalid placement");
                prop_assert_eq!(board.grid, grid_before, "grid should be unchanged");
                prop_assert_eq!(board.placed_blocks.len(), placed_count_before,
                    "placed_blocks count should be unchanged");
            }
        }
    }

    // Property 7: Win Detection Correctness
    // is_full returns true iff every active cell is occupied
    // **Validates: Requirements 6.1**
    proptest! {
        #![proptest_config(ProptestConfig::with_cases(100))]

        #[test]
        fn prop_win_detection_correctness(
            active_cols in 1usize..=12,
            fill_pattern in proptest::collection::vec(proptest::bool::ANY, 72),
        ) {
            let mut board = Board::new(active_cols);

            // Fill cells according to pattern
            let mut all_filled = true;
            for (row, grid_row) in board.grid.iter_mut().enumerate() {
                for (col, cell) in grid_row.iter_mut().enumerate().take(active_cols) {
                    let idx = row * 12 + col;
                    if idx < fill_pattern.len() && fill_pattern[idx] {
                        *cell = Some(1);
                    } else {
                        all_filled = false;
                    }
                }
            }

            prop_assert_eq!(board.is_full(), all_filled,
                "is_full should match whether all active cells are occupied");
        }
    }

    #[test]
    fn board_new_clamps_active_cols_to_backing_bounds() {
        let low = Board::new(0);
        assert_eq!(low.active_cols, 1);
        assert_eq!(low.empty_cells().len(), low.rows);
        assert!(!low.is_full());

        let high = Board::new(99);
        assert_eq!(high.active_cols, 12);
        assert_eq!(high.empty_cells().len(), high.rows * 12);
        assert!(!high.is_full());

        let normal = Board::new(11);
        assert_eq!(normal.active_cols, 11);
        assert_eq!(normal.empty_cells().len(), normal.rows * 11);
        assert_eq!(normal.playable_cell_count(), normal.rows * 11);
        assert!(normal.blocked_cells().is_empty());
    }

    #[test]
    fn board_obstacles_block_placement_empty_cells_and_persist_across_clear() {
        let obstacles = [(0, 0), (0, 3), (5, 0), (5, 3), (9, 9)]; // (9,9) ignored out-of-bounds
        let mut board = Board::with_obstacles(4, &obstacles);

        assert_eq!(board.playable_cell_count(), 6 * 4 - 4);
        assert_eq!(board.blocked_cells(), vec![(0, 0), (0, 3), (5, 0), (5, 3)]);
        assert!(board.is_blocked(0, 0));
        assert!(board.is_blocked(5, 3));
        assert!(!board.is_blocked(1, 1));
        assert!(!board.is_blocked(0, 4)); // outside active_cols
        assert!(!board.is_blocked(6, 0)); // outside rows

        let empty = board.empty_cells();
        assert_eq!(empty.len(), 20);
        for &(r, c) in &[(0, 0), (0, 3), (5, 0), (5, 3)] {
            assert!(!empty.contains(&BoardPos { row: r, col: c }));
        }

        // Cannot place a block overlapping a blocked cell.
        let filler = Block::new(BlockType::Filler);
        assert!(!board.is_valid_placement(&filler, BoardPos { row: 0, col: 0 }));
        assert!(!board.try_place(1, &filler, BoardPos { row: 0, col: 0 }));

        // Can place on an unblocked cell.
        let bar = Block::new(BlockType::I);
        assert!(board.try_place(2, &bar, BoardPos { row: 0, col: 1 }));
        assert_eq!(board.empty_cells().len(), 18);

        // clear() wipes placed blocks while preserving blocked obstacles.
        board.clear();
        assert!(board.placed_blocks.is_empty());
        assert_eq!(board.blocked_cells(), vec![(0, 0), (0, 3), (5, 0), (5, 3)]);
        assert_eq!(board.empty_cells().len(), 20);
        assert!(!board.is_full());

        // Filling every non-blocked cell makes is_full() true even though blocked cells have grid == None.
        let mut id = 100;
        for r in 0..board.rows {
            for c in 0..board.active_cols {
                if !board.is_blocked(r, c) {
                    assert!(board.try_place(id, &filler, BoardPos { row: r, col: c }));
                    id += 1;
                }
            }
        }
        assert!(board.is_full());
        assert!(board.empty_cells().is_empty());
    }
}
