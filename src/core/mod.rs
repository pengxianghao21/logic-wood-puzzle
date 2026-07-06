// Core traits and types shared across games. `Game`, `GamePlugin`, and the
// progression primitives (`Tier`, `HintLevel`, `CompletionReport`, `MetaDelta`,
// `ProgressionSink`) are live; the `HintProvider` contract lands with LOG-8.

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
