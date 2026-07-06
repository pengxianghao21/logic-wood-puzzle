// SokobanState: live game state for a single level.
//
// Holds the mutable layer over an immutable `Level`: current box positions,
// player position, step count, undo/redo stacks. Movement rules:
//   - Player moves one cell in a direction.
//   - If the target is a wall, the move is blocked (bump).
//   - If the target has a box, the box is pushed only when the cell beyond it
//     is floor/goal and box-free; otherwise blocked.
//   - Win when every box sits on a goal.
//
// Undo is unlimited (Sokoban's core accessibility aid); redo is bounded by the
// undo history. Reset restores the level's initial positions without clearing
// stars (the caller decides scoring).

use std::collections::HashSet;

use super::level::{Cell, Difficulty, Direction, Level};

/// Game phase — drives the UI shell (playing vs. won screen).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SokobanPhase {
    Playing,
    Won,
}

/// Result of a single move attempt — tells the UI which sound/animation to fire.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MoveOutcome {
    /// Player walked into an empty cell.
    Moved,
    /// Player pushed a box one cell.
    Pushed,
    /// Move blocked by a wall or an unpushable box.
    Blocked,
    /// This move completed the level (all boxes on goals).
    Won,
}

/// Reversible record of one player action. `to` is the player's post-move cell;
/// for a push it doubles as the box's pre-push cell.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum MoveRecord {
    Walk {
        from: (usize, usize),
        to: (usize, usize),
    },
    Push {
        from: (usize, usize),
        to: (usize, usize),
        box_to: (usize, usize),
    },
}

/// Live Sokoban state for the currently-loaded level.
#[derive(Clone, Debug)]
pub struct SokobanState {
    pub level: Level,
    pub boxes: HashSet<(usize, usize)>,
    pub player: (usize, usize),
    pub steps: u32,
    pub phase: SokobanPhase,
    pub hint_count: u32,
    /// True if the level was cleared via auto-solve (LOG-8 HintProvider L4).
    /// Forces 0★ (LOG-25): the level is marked complete but earns no stars.
    pub auto_solved: bool,
    pub status_message: Option<String>,
    undo_stack: Vec<MoveRecord>,
    redo_stack: Vec<MoveRecord>,
}

impl SokobanState {
    /// Load a level into a fresh playing state.
    pub fn new(level: Level) -> Self {
        let player = level.player;
        let boxes = level.boxes.iter().copied().collect();
        SokobanState {
            level,
            boxes,
            player,
            steps: 0,
            phase: SokobanPhase::Playing,
            hint_count: 0,
            auto_solved: false,
            status_message: None,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
        }
    }

    /// Load by level key from the built-in library. None if the key is unknown.
    pub fn from_key(key: &str) -> Option<Self> {
        super::level::find(key).map(Self::new)
    }

    /// Attempt to move the player in `dir`. Returns the outcome; mutates state
    /// only on a successful move/push. Pushing clears the redo stack (Sokoban
    /// convention: any new move after undo discards the redo branch).
    pub fn move_player(&mut self, dir: Direction) -> MoveOutcome {
        if self.phase == SokobanPhase::Won {
            return MoveOutcome::Blocked;
        }
        let target = add_delta(self.player, dir.delta());
        if self.level.is_wall(target.0, target.1) {
            return MoveOutcome::Blocked;
        }

        if self.boxes.contains(&target) {
            // Push: cell beyond the box must be inside the grid, non-wall, box-free.
            let beyond = add_delta(target, dir.delta());
            if self.level.is_wall(beyond.0, beyond.1) || self.boxes.contains(&beyond) {
                return MoveOutcome::Blocked;
            }
            self.boxes.remove(&target);
            self.boxes.insert(beyond);
            let from = self.player;
            self.player = target;
            self.steps += 1;
            self.redo_stack.clear();
            let record = MoveRecord::Push {
                from,
                to: target,
                box_to: beyond,
            };
            self.undo_stack.push(record);
            if self.is_won() {
                self.phase = SokobanPhase::Won;
                return MoveOutcome::Won;
            }
            MoveOutcome::Pushed
        } else {
            // Plain walk — target must be floor or goal (not wall, already checked).
            let from = self.player;
            self.player = target;
            self.steps += 1;
            self.redo_stack.clear();
            self.undo_stack.push(MoveRecord::Walk { from, to: target });
            MoveOutcome::Moved
        }
    }

