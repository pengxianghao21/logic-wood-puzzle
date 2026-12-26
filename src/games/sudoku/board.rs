// Sudoku board variants and grid primitives.
//
// Supports 4×4 (2×2 boxes), 6×6 (2×3 boxes), and 9×9 (3×3 boxes) grids backed
// by a compact flat `Vec<u8>` (`0` = empty, `1..=dim` = placed digit).
// Bitmasks use `1u16 << digit` for `digit in 1..=dim` so candidates, solver
// constraints, and pencil notes share one uniform bit layout.

use serde::{Deserialize, Serialize};

/// Supported Wood Sudoku grid sizes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SudokuSize {
    /// 4×4 starter board with 2×2 boxes (digits 1..=4).
    Mini4x4,
    /// 6×6 artisan board with 2×3 boxes (digits 1..=6).
    Mid6x6,
    /// 9×9 classic board with 3×3 boxes (digits 1..=9).
    Classic9x9,
}

impl SudokuSize {
    /// Grid side length (`4`, `6`, or `9`).
    pub const fn dim(self) -> usize {
        match self {
            Self::Mini4x4 => 4,
            Self::Mid6x6 => 6,
            Self::Classic9x9 => 9,
        }
    }

    /// Sub-box dimensions `(box_rows, box_cols)`.
    pub const fn box_dims(self) -> (usize, usize) {
        match self {
            Self::Mini4x4 => (2, 2),
            Self::Mid6x6 => (2, 3),
            Self::Classic9x9 => (3, 3),
        }
    }

    /// Total number of cells (`dim * dim`).
    pub const fn cell_count(self) -> usize {
        let d = self.dim();
        d * d
    }

    /// Bitmask with bits `1..=dim` all set.
    pub const fn full_mask(self) -> u16 {
        ((1u16 << self.dim()) - 1) << 1
    }

    /// All three supported sizes in ascending difficulty order.
    pub const fn all() -> [SudokuSize; 3] {
        [Self::Mini4x4, Self::Mid6x6, Self::Classic9x9]
    }

    /// Map a grid side length (`4`, `6`, or `9`) back to its `SudokuSize`.
    pub const fn from_dim(dim: usize) -> Option<Self> {
        match dim {
            4 => Some(Self::Mini4x4),
            6 => Some(Self::Mid6x6),
            9 => Some(Self::Classic9x9),
            _ => None,
        }
    }

    /// Zero-based sub-box index for cell `(r, c)`.
    pub const fn box_index(self, r: usize, c: usize) -> usize {
        let (box_rows, box_cols) = self.box_dims();
        let boxes_per_row = self.dim() / box_cols;
        (r / box_rows) * boxes_per_row + (c / box_cols)
    }
}

/// Convert a candidate/note bitmask (bit `d` = digit `d`) into sorted digits `1..=dim`.
pub fn mask_to_digits(mask: u16, dim: usize) -> Vec<u8> {
    let mut digits = Vec::with_capacity(dim);
    for d in 1..=dim {
        if (mask & (1u16 << d)) != 0 {
            digits.push(d as u8);
        }
    }
    digits
}

/// Compact flat Sudoku grid (`0` = empty, `1..=dim` = digit).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SudokuGrid {
    pub size: SudokuSize,
    pub cells: Vec<u8>,
}

impl SudokuGrid {
    /// Create an empty grid of the given size.
    pub fn new(size: SudokuSize) -> Self {
        Self {
            size,
            cells: vec![0; size.cell_count()],
        }
    }

    /// Construct a validated grid from a flat cell vector (`len == dim * dim`,
    /// every entry in `0..=dim`). Returns `None` if malformed.
    pub fn from_cells(size: SudokuSize, cells: Vec<u8>) -> Option<Self> {
        let dim = size.dim();
        if cells.len() != dim * dim {
            return None;
        }
        if cells.iter().any(|&v| (v as usize) > dim) {
            return None;
        }
        Some(Self { size, cells })
    }

