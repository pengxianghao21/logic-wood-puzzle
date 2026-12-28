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

use crate::core::HintLevel;

use super::level::{Difficulty, Direction, Level};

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

/// Smooth short slide interpolation for the puppet and optional pushed crate (P4).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SokobanSlideAnim {
    pub player_from: (usize, usize),
    pub player_to: (usize, usize),
    pub box_move: Option<((usize, usize), (usize, usize))>,
    /// Normalized animation progress (`0.0..=1.0`, ~110ms duration).
    pub progress: f32,
}

/// Reversible record of one player action. `to` is the player's post-move cell;
/// for a push it doubles as the box's pre-push cell.
#[derive(Clone, Debug, PartialEq, Eq)]
enum MoveRecord {
    Walk {
        from: (usize, usize),
        to: (usize, usize),
        dir: Direction,
        prev_dir: Direction,
    },
    Push {
        from: (usize, usize),
        to: (usize, usize),
        box_to: (usize, usize),
        dir: Direction,
        prev_dir: Direction,
    },
    /// Snapshot before an in-progress Reset so accidental resets are 1-click Undo recoverable (P5).
    Reset {
        before_player: (usize, usize),
        before_boxes: Vec<(usize, usize)>,
        before_last_dir: Direction,
        before_steps: u32,
        before_hint_count: u32,
        before_max_hint: Option<HintLevel>,
    },
}