    /// Undo the last move. Returns true if something was undone.
    pub fn undo(&mut self) -> bool {
        let Some(record) = self.undo_stack.pop() else {
            return false;
        };
        if self.phase == SokobanPhase::Won {
            self.phase = SokobanPhase::Playing;
        }
        match record {
            MoveRecord::Walk { from, to: _ } => {
                self.player = from;
            }
            MoveRecord::Push { from, to, box_to } => {
                self.player = from;
                self.boxes.remove(&box_to);
                self.boxes.insert(to);
            }
        }
        self.steps = self.steps.saturating_sub(1);
        self.redo_stack.push(record);
        true
    }

    /// Redo the last undone move. Returns true if something was redone.
    pub fn redo(&mut self) -> bool {
        let Some(record) = self.redo_stack.pop() else {
            return false;
        };
        match record {
            MoveRecord::Walk { from: _, to } => {
                self.player = to;
            }
            MoveRecord::Push { from: _, to, box_to } => {
                self.player = to;
                self.boxes.remove(&to);
                self.boxes.insert(box_to);
            }
        }
        self.steps += 1;
        self.undo_stack.push(record);
        if self.is_won() {
            self.phase = SokobanPhase::Won;
        }
        true
    }

    /// Reset to the level's initial positions. Does not clear undo history of
    /// prior sessions — it clears the stacks because the board is now foreign
    /// to them. Step count resets to 0 (reset never costs stars; that's a
    /// scoring-layer concern, not a state one).
    pub fn reset(&mut self) {
        self.boxes = self.level.boxes.iter().copied().collect();
        self.player = self.level.player;
        self.steps = 0;
        self.phase = SokobanPhase::Playing;
        self.hint_count = 0;
        self.auto_solved = false;
        self.undo_stack.clear();
        self.redo_stack.clear();
        self.status_message = None;
    }

    /// Win check: every box sits on a goal cell.
    pub fn is_won(&self) -> bool {
        self.boxes.iter().all(|&(r, c)| self.level.is_goal(r, c))
    }

    /// Boxes remaining to place on goals.
    pub fn boxes_remaining(&self) -> usize {
        self.boxes.iter().filter(|&&(r, c)| !self.level.is_goal(r, c)).count()
    }

    /// Static corner-deadlock detection: any box NOT on a goal that is wedged
    /// into a corner (two perpendicular wall neighbors) can never reach a goal.
    /// This is the MVP deadlock check; dynamic/freeze deadlocks land with LOG-8.
    pub fn is_deadlocked(&self) -> bool {
        self.deadlocked_boxes().iter().any(|&(r, c)| !self.level.is_goal(r, c))
    }

    /// Positions of boxes currently frozen in a wall corner (regardless of goal).
    pub fn deadlocked_boxes(&self) -> Vec<(usize, usize)> {
        self.boxes
            .iter()
            .copied()
            .filter(|&(r, c)| {
                if self.level.is_goal(r, c) {
                    return false;
                }
                let wall_up = self.level.is_wall(r.saturating_sub(1), c);
                let wall_down = self.level.cell(r + 1, c) == Cell::Wall;
                let wall_left = self.level.is_wall(r, c.saturating_sub(1));
                let wall_right = self.level.cell(r, c + 1) == Cell::Wall;
                (wall_up || wall_down) && (wall_left || wall_right)
            })
            .collect()
    }

    /// The level key, for persistence (best_steps lookup).
    pub fn level_key(&self) -> &str {
        &self.level.key
    }

    /// Par for the current level (None if unsolvable — shouldn't happen for
    /// shipped levels, which the library test guards).
    pub fn par(&self) -> Option<u32> {
        self.level.par()
    }

    /// Difficulty tier of the current level.
    pub fn difficulty(&self) -> Difficulty {
        self.level.difficulty
    }

