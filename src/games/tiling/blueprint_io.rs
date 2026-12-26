// Tiling Silhouette Blueprint Editor: custom blueprint schema, versioned JSON
// persistence, fast bounded exact-solvability verification, and pure editor
// grid state.
//
// File and directory helpers ALWAYS accept explicit `&Path` arguments and NEVER
// hardcode user home/config directories so tests remain 100% isolated.
// Strictly UI-independent: zero UI layer dependencies.

#![allow(dead_code)] // Wave 1 engine API consumed by Wave 2 UI

use std::error::Error;
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::core::Language;

use super::block::{Block, BlockType};
use super::board::{Board, BoardPos};
use super::creative::CreativePattern;
use super::solver::{SolveOutcome, Solver};

/// Current schema version for serialized [`CustomBlueprint`] JSON files.
pub const BLUEPRINT_SCHEMA_VERSION: u32 = 1;

/// Blueprint board row count (fixed 6×11 tiling grid).
pub const BLUEPRINT_ROWS: usize = 6;

/// Blueprint board column count (fixed 6×11 tiling grid).
pub const BLUEPRINT_COLS: usize = 11;

/// Maximum Unicode scalar value length allowed for [`CustomBlueprint::name`].
pub const BLUEPRINT_MAX_NAME_CHARS: usize = 48;

/// Maximum Unicode scalar value length retained for [`CustomBlueprint::author_note`].
pub const BLUEPRINT_MAX_NOTE_CHARS: usize = 120;

/// Minimum target cells required for exact wooden-piece blueprint verification.
pub const BLUEPRINT_MIN_EXACT_CELLS: usize = 3;

/// Cooperative wall-clock budget for live exact-solvability verification so the
/// editor NEVER freezes the UI even on pathological unsolvable silhouettes.
const VERIFY_TIME_BUDGET: Duration = Duration::from_millis(80);

/// Monotonic sequence counter for atomic temporary file names.
static TMP_FILE_SEQ: AtomicU64 = AtomicU64::new(0);

fn default_schema_version() -> u32 {
    BLUEPRINT_SCHEMA_VERSION
}

/// Errors produced when validating, serializing, importing, or exporting a
/// [`CustomBlueprint`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BlueprintError {
    Io(String),
    InvalidJson(String),
    UnsupportedVersion { found: u32, supported: u32 },
    EmptyBlueprint,
    OutOfBounds { row: usize, col: usize },
    InvalidName(String),
}

impl fmt::Display for BlueprintError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            BlueprintError::Io(msg) => write!(f, "blueprint I/O error: {msg}"),
            BlueprintError::InvalidJson(msg) => write!(f, "invalid blueprint JSON: {msg}"),
            BlueprintError::UnsupportedVersion { found, supported } => {
                write!(
                    f,
                    "unsupported blueprint schema version {found} (max supported {supported})"
                )
            }
            BlueprintError::EmptyBlueprint => write!(f, "blueprint must contain at least one target cell"),
            BlueprintError::OutOfBounds { row, col } => {
                write!(
                    f,
                    "blueprint cell ({row}, {col}) is outside the {BLUEPRINT_ROWS}x{BLUEPRINT_COLS} grid"
                )
            }
            BlueprintError::InvalidName(msg) => write!(f, "invalid blueprint name: {msg}"),
        }
    }
}

impl Error for BlueprintError {}

impl From<std::io::Error> for BlueprintError {
    fn from(err: std::io::Error) -> Self {
        BlueprintError::Io(err.to_string())
    }
}

/// User-authored 6×11 wooden silhouette blueprint with versioned JSON schema.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CustomBlueprint {
    #[serde(default = "default_schema_version")]
    pub schema_version: u32,
    pub name: String,
    #[serde(default)]
    pub author_note: String,
    pub cells: Vec<(usize, usize)>,
}

fn validate_and_normalize_name(raw: &str) -> Result<String, BlueprintError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(BlueprintError::InvalidName(
            "name must not be empty or whitespace".to_string(),
        ));
    }
    if trimmed.chars().any(|c| c.is_control()) {
        return Err(BlueprintError::InvalidName(
            "name must not contain control characters".to_string(),
        ));
    }
    if trimmed.chars().count() > BLUEPRINT_MAX_NAME_CHARS {
        return Err(BlueprintError::InvalidName(format!(
            "name exceeds maximum length of {BLUEPRINT_MAX_NAME_CHARS} characters"
        )));
    }
    Ok(trimmed.to_string())
}

fn normalize_author_note(raw: &str) -> String {
    raw.trim()
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .take(BLUEPRINT_MAX_NOTE_CHARS)
        .collect::<String>()
        .trim()
        .to_string()
}

fn validate_and_normalize_cells(mut cells: Vec<(usize, usize)>) -> Result<Vec<(usize, usize)>, BlueprintError> {
    for &(row, col) in &cells {
        if row >= BLUEPRINT_ROWS || col >= BLUEPRINT_COLS {
            return Err(BlueprintError::OutOfBounds { row, col });
        }
    }
    cells.sort_unstable();
    cells.dedup();
    if cells.is_empty() {
        return Err(BlueprintError::EmptyBlueprint);
    }
    Ok(cells)
}

fn is_windows_reserved_stem(lower_ascii: &str) -> bool {
    matches!(
        lower_ascii,
        "con"
            | "prn"
            | "aux"
            | "nul"
            | "com1"
            | "com2"
            | "com3"
            | "com4"
            | "com5"
            | "com6"
            | "com7"
            | "com8"
            | "com9"
            | "lpt1"
            | "lpt2"
            | "lpt3"
            | "lpt4"
            | "lpt5"
            | "lpt6"
            | "lpt7"
            | "lpt8"
            | "lpt9"
    )
}

