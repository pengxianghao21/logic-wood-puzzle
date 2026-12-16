// Memory Match hint provider — implements the shared four-level `HintProvider`
// contract for `MemoryState`.
//
// All methods are pure queries over `&MemoryState` with no tier/coin/limit
// gating (the UI layer enforces `resolve_hint`, `charge_hint`, `hint_limit()`,
// and progressive L1 -> L2 -> L3 ordering before invoking these queries).
//
// - L1 (`l1_nudge`): card indices `[a, b]` of the first unmatched pair to flash.
// - L2 (`l2_direction`): first unflipped `FaceDown` card (and its `pattern_id`)
//   to briefly peek.
// - L3 (`l3_exact`): exact pair match `[a, b]` for the first unmatched pair.
// - L4 (`l4_solve`): full deterministic sequence of all remaining unmatched pairs.
//
// Every level returns `HintResult::DeadEnd` outside `MemoryPhase::Playing` or
// when no actionable unmatched pair/target remains.

use crate::core::{HintProvider, HintResult};

use super::state::{Card, CardState, MemoryPhase, MemoryState};

/// L2 direction hint for Memory Match: identifies an unflipped face-down card
/// to briefly peek together with its pattern identifier.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MemoryPeekHint {
    /// Linear deck index of the face-down card to reveal briefly.
    pub card_index: usize,
    /// Shared pair pattern identifier on that card (`0..pairs`).
    pub pattern_id: usize,
}

/// Exact pair match move (L3 returns one pair; L4 returns all remaining pairs).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MemoryPairMove {
    /// Linear deck indices of the two matching cards (`pair[0] < pair[1]`).
    pub pair: [usize; 2],
    /// Shared pair pattern identifier (`0..pairs`).
    pub pattern_id: usize,
}

/// Memory Match hint provider implementing `crate::core::HintProvider`.
#[derive(Clone, Copy, Debug, Default)]
pub struct MemoryHintProvider;

/// Collect all remaining unmatched pairs in deterministic ascending-index order.
///
/// Matches the ordering of `MemoryState::first_unmatched_pair`: the first entry
/// pairs the lowest-index unmatched card that has an unmatched partner.
fn collect_unmatched_pairs(cards: &[Card]) -> Vec<MemoryPairMove> {
    let mut paired = vec![false; cards.len()];
    let mut pairs = Vec::new();
    for i in 0..cards.len() {
        if paired[i] || cards[i].state == CardState::Matched {
            continue;
        }
        let pattern_id = cards[i].pattern_id;
        if let Some(j) = ((i + 1)..cards.len())
            .find(|&j| !paired[j] && cards[j].state != CardState::Matched && cards[j].pattern_id == pattern_id)
        {
            paired[i] = true;
            paired[j] = true;
            pairs.push(MemoryPairMove {
                pair: [i, j],
                pattern_id,
            });
        }
    }
    pairs
}

fn is_actionable(state: &MemoryState) -> bool {
    state.phase == MemoryPhase::Playing && state.matched_pairs < state.difficulty.pairs() && !state.cards.is_empty()
}

impl MemoryHintProvider {
    /// L1 nudge: return the two card indices of the first unmatched pair to
    /// flash (positions only, no pattern reveal).
    pub fn l1_nudge(state: &MemoryState) -> HintResult<Vec<usize>> {
        if !is_actionable(state) {
            return HintResult::DeadEnd;
        }
        match collect_unmatched_pairs(&state.cards).into_iter().next() {
            Some(pair_move) => HintResult::Ok(pair_move.pair.to_vec()),
            None => HintResult::DeadEnd,
        }
    }

    /// L2 direction: identify the first unflipped `FaceDown` card (not in
    /// `flipped_this_turn`) to briefly reveal, along with its `pattern_id`.
    pub fn l2_direction(state: &MemoryState) -> HintResult<MemoryPeekHint> {
        if !is_actionable(state) || collect_unmatched_pairs(&state.cards).is_empty() {
            return HintResult::DeadEnd;
        }
        let candidate = state.cards.iter().enumerate().find_map(|(card_index, card)| {
            if card.state == CardState::FaceDown && !state.flipped_this_turn.contains(&card_index) {
                Some(MemoryPeekHint {
                    card_index,
                    pattern_id: card.pattern_id,
                })
            } else {
                None
            }
        });
        match candidate {
            Some(hint) => HintResult::Ok(hint),
            None => HintResult::DeadEnd,
        }
    }

    /// L3 exact: return the next unmatched pair `[a, b]` to auto-match from
    /// the current board state.
    pub fn l3_exact(state: &MemoryState) -> HintResult<MemoryPairMove> {
        if !is_actionable(state) {
            return HintResult::DeadEnd;
        }
        match collect_unmatched_pairs(&state.cards).into_iter().next() {
            Some(pair_move) => HintResult::Ok(pair_move),
            None => HintResult::DeadEnd,
        }
    }

