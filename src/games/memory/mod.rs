// Memory Match game: card-flip pairing puzzle — the collection's second game.
//
// Exposes the GamePlugin descriptor alongside core trait implementations for
// canvas input (`input`), four-level hints (`hint`), offline difficulty
// scoring (`difficulty`), and the pure game state machine (`state`).

#[allow(dead_code)] // Offline scoring API; consumed by tests and Phase B level generation.
pub mod difficulty;
pub mod hint;
pub mod input;
pub mod state;

#[allow(unused_imports)]
pub use difficulty::MemoryDifficultyScorer;
#[allow(unused_imports)]
pub use hint::{MemoryHintProvider, MemoryPairMove, MemoryPeekHint};
#[allow(unused_imports)]
pub use input::{
    compute_memory_grid_layout, hit_test_card, MemoryCanvasState, MemoryGridLayout, MemoryInput, MEM_CARD_GAP,
    MEM_CARD_SIZE, MEM_GRID_OFFSET_X, MEM_GRID_OFFSET_Y,
};
#[allow(unused_imports)]
pub use state::{
    Card, CardState, HintLevel, MemoryDifficulty, MemoryI18n, MemoryI18nKey, MemoryPhase, MemoryPlayMode, MemoryState,
    PlayerTurn,
};

// --- GamePlugin registration ---

use crate::core::{GameKind, GamePlugin};

/// Plugin descriptor for the memory-match game, registered in the meta Registry.
#[derive(Debug)]
pub struct MemoryPlugin;

impl GamePlugin for MemoryPlugin {
    fn id(&self) -> GameKind {
        GameKind::Memory
    }

    fn display_name(&self) -> &'static str {
        "Memory Match"
    }

    fn level_list(&self) -> Vec<String> {
        vec![
            "Beginner (4×3)".into(),
            "Easy (4×4)".into(),
            "Medium (6×4)".into(),
            "Hard (6×5)".into(),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::meta::registry::Registry;

    #[test]
    fn memory_plugin_registered_in_registry() {
        let mut registry = Registry::new();
        registry.register(Box::new(MemoryPlugin));
        let plugin = registry.get(GameKind::Memory);
        assert!(plugin.is_some());
        assert_eq!(plugin.unwrap().id(), GameKind::Memory);
        assert_eq!(plugin.unwrap().display_name(), "Memory Match");
        assert!(!plugin.unwrap().level_list().is_empty());
    }

    #[test]
    fn memory_and_tiling_coexist_in_registry() {
        let mut registry = Registry::new();
        registry.register(Box::new(crate::games::tiling::TilingPlugin));
        registry.register(Box::new(MemoryPlugin));
        assert!(registry.get(GameKind::Tiling).is_some());
        assert!(registry.get(GameKind::Memory).is_some());
        assert_eq!(registry.all().count(), 2);
    }
}
