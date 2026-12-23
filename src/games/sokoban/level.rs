// Sokoban level data: XSB parser, BFS par solver, and 54 handcrafted chaptered levels.
//
// XSB format (one char per cell):
//   #  wall        (space) floor
//   .  goal        $  box
//   *  box on goal
//   @  player      +  player on goal
//
// Par = ceil(optimal_steps * coefficient) per difficulty chapter. The bounded BFS
// solver (with lossless freeze-deadlock pruning) also guards the shipped library
// and external level packs: every shipped level must be solvable within
// `VISIT_CAP`, or `par()` returns `None` and the library test fails.

use std::collections::{HashSet, VecDeque};

use super::state::has_freeze_deadlock;

/// Difficulty chapter — drives chapter grouping, par coefficient, and hint budget.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Difficulty {
    Intro,
    Beginner,
    Intermediate,
    Advanced,
}

impl Difficulty {
    /// All four progressive chapters in play order.
    pub fn all() -> [Difficulty; 4] {
        [
            Difficulty::Intro,
            Difficulty::Beginner,
            Difficulty::Intermediate,
            Difficulty::Advanced,
        ]
    }

    /// Build all built-in levels belonging to this chapter.
    ///
    /// Callable both as `Difficulty::levels_in(diff)` and `diff.levels_in()`.
    pub fn levels_in(self) -> Vec<Level> {
        levels_by_difficulty(self)
    }

    /// Par multiplier: looser for easier tiers so 2★ is reachable.
    pub fn par_coefficient(self) -> f64 {
        match self {
            Difficulty::Intro => 1.2,
            Difficulty::Beginner => 1.15,
            Difficulty::Intermediate => 1.1,
            Difficulty::Advanced => 1.05,
        }
    }
}

/// Static cell content (walls and goals never move).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cell {
    Wall,
    Floor,
    Goal,
}

/// A parsed, immutable level. Box/player positions are the initial snapshot;
/// `SokobanState` tracks the live positions during play.
#[derive(Clone, Debug)]
pub struct Level {
    pub key: String,
    pub name: String,
    pub difficulty: Difficulty,
    /// Row-major grid of static cells. Ragged rows are padded with Wall.
    pub grid: Vec<Vec<Cell>>,
    pub height: usize,
    pub width: usize,
    pub boxes: Vec<(usize, usize)>,
    pub player: (usize, usize),
    /// Cached par (steps). None until first computed; None if unsolvable.
    par: std::sync::OnceLock<Option<u32>>,
}

impl Level {
    /// Cell at (row, col). Out-of-bounds reads as Wall (keeps movement safe).
    pub fn cell(&self, row: usize, col: usize) -> Cell {
        self.grid
            .get(row)
            .and_then(|r| r.get(col))
            .copied()
            .unwrap_or(Cell::Wall)
    }

    pub fn is_wall(&self, row: usize, col: usize) -> bool {
        self.cell(row, col) == Cell::Wall
    }

    pub fn is_goal(&self, row: usize, col: usize) -> bool {
        self.cell(row, col) == Cell::Goal
    }

    /// Par (step budget for 2★). Computed once via BFS; None if the level is
    /// unsolvable (shipped levels must always solve — the library test guards).
    pub fn par(&self) -> Option<u32> {
        *self.par.get_or_init(|| solve_par(self))
    }
}

/// Parse an XSB level string. Lines may be ragged; missing cells become Wall.
/// Returns `None` if the level is empty, has no player, has no boxes, or has a
/// mismatched number of boxes and goals.
pub fn parse_xsb(key: &str, name: &str, difficulty: Difficulty, xsb: &str) -> Option<Level> {
    let lines: Vec<&str> = xsb.lines().collect();
    let height = lines.len();
    let width = lines.iter().map(|l| l.chars().count()).max().unwrap_or(0);
    if height == 0 || width == 0 {
        return None;
    }

    let mut grid = vec![vec![Cell::Wall; width]; height];
    let mut boxes = Vec::new();
    let mut goal_count = 0usize;
    let mut player: Option<(usize, usize)> = None;

    for (r, line) in lines.iter().enumerate() {
        for (c, ch) in line.chars().enumerate() {
            let cell = match ch {
                '#' => Cell::Wall,
                ' ' | '-' => Cell::Floor,
                '.' | '_' => {
                    goal_count += 1;
                    Cell::Goal
                }
                '$' => {
                    boxes.push((r, c));
                    Cell::Floor
                }
                '*' => {
                    boxes.push((r, c));
                    goal_count += 1;
                    Cell::Goal
                }
                '@' => {
                    player = Some((r, c));
                    Cell::Floor
                }
                '+' => {
                    player = Some((r, c));
                    goal_count += 1;
                    Cell::Goal
                }
                _ => Cell::Wall,
            };
            grid[r][c] = cell;
        }
    }

    let player = player?;
    if boxes.is_empty() || boxes.len() != goal_count {
        return None;
    }

    Some(Level {
        key: key.to_string(),
        name: name.to_string(),
        difficulty,
        grid,
        height,
        width,
        boxes,
        player,
        par: std::sync::OnceLock::new(),
    })
}

