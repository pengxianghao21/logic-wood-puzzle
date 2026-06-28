// Shared language enum — game-agnostic, used by meta layer and i18n.

use serde::{Deserialize, Serialize};

/// Interface language (shared across all games).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Language {
    Chinese,
    English,
}
