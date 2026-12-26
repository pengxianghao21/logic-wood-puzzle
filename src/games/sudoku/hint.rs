// Four-level hint provider for Wood Sudoku (`crate::core::HintProvider`).
//
// - L1 (`key_decision_points`): MRV empty cell(s) with minimum candidate count.
//   Cheap, no full search; immediately reports `DeadEnd` on conflicts or zero-
//   candidate empty cells.
// - L2 (`direction_hint`): Reveals valid candidate digits for the most-
//   constrained empty cell without placing a digit.
// - L3 (`exact_hint`): Solves from the CURRENT live board (`state.values`);
//   returns `DeadEnd` if player entries make the board unsolvable, otherwise
//   reveals the exact digit for the most-constrained empty cell.
// - L4 (`full_solution`): Solves from the current live board and emits all
//   remaining `(row, col, digit)` placements in progressive MRV order.

use crate::core::{HintProvider, HintResult};

use super::board::{mask_to_digits, SudokuGrid};
use super::solver;
use super::state::SudokuState;

/// L2 direction hint payload: target cell + its legal candidate digits.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SudokuDirectionHint {
    pub row: usize,
    pub col: usize,
    pub candidates: Vec<u8>,
}

/// L3/L4 exact placement move payload.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SudokuExactMove {
    pub row: usize,
    pub col: usize,
    pub digit: u8,
}

/// Four-level Wood Sudoku hint provider implementing `crate::core::HintProvider`.
#[derive(Clone, Copy, Debug, Default)]
pub struct SudokuHintProvider;

impl SudokuHintProvider {
    /// Construct a new stateless Sudoku hint provider.
    pub fn new() -> Self {
        Self
    }

    /// L1 nudge: highlight the most-constrained empty cell(s) (minimum candidate
    /// count). Returns `DeadEnd` if already won, any conflict exists, or any
    /// empty cell has 0 candidates.
    pub fn l1_nudge(&self, state: &SudokuState) -> HintResult<Vec<(usize, usize)>> {
        if state.is_won() {
            return HintResult::DeadEnd;
        }
        let grid = state.grid();
        if !grid.conflicts().is_empty() {
            return HintResult::DeadEnd;
        }
        let Some((_, cells)) = most_constrained_cells(&grid) else {
            return HintResult::DeadEnd;
        };
        HintResult::Ok(cells)
    }

    /// L2 direction: reveal legal candidate digits for the first most-constrained
    /// empty cell without placing a digit.
    pub fn l2_direction(&self, state: &SudokuState) -> HintResult<SudokuDirectionHint> {
        if state.is_won() {
            return HintResult::DeadEnd;
        }
        let grid = state.grid();
        if !grid.conflicts().is_empty() {
            return HintResult::DeadEnd;
        }
        let Some((_, cells)) = most_constrained_cells(&grid) else {
            return HintResult::DeadEnd;
        };
        let (row, col) = cells[0];
        let mask = grid.candidates_mask(row, col);
        HintResult::Ok(SudokuDirectionHint {
            row,
            col,
            candidates: mask_to_digits(mask, grid.dim()),
        })
    }

    /// L3 exact: solve from current `state.values` and reveal the exact digit for
    /// the most-constrained empty cell. Returns `DeadEnd` if the current entries
    /// contradict any valid solution.
    pub fn l3_exact(&self, state: &SudokuState) -> HintResult<SudokuExactMove> {
        if state.is_won() {
            return HintResult::DeadEnd;
        }
        let grid = state.grid();
        if !grid.conflicts().is_empty() {
            return HintResult::DeadEnd;
        }
        let Some(solution) = solver::solve(state.level.size, &state.values) else {
            return HintResult::DeadEnd;
        };
        let Some((_, cells)) = most_constrained_cells(&grid) else {
            return HintResult::DeadEnd;
        };
        let (row, col) = cells[0];
        let digit = solution[row * grid.dim() + col];
        HintResult::Ok(SudokuExactMove { row, col, digit })
    }