impl CustomBlueprint {
    /// Constructs a validated, sorted, deduplicated [`CustomBlueprint`].
    pub fn new(name: impl Into<String>, cells: Vec<(usize, usize)>) -> Result<Self, BlueprintError> {
        let name = validate_and_normalize_name(&name.into())?;
        let cells = validate_and_normalize_cells(cells)?;
        Ok(Self {
            schema_version: BLUEPRINT_SCHEMA_VERSION,
            name,
            author_note: String::new(),
            cells,
        })
    }

    /// Attaches an optional short author note (trimmed, max 120 characters).
    pub fn with_author_note(mut self, note: impl Into<String>) -> Self {
        self.author_note = normalize_author_note(&note.into());
        self
    }

    /// Validates this blueprint and returns a canonicalized copy ready for export.
    fn validated_clone(&self) -> Result<Self, BlueprintError> {
        if self.schema_version > BLUEPRINT_SCHEMA_VERSION {
            return Err(BlueprintError::UnsupportedVersion {
                found: self.schema_version,
                supported: BLUEPRINT_SCHEMA_VERSION,
            });
        }
        let name = validate_and_normalize_name(&self.name)?;
        let cells = validate_and_normalize_cells(self.cells.clone())?;
        let author_note = normalize_author_note(&self.author_note);
        Ok(Self {
            schema_version: BLUEPRINT_SCHEMA_VERSION,
            name,
            author_note,
            cells,
        })
    }

    /// Serializes the blueprint into pretty-printed, versioned JSON.
    pub fn to_json_pretty(&self) -> Result<String, BlueprintError> {
        let canonical = self.validated_clone()?;
        serde_json::to_string_pretty(&canonical).map_err(|e| BlueprintError::InvalidJson(e.to_string()))
    }

    /// Parses and validates a [`CustomBlueprint`] from raw JSON text.
    ///
    /// Probes `schema_version` before full deserialization so future schemas
    /// (`> BLUEPRINT_SCHEMA_VERSION`) always fail with [`BlueprintError::UnsupportedVersion`].
    pub fn from_json(raw: &str) -> Result<Self, BlueprintError> {
        let clean = raw.strip_prefix('\u{feff}').unwrap_or(raw);
        let value: serde_json::Value =
            serde_json::from_str(clean).map_err(|e| BlueprintError::InvalidJson(e.to_string()))?;

        if let Some(ver_val) = value.get("schema_version") {
            if let Some(ver) = ver_val.as_u64() {
                if ver > u64::from(BLUEPRINT_SCHEMA_VERSION) {
                    return Err(BlueprintError::UnsupportedVersion {
                        found: ver.min(u64::from(u32::MAX)) as u32,
                        supported: BLUEPRINT_SCHEMA_VERSION,
                    });
                }
            }
        }

        let parsed: CustomBlueprint =
            serde_json::from_value(value).map_err(|e| BlueprintError::InvalidJson(e.to_string()))?;

        if parsed.schema_version > BLUEPRINT_SCHEMA_VERSION {
            return Err(BlueprintError::UnsupportedVersion {
                found: parsed.schema_version,
                supported: BLUEPRINT_SCHEMA_VERSION,
            });
        }

        let name = validate_and_normalize_name(&parsed.name)?;
        let cells = validate_and_normalize_cells(parsed.cells)?;
        let author_note = normalize_author_note(&parsed.author_note);

        Ok(Self {
            schema_version: BLUEPRINT_SCHEMA_VERSION,
            name,
            author_note,
            cells,
        })
    }

    /// Produces a safe UTF-8 filename stem derived from `self.name`.
    ///
    /// Guarantees: non-empty, never contains `/`, `\`, `.` (hence never `..`),
    /// null bytes, or control characters, and avoids Windows reserved device stems.
    pub fn slug(&self) -> String {
        let mut out = String::new();
        let mut last_was_sep = false;

        for ch in self.name.trim().chars() {
            if out.chars().count() >= BLUEPRINT_MAX_NAME_CHARS {
                break;
            }
            if ch.is_ascii_alphanumeric() {
                out.push(ch.to_ascii_lowercase());
                last_was_sep = false;
            } else if !ch.is_ascii() && ch.is_alphanumeric() {
                out.push(ch);
                last_was_sep = false;
            } else if ch == '_' {
                if !out.is_empty() && !last_was_sep {
                    out.push('_');
                    last_was_sep = true;
                }
            } else if !out.is_empty() && !last_was_sep {
                out.push('-');
                last_was_sep = true;
            }
        }

        let trimmed = out.trim_matches(|c| c == '-' || c == '_');
        if trimmed.is_empty() {
            return "blueprint".to_string();
        }
        if is_windows_reserved_stem(&trimmed.to_ascii_lowercase()) {
            return format!("bp-{trimmed}");
        }
        trimmed.to_string()
    }
}

/// Atomically writes `content` to `path` via a unique sibling temporary file
/// followed by `std::fs::rename`.
fn write_atomic(path: &Path, content: &str) -> Result<(), BlueprintError> {
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    fs::create_dir_all(parent)?;

    let seq = TMP_FILE_SEQ.fetch_add(1, Ordering::Relaxed);
    let stem = path.file_name().and_then(|s| s.to_str()).unwrap_or("blueprint");
    let tmp_name = format!(".{stem}.tmp-{}-{seq}", std::process::id());
    let tmp_path = parent.join(tmp_name);

    fs::write(&tmp_path, content)?;
    if let Err(err) = fs::rename(&tmp_path, path) {
        let _ = fs::remove_file(&tmp_path);
        return Err(BlueprintError::Io(err.to_string()));
    }
    Ok(())
}

/// Exports `bp` atomically to an explicit file path (`.json`).
pub fn export_blueprint_to_path(bp: &CustomBlueprint, path: &Path) -> Result<(), BlueprintError> {
    let json = bp.to_json_pretty()?;
    write_atomic(path, &json)
}

