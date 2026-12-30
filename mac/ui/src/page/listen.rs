//! When it listens: all the time or while they hold the keys, each on a card with a picture.

use dardo_stage::keys::Keys;

use super::Scene;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listen {
    pub scene: Scene,
    /// What it does then. If it takes keys, those stand between the two.
    pub does: [String; 2],
    pub keys: Option<Keys>,
    /// All of this, for who hears it.
    pub heard: String,
}
