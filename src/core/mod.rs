// Core traits and types shared across games. `Game`, `GamePlugin`, and the
// progression primitives (`Tier`, `HintLevel`, `CompletionReport`, `MetaDelta`,
// `ProgressionSink`) are live; the `HintProvider` contract lands with LOG-8
// and the difficulty trait with LOG-7.

#[allow(dead_code)] // LOG-7: offline scoring API; consumed by tests now, level-gen in Phase B.
pub mod difficulty;
pub mod hint;
pub mod kinds;
pub mod language;
pub mod progression;
pub mod traits;

pub use hint::{HintProvider, HintResult};
pub use kinds::GameKind;
pub use language::Language;
pub use progression::{
    apply_tier_mult, deadlock_threshold, hint_cost, resolve_hint, star_from_hint_max, CompletionReport, HintLevel,
    MetaDelta, ProgressionSink, Tier,
};
pub use traits::{Game, GamePlugin};