/// Exports `bp` atomically to `<dir>/<slug>.json`, creating `dir` if needed,
/// and returns the resulting file path.
pub fn export_blueprint_to_dir(bp: &CustomBlueprint, dir: &Path) -> Result<PathBuf, BlueprintError> {
    let json = bp.to_json_pretty()?;
    fs::create_dir_all(dir)?;
    let path = dir.join(format!("{}.json", bp.slug()));
    write_atomic(&path, &json)?;
    Ok(path)
}

/// Imports and validates a [`CustomBlueprint`] from an explicit file path.
pub fn import_blueprint_from_path(path: &Path) -> Result<CustomBlueprint, BlueprintError> {
    let raw = fs::read_to_string(path).map_err(|e| BlueprintError::Io(format!("{}: {e}", path.display())))?;
    CustomBlueprint::from_json(&raw)
}

/// Scans `dir` for `*.json` blueprint files in sorted path order.
/// Returns an empty `Vec` if `dir` does not exist or is not a directory.
pub fn discover_blueprints_in_dir(dir: &Path) -> Vec<(PathBuf, Result<CustomBlueprint, BlueprintError>)> {
    if !dir.exists() || !dir.is_dir() {
        return Vec::new();
    }
    let entries = match fs::read_dir(dir) {
        Ok(rd) => rd,
        Err(err) => return vec![(dir.to_path_buf(), Err(BlueprintError::Io(err.to_string())))],
    };

    let mut paths: Vec<PathBuf> = entries
        .filter_map(|entry| entry.ok().map(|e| e.path()))
        .filter(|path| {
            path.is_file()
                && path
                    .extension()
                    .and_then(|ext| ext.to_str())
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("json"))
        })
        .collect();
    paths.sort();

    paths
        .into_iter()
        .map(|path| {
            let res = import_blueprint_from_path(&path);
            (path, res)
        })
        .collect()
}

/// Result of fast exact-solvability verification on a user silhouette.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BlueprintVerifyStatus {
    /// Grid has been edited and not yet verified.
    Unchecked,
    /// Silhouette has fewer than 3 target cells.
    TooSmall,
    /// Exact subset tiling found using `piece_count` blocks from the 19-piece inventory.
    Solvable { piece_count: usize },
    /// No exact subset tiling found within the fast interactive budget; still
    /// playable as a Creative FreePlay silhouette overlay.
    CoverableByFreePlay,
    /// Proven no exact subset tiling exists with the 19-piece inventory; still
    /// playable as a Creative FreePlay silhouette guide.
    UnsolvableExact,
}

/// Computes the sizes of all 4-connected components of `true` cells in `grid`.
fn connected_component_sizes(grid: &[[bool; BLUEPRINT_COLS]; BLUEPRINT_ROWS]) -> Vec<usize> {
    let mut visited = [[false; BLUEPRINT_COLS]; BLUEPRINT_ROWS];
    let mut sizes = Vec::new();
    let mut stack = Vec::new();

    for r in 0..BLUEPRINT_ROWS {
        for c in 0..BLUEPRINT_COLS {
            if !grid[r][c] || visited[r][c] {
                continue;
            }
            visited[r][c] = true;
            stack.push((r, c));
            let mut size = 0usize;
            while let Some((cr, cc)) = stack.pop() {
                size += 1;
                if cr > 0 && grid[cr - 1][cc] && !visited[cr - 1][cc] {
                    visited[cr - 1][cc] = true;
                    stack.push((cr - 1, cc));
                }
                if cr + 1 < BLUEPRINT_ROWS && grid[cr + 1][cc] && !visited[cr + 1][cc] {
                    visited[cr + 1][cc] = true;
                    stack.push((cr + 1, cc));
                }
                if cc > 0 && grid[cr][cc - 1] && !visited[cr][cc - 1] {
                    visited[cr][cc - 1] = true;
                    stack.push((cr, cc - 1));
                }
                if cc + 1 < BLUEPRINT_COLS && grid[cr][cc + 1] && !visited[cr][cc + 1] {
                    visited[cr][cc + 1] = true;
                    stack.push((cr, cc + 1));
                }
            }
            sizes.push(size);
        }
    }
    sizes
}

fn has_adjacent_pair(cells: &[(usize, usize)]) -> bool {
    for i in 0..cells.len() {
        for j in (i + 1)..cells.len() {
            let dr = cells[i].0.abs_diff(cells[j].0);
            let dc = cells[i].1.abs_diff(cells[j].1);
            if dr + dc == 1 {
                return true;
            }
        }
    }
    false
}

/// Verifies whether `cells` can be tiled EXACTLY by a subset of the standard
/// 19-piece wooden inventory within a fast interactive budget (< 150ms).
///
/// Combines instant structural feasibility proofs (4-connected component counts
/// and `Solver::constrainedness_analysis` dead-cell checks) with a
/// cooperatively time-bounded `Solver::solve_cancellable` search.
pub fn verify_blueprint_exact_solvability(cells: &[(usize, usize)]) -> BlueprintVerifyStatus {
    verify_blueprint_exact_solvability_with_budget(cells, VERIFY_TIME_BUDGET)
}

