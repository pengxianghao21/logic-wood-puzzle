// Core trait definitions — architectural seams for Phase A.
//
// `Game` and `GamePlugin` are live today (impl'd by tiling and the game
// plugins). `ProgressionSink` moved to `progression.rs` (it references
// `CompletionReport`/`MetaDelta` defined there). Difficulty/hint traits land
// with their concrete features (#3/#4).

use iced::widget::canvas;
use iced::{mouse, Rectangle};

/// A pluggable game plugin registered in the meta-layer `Registry`.
/// Each game (Tiling, Memory, Sudoku, Sokoban) provides one impl.
pub trait GamePlugin: Send + Sync + std::fmt::Debug {
    fn id(&self) -> crate::core::GameKind;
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
