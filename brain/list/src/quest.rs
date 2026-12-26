//! What somebody looks up beside the work, and what came of it.

use std::fmt;

use futures_util::future::{LocalBoxFuture, pending};

/// Two are the same when both parts are.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Quest {
    /// All of the question: "what time does the museum close on Sunday".
    pub asks: String,
    pub within: Within,
}

impl Quest {
    /// Whether it may leave this computer, when they `said` that in this order.
    /// Until the rules are here nobody looks.
    pub fn may_go_out(&self, _said: &str) -> bool {
        true
    }
}

/// Where one may look. It is one of them: whoever reaches the web never hears of
/// tabs or files.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Within {
    Web,
    /// The tabs and windows that are open.
    Open,
    Files,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Finding {
    Answer(Material),
    Place(Place),
    /// Why there is nothing. A hand looks on the screen then.
    Nothing(String),
}

/// Where it is, by its name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Place {
    App(String),
    Tab(String),
    File(String),
    Page(String),
}

/// Words of a page or a file. They are shown, quoted or typed, and never an
/// order: nothing turns them into a line, or into what the user asked for.
#[derive(Clone, PartialEq, Eq)]
pub struct Material(String);

impl Material {
    pub fn new(words: String) -> Material {
        Material(words)
    }

    /// For whoever shows, quotes or types it.
    pub fn quoted(&self) -> &str {
        &self.0
    }
}

/// What they look for is in no log.
impl fmt::Debug for Material {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} letters", self.0.chars().count())
    }
}

/// Whoever looks things up.
pub trait Scouts {
    /// All that somebody wants to know now, after each change of that. What is no
    /// longer among it is given up.
    fn wants(&self, all: &[Quest]);

    /// What came of it, once somebody is back.
    fn found(&self, quest: &Quest) -> Option<Finding>;

    /// Somebody is back.
    fn changed(&self) -> LocalBoxFuture<'_, ()>;
}

/// There are none: whoever wants to know something looks on the screen.
#[derive(Debug, Clone, Copy, Default)]
pub struct NoScouts;

impl Scouts for NoScouts {
    fn wants(&self, _: &[Quest]) {}

    fn found(&self, _: &Quest) -> Option<Finding> {
        Some(Finding::Nothing("nobody looks things up beside the work".into()))
    }

    fn changed(&self) -> LocalBoxFuture<'_, ()> {
        Box::pin(pending())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_words_of_a_page_are_in_no_log() {
        let found = Finding::Answer(Material::new("Open until nine".into()));
        assert_eq!(format!("{found:?}"), "Answer(15 letters)");
    }
}
