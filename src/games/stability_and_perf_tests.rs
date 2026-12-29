// Automated Stability (Deterministic Monkey) & Cross-Game Performance Suite.
//
// - PR fast gate (`cargo test`): runs `2_000` randomized state-machine ops per
//   game by default (`LWP_MONKEY_STEPS` env var scales this to `50_000+` for
//   weekly/pre-release soak runs in `.github/workflows/nightly-qa.yml`).
// - Release performance gate (`cargo test --release -- perf_suite_all_four_games_release --nocapture`):
//   measures all 4 shipped game engines under real release optimization, enforces
//   hard latency ceilings, and emits machine-parseable `PERF_METRIC <key>=<ms>`
//   lines consumed by `scripts/perf-guard.sh` against `benchmarks/perf-baseline.json`.
// - Strictly zero `crate::ui` imports and zero filesystem/user-config mutations.

use std::collections::HashSet;
use std::sync::atomic::AtomicBool;
use std::time::Instant;

use crate::core::difficulty::DifficultyScorer;
use crate::core::HintResult;

use super::memory::{CardState, MemoryDifficulty, MemoryPhase, MemoryPlayMode, MemoryState};
use super::sokoban::level::{library as soko_library, parse_xsb, Difficulty as SokoDifficulty, ALL_DIRECTIONS};
use super::sokoban::{SokobanHintProvider, SokobanState};
use super::sudoku::{
    analyze_puzzle, has_unique_solution, library as sudoku_library, solve as solve_sudoku, SudokuPhase, SudokuSize,
    SudokuState,
};
use super::tiling::block::{Block, BlockType};
use super::tiling::board::Board;
use super::tiling::difficulty::{TilingDifficultyScorer, TilingLevel};
use super::tiling::solver::SolveOutcome;
use super::tiling::{all_stages, LadderLevel, Solver, TilingHintProvider, TilingState, UndoAction};

/// Tiny deterministic xorshift64* PRNG (stdlib-only, seed printed on panic).
struct MonkeyRng(u64);

impl MonkeyRng {
    fn new(seed: u64) -> Self {
        Self(seed | 1)
    }

    fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    fn gen_range(&mut self, bound: usize) -> usize {
        if bound <= 1 {
            return 0;
        }
        (self.next_u64() as usize) % bound
    }
}

fn monkey_steps() -> usize {
    std::env::var("LWP_MONKEY_STEPS")
        .ok()
        .and_then(|s| s.parse::<usize>().ok())
        .filter(|&n| n > 0)
        .unwrap_or(2_000)
}

fn monkey_seed(default_seed: u64) -> u64 {
    std::env::var("LWP_MONKEY_SEED")
        .ok()
        .and_then(|s| s.parse::<u64>().ok())
        .unwrap_or(default_seed)
}

fn assert_tiling_invariants(state: &TilingState, seed: u64, step: usize) {
    let playable = state.board.playable_cell_count();
    let placed_area: usize = state.board.placed_blocks.iter().map(|pb| pb.block.cells.len()).sum();
    let tray_area: usize = state.tray_blocks.iter().map(|(_, b)| b.cells.len()).sum();
    assert_eq!(
        placed_area + tray_area,
        playable,
        "seed={seed} step={step}: tiling area conservation violated (placed={placed_area}, tray={tray_area}, playable={playable})"
    );

    // Zero duplicate block IDs across board and tray.
    let mut ids = HashSet::new();
    for pb in &state.board.placed_blocks {
        assert!(
            ids.insert(pb.block_id),
            "seed={seed} step={step}: duplicate placed block_id {}",
            pb.block_id
        );
        for &(dr, dc) in &pb.block.cells {
            let r = (pb.origin.row as i8 + dr) as usize;
            let c = (pb.origin.col as i8 + dc) as usize;
            assert!(
                r < state.board.rows && c < state.board.active_cols,
                "seed={seed} step={step}: placed cell ({r},{c}) out of bounds"
            );
            assert!(
                !state.board.is_blocked(r, c),
                "seed={seed} step={step}: placed block {} overlaps obstacle ({r},{c})",
                pb.block_id
            );
            assert_eq!(
                state.board.grid[r][c],
                Some(pb.block_id),
                "seed={seed} step={step}: grid mismatch at ({r},{c})"
            );
        }
    }
    for &(id, _) in &state.tray_blocks {
        assert!(
            ids.insert(id),
            "seed={seed} step={step}: block_id {id} exists on both board and tray"
        );
    }

    // Total occupied grid cells must equal placed_area.
    let mut occupied = 0usize;
    for r in 0..state.board.rows {
        for c in 0..state.board.active_cols {
            if state.board.grid[r][c].is_some() {
                assert!(
                    !state.board.is_blocked(r, c),
                    "seed={seed} step={step}: blocked cell ({r},{c}) holds block"
                );
                occupied += 1;
            }
        }
    }
    assert_eq!(
        occupied, placed_area,
        "seed={seed} step={step}: grid cell count {occupied} != placed_area {placed_area}"
    );
}

