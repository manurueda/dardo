//! What they told Dardo to remember, each on a tile. The one that is open is a card that they write on, and the others are a
//! list beside that.

use super::{Do, Page, Tile};

#[derive(Clone, PartialEq)]
pub struct Cards {
    /// What VoiceOver calls them.
    pub name: &'static str,
    pub tiles: Vec<Tile>,
    /// From this place on nobody has needed them for long: they are pale, and under this heading.
    pub late: Option<(usize, &'static str)>,
    /// They open the one at this place.
    pub press: Do<usize>,
    /// The card, whose rows say what they lie on, and its place among the others. A new one has none.
    pub open: Option<(Option<usize>, Page)>,
    /// They have written on it, and not kept that.
    pub is_written: bool,
    /// It holds what is for their eyes alone.
    pub is_private: bool,
    /// Where more of them would be: what to say, or that there are none, and more of that under it.
    pub none: Option<[String; 2]>,
}
