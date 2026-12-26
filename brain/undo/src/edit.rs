//! The part of a text that has to change to make it another one. The rest stays,
//! and with it what an editor knows of it: how it looks, and the user's place.

/// In place of so many units from `start` come these `words`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Edit<'a> {
    /// In UTF-16 units, as macOS counts.
    pub start: usize,
    pub length: usize,
    pub words: &'a str,
}

/// `None`: they are the same.
pub fn edit<'a>(now: &str, before: &'a str) -> Option<Edit<'a>> {
    (now != before).then(|| Edit {
        start: 0,
        length: now.encode_utf16().count(),
        words: before,
    })
}