    /// Star rating (LOG-25):
    /// - 0★ if not won, or if cleared via auto-solve (LOG-8 L4).
    /// - 3★ if won with zero hints used.
    /// - 2★ if won with steps <= par.
    /// - 1★ if won otherwise.
    ///
    /// Undo/reset never affect this — they don't touch `hint_count`, and the
    /// caller records the result only at the moment of victory.
    pub fn compute_stars(&self) -> u8 {
        if self.phase != SokobanPhase::Won || self.auto_solved {
            return 0;
        }
        if self.hint_count == 0 {
            return 3;
        }
        match self.par() {
            Some(par) if self.steps <= par => 2,
            _ => 1,
        }
    }

    /// Whether the player can currently undo.
    pub fn can_undo(&self) -> bool {
        !self.undo_stack.is_empty()
    }

    /// Whether the player can currently redo.
    pub fn can_redo(&self) -> bool {
        !self.redo_stack.is_empty()
    }
}

fn add_delta((r, c): (usize, usize), (dr, dc): (i32, i32)) -> (usize, usize) {
    (((r as i32) + dr) as usize, ((c as i32) + dc) as usize)
}

#[cfg(test)]
mod tests {
    use super::super::level::parse_xsb;
    use super::super::level::ALL_DIRECTIONS;
    use super::*;

    fn intro1() -> SokobanState {
        SokobanState::from_key("sokoban_intro_1").expect("intro 1 exists")
    }

    #[test]
    fn move_walks_into_empty_cell() {
        let mut s = intro1();
        // Intro 1: player (3,2). Move right -> (3,3), a floor cell.
        let from = s.player;
        let outcome = s.move_player(Direction::Right);
        assert_eq!(outcome, MoveOutcome::Moved);
        assert_eq!(s.player, (3, 3));
        assert_eq!(s.steps, 1);
        assert!(s.can_undo());
        assert!(!s.can_redo());
        // Undo restores.
        assert!(s.undo());
        assert_eq!(s.player, from);
        assert_eq!(s.steps, 0);
        assert!(!s.can_undo());
        assert!(s.can_redo());
    }

    #[test]
    fn move_blocked_by_wall() {
        let mut s = intro1();
        let before = (s.player, s.boxes.clone(), s.steps);
        // Player (3,2); down is row 4 = wall.
        let outcome = s.move_player(Direction::Down);
        assert_eq!(outcome, MoveOutcome::Blocked);
        assert_eq!(s.player, before.0);
        assert_eq!(s.boxes, before.1);
        assert_eq!(s.steps, before.2);
        assert!(!s.can_undo());
    }

    #[test]
    fn push_moves_box_and_player() {
        let mut s = intro1();
        // Intro 1: box (2,2), goal (2,1), player (3,2).
        // Walk R,U to (2,3), then push Left: box (2,2)->(2,1), player->(2,2).
        s.move_player(Direction::Right);
        s.move_player(Direction::Up);
        let outcome = s.move_player(Direction::Left);
        assert_eq!(outcome, MoveOutcome::Won, "pushing box onto the only goal wins");
        assert!(s.boxes.contains(&(2, 1)));
        assert_eq!(s.player, (2, 2));
        assert_eq!(s.phase, SokobanPhase::Won);
    }

    #[test]
    fn push_blocked_when_box_has_no_room() {
        // Box against a wall: player can't push it further into the wall.
        let xsb = "#####\n#@$ #\n#####";
        let lvl = parse_xsb("t", "T", Difficulty::Intro, xsb).expect("parses");
        let mut s = SokobanState::new(lvl);
        // Player (1,1), box (1,2). Push right: box (1,2)->(1,3) (floor), player->(1,2).
        assert_eq!(s.move_player(Direction::Right), MoveOutcome::Pushed);
        assert!(s.boxes.contains(&(1, 3)));
        // Push right again: box at (1,3), beyond (1,4) is wall -> Blocked.
        assert_eq!(s.move_player(Direction::Right), MoveOutcome::Blocked);
    }

    #[test]
    fn push_blocked_by_another_box() {
        // Two boxes in a row: can't push both.
        let xsb = "######\n#$$@ #\n######";
        let lvl = parse_xsb("t", "T", Difficulty::Intro, xsb).expect("parses");
        let mut s = SokobanState::new(lvl);
        // Player (1,3), boxes (1,1),(1,2). Push Left: target (1,2) has box, beyond (1,1) has box -> Blocked.
        assert_eq!(s.move_player(Direction::Left), MoveOutcome::Blocked);
        assert_eq!(s.steps, 0);
    }

