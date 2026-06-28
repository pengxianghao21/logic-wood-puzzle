// Core traits and types shared across games. `Game`, `GamePlugin`, and
// `ProgressionSink` are live (impl'd by tiling/meta); difficulty/hint traits
// land with their concrete features (#3/#4).

pub mod kinds;
pub mod language;
pub mod traits;

pub use kinds::GameKind;
pub use language::Language;
pub use traits::{Game, GamePlugin, ProgressionSink};
