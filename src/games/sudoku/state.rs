// SudokuState: live playable state machine for Wood Sudoku.
//
// Tracks the active grid values, immutable given clues, pencil-mark bitmasks,
// active cell selection, note mode, undo/redo history (including automatic
// peer pencil-note pruning reversal), conflict detection, win detection, and
// transient/monotonic hint state.

use crate::core::HintLevel;

use super::board::{SudokuGrid, SudokuSize};
use super::level::{self, SudokuLevel};

/// Active screen/lifecycle phase for Wood Sudoku.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SudokuPhase {
    LevelSelection,
    Playing,
    Won,
}

/// Reversible player edit record stored on the undo/redo stacks.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SudokuAction {
    /// Placed a digit `new_value` at `(row, col)`, replacing `prev_value` and
    /// `prev_notes`, and auto-pruning `new_value` from `pruned_peer_indices`.
    SetValue {
        row: usize,
        col: usize,
        prev_value: u8,
        new_value: u8,
        prev_notes: u16,
        pruned_peer_indices: Vec<usize>,
    },
    /// Cleared a digit and/or pencil notes at `(row, col)`.
    ClearCell {
        row: usize,
        col: usize,
        prev_value: u8,
        prev_notes: u16,
    },
    /// Toggled pencil-note digit `digit` at `(row, col)`.
    ToggleNote {
        row: usize,
        col: usize,
        digit: u8,
        added: bool,
    },
    /// Snapshot captured before an in-progress Reset so accidental resets are
    /// 1-click Undo recoverable (P5).
    Reset {
        before_values: Vec<u8>,
        before_notes: Vec<u16>,
        before_selected: Option<(usize, usize)>,
        before_moves: u32,
        before_hint_count: u32,
        before_max_hint: Option<HintLevel>,
    },
}

/// Live Wood Sudoku game state for the currently-loaded puzzle.
#[derive(Clone, Debug)]
pub struct SudokuState {
    pub level: SudokuLevel,
    /// Flat live grid (`0` = empty, `1..=dim` = digit). Given clues are immutable.
    pub values: Vec<u8>,
    /// True for initial clues that cannot be overwritten or cleared.
    pub fixed: Vec<bool>,
    /// Pencil-mark bitmask per cell (`1u16 << d` = candidate note for digit `d`).
    pub notes: Vec<u16>,
    /// Currently selected board cell `(row, col)`, if any.
    pub selected: Option<(usize, usize)>,
    /// When true, digit inputs toggle pencil marks instead of placing digits.
    pub note_mode: bool,
    pub phase: SudokuPhase,
    pub elapsed_secs: f64,
    pub moves: u32,
    pub hint_count: u32,
    /// Monotonic highest hint tier used during this attempt (drives star rating).
    pub max_hint_used: Option<HintLevel>,
    /// Active hint target cell coordinate for canvas highlight (L1/L2/L3).
    pub hint_cell: Option<(usize, usize)>,
    /// Revealed valid candidates for `hint_cell` (populated on L2).
    pub hint_candidates: Vec<u8>,
    /// Revealed exact digit placement `(row, col, digit)` (populated on L3).
    pub hint_exact: Option<(usize, usize, u8)>,
    /// Currently displayed hint escalation tier (`0..=3`).
    pub hint_level: u8,
    pub status_message: Option<String>,
    undo_stack: Vec<SudokuAction>,
    redo_stack: Vec<SudokuAction>,
}

impl SudokuState {
    /// Load `level` into a fresh `Playing` state.
    pub fn new(level: SudokuLevel) -> Self {
        let len = level.clues.len();
        let fixed: Vec<bool> = level.clues.iter().map(|&v| v != 0).collect();
        let values = level.clues.clone();
        Self {
            level,
            values,
            fixed,
            notes: vec![0u16; len],
            selected: None,
            note_mode: false,
            phase: SudokuPhase::Playing,
            elapsed_secs: 0.0,
            moves: 0,
            hint_count: 0,
            max_hint_used: None,
            hint_cell: None,
            hint_candidates: Vec::new(),
            hint_exact: None,
            hint_level: 0,
            status_message: None,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
        }
    }

    /// Load a built-in level by key (e.g. `"sudoku_4x4_1"`). Returns `None` if unknown.
    pub fn from_key(key: &str) -> Option<Self> {
        level::find(key).map(Self::new)
    }

