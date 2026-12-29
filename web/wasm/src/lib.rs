//! Zero-dependency pure-Rust WebAssembly engine for Logic Wood Puzzle.
//!
//! Exports compact C-ABI entry points (`wasm32-unknown-unknown`) powering all
//! four wooden workshop games in the browser demo:
//! - **Wood Sudoku**: bitmask MRV solver, unique-solution verifier, live conflict
//!   detector, and MRV-guided progressive hints across 4x4, 6x6, and 9x9 grids.
//! - **Sokoban**: XSB parser, cycle-safe greatest-fixpoint freeze-deadlock
//!   detector, and bounded BFS shortest-path solver with exact optimal move and
//!   par computation.
//! - **Tiling Puzzle**: `u128` bitmask backtracking solver with obstacle-peg
//!   masks and identical-block symmetry pruning.
//! - **Memory Match**: deterministic upper-32-bit LCG Fisher-Yates deck shuffler
//!   for Solo and 2-Player Co-Play modes.

use std::alloc::{alloc, dealloc, Layout};
use std::cell::RefCell;
use std::collections::{HashSet, VecDeque};
use std::fmt::Write as _;

// ============================================================================
// Shared WASM Linear-Memory ABI Helpers
// ============================================================================

thread_local! {
    static RESULT_BUF: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
}

fn set_result(json: String) -> usize {
    let bytes = json.into_bytes();
    let len = bytes.len();
    RESULT_BUF.with(|buf| {
        *buf.borrow_mut() = bytes;
    });
    len
}

/// Allocate `len` bytes in WASM linear memory (1-byte aligned).
/// Returns null on `len == 0`.
#[no_mangle]
pub extern "C" fn wasm_alloc(len: usize) -> *mut u8 {
    if len == 0 {
        return std::ptr::null_mut();
    }
    let Ok(layout) = Layout::from_size_align(len, 1) else {
        return std::ptr::null_mut();
    };
    // SAFETY: `layout` has non-zero size and valid power-of-two alignment (1).
    unsafe { alloc(layout) }
}

/// Free `len` bytes previously allocated by [`wasm_alloc`].
///
/// # Safety
/// `ptr` must have been returned by `wasm_alloc(len)` and not already freed.
#[no_mangle]
pub unsafe extern "C" fn wasm_free(ptr: *mut u8, len: usize) {
    if ptr.is_null() || len == 0 {
        return;
    }
    if let Ok(layout) = Layout::from_size_align(len, 1) {
        // SAFETY: Caller guarantees `ptr` came from `wasm_alloc(len)`.
        unsafe { dealloc(ptr, layout) };
    }
}

/// Pointer to the UTF-8 JSON bytes produced by the most recent WASM call.
#[no_mangle]
pub extern "C" fn wasm_result_ptr() -> *const u8 {
    RESULT_BUF.with(|buf| buf.borrow().as_ptr())
}

/// Byte length of the UTF-8 JSON payload produced by the most recent WASM call.
#[no_mangle]
pub extern "C" fn wasm_result_len() -> usize {
    RESULT_BUF.with(|buf| buf.borrow().len())
}

/// Read an input byte slice passed from JS via `wasm_alloc`.
///
/// # Safety
/// `ptr` must be valid for `len` bytes when `len > 0`.
unsafe fn read_input_bytes<'a>(ptr: *const u8, len: usize) -> &'a [u8] {
    if ptr.is_null() || len == 0 {
        return &[];
    }
    // SAFETY: Caller upholds WASM linear memory validity for `len` bytes.
    unsafe { std::slice::from_raw_parts(ptr, len) }
}