    #[test]
    fn undo_reverses_push_exactly() {
        let mut s = intro1();
        s.move_player(Direction::Right);
        s.move_player(Direction::Up);
        s.move_player(Direction::Left); // push + win
        assert_eq!(s.phase, SokobanPhase::Won);
        assert!(s.undo());
        assert_eq!(s.phase, SokobanPhase::Playing);
        assert!(!s.boxes.contains(&(2, 1)));
        assert!(s.boxes.contains(&(2, 2)));
        assert_eq!(s.player, (2, 3));
        assert_eq!(s.steps, 2);
    }

    #[test]
    fn redo_replays_push_exactly() {
        let mut s = intro1();
        s.move_player(Direction::Right);
        s.move_player(Direction::Up);
        s.move_player(Direction::Left); // push -> won
        let won_boxes = s.boxes.clone();
        let won_player = s.player;
        s.undo();
        assert_ne!(s.boxes, won_boxes, "undo must change box positions");
        assert!(s.redo());
        assert_eq!(s.boxes, won_boxes);
        assert_eq!(s.player, won_player);
        assert_eq!(s.phase, SokobanPhase::Won);
    }

    #[test]
    fn new_move_after_undo_clears_redo() {
        let mut s = intro1();
        s.move_player(Direction::Right);
        s.undo();
        assert!(s.can_redo());
        // A new move in a different direction discards the redo branch.
        s.move_player(Direction::Up);
        assert!(!s.can_redo());
    }

    #[test]
    fn reset_restores_initial_positions() {
        let mut s = intro1();
        s.move_player(Direction::Right);
        s.move_player(Direction::Up);
        s.move_player(Direction::Left);
        s.reset();
        assert_eq!(s.player, s.level.player);
        let initial: HashSet<_> = s.level.boxes.iter().copied().collect();
        assert_eq!(s.boxes, initial);
        assert_eq!(s.steps, 0);
        assert_eq!(s.phase, SokobanPhase::Playing);
        assert!(!s.can_undo() && !s.can_redo());
    }

    #[test]
    fn corner_deadlock_detected() {
        // Box in a non-goal corner: walls up and left.
        let xsb = "#####\n#$  #\n#   #\n#@ .#\n#####";
        let lvl = parse_xsb("t", "T", Difficulty::Intro, xsb).expect("parses");
        let mut s = SokobanState::new(lvl);
        // Box (1,1): up=(0,1) wall, left=(1,0) wall -> corner deadlock.
        assert!(s.is_deadlocked());
        assert_eq!(s.deadlocked_boxes(), vec![(1, 1)]);
        // Undo/redo don't remove the deadlock (box hasn't moved).
        let _ = s.undo();
        assert!(!s.can_undo());
    }

    #[test]
    fn box_on_goal_is_not_deadlocked() {
        // Box already on a goal in a corner is fine (it's placed).
        let xsb = "#####\n#*  #\n#@  #\n#####";
        let lvl = parse_xsb("t", "T", Difficulty::Intro, xsb).expect("parses");
        let s = SokobanState::new(lvl);
        assert!(!s.is_deadlocked());
        assert!(s.deadlocked_boxes().is_empty());
    }

    #[test]
    fn win_requires_all_boxes_on_goals() {
        let xsb = "######\n#.  .#\n# $$ #\n# @  #\n######";
        let lvl = parse_xsb("t", "T", Difficulty::Intro, xsb).expect("parses");
        let mut s = SokobanState::new(lvl);
        // Two boxes, two goals. One box placed -> not yet won.
        assert!(!s.is_won());
        // Manually place one box on a goal.
        let boxes: Vec<_> = s.boxes.iter().copied().collect();
        s.boxes.remove(&boxes[0]);
        s.boxes.insert((1, 1)); // goal
        assert!(!s.is_won(), "one box placed, one still off-goal");
        s.boxes.remove(&boxes[1]);
        s.boxes.insert((1, 4)); // other goal
        assert!(s.is_won());
        assert_eq!(s.boxes_remaining(), 0);
    }

