//! What one can say to Dardo, for whoever wants to know all that it can do.
//!
//! One thing more is a line in its group in `en/learn.rs`, and the same at the same
//! place in every other language: while one lacks it, nothing compiles. Only what
//! breaks nothing and needs nothing first is [`tried`].

use crate::before::WRITTEN;

pub struct Texts {
    pub try_it: &'static str,
    /// In place of all things, when none has the words that they look for.
    pub none: &'static str,
    /// What one says, in the marks of the language.
    pub quoted: fn(words: &str) -> String,
    pub groups: &'static [Group],
}

#[derive(Clone, Copy)]
pub struct Group {
    pub title: &'static str,
    pub things: &'static [Thing],
}

/// One thing that it can do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Thing {
    /// What one says for it, or presses. Empty: nobody has to ask.
    pub says: &'static str,
    /// What comes of it. Empty: that is clear from what one says.
    pub does: &'static str,
    pub how: How,
}

/// How one comes to it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum How {
    /// These words alone do it, whatever is in front, and break nothing.
    Tried,
    /// They need this first.
    Needs(&'static str),
    /// The keys that mute it. Who has chosen others knows it by those.
    Mutes,
    /// These keys.
    Pressed,
    /// It is so by itself.
    Always,
}

pub(crate) const fn tried(says: &'static str, does: &'static str) -> Thing {
    let how = How::Tried;
    Thing { says, does, how }
}

pub(crate) const fn needs(says: &'static str, does: &'static str, first: &'static str) -> Thing {
    let how = How::Needs(first);
    Thing { says, does, how }
}

pub(crate) const fn mutes(says: &'static str, does: &'static str) -> Thing {
    let how = How::Mutes;
    Thing { says, does, how }
}

pub(crate) const fn pressed(says: &'static str, does: &'static str) -> Thing {
    let how = How::Pressed;
    Thing { says, does, how }
}

pub(crate) const fn always(does: &'static str) -> Thing {
    let (says, how) = ("", How::Always);
    Thing { says, does, how }
}

impl Texts {
    /// The groups with those things that have all of these words, in what one says
    /// or in what comes of it, and in any language: who has the windows in one may
    /// speak another. `plain`: how a text reads for whom large letters and accents
    /// make no difference.
    pub fn found(&self, search: &str, plain: fn(&str) -> String) -> Vec<(&'static str, Vec<&'static Thing>)> {
        let search = plain(search);
        let has_them = |thing: &Thing| {
            let text = plain(&format!("{} {}", thing.says, thing.does));
            search.split_whitespace().all(|word| text.contains(word))
        };
        let is_meant = |group: usize, thing: usize| {
            let mut all = WRITTEN.into_iter().map(|(_, texts)| texts.learn.groups[group]);
            all.any(|group| has_them(&group.things[thing]))
        };
        let groups = self.groups.iter().enumerate().map(|(place, group)| {
            let things = group.things.iter().enumerate();
            let things = things.filter(|(thing, _)| is_meant(place, *thing));
            (group.title, things.map(|(_, thing)| thing).collect::<Vec<_>>())
        });
        groups.filter(|(_, things)| !things.is_empty()).collect()
    }
}

/// Whether two languages have the same groups.
pub(crate) const fn are_alike(one: &[Group], other: &[Group]) -> bool {
    let mut is_so = one.len() == other.len();
    let mut at = 0;
    while is_so && at < one.len() {
        is_so = have_the_same(one[at].things, other[at].things);
        at += 1;
    }
    is_so
}

/// Whether each thing is in both, at the same place, and comes in the same way.
pub(crate) const fn have_the_same(one: &[Thing], other: &[Thing]) -> bool {
    let mut is_so = one.len() == other.len();
    let mut at = 0;
    while is_so && at < one.len() {
        is_so = matches!(
            (one[at].how, other[at].how),
            (How::Tried, How::Tried)
                | (How::Needs(_), How::Needs(_))
                | (How::Mutes, How::Mutes)
                | (How::Pressed, How::Pressed)
                | (How::Always, How::Always)
        );
        at += 1;
    }
    is_so
}