fn push_json_str(out: &mut String, s: &str) {
    out.push('"');
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

/// Engine identity and capabilities summary JSON.
#[no_mangle]
pub extern "C" fn wasm_engine_info_json() -> usize {
    set_result(
        concat!(
            "{\"engine\":\"logic_wood_wasm\",\"version\":\"",
            env!("CARGO_PKG_VERSION"),
            "\",\"games\":[\"tiling\",\"memory\",\"sokoban\",\"sudoku\"]}"
        )
        .to_string(),
    )
}

// ============================================================================
// 1. Wood Sudoku Engine (Bitmask MRV Solver, Conflict Detector, Free Hints)
// ============================================================================

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SudokuSize {
    Mini4x4,
    Mid6x6,
    Classic9x9,
}

impl SudokuSize {
    pub fn from_index(idx: u32) -> Option<Self> {
        match idx {
            0 => Some(Self::Mini4x4),
            1 => Some(Self::Mid6x6),
            2 => Some(Self::Classic9x9),
            _ => None,
        }
    }

    pub fn from_dim(dim: usize) -> Option<Self> {
        match dim {
            4 => Some(Self::Mini4x4),
            6 => Some(Self::Mid6x6),
            9 => Some(Self::Classic9x9),
            _ => None,
        }
    }

    pub const fn index(self) -> u32 {
        match self {
            Self::Mini4x4 => 0,
            Self::Mid6x6 => 1,
            Self::Classic9x9 => 2,
        }
    }

    pub const fn dim(self) -> usize {
        match self {
            Self::Mini4x4 => 4,
            Self::Mid6x6 => 6,
            Self::Classic9x9 => 9,
        }
    }

    pub const fn box_rows(self) -> usize {
        match self {
            Self::Mini4x4 => 2,
            Self::Mid6x6 => 2,
            Self::Classic9x9 => 3,
        }
    }

    pub const fn box_cols(self) -> usize {
        match self {
            Self::Mini4x4 => 2,
            Self::Mid6x6 => 3,
            Self::Classic9x9 => 3,
        }
    }

    pub const fn cell_count(self) -> usize {
        let d = self.dim();
        d * d
    }

    pub const fn full_mask(self) -> u16 {
        ((1u16 << self.dim()) - 1) << 1
    }

    #[inline]
    pub const fn box_index(self, r: usize, c: usize) -> usize {
        let boxes_per_row = self.dim() / self.box_cols();
        (r / self.box_rows()) * boxes_per_row + (c / self.box_cols())
    }
}

pub struct SudokuSpec {
    pub key: &'static str,
    pub name_zh: &'static str,
    pub name_en: &'static str,
    pub size: SudokuSize,
    pub clues: &'static str,
    pub solution: &'static str,
}

pub const SUDOKU_LEVELS: [SudokuSpec; 6] = [
    SudokuSpec {
        key: "sudoku_4x4_1",
        name_zh: "启蒙 · 四方初刻",
        name_en: "Starter 1 · First Four",
        size: SudokuSize::Mini4x4,
        clues: "0400010343201234",
        solution: "3412214343211234",
    },
    SudokuSpec {
        key: "sudoku_4x4_2",
        name_zh: "启蒙 · 桦木对角",
        name_en: "Starter 2 · Birch Diagonal",
        size: SudokuSize::Mini4x4,
        clues: "0400130232104003",
        solution: "2431134232144123",
    },
    SudokuSpec {
        key: "sudoku_6x6_1",
        name_zh: "进阶 · 六格初章",
        name_en: "Artisan 1 · Six-Tile Dawn",
        size: SudokuSize::Mid6x6,
        clues: "010036020001564120000500156300342605",
        solution: "415236623451564123231564156342342615",
    },
    SudokuSpec {
        key: "sudoku_6x6_2",
        name_zh: "进阶 · 双排木纹",
        name_en: "Artisan 2 · Twin Planks",
        size: SudokuSize::Mid6x6,
        clues: "100000426150601230030040304060562010",
        solution: "153426426153641235235641314562562314",
    },
    SudokuSpec {
        key: "sudoku_9x9_1",
        name_zh: "经典 · 九宫开篇",
        name_en: "Classic 1 · Ninefold Prelude",
        size: SudokuSize::Classic9x9,
        clues: "070480916104069520306010007428000730000097805709348000063074091010000070000100358",
        solution: "275483916184769523396512487428651739631297845759348162563874291812935674947126358",
    },
    SudokuSpec {
        key: "sudoku_9x9_2",
        name_zh: "经典 · 晨光工坊",
        name_en: "Classic 2 · Sunlit Bench",
        size: SudokuSize::Classic9x9,
        clues: "000900604407020900008000070000203005009000201236518700670300100904651327312079000",
        solution: "523987614467125983198436572741293865859764231236518749675342198984651327312879456",
    },
];

pub fn parse_sudoku_digits(s: &str) -> Vec<u8> {
    s.bytes().map(|b| b.saturating_sub(b'0')).collect()
}

struct SudokuSolverState {
    size: SudokuSize,
    dim: usize,
    full_mask: u16,
    grid: [u8; 81],
    row_mask: [u16; 9],
    col_mask: [u16; 9],
    box_mask: [u16; 9],
    empties: [u8; 81],
    empty_len: usize,
}

impl SudokuSolverState {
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
        })
    }

    #[inline]
    fn candidates(&self, idx: usize) -> u16 {
        let r = idx / self.dim;
        let c = idx % self.dim;
        let b = self.size.box_index(r, c);
        self.full_mask & !(self.row_mask[r] | self.col_mask[c] | self.box_mask[b])
    }

    fn dfs(&mut self, depth: usize, cap: usize, found: &mut usize, first_solution: &mut Option<Vec<u8>>) {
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

        let mut best_pos = depth;
        let mut best_mask = 0u16;
        let mut best_count = u32::MAX;

        for i in depth..self.empty_len {
            let idx = self.empties[i] as usize;
            let mask = self.candidates(idx);
            let cnt = mask.count_ones();
            if cnt == 0 {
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

        self.empties.swap(depth, best_pos);
        let idx = self.empties[depth] as usize;
        let r = idx / self.dim;
        let c = idx % self.dim;
        let b = self.size.box_index(r, c);

        let mut rem = best_mask;
        while rem != 0 {
            let digit = rem.trailing_zeros() as u8;
            let lsb = 1u16 << digit;
            rem &= rem - 1;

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
}

/// Solve a Sudoku board using bitmask MRV backtracking.
pub fn sudoku_solve(size: SudokuSize, cells: &[u8]) -> Option<Vec<u8>> {
    let mut state = SudokuSolverState::from_slice(size, cells)?;
    let mut found = 0usize;
    let mut first = None;
    state.dfs(0, 1, &mut found, &mut first);
    first
}

/// Count valid solutions up to `cap` (`cap = 2` proves unique solvability).
pub fn sudoku_count_solutions_capped(size: SudokuSize, cells: &[u8], cap: usize) -> usize {
    if cap == 0 {
        return 0;
    }
    let Some(mut state) = SudokuSolverState::from_slice(size, cells) else {
        return 0;
    };
    let mut found = 0usize;
    let mut first = None;
    state.dfs(0, cap, &mut found, &mut first);
    found
}

/// Return sorted 0-based indices of all conflicting cells (row, column, or sub-box duplicates).
pub fn sudoku_conflicts(size: SudokuSize, cells: &[u8]) -> Vec<usize> {
    let dim = size.dim();
    let n = dim * dim;
    if cells.len() != n {
        return Vec::new();
    }
    let mut flagged = [false; 81];

    // Row duplicates
    for r in 0..dim {
        let mut seen = [None::<usize>; 10];
        for c in 0..dim {
            let idx = r * dim + c;
            let v = cells[idx] as usize;
            if v == 0 || v > dim {
                continue;
            }
            if let Some(prev) = seen[v] {
                flagged[prev] = true;
                flagged[idx] = true;
            } else {
                seen[v] = Some(idx);
            }
        }
    }

    // Column duplicates
    for c in 0..dim {
        let mut seen = [None::<usize>; 10];
        for r in 0..dim {
            let idx = r * dim + c;
            let v = cells[idx] as usize;
            if v == 0 || v > dim {
                continue;
            }
            if let Some(prev) = seen[v] {
                flagged[prev] = true;
                flagged[idx] = true;
            } else {
                seen[v] = Some(idx);
            }
        }
    }

    // Sub-box duplicates
    let br = size.box_rows();
    let bc = size.box_cols();
    for box_r in (0..dim).step_by(br) {
        for box_c in (0..dim).step_by(bc) {
            let mut seen = [None::<usize>; 10];
            for dr in 0..br {
                for dc in 0..bc {
                    let idx = (box_r + dr) * dim + (box_c + dc);
                    let v = cells[idx] as usize;
                    if v == 0 || v > dim {
                        continue;
                    }
                    if let Some(prev) = seen[v] {
                        flagged[prev] = true;
                        flagged[idx] = true;
                    } else {
                        seen[v] = Some(idx);
                    }
                }
            }
        }
    }

    (0..n).filter(|&i| flagged[i]).collect()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SudokuHint {
    Complete,
    DeadEnd,
    Hint {
        row: usize,
        col: usize,
        digit: u8,
        candidates: u32,
    },
}

/// Compute a live MRV-guided hint from the player's current Sudoku grid.
pub fn sudoku_hint(size: SudokuSize, cells: &[u8]) -> SudokuHint {
    let dim = size.dim();
    if cells.len() != dim * dim {
        return SudokuHint::DeadEnd;
    }
    if !sudoku_conflicts(size, cells).is_empty() {
        return SudokuHint::DeadEnd;
    }
    let Some(state) = SudokuSolverState::from_slice(size, cells) else {
        return SudokuHint::DeadEnd;
    };
    if state.empty_len == 0 {
        return SudokuHint::Complete;
    }
    let Some(solution) = sudoku_solve(size, cells) else {
        return SudokuHint::DeadEnd;
    };

    // Choose the most-constrained empty cell (fewest candidates; lowest index tie-break).
    let mut best_idx = state.empties[0] as usize;
    let mut best_cnt = u32::MAX;
    for &raw_idx in &state.empties[..state.empty_len] {
        let idx = raw_idx as usize;
        let cnt = state.candidates(idx).count_ones();
        if cnt < best_cnt || (cnt == best_cnt && idx < best_idx) {
            best_cnt = cnt;
            best_idx = idx;
        }
    }

    SudokuHint::Hint {
        row: best_idx / dim,
        col: best_idx % dim,
        digit: solution[best_idx],
        candidates: best_cnt,
    }
}

/// Return all 6 curated Sudoku levels (4x4, 6x6, 9x9) as JSON.
#[no_mangle]
pub extern "C" fn sudoku_levels_json() -> usize {
    let mut out = String::from("{\"levels\":[");
    for (i, lvl) in SUDOKU_LEVELS.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        out.push_str("{\"key\":");
        push_json_str(&mut out, lvl.key);
        out.push_str(",\"name_zh\":");
        push_json_str(&mut out, lvl.name_zh);
        out.push_str(",\"name_en\":");
        push_json_str(&mut out, lvl.name_en);
        let _ = write!(
            out,
            ",\"size_idx\":{},\"dim\":{},\"box_rows\":{},\"box_cols\":{},\"clues\":[",
            lvl.size.index(),
            lvl.size.dim(),
            lvl.size.box_rows(),
            lvl.size.box_cols()
        );
        for (j, b) in lvl.clues.bytes().enumerate() {
            if j > 0 {
                out.push(',');
            }
            let _ = write!(out, "{}", b.saturating_sub(b'0'));
        }
        out.push_str("]}");
    }
    out.push_str("]}");
    set_result(out)
}

/// Live Sudoku conflict detector & completion verifier.
///
/// # Safety
/// `grid_ptr` must be valid for `grid_len` bytes when `grid_len > 0`.
#[no_mangle]
pub unsafe extern "C" fn sudoku_conflicts_json(size_idx: u32, grid_ptr: *const u8, grid_len: usize) -> usize {
    let Some(size) = SudokuSize::from_index(size_idx) else {
        return set_result("{\"conflicts\":[],\"complete\":false,\"valid\":false}".to_string());
    };
    let cells = unsafe { read_input_bytes(grid_ptr, grid_len) };
    if cells.len() != size.cell_count() {
        return set_result("{\"conflicts\":[],\"complete\":false,\"valid\":false}".to_string());
    }
    let conflicts = sudoku_conflicts(size, cells);
    let dim = size.dim() as u8;
    let all_filled = cells.iter().all(|&v| v >= 1 && v <= dim);
    let valid = conflicts.is_empty() && cells.iter().all(|&v| v <= dim);
    let complete = all_filled && valid;

    let mut out = String::from("{\"conflicts\":[");
    for (i, idx) in conflicts.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        let _ = write!(out, "{idx}");
    }
    let _ = write!(out, "],\"complete\":{complete},\"valid\":{valid}}}");
    set_result(out)
}

/// Live free Sudoku hint (MRV solver on the player's current grid).
///
/// # Safety
/// `grid_ptr` must be valid for `grid_len` bytes when `grid_len > 0`.
#[no_mangle]
pub unsafe extern "C" fn sudoku_hint_json(size_idx: u32, grid_ptr: *const u8, grid_len: usize) -> usize {
    let Some(size) = SudokuSize::from_index(size_idx) else {
        return set_result("{\"status\":\"dead_end\",\"conflicts\":[]}".to_string());
    };
    let cells = unsafe { read_input_bytes(grid_ptr, grid_len) };
    match sudoku_hint(size, cells) {
        SudokuHint::Complete => set_result("{\"status\":\"complete\"}".to_string()),
        SudokuHint::DeadEnd => {
            let conflicts = sudoku_conflicts(size, cells);
            let mut out = String::from("{\"status\":\"dead_end\",\"conflicts\":[");
            for (i, idx) in conflicts.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                let _ = write!(out, "{idx}");
            }
            out.push_str("]}");
            set_result(out)
        }
        SudokuHint::Hint {
            row,
            col,
            digit,
            candidates,
        } => set_result(format!(
            "{{\"status\":\"ok\",\"row\":{row},\"col\":{col},\"digit\":{digit},\"candidates\":{candidates}}}"
        )),
    }
}

// ============================================================================
// 2. Sokoban Engine (XSB Parser, Freeze-Deadlock Fixpoint, Bounded BFS Solver)
// ============================================================================

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SokoCell {
    Wall,
    Floor,
    Goal,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Direction {
    Up,
    Down,
    Left,
    Right,
}

impl Direction {
    pub const ALL: [Direction; 4] = [Direction::Up, Direction::Down, Direction::Left, Direction::Right];

    pub const fn delta(self) -> (i32, i32) {
        match self {
            Direction::Up => (-1, 0),
            Direction::Down => (1, 0),
            Direction::Left => (0, -1),
            Direction::Right => (0, 1),
        }
    }

    pub const fn code(self) -> i32 {
        match self {
            Direction::Up => 0,
            Direction::Down => 1,
            Direction::Left => 2,
            Direction::Right => 3,
        }
    }

    pub const fn name(self) -> &'static str {
        match self {
            Direction::Up => "up",
            Direction::Down => "down",
            Direction::Left => "left",
            Direction::Right => "right",
        }
    }
}

pub struct SokoLevelSpec {
    pub key: &'static str,
    pub name_zh: &'static str,
    pub name_en: &'static str,
    pub par_coef_num: u32,
    pub par_coef_den: u32,
    pub xsb: &'static str,
}

pub const SOKOBAN_SPECS: [SokoLevelSpec; 4] = [
    SokoLevelSpec {
        key: "sokoban_intro_1",
        name_zh: "入门 1 · 推箱初试",
        name_en: "Intro 1",
        par_coef_num: 120,
        par_coef_den: 100,
        xsb: "#####\n#   #\n#.$ #\n# @ #\n#####",
    },
    SokoLevelSpec {
        key: "sokoban_intro_3",
        name_zh: "入门 3 · 直线推进",
        name_en: "Intro 3",
        par_coef_num: 120,
        par_coef_den: 100,
        xsb: "#######\n#  .  #\n#  $  #\n#  @  #\n#######",
    },
    SokoLevelSpec {
        key: "sokoban_beginner_1",
        name_zh: "进阶 1 · 双箱回转",
        name_en: "Beginner 1",
        par_coef_num: 115,
        par_coef_den: 100,
        xsb: "#######\n#.    #\n# $$  #\n#  @  #\n#    .#\n#######",
    },
    SokoLevelSpec {
        key: "workshop_bonus_1",
        name_zh: "工坊附赠 1 · 雪松入口",
        name_en: "Workshop Bonus 1 · Cedar Entry",
        par_coef_num: 115,
        par_coef_den: 100,
        xsb: "#######\n#. ##@#\n#    $#\n# $# .#\n#     #\n#######",
    },
];

#[derive(Clone, Debug)]
pub struct SokoLevel {
    pub key: &'static str,
    pub name_zh: &'static str,
    pub name_en: &'static str,
    pub par_coef_num: u32,
    pub par_coef_den: u32,
    pub height: usize,
    pub width: usize,
    pub grid: Vec<Vec<SokoCell>>,
    pub player: (usize, usize),
    pub boxes: Vec<(usize, usize)>,
}

impl SokoLevel {
    pub fn cell(&self, r: usize, c: usize) -> SokoCell {
        self.grid
            .get(r)
            .and_then(|row| row.get(c))
            .copied()
            .unwrap_or(SokoCell::Wall)
    }

    pub fn is_wall(&self, r: usize, c: usize) -> bool {
        self.cell(r, c) == SokoCell::Wall
    }

    pub fn is_goal(&self, r: usize, c: usize) -> bool {
        self.cell(r, c) == SokoCell::Goal
    }

    pub fn par_from_optimal(&self, optimal: u32) -> u32 {
        let scaled = optimal
            .saturating_mul(self.par_coef_num)
            .saturating_add(self.par_coef_den - 1)
            / self.par_coef_den;
        scaled.max(optimal)
    }
}

pub fn parse_xsb(spec: &SokoLevelSpec) -> Option<SokoLevel> {
    let lines: Vec<&str> = spec.xsb.lines().collect();
    let height = lines.len();
    let width = lines.iter().map(|l| l.chars().count()).max().unwrap_or(0);
    if height == 0 || width == 0 {
        return None;
    }

    let mut grid = vec![vec![SokoCell::Wall; width]; height];
    let mut boxes = Vec::new();
    let mut goals = 0usize;
    let mut player = None;

    for (r, line) in lines.iter().enumerate() {
        for (c, ch) in line.chars().enumerate() {
            let cell = match ch {
                '#' => SokoCell::Wall,
                ' ' | '-' => SokoCell::Floor,
                '.' | '_' => {
                    goals += 1;
                    SokoCell::Goal
                }
                '$' => {
                    boxes.push((r, c));
                    SokoCell::Floor
                }
                '*' => {
                    boxes.push((r, c));
                    goals += 1;
                    SokoCell::Goal
                }
                '@' => {
                    player = Some((r, c));
                    SokoCell::Floor
                }
                '+' => {
                    player = Some((r, c));
                    goals += 1;
                    SokoCell::Goal
                }
                _ => SokoCell::Wall,
            };
            grid[r][c] = cell;
        }
    }

    let player = player?;
    if boxes.is_empty() || boxes.len() != goals {
        return None;
    }
    boxes.sort_unstable();

    Some(SokoLevel {
        key: spec.key,
        name_zh: spec.name_zh,
        name_en: spec.name_en,
        par_coef_num: spec.par_coef_num,
        par_coef_den: spec.par_coef_den,
        height,
        width,
        grid,
        player,
        boxes,
    })
}

/// Cycle-safe greatest-fixpoint freeze-deadlock mask over `boxes`.
///
/// Marks every box frozen, then iteratively unfreezes any box that has at least
/// one unblocked axis (neither neighbor along that axis is a wall or a frozen
/// box). Converges monotonically on all cycles (corners, wall pairs, 2x2 blocks).
pub fn sokoban_freeze_mask(level: &SokoLevel, boxes: &[(usize, usize)]) -> Vec<bool> {
    let mut frozen = vec![true; boxes.len()];
    let is_blocked = |coord: Option<(usize, usize)>, frozen: &[bool]| -> bool {
        let Some((r, c)) = coord else {
            return true;
        };
        if level.is_wall(r, c) {
            return true;
        }
        boxes.iter().enumerate().any(|(idx, &b)| frozen[idx] && b == (r, c))
    };

    let mut changed = true;
    while changed {
        changed = false;
        for (i, &(r, c)) in boxes.iter().enumerate() {
            if !frozen[i] {
                continue;
            }
            let blocked_v = is_blocked(r.checked_sub(1).map(|nr| (nr, c)), &frozen)
                || is_blocked(r.checked_add(1).map(|nr| (nr, c)), &frozen);
            let blocked_h = is_blocked(c.checked_sub(1).map(|nc| (r, nc)), &frozen)
                || is_blocked(c.checked_add(1).map(|nc| (r, nc)), &frozen);
            if !(blocked_v && blocked_h) {
                frozen[i] = false;
                changed = true;
            }
        }
    }
    frozen
}

/// Sorted coordinates of all off-goal boxes immobilized in a freeze deadlock.
pub fn sokoban_deadlocked_boxes(level: &SokoLevel, boxes: &[(usize, usize)]) -> Vec<(usize, usize)> {
    if boxes.is_empty() {
        return Vec::new();
    }
    let frozen = sokoban_freeze_mask(level, boxes);
    let mut out: Vec<(usize, usize)> = boxes
        .iter()
        .enumerate()
        .filter_map(|(i, &(r, c))| (frozen[i] && !level.is_goal(r, c)).then_some((r, c)))
        .collect();
    out.sort_unstable();
    out
}

fn sokoban_has_deadlock(level: &SokoLevel, boxes: &[(usize, usize)]) -> bool {
    if boxes.is_empty() {
        return false;
    }
    let frozen = sokoban_freeze_mask(level, boxes);
    boxes
        .iter()
        .enumerate()
        .any(|(i, &(r, c))| frozen[i] && !level.is_goal(r, c))
}

const SOKOBAN_BFS_CAP: usize = 120_000;

#[derive(Clone, PartialEq, Eq, Hash)]
struct SokoBfsState {
    player: (usize, usize),
    boxes: Vec<(usize, usize)>,
}

struct SokoBfsNode {
    parent: Option<usize>,
    dir: Option<Direction>,
}

fn soko_step((r, c): (usize, usize), dir: Direction) -> Option<(usize, usize)> {
    let (dr, dc) = dir.delta();
    let nr = r.checked_add_signed(dr as isize)?;
    let nc = c.checked_add_signed(dc as isize)?;
    Some((nr, nc))
}

fn soko_all_on_goals(level: &SokoLevel, boxes: &[(usize, usize)]) -> bool {
    boxes.iter().all(|&(r, c)| level.is_goal(r, c))
}

/// Bounded shortest-path BFS from `(player, boxes)` with lossless freeze-deadlock pruning.
pub fn sokoban_bfs_solve(
    level: &SokoLevel,
    player: (usize, usize),
    boxes: &[(usize, usize)],
    budget: usize,
) -> Option<Vec<Direction>> {
    let mut start_boxes = boxes.to_vec();
    start_boxes.sort_unstable();
    if soko_all_on_goals(level, &start_boxes) {
        return Some(Vec::new());
    }
    if budget == 0 || level.is_wall(player.0, player.1) || sokoban_has_deadlock(level, &start_boxes) {
        return None;
    }

    let start = SokoBfsState {
        player,
        boxes: start_boxes,
    };

    let mut visited: HashSet<SokoBfsState> = HashSet::new();
    visited.insert(start.clone());
    let mut nodes: Vec<SokoBfsNode> = vec![SokoBfsNode {
        parent: None,
        dir: None,
    }];
    let mut frontier: VecDeque<(SokoBfsState, usize)> = VecDeque::new();
    frontier.push_back((start, 0));

    while let Some((cur, node_idx)) = frontier.pop_front() {
        for dir in Direction::ALL {
            let Some(np) = soko_step(cur.player, dir) else {
                continue;
            };
            if level.is_wall(np.0, np.1) {
                continue;
            }

            let next_boxes = if let Ok(box_idx) = cur.boxes.binary_search(&np) {
                let Some(bp) = soko_step(np, dir) else {
                    continue;
                };
                if level.is_wall(bp.0, bp.1) || cur.boxes.binary_search(&bp).is_ok() {
                    continue;
                }
                let mut nb = cur.boxes.clone();
                nb[box_idx] = bp;
                nb.sort_unstable();
                if sokoban_has_deadlock(level, &nb) {
                    continue;
                }
                nb
            } else {
                cur.boxes.clone()
            };

            let next = SokoBfsState {
                player: np,
                boxes: next_boxes,
            };
            if visited.contains(&next) {
                continue;
            }
            if visited.len() >= budget {
                return None;
            }

            let child_idx = nodes.len();
            nodes.push(SokoBfsNode {
                parent: Some(node_idx),
                dir: Some(dir),
            });

            if soko_all_on_goals(level, &next.boxes) {
                let mut path = Vec::new();
                let mut cur_idx = child_idx;
                while let Some(d) = nodes[cur_idx].dir {
                    path.push(d);
                    match nodes[cur_idx].parent {
                        Some(p) => cur_idx = p,
                        None => break,
                    }
                }
                path.reverse();
                return Some(path);
            }

            visited.insert(next.clone());
            frontier.push_back((next, child_idx));
        }
    }

    None
}

fn soko_first_push(
    player: (usize, usize),
    boxes: &[(usize, usize)],
    path: &[Direction],
) -> Option<((usize, usize), Direction)> {
    let mut p = player;
    for &dir in path {
        let target = soko_step(p, dir)?;
        if boxes.contains(&target) {
            return Some((target, dir));
        }
        p = target;
    }
    None
}

fn parse_box_pairs(bytes: &[u8]) -> Option<Vec<(usize, usize)>> {
    let (chunks, rem) = bytes.as_chunks::<2>();
    if !rem.is_empty() {
        return None;
    }
    Some(chunks.iter().map(|&[r, c]| (r as usize, c as usize)).collect())
}

/// Return all 4 curated Sokoban levels (parsed from XSB, including BFS-verified `par`).
#[no_mangle]
pub extern "C" fn sokoban_levels_json() -> usize {
    let mut out = String::from("{\"levels\":[");
    for (i, spec) in SOKOBAN_SPECS.iter().enumerate() {
        let Some(lvl) = parse_xsb(spec) else {
            continue;
        };
        let optimal = sokoban_bfs_solve(&lvl, lvl.player, &lvl.boxes, SOKOBAN_BFS_CAP)
            .map(|p| p.len() as u32)
            .unwrap_or(0);
        let par = lvl.par_from_optimal(optimal);

        if i > 0 {
            out.push(',');
        }
        out.push_str("{\"idx\":");
        let _ = write!(out, "{i}");
        out.push_str(",\"key\":");
        push_json_str(&mut out, lvl.key);
        out.push_str(",\"name_zh\":");
        push_json_str(&mut out, lvl.name_zh);
        out.push_str(",\"name_en\":");
        push_json_str(&mut out, lvl.name_en);
        let _ = write!(
            out,
            ",\"width\":{},\"height\":{},\"optimal\":{},\"par\":{},\"player\":[{},{}],\"boxes\":[",
            lvl.width, lvl.height, optimal, par, lvl.player.0, lvl.player.1
        );
        for (bi, &(r, c)) in lvl.boxes.iter().enumerate() {
            if bi > 0 {
                out.push(',');
            }
            let _ = write!(out, "[{r},{c}]");
        }
        out.push_str("],\"grid\":[");
        for (ri, row) in lvl.grid.iter().enumerate() {
            if ri > 0 {
                out.push(',');
            }
            out.push('"');
            for &cell in row {
                let ch = match cell {
                    SokoCell::Wall => '#',
                    SokoCell::Floor => ' ',
                    SokoCell::Goal => '.',
                };
                out.push(ch);
            }
            out.push('"');
        }
        out.push_str("]}");
    }
    out.push_str("]}");
    set_result(out)
}

/// Detect freeze-deadlocked off-goal boxes in real time (`boxes_ptr` holds flat `[r0, c0, r1, c1, ...]`).
///
/// # Safety
/// `boxes_ptr` must be valid for `boxes_len` bytes when `boxes_len > 0`.
#[no_mangle]
pub unsafe extern "C" fn sokoban_deadlocks_json(level_idx: u32, boxes_ptr: *const u8, boxes_len: usize) -> usize {
    let Some(spec) = SOKOBAN_SPECS.get(level_idx as usize) else {
        return set_result("{\"deadlocked\":[]}".to_string());
    };
    let Some(lvl) = parse_xsb(spec) else {
        return set_result("{\"deadlocked\":[]}".to_string());
    };
    let raw = unsafe { read_input_bytes(boxes_ptr, boxes_len) };
    let Some(boxes) = parse_box_pairs(raw) else {
        return set_result("{\"deadlocked\":[]}".to_string());
    };
    let dead = sokoban_deadlocked_boxes(&lvl, &boxes);
    let mut out = String::from("{\"deadlocked\":[");
    for (i, &(r, c)) in dead.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        let _ = write!(out, "[{r},{c}]");
    }
    out.push_str("]}");
    set_result(out)
}

