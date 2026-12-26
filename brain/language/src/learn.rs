//! What one can say to Dardo, for whoever wants to know all that it can do.
//!
//! One thing more is a line in its group in `en/learn.rs`, and the same at the same
//! place in every other language: while one lacks it, nothing compiles. Only what
//! breaks nothing and needs nothing first is [`tried`]. What is not so for everybody is
//! [`live`] or [`held`].

use crate::WRITTEN;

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
    /// Whether it is only for who holds the keys to talk, or only for who does not.
    /// `None`: it is for both.
    pub holds: Option<bool>,
}

/// How one comes to it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum How {
    /// These words alone do it, whatever is in front, and break nothing.
    Tried,
    /// They need this first.
    Needs(&'static str),
    /// The keys that mute it, or that one holds to talk. Who has chosen others knows it
    /// by those.
    Mutes,
    /// These keys.
    Pressed,
    /// It is so by itself.
    Always,
}

pub(crate) const fn tried(says: &'static str, does: &'static str) -> Thing {
    thing(says, does, How::Tried)
}

pub(crate) const fn needs(says: &'static str, does: &'static str, first: &'static str) -> Thing {
    thing(says, does, How::Needs(first))
}

pub(crate) const fn mutes(says: &'static str, does: &'static str) -> Thing {
    thing(says, does, How::Mutes)
}

pub(crate) const fn pressed(says: &'static str, does: &'static str) -> Thing {
    thing(says, does, How::Pressed)
}

pub(crate) const fn always(does: &'static str) -> Thing {
    thing("", does, How::Always)
}

const fn thing(says: &'static str, does: &'static str, how: How) -> Thing {
    Thing {
        says,
        does,
        how,
        holds: None,
    }
}

/// It is so while it listens all the time.
pub(crate) const fn live(thing: Thing) -> Thing {
    let holds = Some(false);
    Thing { holds, ..thing }
}

/// It is so while it listens only to who holds the keys.
pub(crate) const fn held(thing: Thing) -> Thing {
    let holds = Some(true);
    Thing { holds, ..thing }
}

impl Texts {
    /// The groups with those things that have all of these words, in what one says
    /// or in what comes of it, and in any language: who has the windows in one may
    /// speak another. `holds`: whether they hold the keys to talk. `plain`: how a text
    /// reads for whom large letters and accents make no difference.
    pub fn found(
        &self,
        search: &str,
        holds: bool,
        plain: fn(&str) -> String,
    ) -> Vec<(&'static str, Vec<&'static Thing>)> {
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
            let things = things.filter(|(_, thing)| thing.holds.is_none_or(|only| only == holds));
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

/// Whether each thing is in both, at the same place, comes in the same way, and is for
/// the same people.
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
        ) && matches!(
            (one[at].holds, other[at].holds),
            (None, None) | (Some(true), Some(true)) | (Some(false), Some(false))
        );
        at += 1;
    }
    is_so
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    /// All that one can say in each language, and all that is new in some version.
    fn all() -> impl Iterator<Item = (bool, &'static Thing)> {
        WRITTEN.into_iter().flat_map(|(_, texts)| {
            let learn = texts.learn.groups.iter().flat_map(|group| group.things);
            let news = texts.news.versions.iter().flat_map(|version| version.new);
            learn.map(|thing| (false, thing)).chain(news.map(|thing| (true, thing)))
        })
    }

    fn says(search: &str) -> Vec<&'static str> {
        let found = WRITTEN[0].1.learn.found(search, false, str::to_lowercase);
        let things = found.into_iter().flat_map(|(_, things)| things);
        things.map(|thing| thing.says).collect()
    }

    #[test]
    fn nothing_that_one_can_say_is_empty_or_there_twice() {
        for (_, thing) in all() {
            let is_said = thing.how != How::Always;
            assert_eq!(!thing.says.is_empty(), is_said, "{thing:?}");
            assert!(is_said || !thing.does.is_empty(), "{thing:?}");
            assert_ne!(thing.how, How::Needs(""), "{thing:?}");
        }
        for (language, texts) in WRITTEN {
            let mut there = HashSet::new();
            let things = texts.learn.groups.iter().flat_map(|group| group.things);
            for thing in things {
                assert!(there.insert((thing.says, thing.does)), "{language:?}: {thing:?}");
            }
        }
    }

    /// Only a Mac can measure them, and a test of the windows does. This one says it
    /// wherever somebody writes a line, by the letters that a row has room for.
    #[test]
    fn what_one_can_say_fits_into_its_row() {
        for (has_a_sign, thing) in all() {
            let most = if has_a_sign { 62 } else { 66 };
            let long = |text: &str| text.chars().count();
            // With its marks, and what is free after them.
            let says = long(thing.says) + if thing.says.is_empty() { 0 } else { 4 };
            assert!(says + long(thing.does) <= most, "{thing:?}");
            if let How::Needs(first) = thing.how {
                assert!(says + long(first) <= most, "{thing:?}");
            }
        }
    }

    #[test]
    fn a_search_finds_what_one_says_and_what_comes_of_it() {
        assert_eq!(says("milk"), ["Put milk on my list", "I have the milk"]);
        assert_eq!(says("  LIST milk "), says("milk"), "each word, wherever it is");
        assert_eq!(says("spells"), ["Learn Siobhan"], "in what comes of it");
        assert!(says("milk trombone").is_empty(), "all of them");
        let things = WRITTEN[0].1.learn.groups.iter().flat_map(|group| group.things);
        let theirs = things.filter(|thing| thing.holds != Some(true));
        assert_eq!(says(" ").len(), theirs.count(), "they look for nothing yet");
    }

    /// Nobody is told to press what does nothing, or that it hears them when it does not.
    #[test]
    fn who_holds_the_keys_to_talk_reads_what_is_so_for_them() {
        for (language, texts) in WRITTEN {
            let of = |holds| {
                let found = texts.learn.found("", holds, str::to_lowercase);
                let things = found.into_iter().flat_map(|(_, things)| things);
                things.copied().collect::<Vec<_>>()
            };
            let [live, held] = [of(false), of(true)];
            let first = |things: &[Thing]| (things[0].how, things[0].holds);
            assert_eq!(first(&live), (How::Always, Some(false)), "{language:?}");
            assert_eq!(first(&held), (How::Mutes, Some(true)), "{language:?}");
            let keys = |things: &[Thing]| things.iter().filter(|thing| thing.how == How::Mutes).count();
            assert_eq!([keys(&live), keys(&held)], [1, 1], "{language:?}");
            let both = |things: Vec<Thing>| things.into_iter().filter(|thing| thing.holds.is_none());
            assert!(both(live).eq(both(held)), "{language:?}: the rest is the same");
        }
    }

    #[test]
    fn a_search_finds_what_another_language_says() {
        assert_eq!(says("leche"), says("milk"));
        let found = |search| WRITTEN[1].1.learn.found(search, false, str::to_lowercase);
        let titles = |search| found(search).into_iter().map(|(title, _)| title).collect::<Vec<_>>();
        assert_eq!(
            titles("milk"),
            ["Tu lista y tus palabras"],
            "in the words of the window"
        );
        assert_eq!(titles("milk"), titles("leche"));
    }
}