    /// Replace the active puzzle with a fresh `Playing` state for `level`.
    pub fn load_level(&mut self, level: SudokuLevel) {
        *self = Self::new(level);
    }

    /// Grid side length (`4`, `6`, or `9`).
    pub fn dim(&self) -> usize {
        self.level.size.dim()
    }

    /// Grid size variant.
    pub fn size(&self) -> SudokuSize {
        self.level.size
    }

    /// Build a `SudokuGrid` view of the current live board values.
    pub fn grid(&self) -> SudokuGrid {
        SudokuGrid {
            size: self.level.size,
            cells: self.values.clone(),
        }
    }

    /// Advance elapsed timer by `dt` seconds while actively playing.
    pub fn tick(&mut self, dt: f64) {
        if self.phase == SudokuPhase::Playing && dt.is_finite() && dt > 0.0 {
            self.elapsed_secs += dt;
        }
    }

    /// Select `(r, c)` (or clear selection with `None`). Out-of-bounds coordinates
    /// clear the selection safely.
    pub fn select_cell(&mut self, cell: Option<(usize, usize)>) {
        let dim = self.dim();
        self.selected = cell.filter(|&(r, c)| r < dim && c < dim);
    }

    /// Read value at `(r, c)` (`0` if empty or out of bounds).
    pub fn value_at(&self, r: usize, c: usize) -> u8 {
        let dim = self.dim();
        if r < dim && c < dim {
            self.values[r * dim + c]
        } else {
            0
        }
    }

    /// True iff `(r, c)` is an immutable initial clue.
    pub fn is_fixed(&self, r: usize, c: usize) -> bool {
        let dim = self.dim();
        r < dim && c < dim && self.fixed[r * dim + c]
    }

    /// Read pencil-note bitmask at `(r, c)` (`0` if out of bounds).
    pub fn notes_at(&self, r: usize, c: usize) -> u16 {
        let dim = self.dim();
        if r < dim && c < dim {
            self.notes[r * dim + c]
        } else {
            0
        }
    }

    /// Input `digit` (`1..=dim`) at the currently selected cell.
    ///
    /// - Respects immutable `fixed` clues (returns `false`).
    /// - In `note_mode`, toggles the pencil mark bit `1 << digit` on empty cells.
    /// - In normal mode, places `digit`, clears the cell's own notes, auto-prunes
    ///   `digit` from all row/column/box peer notes, clears redo stack & transient
    ///   hint, and transitions to `SudokuPhase::Won` when the grid is complete and
    ///   valid.
    pub fn input_digit(&mut self, digit: u8) -> bool {
        if self.phase != SudokuPhase::Playing {
            return false;
        }
        let dim = self.dim();
        if digit == 0 || (digit as usize) > dim {
            return false;
        }
        let Some((r, c)) = self.selected else {
            return false;
        };
        if r >= dim || c >= dim {
            return false;
        }
        let idx = r * dim + c;
        if self.fixed[idx] {
            return false;
        }

        if self.note_mode {
            if self.values[idx] != 0 {
                return false;
            }
            let bit = 1u16 << digit;
            let added = (self.notes[idx] & bit) == 0;
            self.notes[idx] ^= bit;
            self.undo_stack.push(SudokuAction::ToggleNote {
                row: r,
                col: c,
                digit,
                added,
            });
            self.redo_stack.clear();
            self.clear_active_hint();
            return true;
        }

        self.place_digit_at(r, c, digit)
    }

    /// Internal digit placement shared by `input_digit` and `apply_hint_move`.
    fn place_digit_at(&mut self, r: usize, c: usize, digit: u8) -> bool {
        let dim = self.dim();
        let idx = r * dim + c;
        if self.fixed[idx] || self.values[idx] == digit {
            return false;
        }

        let prev_value = self.values[idx];
        let prev_notes = self.notes[idx];
        self.values[idx] = digit;
        self.notes[idx] = 0;

        // Auto-prune matching pencil notes from row, column, and sub-box peers.
        let bit = 1u16 << digit;
        let pruned_peer_indices = self.prune_peer_notes(r, c, bit);

        self.undo_stack.push(SudokuAction::SetValue {
            row: r,
            col: c,
            prev_value,
            new_value: digit,
            prev_notes,
            pruned_peer_indices,
        });
        self.moves += 1;
        self.redo_stack.clear();
        self.clear_active_hint();

        if self.is_won() {
            self.phase = SudokuPhase::Won;
        }
        true
    }