fn verify_blueprint_exact_solvability_with_budget(cells: &[(usize, usize)], budget: Duration) -> BlueprintVerifyStatus {
    let mut grid = [[false; BLUEPRINT_COLS]; BLUEPRINT_ROWS];
    let mut unique_count = 0usize;

    for &(r, c) in cells {
        if r >= BLUEPRINT_ROWS || c >= BLUEPRINT_COLS {
            return BlueprintVerifyStatus::UnsolvableExact;
        }
        if !grid[r][c] {
            grid[r][c] = true;
            unique_count += 1;
        }
    }

    if unique_count < BLUEPRINT_MIN_EXACT_CELLS {
        return BlueprintVerifyStatus::TooSmall;
    }

    // Mathematical component feasibility check:
    // Every piece is 4-connected, and the 19-piece inventory contains only ONE
    // 1-cell block (`Filler`) and ONE 2-cell block (`I`). Therefore:
    // - At most 1 connected component may have size 1 (requires `Filler`).
    // - At most 1 connected component may have size 2 (requires `I`, since two
    //   1-cell pieces do not exist).
    let comp_sizes = connected_component_sizes(&grid);
    let isolated_singles = comp_sizes.iter().filter(|&&sz| sz == 1).count();
    let isolated_pairs = comp_sizes.iter().filter(|&&sz| sz == 2).count();
    if isolated_singles > 1 || isolated_pairs > 1 {
        return BlueprintVerifyStatus::UnsolvableExact;
    }

    let mut non_selected = Vec::with_capacity(BLUEPRINT_ROWS * BLUEPRINT_COLS - unique_count);
    for (r, row) in grid.iter().enumerate() {
        for (c, &selected) in row.iter().enumerate() {
            if !selected {
                non_selected.push((r, c));
            }
        }
    }

    let mut board = Board::with_obstacles(BLUEPRINT_COLS, &non_selected);
    let full_inventory: Vec<(usize, Block)> = Block::create_inventory().into_iter().enumerate().collect();
    let non_filler: Vec<(usize, Block)> = full_inventory
        .iter()
        .filter(|(_, b)| b.block_type != BlockType::Filler)
        .cloned()
        .collect();

    // Fast dead-cell check (< 0.5ms): any selected cell with zero covering
    // placements among the 18 non-Filler pieces MUST be covered by the single
    // 1x1 `Filler` piece. Two or more such cells prove unsolvability immediately.
    let report_no_filler = Solver::constrainedness_analysis(&board, &non_filler);
    let forced_filler_cells: Vec<(usize, usize)> = report_no_filler
        .cell_coverage
        .iter()
        .filter_map(|&(r, c, count)| (grid[r][c] && count == 0).then_some((r, c)))
        .collect();
    if forced_filler_cells.len() > 1 {
        return BlueprintVerifyStatus::UnsolvableExact;
    }

    // Similarly, pieces of size >= 3 cannot cover cells that require `I` (2) or
    // `Filler` (1). Together `I` + `Filler` cover at most 3 cells, and covering
    // 3 such cells requires at least one orthogonally adjacent pair for `I`.
    let large_pieces: Vec<(usize, Block)> = non_filler.iter().filter(|(_, b)| b.cells.len() >= 3).cloned().collect();
    let report_large = Solver::constrainedness_analysis(&board, &large_pieces);
    let forced_small_cells: Vec<(usize, usize)> = report_large
        .cell_coverage
        .iter()
        .filter_map(|&(r, c, count)| (grid[r][c] && count == 0).then_some((r, c)))
        .collect();
    if forced_small_cells.len() > 3 || (forced_small_cells.len() == 3 && !has_adjacent_pair(&forced_small_cells)) {
        return BlueprintVerifyStatus::UnsolvableExact;
    }

    // If exactly one cell forces `Filler`, lock `Filler` there before DFS to
    // eliminate its branching factor across the entire search tree.
    let (prefilled_pieces, search_blocks) = if forced_filler_cells.len() == 1 {
        let (fr, fc) = forced_filler_cells[0];
        let filler_id = full_inventory
            .iter()
            .find(|(_, b)| b.block_type == BlockType::Filler)
            .map(|(id, _)| *id)
            .unwrap_or(99);
        let placed = board.try_place(filler_id, &Block::new(BlockType::Filler), BoardPos { row: fr, col: fc });
        debug_assert!(placed, "forced filler cell must be valid and empty");
        (1usize, non_filler)
    } else {
        (0usize, full_inventory)
    };

    if budget.is_zero() {
        return BlueprintVerifyStatus::CoverableByFreePlay;
    }

    let cancel = Arc::new(AtomicBool::new(false));
    let done = Arc::new((Mutex::new(false), Condvar::new()));

    let cancel_watchdog = Arc::clone(&cancel);
    let done_watchdog = Arc::clone(&done);
    let watchdog = std::thread::spawn(move || {
        let (lock, cvar) = &*done_watchdog;
        let guard = lock.lock().unwrap_or_else(|e| e.into_inner());
        let (guard, _timeout) = cvar
            .wait_timeout_while(guard, budget, |finished| !*finished)
            .unwrap_or_else(|e| e.into_inner());
        if !*guard {
            cancel_watchdog.store(true, Ordering::Relaxed);
        }
    });

    let outcome = Solver::solve_cancellable(&board, &search_blocks, &cancel);

    {
        let (lock, cvar) = &*done;
        let mut finished = lock.lock().unwrap_or_else(|e| e.into_inner());
        *finished = true;
        cvar.notify_one();
    }
    let _ = watchdog.join();

    match outcome {
        SolveOutcome::Found(solution) => BlueprintVerifyStatus::Solvable {
            piece_count: solution.len() + prefilled_pieces,
        },
        SolveOutcome::NoSolution => BlueprintVerifyStatus::UnsolvableExact,
        SolveOutcome::Cancelled => BlueprintVerifyStatus::CoverableByFreePlay,
    }
}

/// Pure, UI-independent state model for the interactive 6×11 Silhouette
/// Blueprint Editor.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BlueprintEditorState {
    pub grid: [[bool; BLUEPRINT_COLS]; BLUEPRINT_ROWS],
    pub name: String,
    pub verify_status: BlueprintVerifyStatus,
    pub status_message: Option<String>,
}

