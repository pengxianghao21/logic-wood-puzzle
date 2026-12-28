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

/// Result of resolving a piece's magnetic snap position on the board (P2/P3).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MagneticSnap {
    pub origin: BoardPos,
    pub valid: bool,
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

    /// Resolve a board cell target via solid-cell coverage, nearest valid cavity magnetism,
    /// and strictly clamped in-bounds silhouette fallback (P2 & P3).
    pub fn resolve_magnetic_snap(
        &self,
        block: &Block,
        target_row: usize,
        target_col: usize,
        allow_nearby: bool,
    ) -> MagneticSnap {
        let max_r = block.cells.iter().map(|c| c.0).max().unwrap_or(0).max(0) as usize;
        let max_c = block.cells.iter().map(|c| c.1).max().unwrap_or(0).max(0) as usize;
        let block_h = max_r + 1;
        let block_w = max_c + 1;
        let max_origin_r = self.rows.saturating_sub(block_h);
        let max_origin_c = self.active_cols.saturating_sub(block_w);
        let tr = target_row.min(self.rows.saturating_sub(1));
        let tc = target_col.min(self.active_cols.saturating_sub(1));
        let count = block.cells.len().max(1) as f32;

        let centroid_dist_sq = |origin: BoardPos| -> f32 {
            let mut sr = 0.0f32;
            let mut sc = 0.0f32;
            for &(dr, dc) in &block.cells {
                sr += origin.row as f32 + dr as f32;
                sc += origin.col as f32 + dc as f32;
            }
            let dr = sr / count - tr as f32;
            let dc = sc / count - tc as f32;
            dr * dr + dc * dc
        };

        // Pass 1: valid placement where one of the piece's solid cells directly covers (tr, tc).
        let mut best_direct: Option<(f32, BoardPos)> = None;
        for &(dr, dc) in &block.cells {
            let or = tr as i32 - dr as i32;
            let oc = tc as i32 - dc as i32;
            if or < 0 || oc < 0 {
                continue;
            }
            let origin = BoardPos {
                row: or as usize,
                col: oc as usize,
            };
            if !self.is_valid_placement(block, origin) {
                continue;
            }
            let dist = centroid_dist_sq(origin);
            let better = match best_direct {
                None => true,
                Some((best_d, best_o)) => {
                    dist < best_d - 1e-4
                        || ((dist - best_d).abs() <= 1e-4 && (origin.row, origin.col) < (best_o.row, best_o.col))
                }
            };
            if better {
                best_direct = Some((dist, origin));
            }
        }
        if let Some((_, origin)) = best_direct {
            return MagneticSnap { origin, valid: true };
        }

        // Pass 2: nearest valid cavity within 1-cell neighborhood (handles `_|` inner corners).
        if allow_nearby {
            let mut best_near: Option<(i32, f32, BoardPos)> = None;
            for r in 0..=max_origin_r {
                for c in 0..=max_origin_c {
                    let origin = BoardPos { row: r, col: c };
                    if !self.is_valid_placement(block, origin) {
                        continue;
                    }
                    let mut min_cell_d2 = i32::MAX;
                    for &(dr, dc) in &block.cells {
                        let cr = r as i32 + dr as i32;
                        let cc = c as i32 + dc as i32;
                        let d2 = (cr - tr as i32).pow(2) + (cc - tc as i32).pow(2);
                        if d2 < min_cell_d2 {
                            min_cell_d2 = d2;
                        }
                    }
                    if min_cell_d2 > 2 {
                        continue;
                    }
                    let c_dist = centroid_dist_sq(origin);
                    let better = match best_near {
                        None => true,
                        Some((bd2, bc, bo)) => {
                            min_cell_d2 < bd2
                                || (min_cell_d2 == bd2
                                    && (c_dist < bc - 1e-4
                                        || ((c_dist - bc).abs() <= 1e-4
                                            && (origin.row, origin.col) < (bo.row, bo.col))))
                        }
                    };
                    if better {
                        best_near = Some((min_cell_d2, c_dist, origin));
                    }
                }
            }
            if let Some((_, _, origin)) = best_near {
                return MagneticSnap { origin, valid: true };
            }
        }

        // Pass 3: strictly clamped in-bounds invalid silhouette centered around target.
        let ideal_r = tr as f32 - (block_h as f32 - 1.0) * 0.5;
        let ideal_c = tc as f32 - (block_w as f32 - 1.0) * 0.5;
        let row = ideal_r.round().clamp(0.0, max_origin_r as f32) as usize;
        let col = ideal_c.round().clamp(0.0, max_origin_c as f32) as usize;
        MagneticSnap {
            origin: BoardPos { row, col },
            valid: false,
        }
    }

    /// Resolve continuous drag position with local cavity magnetism and strict in-bounds clamping.
    pub fn resolve_drag_snap(
        &self,
        block: &Block,
        ideal_row: f32,
        ideal_col: f32,
        cursor_row: usize,
        cursor_col: usize,
    ) -> MagneticSnap {
        let max_r = block.cells.iter().map(|c| c.0).max().unwrap_or(0).max(0) as usize;
        let max_c = block.cells.iter().map(|c| c.1).max().unwrap_or(0).max(0) as usize;
        let max_origin_r = self.rows.saturating_sub(max_r + 1);
        let max_origin_c = self.active_cols.saturating_sub(max_c + 1);

        let clamped_r = ideal_row.round().clamp(0.0, max_origin_r as f32) as usize;
        let clamped_c = ideal_col.round().clamp(0.0, max_origin_c as f32) as usize;
        let base = BoardPos {
            row: clamped_r,
            col: clamped_c,
        };
        if self.is_valid_placement(block, base) {
            return MagneticSnap {
                origin: base,
                valid: true,
            };
        }

        // Search local 3×3 neighborhood around the dragged bounding origin for a valid cavity snap.
        let r_lo = clamped_r.saturating_sub(1);
        let r_hi = (clamped_r + 1).min(max_origin_r);
        let c_lo = clamped_c.saturating_sub(1);
        let c_hi = (clamped_c + 1).min(max_origin_c);
        let mut best: Option<(f32, BoardPos)> = None;
        for r in r_lo..=r_hi {
            for c in c_lo..=c_hi {
                let origin = BoardPos { row: r, col: c };
                if !self.is_valid_placement(block, origin) {
                    continue;
                }
                let dist = (r as f32 - ideal_row).powi(2) + (c as f32 - ideal_col).powi(2);
                if best.is_none_or(|(bd, _)| dist < bd) {
                    best = Some((dist, origin));
                }
            }
        }
        if let Some((_, origin)) = best {
            return MagneticSnap { origin, valid: true };
        }

        // Fallback: if cursor sits directly on an open cell covered by a nearby valid placement.
        let direct = self.resolve_magnetic_snap(block, cursor_row, cursor_col, false);
        if direct.valid {
            let dist = (direct.origin.row as f32 - ideal_row).powi(2) + (direct.origin.col as f32 - ideal_col).powi(2);
            if dist <= 2.25 {
                return direct;
            }
        }

        MagneticSnap {
            origin: base,
            valid: false,
        }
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

    #[test]
    fn resolve_magnetic_snap_fits_l_cavity_when_bbox_origin_occupied() {
        // 6×4 board where `(3,2)` is occupied and the `_|` cavity `(3,3), (4,2), (4,3)` is open.
        let mut board = Board::new(4);
        let filler = Block::new(BlockType::Filler);
        for r in 0..6 {
            for c in 0..4 {
                let in_cavity = matches!((r, c), (3, 3) | (4, 2) | (4, 3));
                if !in_cavity {
                    assert!(board.try_place(r * 10 + c + 1, &filler, BoardPos { row: r, col: c }));
                }
            }
        }

        // Rotate D into `_|` shape: cells `[(0, 1), (1, 0), (1, 1)]`.
        let mut l_piece = Block::new(BlockType::D);
        l_piece.rotate_cw();
        l_piece.rotate_cw();
        assert_eq!(l_piece.sorted_cells(), vec![(0, 1), (1, 0), (1, 1)]);

        // Hovering any open cell of the cavity resolves directly to valid origin (3, 2).
        for &(tr, tc) in &[(3, 3), (4, 2), (4, 3)] {
            let snap = board.resolve_magnetic_snap(&l_piece, tr, tc, true);
            assert!(snap.valid, "cavity target ({tr},{tc}) must snap validly");
            assert_eq!(snap.origin, BoardPos { row: 3, col: 2 });
        }

        // Even hovering the occupied inner corner (3, 2) snaps magnetically into the adjacent cavity.
        let near = board.resolve_magnetic_snap(&l_piece, 3, 2, true);
        assert!(near.valid, "occupied inner corner (3,2) should magnetically snap");
        assert_eq!(near.origin, BoardPos { row: 3, col: 2 });

        // Dragging slightly off-center (3.4, 2.4) also snaps magnetically into (3, 2).
        let drag = board.resolve_drag_snap(&l_piece, 3.4, 2.4, 4, 3);
        assert!(drag.valid);
        assert_eq!(drag.origin, BoardPos { row: 3, col: 2 });
    }

    #[test]
    fn resolve_magnetic_snap_clamps_invalid_preview_strictly_in_bounds() {
        let mut board = Board::new(4);
        let filler = Block::new(BlockType::Filler);
        // Fill the entire bottom-right corner so no valid placement exists near (5, 3).
        for r in 0..6 {
            for c in 0..4 {
                assert!(board.try_place(r * 10 + c + 1, &filler, BoardPos { row: r, col: c }));
            }
        }
        let bar = Block::new(BlockType::B); // 1×4 horizontal bar
        let snap = board.resolve_magnetic_snap(&bar, 5, 3, true);
        assert!(!snap.valid);
        for &(dr, dc) in &bar.cells {
            let r = snap.origin.row + dr as usize;
            let c = snap.origin.col + dc as usize;
            assert!(
                r < board.rows && c < board.active_cols,
                "cell ({r},{c}) spilled off board"
            );
        }

        let drag = board.resolve_drag_snap(&bar, 5.4, 3.4, 5, 3);
        assert!(!drag.valid);
        for &(dr, dc) in &bar.cells {
            let r = drag.origin.row + dr as usize;
            let c = drag.origin.col + dc as usize;
            assert!(
                r < board.rows && c < board.active_cols,
                "drag cell ({r},{c}) spilled off board"
            );
        }
    }
}
