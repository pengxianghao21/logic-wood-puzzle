// Memory Match game state — card-flip pairing puzzle.
//
// Pure logic (no rendering / no I/O): the state machine, difficulty config,
// layered hints, and star scoring. UI integration (Canvas, animation, sound)
// lands in a follow-up commit; this file is independently testable.

// Logic types are pub for the UI layer that ships in the follow-up commit.
// Until then they're only exercised by tests, so suppress dead-code lints on
// the whole module rather than annotating every field individually.
#![allow(dead_code)]

use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::core::Language;

// ---------------------------------------------------------------------------
// Card + difficulty + phase
// ---------------------------------------------------------------------------

/// Card visibility state in the memory-match state machine.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CardState {
    FaceDown,
    FaceUp,
    Matched,
}

/// A single card on the grid.
#[derive(Clone, Debug, PartialEq)]
pub struct Card {
    /// Which pair this card belongs to (0..pairs-1). Two cards share an id.
    pub pattern_id: usize,
    pub state: CardState,
}

/// Difficulty levels (PRD §四 难度曲线).
///
/// Grid sizes match the PRD: 4×3 → 4×4 → 6×4 → 6×5.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum MemoryDifficulty {
    /// 4×3 (6 pairs) — ages 4-6, unlimited hints.
    Beginner,
    /// 4×4 (8 pairs) — ages 7-9, 5 hints.
    Easy,
    /// 6×4 (12 pairs) — ages 10-12, 3 hints.
    Medium,
    /// 6×5 (15 pairs) — adult, 2 hints.
    Hard,
}

impl MemoryDifficulty {
    /// Grid dimensions as (rows, cols).
    pub fn grid(self) -> (usize, usize) {
        match self {
            Self::Beginner => (3, 4),
            Self::Easy => (4, 4),
            Self::Medium => (4, 6),
            Self::Hard => (5, 6),
        }
    }

    pub fn pairs(self) -> usize {
        let (rows, cols) = self.grid();
        rows * cols / 2
    }

    /// Hint allowance. `usize::MAX` means unlimited (Beginner).
    pub fn hint_limit(self) -> usize {
        match self {
            Self::Beginner => usize::MAX,
            Self::Easy => 5,
            Self::Medium => 3,
            Self::Hard => 2,
        }
    }

    /// Par time for 2★ (seconds). PRD §四.
    pub fn par_secs(self) -> f64 {
        match self {
            Self::Beginner => 60.0,
            Self::Easy => 90.0,
            Self::Medium => 150.0,
            Self::Hard => 240.0,
        }
    }

    /// Initial preview duration at game start (seconds). PRD §四: 0 means no
    /// preview (Medium/Hard skip straight to play).
    pub fn preview_secs(self) -> f64 {
        match self {
            Self::Beginner => 2.0,
            Self::Easy => 1.0,
            Self::Medium | Self::Hard => 0.0,
        }
    }

    /// How long a mismatched pair stays face-up before flipping back (seconds).
    /// PRD §四: decreases with difficulty.
    pub fn mismatch_show_secs(self) -> f64 {
        match self {
            Self::Beginner => 1.5,
            Self::Easy => 1.2,
            Self::Medium => 0.9,
            Self::Hard => 0.7,
        }
    }

    /// Stable key for best_times persistence.
    pub fn key(self) -> &'static str {
        match self {
            Self::Beginner => "memory_beginner",
            Self::Easy => "memory_easy",
            Self::Medium => "memory_medium",
            Self::Hard => "memory_hard",
        }
    }
}

/// Game phase.
#[derive(Clone, Debug, PartialEq)]
pub enum MemoryPhase {
    DifficultySelection,
    /// Brief peek at all cards face-up at the start.
    Preview,
    Playing,
    Won,
}

/// Hint tier (PRD §六).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HintLevel {
    /// Flash the positions of one unmatched pair (no pattern shown).
    L1,
    /// Briefly reveal one card's pattern.
    L2,
    /// Auto-match one pair.
    L3,
}

// ---------------------------------------------------------------------------
// RNG — tiny LCG, stdlib only, no new dependency.
// ponytail: avoids pulling in `rand` for a shuffle; deterministic from seed.
// ---------------------------------------------------------------------------

struct Lcg(u64);

impl Lcg {
    fn from_seed(seed: u64) -> Self {
        // Avoid the degenerate all-zero state.
        Self(seed | 1)
    }

    fn next_u64(&mut self) -> u64 {
        // Numerical Recipes constants — full-period 64-bit LCG.
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        self.0
    }

    /// Uniform index in `0..bound`, using the upper 32 bits to avoid LCG low-bit periodicity.
    fn gen_range(&mut self, bound: usize) -> usize {
        ((self.next_u64() >> 32) as usize) % bound
    }
}

fn fisher_yates_shuffle<T>(slice: &mut [T], rng: &mut Lcg) {
    for i in (1..slice.len()).rev() {
        let j = rng.gen_range(i + 1);
        slice.swap(i, j);
    }
}

// ---------------------------------------------------------------------------
// MemoryState
// ---------------------------------------------------------------------------