/// Four movement directions. Stored as (delta_row, delta_col).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Direction {
    Up,
    Down,
    Left,
    Right,
}

impl Direction {
    pub fn delta(self) -> (i32, i32) {
        match self {
            Direction::Up => (-1, 0),
            Direction::Down => (1, 0),
            Direction::Left => (0, -1),
            Direction::Right => (0, 1),
        }
    }
}

pub const ALL_DIRECTIONS: [Direction; 4] = [Direction::Up, Direction::Down, Direction::Left, Direction::Right];

// --- BFS par solver ---
//
// State = (player, sorted box positions). BFS over walk/push transitions with
// lossless freeze-deadlock pruning. Bounded by `VISIT_CAP` so a pathological
// external pack level can never hang the loader.

const VISIT_CAP: usize = 200_000;

#[derive(Clone, PartialEq, Eq, Hash)]
struct SolveState {
    player: (usize, usize),
    boxes: Vec<(usize, usize)>, // sorted for stable hashing & binary search
}

/// Compute the optimal step count (walks + pushes) to win, then apply the
/// difficulty par coefficient. Returns None if unsolvable within the cap.
fn solve_par(level: &Level) -> Option<u32> {
    let mut start_boxes = level.boxes.clone();
    start_boxes.sort_unstable();

    if all_boxes_on_goals(level, &start_boxes) {
        return Some(0);
    }
    if has_freeze_deadlock(level, &start_boxes) {
        return None;
    }

    let start = SolveState {
        player: level.player,
        boxes: start_boxes,
    };

    let mut visited: HashSet<SolveState> = HashSet::new();
    visited.insert(start.clone());
    let mut frontier: VecDeque<(SolveState, u32)> = VecDeque::new();
    frontier.push_back((start, 0));

    while let Some((state, steps)) = frontier.pop_front() {
        for dir in ALL_DIRECTIONS {
            let Some(np) = step_coord(state.player, dir) else {
                continue;
            };
            if level.is_wall(np.0, np.1) {
                continue;
            }

            let next_boxes = if let Ok(box_idx) = state.boxes.binary_search(&np) {
                // Push: the cell beyond the box must be floor/goal and box-free.
                let Some(bp) = step_coord(np, dir) else {
                    continue;
                };
                if level.is_wall(bp.0, bp.1) || state.boxes.binary_search(&bp).is_ok() {
                    continue;
                }
                let mut nb = state.boxes.clone();
                nb[box_idx] = bp;
                nb.sort_unstable();
                if has_freeze_deadlock(level, &nb) {
                    continue;
                }
                nb
            } else {
                state.boxes.clone()
            };

            let next = SolveState {
                player: np,
                boxes: next_boxes,
            };
            if visited.contains(&next) {
                continue;
            }
            if visited.len() >= VISIT_CAP {
                return None;
            }

            if all_boxes_on_goals(level, &next.boxes) {
                let optimal = steps + 1;
                let coef = level.difficulty.par_coefficient();
                let par = (optimal as f64 * coef).ceil() as u32;
                return Some(par.max(optimal));
            }
            visited.insert(next.clone());
            frontier.push_back((next, steps + 1));
        }
    }

    None
}

fn step_coord((r, c): (usize, usize), dir: Direction) -> Option<(usize, usize)> {
    let (dr, dc) = dir.delta();
    let nr = r.checked_add_signed(dr as isize)?;
    let nc = c.checked_add_signed(dc as isize)?;
    Some((nr, nc))
}