    #[test]
    fn level_key_and_par_exposed() {
        let s = intro1();
        assert_eq!(s.level_key(), "sokoban_intro_1");
        assert_eq!(s.par(), Some(4));
        assert_eq!(s.difficulty(), Difficulty::Intro);
    }

    #[test]
    fn from_unknown_key_returns_none() {
        assert!(SokobanState::from_key("nope").is_none());
    }

    #[test]
    fn all_directions_present() {
        assert_eq!(ALL_DIRECTIONS.len(), 4);
    }

    #[test]
    fn solve_full_intro1_via_moves() {
        // End-to-end: the documented solution R,U,L(push) wins intro 1.
        let mut s = SokobanState::from_key("sokoban_intro_1").unwrap();
        assert_eq!(s.move_player(Direction::Right), MoveOutcome::Moved);
        assert_eq!(s.move_player(Direction::Up), MoveOutcome::Moved);
        assert_eq!(s.move_player(Direction::Left), MoveOutcome::Won);
    }

    #[test]
    fn undo_on_empty_stack_preserves_won_phase() {
        // Regression: undo() returning false must NOT change phase from Won.
        let mut s = SokobanState::from_key("sokoban_intro_1").unwrap();
        s.move_player(Direction::Right);
        s.move_player(Direction::Up);
        s.move_player(Direction::Left);
        assert_eq!(s.phase, SokobanPhase::Won);
        // Clear the undo stack so the next undo is a no-op.
        s.undo_stack.clear();
        assert!(!s.undo());
        assert_eq!(s.phase, SokobanPhase::Won, "no-op undo must not flip phase");
    }

    #[test]
    fn reset_clears_hint_count() {
        // Regression: reset() must zero hint_count alongside steps/phase/stacks.
        let mut s = SokobanState::from_key("sokoban_intro_1").unwrap();
        s.hint_count = 5;
        s.move_player(Direction::Right);
        s.reset();
        assert_eq!(s.hint_count, 0);
        assert_eq!(s.steps, 0);
    }

    // --- LOG-25: star scoring ---

    fn win_intro1_zero_hints() -> SokobanState {
        // Intro 1 par = 4; the R,U,L(push) solution is 3 steps (<= par).
        let mut s = SokobanState::from_key("sokoban_intro_1").unwrap();
        s.move_player(Direction::Right);
        s.move_player(Direction::Up);
        s.move_player(Direction::Left);
        assert_eq!(s.phase, SokobanPhase::Won);
        s
    }

    #[test]
    fn stars_zero_if_not_won() {
        let s = SokobanState::from_key("sokoban_intro_1").unwrap();
        assert_eq!(s.compute_stars(), 0);
    }

    #[test]
    fn stars_three_for_zero_hints_under_par() {
        let s = win_intro1_zero_hints();
        assert_eq!(s.hint_count, 0);
        assert!(s.steps <= s.par().unwrap());
        assert_eq!(s.compute_stars(), 3);
    }

    #[test]
    fn stars_two_for_hints_used_under_par() {
        let mut s = win_intro1_zero_hints();
        // A hint was used during the run but steps are still within par.
        s.hint_count = 1;
        assert_eq!(s.compute_stars(), 2);
    }

    #[test]
    fn stars_one_for_hints_used_over_par() {
        let mut s = win_intro1_zero_hints();
        s.hint_count = 1;
        s.steps = s.par().unwrap() + 5;
        assert_eq!(s.compute_stars(), 1);
    }

    #[test]
    fn stars_zero_if_auto_solved() {
        let mut s = win_intro1_zero_hints();
        // Auto-solve forces 0★ even with zero hints and par steps.
        s.auto_solved = true;
        assert_eq!(s.compute_stars(), 0);
    }

    #[test]
    fn reset_clears_auto_solved() {
        let mut s = SokobanState::from_key("sokoban_intro_1").unwrap();
        s.auto_solved = true;
        s.reset();
        assert!(!s.auto_solved);
    }

    #[test]
    fn undo_does_not_touch_hint_count() {
        // Undo/reset never deduct stars because they don't touch hint_count.
        let mut s = SokobanState::from_key("sokoban_intro_1").unwrap();
        s.hint_count = 2;
        s.move_player(Direction::Right);
        s.undo();
        assert_eq!(s.hint_count, 2);
    }
}
