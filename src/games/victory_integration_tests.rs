// LOG-32 CT-1 P1-1: Victory-condition integration tests across all shipped games.
//
// For each game (tiling / memory / sokoban) this module verifies the three
// properties a unit test on the solver or win-check alone cannot catch:
//   1. Solvable     — the level generator's output is solvable (no dead levels).
//   2. Non-trivial  — the generated initial state is NOT already won (no instant-win).
//   3. Win trigger  — a real play sequence reaches the Won state (no miss / no false).
//
// These are integration tests: they drive the full generate → play → judge
// chain through each game's public API. Solver algorithms, level designs, and
// game logic stay owned by their respective roles (Puzzle Algorithmist / Game
// PM / Rust Dev); this module only exercises them end-to-end. The sokoban
// play-driver below searches the public `move_player` state space — it is test
// infrastructure that plays the game as a human would, not a new solver.

use std::collections::{HashSet, VecDeque};
use std::sync::atomic::AtomicBool;

use super::memory::{CardState, MemoryDifficulty, MemoryPhase, MemoryState};
use super::sokoban::level::{library, Direction, ALL_DIRECTIONS};
use super::sokoban::state::{MoveOutcome, SokobanPhase};
use super::sokoban::SokobanState;
use super::sudoku::{has_unique_solution, library as sudoku_library, solve as solve_sudoku, SudokuPhase, SudokuState};
use super::tiling::solver::SolveOutcome;
use super::tiling::{Block, GameMode, LadderLevel, Solver, TilingState};

/// De-duplication key for the sokoban play search: player position + sorted
/// box positions. Two states with the same key are equivalent for solving.
type SokobanKey = ((usize, usize), Vec<(usize, usize)>);

// ===========================================================================
// Tiling — FullBoard + Ladder 1-5 (the winnable modes; FreePlay is a sandbox
// with no win condition and is intentionally out of scope).
// ===========================================================================

/// Run the three victory-condition checks for one tiling mode.
fn assert_tiling_level(mode: GameMode) {
    let mut state = TilingState::new();
    state.start_game(mode);

    // (2) Non-trivial: a freshly generated level must not be already won.
    assert!(
        !state.board.is_full(),
        "{mode:?}: freshly started level must not be an instant-win"
    );

    // (1) Solvable: the production solver must find a complete placement for
    // the generator's output (empty board + the mode's block inventory).
    let cancel = AtomicBool::new(false);
    let blocks: Vec<(usize, Block)> = state.tray_blocks.clone();
    let solution = match Solver::solve_cancellable(&state.board, &blocks, &cancel) {
        SolveOutcome::Found(sol) => sol,
        other => panic!("{mode:?}: shipped level must be solvable, solver returned {other:?}"),
    };

    // (3) Win trigger: replaying the solution through the real placement path
    // fills the board (the tiling win condition).
    let mut board = state.board.clone();
    for (block_id, pos, block) in &solution {
        assert!(
            board.try_place(*block_id, block, *pos),
            "{mode:?}: every solver step must be a legal placement (block {block_id} at {pos:?})"
        );
    }
    assert!(
        board.is_full(),
        "{mode:?}: board must be full after applying the solver solution"
    );
}

#[test]
fn tiling_full_board_is_solvable_not_trivial_and_winnable() {
    assert_tiling_level(GameMode::FullBoard);
}

#[test]
fn tiling_ladder_levels_are_solvable_not_trivial_and_winnable() {
    for level in [
        LadderLevel::Level1,
        LadderLevel::Level2,
        LadderLevel::Level3,
        LadderLevel::Level4,
        LadderLevel::Level5,
    ] {
        assert_tiling_level(GameMode::Ladder(level));
    }
}

// ===========================================================================
// Memory Match — all four difficulties, deterministic seeds.
// ===========================================================================

/// Verify the deck is well-formed: every pattern_id appears exactly twice.
/// This is the structural "solvability" guarantee for memory — pairs exist by
/// construction, so a complete play sequence is always reachable.
fn assert_memory_deck_valid(state: &MemoryState) {
    let pairs = state.difficulty.pairs();
    let mut counts = std::collections::HashMap::new();
    for card in &state.cards {
        *counts.entry(card.pattern_id).or_insert(0usize) += 1;
    }
    assert_eq!(
        counts.len(),
        pairs,
        "deck must contain exactly {pairs} distinct patterns"
    );
    for (id, count) in &counts {
        assert_eq!(*count, 2, "pattern {id} must appear exactly twice, not {count}");
    }
}