fn all_boxes_on_goals(level: &Level, boxes: &[(usize, usize)]) -> bool {
    boxes.iter().all(|&(r, c)| level.is_goal(r, c))
}

// --- Built-in 54-level chaptered library ---
//
// Preserves all 12 v0.3 level keys (`sokoban_intro_1..6`, `sokoban_beginner_1..6`)
// verbatim so existing stamps and `best_steps.json` remain 100% intact, and
// expands to 54 handcrafted puzzles across 4 progressive chapters:
//   - Intro (12):        1–2 boxes, pushing basics, corner awareness, simple sequencing
//   - Beginner (14):     2–3 boxes, corridor parking, clearing space, pull-back order
//   - Intermediate (14): 3–4 boxes, buffer bays, two-box wall traps, goal-swap choreography
//   - Advanced (14):     3–4 boxes, tight turnarounds, multi-stage warehouse puzzles

type RawLevel = (&'static str, &'static str, Difficulty, &'static str);

fn chapter_slice(diff: Difficulty) -> &'static [RawLevel] {
    match diff {
        Difficulty::Intro => INTRO_XSB,
        Difficulty::Beginner => BEGINNER_XSB,
        Difficulty::Intermediate => INTERMEDIATE_XSB,
        Difficulty::Advanced => ADVANCED_XSB,
    }
}

fn parse_raw(raw: &RawLevel) -> Level {
    parse_xsb(raw.0, raw.1, raw.2, raw.3).expect("shipped XSB levels must parse")
}

/// Total number of built-in chaptered levels (`54`).
pub fn library_count() -> usize {
    INTRO_XSB.len() + BEGINNER_XSB.len() + INTERMEDIATE_XSB.len() + ADVANCED_XSB.len()
}

/// Build all built-in levels belonging to a specific chapter.
pub fn levels_by_difficulty(diff: Difficulty) -> Vec<Level> {
    chapter_slice(diff).iter().map(parse_raw).collect()
}

/// Build the full shipped library (54 levels), ordered by chapter then sequence.
pub fn library() -> Vec<Level> {
    INTRO_XSB
        .iter()
        .chain(BEGINNER_XSB.iter())
        .chain(INTERMEDIATE_XSB.iter())
        .chain(ADVANCED_XSB.iter())
        .map(parse_raw)
        .collect()
}

/// Look up a built-in level by its key (e.g. `"sokoban_intro_1"`).
pub fn find(key: &str) -> Option<Level> {
    INTRO_XSB
        .iter()
        .chain(BEGINNER_XSB.iter())
        .chain(INTERMEDIATE_XSB.iter())
        .chain(ADVANCED_XSB.iter())
        .find(|raw| raw.0 == key)
        .map(parse_raw)
}

const INTRO_XSB: &[RawLevel] = &[
    // --- Preserved v0.3 Intro 1..6 ---
    (
        "sokoban_intro_1",
        "Intro 1",
        Difficulty::Intro,
        "#####\n#   #\n#.$ #\n# @ #\n#####",
    ),
    (
        "sokoban_intro_2",
        "Intro 2",
        Difficulty::Intro,
        "#####\n#.  #\n# $ #\n# @ #\n#####",
    ),
    (
        "sokoban_intro_3",
        "Intro 3",
        Difficulty::Intro,
        "#######\n#  .  #\n#  $  #\n#  @  #\n#######",
    ),
    (
        "sokoban_intro_4",
        "Intro 4",
        Difficulty::Intro,
        "#######\n#.    #\n#  $  #\n#   @ #\n#######",
    ),
    (
        "sokoban_intro_5",
        "Intro 5",
        Difficulty::Intro,
        "#######\n#  .  #\n#     #\n#  $  #\n#  @  #\n#######",
    ),
    (
        "sokoban_intro_6",
        "Intro 6",
        Difficulty::Intro,
        "#######\n#.   .#\n#  $  #\n#  $  #\n#  @  #\n#######",
    ),
    // --- v0.4 Intro 7..12 ---
    (
        "sokoban_intro_7",
        "Intro 7",
        Difficulty::Intro,
        "######\n#.   #\n# ## #\n# $  #\n#  @ #\n######",
    ),
    (
        "sokoban_intro_8",
        "Intro 8",
        Difficulty::Intro,
        "#######\n#+  # #\n# #   #\n# $ # #\n#     #\n#######",
    ),
    (
        "sokoban_intro_9",
        "Intro 9",
        Difficulty::Intro,
        "#######\n#. # .#\n# $ $ #\n#  @  #\n#######",
    ),
    (
        "sokoban_intro_10",
        "Intro 10",
        Difficulty::Intro,
        "#######\n#..#  #\n#  $  #\n#  $  #\n#  @ ##\n#######",
    ),
    (
        "sokoban_intro_11",
        "Intro 11",
        Difficulty::Intro,
        "#######\n# .   #\n## $# #\n#  $  #\n# @ . #\n#######",
    ),
    (
        "sokoban_intro_12",
        "Intro 12",
        Difficulty::Intro,
        "#######\n# *. @#\n# $#  #\n#     #\n#  ## #\n#######",
    ),
];

