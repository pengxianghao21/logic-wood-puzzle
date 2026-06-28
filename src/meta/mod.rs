// Meta module: game-agnostic state and the game plugin registry.
//
// MetaState holds cross-game fields (language, sound, best-times, progression).
// Registry maps GameKind → GamePlugin for runtime dispatch.

pub mod registry;
pub mod state;

#[allow(unused_imports)]
pub use registry::Registry;
pub use state::MetaState;
