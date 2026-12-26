// Fast bitmask + MRV Sudoku solver, unique-solution verifier, and deterministic
// seeded puzzle generator.
//
// Operates on stack-allocated bitmasks (`[u16; 9]`) and an in-place empty-cell
// swap list so solving and uniqueness checks (`cap = 2`) execute in
// microseconds for 4×4/6×6 and sub-millisecond for curated 9×9 puzzles.

use super::board::SudokuSize;

/// Diagnostic metrics produced during a capped solver run (consumed by
/// `SudokuDifficultyScorer`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SolveMetrics {
    /// Number of valid solutions discovered up to the requested cap.
    pub solutions_found: usize,
    /// Total search nodes visited (including root).
    pub nodes_explored: u64,
    /// Mean candidate count at MRV decision points during search (`>= 1.0` when
    /// at least one empty cell was filled; `0.0` if already solved or invalid).
    pub avg_mrv_branching: f32,
    /// Mean candidate count across all initially empty cells before search.
    pub initial_avg_candidates: f32,
}

/// Internal stack-allocated bitmask solver state.
struct SolverState {
    size: SudokuSize,
    dim: usize,
    full_mask: u16,
    grid: [u8; 81],
    row_mask: [u16; 9],
    col_mask: [u16; 9],
    box_mask: [u16; 9],
    empties: [u8; 81],
    empty_len: usize,
    nodes_explored: u64,
    decision_nodes: u64,
    decision_branch_sum: u64,
}

impl SolverState {
    /// Validate initial clues and populate row/col/box bitmasks.
    /// Returns `None` if `cells` has wrong length, out-of-range digits, or
    /// any initial row/column/box duplicate.
    fn from_slice(size: SudokuSize, cells: &[u8]) -> Option<Self> {
        let dim = size.dim();
        let n = dim * dim;
        if cells.len() != n {
            return None;
        }

        let mut grid = [0u8; 81];
        let mut row_mask = [0u16; 9];
        let mut col_mask = [0u16; 9];
        let mut box_mask = [0u16; 9];
        let mut empties = [0u8; 81];
        let mut empty_len = 0usize;

        for (idx, &v) in cells.iter().enumerate() {
            if (v as usize) > dim {
                return None;
            }
            grid[idx] = v;
            if v == 0 {
                empties[empty_len] = idx as u8;
                empty_len += 1;
            } else {
                let r = idx / dim;
                let c = idx % dim;
                let b = size.box_index(r, c);
                let bit = 1u16 << v;
                if (row_mask[r] & bit) != 0 || (col_mask[c] & bit) != 0 || (box_mask[b] & bit) != 0 {
                    return None;
                }
                row_mask[r] |= bit;
                col_mask[c] |= bit;
                box_mask[b] |= bit;
            }
        }

        Some(Self {
            size,
            dim,
            full_mask: size.full_mask(),
            grid,
            row_mask,
            col_mask,
            box_mask,
            empties,
            empty_len,
            nodes_explored: 0,
            decision_nodes: 0,
            decision_branch_sum: 0,
        })
    }

    #[inline]
    fn candidates(&self, idx: usize) -> u16 {
        let r = idx / self.dim;
        let c = idx % self.dim;
        let b = self.size.box_index(r, c);
        self.full_mask & !(self.row_mask[r] | self.col_mask[c] | self.box_mask[b])
    }

    fn initial_avg_candidates(&self) -> f32 {
        if self.empty_len == 0 {
            return 0.0;
        }
        let sum: u32 = self.empties[..self.empty_len]
            .iter()
            .map(|&idx| self.candidates(idx as usize).count_ones())
            .sum();
        sum as f32 / self.empty_len as f32
    }

    /// Recursive MRV DFS counting solutions up to `cap`, optionally capturing
    /// the first full solution in `first_solution`.
    fn dfs(&mut self, depth: usize, cap: usize, found: &mut usize, first_solution: &mut Option<Vec<u8>>) {
        self.nodes_explored += 1;
        if *found >= cap {
            return;
        }
        if depth == self.empty_len {
            *found += 1;
            if first_solution.is_none() {
                *first_solution = Some(self.grid[..(self.dim * self.dim)].to_vec());
            }
            return;
        }

        // MRV cell selection across remaining empty slots.
        let mut best_pos = depth;
        let mut best_mask = 0u16;
        let mut best_count = u32::MAX;

        for i in depth..self.empty_len {
            let idx = self.empties[i] as usize;
            let mask = self.candidates(idx);
            let cnt = mask.count_ones();
            if cnt == 0 {
                // Dead end: prune immediately.
                return;
            }
            if cnt < best_count {
                best_count = cnt;
                best_mask = mask;
                best_pos = i;
                if cnt == 1 {
                    break;
                }
            }
        }

        self.decision_nodes += 1;
        self.decision_branch_sum += best_count as u64;

        self.empties.swap(depth, best_pos);
        let idx = self.empties[depth] as usize;
        let r = idx / self.dim;
        let c = idx % self.dim;
        let b = self.size.box_index(r, c);

        let mut remaining = best_mask;
        while remaining != 0 {
            let lsb = remaining & remaining.wrapping_neg();
            let digit = lsb.trailing_zeros() as u8;
            remaining &= remaining - 1;

            self.grid[idx] = digit;
            self.row_mask[r] |= lsb;
            self.col_mask[c] |= lsb;
            self.box_mask[b] |= lsb;

            self.dfs(depth + 1, cap, found, first_solution);

            self.grid[idx] = 0;
            self.row_mask[r] &= !lsb;
            self.col_mask[c] &= !lsb;
            self.box_mask[b] &= !lsb;

            if *found >= cap {
                break;
            }
        }

        self.empties.swap(depth, best_pos);
    }