const BEGINNER_XSB: &[RawLevel] = &[
    // --- Preserved v0.3 Beginner 1..6 ---
    (
        "sokoban_beginner_1",
        "Beginner 1",
        Difficulty::Beginner,
        "#######\n#.    #\n# $$  #\n#  @  #\n#    .#\n#######",
    ),
    (
        "sokoban_beginner_2",
        "Beginner 2",
        Difficulty::Beginner,
        "#######\n#  .  #\n#  $  #\n# $@  #\n#  .  #\n#######",
    ),
    (
        "sokoban_beginner_3",
        "Beginner 3",
        Difficulty::Beginner,
        "#######\n#.    #\n# $   #\n#  $  #\n#  @ .#\n#######",
    ),
    (
        "sokoban_beginner_4",
        "Beginner 4",
        Difficulty::Beginner,
        "########\n#   .  #\n#  $   #\n#  $.  #\n#  @   #\n########",
    ),
    (
        "sokoban_beginner_5",
        "Beginner 5",
        Difficulty::Beginner,
        "#######\n#.   .#\n#  $  #\n# $@$ #\n#  .  #\n#######",
    ),
    (
        "sokoban_beginner_6",
        "Beginner 6",
        Difficulty::Beginner,
        "########\n#  .   #\n#  $   #\n#  $@. #\n#   $  #\n#   .  #\n########",
    ),
    // --- v0.4 Beginner 7..14 ---
    (
        "sokoban_beginner_7",
        "Beginner 7",
        Difficulty::Beginner,
        "#######\n#..   #\n# ##$ #\n#  $  #\n# @   #\n#######",
    ),
    (
        "sokoban_beginner_8",
        "Beginner 8",
        Difficulty::Beginner,
        "########\n# .  # #\n#  #$  #\n#  $ . #\n#  @   #\n########",
    ),
    (
        "sokoban_beginner_9",
        "Beginner 9",
        Difficulty::Beginner,
        "#######\n#@..  #\n#  #$ #\n# $.$ #\n#     #\n#######",
    ),
    (
        "sokoban_beginner_10",
        "Beginner 10",
        Difficulty::Beginner,
        "########\n# .    #\n# ##   #\n# $@$. #\n#  #   #\n########",
    ),
    (
        "sokoban_beginner_11",
        "Beginner 11",
        Difficulty::Beginner,
        "########\n# ..#  #\n#  $#$ #\n#    $@#\n#  #.  #\n########",
    ),
    (
        "sokoban_beginner_12",
        "Beginner 12",
        Difficulty::Beginner,
        "#######\n# .#@ #\n#   $ #\n# $#  #\n# .$. #\n#######",
    ),
    (
        "sokoban_beginner_13",
        "Beginner 13",
        Difficulty::Beginner,
        "########\n#@. $. #\n#  ##  #\n#  $.$ #\n# #    #\n########",
    ),
    (
        "sokoban_beginner_14",
        "Beginner 14",
        Difficulty::Beginner,
        "########\n#..  # #\n#  #   #\n# $$ $ #\n#  @   #\n#    . #\n########",
    ),
];