/// Memory match game state (Elm-model: pure data, mutations via methods).
#[derive(Debug)]
pub struct MemoryState {
    pub cards: Vec<Card>,
    pub rows: usize,
    pub cols: usize,
    pub phase: MemoryPhase,
    pub difficulty: MemoryDifficulty,
    /// Card indices currently face-up this turn (0, 1, or 2).
    pub flipped_this_turn: Vec<usize>,
    pub matched_pairs: usize,
    pub hint_count: usize,
    /// Highest hint tier unlocked so far (0=none, 1=after L1, 2=after L2,
    /// 3=after L3). PRD §六: hints must progress L1→L2→L3, never skip.
    pub hint_tier: u8,
    /// True if `auto_solve()` was used — forces 0★ (PRD §5.2).
    pub auto_solved: bool,
    pub elapsed_secs: f64,
    /// True while a mismatch is being shown — input locked until resolved.
    pub input_locked: bool,
    /// Remaining preview time (when phase == Preview).
    pub preview_remaining: f64,
    /// L1: pair indices to flash (UI clears after display).
    pub hint_flash: Option<[usize; 2]>,
    /// L2: card index to peek (UI clears after display).
    pub peek_target: Option<usize>,
    /// L1 flash remaining time (PRD §六: 0.8s). Cleared by `tick`.
    pub hint_flash_remaining: f64,
    /// L2 peek remaining time (PRD §六: 0.6s). Cleared by `tick`.
    pub peek_remaining: f64,
}

impl Default for MemoryState {
    fn default() -> Self {
        Self::new()
    }
}

impl MemoryState {
    /// Create a fresh state at the difficulty-selection screen.
    pub fn new() -> Self {
        MemoryState {
            cards: Vec::new(),
            rows: 0,
            cols: 0,
            phase: MemoryPhase::DifficultySelection,
            difficulty: MemoryDifficulty::Beginner,
            flipped_this_turn: Vec::new(),
            matched_pairs: 0,
            hint_count: 0,
            hint_tier: 0,
            auto_solved: false,
            elapsed_secs: 0.0,
            input_locked: false,
            preview_remaining: 0.0,
            hint_flash: None,
            peek_target: None,
            hint_flash_remaining: 0.0,
            peek_remaining: 0.0,
        }
    }

    /// Start a new game at `difficulty` with a time-seeded shuffle.
    pub fn start_game(&mut self, difficulty: MemoryDifficulty) {
        let seed = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(0xDEAD_BEEF_CAFE_BABE);
        self.start_game_seeded(difficulty, seed);
    }

    /// Start a new game with an explicit RNG seed — used by tests for
    /// deterministic card layouts.
    pub fn start_game_seeded(&mut self, difficulty: MemoryDifficulty, seed: u64) {
        let (rows, cols) = difficulty.grid();
        let pairs = difficulty.pairs();

        // Build the deck: two of each pattern_id.
        let mut cards: Vec<Card> = (0..pairs)
            .flat_map(|id| [id, id])
            .map(|pattern_id| Card {
                pattern_id,
                state: CardState::FaceDown,
            })
            .collect();

        fisher_yates_shuffle(&mut cards, &mut Lcg::from_seed(seed));

        self.cards = cards;
        self.rows = rows;
        self.cols = cols;
        self.difficulty = difficulty;
        self.matched_pairs = 0;
        self.hint_count = 0;
        self.elapsed_secs = 0.0;
        self.input_locked = false;
        self.flipped_this_turn.clear();
        self.hint_flash = None;
        self.peek_target = None;
        self.hint_flash_remaining = 0.0;
        self.peek_remaining = 0.0;
        self.hint_tier = 0;
        self.auto_solved = false;
        let preview = difficulty.preview_secs();
        self.preview_remaining = preview;
        // Medium/Hard have no preview (PRD §四) — go straight to Playing.
        self.phase = if preview > 0.0 {
            // PRD §四 "闪现": show all cards face-up during preview, then tick
            // flips them back to FaceDown when the preview timer elapses.
            for c in &mut self.cards {
                c.state = CardState::FaceUp;
            }
            MemoryPhase::Preview
        } else {
            MemoryPhase::Playing
        };
    }

    // --- turn logic --------------------------------------------------------

    /// Flip a face-down card. No-op if input is locked, the card is not
    /// face-down, or two cards are already up this turn. Returns `true` if the
    /// flip was accepted.
    ///
    /// When the second card is flipped: a match promotes both to `Matched` and
    /// clears the turn; a mismatch locks input and arms the show timer, so
    /// `tick` auto-resolves (flips both back) after `mismatch_show_secs`. The
    /// UI never has to arm the timer itself — `tick` is self-sufficient.
    pub fn flip_card(&mut self, index: usize) -> bool {
        if self.phase != MemoryPhase::Playing {
            return false;
        }
        if self.input_locked {
            return false;
        }
        if self.flipped_this_turn.len() >= 2 {
            return false;
        }
        if index >= self.cards.len() {
            return false;
        }
        if self.cards[index].state != CardState::FaceDown {
            return false;
        }

        self.cards[index].state = CardState::FaceUp;
        self.flipped_this_turn.push(index);
        // Clear transient hint visuals on any player action.
        self.hint_flash = None;
        self.peek_target = None;

        if self.flipped_this_turn.len() == 2 {
            let [a, b] = [self.flipped_this_turn[0], self.flipped_this_turn[1]];
            if self.cards[a].pattern_id == self.cards[b].pattern_id {
                // Match — resolve immediately.
                self.cards[a].state = CardState::Matched;
                self.cards[b].state = CardState::Matched;
                self.matched_pairs += 1;
                self.flipped_this_turn.clear();
                if self.matched_pairs == self.difficulty.pairs() {
                    self.phase = MemoryPhase::Won;
                }
            } else {
                // Mismatch — lock input and arm the show timer here so `tick`
                // is self-sufficient: it counts this down and auto-resolves
                // after `mismatch_show_secs`. preview_remaining is ≤0 after the
                // preview phase, so without arming, `tick` would resolve on the
                // very next frame and the player would never see the 2nd card.
                self.input_locked = true;
                self.preview_remaining = self.difficulty.mismatch_show_secs();
            }
        }
        true
    }

    /// Flip back a mismatched pair and unlock input. Called by the UI tick
    /// after `mismatch_show_secs` have elapsed.
    pub fn resolve_mismatch(&mut self) {
        if !self.input_locked || self.flipped_this_turn.len() != 2 {
            return;
        }
        for &i in &self.flipped_this_turn {
            if self.cards[i].state == CardState::FaceUp {
                self.cards[i].state = CardState::FaceDown;
            }
        }
        self.flipped_this_turn.clear();
        self.input_locked = false;
    }