impl BlueprintEditorState {
    /// Creates an empty 6×11 editor grid.
    pub fn new() -> Self {
        Self {
            grid: [[false; BLUEPRINT_COLS]; BLUEPRINT_ROWS],
            name: String::new(),
            verify_status: BlueprintVerifyStatus::Unchecked,
            status_message: None,
        }
    }

    /// Toggles cell `(r, c)` if within `0..6 × 0..11`, resetting verification status.
    pub fn toggle_cell(&mut self, r: usize, c: usize) {
        if r < BLUEPRINT_ROWS && c < BLUEPRINT_COLS {
            self.grid[r][c] = !self.grid[r][c];
            self.verify_status = BlueprintVerifyStatus::Unchecked;
            self.status_message = None;
        }
    }

    /// Sets cell `(r, c)` to `on` if within `0..6 × 0..11`, resetting verification
    /// status when the cell changes.
    pub fn set_cell(&mut self, r: usize, c: usize, on: bool) {
        if r < BLUEPRINT_ROWS && c < BLUEPRINT_COLS && self.grid[r][c] != on {
            self.grid[r][c] = on;
            self.verify_status = BlueprintVerifyStatus::Unchecked;
            self.status_message = None;
        }
    }

    /// Clears all cells on the editor grid and resets verification status.
    pub fn clear(&mut self) {
        self.grid = [[false; BLUEPRINT_COLS]; BLUEPRINT_ROWS];
        self.verify_status = BlueprintVerifyStatus::Unchecked;
        self.status_message = None;
    }

    /// Loads an existing [`CustomBlueprint`] into the editor grid and name field.
    pub fn load_from_blueprint(&mut self, bp: &CustomBlueprint) {
        self.grid = [[false; BLUEPRINT_COLS]; BLUEPRINT_ROWS];
        for &(r, c) in &bp.cells {
            if r < BLUEPRINT_ROWS && c < BLUEPRINT_COLS {
                self.grid[r][c] = true;
            }
        }
        self.name = bp.name.clone();
        self.verify_status = BlueprintVerifyStatus::Unchecked;
        self.status_message = None;
    }

    /// Loads one of the built-in [`CreativePattern`] templates into the editor
    /// so the player can inspect or remix it.
    pub fn load_from_creative(&mut self, pattern: CreativePattern) {
        self.grid = [[false; BLUEPRINT_COLS]; BLUEPRINT_ROWS];
        for (r, c) in pattern.target_cells() {
            if r < BLUEPRINT_ROWS && c < BLUEPRINT_COLS {
                self.grid[r][c] = true;
            }
        }
        self.name = pattern.name(&Language::English).to_string();
        self.verify_status = BlueprintVerifyStatus::Unchecked;
        self.status_message = None;
    }

    /// Returns all active `(row, col)` cells in sorted row-major order.
    pub fn selected_cells(&self) -> Vec<(usize, usize)> {
        let mut cells = Vec::new();
        for (r, row) in self.grid.iter().enumerate() {
            for (c, &on) in row.iter().enumerate() {
                if on {
                    cells.push((r, c));
                }
            }
        }
        cells
    }

    /// Returns the total number of active cells currently toggled on.
    pub fn cell_count(&self) -> usize {
        self.grid.iter().flat_map(|row| row.iter()).filter(|&&on| on).count()
    }

    /// Converts the current editor state into a validated [`CustomBlueprint`],
    /// falling back to `default_name` when `self.name` is empty/whitespace.
    pub fn to_blueprint(&self, default_name: &str) -> Result<CustomBlueprint, BlueprintError> {
        let effective_name = if self.name.trim().is_empty() {
            default_name
        } else {
            &self.name
        };
        CustomBlueprint::new(effective_name, self.selected_cells())
    }

    /// Runs fast exact-solvability verification on the current grid, stores
    /// the result in `self.verify_status`, and returns it.
    pub fn verify_now(&mut self) -> BlueprintVerifyStatus {
        let cells = self.selected_cells();
        let status = verify_blueprint_exact_solvability(&cells);
        self.verify_status = status.clone();
        status
    }
}

impl Default for BlueprintEditorState {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;

    struct TempDir(PathBuf);

    static TEST_DIR_SEQ: AtomicU64 = AtomicU64::new(0);

    impl TempDir {
        fn new(label: &str) -> Self {
            let seq = TEST_DIR_SEQ.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir().join(format!("lwp-blueprint-{label}-{}-{seq}", std::process::id()));
            let _ = fs::remove_dir_all(&path);
            fs::create_dir_all(&path).expect("create isolated temp dir");
            Self(path)
        }