#[test]
fn monkey_tiling_state_machine_preserves_invariants() {
    let seed = monkey_seed(0x7111_0001);
    let steps = monkey_steps();
    let mut rng = MonkeyRng::new(seed);
    let mut state = TilingState::new();
    state.start_stage(0);

    for step in 0..steps {
        match rng.gen_range(10) {
            // Rotate / flip selected piece in-hand.
            0 => {
                let _ = state.rotate_selected_block();
            }
            1 => {
                let _ = state.flip_selected_block();
            }
            // Magnetic-snap place a random tray block at a random board target.
            2..=4 => {
                if !state.tray_blocks.is_empty() {
                    let tray_idx = rng.gen_range(state.tray_blocks.len());
                    let (id, blk) = state.tray_blocks[tray_idx].clone();
                    let tr = rng.gen_range(state.board.rows);
                    let tc = rng.gen_range(state.board.active_cols);
                    let snap = state.board.resolve_magnetic_snap(&blk, tr, tc, true);
                    // Clamped silhouette origin must never point out of board bounds.
                    assert!(
                        snap.origin.row < state.board.rows && snap.origin.col < state.board.active_cols,
                        "seed={seed} step={step}: magnetic snap origin {:?} out of bounds",
                        snap.origin
                    );
                    if snap.valid && state.board.try_place(id, &blk, snap.origin) {
                        state.tray_blocks.remove(tray_idx);
                        state.undo_stack.push(UndoAction::Place {
                            block_id: id,
                            block: blk,
                            origin: snap.origin,
                            tray_index: tray_idx,
                        });
                        state.redo_stack.clear();
                    }
                }
            }
            // Remove a random placed block back to tray.
            5 => {
                if !state.board.placed_blocks.is_empty() {
                    let idx = rng.gen_range(state.board.placed_blocks.len());
                    let bid = state.board.placed_blocks[idx].block_id;
                    if let Some(placed) = state.board.remove_block(bid) {
                        state.undo_stack.push(UndoAction::Remove {
                            block_id: placed.block_id,
                            block: placed.block.clone(),
                            origin: placed.origin,
                        });
                        state.redo_stack.clear();
                        state.tray_blocks.push((placed.block_id, placed.block));
                    }
                }
            }
            // Undo / Redo / Reset (including Undo right after Reset!).
            6 => state.undo(),
            7 => state.redo(),
            8 => state.reset(),
            // Switch across obstacle stages & L1 hint queries.
            _ => {
                if rng.gen_range(3) == 0 {
                    let stage_idx = rng.gen_range(all_stages().len());
                    state.start_stage(stage_idx);
                } else {
                    let _ = TilingHintProvider::l1_nudge(&state.board, &state.tray_blocks);
                }
            }
        }
        assert_tiling_invariants(&state, seed, step);
    }
}