/// Bounded BFS shortest-path hint solver for Sokoban.
///
/// Writes full JSON metadata (`status`, `dir`, `dir_code`, `remaining_steps`,
/// `par`, `focus_box`, `push_dir`) into the shared result buffer AND returns
/// the direction code directly: `0=Up`, `1=Down`, `2=Left`, `3=Right`,
/// `-1=DeadEnd`, `-2=Won`.
///
/// # Safety
/// `boxes_ptr` must be valid for `boxes_len` bytes when `boxes_len > 0`.
#[no_mangle]
pub unsafe extern "C" fn sokoban_hint_dir(
    level_idx: u32,
    player_r: u32,
    player_c: u32,
    boxes_ptr: *const u8,
    boxes_len: usize,
) -> i32 {
    let Some(spec) = SOKOBAN_SPECS.get(level_idx as usize) else {
        set_result("{\"status\":\"dead_end\",\"remaining_steps\":0,\"par\":0}".to_string());
        return -1;
    };
    let Some(lvl) = parse_xsb(spec) else {
        set_result("{\"status\":\"dead_end\",\"remaining_steps\":0,\"par\":0}".to_string());
        return -1;
    };
    let base_optimal = sokoban_bfs_solve(&lvl, lvl.player, &lvl.boxes, SOKOBAN_BFS_CAP)
        .map(|p| p.len() as u32)
        .unwrap_or(0);
    let par = lvl.par_from_optimal(base_optimal);

    let raw = unsafe { read_input_bytes(boxes_ptr, boxes_len) };
    let Some(boxes) = parse_box_pairs(raw) else {
        set_result(format!(
            "{{\"status\":\"dead_end\",\"remaining_steps\":0,\"par\":{par}}}"
        ));
        return -1;
    };

    if soko_all_on_goals(&lvl, &boxes) {
        set_result(format!("{{\"status\":\"won\",\"remaining_steps\":0,\"par\":{par}}}"));
        return -2;
    }

    let player = (player_r as usize, player_c as usize);
    let Some(path) = sokoban_bfs_solve(&lvl, player, &boxes, SOKOBAN_BFS_CAP) else {
        set_result(format!(
            "{{\"status\":\"dead_end\",\"remaining_steps\":0,\"par\":{par}}}"
        ));
        return -1;
    };

    let Some(&first_dir) = path.first() else {
        set_result(format!("{{\"status\":\"won\",\"remaining_steps\":0,\"par\":{par}}}"));
        return -2;
    };

    let focus = soko_first_push(player, &boxes, &path);
    let mut out = format!(
        "{{\"status\":\"ok\",\"dir\":\"{}\",\"dir_code\":{},\"remaining_steps\":{},\"par\":{}",
        first_dir.name(),
        first_dir.code(),
        path.len(),
        par
    );
    if let Some(((br, bc), push_dir)) = focus {
        let _ = write!(out, ",\"focus_box\":[{br},{bc}],\"push_dir\":\"{}\"", push_dir.name());
    }
    out.push('}');
    set_result(out);
    first_dir.code()
}