    /// Clear bit `bit` from every peer cell's notes and return sorted indices
    /// whose note masks actually changed.
    fn prune_peer_notes(&mut self, r: usize, c: usize, bit: u16) -> Vec<usize> {
        let dim = self.dim();
        let self_idx = r * dim + c;
        let (box_rows, box_cols) = self.level.size.box_dims();
        let r0 = (r / box_rows) * box_rows;
        let c0 = (c / box_cols) * box_cols;

        let mut pruned = Vec::new();
        let mut try_prune = |idx: usize, notes: &mut [u16]| {
            if idx != self_idx && (notes[idx] & bit) != 0 {
                notes[idx] &= !bit;
                pruned.push(idx);
            }
        };

        for i in 0..dim {
            try_prune(r * dim + i, &mut self.notes);
            try_prune(i * dim + c, &mut self.notes);
        }
        for br in r0..(r0 + box_rows) {
            for bc in c0..(c0 + box_cols) {
                try_prune(br * dim + bc, &mut self.notes);
            }
        }
        pruned.sort_unstable();
        pruned.dedup();
        pruned
    }

    /// Erase the digit and/or pencil notes at the currently selected cell.
    /// Returns `false` if no cell is selected, the cell is fixed, or it is already empty.
    pub fn clear_cell(&mut self) -> bool {
        if self.phase != SudokuPhase::Playing {
            return false;
        }
        let dim = self.dim();
        let Some((r, c)) = self.selected else {
            return false;
        };
        if r >= dim || c >= dim {
            return false;
        }
        let idx = r * dim + c;
        if self.fixed[idx] || (self.values[idx] == 0 && self.notes[idx] == 0) {
            return false;
        }

        let prev_value = self.values[idx];
        let prev_notes = self.notes[idx];
        self.values[idx] = 0;
        self.notes[idx] = 0;
        self.undo_stack.push(SudokuAction::ClearCell {
            row: r,
            col: c,
            prev_value,
            prev_notes,
        });
        self.redo_stack.clear();
        self.clear_active_hint();
        true
    }

    /// Toggle pencil-note entry mode.
    pub fn toggle_note_mode(&mut self) {
        self.note_mode = !self.note_mode;
    }

    /// Move the active selection by `(dr, dc)` clamped to `[0, dim - 1]`.
    /// If nothing is selected yet, selects `(0, 0)`.
    pub fn move_selection(&mut self, dr: i32, dc: i32) {
        let dim = self.dim() as i32;
        if dim == 0 {
            return;
        }
        let next = match self.selected {
            None => (0, 0),
            Some((r, c)) => {
                let nr = (r as i32 + dr).clamp(0, dim - 1) as usize;
                let nc = (c as i32 + dc).clamp(0, dim - 1) as usize;
                (nr, nc)
            }
        };
        self.selected = Some(next);
    }

    /// Undo the most recent edit (digit placement, clear, or note toggle).
    /// Returns `true` if an action was undone.
    pub fn undo(&mut self) -> bool {
        let Some(action) = self.undo_stack.pop() else {
            return false;
        };
        if self.phase == SudokuPhase::Won {
            self.phase = SudokuPhase::Playing;
        }
        let dim = self.dim();
        match &action {
            SudokuAction::SetValue {
                row,
                col,
                prev_value,
                new_value,
                prev_notes,
                pruned_peer_indices,
            } => {
                let idx = row * dim + col;
                self.values[idx] = *prev_value;
                self.notes[idx] = *prev_notes;
                let bit = 1u16 << *new_value;
                for &pidx in pruned_peer_indices {
                    if pidx < self.notes.len() {
                        self.notes[pidx] |= bit;
                    }
                }
                self.moves = self.moves.saturating_sub(1);
                self.selected = Some((*row, *col));
            }
            SudokuAction::ClearCell {
                row,
                col,
                prev_value,
                prev_notes,
            } => {
                let idx = row * dim + col;
                self.values[idx] = *prev_value;
                self.notes[idx] = *prev_notes;
                self.selected = Some((*row, *col));
            }
            SudokuAction::ToggleNote { row, col, digit, added } => {
                let idx = row * dim + col;
                let bit = 1u16 << *digit;
                if *added {
                    self.notes[idx] &= !bit;
                } else {
                    self.notes[idx] |= bit;
                }
                self.selected = Some((*row, *col));
            }
            SudokuAction::Reset {
                before_values,
                before_notes,
                before_selected,
                before_moves,
                before_hint_count,
                before_max_hint,
            } => {
                self.values = before_values.clone();
                self.notes = before_notes.clone();
                self.selected = *before_selected;
                self.moves = *before_moves;
                self.hint_count = *before_hint_count;
                self.max_hint_used = *before_max_hint;
            }
        }
        self.redo_stack.push(action);
        self.clear_active_hint();
        true
    }