#[test]
fn monkey_memory_state_machine_preserves_invariants() {
    let seed = monkey_seed(0x4E40_0002);
    let steps = monkey_steps();
    let mut rng = MonkeyRng::new(seed);
    let diffs = [
        MemoryDifficulty::Beginner,
        MemoryDifficulty::Easy,
        MemoryDifficulty::Medium,
        MemoryDifficulty::Hard,
    ];
    let mut state = MemoryState::new();
    state.start_game_seeded_with_mode(MemoryDifficulty::Beginner, MemoryPlayMode::CoPlay, seed);

    for step in 0..steps {
        match rng.gen_range(12) {
            0..=5 => {
                if !state.cards.is_empty() {
                    let idx = rng.gen_range(state.cards.len());
                    let _ = state.flip_card(idx);
                }
            }
            6 => {
                let dt = 0.05 + (rng.gen_range(10) as f64) * 0.15;
                state.tick(dt);
            }
            7 => {
                let _ = state.skip_preview();
            }
            8 => {
                let _ = state.hint_l1();
            }
            9 => {
                state.restart_current();
            }
            10 => {
                let _ = state.undo_reset();
            }
            _ => {
                let d = diffs[rng.gen_range(diffs.len())];
                let mode = if rng.gen_range(2) == 0 {
                    MemoryPlayMode::Solo
                } else {
                    MemoryPlayMode::CoPlay
                };
                state.start_game_seeded_with_mode(d, mode, rng.next_u64());
            }
        }

        // Invariants: matched cards == 2 * matched_pairs, Co-Play score sum == matched_pairs,
        // and flipped_this_turn never exceeds 2.
        let pairs = state.difficulty.pairs();
        assert_eq!(
            state.cards.len(),
            pairs * 2,
            "seed={seed} step={step}: deck length mismatch"
        );
        let matched_cards = state.cards.iter().filter(|c| c.state == CardState::Matched).count();
        assert_eq!(
            matched_cards,
            state.matched_pairs * 2,
            "seed={seed} step={step}: matched_cards {matched_cards} != 2 * matched_pairs {}",
            state.matched_pairs
        );
        assert!(
            state.flipped_this_turn.len() <= 2,
            "seed={seed} step={step}: flipped_this_turn len {} > 2",
            state.flipped_this_turn.len()
        );
        if state.is_coplay() {
            assert_eq!(
                state.player_scores[0] + state.player_scores[1],
                state.matched_pairs,
                "seed={seed} step={step}: coplay score sum diverged from matched_pairs"
            );
        }
        if state.phase == MemoryPhase::Won {
            assert_eq!(state.matched_pairs, pairs);
        }
    }
}

#[test]
fn monkey_sokoban_state_machine_preserves_invariants() {
    let seed = monkey_seed(0x5040_0003);
    let steps = monkey_steps();
    let mut rng = MonkeyRng::new(seed);
    let levels = soko_library();
    let mut state = SokobanState::new(levels[0].clone());

    for step in 0..steps {
        match rng.gen_range(12) {
            0..=5 => {
                let dir = ALL_DIRECTIONS[rng.gen_range(ALL_DIRECTIONS.len())];
                let _ = state.move_player(dir);
            }
            6 => {
                let tr = rng.gen_range(state.level.height);
                let tc = rng.gen_range(state.level.width);
                if let Some((dir, n)) = state.straight_line_walk_steps((tr, tc)) {
                    for _ in 0..n {
                        let _ = state.move_player(dir);
                    }
                }
            }
            7 => {
                let _ = state.undo();
            }
            8 => {
                let _ = state.redo();
            }
            9 => state.reset(),
            10 => {
                state.tick_slide(0.04);
                let _ = state.deadlocked_boxes();
            }
            _ => {
                let lvl = &levels[rng.gen_range(levels.len())];
                state.load_level(lvl.clone());
            }
        }

        // Invariants: box count preserved, player & boxes never on walls, player never overlaps box.
        assert_eq!(
            state.boxes.len(),
            state.level.boxes.len(),
            "seed={seed} step={step}: box count mutated on {}",
            state.level.key
        );
        assert!(
            !state.level.is_wall(state.player.0, state.player.1),
            "seed={seed} step={step}: player {:?} inside wall",
            state.player
        );
        assert!(
            !state.boxes.contains(&state.player),
            "seed={seed} step={step}: player {:?} overlaps a box",
            state.player
        );
        for &(br, bc) in &state.boxes {
            assert!(
                !state.level.is_wall(br, bc),
                "seed={seed} step={step}: box ({br},{bc}) pushed into wall"
            );
        }
    }
}