    /// L4 auto-solve: return the full deterministic sequence of all remaining
    /// unmatched pairs from the current board state.
    pub fn l4_solve(state: &MemoryState) -> HintResult<Vec<MemoryPairMove>> {
        if !is_actionable(state) {
            return HintResult::DeadEnd;
        }
        let pairs = collect_unmatched_pairs(&state.cards);
        if pairs.is_empty() {
            HintResult::DeadEnd
        } else {
            HintResult::Ok(pairs)
        }
    }
}

impl HintProvider for MemoryHintProvider {
    type State = MemoryState;
    type Highlight = usize;
    type Direction = MemoryPeekHint;
    type ExactMove = MemoryPairMove;

    fn key_decision_points(&self, state: &Self::State) -> HintResult<Vec<Self::Highlight>> {
        Self::l1_nudge(state)
    }

    fn direction_hint(&self, state: &Self::State) -> HintResult<Self::Direction> {
        Self::l2_direction(state)
    }

    fn exact_hint(&self, state: &Self::State) -> HintResult<Self::ExactMove> {
        Self::l3_exact(state)
    }

    fn full_solution(&self, state: &Self::State) -> HintResult<Vec<Self::ExactMove>> {
        Self::l4_solve(state)
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;
    use crate::games::memory::MemoryDifficulty;

    fn playing_state(difficulty: MemoryDifficulty, seed: u64) -> MemoryState {
        let mut s = MemoryState::new();
        s.start_game_seeded(difficulty, seed);
        if s.phase == MemoryPhase::Preview {
            s.tick(difficulty.preview_secs() + 0.01);
        }
        assert_eq!(s.phase, MemoryPhase::Playing);
        s
    }

    #[test]
    fn l1_nudge_returns_first_unmatched_pair_positions() {
        let s = playing_state(MemoryDifficulty::Easy, 42);
        match MemoryHintProvider::l1_nudge(&s) {
            HintResult::Ok(indices) => {
                assert_eq!(indices.len(), 2);
                let (a, b) = (indices[0], indices[1]);
                assert!(a < b);
                assert_ne!(s.cards[a].state, CardState::Matched);
                assert_ne!(s.cards[b].state, CardState::Matched);
                assert_eq!(s.cards[a].pattern_id, s.cards[b].pattern_id);
            }
            HintResult::DeadEnd => panic!("active game must produce an L1 hint"),
        }
    }

    #[test]
    fn l2_direction_picks_unflipped_face_down_card_and_skips_flipped() {
        let mut s = playing_state(MemoryDifficulty::Easy, 42);
        let first = match MemoryHintProvider::l2_direction(&s) {
            HintResult::Ok(peek) => peek,
            HintResult::DeadEnd => panic!("fresh playing board must yield an L2 peek target"),
        };
        assert_eq!(first.card_index, 0);
        assert_eq!(first.pattern_id, s.cards[0].pattern_id);

        // Flip card 0 face-up; L2 must skip it and select the next face-down card.
        assert!(s.flip_card(0));
        let second = match MemoryHintProvider::l2_direction(&s) {
            HintResult::Ok(peek) => peek,
            HintResult::DeadEnd => panic!("remaining face-down cards must yield an L2 target"),
        };
        assert_ne!(second.card_index, 0);
        assert_eq!(s.cards[second.card_index].state, CardState::FaceDown);
        assert!(!s.flipped_this_turn.contains(&second.card_index));
        assert_eq!(second.pattern_id, s.cards[second.card_index].pattern_id);
    }

    #[test]
    fn l2_returns_dead_end_when_no_face_down_cards_remain() {
        let mut s = playing_state(MemoryDifficulty::Beginner, 7);
        // Mark every card except one unmatched pair as Matched, and flip that pair FaceUp.
        let HintResult::Ok(last_pair) = MemoryHintProvider::l3_exact(&s) else {
            panic!("expected pair");
        };
        for (i, c) in s.cards.iter_mut().enumerate() {
            if i == last_pair.pair[0] || i == last_pair.pair[1] {
                c.state = CardState::FaceUp;
            } else {
                c.state = CardState::Matched;
            }
        }
        s.matched_pairs = s.difficulty.pairs() - 1;
        assert_eq!(MemoryHintProvider::l2_direction(&s), HintResult::DeadEnd);
        // L1 / L3 / L4 still recognize the remaining unmatched pair.
        assert_eq!(
            MemoryHintProvider::l1_nudge(&s),
            HintResult::Ok(last_pair.pair.to_vec())
        );
        assert_eq!(MemoryHintProvider::l3_exact(&s), HintResult::Ok(last_pair));
    }

    #[test]
    fn l3_exact_and_l4_solve_cover_all_remaining_pairs_cleanly() {
        let mut s = playing_state(MemoryDifficulty::Medium, 99);
        // Match one pair manually first to verify re-solving from current state.
        let HintResult::Ok(first) = MemoryHintProvider::l3_exact(&s) else {
            panic!("expected first pair");
        };
        assert!(s.flip_card(first.pair[0]));
        assert!(s.flip_card(first.pair[1]));
        assert_eq!(s.matched_pairs, 1);

        let HintResult::Ok(next_l3) = MemoryHintProvider::l3_exact(&s) else {
            panic!("expected next L3 pair");
        };
        let HintResult::Ok(full) = MemoryHintProvider::l4_solve(&s) else {
            panic!("expected full L4 solution");
        };

        assert_eq!(full.len(), s.difficulty.pairs() - 1);
        assert_eq!(full[0], next_l3, "L4 must begin with the exact same pair as L3");

        let mut seen = HashSet::new();
        for m in &full {
            let [a, b] = m.pair;
            assert!(a < b);
            assert!(
                seen.insert(a) && seen.insert(b),
                "all card indices in L4 must be disjoint"
            );
            assert_eq!(s.cards[a].pattern_id, m.pattern_id);
            assert_eq!(s.cards[b].pattern_id, m.pattern_id);
            assert!(s.flip_card(a));
            assert!(s.flip_card(b));
        }
        assert!(s.is_won(), "applying L4 moves must complete the round");
    }

    #[test]
    fn dead_end_outside_playing_and_when_no_unmatched_pairs_remain() {
        // DifficultySelection (empty state).
        let empty = MemoryState::new();
        assert_eq!(MemoryHintProvider::l1_nudge(&empty), HintResult::DeadEnd);
        assert_eq!(MemoryHintProvider::l2_direction(&empty), HintResult::DeadEnd);
        assert_eq!(MemoryHintProvider::l3_exact(&empty), HintResult::DeadEnd);
        assert_eq!(MemoryHintProvider::l4_solve(&empty), HintResult::DeadEnd);

        // Preview phase.
        let mut preview = MemoryState::new();
        preview.start_game_seeded(MemoryDifficulty::Beginner, 1);
        assert_eq!(preview.phase, MemoryPhase::Preview);
        assert_eq!(MemoryHintProvider::l1_nudge(&preview), HintResult::DeadEnd);
        assert_eq!(MemoryHintProvider::l2_direction(&preview), HintResult::DeadEnd);
        assert_eq!(MemoryHintProvider::l3_exact(&preview), HintResult::DeadEnd);
        assert_eq!(MemoryHintProvider::l4_solve(&preview), HintResult::DeadEnd);

        // Won phase (all pairs matched).
        let mut won = playing_state(MemoryDifficulty::Beginner, 1);
        won.auto_solve();
        assert_eq!(won.phase, MemoryPhase::Won);
        assert_eq!(MemoryHintProvider::l1_nudge(&won), HintResult::DeadEnd);
        assert_eq!(MemoryHintProvider::l2_direction(&won), HintResult::DeadEnd);
        assert_eq!(MemoryHintProvider::l3_exact(&won), HintResult::DeadEnd);
        assert_eq!(MemoryHintProvider::l4_solve(&won), HintResult::DeadEnd);

        // Playing phase with matched_pairs already at capacity.
        won.phase = MemoryPhase::Playing;
        assert_eq!(MemoryHintProvider::l1_nudge(&won), HintResult::DeadEnd);
        assert_eq!(MemoryHintProvider::l2_direction(&won), HintResult::DeadEnd);
        assert_eq!(MemoryHintProvider::l3_exact(&won), HintResult::DeadEnd);
        assert_eq!(MemoryHintProvider::l4_solve(&won), HintResult::DeadEnd);
    }

    #[test]
    fn trait_impl_matches_inherent_methods_and_is_deterministic() {
        let s = playing_state(MemoryDifficulty::Hard, 123);
        let provider = MemoryHintProvider;

        assert_eq!(provider.key_decision_points(&s), MemoryHintProvider::l1_nudge(&s));
        assert_eq!(provider.direction_hint(&s), MemoryHintProvider::l2_direction(&s));
        assert_eq!(provider.exact_hint(&s), MemoryHintProvider::l3_exact(&s));
        assert_eq!(provider.full_solution(&s), MemoryHintProvider::l4_solve(&s));

        // Deterministic across repeated calls.
        assert_eq!(provider.key_decision_points(&s), provider.key_decision_points(&s));
        assert_eq!(provider.direction_hint(&s), provider.direction_hint(&s));
        assert_eq!(provider.exact_hint(&s), provider.exact_hint(&s));
        assert_eq!(provider.full_solution(&s), provider.full_solution(&s));
    }
}
