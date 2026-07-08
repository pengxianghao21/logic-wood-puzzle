// Sokoban persistence: bridges a win into MetaState's best_steps ledger.
//
// Sokoban scores by step count (the efficiency badge, LOG-9 07-04 delta), so it
// calls MetaState::record_steps here. The full completion (coins/stars/exp/
// cleared via ProgressionSink::complete_level) is wired when Sokoban joins the
// UI; until then Sokoban is a standalone tested module not in PuzzleApp.

use crate::meta::MetaState;

/// Record a level completion's step count, keeping the minimum.
pub fn record_win(meta: &mut MetaState, key: &str, steps: u32) {
    meta.record_steps(key, steps);
}

/// Look up the best (minimum) step count for a level.
pub fn best_steps_for(meta: &MetaState, key: &str) -> Option<u32> {
    meta.best_steps(key)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn record_win_keeps_minimum_steps() {
        let mut meta = MetaState::with_data_dir(None);
        assert_eq!(best_steps_for(&meta, "sokoban_intro_1"), None);
        record_win(&mut meta, "sokoban_intro_1", 10);
        assert_eq!(best_steps_for(&meta, "sokoban_intro_1"), Some(10));
        // Worse (more steps) does not overwrite.
        record_win(&mut meta, "sokoban_intro_1", 20);
        assert_eq!(best_steps_for(&meta, "sokoban_intro_1"), Some(10));
        // Better (fewer steps) does overwrite.
        record_win(&mut meta, "sokoban_intro_1", 3);
        assert_eq!(best_steps_for(&meta, "sokoban_intro_1"), Some(3));
    }

    #[test]
    fn record_win_keys_are_independent() {
        let mut meta = MetaState::with_data_dir(None);
        record_win(&mut meta, "sokoban_intro_1", 5);
        record_win(&mut meta, "sokoban_beginner_1", 12);
        assert_eq!(best_steps_for(&meta, "sokoban_intro_1"), Some(5));
        assert_eq!(best_steps_for(&meta, "sokoban_beginner_1"), Some(12));
    }
}
