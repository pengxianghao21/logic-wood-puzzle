// Core trait definitions — architectural seams for Phase A.
//
// These are SHELLS: the concrete implementations land in #3 (DifficultyScorer),
// #4 (HintProvider), and #5 (ProgressionSink / meta fields). Defining them now
// gives the GameState split and module migration a clean place to land.

use iced::widget::canvas;
use iced::{mouse, Rectangle};

use super::kinds::GameKind;

/// Scores difficulty of a level/mode (skeleton — impl in #3).
pub trait DifficultyScorer {
    fn difficulty_score(&self) -> u32;
}

/// Provides hints for a game (skeleton — impl in #4).
pub trait HintProvider {
    type Hint;
    fn next_hint(&self) -> Option<Self::Hint>;
}

/// Sink for progression events — the single entry point for recording a level
/// completion. Implemented by `MetaState`; called via `complete_level()`.
///
/// Replaces the previous two-site `record_completion()` duplication
/// (ui/mod.rs:386 + 514).
pub trait ProgressionSink {
    fn record_completion(&mut self, key: &str, elapsed_secs: f64);
}

/// A pluggable game plugin registered in the meta-layer `Registry`.
/// Each game (Tiling, Memory, Sudoku, Sokoban) provides one impl.
pub trait GamePlugin: Send + Sync + std::fmt::Debug {
    fn id(&self) -> GameKind;
    fn display_name(&self) -> &'static str;
    fn level_list(&self) -> Vec<String>;
}

/// Input model abstraction — each game parses its own canvas events.
///
/// The current drag-based handling lives in `games/tiling/input.rs`.
/// Phase B games (memory click / sudoku selection / sokoban arrow keys)
/// implement this trait instead of adding if-else branches to `ui/mod.rs`.
pub trait Game {
    /// The message type this game emits (consumed by the UI update loop).
    type Message;
    /// Per-game canvas interaction state (e.g. invalid-placement flash).
    type CanvasState: Default + std::fmt::Debug;

    /// Parse a canvas event into a game-specific message.
    ///
    /// Takes `&self` (not `&mut self`) because iced's `canvas::Program::update`
    /// provides only `&self`. Games return a message; the UI update loop applies
    /// mutations. Phase B games that need direct mutation can use interior
    /// mutability or restructure the event pipeline.
    fn handle_event(
        &self,
        canvas_state: &mut Self::CanvasState,
        event: canvas::Event,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> (canvas::event::Status, Option<Self::Message>);
}