    /// Randomized MRV DFS to build one complete valid grid deterministically
    /// from `rng`.
    fn fill_random(&mut self, depth: usize, rng: &mut SplitMix64) -> bool {
        if depth == self.empty_len {
            return true;
        }

        let mut best_pos = depth;
        let mut best_mask = 0u16;
        let mut best_count = u32::MAX;

        for i in depth..self.empty_len {
            let idx = self.empties[i] as usize;
            let mask = self.candidates(idx);
            let cnt = mask.count_ones();
            if cnt == 0 {
                return false;
            }
            if cnt < best_count {
                best_count = cnt;
                best_mask = mask;
                best_pos = i;
                if cnt == 1 {
                    break;
                }
            }
        }

        self.empties.swap(depth, best_pos);
        let idx = self.empties[depth] as usize;
        let r = idx / self.dim;
        let c = idx % self.dim;
        let b = self.size.box_index(r, c);

        let mut digits = [0u8; 9];
        let mut len = 0usize;
        let mut rem = best_mask;
        while rem != 0 {
            let lsb = rem & rem.wrapping_neg();
            digits[len] = lsb.trailing_zeros() as u8;
            len += 1;
            rem &= rem - 1;
        }
        rng.shuffle(&mut digits[..len]);

        for &digit in &digits[..len] {
            let bit = 1u16 << digit;
            self.grid[idx] = digit;
            self.row_mask[r] |= bit;
            self.col_mask[c] |= bit;
            self.box_mask[b] |= bit;

            if self.fill_random(depth + 1, rng) {
                return true;
            }

            self.grid[idx] = 0;
            self.row_mask[r] &= !bit;
            self.col_mask[c] &= !bit;
            self.box_mask[b] &= !bit;
        }

        self.empties.swap(depth, best_pos);
        false
    }
}

/// Deterministic self-contained SplitMix64 PRNG (zero external RNG dependencies).
#[derive(Clone, Debug)]
struct SplitMix64(u64);

impl SplitMix64 {
    fn new(seed: u64) -> Self {
        Self(seed.wrapping_add(0x9E37_79B9_7F4A_7C15))
    }

    fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn shuffle<T>(&mut self, slice: &mut [T]) {
        for i in (1..slice.len()).rev() {
            let j = (self.next_u64() as usize) % (i + 1);
            slice.swap(i, j);
        }
    }
}

/// Find one valid solution for `cells`, or `None` if unsolvable or invalid.
pub fn solve(size: SudokuSize, cells: &[u8]) -> Option<Vec<u8>> {
    let mut state = SolverState::from_slice(size, cells)?;
    let mut found = 0usize;
    let mut first = None;
    state.dfs(0, 1, &mut found, &mut first);
    first
}

/// Count valid solutions up to `cap`, returning `(solutions_found, nodes_explored)`.
///
/// Stops immediately once `solutions_found == cap` (passing `cap = 2` proves
/// strict unique-solution validity quickly). Invalid or conflicting inputs
/// return `(0, 0)`.
pub fn count_solutions_capped(size: SudokuSize, cells: &[u8], cap: usize) -> (usize, u64) {
    let metrics = analyze_puzzle(size, cells, cap);
    (metrics.solutions_found, metrics.nodes_explored)
}