    /// Grid variant.
    pub fn size(&self) -> SudokuSize {
        self.size
    }

    /// Grid side length (`4`, `6`, or `9`).
    pub fn dim(&self) -> usize {
        self.size.dim()
    }

    /// Read-only view of the flat cell array.
    pub fn cells(&self) -> &[u8] {
        &self.cells
    }

    /// Read the value at `(r, c)` (`0` if empty or out of bounds).
    pub fn get(&self, r: usize, c: usize) -> u8 {
        let dim = self.dim();
        if r < dim && c < dim {
            self.cells[r * dim + c]
        } else {
            0
        }
    }

    /// Write `v` (`0..=dim`) to `(r, c)`. Out-of-bounds coordinates or values
    /// exceeding `dim` are ignored.
    pub fn set(&mut self, r: usize, c: usize, v: u8) {
        let dim = self.dim();
        if r < dim && c < dim && (v as usize) <= dim {
            self.cells[r * dim + c] = v;
        }
    }

    /// Zero-based sub-box index containing `(r, c)`.
    pub fn box_index(&self, r: usize, c: usize) -> usize {
        self.size.box_index(r, c)
    }

    /// Bitmask of legal candidate digits (bit `d` = digit `d`) for an empty cell
    /// `(r, c)`. Returns `0` if `(r, c)` is out of bounds or already filled.
    pub fn candidates_mask(&self, r: usize, c: usize) -> u16 {
        let dim = self.dim();
        if r >= dim || c >= dim || self.cells[r * dim + c] != 0 {
            return 0;
        }

        let mut used: u16 = 0;
        // Row & column peers.
        for i in 0..dim {
            let rv = self.cells[r * dim + i];
            if rv != 0 {
                used |= 1u16 << rv;
            }
            let cv = self.cells[i * dim + c];
            if cv != 0 {
                used |= 1u16 << cv;
            }
        }

        // Sub-box peers.
        let (box_rows, box_cols) = self.size.box_dims();
        let r0 = (r / box_rows) * box_rows;
        let c0 = (c / box_cols) * box_cols;
        for br in r0..(r0 + box_rows) {
            for bc in c0..(c0 + box_cols) {
                let bv = self.cells[br * dim + bc];
                if bv != 0 {
                    used |= 1u16 << bv;
                }
            }
        }

        self.size.full_mask() & !used
    }

    /// Return sorted, deduplicated `(r, c)` coordinates of every filled cell
    /// participating in a row, column, or sub-box duplicate.
    pub fn conflicts(&self) -> Vec<(usize, usize)> {
        let dim = self.dim();
        let mut flagged = vec![false; dim * dim];

        // Check rows.
        for r in 0..dim {
            let mut seen: u16 = 0;
            let mut dup: u16 = 0;
            for c in 0..dim {
                let v = self.cells[r * dim + c];
                if v != 0 && (v as usize) <= dim {
                    let bit = 1u16 << v;
                    if (seen & bit) != 0 {
                        dup |= bit;
                    }
                    seen |= bit;
                }
            }
            if dup != 0 {
                for c in 0..dim {
                    let v = self.cells[r * dim + c];
                    if v != 0 && (dup & (1u16 << v)) != 0 {
                        flagged[r * dim + c] = true;
                    }
                }
            }
        }

        // Check columns.
        for c in 0..dim {
            let mut seen: u16 = 0;
            let mut dup: u16 = 0;
            for r in 0..dim {
                let v = self.cells[r * dim + c];
                if v != 0 && (v as usize) <= dim {
                    let bit = 1u16 << v;
                    if (seen & bit) != 0 {
                        dup |= bit;
                    }
                    seen |= bit;
                }
            }
            if dup != 0 {
                for r in 0..dim {
                    let v = self.cells[r * dim + c];
                    if v != 0 && (dup & (1u16 << v)) != 0 {
                        flagged[r * dim + c] = true;
                    }
                }
            }
        }

        // Check sub-boxes.
        let (box_rows, box_cols) = self.size.box_dims();
        for br0 in (0..dim).step_by(box_rows) {
            for bc0 in (0..dim).step_by(box_cols) {
                let mut seen: u16 = 0;
                let mut dup: u16 = 0;
                for r in br0..(br0 + box_rows) {
                    for c in bc0..(bc0 + box_cols) {
                        let v = self.cells[r * dim + c];
                        if v != 0 && (v as usize) <= dim {
                            let bit = 1u16 << v;
                            if (seen & bit) != 0 {
                                dup |= bit;
                            }
                            seen |= bit;
                        }
                    }
                }
                if dup != 0 {
                    for r in br0..(br0 + box_rows) {
                        for c in bc0..(bc0 + box_cols) {
                            let v = self.cells[r * dim + c];
                            if v != 0 && (dup & (1u16 << v)) != 0 {
                                flagged[r * dim + c] = true;
                            }
                        }
                    }
                }
            }
        }

        let mut out = Vec::new();
        for r in 0..dim {
            for c in 0..dim {
                if flagged[r * dim + c] {
                    out.push((r, c));
                }
            }
        }
        out
    }

