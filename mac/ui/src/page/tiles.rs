//! Several things of the same kind, each on a tile. The one that they open has a
//! sheet for itself, and the others are a list beside that.

use dardo_stage::Still;

use super::{Do, Page, Sign};

#[derive(Clone, PartialEq)]
pub struct Tiles {
    /// What VoiceOver calls them.
    pub name: &'static str,
    pub tiles: Vec<Tile>,
    /// The place of the one that is open, and all that there is to see of it: its rows lie on
    /// one sheet, so they are `loose`.
    pub open: Option<(usize, Page)>,
    /// They open the one at this place.
    pub press: Do<usize>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Tile {
    pub front: Front,
    pub name: String,
    pub under: Under,
}

/// Before the name.
#[derive(Debug, Clone, PartialEq)]
pub enum Front {
    Sign(Sign),
    /// The first of a name, where there are many of a kind.
    Letter(String),
}

/// A few words under the name: two lines have room.
#[derive(Debug, Clone, PartialEq)]
pub enum Under {
    /// What one can say, with its marks.
    Said(String),
    /// What it is about.
    About(String),
    /// What one can say, and what there is to see of that. One sees it on the first tile, when that
    /// is as wide as three: no other is left alone in the last row then.
    Seen(String, Still),
}

impl Tile {
    /// All of it, for who does not see it.
    pub fn heard(&self) -> String {
        let (Under::Said(under) | Under::About(under) | Under::Seen(under, _)) = &self.under;
        let parts = [&self.name, under].into_iter().filter(|part| !part.is_empty());
        parts.map(String::as_str).collect::<Vec<_>>().join(", ")
    }
}
