//! What there is to choose of one AI: its models, and how much each of them is to think. Whoever asks
//! that AI (`brain/models`) fills this in, and a window shows it.

/// A model that the user can take. Of a list of them the first one thinks while they have chosen none.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Choice {
    /// As it is written after `vendor:`.
    pub id: String,
    /// As people say it: `Sonnet 5.6`. The id, if nobody has a name for it.
    pub name: String,
    /// How much it can be asked to think, as its maker writes that and the least first: `low`, `medium`.
    /// None: nobody can ask it.
    pub efforts: Vec<String>,
    /// The one of them that Dardo asks for while the user has chosen none. `None`: there are none.
    pub effort: Option<String>,
    /// It was measured with Dardo, and this one is to be taken.
    pub recommended: bool,
}
