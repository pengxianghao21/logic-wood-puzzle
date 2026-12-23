// Tiling hint provider (LOG-8 Part 2). Implements the four-level hint contract
// for the tiling game.
//
// L1/L2 run `Solver::constrainedness_analysis` (pure precompute, <5ms) and
// pick the most-constrained cell / most-constrained block — the
// "most-constrained-variable" heuristic. They NEVER call the backtracking
// solver, so they stay well inside the <100ms hint budget.
// L3/L4 re-solve from the CURRENT board state (PM requirement: hints re-solve
// from where the player actually is, not the original level) and return the
// first step / full sequence. DeadEnd is reported when a dead cell exists, a
// block has zero viable placements, or the solver returns `NoSolution`.

use std::sync::atomic::AtomicBool;

use super::block::{Block, BlockType};
use super::board::{Board, BoardPos};
use super::solver::{SolveOutcome, Solver};
use crate::core::{HintProvider, HintResult};

/// Owned snapshot the hint provider operates on. The UI builds this from the
/// live `TilingState` (board + remaining tray blocks); cloning is cheap (fixed
/// 6×12 grid + a handful of small block vecs).
#[derive(Clone, Debug)]
pub struct TilingSnapshot {
    pub board: Board,
    pub remaining: Vec<(usize, Block)>,
}

/// A precise placement (L3 output; L4 returns a sequence of these).
#[derive(Clone, Debug, PartialEq)]
pub struct ExactMove {
    pub block_id: usize,
    pub origin: BoardPos,
    pub block: Block,
}

/// Tiling-game hint provider. Stateful only in that it is a unit — all real
/// state lives in the `TilingSnapshot` passed to each call.
#[derive(Debug, Default)]
pub struct TilingHintProvider;

impl TilingHintProvider {
    /// L1 nudge: the empty cell with the fewest covering placements. Cheap
    /// heuristic (no solver). Returns `DeadEnd` if any empty cell is uncoverable
    /// or any remaining block has zero viable placements (structural dead end).
    pub fn l1_nudge(board: &Board, remaining: &[(usize, Block)]) -> HintResult<Vec<BoardPos>> {
        let report = Solver::constrainedness_analysis(board, remaining);
        if report.has_dead_cell || report.block_viability.iter().any(|(_, c)| *c == 0) {
            return HintResult::DeadEnd;
        }
        let target = report
            .cell_coverage
            .into_iter()
            .filter(|(r, c, cnt)| *cnt > 0 && !board.blocked[*r][*c] && board.grid[*r][*c].is_none())
            .min_by_key(|(_, _, cnt)| *cnt);
        match target {
            None => HintResult::DeadEnd,
            Some((r, c, _)) => HintResult::Ok(vec![BoardPos { row: r, col: c }]),
        }
    }

    /// L2 direction: the remaining block with the fewest viable placements.
    /// Cheap heuristic (no solver). Returns `DeadEnd` if any block has zero
    /// viable placements (a dead block can never be placed → unsolvable).
    pub fn l2_direction(board: &Board, remaining: &[(usize, Block)]) -> HintResult<(usize, BlockType)> {
        let report = Solver::constrainedness_analysis(board, remaining);
        if report.has_dead_cell || report.block_viability.iter().any(|(_, c)| *c == 0) {
            return HintResult::DeadEnd;
        }
        let target = report
            .block_viability
            .into_iter()
            .filter(|(_, cnt)| *cnt > 0)
            .min_by_key(|(_, cnt)| *cnt);
        match target {
            None => HintResult::DeadEnd,
            Some((block_id, _)) => match remaining.iter().find(|(id, _)| *id == block_id) {
                Some((_, b)) => HintResult::Ok((block_id, b.block_type)),
                None => HintResult::DeadEnd,
            },
        }
    }

    /// L3 exact: re-solve from the current state and return the first step.
    /// Synchronous (no cancel) — the live UI uses `Solver::hint_cancellable`
    /// via the background task for cancellation; this is the testable contract.
    /// Returns `HintResult::DeadEnd` when unsolvable or when the board is
    /// already full (zero steps required).
    pub fn l3_exact(board: &Board, remaining: &[(usize, Block)]) -> HintResult<ExactMove> {
        let cancel = AtomicBool::new(false);
        match Solver::solve_cancellable(board, remaining, &cancel) {
            SolveOutcome::Found(steps) => match steps.into_iter().next() {
                Some((block_id, origin, block)) => HintResult::Ok(ExactMove {
                    block_id,
                    origin,
                    block,
                }),
                None => HintResult::DeadEnd,
            },
            SolveOutcome::NoSolution | SolveOutcome::Cancelled => HintResult::DeadEnd,
        }
    }