    /// True iff `(r, c)` holds a non-zero digit that duplicates another cell in
    /// its row, column, or sub-box.
    pub fn is_conflict(&self, r: usize, c: usize) -> bool {
        let dim = self.dim();
        if r >= dim || c >= dim {
            return false;
        }
        let v = self.cells[r * dim + c];
        if v == 0 || (v as usize) > dim {
            return false;
        }

        for i in 0..dim {
            if i != c && self.cells[r * dim + i] == v {
                return true;
            }
            if i != r && self.cells[i * dim + c] == v {
                return true;
            }
        }

        let (box_rows, box_cols) = self.size.box_dims();
        let r0 = (r / box_rows) * box_rows;
        let c0 = (c / box_cols) * box_cols;
        for br in r0..(r0 + box_rows) {
            for bc in c0..(c0 + box_cols) {
                if (br != r || bc != c) && self.cells[br * dim + bc] == v {
                    return true;
                }
            }
        }
        false
    }

    /// True iff every cell is filled with `1..=dim` and every row, column, and
    /// sub-box contains each digit `1..=dim` exactly once.
    pub fn is_complete_and_valid(&self) -> bool {
        let dim = self.dim();
        if self.cells.len() != dim * dim {
            return false;
        }
        let full = self.size.full_mask();
        let mut row_masks = [0u16; 9];
        let mut col_masks = [0u16; 9];
        let mut box_masks = [0u16; 9];

        for (r, row_mask) in row_masks.iter_mut().enumerate().take(dim) {
            for (c, col_mask) in col_masks.iter_mut().enumerate().take(dim) {
                let v = self.cells[r * dim + c];
                if v == 0 || (v as usize) > dim {
                    return false;
                }
                let bit = 1u16 << v;
                let b = self.size.box_index(r, c);
                if (*row_mask & bit) != 0 || (*col_mask & bit) != 0 || (box_masks[b] & bit) != 0 {
                    return false;
                }
                *row_mask |= bit;
                *col_mask |= bit;
                box_masks[b] |= bit;
            }
        }

        (0..dim).all(|i| row_masks[i] == full && col_masks[i] == full && box_masks[i] == full)
    }