    /// Redo the most recently undone edit. Returns `true` if an action was redone.
    pub fn redo(&mut self) -> bool {
        let Some(action) = self.redo_stack.pop() else {
            return false;
        };
        let dim = self.dim();
        match &action {
            SudokuAction::SetValue {
                row,
                col,
                new_value,
                pruned_peer_indices,
                ..
            } => {
                let idx = row * dim + col;
                self.values[idx] = *new_value;
                self.notes[idx] = 0;
                let bit = 1u16 << *new_value;
                for &pidx in pruned_peer_indices {
                    if pidx < self.notes.len() {
                        self.notes[pidx] &= !bit;
                    }
                }
                self.moves += 1;
                self.selected = Some((*row, *col));
            }
            SudokuAction::ClearCell { row, col, .. } => {
                let idx = row * dim + col;
                self.values[idx] = 0;
                self.notes[idx] = 0;
                self.selected = Some((*row, *col));
            }
            SudokuAction::ToggleNote { row, col, digit, added } => {
                let idx = row * dim + col;
                let bit = 1u16 << *digit;
                if *added {
                    self.notes[idx] |= bit;
                } else {
                    self.notes[idx] &= !bit;
                }
                self.selected = Some((*row, *col));
            }
            SudokuAction::Reset { .. } => {
                self.values = self.level.clues.clone();
                self.notes.fill(0);
                self.selected = None;
                self.moves = 0;
                self.hint_count = 0;
                self.max_hint_used = None;
            }
        }
        self.undo_stack.push(action);
        self.clear_active_hint();
        if self.is_won() {
            self.phase = SudokuPhase::Won;
        }
        true
    }

    /// Reset the board to its initial clues. When resetting mid-game with edits or
    /// notes present, pushes a pre-reset snapshot onto `undo_stack` so accidental
    /// resets are 1-click recoverable (P5). Replaying from `Won` starts cleanly.
    pub fn reset(&mut self) {
        let recoverable = self.phase == SudokuPhase::Playing
            && (self.values != self.level.clues || self.notes.iter().any(|&n| n != 0));
        if recoverable {
            self.undo_stack.push(SudokuAction::Reset {
                before_values: self.values.clone(),
                before_notes: self.notes.clone(),
                before_selected: self.selected,
                before_moves: self.moves,
                before_hint_count: self.hint_count,
                before_max_hint: self.max_hint_used,
            });
            self.redo_stack.clear();
        } else {
            self.undo_stack.clear();
            self.redo_stack.clear();
        }
        self.values = self.level.clues.clone();
        self.notes.fill(0);
        self.selected = None;
        self.note_mode = false;
        self.phase = SudokuPhase::Playing;
        self.elapsed_secs = 0.0;
        self.moves = 0;
        self.hint_count = 0;
        self.max_hint_used = None;
        self.clear_active_hint();
    }

    /// Number of remaining placements still needed for `digit` (`0` when all `dim`
    /// non-conflicting copies are placed on the board, P6).
    pub fn digit_remaining_count(&self, digit: u8) -> usize {
        let dim = self.dim();
        if digit == 0 || (digit as usize) > dim {
            return 0;
        }
        let mut valid_count = 0usize;
        for r in 0..dim {
            for c in 0..dim {
                if self.values[r * dim + c] == digit && !self.is_conflict(r, c) {
                    valid_count += 1;
                }
            }
        }
        dim.saturating_sub(valid_count)
    }

    /// Whether there is at least one action available to undo.
    pub fn can_undo(&self) -> bool {
        !self.undo_stack.is_empty()
    }

    /// Whether there is at least one undone action available to redo.
    pub fn can_redo(&self) -> bool {
        !self.redo_stack.is_empty()
    }