    /// L4 auto-solve: re-solve and return the full placement sequence.
    pub fn l4_full(board: &Board, remaining: &[(usize, Block)]) -> HintResult<Vec<ExactMove>> {
        let cancel = AtomicBool::new(false);
        match Solver::solve_cancellable(board, remaining, &cancel) {
            SolveOutcome::Found(steps) => HintResult::Ok(
                steps
                    .into_iter()
                    .map(|(block_id, origin, block)| ExactMove {
                        block_id,
                        origin,
                        block,
                    })
                    .collect(),
            ),
            SolveOutcome::NoSolution | SolveOutcome::Cancelled => HintResult::DeadEnd,
        }
    }
}

impl HintProvider for TilingHintProvider {
    type State = TilingSnapshot;
    type Highlight = BoardPos;
    type Direction = (usize, BlockType);
    type ExactMove = ExactMove;

    fn key_decision_points(&self, state: &Self::State) -> HintResult<Vec<Self::Highlight>> {
        Self::l1_nudge(&state.board, &state.remaining)
    }

    fn direction_hint(&self, state: &Self::State) -> HintResult<Self::Direction> {
        Self::l2_direction(&state.board, &state.remaining)
    }

    fn exact_hint(&self, state: &Self::State) -> HintResult<Self::ExactMove> {
        Self::l3_exact(&state.board, &state.remaining)
    }