    /// L4 full solution: solve from current `state.values` and return every
    /// remaining `(row, col, digit)` move ordered iteratively by MRV.
    /// Already-won boards return `HintResult::Ok(vec![])`.
    pub fn l4_solve(&self, state: &SudokuState) -> HintResult<Vec<SudokuExactMove>> {
        if state.is_won() {
            return HintResult::Ok(Vec::new());
        }
        let mut working = state.grid();
        if !working.conflicts().is_empty() {
            return HintResult::DeadEnd;
        }
        let Some(solution) = solver::solve(state.level.size, &state.values) else {
            return HintResult::DeadEnd;
        };

        let dim = working.dim();
        let mut moves = Vec::with_capacity(working.empty_count());
        while working.empty_count() > 0 {
            let Some((_, cells)) = most_constrained_cells(&working) else {
                return HintResult::DeadEnd;
            };
            let (row, col) = cells[0];
            let digit = solution[row * dim + col];
            working.set(row, col, digit);
            moves.push(SudokuExactMove { row, col, digit });
        }
        HintResult::Ok(moves)
    }
}

impl HintProvider for SudokuHintProvider {
    type State = SudokuState;
    type Highlight = (usize, usize);
    type Direction = SudokuDirectionHint;
    type ExactMove = SudokuExactMove;

    fn key_decision_points(&self, state: &Self::State) -> HintResult<Vec<Self::Highlight>> {
        self.l1_nudge(state)
    }

    fn direction_hint(&self, state: &Self::State) -> HintResult<Self::Direction> {
        self.l2_direction(state)
    }

    fn exact_hint(&self, state: &Self::State) -> HintResult<Self::ExactMove> {
        self.l3_exact(state)
    }

    fn full_solution(&self, state: &Self::State) -> HintResult<Vec<Self::ExactMove>> {
        self.l4_solve(state)
    }
}