/// Find the indices of the first unmatched FaceDown pair.
fn first_face_down_pair(state: &MemoryState) -> [usize; 2] {
    for i in 0..state.cards.len() {
        if state.cards[i].state != CardState::FaceDown {
            continue;
        }
        for j in (i + 1)..state.cards.len() {
            if state.cards[j].state != CardState::FaceDown {
                continue;
            }
            if state.cards[i].pattern_id == state.cards[j].pattern_id {
                return [i, j];
            }
        }
    }
    panic!("no unmatched face-down pair remains");
}

/// Run the three victory-condition checks for one memory difficulty + seed.
fn assert_memory_level(difficulty: MemoryDifficulty, seed: u64) {
    let mut s = MemoryState::new();
    s.start_game_seeded(difficulty, seed);

    // (1) Solvable: deck is well-formed (pairs exist).
    assert_memory_deck_valid(&s);
    assert_eq!(s.cards.len(), s.rows * s.cols, "deck size must match grid");

    // Enter Playing (Beginner/Easy have a preview; Medium/Hard skip it).
    s.tick(s.difficulty.preview_secs() + 0.01);
    assert_eq!(s.phase, MemoryPhase::Playing, "must reach Playing after preview");

    // (2) Non-trivial: nothing matched yet, not won.
    assert_eq!(s.matched_pairs, 0, "fresh level must have zero matched pairs");
    assert!(!s.is_won(), "fresh level must not be an instant-win");

    // (3) Win trigger: flip every matching pair through the real flip_card path.
    let pairs = s.difficulty.pairs();
    for _ in 0..pairs {
        let [a, b] = first_face_down_pair(&s);
        assert!(s.flip_card(a), "first flip of a pair must be accepted");
        assert!(s.flip_card(b), "second flip of a matching pair must be accepted");
    }
    assert!(s.is_won(), "matching all pairs must trigger Won");
    assert_eq!(s.matched_pairs, pairs);
    assert_eq!(s.phase, MemoryPhase::Won);
}

#[test]
fn memory_every_difficulty_is_solvable_not_trivial_and_winnable() {
    // A spread of deterministic seeds per difficulty. Memory is solvable by
    // construction (pairs always exist), so the integration value is the
    // non-trivial + win-trigger chain across the full difficulty range.
    for &difficulty in &[
        MemoryDifficulty::Beginner,
        MemoryDifficulty::Easy,
        MemoryDifficulty::Medium,
        MemoryDifficulty::Hard,
    ] {
        for seed in [1u64, 42, 9999] {
            assert_memory_level(difficulty, seed);
        }
    }
}

// ===========================================================================
// Sokoban — all 12 shipped Microban levels.
// ===========================================================================

/// State key for de-duplication during the play search: player + sorted boxes.
fn sokoban_state_key(s: &SokobanState) -> SokobanKey {
    let mut boxes: Vec<_> = s.boxes.iter().copied().collect();
    boxes.sort();
    (s.player, boxes)
}

/// Find a winning move sequence by exploring the PUBLIC `move_player` API —
/// i.e. playing the game as a human would. Returns the sequence (or None if
/// the state space exceeds the visit cap, which never happens for shipped
/// Microban levels). This is test infrastructure, not a production solver: it
/// reuses the same state space the production BFS par-solver explores, but
/// drives it through the player-facing move API to prove the win path is real.
fn solve_via_player_moves(initial: &SokobanState) -> Option<Vec<Direction>> {
    const VISIT_CAP: usize = 200_000;
    let mut visited: HashSet<SokobanKey> = HashSet::new();
    visited.insert(sokoban_state_key(initial));
    let mut frontier: VecDeque<(SokobanState, Vec<Direction>)> = VecDeque::new();
    frontier.push_back((initial.clone(), Vec::new()));

    while let Some((state, path)) = frontier.pop_front() {
        for &dir in &ALL_DIRECTIONS {
            let mut next = state.clone();
            match next.move_player(dir) {
                MoveOutcome::Won => {
                    let mut winning_path = path.clone();
                    winning_path.push(dir);
                    return Some(winning_path);
                }
                MoveOutcome::Moved | MoveOutcome::Pushed => {
                    let key = sokoban_state_key(&next);
                    if visited.insert(key) {
                        if visited.len() > VISIT_CAP {
                            return None;
                        }
                        let mut new_path = path.clone();
                        new_path.push(dir);
                        frontier.push_back((next, new_path));
                    }
                }
                MoveOutcome::Blocked => {}
            }
        }
    }
    None
}

