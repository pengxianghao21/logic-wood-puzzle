// Sokoban hint provider implementing the shared four-level `core::HintProvider`
// contract (L1 nudge, L2 box + push direction, L3 exact next move, L4 full
// remaining solution sequence).
//
// Backed by a deterministic, parent-indexed bounded BFS solver starting from
// the live `SokobanState`. Freeze-deadlocked branches are pruned losslessly so
// unsolvable or over-budget states cleanly report `HintResult::DeadEnd`.

use std::collections::{HashSet, VecDeque};

use crate::core::{HintProvider, HintResult};

use super::level::{Direction, Level, ALL_DIRECTIONS};
use super::state::{has_freeze_deadlock, SokobanState};

/// Default visited-state cap for bounded BFS hint solving.
pub const HINT_BFS_NODE_BUDGET: usize = 200_000;

/// Four-level hint provider for Sokoban (`crate::core::HintProvider`).
#[derive(Clone, Copy, Debug)]
pub struct SokobanHintProvider {
    /// Maximum unique `(player, boxes)` states explored before giving up.
    pub node_budget: usize,
}

impl Default for SokobanHintProvider {
    fn default() -> Self {
        Self::new()
    }
}

impl SokobanHintProvider {
    /// Construct a hint provider with the default bounded BFS node budget (`200_000`).
    pub fn new() -> Self {
        Self {
            node_budget: HINT_BFS_NODE_BUDGET,
        }
    }

    /// Construct a hint provider with an explicit BFS visited-state budget.
    pub fn with_budget(node_budget: usize) -> Self {
        Self { node_budget }
    }

    /// L1 nudge: identifies the next box to focus on along a shortest winning
    /// path, or returns `HintResult::DeadEnd` if already won, deadlocked,
    /// unsolvable, or over budget.
    pub fn l1_nudge(&self, state: &SokobanState) -> HintResult<Vec<(usize, usize)>> {
        match self.l2_direction(state) {
            HintResult::Ok((box_pos, _)) => HintResult::Ok(vec![box_pos]),
            HintResult::DeadEnd => HintResult::DeadEnd,
        }
    }

    /// L2 direction: identifies the next box to push and the direction to push
    /// it along a shortest winning path, or `HintResult::DeadEnd` if unsolvable.
    pub fn l2_direction(&self, state: &SokobanState) -> HintResult<((usize, usize), Direction)> {
        if state.is_won() || state.is_deadlocked() {
            return HintResult::DeadEnd;
        }
        let Some(path) = solve_from_state(state, self.node_budget) else {
            return HintResult::DeadEnd;
        };
        match first_push_in_path(state, &path) {
            Some(push) => HintResult::Ok(push),
            None => HintResult::DeadEnd,
        }
    }

    /// L3 exact: returns the exact next player move `Direction` along a shortest
    /// winning path from the current state, or `HintResult::DeadEnd` if already
    /// won or unsolvable.
    pub fn l3_exact(&self, state: &SokobanState) -> HintResult<Direction> {
        if state.is_won() || state.is_deadlocked() {
            return HintResult::DeadEnd;
        }
        match solve_from_state(state, self.node_budget) {
            Some(path) => match path.into_iter().next() {
                Some(dir) => HintResult::Ok(dir),
                None => HintResult::DeadEnd,
            },
            None => HintResult::DeadEnd,
        }
    }

    /// L4 solve: returns the full remaining move sequence from the current state
    /// to a win, or `HintResult::DeadEnd` if deadlocked, unsolvable, or over
    /// budget. An already-won state returns `HintResult::Ok(vec![])`.
    pub fn l4_solve(&self, state: &SokobanState) -> HintResult<Vec<Direction>> {
        if state.is_won() {
            return HintResult::Ok(Vec::new());
        }
        if state.is_deadlocked() {
            return HintResult::DeadEnd;
        }
        match solve_from_state(state, self.node_budget) {
            Some(path) => HintResult::Ok(path),
            None => HintResult::DeadEnd,
        }
    }
}

