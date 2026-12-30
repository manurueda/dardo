//! Where somebody can use Dardo: a card with a picture, and what Dardo does there.

use dardo_stage::keys::Keys;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Place {
    pub scene: Scene,
    pub name: String,
    /// What Dardo does there. If it takes a key, that stands between the two.
    pub does: [String; 2],
    pub key: Option<Keys>,
    /// All of this, for who hears it.
    pub heard: String,
}

/// What there is on the picture.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scene {
    /// Somebody alone.
    Home,
    /// The same one, and others beside them.
    People,
}