/// Find all empty cells sharing the minimum positive candidate count.
/// Returns `None` if there are no empty cells or if ANY empty cell has 0 candidates.
fn most_constrained_cells(grid: &SudokuGrid) -> Option<(u32, Vec<(usize, usize)>)> {
    let dim = grid.dim();
    let mut min_cnt = u32::MAX;
    let mut best = Vec::new();

    for r in 0..dim {
        for c in 0..dim {
            if grid.get(r, c) != 0 {
                continue;
            }
            let cnt = grid.candidates_mask(r, c).count_ones();
            if cnt == 0 {
                return None;
            }
            if cnt < min_cnt {
                min_cnt = cnt;
                best.clear();
                best.push((r, c));
            } else if cnt == min_cnt {
                best.push((r, c));
            }
        }
    }

    if best.is_empty() {
        None
    } else {
        Some((min_cnt, best))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::games::sudoku::level::library;
    use crate::games::sudoku::state::SudokuPhase;

    #[test]
    fn all_four_hint_levels_work_across_all_shipped_puzzles() {
        let provider = SudokuHintProvider::new();
        for level in library() {
            let key = level.key.clone();
            let mut state = SudokuState::new(level);
            let dim = state.dim();

            let l1 = match provider.key_decision_points(&state) {
                HintResult::Ok(cells) => cells,
                HintResult::DeadEnd => panic!("L1 must succeed on {key}"),
            };
            assert!(!l1.is_empty());
            for &(r, c) in &l1 {
                assert_eq!(state.value_at(r, c), 0);
            }

            let l2 = match provider.direction_hint(&state) {
                HintResult::Ok(dir) => dir,
                HintResult::DeadEnd => panic!("L2 must succeed on {key}"),
            };
            assert_eq!((l2.row, l2.col), l1[0]);
            assert!(!l2.candidates.is_empty());

            let l3 = match provider.exact_hint(&state) {
                HintResult::Ok(mv) => mv,
                HintResult::DeadEnd => panic!("L3 must succeed on {key}"),
            };
            assert_eq!((l3.row, l3.col), (l2.row, l2.col));
            assert!(
                l2.candidates.contains(&l3.digit),
                "L3 digit {} must be in L2 candidates {:?} for {key}",
                l3.digit,
                l2.candidates
            );
            assert_eq!(l3.digit, state.level.solution[l3.row * dim + l3.col]);

            let l4 = match provider.full_solution(&state) {
                HintResult::Ok(moves) => moves,
                HintResult::DeadEnd => panic!("L4 must succeed on {key}"),
            };
            assert_eq!(l4.len(), state.total_cells() - state.filled_count());
            assert_eq!(l4[0], l3);

            for mv in l4 {
                assert!(state.apply_hint_move(mv.row, mv.col, mv.digit));
            }
            assert!(state.is_won(), "replaying L4 moves must win {key}");
            assert_eq!(state.phase, SudokuPhase::Won);
            assert_eq!(provider.full_solution(&state), HintResult::Ok(Vec::new()));
            assert_eq!(provider.exact_hint(&state), HintResult::DeadEnd);
        }
    }

    #[test]
    fn bad_player_entries_trigger_dead_end() {
        let provider = SudokuHintProvider::new();

        // Case 1: direct conflict causes DeadEnd on L1..L4.
        let mut conflicted = SudokuState::from_key("sudoku_4x4_1").expect("exists");
        let dim = conflicted.dim();
        let (er, ec, dup_digit) = (0..dim)
            .flat_map(|r| (0..dim).map(move |c| (r, c)))
            .find_map(|(r, c)| {
                if conflicted.value_at(r, c) != 0 {
                    return None;
                }
                // Pick a digit already present in the same row.
                let existing = (0..dim).map(|cc| conflicted.value_at(r, cc)).find(|&v| v != 0)?;
                Some((r, c, existing))
            })
            .expect("empty cell with non-empty row");
        conflicted.select_cell(Some((er, ec)));
        assert!(conflicted.input_digit(dup_digit));
        assert!(!conflicted.conflicts().is_empty());

        assert_eq!(provider.key_decision_points(&conflicted), HintResult::DeadEnd);
        assert_eq!(provider.direction_hint(&conflicted), HintResult::DeadEnd);
        assert_eq!(provider.exact_hint(&conflicted), HintResult::DeadEnd);
        assert_eq!(provider.full_solution(&conflicted), HintResult::DeadEnd);

        // Case 2: conflict-free wrong entry (contradicts the unique solution) causes DeadEnd on L3/L4.
        let mut wrong = SudokuState::from_key("sudoku_9x9_1").expect("exists");
        let dim9 = wrong.dim();
        let grid9 = wrong.grid();
        let (wr, wc, bad_digit) = (0..dim9)
            .flat_map(|r| (0..dim9).map(move |c| (r, c)))
            .find_map(|(r, c)| {
                if wrong.value_at(r, c) != 0 {
                    return None;
                }
                let truth = wrong.level.solution[r * dim9 + c];
                let cands = mask_to_digits(grid9.candidates_mask(r, c), dim9);
                let alt = cands.into_iter().find(|&d| d != truth)?;
                Some((r, c, alt))
            })
            .expect("9x9 puzzle has an empty cell with >= 2 local candidates");
        wrong.select_cell(Some((wr, wc)));
        assert!(wrong.input_digit(bad_digit));
        assert!(wrong.conflicts().is_empty());
        assert_eq!(provider.exact_hint(&wrong), HintResult::DeadEnd);
        assert_eq!(provider.full_solution(&wrong), HintResult::DeadEnd);

        // Case 3: zero-candidate empty cell (with zero direct conflicts) triggers DeadEnd even on L1/L2.
        let mut zero_cand = SudokuState::from_key("sudoku_4x4_1").expect("exists");
        // Clear all values and create a board where (0,0) has 1,2 in row 0, 3 in col 0, 4 in box 0 -> 0 candidates, 0 conflicts.
        zero_cand.values.fill(0);
        zero_cand.fixed.fill(false);
        zero_cand.values[1] = 1; // (0,1)
        zero_cand.values[2] = 2; // (0,2)
        zero_cand.values[8] = 3; // (2,0)
        zero_cand.values[5] = 4; // (1,1)
        assert!(zero_cand.conflicts().is_empty());
        assert_eq!(zero_cand.grid().candidates_mask(0, 0), 0);
        assert_eq!(provider.key_decision_points(&zero_cand), HintResult::DeadEnd);
        assert_eq!(provider.direction_hint(&zero_cand), HintResult::DeadEnd);
        assert_eq!(provider.exact_hint(&zero_cand), HintResult::DeadEnd);
        assert_eq!(provider.full_solution(&zero_cand), HintResult::DeadEnd);
    }
}