impl HintProvider for SokobanHintProvider {
    type State = SokobanState;
    type Highlight = (usize, usize);
    type Direction = ((usize, usize), Direction);
    type ExactMove = Direction;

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

#[derive(Clone, PartialEq, Eq, Hash)]
struct SearchState {
    player: (usize, usize),
    boxes: Vec<(usize, usize)>,
}

struct BfsNode {
    parent: Option<usize>,
    dir: Option<Direction>,
}

/// Bounded shortest-path BFS from the live `SokobanState`.
///
/// Uses parent indices instead of cloning move vectors per frontier entry and
/// prunes freeze-deadlocked push states losslessly.
fn solve_from_state(state: &SokobanState, node_budget: usize) -> Option<Vec<Direction>> {
    if state.is_won() {
        return Some(Vec::new());
    }
    if node_budget == 0 {
        return None;
    }

    let level = &state.level;
    let mut start_boxes: Vec<(usize, usize)> = state.boxes.iter().copied().collect();
    start_boxes.sort_unstable();
    if has_freeze_deadlock(level, &start_boxes) {
        return None;
    }

    let start = SearchState {
        player: state.player,
        boxes: start_boxes,
    };

    let mut visited: HashSet<SearchState> = HashSet::new();
    visited.insert(start.clone());
    let mut nodes: Vec<BfsNode> = vec![BfsNode {
        parent: None,
        dir: None,
    }];
    let mut frontier: VecDeque<(SearchState, usize)> = VecDeque::new();
    frontier.push_back((start, 0));

    while let Some((cur, node_idx)) = frontier.pop_front() {
        for dir in ALL_DIRECTIONS {
            let Some(np) = step_coord(cur.player, dir) else {
                continue;
            };
            if level.is_wall(np.0, np.1) {
                continue;
            }

            let next_boxes = if let Ok(box_idx) = cur.boxes.binary_search(&np) {
                let Some(bp) = step_coord(np, dir) else {
                    continue;
                };
                if level.is_wall(bp.0, bp.1) || cur.boxes.binary_search(&bp).is_ok() {
                    continue;
                }
                let mut nb = cur.boxes.clone();
                nb[box_idx] = bp;
                nb.sort_unstable();
                if has_freeze_deadlock(level, &nb) {
                    continue;
                }
                nb
            } else {
                cur.boxes.clone()
            };

            let next = SearchState {
                player: np,
                boxes: next_boxes,
            };
            if visited.contains(&next) {
                continue;
            }
            if visited.len() >= node_budget {
                return None;
            }

            let child_idx = nodes.len();
            nodes.push(BfsNode {
                parent: Some(node_idx),
                dir: Some(dir),
            });

            if all_boxes_on_goals(level, &next.boxes) {
                return Some(reconstruct_path(&nodes, child_idx));
            }

            visited.insert(next.clone());
            frontier.push_back((next, child_idx));
        }
    }

    None
}

/// Trace `path` from `state.player` until the first step that pushes a box,
/// returning that box's current coordinate and the push direction.
fn first_push_in_path(state: &SokobanState, path: &[Direction]) -> Option<((usize, usize), Direction)> {
    let mut player = state.player;
    for &dir in path {
        let target = step_coord(player, dir)?;
        if state.boxes.contains(&target) {
            return Some((target, dir));
        }
        player = target;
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

fn reconstruct_path(nodes: &[BfsNode], mut idx: usize) -> Vec<Direction> {
    let mut path = Vec::new();
    while let Some(dir) = nodes[idx].dir {
        path.push(dir);
        match nodes[idx].parent {
            Some(p) => idx = p,
            None => break,
        }
    }
    path.reverse();
    path
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::games::sokoban::level::{library, parse_xsb, Difficulty};
    use crate::games::sokoban::state::SokobanPhase;

    #[test]
    fn intro_1_all_four_hint_levels_match_shortest_solution() {
        // Intro 1: box (2,2), goal (2,1), player (3,2).
        // Optimal solution: Right, Up, Left (push box (2,2) Left onto (2,1)).
        let s = SokobanState::from_key("sokoban_intro_1").expect("intro 1 exists");
        let provider = SokobanHintProvider::new();

        assert_eq!(provider.key_decision_points(&s), HintResult::Ok(vec![(2, 2)]));
        assert_eq!(provider.direction_hint(&s), HintResult::Ok(((2, 2), Direction::Left)));
        assert_eq!(provider.exact_hint(&s), HintResult::Ok(Direction::Right));
        assert_eq!(
            provider.full_solution(&s),
            HintResult::Ok(vec![Direction::Right, Direction::Up, Direction::Left])
        );
    }

    #[test]
    fn l4_full_solution_wins_every_shipped_level() {
        let provider = SokobanHintProvider::new();
        for level in library() {
            let key = level.key.clone();
            let mut state = SokobanState::new(level);
            let moves = match provider.full_solution(&state) {
                HintResult::Ok(m) => m,
                HintResult::DeadEnd => panic!("shipped level {key} must have a hint solution"),
            };
            assert!(!moves.is_empty(), "shipped level {key} solution must be non-empty");

            // L1/L2/L3 also produce valid hints on every shipped level.
            match provider.key_decision_points(&state) {
                HintResult::Ok(boxes) => {
                    assert_eq!(boxes.len(), 1);
                    assert!(
                        state.boxes.contains(&boxes[0]),
                        "L1 box {:?} must exist on board for {key}",
                        boxes[0]
                    );
                }
                HintResult::DeadEnd => panic!("L1 must succeed on {key}"),
            }
            match provider.direction_hint(&state) {
                HintResult::Ok((box_pos, _dir)) => {
                    assert!(state.boxes.contains(&box_pos));
                }
                HintResult::DeadEnd => panic!("L2 must succeed on {key}"),
            }
            assert_eq!(provider.exact_hint(&state), HintResult::Ok(moves[0]));

            for dir in moves {
                state.move_player(dir);
            }
            assert!(state.is_won(), "replaying L4 solution must win {key}");
            assert_eq!(state.phase, SokobanPhase::Won);
        }
    }

    #[test]
    fn deadlocked_and_unsolvable_states_return_dead_end() {
        let provider = SokobanHintProvider::new();

        // Corner deadlock.
        let corner_xsb = "#####\n#$  #\n#   #\n#@ .#\n#####";
        let corner = SokobanState::new(parse_xsb("c", "C", Difficulty::Intro, corner_xsb).unwrap());
        assert_eq!(provider.key_decision_points(&corner), HintResult::DeadEnd);
        assert_eq!(provider.direction_hint(&corner), HintResult::DeadEnd);
        assert_eq!(provider.exact_hint(&corner), HintResult::DeadEnd);
        assert_eq!(provider.full_solution(&corner), HintResult::DeadEnd);

        // Two-box wall freeze deadlock.
        let freeze_xsb = "######\n# $$ #\n# .. #\n# @  #\n######";
        let freeze = SokobanState::new(parse_xsb("f", "F", Difficulty::Beginner, freeze_xsb).unwrap());
        assert_eq!(provider.key_decision_points(&freeze), HintResult::DeadEnd);
        assert_eq!(provider.direction_hint(&freeze), HintResult::DeadEnd);
        assert_eq!(provider.exact_hint(&freeze), HintResult::DeadEnd);
        assert_eq!(provider.full_solution(&freeze), HintResult::DeadEnd);

        // Unreachable box (player walled off, no static freeze deadlock).
        let walled_xsb = "#######\n#@# $ #\n### . #\n#######";
        let walled = SokobanState::new(parse_xsb("w", "W", Difficulty::Intro, walled_xsb).unwrap());
        assert!(!walled.is_deadlocked());
        assert_eq!(provider.l1_nudge(&walled), HintResult::DeadEnd);
        assert_eq!(provider.l2_direction(&walled), HintResult::DeadEnd);
        assert_eq!(provider.l3_exact(&walled), HintResult::DeadEnd);
        assert_eq!(provider.l4_solve(&walled), HintResult::DeadEnd);
    }

    #[test]
    fn tiny_node_budget_returns_dead_end_cleanly() {
        let s = SokobanState::from_key("sokoban_beginner_6").expect("beginner 6 exists");
        let tiny = SokobanHintProvider::with_budget(2);
        assert_eq!(tiny.l1_nudge(&s), HintResult::DeadEnd);
        assert_eq!(tiny.l2_direction(&s), HintResult::DeadEnd);
        assert_eq!(tiny.l3_exact(&s), HintResult::DeadEnd);
        assert_eq!(tiny.l4_solve(&s), HintResult::DeadEnd);
    }

    #[test]
    fn already_won_state_behavior() {
        let mut s = SokobanState::from_key("sokoban_intro_1").expect("intro 1 exists");
        s.move_player(Direction::Right);
        s.move_player(Direction::Up);
        s.move_player(Direction::Left);
        assert!(s.is_won());

        let provider = SokobanHintProvider::new();
        assert_eq!(provider.l1_nudge(&s), HintResult::DeadEnd);
        assert_eq!(provider.l2_direction(&s), HintResult::DeadEnd);
        assert_eq!(provider.l3_exact(&s), HintResult::DeadEnd);
        assert_eq!(provider.l4_solve(&s), HintResult::Ok(Vec::new()));
    }

    #[test]
    fn hints_recompute_from_live_mid_game_state() {
        let mut s = SokobanState::from_key("sokoban_intro_1").expect("intro 1 exists");
        // Advance one step right -> player now at (3,3), remaining shortest path is [Up, Left].
        s.move_player(Direction::Right);
        let provider = SokobanHintProvider::default();
        assert_eq!(provider.node_budget, HINT_BFS_NODE_BUDGET);
        assert_eq!(provider.l3_exact(&s), HintResult::Ok(Direction::Up));
        assert_eq!(
            provider.l4_solve(&s),
            HintResult::Ok(vec![Direction::Up, Direction::Left])
        );
    }
}