const INTERMEDIATE_XSB: &[RawLevel] = &[
    (
        "sokoban_intermediate_1",
        "Intermediate 1",
        Difficulty::Intermediate,
        "########\n#..    #\n# ##$$ #\n#  $ . #\n#  @   #\n########",
    ),
    (
        "sokoban_intermediate_2",
        "Intermediate 2",
        Difficulty::Intermediate,
        "########\n# .  . #\n#  $$  #\n# # $# #\n#  @ . #\n########",
    ),
    (
        "sokoban_intermediate_3",
        "Intermediate 3",
        Difficulty::Intermediate,
        "#######\n#.*   #\n# $#$ #\n#  .  #\n# #   #\n#@    #\n#######",
    ),
    (
        "sokoban_intermediate_4",
        "Intermediate 4",
        Difficulty::Intermediate,
        "########\n#..#   #\n#. # $ #\n# $$   #\n# @#   #\n########",
    ),
    (
        "sokoban_intermediate_5",
        "Intermediate 5",
        Difficulty::Intermediate,
        "########\n# ...$ #\n##$ #  #\n#  $   #\n# ##   #\n#     @#\n########",
    ),
    (
        "sokoban_intermediate_6",
        "Intermediate 6",
        Difficulty::Intermediate,
        "########\n# .$@# #\n# $#   #\n#   #$ #\n# .  . #\n#  ##  #\n########",
    ),
    (
        "sokoban_intermediate_7",
        "Intermediate 7",
        Difficulty::Intermediate,
        "########\n#.  # .#\n# $$ $ #\n#  # $ #\n#. @  .#\n########",
    ),
    (
        "sokoban_intermediate_8",
        "Intermediate 8",
        Difficulty::Intermediate,
        "#########\n#..$@#  #\n# ## #$ #\n#  $    #\n#    # .#\n#########",
    ),
    (
        "sokoban_intermediate_9",
        "Intermediate 9",
        Difficulty::Intermediate,
        "########\n# .    #\n# ###$ #\n# .#   #\n# $$ . #\n#  #@  #\n########",
    ),
    (
        "sokoban_intermediate_10",
        "Intermediate 10",
        Difficulty::Intermediate,
        "########\n#..##..#\n#   @$ #\n# $##$$#\n#      #\n########",
    ),
    (
        "sokoban_intermediate_11",
        "Intermediate 11",
        Difficulty::Intermediate,
        "########\n#...#  #\n# $$#$ #\n#      #\n# ## # #\n#@     #\n########",
    ),
    (
        "sokoban_intermediate_12",
        "Intermediate 12",
        Difficulty::Intermediate,
        "#########\n# .$ # @#\n# #  $  #\n# .# #  #\n# $#    #\n#     . #\n#########",
    ),
    (
        "sokoban_intermediate_13",
        "Intermediate 13",
        Difficulty::Intermediate,
        "########\n#. $@$.#\n#$ ##  #\n#      #\n#.$## .#\n#      #\n########",
    ),
    (
        "sokoban_intermediate_14",
        "Intermediate 14",
        Difficulty::Intermediate,
        "#########\n# *. # @#\n# $#  $ #\n#   ##  #\n# ..  $ #\n#########",
    ),
];