#[test]
fn monkey_sudoku_state_machine_preserves_invariants() {
    let seed = monkey_seed(0x50D0_0004);
    let steps = monkey_steps();
    let mut rng = MonkeyRng::new(seed);
    let levels = sudoku_library();
    let mut state = SudokuState::new(levels[0].clone());

    for step in 0..steps {
        let dim = state.dim();
        match rng.gen_range(12) {
            0..=1 => {
                let r = rng.gen_range(dim);
                let c = rng.gen_range(dim);
                state.select_cell(Some((r, c)));
            }
            2..=4 => {
                let d = (rng.gen_range(dim) + 1) as u8;
                let _ = state.input_digit(d);
            }
            5 => state.toggle_note_mode(),
            6 => {
                let _ = state.clear_cell();
            }
            7 => {
                let _ = state.undo();
            }
            8 => {
                let _ = state.redo();
            }
            9 => state.reset(),
            10 => {
                let dr = (rng.gen_range(3) as i32) - 1;
                let dc = (rng.gen_range(3) as i32) - 1;
                state.move_selection(dr, dc);
            }
            _ => {
                let lvl = &levels[rng.gen_range(levels.len())];
                state.load_level(lvl.clone());
            }
        }

        // Invariants: clues immutable, values within 0..=dim, remaining counts bounded.
        let dim = state.dim();
        for idx in 0..state.values.len() {
            if state.fixed[idx] {
                assert_eq!(
                    state.values[idx], state.level.clues[idx],
                    "seed={seed} step={step}: immutable clue mutated at idx {idx}"
                );
            }
            assert!(
                (state.values[idx] as usize) <= dim,
                "seed={seed} step={step}: digit {} exceeds dim {dim}",
                state.values[idx]
            );
        }
        for d in 1..=(dim as u8) {
            assert!(
                state.digit_remaining_count(d) <= dim,
                "seed={seed} step={step}: remaining count for {d} exceeds dim {dim}"
            );
        }
        if state.phase == SudokuPhase::Won {
            assert!(state.is_won());
        }
    }
}

/// Run `runs` iterations and return the median wall-clock duration in milliseconds,
/// damping shared CI runner scheduling noise while preserving real regressions.
fn median_ms(runs: usize, mut f: impl FnMut()) -> f64 {
    let n = runs.max(1);
    let mut samples = Vec::with_capacity(n);
    for _ in 0..n {
        let t = Instant::now();
        f();
        samples.push(t.elapsed().as_secs_f64() * 1000.0);
    }
    samples.sort_by(|a, b| a.total_cmp(b));
    samples[n / 2]
}