/// Live Sokoban state for the currently-loaded level.
#[derive(Clone, Debug)]
pub struct SokobanState {
    pub level: Level,
    pub boxes: HashSet<(usize, usize)>,
    pub player: (usize, usize),
    /// Facing direction of the carved wooden puppet character (default `Direction::Down`).
    pub last_dir: Direction,
    pub steps: u32,
    pub phase: SokobanPhase,
    pub hint_count: u32,
    /// Monotonic highest hint tier used during this attempt (drives star scoring).
    /// Reset only on `load_level` / `reset`.
    pub max_hint_used: Option<HintLevel>,
    /// Active hint target box coordinate for canvas highlight (L1/L2/L3).
    pub hint_box: Option<(usize, usize)>,
    /// Active hint direction arrow (L2 box push direction or L3 exact player move).
    pub hint_dir: Option<Direction>,
    /// Current escalating hint tier active on this board position (`0..=3`).
    pub hint_level: u8,
    pub status_message: Option<String>,
    /// Transient smooth movement interpolation between cells (P4).
    pub slide_anim: Option<SokobanSlideAnim>,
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
            last_dir: Direction::Down,
            steps: 0,
            phase: SokobanPhase::Playing,
            hint_count: 0,
            max_hint_used: None,
            hint_box: None,
            hint_dir: None,
            hint_level: 0,
            status_message: None,
            slide_anim: None,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
        }
    }

    /// Construct a fresh playing state from an arbitrary `Level` (built-in or custom pack).
    pub fn from_level(level: Level) -> Self {
        Self::new(level)
    }

    /// Replace the current level with a fresh playing state, clearing hint history.
    pub fn load_level(&mut self, level: Level) {
        *self = Self::new(level);
    }

    /// Clear transient active hint highlights and status text without touching
    /// `hint_count` or `max_hint_used`.
    pub fn clear_active_hint(&mut self) {
        self.hint_box = None;
        self.hint_dir = None;
        self.hint_level = 0;
        self.status_message = None;
    }

    /// Monotonically record the highest hint level used in this attempt
    /// (`None < L1 < L2 < L3 < L4`).
    pub fn record_hint_used(&mut self, level: HintLevel) {
        let should_update = match self.max_hint_used {
            None => true,
            Some(prev) => hint_level_rank(level) > hint_level_rank(prev),
        };
        if should_update {
            self.max_hint_used = Some(level);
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
            let prev_dir = self.last_dir;
            self.player = target;
            self.last_dir = dir;
            self.steps += 1;
            self.redo_stack.clear();
            self.clear_active_hint();
            let record = MoveRecord::Push {
                from,
                to: target,
                box_to: beyond,
                dir,
                prev_dir,
            };
            self.undo_stack.push(record);
            self.slide_anim = Some(SokobanSlideAnim {
                player_from: from,
                player_to: target,
                box_move: Some((target, beyond)),
                progress: 0.0,
            });
            if self.is_won() {
                self.phase = SokobanPhase::Won;
                return MoveOutcome::Won;
            }
            MoveOutcome::Pushed
        } else {
            // Plain walk — target must be floor or goal (not wall, already checked).
            let from = self.player;
            let prev_dir = self.last_dir;
            self.player = target;
            self.last_dir = dir;
            self.steps += 1;
            self.redo_stack.clear();
            self.clear_active_hint();
            self.undo_stack.push(MoveRecord::Walk {
                from,
                to: target,
                dir,
                prev_dir,
            });
            self.slide_anim = Some(SokobanSlideAnim {
                player_from: from,
                player_to: target,
                box_move: None,
                progress: 0.0,
            });
            MoveOutcome::Moved
        }
    }

    /// Advance the smooth puppet/crate slide interpolation by `dt_secs` (P4).
    pub fn tick_slide(&mut self, dt_secs: f32) {
        if let Some(ref mut anim) = self.slide_anim {
            anim.progress += dt_secs / 0.11;
            if anim.progress >= 1.0 {
                self.slide_anim = None;
            }
        }
    }

    /// Resolve a clicked board cell into `(direction, steps)` for direct manipulation (P2):
    /// - Distance 1 orthogonal cell: returns `Some((dir, 1))` (walk or box push).
    /// - Distance `>= 2` along same row or column with an unobstructed floor/goal corridor
    ///   (no walls and no boxes along the segment): returns `Some((dir, steps))`.
    pub fn straight_line_walk_steps(&self, target: (usize, usize)) -> Option<(Direction, usize)> {
        if self.phase == SokobanPhase::Won {
            return None;
        }
        let dr = target.0 as i32 - self.player.0 as i32;
        let dc = target.1 as i32 - self.player.1 as i32;
        let (dir, steps) = match (dr, dc) {
            (d, 0) if d < 0 => (Direction::Up, (-d) as usize),
            (d, 0) if d > 0 => (Direction::Down, d as usize),
            (0, d) if d < 0 => (Direction::Left, (-d) as usize),
            (0, d) if d > 0 => (Direction::Right, d as usize),
            _ => return None,
        };
        if steps == 1 {
            return Some((dir, 1));
        }
        // Multi-step straight walk requires every intermediate and destination tile to be
        // walkable and box-free so the player never unintentionally pushes boxes far away.
        let mut cur = self.player;
        for _ in 0..steps {
            cur = add_delta(cur, dir.delta());
            if self.level.is_wall(cur.0, cur.1) || self.boxes.contains(&cur) {
                return None;
            }
        }
        Some((dir, steps))
    }

    /// Undo the last move or accidental in-game reset. Returns true if something was undone.
    pub fn undo(&mut self) -> bool {
        let Some(record) = self.undo_stack.pop() else {
            return false;
        };
        if self.phase == SokobanPhase::Won {
            self.phase = SokobanPhase::Playing;
        }
        self.slide_anim = None;
        match &record {
            MoveRecord::Walk {
                from,
                to: _,
                dir: _,
                prev_dir,
            } => {
                self.player = *from;
                self.last_dir = *prev_dir;
                self.steps = self.steps.saturating_sub(1);
            }
            MoveRecord::Push {
                from,
                to,
                box_to,
                dir: _,
                prev_dir,
            } => {
                self.player = *from;
                self.last_dir = *prev_dir;
                self.boxes.remove(box_to);
                self.boxes.insert(*to);
                self.steps = self.steps.saturating_sub(1);
            }
            MoveRecord::Reset {
                before_player,
                before_boxes,
                before_last_dir,
                before_steps,
                before_hint_count,
                before_max_hint,
            } => {
                self.player = *before_player;
                self.boxes = before_boxes.iter().copied().collect();
                self.last_dir = *before_last_dir;
                self.steps = *before_steps;
                self.hint_count = *before_hint_count;
                self.max_hint_used = *before_max_hint;
            }
        }
        self.redo_stack.push(record);
        self.clear_active_hint();
        true
    }

    /// Redo the last undone move or reset. Returns true if something was redone.
    pub fn redo(&mut self) -> bool {
        let Some(record) = self.redo_stack.pop() else {
            return false;
        };
        self.slide_anim = None;
        match &record {
            MoveRecord::Walk {
                from: _,
                to,
                dir,
                prev_dir: _,
            } => {
                self.player = *to;
                self.last_dir = *dir;
                self.steps += 1;
            }
            MoveRecord::Push {
                from: _,
                to,
                box_to,
                dir,
                prev_dir: _,
            } => {
                self.player = *to;
                self.last_dir = *dir;
                self.boxes.remove(to);
                self.boxes.insert(*box_to);
                self.steps += 1;
            }
            MoveRecord::Reset { .. } => {
                self.boxes = self.level.boxes.iter().copied().collect();
                self.player = self.level.player;
                self.last_dir = Direction::Down;
                self.steps = 0;
                self.hint_count = 0;
                self.max_hint_used = None;
            }
        }
        self.undo_stack.push(record);
        self.clear_active_hint();
        if self.is_won() {
            self.phase = SokobanPhase::Won;
        }
        true
    }

    /// Reset to the level's initial positions. When resetting mid-game (`Playing` with
    /// progress), pushes a pre-reset snapshot onto `undo_stack` so accidental resets are
    /// 1-click Undo recoverable (P5). Replaying from `Won` starts cleanly with empty stacks.
    pub fn reset(&mut self) {
        let initial_boxes: HashSet<(usize, usize)> = self.level.boxes.iter().copied().collect();
        let recoverable = self.phase == SokobanPhase::Playing
            && (self.steps > 0 || self.player != self.level.player || self.boxes != initial_boxes);

        if recoverable {
            let mut before_boxes: Vec<(usize, usize)> = self.boxes.iter().copied().collect();
            before_boxes.sort_unstable();
            self.undo_stack.push(MoveRecord::Reset {
                before_player: self.player,
                before_boxes,
                before_last_dir: self.last_dir,
                before_steps: self.steps,
                before_hint_count: self.hint_count,
                before_max_hint: self.max_hint_used,
            });
            self.redo_stack.clear();
        } else {
            self.undo_stack.clear();
            self.redo_stack.clear();
        }

        self.boxes = initial_boxes;
        self.player = self.level.player;
        self.last_dir = Direction::Down;
        self.steps = 0;
        self.phase = SokobanPhase::Playing;
        self.hint_count = 0;
        self.max_hint_used = None;
        self.slide_anim = None;
        self.clear_active_hint();
    }

    /// Win check: every box sits on a goal cell.
    pub fn is_won(&self) -> bool {
        self.boxes.iter().all(|&(r, c)| self.level.is_goal(r, c))
    }

    /// Boxes remaining to place on goals.
    pub fn boxes_remaining(&self) -> usize {
        self.boxes.iter().filter(|&&(r, c)| !self.level.is_goal(r, c)).count()
    }

    /// Freeze-deadlock detection: returns true if any box NOT on a goal is
    /// permanently immobilized on both axes by walls or other frozen boxes
    /// (covering single-box corners, two-box wall locks, and 2×2 clusters).
    pub fn is_deadlocked(&self) -> bool {
        !self.deadlocked_boxes().is_empty()
    }

    /// Sorted positions of non-goal boxes currently immobilized in a freeze
    /// deadlock (single-box corner, multi-box wall lock, or 2×2 cluster).
    /// Out-of-bounds edges (row 0 / col 0 / past height or width) act as walls.
    pub fn deadlocked_boxes(&self) -> Vec<(usize, usize)> {
        let boxes: Vec<(usize, usize)> = self.boxes.iter().copied().collect();
        compute_deadlocked_boxes(&self.level, &boxes)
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

fn hint_level_rank(level: HintLevel) -> u8 {
    match level {
        HintLevel::L1 => 1,
        HintLevel::L2 => 2,
        HintLevel::L3 => 3,
        HintLevel::L4 => 4,
    }
}

/// Compute the greatest-fixpoint freeze mask over `boxes`.
///
/// Optimistically marks all boxes frozen, then iteratively unfreezes any box
/// that has at least one unblocked axis (neither neighbor on that axis is a
/// wall or a currently-frozen box). By Tarski's fixpoint theorem this
/// converges cleanly on cycles (two-box wall locks, 2×2 clusters, L-chains)
/// with zero false positives: no box remaining `true` can ever be pushed.
fn freeze_mask(level: &Level, boxes: &[(usize, usize)]) -> Vec<bool> {
    let mut frozen = vec![true; boxes.len()];
    let is_blocked = |coord: Option<(usize, usize)>, frozen: &[bool]| -> bool {
        let Some((r, c)) = coord else {
            return true; // out-of-bounds edge acts as a wall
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

/// Return sorted coordinates of all off-goal boxes in a freeze deadlock.
pub(crate) fn compute_deadlocked_boxes(level: &Level, boxes: &[(usize, usize)]) -> Vec<(usize, usize)> {
    if boxes.is_empty() {
        return Vec::new();
    }
    let frozen = freeze_mask(level, boxes);
    let mut result: Vec<(usize, usize)> = boxes
        .iter()
        .enumerate()
        .filter_map(|(i, &(r, c))| (frozen[i] && !level.is_goal(r, c)).then_some((r, c)))
        .collect();
    result.sort_unstable();
    result
}

/// Fast predicate checking whether any off-goal box in `boxes` is freeze-deadlocked.
/// Used by the BFS hint solver to prune provably unsolvable branches losslessly.
pub(crate) fn has_freeze_deadlock(level: &Level, boxes: &[(usize, usize)]) -> bool {
    if boxes.is_empty() {
        return false;
    }
    let frozen = freeze_mask(level, boxes);
    boxes
        .iter()
        .enumerate()
        .any(|(i, &(r, c))| frozen[i] && !level.is_goal(r, c))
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
        let xsb = "#####\n#@$ #\n#.  #\n#####";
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
        let xsb = "######\n#$$@ #\n#..  #\n######";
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
    fn reset_mid_game_is_undo_and_redo_recoverable() {
        let mut s = intro1();
        assert_eq!(s.move_player(Direction::Right), MoveOutcome::Moved);
        assert_eq!(s.move_player(Direction::Up), MoveOutcome::Moved);
        assert_eq!(s.phase, SokobanPhase::Playing);
        let saved_player = s.player;
        let saved_boxes = s.boxes.clone();
        let saved_steps = s.steps;

        s.reset();
        assert_eq!(s.player, s.level.player);
        assert_eq!(s.steps, 0);
        assert!(s.can_undo(), "mid-game Reset must push a recoverable snapshot (P5)");

        // 1-click Undo recovers exact pre-reset board & step count.
        assert!(s.undo());
        assert_eq!(s.player, saved_player);
        assert_eq!(s.boxes, saved_boxes);
        assert_eq!(s.steps, saved_steps);

        // Redo reapplies Reset cleanly.
        assert!(s.redo());
        assert_eq!(s.player, s.level.player);
        assert_eq!(s.steps, 0);
    }

    #[test]
    fn straight_line_walk_steps_checks_clear_corridors() {
        let xsb = ["#######", "#@   .#", "#  $  #", "#######"].join("\n");
        let lvl = parse_xsb("corridor", "Corridor", Difficulty::Intro, &xsb).expect("parses");
        let s = SokobanState::new(lvl);
        // Player at (1,1): (1,2) is distance 1, (1,4) is 3 clear floor steps right.
        assert_eq!(s.straight_line_walk_steps((1, 2)), Some((Direction::Right, 1)));
        assert_eq!(s.straight_line_walk_steps((1, 4)), Some((Direction::Right, 3)));
        // Wall at (1,6) blocked.
        assert_eq!(s.straight_line_walk_steps((1, 6)), None);
        // Diagonal (2,2) ignored.
        assert_eq!(s.straight_line_walk_steps((2, 2)), None);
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
    fn corner_deadlock_detected_at_zero_boundaries() {
        // Box at (0, 0) on a borderless map: out-of-bounds top and left edges
        // act as walls, so (0, 0) must be detected as a corner deadlock.
        let xsb = "$  \n @.\n   ";
        let lvl = parse_xsb("edge0", "Edge0", Difficulty::Intro, xsb).expect("parses");
        let s = SokobanState::new(lvl);
        assert!(s.is_deadlocked());
        assert_eq!(s.deadlocked_boxes(), vec![(0, 0)]);

        // Box at row 0 against a right wall (0, 2): top edge + right wall -> deadlock.
        let xsb_top = " $#\n@.#\n###";
        let lvl_top = parse_xsb("edge_r0", "EdgeR0", Difficulty::Intro, xsb_top).expect("parses");
        let s_top = SokobanState::new(lvl_top);
        assert!(s_top.is_deadlocked());
        assert_eq!(s_top.deadlocked_boxes(), vec![(0, 1)]);

        // Box at col 0 against a bottom wall (2, 0): left edge + bottom wall -> deadlock.
        let xsb_left = " @.\n$  \n###";
        let lvl_left = parse_xsb("edge_c0", "EdgeC0", Difficulty::Intro, xsb_left).expect("parses");
        let s_left = SokobanState::new(lvl_left);
        assert!(s_left.is_deadlocked());
        assert_eq!(s_left.deadlocked_boxes(), vec![(1, 0)]);
    }

    #[test]
    fn reset_clears_hint_count() {
        // Regression: reset() must zero hint_count, max_hint_used, and active hints.
        let mut s = SokobanState::from_key("sokoban_intro_1").unwrap();
        s.hint_count = 5;
        s.record_hint_used(HintLevel::L3);
        s.hint_box = Some((2, 2));
        s.hint_dir = Some(Direction::Left);
        s.hint_level = 3;
        s.move_player(Direction::Right);
        // Move clears active hint highlight but preserves monotonic max_hint_used.
        assert_eq!(s.hint_box, None);
        assert_eq!(s.hint_dir, None);
        assert_eq!(s.hint_level, 0);
        assert_eq!(s.max_hint_used, Some(HintLevel::L3));

        s.reset();
        assert_eq!(s.hint_count, 0);
        assert_eq!(s.max_hint_used, None);
        assert_eq!(s.hint_box, None);
        assert_eq!(s.hint_dir, None);
        assert_eq!(s.hint_level, 0);
        assert_eq!(s.steps, 0);
    }

    #[test]
    fn two_box_against_wall_deadlock_off_goal_flagged() {
        // Two horizontally adjacent boxes pressed against the top wall, both off-goal.
        let xsb = "######\n# $$ #\n# .. #\n# @  #\n######";
        let lvl = parse_xsb("wall2_off", "Wall2Off", Difficulty::Beginner, xsb).expect("parses");
        let s = SokobanState::new(lvl);
        assert!(s.is_deadlocked());
        assert_eq!(s.deadlocked_boxes(), vec![(1, 2), (1, 3)]);

        // One box on a goal and the adjacent box off-goal against the same wall:
        // both boxes are frozen, so the off-goal box is deadlocked.
        let xsb_mixed = "######\n# *$ #\n# .  #\n# @  #\n######";
        let lvl_mixed = parse_xsb("wall2_mix", "Wall2Mix", Difficulty::Beginner, xsb_mixed).expect("parses");
        let s_mixed = SokobanState::new(lvl_mixed);
        assert!(s_mixed.is_deadlocked());
        assert_eq!(s_mixed.deadlocked_boxes(), vec![(1, 3)]);

        // Two vertically adjacent boxes pressed against the left wall, both off-goal.
        let xsb_vert = "#####\n# . #\n#$  #\n#$@ #\n# . #\n#####";
        let lvl_vert = parse_xsb("wall2_vert", "Wall2Vert", Difficulty::Beginner, xsb_vert).expect("parses");
        let s_vert = SokobanState::new(lvl_vert);
        assert!(s_vert.is_deadlocked());
        assert_eq!(s_vert.deadlocked_boxes(), vec![(2, 1), (3, 1)]);
    }

    #[test]
    fn two_box_against_wall_both_on_goal_not_flagged() {
        // Two boxes pressed against a wall, both already on goals: valid solved cluster.
        let xsb = "######\n# ** #\n# @  #\n######";
        let lvl = parse_xsb("wall2_goal", "Wall2Goal", Difficulty::Beginner, xsb).expect("parses");
        let s = SokobanState::new(lvl);
        assert!(!s.is_deadlocked());
        assert!(s.deadlocked_boxes().is_empty());
    }

    #[test]
    fn two_adjacent_boxes_in_open_space_not_flagged() {
        // Adjacent boxes away from walls can still be pushed perpendicularly: no false positive.
        let xsb = "######\n# .. #\n# $$ #\n# @  #\n######";
        let lvl = parse_xsb("open2", "Open2", Difficulty::Beginner, xsb).expect("parses");
        let s = SokobanState::new(lvl);
        assert!(!s.is_deadlocked());
        assert!(s.deadlocked_boxes().is_empty());

        // One box has a wall above, but its neighbor is completely unblocked vertically,
        // so the neighbor can move away and free the first box -> not deadlocked.
        let xsb_free = "#######\n#  #  #\n# $$  #\n# ..@ #\n#######";
        let lvl_free = parse_xsb("half_wall", "HalfWall", Difficulty::Beginner, xsb_free).expect("parses");
        let s_free = SokobanState::new(lvl_free);
        assert!(!s_free.is_deadlocked());
        assert!(s_free.deadlocked_boxes().is_empty());
    }

    #[test]
    fn two_by_two_box_cluster_deadlock_detected() {
        // 2x2 cluster of four off-goal boxes in open floor: mutually frozen on both axes.
        let xsb = "######\n#....#\n# $$ #\n# $$ #\n# @  #\n######";
        let lvl = parse_xsb("quad", "Quad", Difficulty::Beginner, xsb).expect("parses");
        let s = SokobanState::new(lvl);
        assert!(s.is_deadlocked());
        assert_eq!(s.deadlocked_boxes(), vec![(2, 2), (2, 3), (3, 2), (3, 3)]);

        // 2x2 cluster composed of 3 boxes and 1 protruding wall (all off-goal).
        let xsb_wall_quad = "#######\n# ... #\n#  #$ #\n#  $$ #\n# @   #\n#######";
        let lvl_wq = parse_xsb("wall_quad", "WallQuad", Difficulty::Beginner, xsb_wall_quad).expect("parses");
        let s_wq = SokobanState::new(lvl_wq);
        assert!(s_wq.is_deadlocked());
        assert_eq!(s_wq.deadlocked_boxes(), vec![(2, 4), (3, 3), (3, 4)]);

        // 2x2 cluster where all four boxes sit on goals: not deadlocked.
        let xsb_goal_quad = "######\n#    #\n# ** #\n# ** #\n# @  #\n######";
        let lvl_gq = parse_xsb("goal_quad", "GoalQuad", Difficulty::Beginner, xsb_goal_quad).expect("parses");
        let s_gq = SokobanState::new(lvl_gq);
        assert!(!s_gq.is_deadlocked());
        assert!(s_gq.deadlocked_boxes().is_empty());
    }

    #[test]
    fn all_shipped_levels_have_zero_initial_deadlocks() {
        let lib = super::super::level::library();
        assert_eq!(lib.len(), 54);
        for level in lib {
            let key = level.key.clone();
            let s = SokobanState::new(level);
            assert!(
                s.deadlocked_boxes().is_empty(),
                "shipped level {key} must have zero deadlocked boxes at initial state, got {:?}",
                s.deadlocked_boxes()
            );
            assert!(
                !s.is_deadlocked(),
                "shipped level {key} must not be deadlocked initially"
            );
        }
    }

    #[test]
    fn from_level_plays_custom_pack_level_seamlessly() {
        let xsb = "#####\n#.$ #\n# @ #\n#####";
        let custom = parse_xsb("pack_demo_1", "Demo", Difficulty::Intermediate, xsb).expect("parses");
        let mut s = SokobanState::from_level(custom);
        assert_eq!(s.level_key(), "pack_demo_1");
        assert_eq!(s.difficulty(), Difficulty::Intermediate);
        assert_eq!(s.par(), Some(4));
        assert!(!s.is_deadlocked());

        assert_eq!(s.move_player(Direction::Right), MoveOutcome::Moved);
        assert_eq!(s.move_player(Direction::Up), MoveOutcome::Moved);
        assert_eq!(s.move_player(Direction::Left), MoveOutcome::Won);
        assert!(s.is_won());
        assert!(s.undo());
        assert!(!s.is_won());
        assert!(s.redo());
        assert!(s.is_won());
        s.reset();
        assert_eq!(s.steps, 0);
        assert_eq!(s.phase, SokobanPhase::Playing);
    }

    #[test]
    fn max_hint_used_is_monotonic_and_survives_undo_redo() {
        let mut s = intro1();
        assert_eq!(s.max_hint_used, None);
        s.record_hint_used(HintLevel::L2);
        assert_eq!(s.max_hint_used, Some(HintLevel::L2));
        // Lower tier does not regress max_hint_used.
        s.record_hint_used(HintLevel::L1);
        assert_eq!(s.max_hint_used, Some(HintLevel::L2));
        // Higher tier advances max_hint_used.
        s.record_hint_used(HintLevel::L3);
        assert_eq!(s.max_hint_used, Some(HintLevel::L3));

        // Move, undo, redo clear active hint highlight but never clear max_hint_used.
        s.hint_box = Some((2, 2));
        s.hint_dir = Some(Direction::Right);
        s.hint_level = 3;
        s.move_player(Direction::Right);
        assert_eq!(s.hint_level, 0);
        assert_eq!(s.max_hint_used, Some(HintLevel::L3));

        s.hint_box = Some((2, 2));
        s.hint_level = 1;
        assert!(s.undo());
        assert_eq!(s.hint_box, None);
        assert_eq!(s.hint_level, 0);
        assert_eq!(s.max_hint_used, Some(HintLevel::L3));

        s.hint_box = Some((2, 2));
        s.hint_level = 1;
        assert!(s.redo());
        assert_eq!(s.hint_box, None);
        assert_eq!(s.hint_level, 0);
        assert_eq!(s.max_hint_used, Some(HintLevel::L3));

        // load_level resets max_hint_used cleanly.
        let next_lvl = super::super::level::find("sokoban_intro_2").expect("intro 2 exists");
        s.load_level(next_lvl);
        assert_eq!(s.max_hint_used, None);
        assert_eq!(s.hint_count, 0);
    }

    #[test]
    fn last_dir_tracks_walks_pushes_undo_redo_and_reset() {
        let mut s = intro1();
        assert_eq!(s.last_dir, Direction::Down, "default facing direction is Down");

        // Blocked move (Down into wall) leaves last_dir unchanged.
        assert_eq!(s.move_player(Direction::Down), MoveOutcome::Blocked);
        assert_eq!(s.last_dir, Direction::Down);

        // Walk Right -> last_dir becomes Right.
        assert_eq!(s.move_player(Direction::Right), MoveOutcome::Moved);
        assert_eq!(s.last_dir, Direction::Right);

        // Blocked move (Right into wall) does not overwrite last_dir.
        assert_eq!(s.move_player(Direction::Right), MoveOutcome::Blocked);
        assert_eq!(s.last_dir, Direction::Right);

        // Walk Up -> last_dir becomes Up.
        assert_eq!(s.move_player(Direction::Up), MoveOutcome::Moved);
        assert_eq!(s.last_dir, Direction::Up);

        // Push Left (wins) -> last_dir becomes Left.
        assert_eq!(s.move_player(Direction::Left), MoveOutcome::Won);
        assert_eq!(s.last_dir, Direction::Left);

        // Undo push -> restores pre-push facing (Up).
        assert!(s.undo());
        assert_eq!(s.last_dir, Direction::Up);

        // Redo push -> reapplies push facing (Left).
        assert!(s.redo());
        assert_eq!(s.last_dir, Direction::Left);

        // Undo all 3 steps -> restores initial Down facing.
        assert!(s.undo());
        assert_eq!(s.last_dir, Direction::Up);
        assert!(s.undo());
        assert_eq!(s.last_dir, Direction::Right);
        assert!(s.undo());
        assert_eq!(s.last_dir, Direction::Down);

        // Reset restores Down after movement.
        s.move_player(Direction::Right);
        assert_eq!(s.last_dir, Direction::Right);
        s.reset();
        assert_eq!(s.last_dir, Direction::Down);
    }
}
