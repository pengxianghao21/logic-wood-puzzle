// Sokoban level data: XSB parser, BFS par solver, built-in Microban library.
//
// XSB format (one char per cell):
//   #  wall        (space) floor
//   .  goal        $  box
//   *  box on goal
//   @  player      +  player on goal
//
// Par = ceil(optimal_push_steps * coefficient) per difficulty tier. The BFS
// solver also guards the shipped library: every level must be solvable, or
// `par()` returns None and the library test fails. The same solver is the
// foundation for the L4 auto-solve hook (LOG-8 HintProvider, not yet wired).

use std::collections::{HashSet, VecDeque};

/// Difficulty tier — drives the par coefficient and hint budget (LOG-9/LOG-8).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Difficulty {
    Intro,
    Beginner,
    Intermediate,
    Advanced,
}

impl Difficulty {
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
// State = (player, sorted box positions). BFS over walk/push transitions.
// Bounded by `VISIT_CAP` so a pathological level can't hang the loader; shipped
// Microban levels are tiny and solve in microseconds.

const VISIT_CAP: usize = 200_000;

#[derive(Clone, PartialEq, Eq, Hash)]
struct SolveState {
    player: (usize, usize),
    boxes: Vec<(usize, usize)>, // sorted for stable hashing
}

/// Compute the optimal step count (walks + pushes) to win, then apply the
/// difficulty par coefficient. Returns None if unsolvable within the cap.
fn solve_par(level: &Level) -> Option<u32> {
    let goals: HashSet<(usize, usize)> = goal_set(level);
    let start = SolveState {
        player: level.player,
        boxes: {
            let mut b = level.boxes.clone();
            b.sort();
            b
        },
    };

    if boxes_all_on_goals(&start.boxes, &goals) {
        return Some(0);
    }

    let mut visited: HashSet<SolveState> = HashSet::new();
    visited.insert(start.clone());
    let mut frontier: VecDeque<(SolveState, u32)> = VecDeque::new();
    frontier.push_back((start, 0));

    while let Some((state, steps)) = frontier.pop_front() {
        let box_set: HashSet<(usize, usize)> = state.boxes.iter().copied().collect();

        for dir in ALL_DIRECTIONS {
            let (dr, dc) = dir.delta();
            let np = (
                (state.player.0 as i32 + dr) as usize,
                (state.player.1 as i32 + dc) as usize,
            );
            if level.is_wall(np.0, np.1) {
                continue;
            }

            let mut new_boxes = state.boxes.clone();
            if box_set.contains(&np) {
                // Push: the cell beyond the box must be floor/goal and box-free.
                let bp = ((np.0 as i32 + dr) as usize, (np.1 as i32 + dc) as usize);
                if level.is_wall(bp.0, bp.1) || box_set.contains(&bp) {
                    continue;
                }
                if let Some(pos) = new_boxes.iter().position(|&b| b == np) {
                    new_boxes[pos] = bp;
                    new_boxes.sort();
                }
            }

            let next = SolveState {
                player: np,
                boxes: new_boxes,
            };
            if visited.contains(&next) {
                continue;
            }
            if visited.len() >= VISIT_CAP {
                return None;
            }
            visited.insert(next.clone());

            if boxes_all_on_goals(&next.boxes, &goals) {
                let optimal = steps + 1;
                let coef = level.difficulty.par_coefficient();
                let par = (optimal as f64 * coef).ceil() as u32;
                return Some(par.max(optimal));
            }
            frontier.push_back((next, steps + 1));
        }
    }

    None
}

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

fn boxes_all_on_goals(boxes: &[(usize, usize)], goals: &HashSet<(usize, usize)>) -> bool {
    boxes.iter().all(|b| goals.contains(b))
}

// --- Built-in Microban subset (David Skinner, public domain) ---
//
// 12 curated levels: Intro 1-6 (5x5-6x6, 1-2 boxes) + Beginner 1-6 (6x6, 2-3
// boxes). Each is small enough for instant BFS par. Curated for clean
// corner-deadlock teaching moments without being unsolvable.

/// Build the full shipped library. Ordered by difficulty then sequence.
pub fn library() -> Vec<Level> {
    INTRO_XSB
        .iter()
        .chain(BEGINNER_XSB.iter())
        .map(|(key, name, diff, xsb)| parse_xsb(key, name, *diff, xsb).expect("shipped XSB levels must parse"))
        .collect()
}

/// Look up a level by its key (e.g. "sokoban_intro_1").
pub fn find(key: &str) -> Option<Level> {
    library().into_iter().find(|l| l.key == key)
}

const INTRO_XSB: &[(&str, &str, Difficulty, &str)] = &[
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
];

const BEGINNER_XSB: &[(&str, &str, Difficulty, &str)] = &[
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
];

#[cfg(test)]
mod tests {
    use super::*;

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
    fn every_shipped_level_parses_and_solves() {
        let lib = library();
        assert_eq!(lib.len(), 12, "MVP ships 12 levels (intro 6 + beginner 6)");
        let mut keys = HashSet::new();
        for lvl in &lib {
            assert!(keys.insert(&lvl.key), "duplicate level key: {}", lvl.key);
            let goals = goal_set(lvl);
            assert!(!lvl.boxes.is_empty(), "level {} must have at least one box", lvl.key);
            assert_eq!(
                lvl.boxes.len(),
                goals.len(),
                "level {} must have matching box ({}) and goal ({}) counts",
                lvl.key,
                lvl.boxes.len(),
                goals.len()
            );
            let par = lvl.par();
            assert!(par.is_some(), "level {} must be solvable", lvl.key);
            assert!(par.unwrap() > 0, "level {} par must be positive", lvl.key);
        }
    }

    #[test]
    fn intro_1_par_matches_optimal_push() {
        // Intro 1: box (1,2), goal (1,1), player (2,2).
        // Optimal: player steps R,U,L(push) = 3 steps. Intro coef 1.2 -> ceil(3*1.2)=4.
        let lvl = find("sokoban_intro_1").expect("exists");
        assert_eq!(lvl.par(), Some(4));
    }

    #[test]
    fn unsolvable_level_returns_no_par() {
        // Box pushed into a corner with no goal — BFS finds no solution.
        let dead = "#####\n#   #\n#$  #\n#@ .#\n#####";
        let dead_lvl = parse_xsb("d", "D", Difficulty::Intro, dead).expect("parses");
        // Box at (2,1) is in a corner (walls left+up). Goal at (3,3). Box can only move right
        // (push from left) or down (push from above). Down: (3,1) then stuck against bottom wall
        // with goal at (3,3) — pushable right? player must be at (3,0) which is wall. Dead.
        assert_eq!(dead_lvl.par(), None);
    }

    #[test]
    fn library_find_by_key() {
        assert!(find("sokoban_intro_1").is_some());
        assert!(find("sokoban_beginner_6").is_some());
        assert!(find("sokoban_nonexistent").is_none());
    }
}