    /// Sorted `(row, col)` coordinates of every cell currently in conflict.
    pub fn conflicts(&self) -> Vec<(usize, usize)> {
        self.grid().conflicts()
    }

    /// True iff cell `(r, c)` currently participates in a row/col/box duplicate.
    pub fn is_conflict(&self, r: usize, c: usize) -> bool {
        let dim = self.dim();
        if r >= dim || c >= dim {
            return false;
        }
        let v = self.values[r * dim + c];
        if v == 0 || (v as usize) > dim {
            return false;
        }
        for i in 0..dim {
            if i != c && self.values[r * dim + i] == v {
                return true;
            }
            if i != r && self.values[i * dim + c] == v {
                return true;
            }
        }
        let (box_rows, box_cols) = self.level.size.box_dims();
        let r0 = (r / box_rows) * box_rows;
        let c0 = (c / box_cols) * box_cols;
        for br in r0..(r0 + box_rows) {
            for bc in c0..(c0 + box_cols) {
                if (br != r || bc != c) && self.values[br * dim + bc] == v {
                    return true;
                }
            }
        }
        false
    }

    /// True iff every cell is filled with `1..=dim` with zero conflicts.
    pub fn is_won(&self) -> bool {
        self.grid().is_complete_and_valid()
    }

    /// Count of non-empty cells currently filled on the board.
    pub fn filled_count(&self) -> usize {
        self.values.iter().filter(|&&v| v != 0).count()
    }

    /// Total number of cells on the board (`dim * dim`).
    pub fn total_cells(&self) -> usize {
        self.values.len()
    }

    /// Level key for meta progression / persistence lookup.
    pub fn level_key(&self) -> &str {
        &self.level.key
    }

    /// Monotonically record the highest hint level used during this attempt
    /// (`None < L1 < L2 < L3 < L4`).
    pub fn record_hint_used(&mut self, level: HintLevel) {
        let should_update = match self.max_hint_used {
            None => true,
            Some(prev) => hint_level_rank(level) > hint_level_rank(prev),
        };
        if should_update {
            self.max_hint_used = Some(level);
        }
    }

    /// Clear transient hint visual fields without touching `hint_count` or
    /// `max_hint_used`.
    pub fn clear_active_hint(&mut self) {
        self.hint_cell = None;
        self.hint_candidates.clear();
        self.hint_exact = None;
        self.hint_level = 0;
        self.status_message = None;
    }

    /// Apply a solver/hint move `(r, c, digit)` directly to the board without
    /// altering the player's `note_mode` toggle. Selects `(r, c)`, records undo
    /// history, prunes peer notes, and checks win condition.
    pub fn apply_hint_move(&mut self, r: usize, c: usize, digit: u8) -> bool {
        if self.phase != SudokuPhase::Playing {
            return false;
        }
        let dim = self.dim();
        if r >= dim || c >= dim || digit == 0 || (digit as usize) > dim {
            return false;
        }
        let idx = r * dim + c;
        if self.fixed[idx] {
            return false;
        }
        self.selected = Some((r, c));
        self.place_digit_at(r, c, digit)
    }
}