/// Cross-game Release performance suite enforcing hard latency budgets across all
/// 4 engines and printing machine-parseable `PERF_METRIC` lines (both median
/// timings and 100% deterministic workload counters) for `scripts/perf-guard.sh`.
#[test]
fn perf_suite_all_four_games_release() {
    // 1. Tiling difficulty scoring (FullBoard 6×11) — median of 3 runs, budget < 100ms in release.
    let scorer = TilingDifficultyScorer::new();
    let full = TilingLevel::from_ladder(LadderLevel::Level5);
    let tiling_score_ms = median_ms(3, || {
        let score = scorer.score(&full);
        assert!(score.scalar.is_finite());
    });

    // 2. Tiling solver across all 24 handcrafted stages — median of 3 runs, budget < 500ms in release.
    let cancel = AtomicBool::new(false);
    let mut tiling_24_pieces_total = 0usize;
    let tiling_24_stages_ms = median_ms(3, || {
        let mut placed_total = 0usize;
        for stage in all_stages() {
            let board = stage.build_board();
            let blocks: Vec<_> = stage.build_blocks().into_iter().enumerate().collect();
            match Solver::solve_cancellable(&board, &blocks, &cancel) {
                SolveOutcome::Found(placements) => {
                    assert_eq!(placements.len(), blocks.len(), "stage {} placement count", stage.key);
                    placed_total += placements.len();
                }
                other => panic!("stage {} must be solvable, got {other:?}", stage.key),
            }
        }
        tiling_24_pieces_total = placed_total;
    });

    // 3. Sokoban bounded BFS across all 54 shipped levels — median of 3 runs, budget < 1500ms in release.
    let provider = SokobanHintProvider::new();
    let soko_levels = soko_library();
    let mut sokoban_54_optimal_steps_total = 0usize;
    let sokoban_54_bfs_ms = median_ms(3, || {
        let mut steps_total = 0usize;
        for lvl in &soko_levels {
            let s = SokobanState::new(lvl.clone());
            match provider.l4_solve(&s) {
                HintResult::Ok(path) if !path.is_empty() => steps_total += path.len(),
                other => panic!(
                    "sokoban level {} must solve within BFS budget, got {other:?}",
                    s.level.key
                ),
            }
        }
        sokoban_54_optimal_steps_total = steps_total;
    });

    // 4. Wood Sudoku unique-solution check + solve across all 18 levels (4×4/6×6/9×9) — median of 3 runs.
    let sudoku_levels = sudoku_library();
    let mut sudoku_18_nodes_explored = 0u64;
    let sudoku_18_solve_ms = median_ms(3, || {
        let mut nodes_total = 0u64;
        for lvl in &sudoku_levels {
            let metrics = analyze_puzzle(lvl.size, &lvl.clues, 2);
            assert_eq!(
                metrics.solutions_found, 1,
                "sudoku level {} must have strictly 1 unique solution",
                lvl.key
            );
            nodes_total += metrics.nodes_explored;
            assert!(
                solve_sudoku(lvl.size, &lvl.clues).is_some(),
                "sudoku level {} must solve",
                lvl.key
            );
        }
        sudoku_18_nodes_explored = nodes_total;
    });

    // 5. Memory Match 1,000 Hard 5×6 shuffles + deck checks — median of 3 runs, budget < 100ms in release.
    let memory_1000_deals_ms = median_ms(3, || {
        let mut mem = MemoryState::new();
        for seed in 1u64..=1_000 {
            mem.start_game_seeded(MemoryDifficulty::Hard, seed);
            assert_eq!(mem.cards.len(), 30);
        }
    });

    println!("PERF_METRIC tiling_difficulty_score_ms={tiling_score_ms:.2}");
    println!("PERF_METRIC tiling_24_stages_solve_ms={tiling_24_stages_ms:.2}");
    println!("PERF_METRIC sokoban_54_levels_bfs_ms={sokoban_54_bfs_ms:.2}");
    println!("PERF_METRIC sudoku_18_levels_solve_ms={sudoku_18_solve_ms:.2}");
    println!("PERF_METRIC memory_hard_1000_deals_ms={memory_1000_deals_ms:.2}");
    println!("PERF_METRIC sudoku_18_nodes_explored={sudoku_18_nodes_explored}");
    println!("PERF_METRIC sokoban_54_optimal_steps_total={sokoban_54_optimal_steps_total}");
    println!("PERF_METRIC tiling_24_stages_pieces_total={tiling_24_pieces_total}");

    // Strict hard latency ceilings enforced under `--release` builds (debug builds run
    // unoptimized ~10-20x slower and still verify functional correctness without flakiness).
    #[cfg(not(debug_assertions))]
    {
        assert!(
            tiling_score_ms < 100.0,
            "tiling_difficulty_score_ms {tiling_score_ms:.2}ms exceeded 100ms hard budget"
        );
        assert!(
            tiling_24_stages_ms < 500.0,
            "tiling_24_stages_solve_ms {tiling_24_stages_ms:.2}ms exceeded 500ms hard budget"
        );
        assert!(
            sokoban_54_bfs_ms < 1500.0,
            "sokoban_54_levels_bfs_ms {sokoban_54_bfs_ms:.2}ms exceeded 1500ms hard budget"
        );
        assert!(
            sudoku_18_solve_ms < 250.0,
            "sudoku_18_levels_solve_ms {sudoku_18_solve_ms:.2}ms exceeded 250ms hard budget"
        );
        assert!(
            memory_1000_deals_ms < 100.0,
            "memory_hard_1000_deals_ms {memory_1000_deals_ms:.2}ms exceeded 100ms hard budget"
        );
    }
}

fn parse_block_type_code(code: &str) -> BlockType {
    match code {
        "A" => BlockType::A,
        "B" => BlockType::B,
        "C" => BlockType::C,
        "D" => BlockType::D,
        "E" => BlockType::E,
        "F" => BlockType::F,
        "G" => BlockType::G,
        "H" => BlockType::H,
        "I" => BlockType::I,
        "J" => BlockType::J,
        "Filler" => BlockType::Filler,
        other => panic!("unknown parity block code: {other}"),
    }
}

fn parse_coord_list_usize(raw: &str) -> Vec<(usize, usize)> {
    if raw == "NONE" || raw.is_empty() {
        return Vec::new();
    }
    let mut out: Vec<(usize, usize)> = raw
        .split(';')
        .map(|pair| {
            let (r, c) = pair.split_once(',').expect("coord pair r,c");
            (r.parse().expect("row usize"), c.parse().expect("col usize"))
        })
        .collect();
    out.sort_unstable();
    out
}

