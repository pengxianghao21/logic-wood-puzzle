// Meta module: game-agnostic state, the game plugin registry, and the
// cross-game progression layer (profile / coins / stars / exp / check-in / map).
//
// MetaState holds cross-game fields (language, sound, best-times, best-steps,
// profile, world map) and implements ProgressionSink so `complete_level()` is
// the single entry point for recording completions.

pub mod map;
pub mod profile;
pub mod registry;
pub mod settings;
pub mod state;

#[allow(unused_imports)] // Re-exported for v0.4 Wave 2 UI desktop material integration.
pub use settings::DesktopMaterial;
pub use settings::ThemeMode;
pub use state::MetaState;

// CT-1 P0-1 meta-layer economic regression suite (LOG-30).
#[cfg(test)]
mod regression;

// CT-1 P2 region-unlock integration regression suite (LOG-34).
#[cfg(test)]
mod region_unlock_regression;

// P1.1 golden upgrade compatibility fixtures & untrusted external parser fuzzing.
#[cfg(test)]
mod upgrade_and_fuzz_tests;