    /// Number of empty (`0`) cells remaining on the board.
    pub fn empty_count(&self) -> usize {
        self.cells.iter().filter(|&&v| v == 0).count()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn size_metadata_and_box_indices() {
        assert_eq!(
            SudokuSize::all(),
            [SudokuSize::Mini4x4, SudokuSize::Mid6x6, SudokuSize::Classic9x9]
        );
        assert_eq!(SudokuSize::Mini4x4.dim(), 4);
        assert_eq!(SudokuSize::Mini4x4.box_dims(), (2, 2));
        assert_eq!(SudokuSize::Mid6x6.dim(), 6);
        assert_eq!(SudokuSize::Mid6x6.box_dims(), (2, 3));
        assert_eq!(SudokuSize::Classic9x9.dim(), 9);
        assert_eq!(SudokuSize::Classic9x9.box_dims(), (3, 3));

        // Mid6x6 has 3 vertical bands of 2 rows and 2 horizontal stacks of 3 cols -> 6 boxes (0..6).
        assert_eq!(SudokuSize::Mid6x6.box_index(0, 0), 0);
        assert_eq!(SudokuSize::Mid6x6.box_index(1, 2), 0);
        assert_eq!(SudokuSize::Mid6x6.box_index(0, 3), 1);
        assert_eq!(SudokuSize::Mid6x6.box_index(2, 0), 2);
        assert_eq!(SudokuSize::Mid6x6.box_index(3, 4), 3);
        assert_eq!(SudokuSize::Mid6x6.box_index(4, 1), 4);
        assert_eq!(SudokuSize::Mid6x6.box_index(5, 5), 5);
    }

    #[test]
    fn grid_get_set_candidates_and_empty_count() {
        let mut g = SudokuGrid::new(SudokuSize::Mini4x4);
        assert_eq!(g.empty_count(), 16);
        assert_eq!(mask_to_digits(g.candidates_mask(0, 0), 4), vec![1, 2, 3, 4]);

        g.set(0, 1, 2);
        g.set(1, 0, 3);
        g.set(3, 0, 4);
        assert_eq!(g.get(0, 1), 2);
        assert_eq!(g.empty_count(), 13);
        // (0,0) sees 2 in row/box, 3 in col/box, 4 in col -> only candidate 1 remains.
        assert_eq!(mask_to_digits(g.candidates_mask(0, 0), 4), vec![1]);
        // Filled cells report 0 candidates.
        assert_eq!(g.candidates_mask(0, 1), 0);
        // Invalid values and OOB writes are ignored safely.
        g.set(0, 0, 9);
        assert_eq!(g.get(0, 0), 0);
        g.set(10, 10, 1);
        assert_eq!(g.get(10, 10), 0);
    }

    #[test]
    fn conflicts_detects_row_col_and_box_duplicates() {
        let mut g = SudokuGrid::new(SudokuSize::Mini4x4);
        g.set(0, 0, 1);
        g.set(0, 3, 1); // row conflict with (0,0)
        g.set(2, 0, 2);
        g.set(3, 0, 2); // col + box conflict
        g.set(2, 2, 4);
        g.set(3, 3, 4); // box-only conflict
        let conflicts = g.conflicts();
        assert_eq!(conflicts, vec![(0, 0), (0, 3), (2, 0), (2, 2), (3, 0), (3, 3)]);
        for r in 0..4 {
            for c in 0..4 {
                assert_eq!(g.is_conflict(r, c), conflicts.contains(&(r, c)));
            }
        }
        assert!(!g.is_complete_and_valid());
    }

    #[test]
    fn complete_and_valid_check_across_sizes() {
        let solved4 = vec![1, 2, 3, 4, 3, 4, 1, 2, 2, 1, 4, 3, 4, 3, 2, 1];
        let mut g4 = SudokuGrid::from_cells(SudokuSize::Mini4x4, solved4).expect("valid 4x4");
        assert!(g4.is_complete_and_valid());
        assert!(g4.conflicts().is_empty());

        // Break one cell -> no longer complete and valid.
        g4.set(0, 0, 2);
        assert!(!g4.is_complete_and_valid());
        assert!(!g4.conflicts().is_empty());

        let solved6 = vec![
            1, 2, 3, 4, 5, 6, 4, 5, 6, 1, 2, 3, 2, 3, 1, 5, 6, 4, 5, 6, 4, 2, 3, 1, 3, 1, 2, 6, 4, 5, 6, 4, 5, 3, 1, 2,
        ];
        let g6 = SudokuGrid::from_cells(SudokuSize::Mid6x6, solved6).expect("valid 6x6");
        assert!(g6.is_complete_and_valid());
        assert!(g6.conflicts().is_empty());
    }
}