#[test]
fn sokoban_every_shipped_level_is_solvable_not_trivial_and_winnable() {
    let lib = library();
    assert!(!lib.is_empty(), "shipped sokoban library must not be empty");
    for level in &lib {
        // (1) Solvable: the production BFS par-solver confirms a solution exists
        // (par is None iff unsolvable). This guards against dead levels shipping.
        let par = level.par();
        assert!(par.is_some(), "level {} must be solvable (par is None)", level.key);
        assert!(par.unwrap() > 0, "level {} par must be positive", level.key);

        let mut s = SokobanState::new(level.clone());

        // (2) Non-trivial: the initial layout must not already be won.
        assert!(
            !s.is_won(),
            "level {}: initial state must not be an instant-win",
            level.key
        );
        assert_eq!(
            s.phase,
            SokobanPhase::Playing,
            "level {}: must start in Playing phase",
            level.key
        );

        // (3) Win trigger: a real move sequence (through move_player) reaches Won.
        let solution = solve_via_player_moves(&s)
            .unwrap_or_else(|| panic!("level {}: no winning move sequence found via the player API", level.key));
        for dir in &solution {
            s.move_player(*dir);
        }
        assert!(
            s.is_won(),
            "level {}: must be won after replaying the move sequence",
            level.key
        );
        assert_eq!(
            s.phase,
            SokobanPhase::Won,
            "level {}: phase must be Won after the winning move",
            level.key
        );
    }
}

// ===========================================================================
// Wood Sudoku — all 18 shipped levels across 4×4, 6×6, and 9×9 grids.
// ===========================================================================

#[test]
fn sudoku_every_shipped_level_is_solvable_not_trivial_and_winnable() {
    let lib = sudoku_library();
    assert_eq!(lib.len(), 18, "shipped sudoku library must contain 18 levels");

    for level in &lib {
        // (1) Solvable + strictly unique: production MRV solver finds the unique solution.
        assert!(
            has_unique_solution(level.size, &level.clues),
            "level {} must have strictly one unique solution",
            level.key
        );
        let solution =
            solve_sudoku(level.size, &level.clues).unwrap_or_else(|| panic!("level {} must be solvable", level.key));
        assert_eq!(
            solution, level.solution,
            "level {} solver output must match shipped solution",
            level.key
        );

        let mut s = SudokuState::new(level.clone());

        // (2) Non-trivial: initial board is not already won and has zero conflicts.
        assert!(
            !s.is_won(),
            "level {}: initial state must not be an instant-win",
            level.key
        );
        assert_eq!(
            s.phase,
            SudokuPhase::Playing,
            "level {}: must start in Playing phase",
            level.key
        );
        assert!(
            s.conflicts().is_empty(),
            "level {}: initial clues must have zero conflicts",
            level.key
        );

        // (3) Win trigger: entering every missing digit through the real player
        // `select_cell` + `input_digit` path fills the grid cleanly and enters Won.
        let dim = s.dim();
        for r in 0..dim {
            for c in 0..dim {
                if !s.is_fixed(r, c) {
                    s.select_cell(Some((r, c)));
                    assert!(
                        s.input_digit(solution[r * dim + c]),
                        "level {}: entering solution digit at ({r},{c}) must succeed",
                        level.key
                    );
                }
            }
        }
        assert!(
            s.is_won(),
            "level {}: must be won after filling all cells through player input",
            level.key
        );
        assert_eq!(
            s.phase,
            SudokuPhase::Won,
            "level {}: phase must be Won after the final placement",
            level.key
        );
        assert!(
            s.conflicts().is_empty(),
            "level {}: solved grid must have zero conflicts",
            level.key
        );
    }
}