        fn path(&self) -> &Path {
            &self.0
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn rect_cells(r0: usize, c0: usize, height: usize, width: usize) -> Vec<(usize, usize)> {
        let mut out = Vec::with_capacity(height * width);
        for r in r0..(r0 + height) {
            for c in c0..(c0 + width) {
                out.push((r, c));
            }
        }
        out
    }

    #[test]
    fn custom_blueprint_new_sorts_dedups_trims_and_validates() {
        let bp =
            CustomBlueprint::new("  Workshop Frame  ", vec![(2, 3), (0, 1), (2, 3), (0, 0)]).expect("valid blueprint");
        assert_eq!(bp.schema_version, BLUEPRINT_SCHEMA_VERSION);
        assert_eq!(bp.name, "Workshop Frame");
        assert_eq!(bp.cells, vec![(0, 0), (0, 1), (2, 3)]);
        assert!(bp.author_note.is_empty());

        // Empty cells rejected.
        assert_eq!(
            CustomBlueprint::new("Empty", vec![]),
            Err(BlueprintError::EmptyBlueprint)
        );

        // Out-of-bounds rejected.
        assert_eq!(
            CustomBlueprint::new("OOB Row", vec![(6, 0)]),
            Err(BlueprintError::OutOfBounds { row: 6, col: 0 })
        );
        assert_eq!(
            CustomBlueprint::new("OOB Col", vec![(0, 11)]),
            Err(BlueprintError::OutOfBounds { row: 0, col: 11 })
        );

        // Blank, control-char, and overly long names rejected.
        assert!(matches!(
            CustomBlueprint::new("   ", vec![(0, 0)]),
            Err(BlueprintError::InvalidName(_))
        ));
        assert!(matches!(
            CustomBlueprint::new("Bad\nName", vec![(0, 0)]),
            Err(BlueprintError::InvalidName(_))
        ));
        let long_name = "木".repeat(BLUEPRINT_MAX_NAME_CHARS + 1);
        assert!(matches!(
            CustomBlueprint::new(long_name, vec![(0, 0)]),
            Err(BlueprintError::InvalidName(_))
        ));
        let exact_max_name = "木".repeat(BLUEPRINT_MAX_NAME_CHARS);
        assert!(CustomBlueprint::new(exact_max_name, vec![(0, 0)]).is_ok());
    }

    #[test]
    fn json_round_trip_version_guard_and_validation() {
        let bp = CustomBlueprint::new("木屋剪影", rect_cells(1, 2, 3, 4))
            .expect("valid blueprint")
            .with_author_note("  Carved cabin silhouette  ");
        assert_eq!(bp.author_note, "Carved cabin silhouette");

        let json = bp.to_json_pretty().expect("serialize pretty json");
        let parsed = CustomBlueprint::from_json(&json).expect("deserialize json");
        assert_eq!(parsed, bp);

        // Missing schema_version defaults cleanly to v1.
        let legacy = r#"{"name":"Legacy","cells":[[1,1],[0,0],[1,1]]}"#;
        let parsed_legacy = CustomBlueprint::from_json(legacy).expect("default schema_version");
        assert_eq!(parsed_legacy.schema_version, BLUEPRINT_SCHEMA_VERSION);
        assert_eq!(parsed_legacy.cells, vec![(0, 0), (1, 1)]);

        // Future schema version (> 1) rejected with UnsupportedVersion even if body differs.
        let future = r#"{"schema_version":2,"name":"Future","unknown_new_field":true}"#;
        assert_eq!(
            CustomBlueprint::from_json(future),
            Err(BlueprintError::UnsupportedVersion { found: 2, supported: 1 })
        );

        // Invalid JSON rejected.
        assert!(matches!(
            CustomBlueprint::from_json("{not valid json"),
            Err(BlueprintError::InvalidJson(_))
        ));

        // Empty cells, out-of-bounds, and empty name rejected from JSON.
        assert_eq!(
            CustomBlueprint::from_json(r#"{"schema_version":1,"name":"NoCells","cells":[]}"#),
            Err(BlueprintError::EmptyBlueprint)
        );
        assert_eq!(
            CustomBlueprint::from_json(r#"{"schema_version":1,"name":"OOB","cells":[[5,11]]}"#),
            Err(BlueprintError::OutOfBounds { row: 5, col: 11 })
        );
        assert!(matches!(
            CustomBlueprint::from_json(r#"{"schema_version":1,"name":"   ","cells":[[0,0]]}"#),
            Err(BlueprintError::InvalidName(_))
        ));

        // Overlong author_note clamped cleanly to 120 chars on parse.
        let long_note = "a".repeat(200);
        let with_long_note = serde_json::json!({
            "schema_version": 1,
            "name": "Noted",
            "author_note": long_note,
            "cells": [[0, 0], [0, 1], [0, 2]]
        })
        .to_string();
        let parsed_note = CustomBlueprint::from_json(&with_long_note).expect("parse with long note");
        assert_eq!(parsed_note.author_note.chars().count(), BLUEPRINT_MAX_NOTE_CHARS);
    }

    #[test]
    fn slug_is_safe_for_filenames_across_ascii_utf8_and_traversal_inputs() {
        let cases = [
            ("My Little Cat!", "my-little-cat"),
            ("工坊小屋", "工坊小屋"),
            ("../etc/passwd", "etc-passwd"),
            ("a/b\\c..d", "a-b-c-d"),
            ("...", "blueprint"),
            ("CON", "bp-con"),
        ];
        for (input, expected) in cases {
            let bp = CustomBlueprint::new(input, vec![(0, 0), (0, 1), (0, 2)]).expect("valid name");
            let slug = bp.slug();
            assert_eq!(slug, expected, "unexpected slug for '{input}'");
            assert!(!slug.is_empty());
            assert!(!slug.contains('/'));
            assert!(!slug.contains('\\'));
            assert!(!slug.contains(".."));
            assert!(!slug.contains('.'));
        }
    }

    #[test]
    fn atomic_export_import_and_discover_blueprints_in_isolated_temp_dir() {
        let dir = TempDir::new("io");
        let missing_dir = dir.path().join("does-not-exist");
        assert!(
            discover_blueprints_in_dir(&missing_dir).is_empty(),
            "non-existent directory must return empty Vec"
        );

        let bp_a = CustomBlueprint::new("Alpha Frame", rect_cells(0, 0, 2, 6)).expect("bp_a");
        let bp_b = CustomBlueprint::new("工坊星形", vec![(0, 0), (0, 1), (0, 2), (1, 1)]).expect("bp_b");

        // Export via dir helper.
        let saved_a = export_blueprint_to_dir(&bp_a, dir.path()).expect("export bp_a");
        assert_eq!(saved_a, dir.path().join("alpha-frame.json"));
        assert_eq!(import_blueprint_from_path(&saved_a).expect("import bp_a"), bp_a);

        // Export via explicit path helper (including overwrite atomicity).
        let explicit_b = dir.path().join("beta.json");
        export_blueprint_to_path(&bp_b, &explicit_b).expect("export bp_b");
        let bp_b_v2 = bp_b.clone().with_author_note("updated");
        export_blueprint_to_path(&bp_b_v2, &explicit_b).expect("atomic overwrite bp_b");
        assert_eq!(import_blueprint_from_path(&explicit_b).expect("import bp_b"), bp_b_v2);

        // Add a corrupt .json file and a non-json file to verify discovery behavior.
        let corrupt_path = dir.path().join("zzz_corrupt.json");
        fs::write(&corrupt_path, "{broken").expect("write corrupt");
        fs::write(dir.path().join("readme.txt"), "ignored").expect("write txt");

        // No leftover atomic temp files remain.
        let tmp_count = fs::read_dir(dir.path())
            .expect("read dir")
            .filter_map(|e| e.ok())
            .filter(|e| e.file_name().to_string_lossy().contains(".tmp-"))
            .count();
        assert_eq!(tmp_count, 0, "atomic writes must leave zero temp files");

        let discovered = discover_blueprints_in_dir(dir.path());
        assert_eq!(discovered.len(), 3, "should discover only the 3 *.json files");
        // Results are sorted by path.
        assert!(discovered[0].0 < discovered[1].0 && discovered[1].0 < discovered[2].0);
        assert_eq!(discovered[0].1, Ok(bp_a));
        assert_eq!(discovered[1].1, Ok(bp_b_v2));
        assert!(matches!(discovered[2].1, Err(BlueprintError::InvalidJson(_))));
    }

    #[test]
    fn verify_blueprint_solvable_shapes_too_small_and_unsolvable_dead_cells() {
        // 1. TooSmall: empty, 1 cell, 2 cells, and duplicate-inflated 2 cells.
        assert_eq!(verify_blueprint_exact_solvability(&[]), BlueprintVerifyStatus::TooSmall);
        assert_eq!(
            verify_blueprint_exact_solvability(&[(0, 0)]),
            BlueprintVerifyStatus::TooSmall
        );
        assert_eq!(
            verify_blueprint_exact_solvability(&[(0, 0), (0, 1)]),
            BlueprintVerifyStatus::TooSmall
        );
        assert_eq!(
            verify_blueprint_exact_solvability(&[(0, 0), (0, 0), (0, 1)]),
            BlueprintVerifyStatus::TooSmall
        );

        // 2. Exact-tileable 3x4 wooden rectangle (12 cells).
        let rect_3x4 = rect_cells(1, 2, 3, 4);
        let t0 = Instant::now();
        let status_3x4 = verify_blueprint_exact_solvability(&rect_3x4);
        assert!(
            t0.elapsed() < Duration::from_millis(200),
            "3x4 verification took {:?}",
            t0.elapsed()
        );
        assert!(
            matches!(status_3x4, BlueprintVerifyStatus::Solvable { piece_count } if piece_count >= 3),
            "3x4 rectangle must be exact-solvable, got {status_3x4:?}"
        );

        // 3. Exact-tileable 2x6 wooden rectangle (12 cells).
        let rect_2x6 = rect_cells(0, 0, 2, 6);
        let status_2x6 = verify_blueprint_exact_solvability(&rect_2x6);
        assert!(
            matches!(status_2x6, BlueprintVerifyStatus::Solvable { piece_count } if piece_count >= 3),
            "2x6 rectangle must be exact-solvable, got {status_2x6:?}"
        );

        // 4. Exact-tileable L-shape (single D tromino = 3 cells -> piece_count == 1).
        let small_l = vec![(0, 0), (0, 1), (1, 0)];
        assert_eq!(
            verify_blueprint_exact_solvability(&small_l),
            BlueprintVerifyStatus::Solvable { piece_count: 1 }
        );

        // 5. Exact-tileable larger L-shape (2x4 stem + 2x2 foot = 12 cells).
        let mut big_l = rect_cells(0, 0, 4, 2);
        big_l.extend(rect_cells(2, 2, 2, 2));
        let status_big_l = verify_blueprint_exact_solvability(&big_l);
        assert!(
            matches!(status_big_l, BlueprintVerifyStatus::Solvable { piece_count } if piece_count >= 3),
            "large L-shape must be exact-solvable, got {status_big_l:?}"
        );

        // 6. Unsolvable: 3 isolated diagonal cells (need 3 Fillers, only 1 exists).
        let t_diag = Instant::now();
        let diag = vec![(0, 0), (2, 2), (4, 4)];
        assert_eq!(
            verify_blueprint_exact_solvability(&diag),
            BlueprintVerifyStatus::UnsolvableExact
        );
        assert!(
            t_diag.elapsed() < Duration::from_millis(50),
            "dead-cell diagonal should reject almost instantly, took {:?}",
            t_diag.elapsed()
        );

        // 7. Unsolvable: two disjoint 1x2 dominoes (only one I-2 and one Filler exist).
        let two_dominoes = vec![(0, 0), (0, 1), (5, 9), (5, 10)];
        assert_eq!(
            verify_blueprint_exact_solvability(&two_dominoes),
            BlueprintVerifyStatus::UnsolvableExact
        );

        // 8. Unsolvable connected-pair case: two disjoint '+' pentominoes (each requires Filler).
        let two_pluses = vec![
            (0, 1),
            (1, 0),
            (1, 1),
            (1, 2),
            (2, 1),
            (3, 9),
            (4, 8),
            (4, 9),
            (4, 10),
            (5, 9),
        ];
        let t_plus = Instant::now();
        assert_eq!(
            verify_blueprint_exact_solvability(&two_pluses),
            BlueprintVerifyStatus::UnsolvableExact
        );
        assert!(
            t_plus.elapsed() < Duration::from_millis(200),
            "two-plus verification took {:?}",
            t_plus.elapsed()
        );

        // 9. Forced single Filler cell: 2x2 square + 1 isolated cell (5 cells -> C + Filler = 2 pieces).
        let mut square_plus_dot = rect_cells(0, 0, 2, 2);
        square_plus_dot.push((5, 10));
        assert_eq!(
            verify_blueprint_exact_solvability(&square_plus_dot),
            BlueprintVerifyStatus::Solvable { piece_count: 2 }
        );

        // 10. Forced Filler consumed by isolated cell leaves '+' pentomino unsolvable without a 2nd Filler.
        let plus_plus_dot = vec![(0, 1), (1, 0), (1, 1), (1, 2), (2, 1), (5, 10)];
        assert_eq!(
            verify_blueprint_exact_solvability(&plus_plus_dot),
            BlueprintVerifyStatus::UnsolvableExact
        );

        // 11. Full 6x11 board (66 cells) verifies cleanly within interactive latency budget.
        let full_board = rect_cells(0, 0, BLUEPRINT_ROWS, BLUEPRINT_COLS);
        let t_full = Instant::now();
        let status_full = verify_blueprint_exact_solvability(&full_board);
        assert!(
            t_full.elapsed() < Duration::from_millis(200),
            "full 6x11 verification took {:?}",
            t_full.elapsed()
        );
        assert!(
            matches!(
                status_full,
                BlueprintVerifyStatus::Solvable { piece_count: 19 } | BlueprintVerifyStatus::CoverableByFreePlay
            ),
            "full 6x11 board must be solvable or bounded-freeplay, got {status_full:?}"
        );

        // 12. Budget-exhausted fallback returns CoverableByFreePlay deterministically.
        assert_eq!(
            verify_blueprint_exact_solvability_with_budget(&rect_3x4, Duration::ZERO),
            BlueprintVerifyStatus::CoverableByFreePlay
        );
    }

    #[test]
    fn verify_blueprint_respects_fast_latency_on_all_26_creative_silhouettes() {
        for pattern in CreativePattern::all() {
            let cells = pattern.target_cells();
            let started = Instant::now();
            let status = verify_blueprint_exact_solvability(&cells);
            let elapsed = started.elapsed();
            assert!(
                elapsed < Duration::from_millis(200),
                "creative pattern {pattern:?} verification took {elapsed:?} (> 200ms)"
            );
            assert!(
                !matches!(
                    status,
                    BlueprintVerifyStatus::Unchecked | BlueprintVerifyStatus::TooSmall
                ),
                "creative pattern {pattern:?} must produce a definite status, got {status:?}"
            );
        }
    }

    #[test]
    fn blueprint_editor_state_workflow_and_conversions() {
        let mut editor = BlueprintEditorState::new();
        assert_eq!(editor.cell_count(), 0);
        assert_eq!(editor.verify_status, BlueprintVerifyStatus::Unchecked);

        // Toggle & set cells, ignoring out-of-bounds safely.
        editor.toggle_cell(0, 0);
        editor.set_cell(0, 1, true);
        editor.set_cell(0, 2, true);
        editor.toggle_cell(99, 99);
        editor.set_cell(6, 11, true);
        assert_eq!(editor.cell_count(), 3);
        assert_eq!(editor.selected_cells(), vec![(0, 0), (0, 1), (0, 2)]);

        // Verify exact solvability (1x3 A-bar -> Solvable { piece_count: 1 }).
        let status = editor.verify_now();
        assert_eq!(status, BlueprintVerifyStatus::Solvable { piece_count: 1 });
        assert_eq!(editor.verify_status, status);

        // Editing any cell invalidates verify_status back to Unchecked.
        editor.toggle_cell(1, 0);
        assert_eq!(editor.verify_status, BlueprintVerifyStatus::Unchecked);
        assert_eq!(editor.cell_count(), 4);

        // to_blueprint uses default_name when editor.name is blank.
        let bp_default = editor.to_blueprint("My Custom").expect("default name blueprint");
        assert_eq!(bp_default.name, "My Custom");
        assert_eq!(bp_default.cells, vec![(0, 0), (0, 1), (0, 2), (1, 0)]);

        // to_blueprint prefers explicit editor.name.
        editor.name = "  Carved L  ".to_string();
        let bp_named = editor.to_blueprint("Fallback").expect("named blueprint");
        assert_eq!(bp_named.name, "Carved L");

        // Clear resets grid & verify status.
        editor.clear();
        assert_eq!(editor.cell_count(), 0);
        assert_eq!(editor.verify_status, BlueprintVerifyStatus::Unchecked);
        assert_eq!(editor.to_blueprint("Fallback"), Err(BlueprintError::EmptyBlueprint));

        // Load from CustomBlueprint & from CreativePattern.
        editor.load_from_blueprint(&bp_named);
        assert_eq!(editor.name, "Carved L");
        assert_eq!(editor.selected_cells(), bp_named.cells);

        editor.load_from_creative(CreativePattern::Heart);
        assert_eq!(editor.name, "Heart");
        let mut heart_cells = CreativePattern::Heart.target_cells();
        heart_cells.sort_unstable();
        assert_eq!(editor.selected_cells(), heart_cells);
    }

    #[test]
    fn blueprint_error_display_messages_are_non_empty() {
        let errs = [
            BlueprintError::Io("disk full".into()),
            BlueprintError::InvalidJson("unexpected eof".into()),
            BlueprintError::UnsupportedVersion { found: 9, supported: 1 },
            BlueprintError::EmptyBlueprint,
            BlueprintError::OutOfBounds { row: 6, col: 11 },
            BlueprintError::InvalidName("empty".into()),
        ];
        for err in errs {
            let text = err.to_string();
            assert!(!text.is_empty(), "Display for {err:?} must not be empty");
        }
    }
}
