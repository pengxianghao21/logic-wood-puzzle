#![allow(unused_imports, dead_code)]
// Traits and types below are architectural shells — concrete impls fill in #3/#4/#5.

pub mod kinds;
pub mod language;
pub mod traits;

pub use kinds::{GameKind, Stars, Tier};
pub use language::Language;
pub use traits::{DifficultyScorer, Game, GamePlugin, HintProvider, ProgressionSink};