// ============================================================================
// 3. Tiling Puzzle Engine (u128 Bitmask Backtracking Solver + Obstacles)
// ============================================================================

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BlockType {
    A,
    B,
    C,
    D,
    E,
    F,
    G,
    H,
    I,
    J,
    Filler,
}

impl BlockType {
    pub const fn code(self) -> &'static str {
        match self {
            Self::A => "A",
            Self::B => "B",
            Self::C => "C",
            Self::D => "D",
            Self::E => "E",
            Self::F => "F",
            Self::G => "G",
            Self::H => "H",
            Self::I => "I",
            Self::J => "J",
            Self::Filler => "Filler",
        }
    }

    /// Exact Morandi water-based wood stain palette matching desktop `src/ui/theme.rs`.
    pub const fn morandi_hex(self) -> &'static str {
        match self {
            Self::A => "#C96E52",
            Self::B => "#B87D4B",
            Self::C => "#D9A44E",
            Self::D => "#6E9472",
            Self::E => "#63849A",
            Self::F => "#6F789B",
            Self::G => "#94728D",
            Self::H => "#D48A78",
            Self::I => "#8D9A5E",
            Self::J => "#B5656D",
            Self::Filler => "#C9B08A",
        }
    }

    pub const fn bit(self) -> u32 {
        match self {
            Self::A => 1 << 0,
            Self::B => 1 << 1,
            Self::C => 1 << 2,
            Self::D => 1 << 3,
            Self::E => 1 << 4,
            Self::F => 1 << 5,
            Self::G => 1 << 6,
            Self::H => 1 << 7,
            Self::I => 1 << 8,
            Self::J => 1 << 9,
            Self::Filler => 1 << 10,
        }
    }

    pub fn base_cells(self) -> &'static [(i8, i8)] {
        match self {
            Self::A => &[(0, 0), (0, 1), (0, 2)],
            Self::B => &[(0, 0), (0, 1), (0, 2), (0, 3)],
            Self::C => &[(0, 0), (0, 1), (1, 0), (1, 1)],
            Self::D => &[(0, 0), (0, 1), (1, 0)],
            Self::E => &[(0, 0), (1, 0), (2, 0), (2, 1)],
            Self::F => &[(0, 0), (0, 1), (0, 2), (1, 1)],
            Self::G => &[(0, 0), (0, 1), (1, 1), (1, 2)],
            Self::H => &[(0, 1), (1, 0), (1, 1), (1, 2)],
            Self::I => &[(0, 0), (0, 1)],
            Self::J => &[(0, 0), (0, 2), (1, 0), (1, 1), (1, 2)],
            Self::Filler => &[(0, 0)],
        }
    }

    pub const fn grain_dir(self) -> &'static str {
        match self {
            Self::A | Self::D | Self::G | Self::J => "horizontal",
            Self::B | Self::E | Self::H | Self::Filler => "vertical",
            Self::C | Self::F | Self::I => "diagonal",
        }
    }
}