/// Run a capped MRV solver pass and return detailed `SolveMetrics`.
pub fn analyze_puzzle(size: SudokuSize, cells: &[u8], cap: usize) -> SolveMetrics {
    if cap == 0 {
        return SolveMetrics {
            solutions_found: 0,
            nodes_explored: 0,
            avg_mrv_branching: 0.0,
            initial_avg_candidates: 0.0,
        };
    }
    let Some(mut state) = SolverState::from_slice(size, cells) else {
        return SolveMetrics {
            solutions_found: 0,
            nodes_explored: 0,
            avg_mrv_branching: 0.0,
            initial_avg_candidates: 0.0,
        };
    };

    let initial_avg_candidates = state.initial_avg_candidates();
    let mut found = 0usize;
    let mut first = None;
    state.dfs(0, cap, &mut found, &mut first);

    let avg_mrv_branching = if state.decision_nodes > 0 {
        state.decision_branch_sum as f32 / state.decision_nodes as f32
    } else {
        0.0
    };

    SolveMetrics {
        solutions_found: found,
        nodes_explored: state.nodes_explored,
        avg_mrv_branching,
        initial_avg_candidates,
    }
}

/// True iff `cells` has strictly one unique valid Sudoku solution.
pub fn has_unique_solution(size: SudokuSize, cells: &[u8]) -> bool {
    count_solutions_capped(size, cells, 2).0 == 1
}

/// Deterministically generate a unique-solution Sudoku puzzle `(clues, solution)`
/// for `size`, removing clues down toward `target_clues` while verifying
/// `count_solutions_capped(..., 2).0 == 1` on every single removal.
pub fn generate_unique_puzzle(size: SudokuSize, target_clues: usize, seed: u64) -> (Vec<u8>, Vec<u8>) {
    let n = size.cell_count();
    let target = target_clues.min(n);
    let mut rng = SplitMix64::new(seed);

    // Step 1: Generate a complete solved grid deterministically.
    let empty = vec![0u8; n];
    let mut solver = SolverState::from_slice(size, &empty).expect("empty grid is always valid");
    // Shuffle the initial empty-cell order so tie-breaking varies with the seed.
    rng.shuffle(&mut solver.empties[..n]);
    let filled = solver.fill_random(0, &mut rng);
    debug_assert!(filled, "empty Sudoku grid always has a complete fill");
    let solution = solver.grid[..n].to_vec();

    // Step 2: Carve clues in seeded random order, preserving strict uniqueness.
    let mut clues = solution.clone();
    let mut clue_count = n;
    let mut order: Vec<usize> = (0..n).collect();
    rng.shuffle(&mut order);

    for idx in order {
        if clue_count <= target {
            break;
        }
        let saved = clues[idx];
        clues[idx] = 0;
        if count_solutions_capped(size, &clues, 2).0 == 1 {
            clue_count -= 1;
        } else {
            clues[idx] = saved;
        }
    }

    (clues, solution)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::games::sudoku::board::SudokuGrid;

    #[test]
    fn solve_and_uniqueness_for_all_sizes() {
        for (size, target, seed) in [
            (SudokuSize::Mini4x4, 7, 101),
            (SudokuSize::Mid6x6, 16, 202),
            (SudokuSize::Classic9x9, 32, 303),
        ] {
            let (clues, sol) = generate_unique_puzzle(size, target, seed);
            let grid = SudokuGrid::from_cells(size, sol.clone()).expect("valid solution");
            assert!(grid.is_complete_and_valid(), "{size:?} solution must be valid");
            assert!(has_unique_solution(size, &clues), "{size:?} puzzle must be unique");
            assert_eq!(solve(size, &clues), Some(sol.clone()));

            // Determinism check: identical seed produces byte-identical puzzle.
            let (clues2, sol2) = generate_unique_puzzle(size, target, seed);
            assert_eq!(clues, clues2);
            assert_eq!(sol, sol2);
        }
    }

    #[test]
    fn ambiguous_and_conflicting_boards_detected() {
        // Completely empty 4×4 has many solutions -> capped at 2.
        let empty = vec![0u8; 16];
        let (cnt, nodes) = count_solutions_capped(SudokuSize::Mini4x4, &empty, 2);
        assert_eq!(cnt, 2);
        assert!(nodes > 0);
        assert!(!has_unique_solution(SudokuSize::Mini4x4, &empty));

        // Conflicting board has 0 solutions.
        let mut bad = vec![0u8; 16];
        bad[0] = 1;
        bad[1] = 1;
        assert_eq!(count_solutions_capped(SudokuSize::Mini4x4, &bad, 2), (0, 0));
        assert_eq!(solve(SudokuSize::Mini4x4, &bad), None);
        assert!(!has_unique_solution(SudokuSize::Mini4x4, &bad));

        // Malformed length returns (0, 0) / None cleanly.
        assert_eq!(count_solutions_capped(SudokuSize::Mini4x4, &[1, 2, 3], 2), (0, 0));
        assert_eq!(solve(SudokuSize::Mini4x4, &[1, 2, 3]), None);
    }

    #[test]
    fn cap_zero_returns_zero() {
        let empty = vec![0u8; 16];
        assert_eq!(count_solutions_capped(SudokuSize::Mini4x4, &empty, 0), (0, 0));
    }
}