fn parse_coord_list_i8(raw: &str) -> Vec<(i8, i8)> {
    let mut out: Vec<(i8, i8)> = raw
        .split(';')
        .map(|pair| {
            let (r, c) = pair.split_once(',').expect("coord pair r,c");
            (r.parse().expect("row i8"), c.parse().expect("col i8"))
        })
        .collect();
    out.sort_unstable();
    out
}

/// Cross-platform differential parity contract: verifies Desktop (`src/games/`)
/// matches every golden record in `benchmarks/parity-cases.tsv`, which is also
/// asserted identically by `web/wasm/src/lib.rs` (zero drift across engines).
#[test]
fn cross_platform_differential_parity_cases_match_golden_contract() {
    const FIXTURES: &str = include_str!("../../benchmarks/parity-cases.tsv");
    let cancel = AtomicBool::new(false);
    let mut counts = (0usize, 0usize, 0usize, 0usize);

    for raw_line in FIXTURES.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let cols: Vec<&str> = line.split('|').collect();
        match cols[0] {
            "SUDOKU" => {
                counts.0 += 1;
                let dim: usize = cols[1].parse().expect("sudoku dim");
                let size = match dim {
                    4 => SudokuSize::Mini4x4,
                    6 => SudokuSize::Mid6x6,
                    9 => SudokuSize::Classic9x9,
                    other => panic!("unsupported sudoku dim {other}"),
                };
                let clues: Vec<u8> = cols[2].bytes().map(|b| b - b'0').collect();
                let expected: Vec<u8> = cols[3].bytes().map(|b| b - b'0').collect();
                assert!(
                    has_unique_solution(size, &clues),
                    "desktop sudoku parity: puzzle must have unique solution"
                );
                assert_eq!(
                    solve_sudoku(size, &clues).as_deref(),
                    Some(expected.as_slice()),
                    "desktop sudoku parity: solved grid diverged"
                );
            }
            "SOKO_DEADLOCK" => {
                counts.1 += 1;
                let name = cols[1];
                let xsb = cols[2].replace("\\n", "\n");
                let expected = parse_coord_list_usize(cols[3]);
                let level = parse_xsb(name, name, SokoDifficulty::Intro, &xsb).expect("parity sokoban XSB must parse");
                let state = SokobanState::new(level);
                assert_eq!(
                    state.deadlocked_boxes(),
                    expected,
                    "desktop sokoban deadlock parity diverged on '{name}'"
                );
            }
            "TILING_TRANSFORM" => {
                counts.2 += 1;
                let bt = parse_block_type_code(cols[1]);
                let rot: u8 = cols[2].parse().expect("rotation u8");
                let flipped: bool = cols[3].parse().expect("flipped bool");
                let expected = parse_coord_list_i8(cols[4]);
                let mut blk = Block::new(bt);
                blk.rotation = rot;
                blk.flipped = flipped;
                blk.apply_transform();
                let mut actual = blk.cells;
                actual.sort_unstable();
                assert_eq!(
                    actual, expected,
                    "desktop tiling transform parity diverged on {bt:?} rot={rot} flip={flipped}"
                );
            }
            "TILING_STAGE" => {
                counts.3 += 1;
                let key = cols[1];
                let rows: usize = cols[2].parse().expect("rows");
                let active_cols: usize = cols[3].parse().expect("cols");
                let blocked = parse_coord_list_usize(cols[4]);
                let blocks: Vec<(usize, Block)> = cols[5]
                    .split(',')
                    .enumerate()
                    .map(|(i, code)| (i, Block::new(parse_block_type_code(code))))
                    .collect();
                assert_eq!(rows, 6, "desktop board expects 6 rows for parity stage {key}");
                let board = Board::with_obstacles(active_cols, &blocked);
                match Solver::solve_cancellable(&board, &blocks, &cancel) {
                    SolveOutcome::Found(placements) => {
                        assert_eq!(placements.len(), blocks.len(), "stage {key} placement count");
                    }
                    other => panic!("desktop tiling parity stage {key} must solve, got {other:?}"),
                }
            }
            other => panic!("unknown parity fixture record kind: {other}"),
        }
    }

    assert!(counts.0 >= 6, "expected >= 6 SUDOKU parity fixtures");
    assert!(counts.1 >= 5, "expected >= 5 SOKO_DEADLOCK parity fixtures");
    assert!(counts.2 >= 8, "expected >= 8 TILING_TRANSFORM parity fixtures");
    assert!(counts.3 >= 3, "expected >= 3 TILING_STAGE parity fixtures");
}