pub struct TilingStageSpec {
    pub key: &'static str,
    pub name_zh: &'static str,
    pub name_en: &'static str,
    pub rows: usize,
    pub cols: usize,
    pub blocked: &'static [(usize, usize)],
    pub blocks: &'static [BlockType],
}

use BlockType::{Filler, A, B, C, D, E, F, G, J};

pub const TILING_STAGES: [TilingStageSpec; 3] = [
    TilingStageSpec {
        key: "ladder_Level1",
        name_zh: "工坊入门 · 初试木榫 (6×4)",
        name_en: "Ladder Lv1 · First Mortise (6×4)",
        rows: 6,
        cols: 4,
        blocked: &[],
        blocks: &[C, C, D, D, D, D, B],
    },
    TilingStageSpec {
        key: "ladder_Level2",
        name_zh: "方寸工坊 · 标准盘 (6×6)",
        name_en: "Ladder Lv2 · Square Tray (6×6)",
        rows: 6,
        cols: 6,
        blocked: &[],
        blocks: &[A, A, C, C, E, E, F, G, J, Filler],
    },
    TilingStageSpec {
        key: "tiling_pegged_demo",
        name_zh: "木钉阵局 · 双子木钉 (6×6)",
        name_en: "Ch.3 Pegged · Twin Dowels (6×6)",
        rows: 6,
        cols: 6,
        blocked: &[(2, 2), (3, 3)],
        blocks: &[B, C, E, E, F, G, J, J],
    },
];

fn normalize_cells(cells: &mut [(i8, i8)]) {
    if cells.is_empty() {
        return;
    }
    let min_r = cells.iter().map(|c| c.0).min().unwrap_or(0);
    let min_c = cells.iter().map(|c| c.1).min().unwrap_or(0);
    for cell in cells.iter_mut() {
        cell.0 -= min_r;
        cell.1 -= min_c;
    }
}

/// Apply `(flipped, rotation)` using the exact desktop transform order:
/// flip horizontally `(r, c) -> (r, -c)`, then rotate CW `rotation` times `(r, c) -> (c, -r)`.
pub fn transform_block(bt: BlockType, rotation: u8, flipped: bool) -> Vec<(i8, i8)> {
    let mut cells: Vec<(i8, i8)> = bt.base_cells().to_vec();
    if flipped {
        for cell in &mut cells {
            cell.1 = -cell.1;
        }
        normalize_cells(&mut cells);
    }
    for _ in 0..(rotation % 4) {
        for cell in &mut cells {
            let (r, c) = *cell;
            *cell = (c, -r);
        }
        normalize_cells(&mut cells);
    }
    cells
}

#[derive(Clone, Debug)]
struct TilingVariant {
    cells: Vec<(i8, i8)>,
    rotation: u8,
    flipped: bool,
}

#[derive(Clone, Debug)]
struct TilingPlacement {
    variant_idx: usize,
    row: usize,
    col: usize,
    mask: u128,
}

struct TilingSolverBlock {
    stage_block_idx: usize,
    block_type: BlockType,
    variants: Vec<TilingVariant>,
    all_placements: Vec<TilingPlacement>,
    placements_for_cell: Vec<Vec<usize>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TilingHintStep {
    pub block_idx: usize,
    pub rotation: u8,
    pub flipped: bool,
    pub row: usize,
    pub col: usize,
    pub cells: Vec<(usize, usize)>,
}

fn unique_variants(bt: BlockType) -> Vec<TilingVariant> {
    let mut variants = Vec::new();
    let mut seen: Vec<Vec<(i8, i8)>> = Vec::new();
    for flipped in [false, true] {
        for rotation in 0u8..4 {
            let cells = transform_block(bt, rotation, flipped);
            let mut sorted = cells.clone();
            sorted.sort_unstable();
            if !seen.contains(&sorted) {
                seen.push(sorted);
                variants.push(TilingVariant {
                    cells,
                    rotation,
                    flipped,
                });
            }
        }
    }
    variants
}

pub fn stage_blocked_mask(stage: &TilingStageSpec) -> u128 {
    let mut mask = 0u128;
    for &(r, c) in stage.blocked {
        mask |= 1u128 << (r * stage.cols + c);
    }
    mask
}

pub fn stage_full_mask(stage: &TilingStageSpec) -> u128 {
    let total = stage.rows * stage.cols;
    (1u128 << total) - 1
}

fn precompute_tiling_placements(
    variants: &[TilingVariant],
    rows: usize,
    cols: usize,
    blocked_mask: u128,
) -> (Vec<TilingPlacement>, Vec<Vec<usize>>) {
    let total = rows * cols;
    let mut all = Vec::new();
    let mut by_cell = vec![Vec::new(); total];

    for (vi, variant) in variants.iter().enumerate() {
        for orow in 0..rows {
            for ocol in 0..cols {
                let mut valid = true;
                let mut mask = 0u128;
                let mut covered = Vec::with_capacity(variant.cells.len());
                for &(dr, dc) in &variant.cells {
                    let r = orow as i8 + dr;
                    let c = ocol as i8 + dc;
                    if r < 0 || r >= rows as i8 || c < 0 || c >= cols as i8 {
                        valid = false;
                        break;
                    }
                    let idx = (r as usize) * cols + (c as usize);
                    mask |= 1u128 << idx;
                    covered.push(idx);
                }
                if valid && (mask & blocked_mask) == 0 {
                    let p_idx = all.len();
                    all.push(TilingPlacement {
                        variant_idx: vi,
                        row: orow,
                        col: ocol,
                        mask,
                    });
                    for idx in covered {
                        by_cell[idx].push(p_idx);
                    }
                }
            }
        }
    }
    (all, by_cell)
}

fn tiling_backtrack(
    occupied: &mut u128,
    full_mask: u128,
    blocks: &[TilingSolverBlock],
    used: &mut [bool],
    solution: &mut Vec<(usize, usize)>,
) -> bool {
    let empty = !*occupied & full_mask;
    if empty == 0 {
        return true;
    }
    let target_cell = empty.trailing_zeros() as usize;

    let mut seen_types = 0u32;
    for b_idx in 0..blocks.len() {
        if used[b_idx] {
            continue;
        }
        let sb = &blocks[b_idx];
        let t_bit = sb.block_type.bit();
        if (seen_types & t_bit) != 0 {
            continue;
        }
        seen_types |= t_bit;

        for &p_idx in &sb.placements_for_cell[target_cell] {
            let placement = &sb.all_placements[p_idx];
            if (*occupied & placement.mask) != 0 {
                continue;
            }
            *occupied |= placement.mask;
            used[b_idx] = true;
            solution.push((b_idx, p_idx));

            if tiling_backtrack(occupied, full_mask, blocks, used, solution) {
                return true;
            }

            solution.pop();
            used[b_idx] = false;
            *occupied &= !placement.mask;
        }
    }
    false
}

/// Solve a tiling stage from any live occupied bitmask and placed-block bitmask.
pub fn tiling_solve_stage(
    stage: &TilingStageSpec,
    player_occupied: u128,
    placed_blocks_mask: u32,
) -> Option<Vec<TilingHintStep>> {
    let blocked_mask = stage_blocked_mask(stage);
    let full_mask = stage_full_mask(stage);
    if (player_occupied & !full_mask) != 0 || (player_occupied & blocked_mask) != 0 {
        return None;
    }

    let mut occupied = player_occupied | blocked_mask;
    let remaining: Vec<(usize, BlockType)> = stage
        .blocks
        .iter()
        .enumerate()
        .filter(|&(i, _)| (placed_blocks_mask & (1u32 << i)) == 0)
        .map(|(i, &bt)| (i, bt))
        .collect();

    let remaining_area: usize = remaining.iter().map(|(_, bt)| bt.base_cells().len()).sum();
    let empty_cells = (!occupied & full_mask).count_ones() as usize;
    if remaining_area != empty_cells {
        return None;
    }
    if empty_cells == 0 {
        return Some(Vec::new());
    }

    let mut solver_blocks: Vec<TilingSolverBlock> = remaining
        .into_iter()
        .map(|(idx, bt)| {
            let variants = unique_variants(bt);
            let (all_placements, placements_for_cell) =
                precompute_tiling_placements(&variants, stage.rows, stage.cols, blocked_mask);
            TilingSolverBlock {
                stage_block_idx: idx,
                block_type: bt,
                variants,
                all_placements,
                placements_for_cell,
            }
        })
        .collect();

    solver_blocks.sort_by_key(|sb| sb.all_placements.len());

    let mut used = vec![false; solver_blocks.len()];
    let mut solution_indices = Vec::with_capacity(solver_blocks.len());

    if !tiling_backtrack(
        &mut occupied,
        full_mask,
        &solver_blocks,
        &mut used,
        &mut solution_indices,
    ) {
        return None;
    }

    let steps = solution_indices
        .into_iter()
        .map(|(b_idx, p_idx)| {
            let sb = &solver_blocks[b_idx];
            let placement = &sb.all_placements[p_idx];
            let variant = &sb.variants[placement.variant_idx];
            let cells = variant
                .cells
                .iter()
                .map(|&(dr, dc)| ((placement.row as i8 + dr) as usize, (placement.col as i8 + dc) as usize))
                .collect();
            TilingHintStep {
                block_idx: sb.stage_block_idx,
                rotation: variant.rotation,
                flipped: variant.flipped,
                row: placement.row,
                col: placement.col,
                cells,
            }
        })
        .collect();

    Some(steps)
}

/// Return all 3 curated Tiling stages (Ladder Lv1, Ladder Lv2, Ch.3 Pegged) as JSON.
#[no_mangle]
pub extern "C" fn tiling_stages_json() -> usize {
    let mut out = String::from("{\"stages\":[");
    for (si, st) in TILING_STAGES.iter().enumerate() {
        if si > 0 {
            out.push(',');
        }
        let _ = write!(out, "{{\"idx\":{si},\"key\":");
        push_json_str(&mut out, st.key);
        out.push_str(",\"name_zh\":");
        push_json_str(&mut out, st.name_zh);
        out.push_str(",\"name_en\":");
        push_json_str(&mut out, st.name_en);
        let _ = write!(out, ",\"rows\":{},\"cols\":{},\"blocked\":[", st.rows, st.cols);
        for (bi, &(r, c)) in st.blocked.iter().enumerate() {
            if bi > 0 {
                out.push(',');
            }
            let _ = write!(out, "[{r},{c}]");
        }
        out.push_str("],\"blocks\":[");
        for (i, &bt) in st.blocks.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            let _ = write!(
                out,
                "{{\"idx\":{i},\"type\":\"{}\",\"color\":\"{}\",\"grain\":\"{}\",\"cells\":[",
                bt.code(),
                bt.morandi_hex(),
                bt.grain_dir()
            );
            for (ci, &(r, c)) in bt.base_cells().iter().enumerate() {
                if ci > 0 {
                    out.push(',');
                }
                let _ = write!(out, "[{r},{c}]");
            }
            out.push_str("]}");
        }
        out.push_str("]}");
    }
    out.push_str("]}");
    set_result(out)
}

