// Sokoban persistence: bridges a win into MetaState's best_steps + stars ledgers.
//
// Sokoban scores by step count, not time — so it does not use
// ProgressionSink::record_completion (which records elapsed_secs). Instead it
// calls MetaState::record_steps, added alongside best_times for this game.
// LOG-25 also records the star rating via ProgressionSink::record_stars.

use crate::core::ProgressionSink;
use crate::meta::MetaState;

/// Record a level completion: the step count (keeping the minimum) and the
/// star rating (keeping the per-level maximum). Both flow into MetaState.
pub fn record_win(meta: &mut MetaState, key: &str, steps: u32, stars: u8) {
    meta.record_steps(key, steps);
    meta.record_stars(key, stars);
}

/// Look up the best (minimum) step count for a level.
pub fn best_steps_for(meta: &MetaState, key: &str) -> Option<u32> {
    meta.best_steps(key)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn record_win_keeps_minimum_steps_and_maximum_stars() {
        let mut meta = MetaState::with_data_dir(None);
        assert_eq!(best_steps_for(&meta, "sokoban_intro_1"), None);
        assert_eq!(meta.stars("sokoban_intro_1"), 0);
        // First win: 10 steps, 1★.
        record_win(&mut meta, "sokoban_intro_1", 10, 1);
        assert_eq!(best_steps_for(&meta, "sokoban_intro_1"), Some(10));
        assert_eq!(meta.stars("sokoban_intro_1"), 1);
        // Worse steps + worse stars: neither overwrites.
        record_win(&mut meta, "sokoban_intro_1", 20, 0);
        assert_eq!(best_steps_for(&meta, "sokoban_intro_1"), Some(10));
        assert_eq!(meta.stars("sokoban_intro_1"), 1);
        // Better steps + better stars: both overwrite.
        record_win(&mut meta, "sokoban_intro_1", 3, 3);
        assert_eq!(best_steps_for(&meta, "sokoban_intro_1"), Some(3));
        assert_eq!(meta.stars("sokoban_intro_1"), 3);
    }

    #[test]
    fn record_win_keys_are_independent() {
        let mut meta = MetaState::with_data_dir(None);
        record_win(&mut meta, "sokoban_intro_1", 5, 3);
        record_win(&mut meta, "sokoban_beginner_1", 12, 2);
        assert_eq!(best_steps_for(&meta, "sokoban_intro_1"), Some(5));
        assert_eq!(meta.stars("sokoban_intro_1"), 3);
        assert_eq!(best_steps_for(&meta, "sokoban_beginner_1"), Some(12));
        assert_eq!(meta.stars("sokoban_beginner_1"), 2);
    }

    #[test]
    fn record_win_first_three_star_awards_shavings() {
        let mut meta = MetaState::with_data_dir(None);
        let before = meta.wood_shavings();
        record_win(&mut meta, "sokoban_intro_1", 3, 3);
        assert_eq!(meta.stars("sokoban_intro_1"), 3);
        assert!(meta.wood_shavings() > before, "first 3★ should award shavings");
    }
}
