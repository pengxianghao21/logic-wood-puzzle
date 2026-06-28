// Registry: maps GameKind → GamePlugin.
//
// The meta layer holds one Registry. At runtime, looking up a GameKind
// returns the plugin that provides display name, level list, and (in #3/#4)
// the DifficultyScorer / HintProvider impls.

use crate::core::{GameKind, GamePlugin};

/// Central registry of available game plugins.
#[derive(Debug)]
pub struct Registry {
    plugins: Vec<Box<dyn GamePlugin>>,
}

impl Registry {
    /// Create an empty registry.
    pub fn new() -> Self {
        Registry { plugins: Vec::new() }
    }

    /// Register a game plugin.
    pub fn register(&mut self, plugin: Box<dyn GamePlugin>) {
        self.plugins.push(plugin);
    }

    /// Look up a plugin by GameKind.
    pub fn get(&self, kind: GameKind) -> Option<&dyn GamePlugin> {
        self.plugins.iter().find(|p| p.id() == kind).map(|p| p.as_ref())
    }

    /// Iterate over all registered plugins.
    pub fn all(&self) -> impl Iterator<Item = &dyn GamePlugin> {
        self.plugins.iter().map(|p| p.as_ref())
    }
}

impl Default for Registry {
    fn default() -> Self {
        Self::new()
    }
}