/// Live Tiling free hint from the player's current occupied board mask and placed block bitmask.
#[no_mangle]
pub extern "C" fn tiling_hint_json(stage_idx: u32, occupied_lo: u32, occupied_hi: u32, placed_mask: u32) -> usize {
    let Some(stage) = TILING_STAGES.get(stage_idx as usize) else {
        return set_result("{\"status\":\"dead_end\"}".to_string());
    };
    let player_occupied = (u128::from(occupied_hi) << 32) | u128::from(occupied_lo);
    match tiling_solve_stage(stage, player_occupied, placed_mask) {
        None => set_result("{\"status\":\"dead_end\"}".to_string()),
        Some(steps) if steps.is_empty() => set_result("{\"status\":\"complete\"}".to_string()),
        Some(steps) => {
            let step = &steps[0];
            let mut out = format!(
                "{{\"status\":\"ok\",\"block_idx\":{},\"rotation\":{},\"flipped\":{},\"row\":{},\"col\":{},\"remaining\":{},\"cells\":[",
                step.block_idx,
                step.rotation,
                step.flipped,
                step.row,
                step.col,
                steps.len()
            );
            for (i, &(r, c)) in step.cells.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                let _ = write!(out, "[{r},{c}]");
            }
            out.push_str("]}");
            set_result(out)
        }
    }
}

// ============================================================================
// 4. Memory Match Engine (Deterministic High-Bit LCG Fisher-Yates Shuffler)
// ============================================================================

struct Lcg64(u64);

impl Lcg64 {
    fn from_seed(seed: u64) -> Self {
        let mut rng = Self(seed | 1);
        // Warm up two rounds so small sequential seeds diverge cleanly.
        let _ = rng.next_u64();
        let _ = rng.next_u64();
        rng
    }

    fn next_u64(&mut self) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        self.0
    }

    /// Upper-32-bit range reduction avoiding LCG low-bit periodicity.
    fn gen_range(&mut self, bound: usize) -> usize {
        ((self.next_u64() >> 32) as usize) % bound
    }
}

/// Generate a deterministically shuffled Memory Match deck of `2 * pairs` cards.
pub fn memory_generate_deck(pairs: usize, seed: u64) -> Vec<u8> {
    let pairs = pairs.clamp(1, 15);
    let mut deck = Vec::with_capacity(pairs * 2);
    for id in 0..pairs {
        deck.push(id as u8);
        deck.push(id as u8);
    }
    let mut rng = Lcg64::from_seed(seed);
    for i in (1..deck.len()).rev() {
        let j = rng.gen_range(i + 1);
        deck.swap(i, j);
    }
    deck
}

/// Generate a shuffled Memory Match deck JSON (`pairs` = 6 for 4x3 Beginner, 8 for 4x4 Easy).
#[no_mangle]
pub extern "C" fn memory_new_deck_json(pairs: u32, seed: u32) -> usize {
    let clamped = (pairs as usize).clamp(1, 15);
    let (rows, cols) = match clamped {
        6 => (3, 4),
        8 => (4, 4),
        12 => (4, 6),
        15 => (5, 6),
        n => (2, n),
    };
    let deck = memory_generate_deck(clamped, u64::from(seed));
    let mut out = format!("{{\"pairs\":{clamped},\"rows\":{rows},\"cols\":{cols},\"seed\":{seed},\"deck\":[");
    for (i, &id) in deck.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        let _ = write!(out, "{id}");
    }
    out.push_str("]}");
    set_result(out)
}