    /// Advance the game clock by `dt` seconds. Handles preview countdown and
    /// mismatch auto-resolve so the UI just calls this every frame.
    pub fn tick(&mut self, dt: f64) {
        match self.phase {
            MemoryPhase::Preview => {
                self.preview_remaining -= dt;
                if self.preview_remaining <= 0.0 {
                    // Flip everything face-down and enter play.
                    for c in &mut self.cards {
                        c.state = CardState::FaceDown;
                    }
                    self.phase = MemoryPhase::Playing;
                }
            }
            MemoryPhase::Playing => {
                self.elapsed_secs += dt;
                // L1 flash / L2 peek auto-clear (PRD §六 timed visuals).
                if self.hint_flash_remaining > 0.0 {
                    self.hint_flash_remaining -= dt;
                    if self.hint_flash_remaining <= 0.0 {
                        self.hint_flash = None;
                    }
                }
                if self.peek_remaining > 0.0 {
                    self.peek_remaining -= dt;
                    if self.peek_remaining <= 0.0 {
                        self.peek_target = None;
                    }
                }
                if self.input_locked {
                    // Count down using a residual on preview_remaining field
                    // (repurposed as mismatch timer — kept simple to avoid a
                    // new field; preview is done by this point).
                    self.preview_remaining -= dt;
                    if self.preview_remaining <= 0.0 {
                        self.resolve_mismatch();
                    }
                }
            }
            MemoryPhase::Won | MemoryPhase::DifficultySelection => {}
        }
    }

    // --- hints (PRD §六) ---------------------------------------------------
    // PRD §六: hints progress strictly L1→L2→L3 (one button, monotonic tier).
    // hint_tier tracks the highest tier used; L1 requires tier 0, L2 requires
    // tier 1, L3 requires tier ≥2. After L3 the tier stays at 3 so further
    // hints are L3. Each use counts toward hint_limit (木屑 cost is a meta
    // concern, deferred — see PRD §六 代价 column).

    /// L1: reveal the positions of one unmatched pair (flash, no pattern).
    /// Only available as the first hint (PRD §六 tier progression).
    pub fn hint_l1(&mut self) -> Option<[usize; 2]> {
        if !self.can_hint() || self.hint_tier != 0 {
            return None;
        }
        let pair = self.first_unmatched_pair()?;
        self.hint_count += 1;
        self.hint_tier = 1;
        self.hint_flash = Some(pair);
        self.hint_flash_remaining = 0.8; // PRD §六: flash 0.8s
        Some(pair)
    }

    /// L2: briefly reveal one face-down card's pattern. Only available after
    /// L1 (PRD §六). Rejects Matched, FaceUp, and cards flipped this turn —
    /// L2 reveals an *unflipped* card (PRD §六).
    pub fn hint_l2(&mut self, target: usize) -> Option<usize> {
        if !self.can_hint() || self.hint_tier != 1 {
            return None;
        }
        if target >= self.cards.len() {
            return None;
        }
        if self.cards[target].state != CardState::FaceDown {
            return None;
        }
        if self.flipped_this_turn.contains(&target) {
            return None;
        }
        self.hint_count += 1;
        self.hint_tier = 2;
        self.peek_target = Some(target);
        self.peek_remaining = 0.6; // PRD §六: peek 0.6s
        Some(target)
    }

    /// L3: auto-match one pair. Only available after L2 (PRD §六).
    pub fn hint_l3(&mut self) -> Option<[usize; 2]> {
        if !self.can_hint() || self.hint_tier < 2 {
            return None;
        }
        let pair = self.first_unmatched_pair()?;
        let [a, b] = pair;
        self.cards[a].state = CardState::Matched;
        self.cards[b].state = CardState::Matched;
        self.matched_pairs += 1;
        self.hint_count += 1;
        self.hint_tier = 3;
        // Clear any face-up from this turn that aren't the matched pair.
        self.flipped_this_turn.retain(|&i| i != a && i != b);
        for &i in &self.flipped_this_turn {
            if self.cards[i].state == CardState::FaceUp {
                self.cards[i].state = CardState::FaceDown;
            }
        }
        self.flipped_this_turn.clear();
        self.input_locked = false;
        if self.matched_pairs == self.difficulty.pairs() {
            self.phase = MemoryPhase::Won;
        }
        Some(pair)
    }

    /// Auto-solve: match all remaining pairs at once. Forces 0★ (PRD §5.2/§六).
    pub fn auto_solve(&mut self) {
        if self.phase != MemoryPhase::Playing {
            return;
        }
        while let Some([a, b]) = self.first_unmatched_pair() {
            self.cards[a].state = CardState::Matched;
            self.cards[b].state = CardState::Matched;
            self.matched_pairs += 1;
        }
        self.flipped_this_turn.clear();
        self.input_locked = false;
        self.auto_solved = true;
        if self.matched_pairs == self.difficulty.pairs() {
            self.phase = MemoryPhase::Won;
        }
    }

    fn can_hint(&self) -> bool {
        self.phase == MemoryPhase::Playing
            && self.matched_pairs < self.difficulty.pairs()
            && self.hint_count < self.difficulty.hint_limit()
    }

    /// Find the first unmatched pair, returning their card indices.
    fn first_unmatched_pair(&self) -> Option<[usize; 2]> {
        let mut first: Option<usize> = None;
        for (i, card) in self.cards.iter().enumerate() {
            if card.state == CardState::FaceDown || card.state == CardState::FaceUp {
                if let Some(prev) = first {
                    if self.cards[prev].pattern_id == card.pattern_id {
                        return Some([prev, i]);
                    }
                }
                if first.is_none() {
                    first = Some(i);
                }
            }
        }
        None
    }