const ADVANCED_XSB: &[RawLevel] = &[
    (
        "sokoban_advanced_1",
        "Advanced 1",
        Difficulty::Advanced,
        "#######\n# .   #\n# #$  #\n# $@$ #\n#  #  #\n# . . #\n#######",
    ),
    (
        "sokoban_advanced_2",
        "Advanced 2",
        Difficulty::Advanced,
        "########\n#...$  #\n#@###  #\n#   #$ #\n#      #\n#$## # #\n#      #\n########",
    ),
    (
        "sokoban_advanced_3",
        "Advanced 3",
        Difficulty::Advanced,
        "########\n# . #@ #\n# $$## #\n# .$ . #\n# ##   #\n#    # #\n#  ##  #\n########",
    ),
    (
        "sokoban_advanced_4",
        "Advanced 4",
        Difficulty::Advanced,
        "#########\n#..  #@ #\n#$ ##   #\n# $ #$# #\n#..   $ #\n#  ###  #\n#########",
    ),
    (
        "sokoban_advanced_5",
        "Advanced 5",
        Difficulty::Advanced,
        "#########\n#..@#   #\n#$  #$# #\n# $##   #\n# .$ .  #\n#  ###  #\n#########",
    ),
    (
        "sokoban_advanced_6",
        "Advanced 6",
        Difficulty::Advanced,
        "#########\n#@.$ #  #\n# #  ## #\n# .     #\n# ##$$# #\n# .$  . #\n#########",
    ),
    (
        "sokoban_advanced_7",
        "Advanced 7",
        Difficulty::Advanced,
        "########\n#..$ # #\n#$.$ $ #\n# ## # #\n#  .   #\n#  ##  #\n#@     #\n########",
    ),
    (
        "sokoban_advanced_8",
        "Advanced 8",
        Difficulty::Advanced,
        "#########\n#.. # ..#\n# $ #@$ #\n#  ###$ #\n#     $ #\n#  # #  #\n#########",
    ),
    (
        "sokoban_advanced_9",
        "Advanced 9",
        Difficulty::Advanced,
        "#########\n#@.$ ## #\n# ##    #\n# .$$#  #\n# #$ ## #\n# .   . #\n#########",
    ),
    (
        "sokoban_advanced_10",
        "Advanced 10",
        Difficulty::Advanced,
        "########\n#..#  @#\n# $#$# #\n# ..   #\n#$##$  #\n#      #\n########",
    ),
    (
        "sokoban_advanced_11",
        "Advanced 11",
        Difficulty::Advanced,
        "#########\n#..$ #@ #\n#$ # #  #\n#..  $$ #\n#  # #  #\n#    ## #\n#########",
    ),
    (
        "sokoban_advanced_12",
        "Advanced 12",
        Difficulty::Advanced,
        "########\n#..##  #\n#.   $ #\n#  ##$ #\n#$.  $ #\n#  ###@#\n########",
    ),
    (
        "sokoban_advanced_13",
        "Advanced 13",
        Difficulty::Advanced,
        "#########\n# *.#@  #\n# $ #$# #\n#  ##   #\n# ..  $ #\n#   ### #\n#########",
    ),
    (
        "sokoban_advanced_14",
        "Advanced 14",
        Difficulty::Advanced,
        "#########\n#.. #@  #\n# $ ## .#\n#  #    #\n# ##$$# #\n#   . $ #\n#  ###  #\n#########",
    ),
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::games::sokoban::state::SokobanState;

    fn goal_set(level: &Level) -> HashSet<(usize, usize)> {
        let mut g = HashSet::new();
        for r in 0..level.height {
            for c in 0..level.width {
                if level.is_goal(r, c) {
                    g.insert((r, c));
                }
            }
        }
        g
    }

    #[test]
    fn parse_basic_level() {
        let xsb = "#####\n#.$ #\n# @ #\n#####";
        let lvl = parse_xsb("t", "T", Difficulty::Intro, xsb).expect("parses");
        assert_eq!(lvl.height, 4);
        assert_eq!(lvl.width, 5);
        assert_eq!(lvl.player, (2, 2));
        assert_eq!(lvl.boxes, vec![(1, 2)]);
        assert!(lvl.is_goal(1, 1));
        assert!(!lvl.is_goal(1, 2));
        assert!(lvl.is_wall(0, 0));
    }

    #[test]
    fn parse_box_on_goal_and_player_on_goal() {
        let xsb = "###\n#*#\n#+#\n#$#\n###";
        let lvl = parse_xsb("t", "T", Difficulty::Intro, xsb).expect("parses");
        assert_eq!(lvl.boxes, vec![(1, 1), (3, 1)]);
        assert_eq!(lvl.player, (2, 1));
        assert!(lvl.is_goal(1, 1));
        assert!(lvl.is_goal(2, 1));
    }

    #[test]
    fn parse_rejects_level_without_player_or_boxes() {
        assert!(parse_xsb("t", "T", Difficulty::Intro, "###\n# #\n###").is_none());
        assert!(parse_xsb("t", "T", Difficulty::Intro, "###\n#$#\n###").is_none());
    }

    #[test]
    fn parse_rejects_mismatched_box_and_goal_counts() {
        // Box with zero goals.
        assert!(parse_xsb("t", "T", Difficulty::Intro, "#####\n#@$ #\n#####").is_none());
        // More goals than boxes (regression for former sokoban_beginner_6 bug).
        assert!(parse_xsb("t", "T", Difficulty::Intro, "#####\n#.$ #\n#@ .#\n#####").is_none());
        // More boxes than goals.
        assert!(parse_xsb("t", "T", Difficulty::Intro, "#####\n#.$$#\n#@  #\n#####").is_none());
    }

    #[test]
    fn direction_deltas() {
        assert_eq!(Direction::Up.delta(), (-1, 0));
        assert_eq!(Direction::Down.delta(), (1, 0));
        assert_eq!(Direction::Left.delta(), (0, -1));
        assert_eq!(Direction::Right.delta(), (0, 1));
    }

    #[test]
    fn chapter_helpers_and_counts_match_v04_spec() {
        assert_eq!(library_count(), 54);
        assert_eq!(
            Difficulty::all(),
            [
                Difficulty::Intro,
                Difficulty::Beginner,
                Difficulty::Intermediate,
                Difficulty::Advanced,
            ]
        );
        assert_eq!(Difficulty::levels_in(Difficulty::Intro).len(), 12);
        assert_eq!(Difficulty::levels_in(Difficulty::Beginner).len(), 14);
        assert_eq!(Difficulty::levels_in(Difficulty::Intermediate).len(), 14);
        assert_eq!(Difficulty::levels_in(Difficulty::Advanced).len(), 14);

        let mut reassembled = Vec::new();
        for diff in Difficulty::all() {
            let chapter = levels_by_difficulty(diff);
            assert_eq!(chapter.len(), diff.levels_in().len());
            assert!(chapter.iter().all(|l| l.difficulty == diff));
            reassembled.extend(chapter.into_iter().map(|l| l.key));
        }
        let all_keys: Vec<String> = library().into_iter().map(|l| l.key).collect();
        assert_eq!(reassembled, all_keys);

        // Preserve all 12 v0.3 level keys for backwards-compatible stamps and best_steps.json.
        for i in 1..=6 {
            assert!(find(&format!("sokoban_intro_{i}")).is_some());
            assert!(find(&format!("sokoban_beginner_{i}")).is_some());
        }
    }

    #[test]
    fn every_shipped_level_parses_has_no_initial_deadlock_and_solves_fast() {
        let lib = library();
        assert_eq!(lib.len(), 54, "v0.4 ships 54 chaptered levels (12+14+14+14)");
        let mut keys = HashSet::new();
        for lvl in &lib {
            assert!(keys.insert(&lvl.key), "duplicate level key: {}", lvl.key);
            assert!(
                (5..=9).contains(&lvl.width) && (5..=8).contains(&lvl.height),
                "level {} dimensions {}x{} must stay compact (5x5..9x8)",
                lvl.key,
                lvl.width,
                lvl.height
            );
            assert!(
                (1..=4).contains(&lvl.boxes.len()),
                "level {} box count {} must be in 1..=4",
                lvl.key,
                lvl.boxes.len()
            );
            let goals = goal_set(lvl);
            assert_eq!(
                lvl.boxes.len(),
                goals.len(),
                "level {} must have matching box ({}) and goal ({}) counts",
                lvl.key,
                lvl.boxes.len(),
                goals.len()
            );

            let state = SokobanState::new(lvl.clone());
            assert!(!state.is_won(), "level {} must not start already won", lvl.key);
            assert!(
                !state.is_deadlocked(),
                "level {} must have zero initial freeze deadlocks",
                lvl.key
            );

            let par = lvl.par();
            assert!(par.is_some(), "level {} must be solvable within VISIT_CAP", lvl.key);
            assert!(par.unwrap() > 0, "level {} par must be positive", lvl.key);
        }
    }

    #[test]
    fn intro_1_par_matches_optimal_push() {
        // Intro 1: box (2,2), goal (2,1), player (3,2).
        // Optimal: player steps R,U,L(push) = 3 steps. Intro coef 1.2 -> ceil(3*1.2)=4.
        let lvl = find("sokoban_intro_1").expect("exists");
        assert_eq!(lvl.par(), Some(4));
    }

    #[test]
    fn unsolvable_level_returns_no_par() {
        // Box pushed into a corner with no goal — BFS finds no solution.
        let dead = "#####\n#   #\n#$  #\n#@ .#\n#####";
        let dead_lvl = parse_xsb("d", "D", Difficulty::Intro, dead).expect("parses");
        assert_eq!(dead_lvl.par(), None);
    }

    #[test]
    fn library_find_by_key() {
        assert!(find("sokoban_intro_1").is_some());
        assert!(find("sokoban_intro_12").is_some());
        assert!(find("sokoban_beginner_6").is_some());
        assert!(find("sokoban_beginner_14").is_some());
        assert!(find("sokoban_intermediate_14").is_some());
        assert!(find("sokoban_advanced_14").is_some());
        assert!(find("sokoban_nonexistent").is_none());
    }
}