// ============================================================================
// Comprehensive Native Unit Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    fn read_result_string() -> String {
        let len = wasm_result_len();
        let ptr = wasm_result_ptr();
        let slice = unsafe { std::slice::from_raw_parts(ptr, len) };
        String::from_utf8(slice.to_vec()).expect("WASM result must be valid UTF-8 JSON")
    }

    #[test]
    fn wasm_alloc_free_and_info_abi_work() {
        let ptr = wasm_alloc(32);
        assert!(!ptr.is_null());
        unsafe {
            std::ptr::write_bytes(ptr, 7, 32);
            wasm_free(ptr, 32);
        }
        assert!(wasm_alloc(0).is_null());

        let len = wasm_engine_info_json();
        assert!(len > 0);
        let info = read_result_string();
        assert!(info.contains("\"logic_wood_wasm\""));
        assert!(info.contains("\"sudoku\""));
    }

    #[test]
    fn sudoku_all_curated_levels_have_strictly_unique_solution() {
        assert_eq!(SUDOKU_LEVELS.len(), 6);
        for spec in &SUDOKU_LEVELS {
            let clues = parse_sudoku_digits(spec.clues);
            let expected = parse_sudoku_digits(spec.solution);
            assert_eq!(clues.len(), spec.size.cell_count());
            assert_eq!(expected.len(), spec.size.cell_count());
            assert!(
                sudoku_conflicts(spec.size, &clues).is_empty(),
                "{}: initial clues have conflicts",
                spec.key
            );
            assert!(
                sudoku_conflicts(spec.size, &expected).is_empty(),
                "{}: solution has conflicts",
                spec.key
            );
            assert_eq!(
                sudoku_count_solutions_capped(spec.size, &clues, 2),
                1,
                "{}: must have strictly 1 unique solution",
                spec.key
            );
            assert_eq!(
                sudoku_solve(spec.size, &clues).as_deref(),
                Some(expected.as_slice()),
                "{}: MRV solver must reproduce exact solution",
                spec.key
            );
        }
    }

    #[test]
    fn sudoku_conflicts_and_hints_detect_live_errors_and_dead_ends() {
        let spec = &SUDOKU_LEVELS[0]; // 4x4 Starter 1
        let mut grid = parse_sudoku_digits(spec.clues);
        let sol = parse_sudoku_digits(spec.solution);

        // Clean board yields an exact valid hint matching the unique solution.
        match sudoku_hint(spec.size, &grid) {
            SudokuHint::Hint { row, col, digit, .. } => {
                let idx = row * 4 + col;
                assert_eq!(grid[idx], 0);
                assert_eq!(digit, sol[idx]);
            }
            other => panic!("expected Hint on clean 4x4 grid, got {other:?}"),
        }

        // Entering a duplicate digit triggers live conflict detection + DeadEnd hint.
        grid[0] = 4; // duplicates grid[1] == 4 in row 0
        let conflicts = sudoku_conflicts(spec.size, &grid);
        assert!(conflicts.contains(&0) && conflicts.contains(&1));
        assert_eq!(sudoku_hint(spec.size, &grid), SudokuHint::DeadEnd);

        // Entering a non-conflicting but unsolvable digit also triggers DeadEnd!
        let mut wrong = parse_sudoku_digits(spec.clues);
        // Cell (0,0) solution is 3; row 0 has 4, col 0 has 4,1, box 0 has 4,1 -> 2 is locally valid
        // but breaks uniqueness/solvability.
        wrong[0] = 2;
        assert!(sudoku_conflicts(spec.size, &wrong).is_empty());
        assert_eq!(sudoku_hint(spec.size, &wrong), SudokuHint::DeadEnd);

        // Completed valid board reports Complete.
        assert_eq!(sudoku_hint(spec.size, &sol), SudokuHint::Complete);

        // FFI exports produce well-formed JSON.
        let _ = sudoku_levels_json();
        assert!(read_result_string().contains("\"sudoku_9x9_2\""));
        unsafe {
            let _ = sudoku_conflicts_json(0, grid.as_ptr(), grid.len());
            let cjson = read_result_string();
            assert!(cjson.contains("\"valid\":false"));
            let _ = sudoku_hint_json(0, sol.as_ptr(), sol.len());
            assert!(read_result_string().contains("\"complete\""));
        }
    }

    #[test]
    fn sokoban_all_4_curated_levels_solve_and_replay_to_victory() {
        assert_eq!(SOKOBAN_SPECS.len(), 4);
        for (idx, spec) in SOKOBAN_SPECS.iter().enumerate() {
            let lvl = parse_xsb(spec).expect("curated XSB must parse");
            assert!(
                sokoban_deadlocked_boxes(&lvl, &lvl.boxes).is_empty(),
                "{}: must not start deadlocked",
                spec.key
            );
            let path = sokoban_bfs_solve(&lvl, lvl.player, &lvl.boxes, SOKOBAN_BFS_CAP)
                .unwrap_or_else(|| panic!("{}: must be solvable via BFS", spec.key));
            assert!(!path.is_empty(), "{}: solution must take >= 1 step", spec.key);

            // Replay optimal BFS moves to verify legality and victory.
            let mut player = lvl.player;
            let mut boxes = lvl.boxes.clone();
            for dir in &path {
                let np = soko_step(player, *dir).expect("in bounds");
                assert!(!lvl.is_wall(np.0, np.1), "{}: walked into wall", spec.key);
                if let Some(bi) = boxes.iter().position(|&b| b == np) {
                    let bp = soko_step(np, *dir).expect("box push in bounds");
                    assert!(!lvl.is_wall(bp.0, bp.1), "{}: pushed into wall", spec.key);
                    assert!(!boxes.contains(&bp), "{}: pushed into box", spec.key);
                    boxes[bi] = bp;
                }
                player = np;
            }
            assert!(
                soko_all_on_goals(&lvl, &boxes),
                "{}: replaying BFS path must win",
                spec.key
            );

            // Verify C-ABI `sokoban_hint_dir` matches first move and writes par.
            let mut flat = Vec::new();
            for &(r, c) in &lvl.boxes {
                flat.push(r as u8);
                flat.push(c as u8);
            }
            let dir_code = unsafe {
                sokoban_hint_dir(
                    idx as u32,
                    lvl.player.0 as u32,
                    lvl.player.1 as u32,
                    flat.as_ptr(),
                    flat.len(),
                )
            };
            assert_eq!(dir_code, path[0].code());
            let json = read_result_string();
            assert!(json.contains("\"status\":\"ok\""));
            assert!(json.contains("\"par\":"));
        }

        let _ = sokoban_levels_json();
        assert!(read_result_string().contains("\"workshop_bonus_1\""));
    }

    #[test]
    fn sokoban_freeze_deadlock_catches_corner_and_two_box_wall_cycle() {
        // Corner deadlock
        let corner_spec = SokoLevelSpec {
            key: "test_corner",
            name_zh: "角锁",
            name_en: "Corner",
            par_coef_num: 120,
            par_coef_den: 100,
            xsb: "#####\n#$  #\n#   #\n#@ .#\n#####",
        };
        let corner_lvl = parse_xsb(&corner_spec).unwrap();
        assert_eq!(sokoban_deadlocked_boxes(&corner_lvl, &corner_lvl.boxes), vec![(1, 1)]);

        // Two-box wall-lock cycle (mutually frozen against north wall)
        let wall_cycle_spec = SokoLevelSpec {
            key: "test_cycle",
            name_zh: "墙锁",
            name_en: "WallCycle",
            par_coef_num: 120,
            par_coef_den: 100,
            xsb: "######\n# $$ #\n# .. #\n# @  #\n######",
        };
        let wall_lvl = parse_xsb(&wall_cycle_spec).unwrap();
        assert_eq!(
            sokoban_deadlocked_boxes(&wall_lvl, &wall_lvl.boxes),
            vec![(1, 2), (1, 3)]
        );
        assert!(sokoban_bfs_solve(&wall_lvl, wall_lvl.player, &wall_lvl.boxes, 10_000).is_none());

        // Box on goal in corner is NOT flagged as deadlock.
        let safe_spec = SokoLevelSpec {
            key: "test_safe",
            name_zh: "到位",
            name_en: "Safe",
            par_coef_num: 120,
            par_coef_den: 100,
            xsb: "#####\n#*  #\n#@  #\n#####",
        };
        let safe_lvl = parse_xsb(&safe_spec).unwrap();
        assert!(sokoban_deadlocked_boxes(&safe_lvl, &safe_lvl.boxes).is_empty());

        // Live FFI deadlock call on Intro 1 when box is pushed to corner (1, 1).
        let corner_box = [1u8, 1u8];
        unsafe {
            let _ = sokoban_deadlocks_json(0, corner_box.as_ptr(), corner_box.len());
        }
        assert_eq!(read_result_string(), "{\"deadlocked\":[[1,1]]}");
    }

    #[test]
    fn tiling_all_3_curated_stages_solve_with_exact_area_and_obstacles() {
        assert_eq!(TILING_STAGES.len(), 3);
        assert_eq!(TILING_STAGES[0].blocks.len(), 7);
        assert_eq!(TILING_STAGES[1].blocks.len(), 10);
        assert_eq!(TILING_STAGES[2].blocks.len(), 8);
        assert_eq!(TILING_STAGES[2].blocked.len(), 2);

        for (si, stage) in TILING_STAGES.iter().enumerate() {
            let block_area: usize = stage.blocks.iter().map(|b| b.base_cells().len()).sum();
            let playable = stage.rows * stage.cols - stage.blocked.len();
            assert_eq!(
                block_area, playable,
                "{}: area mismatch ({block_area} vs {playable})",
                stage.key
            );

            let steps = tiling_solve_stage(stage, 0, 0).unwrap_or_else(|| panic!("{}: must be solvable", stage.key));
            assert_eq!(steps.len(), stage.blocks.len());

            // Verify every step places strictly in-bounds, disjoint, avoiding all obstacle pegs.
            let blocked_mask = stage_blocked_mask(stage);
            let mut board_mask = blocked_mask;
            let mut seen_blocks = HashSet::new();
            for step in &steps {
                assert!(seen_blocks.insert(step.block_idx));
                let bt = stage.blocks[step.block_idx];
                let transformed = transform_block(bt, step.rotation, step.flipped);
                assert_eq!(transformed.len(), step.cells.len());
                for &(r, c) in &step.cells {
                    assert!(r < stage.rows && c < stage.cols);
                    let bit = 1u128 << (r * stage.cols + c);
                    assert_eq!(board_mask & bit, 0, "{}: overlap at ({r},{c})", stage.key);
                    board_mask |= bit;
                }
            }
            assert_eq!(board_mask, stage_full_mask(stage));

            // FFI hint from empty board returns status "ok".
            let _ = tiling_hint_json(si as u32, 0, 0, 0);
            let json = read_result_string();
            assert!(json.contains("\"status\":\"ok\""), "{}: {json}", stage.key);
        }

        // Placing a single isolated 1x1 hole on stage 0 (all blocks >= 3 cells) yields dead_end.
        let stage0 = &TILING_STAGES[0];
        // Occupy (0,1) and (1,0) trapping (0,0) as a 1-cell corner while placing block 6 (B, 4 cells).
        let bad_occ = (1u128 << 1) | (1u128 << 4) | (1u128 << 5) | (1u128 << 6);
        assert!(tiling_solve_stage(stage0, bad_occ, 1 << 6).is_none());

        let _ = tiling_stages_json();
        assert!(read_result_string().contains("\"tiling_pegged_demo\""));
    }

    #[test]
    fn memory_deck_pairing_determinism_and_sizes_hold() {
        for pairs in [6usize, 8, 12, 15] {
            let d1 = memory_generate_deck(pairs, 42);
            let d2 = memory_generate_deck(pairs, 42);
            let d3 = memory_generate_deck(pairs, 99);
            assert_eq!(d1, d2, "same seed must produce identical deck");
            assert_ne!(d1, d3, "different seeds should shuffle differently");
            assert_eq!(d1.len(), pairs * 2);

            let mut counts = vec![0usize; pairs];
            for &id in &d1 {
                counts[id as usize] += 1;
            }
            assert!(counts.iter().all(|&c| c == 2), "every totem must appear exactly twice");
        }

        let _ = memory_new_deck_json(6, 2026);
        let json = read_result_string();
        assert!(json.contains("\"pairs\":6"));
        assert!(json.contains("\"rows\":3,\"cols\":4"));
    }

    #[test]
    fn tiling_transform_round_trip_and_midgame_partial_hint() {
        let all_types = [
            BlockType::A,
            BlockType::B,
            BlockType::C,
            BlockType::D,
            BlockType::E,
            BlockType::F,
            BlockType::G,
            BlockType::H,
            BlockType::I,
            BlockType::J,
            BlockType::Filler,
        ];
        for bt in all_types {
            let mut base = bt.base_cells().to_vec();
            base.sort_unstable();
            let mut rot4 = transform_block(bt, 4, false);
            rot4.sort_unstable();
            assert_eq!(base, rot4, "{bt:?}: 4 rotations must restore base shape");
        }

        // Apply first 3 solver steps to Ch.3 Pegged stage, then ask FFI `tiling_hint_json`
        // for the 4th step from that live mid-game bitmask (verifying hi/lo 64-bit split).
        let stage = &TILING_STAGES[2];
        let full = tiling_solve_stage(stage, 0, 0).expect("pegged stage solvable");
        let mut occupied = 0u128;
        let mut placed_mask = 0u32;
        for step in &full[..3] {
            placed_mask |= 1u32 << step.block_idx;
            for &(r, c) in &step.cells {
                occupied |= 1u128 << (r * stage.cols + c);
            }
        }
        let occ_lo = (occupied & 0xFFFF_FFFF) as u32;
        let occ_hi = ((occupied >> 32) & 0xFFFF_FFFF) as u32;
        let _ = tiling_hint_json(2, occ_lo, occ_hi, placed_mask);
        let json = read_result_string();
        assert!(
            json.contains("\"status\":\"ok\""),
            "mid-game pegged hint failed: {json}"
        );
        assert!(json.contains("\"remaining\":5"), "expected 5 remaining blocks: {json}");

        // Occupying an obstacle peg cell must be rejected cleanly as dead_end.
        let (pr, pc) = stage.blocked[0];
        let peg_bit = 1u128 << (pr * stage.cols + pc);
        let _ = tiling_hint_json(2, (peg_bit & 0xFFFF_FFFF) as u32, (peg_bit >> 32) as u32, 0);
        assert!(read_result_string().contains("\"dead_end\""));
    }

    #[test]
    fn sokoban_2x2_cluster_freeze_and_midgame_bfs_hint() {
        // 2x2 cluster of boxes in an open room: mutually frozen on both axes!
        let cluster_spec = SokoLevelSpec {
            key: "test_2x2",
            name_zh: "方阵锁",
            name_en: "Cluster2x2",
            par_coef_num: 120,
            par_coef_den: 100,
            xsb: "######\n#    #\n# $$ #\n# $$ #\n#@...#\n#.   #\n######",
        };
        let lvl = parse_xsb(&cluster_spec).unwrap();
        let dead = sokoban_deadlocked_boxes(&lvl, &lvl.boxes);
        assert_eq!(dead.len(), 4, "all 4 boxes in off-goal 2x2 cluster are frozen");

        // Mid-game Intro 1 after walking Right to (3,3): optimal remaining is [Up, Left] (2 steps).
        let boxes = [2u8, 2u8];
        let code = unsafe { sokoban_hint_dir(0, 3, 3, boxes.as_ptr(), boxes.len()) };
        assert_eq!(code, Direction::Up.code());
        let json = read_result_string();
        assert!(json.contains("\"remaining_steps\":2"), "unexpected json: {json}");
        assert!(json.contains("\"dir\":\"up\""));
    }

    #[test]
    fn sudoku_9x9_midgame_hint_and_box_column_conflicts() {
        let spec = &SUDOKU_LEVELS[4]; // 9x9 Classic 1
        let clues = parse_sudoku_digits(spec.clues);
        let sol = parse_sudoku_digits(spec.solution);
        match sudoku_hint(spec.size, &clues) {
            SudokuHint::Hint { row, col, digit, .. } => {
                assert_eq!(digit, sol[row * 9 + col]);
            }
            other => panic!("expected 9x9 hint, got {other:?}"),
        }

        // Introduce a sub-box duplicate without row/col collision: (0,0) = 4 duplicates (1,2) = 4 in box 0.
        let mut bad = clues.clone();
        bad[0] = 4;
        let conflicts = sudoku_conflicts(spec.size, &bad);
        assert!(conflicts.contains(&0) && conflicts.contains(&11));
        assert_eq!(sudoku_hint(spec.size, &bad), SudokuHint::DeadEnd);
    }

    #[test]
    fn ffi_handles_out_of_range_indices_safely() {
        let _ = tiling_hint_json(99, 0, 0, 0);
        assert!(read_result_string().contains("\"dead_end\""));

        let empty = [];
        unsafe {
            let _ = sudoku_conflicts_json(99, empty.as_ptr(), 0);
            assert!(read_result_string().contains("\"valid\":false"));
            let _ = sudoku_hint_json(99, empty.as_ptr(), 0);
            assert!(read_result_string().contains("\"dead_end\""));
            let _ = sokoban_deadlocks_json(99, empty.as_ptr(), 0);
            assert!(read_result_string().contains("\"deadlocked\":[]"));
            let dir = sokoban_hint_dir(99, 0, 0, empty.as_ptr(), 0);
            assert_eq!(dir, -1);
        }
    }

    fn parse_parity_block_type(code: &str) -> BlockType {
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

    fn parse_parity_coords_usize(raw: &str) -> Vec<(usize, usize)> {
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

    fn parse_parity_coords_i8(raw: &str) -> Vec<(i8, i8)> {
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

    #[test]
    fn cross_platform_differential_parity_cases_match_golden_contract() {
        const FIXTURES: &str = include_str!("../../../benchmarks/parity-cases.tsv");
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
                    let size = SudokuSize::from_dim(dim).expect("supported sudoku dim");
                    let clues = parse_sudoku_digits(cols[2]);
                    let expected = parse_sudoku_digits(cols[3]);
                    assert_eq!(
                        sudoku_count_solutions_capped(size, &clues, 2),
                        1,
                        "wasm sudoku parity: puzzle must have unique solution"
                    );
                    assert_eq!(
                        sudoku_solve(size, &clues).as_deref(),
                        Some(expected.as_slice()),
                        "wasm sudoku parity: solved grid diverged"
                    );
                }
                "SOKO_DEADLOCK" => {
                    counts.1 += 1;
                    let name = cols[1];
                    let xsb = cols[2].replace("\\n", "\n");
                    let expected = parse_parity_coords_usize(cols[3]);
                    let spec = SokoLevelSpec {
                        key: "parity",
                        name_zh: "parity",
                        name_en: "parity",
                        par_coef_num: 120,
                        par_coef_den: 100,
                        xsb: Box::leak(xsb.into_boxed_str()),
                    };
                    let lvl = parse_xsb(&spec).expect("parity sokoban XSB must parse");
                    assert_eq!(
                        sokoban_deadlocked_boxes(&lvl, &lvl.boxes),
                        expected,
                        "wasm sokoban deadlock parity diverged on '{name}'"
                    );
                }
                "TILING_TRANSFORM" => {
                    counts.2 += 1;
                    let bt = parse_parity_block_type(cols[1]);
                    let rot: u8 = cols[2].parse().expect("rotation u8");
                    let flipped: bool = cols[3].parse().expect("flipped bool");
                    let expected = parse_parity_coords_i8(cols[4]);
                    let mut actual = transform_block(bt, rot, flipped);
                    actual.sort_unstable();
                    assert_eq!(
                        actual, expected,
                        "wasm tiling transform parity diverged on {bt:?} rot={rot} flip={flipped}"
                    );
                }
                "TILING_STAGE" => {
                    counts.3 += 1;
                    let key = cols[1];
                    let rows: usize = cols[2].parse().expect("rows");
                    let stage_cols: usize = cols[3].parse().expect("cols");
                    let blocked = parse_parity_coords_usize(cols[4]);
                    let blocks: Vec<BlockType> = cols[5].split(',').map(parse_parity_block_type).collect();
                    let stage = TilingStageSpec {
                        key: "parity",
                        name_zh: "parity",
                        name_en: "parity",
                        rows,
                        cols: stage_cols,
                        blocked: Box::leak(blocked.into_boxed_slice()),
                        blocks: Box::leak(blocks.into_boxed_slice()),
                    };
                    let steps = tiling_solve_stage(&stage, 0, 0)
                        .unwrap_or_else(|| panic!("wasm parity stage {key} must solve"));
                    assert_eq!(steps.len(), stage.blocks.len(), "stage {key} placement count");
                }
                other => panic!("unknown parity fixture record kind: {other}"),
            }
        }

        assert!(counts.0 >= 6, "expected >= 6 SUDOKU parity fixtures");
        assert!(counts.1 >= 5, "expected >= 5 SOKO_DEADLOCK parity fixtures");
        assert!(counts.2 >= 8, "expected >= 8 TILING_TRANSFORM parity fixtures");
        assert!(counts.3 >= 3, "expected >= 3 TILING_STAGE parity fixtures");
    }
}