    // --- win / scoring -----------------------------------------------------

    pub fn is_won(&self) -> bool {
        self.phase == MemoryPhase::Won
    }

    /// Highest hint level used in the current game, mapped to `crate::core::HintLevel`.
    /// Returns `Some(L4)` if `auto_solve()` was used; otherwise maps `hint_tier`
    /// (`0 => None`, `1 => L1`, `2 => L2`, `>= 3 => L3`) for unified star scoring.
    pub fn max_hint_used(&self) -> Option<crate::core::HintLevel> {
        if self.auto_solved {
            Some(crate::core::HintLevel::L4)
        } else {
            match self.hint_tier {
                0 => None,
                1 => Some(crate::core::HintLevel::L1),
                2 => Some(crate::core::HintLevel::L2),
                _ => Some(crate::core::HintLevel::L3),
            }
        }
    }

    /// Star rating (PRD §5.2/§5.3):
    /// - 0★ if not won, or if `auto_solve()` was used (PRD §5.2: auto-solve =
    ///   no stars, level marked complete only).
    /// - Beginner (PRD §5.3): 3★ if zero hints, else 1★. No 2★ (timer hidden).
    /// - Other difficulties: 3★ = zero hints + under par; 2★ = under par;
    ///   1★ = cleared.
    pub fn compute_stars(&self) -> u8 {
        if !self.is_won() || self.auto_solved {
            return 0;
        }
        if self.difficulty == MemoryDifficulty::Beginner {
            return if self.hint_count == 0 { 3 } else { 1 };
        }
        let under_par = self.elapsed_secs <= self.difficulty.par_secs();
        match (self.hint_count, under_par) {
            (0, true) => 3,
            (0, false) | (_, true) => 2,
            (_, false) => 1,
        }
    }

    /// Persistence key for best_times.
    pub fn mode_key(&self) -> String {
        self.difficulty.key().to_string()
    }

    /// Reset to difficulty selection (abandon current game).
    pub fn reset(&mut self) {
        self.cards.clear();
        self.flipped_this_turn.clear();
        self.matched_pairs = 0;
        self.hint_count = 0;
        self.hint_tier = 0;
        self.auto_solved = false;
        self.elapsed_secs = 0.0;
        self.input_locked = false;
        self.hint_flash = None;
        self.peek_target = None;
        self.hint_flash_remaining = 0.0;
        self.peek_remaining = 0.0;
        self.preview_remaining = 0.0;
        self.rows = 0;
        self.cols = 0;
        self.phase = MemoryPhase::DifficultySelection;
    }
}

// ---------------------------------------------------------------------------
// i18n (minimal — full UI strings land with the rendering commit)
// ---------------------------------------------------------------------------

/// Type-safe i18n keys for the memory game.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(dead_code)]
pub enum MemoryI18nKey {
    Title,
    SelectDifficulty,
    Beginner,
    Easy,
    Medium,
    Hard,
    HintsUsed,
    Time,
    Pairs,
    Congrats,
    Hint,
    Reset,
    Back,
}

/// i18n string table for the memory game.
pub struct MemoryI18n;