fn hint_level_rank(level: HintLevel) -> u8 {
    match level {
        HintLevel::L1 => 1,
        HintLevel::L2 => 2,
        HintLevel::L3 => 3,
        HintLevel::L4 => 4,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn starter_4x4() -> SudokuState {
        SudokuState::from_key("sudoku_4x4_1").expect("sudoku_4x4_1 exists")
    }

    fn first_empty(s: &SudokuState) -> (usize, usize) {
        let dim = s.dim();
        for r in 0..dim {
            for c in 0..dim {
                if s.value_at(r, c) == 0 {
                    return (r, c);
                }
            }
        }
        panic!("expected an empty cell");
    }

    fn first_fixed(s: &SudokuState) -> (usize, usize) {
        let dim = s.dim();
        for r in 0..dim {
            for c in 0..dim {
                if s.is_fixed(r, c) {
                    return (r, c);
                }
            }
        }
        panic!("expected a fixed clue");
    }

    #[test]
    fn fixed_clues_are_immutable() {
        let mut s = starter_4x4();
        let (fr, fc) = first_fixed(&s);
        let original = s.value_at(fr, fc);
        s.select_cell(Some((fr, fc)));

        assert!(!s.input_digit(if original == 1 { 2 } else { 1 }));
        assert!(!s.clear_cell());
        s.toggle_note_mode();
        assert!(!s.input_digit(1));
        assert_eq!(s.value_at(fr, fc), original);
        assert_eq!(s.moves, 0);
        assert!(!s.can_undo());
    }

    #[test]
    fn notes_auto_prune_on_peer_placement_and_restore_on_undo() {
        let mut s = starter_4x4();
        let dim = s.dim();
        // Find two distinct empty cells sharing a row, column, or box.
        let mut pair = None;
        'outer: for r1 in 0..dim {
            for c1 in 0..dim {
                if s.value_at(r1, c1) != 0 {
                    continue;
                }
                for r2 in 0..dim {
                    for c2 in 0..dim {
                        if (r1, c1) == (r2, c2) || s.value_at(r2, c2) != 0 {
                            continue;
                        }
                        if r1 == r2 || c1 == c2 || s.level.size.box_index(r1, c1) == s.level.size.box_index(r2, c2) {
                            pair = Some(((r1, c1), (r2, c2)));
                            break 'outer;
                        }
                    }
                }
            }
        }
        let ((r1, c1), (r2, c2)) = pair.expect("must have at least one peer empty pair");
        let digit = s.level.solution[r1 * dim + c1];

        // Add pencil note `digit` to peer (r2, c2) and self (r1, c1).
        s.toggle_note_mode();
        s.select_cell(Some((r2, c2)));
        assert!(s.input_digit(digit));
        assert_ne!(s.notes_at(r2, c2) & (1u16 << digit), 0);

        s.select_cell(Some((r1, c1)));
        assert!(s.input_digit(digit));
        assert_ne!(s.notes_at(r1, c1) & (1u16 << digit), 0);

        // Place `digit` into (r1, c1) in normal mode -> clears self notes & prunes peer note.
        s.toggle_note_mode();
        assert!(s.input_digit(digit));
        assert_eq!(s.value_at(r1, c1), digit);
        assert_eq!(s.notes_at(r1, c1), 0);
        assert_eq!(s.notes_at(r2, c2) & (1u16 << digit), 0);
        assert_eq!(s.moves, 1);

        // Undo restores self note AND pruned peer note.
        assert!(s.undo());
        assert_eq!(s.value_at(r1, c1), 0);
        assert_ne!(s.notes_at(r1, c1) & (1u16 << digit), 0);
        assert_ne!(s.notes_at(r2, c2) & (1u16 << digit), 0);
        assert_eq!(s.moves, 0);

        // Redo re-places digit and re-prunes peer note.
        assert!(s.redo());
        assert_eq!(s.value_at(r1, c1), digit);
        assert_eq!(s.notes_at(r1, c1), 0);
        assert_eq!(s.notes_at(r2, c2) & (1u16 << digit), 0);
        assert_eq!(s.moves, 1);
    }

    #[test]
    fn clear_undo_redo_and_redo_invalidation() {
        let mut s = starter_4x4();
        let (r, c) = first_empty(&s);
        let d = s.level.solution[r * s.dim() + c];
        s.select_cell(Some((r, c)));

        assert!(s.input_digit(d));
        assert!(s.clear_cell());
        assert_eq!(s.value_at(r, c), 0);
        assert!(s.undo());
        assert_eq!(s.value_at(r, c), d);
        assert!(s.can_redo());

        // New edit invalidates redo stack.
        let alt = if d == 1 { 2 } else { 1 };
        assert!(s.input_digit(alt));
        assert!(!s.can_redo());
    }

    #[test]
    fn move_selection_clamps_and_starts_from_origin() {
        let mut s = starter_4x4();
        assert_eq!(s.selected, None);
        s.move_selection(1, 0);
        assert_eq!(s.selected, Some((0, 0)));
        s.move_selection(-1, -1);
        assert_eq!(s.selected, Some((0, 0)));
        s.move_selection(10, 10);
        assert_eq!(s.selected, Some((3, 3)));
    }

    #[test]
    fn solving_board_triggers_win_and_undo_reverts_phase() {
        let mut s = starter_4x4();
        let dim = s.dim();
        let sol = s.level.solution.clone();
        assert!(!s.is_won());
        assert_eq!(s.phase, SudokuPhase::Playing);

        for r in 0..dim {
            for c in 0..dim {
                if !s.is_fixed(r, c) {
                    s.select_cell(Some((r, c)));
                    assert!(s.input_digit(sol[r * dim + c]));
                }
            }
        }
        assert!(s.is_won());
        assert_eq!(s.phase, SudokuPhase::Won);
        assert_eq!(s.filled_count(), s.total_cells());

        // Undo from Won returns to Playing; redo returns to Won.
        assert!(s.undo());
        assert_eq!(s.phase, SudokuPhase::Playing);
        assert!(!s.is_won());
        assert!(s.redo());
        assert_eq!(s.phase, SudokuPhase::Won);
        assert!(s.is_won());
    }

    #[test]
    fn reset_clears_progress_and_hint_tracking() {
        let mut s = starter_4x4();
        let (r, c) = first_empty(&s);
        s.select_cell(Some((r, c)));
        s.input_digit(1);
        s.tick(12.5);
        s.hint_count = 3;
        s.record_hint_used(HintLevel::L3);
        s.record_hint_used(HintLevel::L1); // monotonic: stays L3
        assert_eq!(s.max_hint_used, Some(HintLevel::L3));

        s.reset();
        assert_eq!(s.values, s.level.clues);
        assert_eq!(s.elapsed_secs, 0.0);
        assert_eq!(s.moves, 0);
        assert_eq!(s.hint_count, 0);
        assert_eq!(s.max_hint_used, None);
        assert_eq!(s.selected, None);
        // Mid-game Reset pushes a recoverable snapshot onto undo_stack (P5).
        assert!(s.can_undo() && !s.can_redo());

        // 1-click Undo restores pre-reset values, moves, and hint tracking.
        assert!(s.undo());
        assert_eq!(s.value_at(r, c), 1);
        assert_eq!(s.moves, 1);
        assert_eq!(s.hint_count, 3);
        assert_eq!(s.max_hint_used, Some(HintLevel::L3));

        // Redo reapplies Reset cleanly.
        assert!(s.redo());
        assert_eq!(s.values, s.level.clues);
        assert_eq!(s.moves, 0);
    }

    #[test]
    fn digit_remaining_count_tracks_valid_placements_and_ignores_conflicts() {
        let mut s = starter_4x4();
        let dim = s.dim();
        let initial_ones = s.digit_remaining_count(1);
        assert!(initial_ones <= dim);
        // Fill every remaining 1 from the solution -> remaining reaches 0.
        let sol = s.level.solution.clone();
        for r in 0..dim {
            for c in 0..dim {
                if !s.is_fixed(r, c) && sol[r * dim + c] == 1 {
                    s.select_cell(Some((r, c)));
                    assert!(s.input_digit(1));
                }
            }
        }
        assert_eq!(s.digit_remaining_count(1), 0);
    }

    #[test]
    fn apply_hint_move_preserves_note_mode() {
        let mut s = starter_4x4();
        let (r, c) = first_empty(&s);
        let d = s.level.solution[r * s.dim() + c];
        s.toggle_note_mode();
        assert!(s.note_mode);
        assert!(s.apply_hint_move(r, c, d));
        assert!(s.note_mode, "apply_hint_move must not flip player's note_mode");
        assert_eq!(s.value_at(r, c), d);
        assert_eq!(s.selected, Some((r, c)));
    }

    #[test]
    fn overwrite_digit_and_conflict_detection_match_grid() {
        let mut s = starter_4x4();
        let (r, c) = first_empty(&s);
        let dim = s.dim();
        // Find a digit already present in row `r` to create a deliberate conflict.
        let dup = (0..dim)
            .map(|cc| s.value_at(r, cc))
            .find(|&v| v != 0)
            .expect("row has clue");
        let correct = s.level.solution[r * dim + c];
        assert_ne!(dup, correct);

        s.select_cell(Some((r, c)));
        assert!(s.input_digit(dup));
        assert!(s.is_conflict(r, c));
        assert!(s.conflicts().contains(&(r, c)));

        // Overwrite with correct digit -> conflict disappears.
        assert!(s.input_digit(correct));
        assert!(!s.is_conflict(r, c));
        assert!(s.conflicts().is_empty());

        // Undo brings back the conflicting digit; undo again clears to 0.
        assert!(s.undo());
        assert_eq!(s.value_at(r, c), dup);
        assert!(s.is_conflict(r, c));
        assert!(s.undo());
        assert_eq!(s.value_at(r, c), 0);
        assert!(s.conflicts().is_empty());
    }
}