    fn full_solution(&self, state: &Self::State) -> HintResult<Vec<Self::ExactMove>> {
        Self::l4_full(&state.board, &state.remaining)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::games::tiling::block::BlockType;

    fn fresh_fullboard() -> (Board, Vec<(usize, Block)>) {
        let board = Board::new(4);
        let blocks: Vec<Block> = vec![
            Block::new(BlockType::C),
            Block::new(BlockType::C),
            Block::new(BlockType::D),
            Block::new(BlockType::D),
            Block::new(BlockType::D),
            Block::new(BlockType::D),
            Block::new(BlockType::B),
        ];
        (board, blocks.into_iter().enumerate().collect())
    }

    #[test]
    fn l1_nudge_returns_a_cell_on_fresh_board() {
        let (board, blocks) = fresh_fullboard();
        match TilingHintProvider::l1_nudge(&board, &blocks) {
            HintResult::Ok(cells) => {
                assert_eq!(cells.len(), 1, "L1 highlights a single most-constrained cell");
                let c = &cells[0];
                assert!(board.grid[c.row][c.col].is_none(), "nudge targets an empty cell");
            }
            HintResult::DeadEnd => panic!("fresh solvable board is not a dead end"),
        }
    }

    #[test]
    fn l2_direction_returns_a_remaining_block() {
        let (board, blocks) = fresh_fullboard();
        match TilingHintProvider::l2_direction(&board, &blocks) {
            HintResult::Ok((block_id, _bt)) => {
                assert!(
                    blocks.iter().any(|(id, _)| *id == block_id),
                    "L2 must point at a remaining block"
                );
            }
            HintResult::DeadEnd => panic!("fresh solvable board is not a dead end"),
        }
    }

    #[test]
    fn l3_exact_returns_valid_first_step() {
        let (board, blocks) = fresh_fullboard();
        match TilingHintProvider::l3_exact(&board, &blocks) {
            HintResult::Ok(m) => {
                assert!(
                    board.is_valid_placement(&m.block, m.origin),
                    "L3 step is a valid placement"
                );
                assert!(
                    blocks.iter().any(|(id, _)| *id == m.block_id),
                    "L3 step uses a remaining block"
                );
            }
            HintResult::DeadEnd => panic!("fresh solvable board is not a dead end"),
        }
    }

    #[test]
    fn l4_full_solution_fills_the_board() {
        let (board, blocks) = fresh_fullboard();
        match TilingHintProvider::l4_full(&board, &blocks) {
            HintResult::Ok(steps) => {
                let mut test_board = board.clone();
                for m in &steps {
                    assert!(
                        test_board.try_place(m.block_id, &m.block, m.origin),
                        "each L4 step places"
                    );
                }
                assert!(test_board.is_full(), "L4 full solution fills the board");
            }
            HintResult::DeadEnd => panic!("fresh solvable board is not a dead end"),
        }
    }

    #[test]
    fn l1_and_l2_report_dead_end_for_unsolvable_state() {
        // 6×3 board with cell (0,2) isolated (see solver dead-cell test).
        let mut board = Board::new(3);
        let h = Block::new(BlockType::I);
        assert!(board.try_place(0, &h, BoardPos { row: 0, col: 0 }));
        let mut v = Block::new(BlockType::I);
        v.rotate_cw();
        assert!(board.try_place(1, &v, BoardPos { row: 1, col: 2 }));
        let remaining = vec![(2, Block::new(BlockType::I))];
        assert_eq!(TilingHintProvider::l1_nudge(&board, &remaining), HintResult::DeadEnd);
        assert_eq!(
            TilingHintProvider::l2_direction(&board, &remaining),
            HintResult::DeadEnd
        );
    }

    // Regression (review should-fix #1): a partially-filled board where no
    // single cell is dead but one remaining block has zero viable placements.
    // Before the fix, L1/L2 returned Ok (pointing at a live cell/block) while
    // the board was structurally unsolvable. Now both must return DeadEnd.
    #[test]
    fn l1_l2_report_dead_end_when_a_block_has_zero_viability() {
        // 6×2 board, fully filled by 6 horizontal I-2 blocks. One extra I-2
        // remains in the tray with nowhere to place → viability 0, but no
        // empty cell exists (so has_dead_cell is false). The dead block alone
        // makes the state unsolvable.
        let mut board = Board::new(2);
        let h = Block::new(BlockType::I);
        for row in 0..6 {
            assert!(board.try_place(row, &h, BoardPos { row, col: 0 }));
        }
        let remaining = vec![(6, Block::new(BlockType::I))];
        assert_eq!(
            TilingHintProvider::l1_nudge(&board, &remaining),
            HintResult::DeadEnd,
            "L1 must flag DeadEnd when a block has zero viability"
        );
        assert_eq!(
            TilingHintProvider::l2_direction(&board, &remaining),
            HintResult::DeadEnd,
            "L2 must flag DeadEnd when a block has zero viability"
        );
    }

    #[test]
    fn l3_and_l4_report_dead_end_when_no_solution() {
        let board = Board::new(1);
        let blocks = vec![(0, Block::new(BlockType::I))];
        assert_eq!(TilingHintProvider::l3_exact(&board, &blocks), HintResult::DeadEnd);
        assert_eq!(TilingHintProvider::l4_full(&board, &blocks), HintResult::DeadEnd);
    }

    #[test]
    fn trait_impl_matches_inherent_methods() {
        let (board, blocks) = fresh_fullboard();
        let snap = TilingSnapshot {
            board: board.clone(),
            remaining: blocks.clone(),
        };
        let provider = TilingHintProvider;
        assert_eq!(
            provider.key_decision_points(&snap),
            TilingHintProvider::l1_nudge(&board, &blocks)
        );
        assert_eq!(
            provider.direction_hint(&snap),
            TilingHintProvider::l2_direction(&board, &blocks)
        );
    }

    #[test]
    fn l1_is_deterministic_across_calls() {
        let (board, blocks) = fresh_fullboard();
        let a = TilingHintProvider::l1_nudge(&board, &blocks);
        let b = TilingHintProvider::l1_nudge(&board, &blocks);
        assert_eq!(a, b, "same state → same L1 hint (PM determinism requirement)");
    }

    #[test]
    fn l3_exact_returns_dead_end_when_board_is_already_full() {
        let mut board = Board::new(2);
        let h = Block::new(BlockType::I);
        for row in 0..6 {
            assert!(board.try_place(row, &h, BoardPos { row, col: 0 }));
        }
        assert!(board.is_full());
        assert_eq!(TilingHintProvider::l3_exact(&board, &[]), HintResult::DeadEnd);
        assert_eq!(
            TilingHintProvider::l3_exact(&board, &[(6, Block::new(BlockType::Filler))]),
            HintResult::DeadEnd
        );
    }

    #[test]
    fn hints_work_cleanly_on_board_with_obstacles() {
        let board = Board::with_obstacles(4, &[(0, 0), (0, 3), (5, 0), (5, 3)]);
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

        match TilingHintProvider::l1_nudge(&board, &blocks) {
            HintResult::Ok(cells) => {
                assert_eq!(cells.len(), 1);
                assert!(!board.is_blocked(cells[0].row, cells[0].col));
            }
            HintResult::DeadEnd => panic!("solvable obstacle board must yield L1 nudge"),
        }

        assert!(matches!(
            TilingHintProvider::l2_direction(&board, &blocks),
            HintResult::Ok(_)
        ));
        assert!(matches!(
            TilingHintProvider::l3_exact(&board, &blocks),
            HintResult::Ok(_)
        ));

        match TilingHintProvider::l4_full(&board, &blocks) {
            HintResult::Ok(steps) => {
                let mut b = board.clone();
                for m in &steps {
                    assert!(b.try_place(m.block_id, &m.block, m.origin));
                }
                assert!(b.is_full());
            }
            HintResult::DeadEnd => panic!("solvable obstacle board must yield L4 solution"),
        }
    }
}