impl MemoryI18n {
    pub fn t(lang: &Language, key: MemoryI18nKey) -> &'static str {
        use Language::*;
        use MemoryI18nKey::*;
        match (lang, key) {
            (Chinese, Title) => "记忆翻牌",
            (English, Title) => "Memory Match",
            (Chinese, SelectDifficulty) => "选择难度",
            (English, SelectDifficulty) => "Select Difficulty",
            (Chinese, Beginner) => "入门 (4×3)",
            (English, Beginner) => "Beginner (4×3)",
            (Chinese, Easy) => "初级 (4×4)",
            (English, Easy) => "Easy (4×4)",
            (Chinese, Medium) => "中级 (6×4)",
            (English, Medium) => "Medium (6×4)",
            (Chinese, Hard) => "高级 (6×5)",
            (English, Hard) => "Hard (6×5)",
            (Chinese, HintsUsed) => "提示",
            (English, HintsUsed) => "Hints",
            (Chinese, Time) => "时间",
            (English, Time) => "Time",
            (Chinese, Pairs) => "已配对",
            (English, Pairs) => "Pairs",
            (Chinese, Congrats) => "恭喜！全部配对完成！",
            (English, Congrats) => "Congratulations! All pairs matched!",
            (Chinese, Hint) => "提示",
            (English, Hint) => "Hint",
            (Chinese, Reset) => "重置",
            (English, Reset) => "Reset",
            (Chinese, Back) => "返回",
            (English, Back) => "Back",
        }
    }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    // --- difficulty config ---

    #[test]
    fn difficulty_grid_and_pairs() {
        assert_eq!(MemoryDifficulty::Beginner.grid(), (3, 4));
        assert_eq!(MemoryDifficulty::Beginner.pairs(), 6);
        assert_eq!(MemoryDifficulty::Easy.grid(), (4, 4));
        assert_eq!(MemoryDifficulty::Easy.pairs(), 8);
        assert_eq!(MemoryDifficulty::Medium.grid(), (4, 6));
        assert_eq!(MemoryDifficulty::Medium.pairs(), 12);
        assert_eq!(MemoryDifficulty::Hard.grid(), (5, 6));
        assert_eq!(MemoryDifficulty::Hard.pairs(), 15);
    }

    #[test]
    fn difficulty_hint_limits() {
        assert_eq!(MemoryDifficulty::Beginner.hint_limit(), usize::MAX);
        assert_eq!(MemoryDifficulty::Easy.hint_limit(), 5);
        assert_eq!(MemoryDifficulty::Medium.hint_limit(), 3);
        assert_eq!(MemoryDifficulty::Hard.hint_limit(), 2);
    }

    #[test]
    fn difficulty_keys_are_distinct() {
        let keys = [
            MemoryDifficulty::Beginner.key(),
            MemoryDifficulty::Easy.key(),
            MemoryDifficulty::Medium.key(),
            MemoryDifficulty::Hard.key(),
        ];
        let unique: std::collections::HashSet<_> = keys.iter().collect();
        assert_eq!(unique.len(), 4, "difficulty keys must be distinct");
    }

    // --- state machine: start + preview ---

    #[test]
    fn start_game_seeded_produces_correct_deck() {
        let mut s = MemoryState::new();
        s.start_game_seeded(MemoryDifficulty::Beginner, 42);
        assert_eq!(s.cards.len(), 12);
        assert_eq!(s.rows * s.cols, 12);
        assert_eq!(s.matched_pairs, 0);
        assert_eq!(s.phase, MemoryPhase::Preview);
        // Every pattern_id appears exactly twice.
        let mut counts = [0usize; 32];
        for c in &s.cards {
            counts[c.pattern_id] += 1;
        }
        for (i, &count) in counts.iter().take(6).enumerate() {
            assert_eq!(count, 2, "pattern {i} should appear twice");
        }
        assert_eq!(counts[6], 0);
    }

    #[test]
    fn preview_phase_shows_all_face_up_then_flips() {
        let mut s = MemoryState::new();
        s.start_game_seeded(MemoryDifficulty::Beginner, 1);
        // Regression (review #1): during preview all cards must be FaceUp
        // (PRD §四 "闪现"). Previously they stayed FaceDown — the player saw
        // only card backs and tick's flip-to-FaceDown was a no-op.
        assert_eq!(s.phase, MemoryPhase::Preview);
        for c in &s.cards {
            assert_eq!(c.state, CardState::FaceUp, "cards must be face-up during preview");
        }
        s.tick(s.difficulty.preview_secs() + 0.01);
        assert_eq!(s.phase, MemoryPhase::Playing);
        for c in &s.cards {
            assert_eq!(c.state, CardState::FaceDown);
        }
    }

    // --- state machine: flip / match / mismatch ---

    #[test]
    fn flip_first_card_accepted() {
        let mut s = MemoryState::new();
        s.start_game_seeded(MemoryDifficulty::Beginner, 7);
        s.tick(s.difficulty.preview_secs() + 0.01);
        assert!(s.flip_card(0));
        assert_eq!(s.cards[0].state, CardState::FaceUp);
        assert_eq!(s.flipped_this_turn, vec![0]);
    }

    #[test]
    fn flip_third_card_rejected() {
        let mut s = MemoryState::new();
        s.start_game_seeded(MemoryDifficulty::Beginner, 7);
        s.tick(s.difficulty.preview_secs() + 0.01);
        s.flip_card(0);
        s.flip_card(1);
        assert!(!s.flip_card(2), "third flip in one turn must be rejected");
    }

    #[test]
    fn flip_matched_card_rejected() {
        let mut s = MemoryState::new();
        s.start_game_seeded(MemoryDifficulty::Beginner, 7);
        s.tick(s.difficulty.preview_secs() + 0.01);
        s.cards[0].state = CardState::Matched;
        assert!(!s.flip_card(0));
    }

    #[test]
    fn flip_face_up_card_rejected() {
        let mut s = MemoryState::new();
        s.start_game_seeded(MemoryDifficulty::Beginner, 7);
        s.tick(s.difficulty.preview_secs() + 0.01);
        s.flip_card(0);
        assert!(!s.flip_card(0), "flipping an already face-up card is a no-op");
    }

    fn find_pair(s: &MemoryState) -> [usize; 2] {
        for i in 0..s.cards.len() {
            if s.cards[i].state != CardState::FaceDown {
                continue;
            }
            for j in (i + 1)..s.cards.len() {
                if s.cards[j].state != CardState::FaceDown {
                    continue;
                }
                if s.cards[i].pattern_id == s.cards[j].pattern_id {
                    return [i, j];
                }
            }
        }
        panic!("no unmatched pair found");
    }

    fn find_non_pair(s: &MemoryState) -> [usize; 2] {
        for i in 0..s.cards.len() {
            if s.cards[i].state != CardState::FaceDown {
                continue;
            }
            for j in (i + 1)..s.cards.len() {
                if s.cards[j].state != CardState::FaceDown {
                    continue;
                }
                if s.cards[i].pattern_id != s.cards[j].pattern_id {
                    return [i, j];
                }
            }
        }
        panic!("no unmatched non-pair found");
    }

    #[test]
    fn matching_pair_promotes_to_matched() {
        let mut s = MemoryState::new();
        s.start_game_seeded(MemoryDifficulty::Beginner, 99);
        s.tick(s.difficulty.preview_secs() + 0.01);
        let [a, b] = find_pair(&s);
        assert!(s.flip_card(a));
        assert!(s.flip_card(b));
        assert_eq!(s.cards[a].state, CardState::Matched);
        assert_eq!(s.cards[b].state, CardState::Matched);
        assert_eq!(s.matched_pairs, 1);
        assert!(s.flipped_this_turn.is_empty());
        assert!(!s.input_locked);
    }

    #[test]
    fn mismatch_locks_input_then_resolves() {
        let mut s = MemoryState::new();
        s.start_game_seeded(MemoryDifficulty::Beginner, 99);
        s.tick(s.difficulty.preview_secs() + 0.01);
        let [a, b] = find_non_pair(&s);
        assert!(s.flip_card(a));
        assert!(s.flip_card(b));
        assert!(s.input_locked, "mismatch must lock input");
        assert_eq!(s.flipped_this_turn.len(), 2);
        // Input locked — further flips rejected.
        assert!(!s.flip_card(0));
        // Regression (review #1): flip_card must arm the show timer itself;
        // otherwise preview_remaining stays ≤0 from preview and tick resolves
        // on the next frame, so the player never sees the 2nd card.
        s.tick(s.difficulty.mismatch_show_secs() - 0.01);
        assert!(s.input_locked, "mismatch must stay visible for the show period");
        assert_eq!(s.cards[a].state, CardState::FaceUp);
        assert_eq!(s.cards[b].state, CardState::FaceUp);
        s.tick(0.02);
        assert!(!s.input_locked, "input must unlock after mismatch resolves");
        assert_eq!(s.cards[a].state, CardState::FaceDown);
        assert_eq!(s.cards[b].state, CardState::FaceDown);
        assert!(s.flipped_this_turn.is_empty());
    }

    // --- win detection ---

    #[test]
    fn matching_all_pairs_wins() {
        let mut s = MemoryState::new();
        s.start_game_seeded(MemoryDifficulty::Beginner, 5);
        s.tick(s.difficulty.preview_secs() + 0.01);
        let pairs = s.difficulty.pairs();
        for _ in 0..pairs {
            let [a, b] = find_pair(&s);
            s.flip_card(a);
            s.flip_card(b);
        }
        assert!(s.is_won());
        assert_eq!(s.matched_pairs, pairs);
    }

    // --- hints ---

    #[test]
    fn hint_l1_reveals_unmatched_pair() {
        let mut s = MemoryState::new();
        s.start_game_seeded(MemoryDifficulty::Easy, 10);
        s.tick(s.difficulty.preview_secs() + 0.01);
        let pair = s.hint_l1().expect("should have a pair");
        assert_eq!(s.cards[pair[0]].pattern_id, s.cards[pair[1]].pattern_id);
        assert_ne!(s.cards[pair[0]].state, CardState::Matched);
        assert_eq!(s.hint_count, 1);
        assert_eq!(s.hint_flash, Some(pair));
    }

    #[test]
    fn hint_l3_auto_matches_a_pair() {
        let mut s = MemoryState::new();
        s.start_game_seeded(MemoryDifficulty::Easy, 10);
        s.tick(s.difficulty.preview_secs() + 0.01);
        // L3 requires L1→L2 first (PRD §六 tier progression).
        s.hint_l1();
        let peek = s.cards.iter().position(|c| c.state == CardState::FaceDown).unwrap();
        s.hint_l2(peek);
        let before = s.matched_pairs;
        let pair = s.hint_l3().expect("should auto-match");
        assert_eq!(s.cards[pair[0]].state, CardState::Matched);
        assert_eq!(s.cards[pair[1]].state, CardState::Matched);
        assert_eq!(s.matched_pairs, before + 1);
        assert_eq!(s.hint_count, 3);
    }

    #[test]
    fn hints_respect_limit() {
        let mut s = MemoryState::new();
        s.start_game_seeded(MemoryDifficulty::Hard, 10); // limit = 2
        s.tick(s.difficulty.preview_secs() + 0.01);
        assert!(s.hint_l1().is_some(), "L1 is hint #1");
        let peek = s.cards.iter().position(|c| c.state == CardState::FaceDown).unwrap();
        assert!(s.hint_l2(peek).is_some(), "L2 is hint #2");
        assert!(s.hint_l3().is_none(), "L3 would be hint #3, exceeding Hard limit of 2");
    }

    #[test]
    fn beginner_has_unlimited_hints() {
        let mut s = MemoryState::new();
        s.start_game_seeded(MemoryDifficulty::Beginner, 10);
        s.tick(s.difficulty.preview_secs() + 0.01);
        // Progress through L1→L2 first (PRD §六), then L3 clears the rest.
        s.hint_l1();
        let peek = s.cards.iter().position(|c| c.state == CardState::FaceDown).unwrap();
        s.hint_l2(peek);
        for _ in 0..50 {
            if s.matched_pairs >= s.difficulty.pairs() {
                break;
            }
            assert!(s.hint_l3().is_some(), "beginner hints should not run out");
        }
    }

    #[test]
    fn hint_blocked_outside_playing() {
        let mut s = MemoryState::new();
        s.start_game_seeded(MemoryDifficulty::Easy, 10);
        // Still in Preview.
        assert!(s.hint_l1().is_none());
    }

    #[test]
    fn hint_visuals_auto_clear_after_timeout() {
        // Regression (review #2): L1 flash + L2 peek must auto-clear via tick,
        // not persist forever.
        let mut s = MemoryState::new();
        s.start_game_seeded(MemoryDifficulty::Easy, 10);
        s.tick(s.difficulty.preview_secs() + 0.01);
        s.hint_l1();
        assert!(s.hint_flash.is_some());
        assert!(s.hint_flash_remaining > 0.0);
        // 0.8s flash — tick just under, still visible.
        s.tick(0.79);
        assert!(s.hint_flash.is_some(), "flash must persist for 0.8s");
        // Cross the threshold — cleared.
        s.tick(0.02);
        assert!(s.hint_flash.is_none(), "flash must clear after 0.8s");

        // L2 peek — same pattern (0.6s).
        let peek = s.cards.iter().position(|c| c.state == CardState::FaceDown).unwrap();
        s.hint_l2(peek);
        assert!(s.peek_target.is_some());
        s.tick(0.59);
        assert!(s.peek_target.is_some(), "peek must persist for 0.6s");
        s.tick(0.02);
        assert!(s.peek_target.is_none(), "peek must clear after 0.6s");
    }

    // --- star scoring ---

    #[test]
    fn stars_3_for_zero_hints_under_par() {
        let mut s = MemoryState::new();
        s.start_game_seeded(MemoryDifficulty::Beginner, 5);
        s.tick(s.difficulty.preview_secs() + 0.01);
        for _ in 0..s.difficulty.pairs() {
            let [a, b] = find_pair(&s);
            s.flip_card(a);
            s.flip_card(b);
        }
        s.elapsed_secs = s.difficulty.par_secs() - 1.0;
        assert_eq!(s.compute_stars(), 3);
    }

    #[test]
    fn stars_2_for_zero_hints_over_par() {
        let mut s = MemoryState::new();
        s.start_game_seeded(MemoryDifficulty::Easy, 5);
        s.tick(s.difficulty.preview_secs() + 0.01);
        for _ in 0..s.difficulty.pairs() {
            let [a, b] = find_pair(&s);
            s.flip_card(a);
            s.flip_card(b);
        }
        s.elapsed_secs = s.difficulty.par_secs() + 10.0;
        assert_eq!(s.compute_stars(), 2);
    }

    #[test]
    fn stars_2_for_hints_used_under_par() {
        let mut s = MemoryState::new();
        s.start_game_seeded(MemoryDifficulty::Easy, 5);
        s.tick(s.difficulty.preview_secs() + 0.01);
        // Advance tier L1→L2 so L3 is unlocked.
        s.hint_l1();
        let peek = s.cards.iter().position(|c| c.state == CardState::FaceDown).unwrap();
        s.hint_l2(peek);
        s.hint_l3();
        for _ in 0..s.difficulty.pairs() - 1 {
            let [a, b] = find_pair(&s);
            s.flip_card(a);
            s.flip_card(b);
        }
        s.elapsed_secs = s.difficulty.par_secs() - 5.0;
        assert_eq!(s.compute_stars(), 2);
    }

    #[test]
    fn stars_1_for_hints_used_over_par() {
        let mut s = MemoryState::new();
        s.start_game_seeded(MemoryDifficulty::Easy, 5);
        s.tick(s.difficulty.preview_secs() + 0.01);
        s.hint_l1();
        let peek = s.cards.iter().position(|c| c.state == CardState::FaceDown).unwrap();
        s.hint_l2(peek);
        s.hint_l3();
        for _ in 0..s.difficulty.pairs() - 1 {
            let [a, b] = find_pair(&s);
            s.flip_card(a);
            s.flip_card(b);
        }
        s.elapsed_secs = s.difficulty.par_secs() + 20.0;
        assert_eq!(s.compute_stars(), 1);
    }

    #[test]
    fn stars_0_if_not_won() {
        let s = MemoryState::new();
        assert_eq!(s.compute_stars(), 0);
    }

    // --- PRD §四 difficulty params (review #2) ---

    #[test]
    fn difficulty_params_match_prd() {
        use MemoryDifficulty::*;
        // (preview_secs, mismatch_show_secs, par_secs)
        assert_eq!(
            (
                Beginner.preview_secs(),
                Beginner.mismatch_show_secs(),
                Beginner.par_secs()
            ),
            (2.0, 1.5, 60.0)
        );
        assert_eq!(
            (Easy.preview_secs(), Easy.mismatch_show_secs(), Easy.par_secs()),
            (1.0, 1.2, 90.0)
        );
        assert_eq!(
            (Medium.preview_secs(), Medium.mismatch_show_secs(), Medium.par_secs()),
            (0.0, 0.9, 150.0)
        );
        assert_eq!(
            (Hard.preview_secs(), Hard.mismatch_show_secs(), Hard.par_secs()),
            (0.0, 0.7, 240.0)
        );
    }

    #[test]
    fn medium_and_hard_skip_preview() {
        for &d in &[MemoryDifficulty::Medium, MemoryDifficulty::Hard] {
            let mut s = MemoryState::new();
            s.start_game_seeded(d, 1);
            assert_eq!(s.phase, MemoryPhase::Playing, "{d:?} must skip preview");
        }
    }

    // --- PRD §5.3 beginner star cap (review #3) ---

    #[test]
    fn beginner_with_hints_never_gets_2_stars() {
        let mut s = MemoryState::new();
        s.start_game_seeded(MemoryDifficulty::Beginner, 5);
        s.tick(s.difficulty.preview_secs() + 0.01);
        s.hint_l1();
        let peek = s.cards.iter().position(|c| c.state == CardState::FaceDown).unwrap();
        s.hint_l2(peek);
        s.hint_l3();
        for _ in 0..s.difficulty.pairs() - 1 {
            let [a, b] = find_pair(&s);
            s.flip_card(a);
            s.flip_card(b);
        }
        // Beginner with hints: 1★ regardless of time (PRD §5.3).
        s.elapsed_secs = s.difficulty.par_secs() - 100.0;
        assert_eq!(s.compute_stars(), 1);
        s.elapsed_secs = s.difficulty.par_secs() + 100.0;
        assert_eq!(s.compute_stars(), 1);
    }

    #[test]
    fn beginner_zero_hints_always_3_stars() {
        let mut s = MemoryState::new();
        s.start_game_seeded(MemoryDifficulty::Beginner, 5);
        s.tick(s.difficulty.preview_secs() + 0.01);
        for _ in 0..s.difficulty.pairs() {
            let [a, b] = find_pair(&s);
            s.flip_card(a);
            s.flip_card(b);
        }
        // Time irrelevant for beginner 3★ (PRD §5.3).
        s.elapsed_secs = s.difficulty.par_secs() + 999.0;
        assert_eq!(s.compute_stars(), 3);
    }

    // --- PRD §六 hint tier progression (review #4) ---

    #[test]
    fn hint_tier_must_progress_l1_l2_l3() {
        let mut s = MemoryState::new();
        s.start_game_seeded(MemoryDifficulty::Easy, 10);
        s.tick(s.difficulty.preview_secs() + 0.01);
        // Can't skip to L2 or L3 before L1.
        assert!(s.hint_l2(0).is_none(), "L2 blocked before L1");
        assert!(s.hint_l3().is_none(), "L3 blocked before L1");
        // L1 unlocks L2.
        assert!(s.hint_l1().is_some());
        assert!(s.hint_l3().is_none(), "L3 blocked before L2");
        // L1 can't be called twice.
        assert!(s.hint_l1().is_none(), "L1 blocked after first use");
        // L2 unlocks L3.
        let peek = s.cards.iter().position(|c| c.state == CardState::FaceDown).unwrap();
        assert!(s.hint_l2(peek).is_some());
        assert!(s.hint_l2(peek).is_none(), "L2 blocked after first use");
        // L3 now usable, stays usable.
        assert!(s.hint_l3().is_some());
        assert!(s.hint_l3().is_some(), "L3 reusable after unlock");
    }

    // --- PRD §六 L2 rejects face-up (review #6) ---

    #[test]
    fn hint_l2_rejects_face_up_card() {
        let mut s = MemoryState::new();
        s.start_game_seeded(MemoryDifficulty::Easy, 10);
        s.tick(s.difficulty.preview_secs() + 0.01);
        s.hint_l1(); // unlock L2
                     // Flip a card face-up, then try to L2-peek it — must be rejected.
        s.flip_card(0);
        assert!(s.hint_l2(0).is_none(), "L2 must reject a FaceUp card");
        // A different face-down card is fine.
        let down = s
            .cards
            .iter()
            .skip(1)
            .position(|c| c.state == CardState::FaceDown)
            .unwrap();
        assert!(s.hint_l2(down + 1).is_some());
    }

    // --- PRD §5.2/§六 auto-solve (review #7) ---

    #[test]
    fn auto_solve_completes_game_with_zero_stars() {
        let mut s = MemoryState::new();
        s.start_game_seeded(MemoryDifficulty::Medium, 10);
        s.tick(s.difficulty.preview_secs() + 0.01);
        assert!(!s.is_won());
        s.auto_solve();
        assert!(s.is_won(), "auto_solve must match all pairs");
        assert!(s.auto_solved);
        assert_eq!(s.compute_stars(), 0, "auto-solve forces 0★ (PRD §5.2)");
    }

    #[test]
    fn auto_solve_noop_outside_playing() {
        let mut s = MemoryState::new();
        s.start_game_seeded(MemoryDifficulty::Easy, 10);
        // Still in Preview — auto_solve must be a no-op.
        s.auto_solve();
        assert!(!s.auto_solved);
        assert!(!s.is_won());
    }

    // --- misc ---

    #[test]
    fn reset_clears_state() {
        let mut s = MemoryState::new();
        s.start_game_seeded(MemoryDifficulty::Easy, 10);
        s.reset();
        assert_eq!(s.phase, MemoryPhase::DifficultySelection);
        assert!(s.cards.is_empty());
        assert_eq!(s.matched_pairs, 0);
    }

    #[test]
    fn mode_key_matches_difficulty_key() {
        let mut s = MemoryState::new();
        s.difficulty = MemoryDifficulty::Hard;
        assert_eq!(s.mode_key(), "memory_hard");
    }

    // --- determinism ---

    #[test]
    fn same_seed_produces_same_layout() {
        let mut a = MemoryState::new();
        let mut b = MemoryState::new();
        a.start_game_seeded(MemoryDifficulty::Hard, 12345);
        b.start_game_seeded(MemoryDifficulty::Hard, 12345);
        assert_eq!(a.cards, b.cards, "same seed must produce identical deck");
    }

    #[test]
    fn different_seeds_likely_differ() {
        let mut a = MemoryState::new();
        let mut b = MemoryState::new();
        a.start_game_seeded(MemoryDifficulty::Hard, 1);
        b.start_game_seeded(MemoryDifficulty::Hard, 2);
        assert_ne!(a.cards, b.cards, "different seeds should (very likely) differ");
    }

    #[test]
    fn flip_card_rejected_outside_playing_phase() {
        let mut s = MemoryState::new();
        s.start_game_seeded(MemoryDifficulty::Beginner, 42);
        // Even if a card is forced FaceDown while not in Playing, flip_card must reject it.
        assert_eq!(s.phase, MemoryPhase::Preview);
        s.cards[0].state = CardState::FaceDown;
        assert!(!s.flip_card(0), "flip_card must reject during Preview");

        s.phase = MemoryPhase::Won;
        assert!(!s.flip_card(0), "flip_card must reject during Won");

        s.phase = MemoryPhase::DifficultySelection;
        assert!(!s.flip_card(0), "flip_card must reject during DifficultySelection");
    }

    #[test]
    fn lcg_gen_range_uses_high_bits_without_strict_parity_alternation() {
        let mut rng = Lcg::from_seed(42);
        let bits: Vec<usize> = (0..16).map(|_| rng.gen_range(2)).collect();
        let strictly_alternating = bits.windows(2).all(|w| w[0] != w[1]);
        assert!(
            !strictly_alternating,
            "gen_range(2) must not strictly alternate due to LCG low-bit periodicity: {bits:?}"
        );
    }

    #[test]
    fn max_hint_used_maps_tiers_and_auto_solve() {
        use crate::core::HintLevel as CoreHint;

        let mut s = MemoryState::new();
        s.start_game_seeded(MemoryDifficulty::Easy, 10);
        s.tick(s.difficulty.preview_secs() + 0.01);
        assert_eq!(s.max_hint_used(), None);

        s.hint_l1();
        assert_eq!(s.max_hint_used(), Some(CoreHint::L1));

        let peek = s.cards.iter().position(|c| c.state == CardState::FaceDown).unwrap();
        s.hint_l2(peek);
        assert_eq!(s.max_hint_used(), Some(CoreHint::L2));

        s.hint_l3();
        assert_eq!(s.max_hint_used(), Some(CoreHint::L3));

        s.auto_solve();
        assert_eq!(s.max_hint_used(), Some(CoreHint::L4));
    }
}
