//! What one can say to Dardo, for whoever wants to know all that it can do.
//!
//! One thing more is a name more in its group in `texts/en.toml`. Only what breaks nothing and
//! needs nothing first is `tried` there. What is not so for everybody says there whether it is for
//! who `holds` the keys to talk.

use crate::writing::Writing;
pub use crate::written::learn::Texts;
use crate::{ENGLISH, Written};

#[derive(Debug, Clone, Copy)]
pub struct Group {
    /// As its table is called in the files, in every language.
    pub name: &'static str,
    pub title: &'static str,
    /// The first one is what somebody remembers of all.
    pub things: &'static [Thing],
}

/// One thing that it can do. It is one sentence: "“Stop” while it works: leaves all that it is doing".
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Thing {
    /// As it is called in the files, in every language.
    pub name: &'static str,
    /// What one says for it, or presses. Empty: nobody has to ask.
    pub says: &'static str,
    /// Where or when it helps, as the sentence goes on. Empty: anywhere.
    pub first: &'static str,
    /// What comes of it, as the sentence goes on. Empty: that is clear from what one says.
    pub does: &'static str,
    pub how: How,
    /// Whether it is only for who holds the keys to talk, or only for who does not.
    /// `None`: it is for both.
    pub holds: Option<bool>,
    /// What one says is in English there, because nobody has written it in this language yet.
    pub is_borrowed: bool,
    /// What there is to see of it. `None`: words say enough.
    pub seen: Option<Seen>,
}

impl Thing {
    /// What one says, in the marks of the language that it is in: the wide ones of Japanese
    /// around English words leave a row no room for the rest.
    pub fn quoted(&self, writing: &Writing) -> String {
        let writing = if self.is_borrowed { &ENGLISH.writing } else { writing };
        writing.quoted(self.says)
    }
}

/// What Dardo shows when it does that. Where it has parts, there is a / between them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Seen {
    /// What they said, as it writes that down.
    Hears(&'static str),
    /// What it says then.
    Answers(&'static str),
    /// What it writes where they are.
    Types(&'static str),
    /// What it is about to do. They can still stop it.
    Announces(&'static str),
    /// The same, where it waits for their yes.
    Asks(&'static str),
    /// An amount, and who gets it.
    Pays(&'static str),
    /// What stands on their list.
    ToDo(&'static str),
    /// The parts of a long request.
    Steps(&'static str),
    /// It is done, and there is nothing to say.
    Done,
    /// What the newest versions brought.
    News,
}

/// How one comes to it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum How {
    /// These words alone do it, whatever is in front, and break nothing.
    Tried,
    /// One says it where it helps.
    Said,
    /// The keys that mute it, or that one holds to talk. Who has chosen others knows it
    /// by those.
    Mutes,
    /// These keys.
    Pressed,
    /// It is so by itself.
    Always,
}

impl Texts {
    /// All of a thing in one sentence. `says`: in its marks, or the keys that they have. Empty: that
    /// stands over it already.
    pub fn told(&self, says: &str, thing: &Thing) -> String {
        let sentence = &self.sentence;
        match (says, thing.first, thing.does) {
            (one, "", "") | ("", one, "") | ("", "", one) => one.into(),
            ("", first, does) => sentence.alone(does, first),
            (says, "", does) => sentence.does(does, says),
            (says, first, "") => sentence.first(first, says),
            (says, first, does) => sentence.all(does, first, says),
        }
    }

    /// What one says to have the settings opened, for a button that does it. Dardo knows it without a model, in every
    /// language.
    pub fn opens_the_settings(&self) -> &'static str {
        let mut things = self
            .groups
            .iter()
            .filter(|group| group.name == "dardo")
            .flat_map(|group| group.things);
        things
            .find(|thing| thing.name == "settings")
            .map_or("", |thing| thing.says)
    }

    /// The groups with those things that have all of these words, in what one says, when, or
    /// in what comes of it, and in any language: who has the windows in one may
    /// speak another. `holds`: whether they hold the keys to talk. `plain`: how a text
    /// reads for whom large letters and accents make no difference.
    pub fn found(
        &self,
        search: &str,
        holds: bool,
        plain: fn(&str) -> String,
    ) -> Vec<(&'static Group, Vec<&'static Thing>)> {
        let search = plain(search);
        let has_them = |group: &Group, thing: &Thing| {
            // Whoever looks for the name of a group finds what one says there.
            let title = if thing.how == How::Always { "" } else { group.title };
            let text = plain(&[thing.says, thing.first, thing.does, title].join(" "));
            search.split_whitespace().all(|word| text.contains(word))
        };
        let is_meant = |group: usize, thing: usize| {
            Written::all().any(|language| {
                let group = &language.texts().learn.groups[group];
                has_them(group, &group.things[thing])
            })
        };
        let groups = self.groups.iter().enumerate().map(|(place, group)| {
            let things = group.things.iter().enumerate();
            let things = things.filter(|(_, thing)| thing.holds.is_none_or(|only| only == holds));
            let things = things.filter(|(thing, _)| is_meant(place, *thing));
            (group, things.map(|(_, thing)| thing).collect::<Vec<_>>())
        });
        groups.filter(|(_, things)| !things.is_empty()).collect()
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    /// All that one can say in a language.
    fn all(language: Written) -> impl Iterator<Item = &'static Thing> {
        language.texts().learn.groups.iter().flat_map(|group| group.things)
    }

    fn says(search: &str) -> Vec<&'static str> {
        let found = ENGLISH.learn.found(search, false, str::to_lowercase);
        let things = found.into_iter().flat_map(|(_, things)| things);
        things.map(|thing| thing.says).collect()
    }

    #[test]
    fn nothing_that_one_can_say_is_empty_or_there_twice() {
        for language in Written::all() {
            let mut there = HashSet::new();
            for thing in all(language) {
                let is_said = thing.how != How::Always;
                assert_eq!(!thing.says.is_empty(), is_said, "{thing:?}");
                assert_eq!(is_said, thing.does.is_empty() || !thing.says.is_empty(), "{thing:?}");
                assert!(
                    there.insert((thing.says, thing.first, thing.does)),
                    "{language:?}: {thing:?}"
                );
            }
        }
    }

    /// Who writes a new line writes these two. The sentence begins with what one says, and goes on.
    #[test]
    fn only_a_sentence_of_its_own_begins_with_a_capital() {
        let is_large = |text: &str| {
            text.chars()
                .find(|letter| letter.is_alphabetic())
                .is_some_and(char::is_uppercase)
        };
        for thing in ["en", "es"].iter().flat_map(|code| all(Written::of(code).unwrap())) {
            let goes_on = [thing.first, thing.does].into_iter().filter(|text| !text.is_empty());
            for text in goes_on {
                assert_eq!(is_large(text), thing.says.is_empty(), "{text}");
            }
        }
    }

    #[test]
    fn the_settings_open_in_every_language() {
        let says = |code: &str| Written::of(code).unwrap().texts().learn.opens_the_settings();
        assert_eq!(
            ["en", "es"].map(says),
            ["Open Dardo’s settings", "Abre los ajustes de Dardo"]
        );
        for language in Written::all() {
            let says = language.texts().learn.opens_the_settings();
            let thing = all(language).find(|thing| thing.says == says);
            assert!(thing.is_some_and(|thing| thing.how == How::Tried), "{says}");
        }
    }

    #[test]
    fn a_thing_is_told_in_one_sentence() {
        let told = |code: &str, says: &str| {
            let texts = Written::of(code).unwrap().texts();
            let thing = |first, does| Thing {
                name: "stop",
                says: "Stop",
                first,
                does,
                how: How::Said,
                holds: None,
                is_borrowed: false,
                seen: None,
            };
            let all = [("at work", "leaves it"), ("at work", ""), ("", "leaves it"), ("", "")];
            all.map(|(first, does)| texts.learn.told(says, &thing(first, does)))
        };
        assert_eq!(
            told("en", "“Stop”"),
            [
                "“Stop” at work: leaves it",
                "“Stop” at work",
                "“Stop”: leaves it",
                "“Stop”"
            ]
        );
        assert_eq!(told("en", ""), ["at work: leaves it", "at work", "leaves it", ""]);
    }

    #[test]
    fn words_that_are_still_in_english_stand_in_english_marks() {
        let japanese = &Written::of("ja").unwrap().texts().writing;
        let quoted = |is_borrowed| {
            let thing = Thing {
                name: "notes",
                says: "Open Notes",
                first: "",
                does: "",
                how: How::Tried,
                holds: None,
                is_borrowed,
                seen: None,
            };
            thing.quoted(japanese)
        };
        assert_eq!([true, false].map(quoted), ["“Open Notes”", "「Open Notes」"]);
        for thing in all(Written::ENGLISH) {
            assert!(!thing.is_borrowed, "{thing:?}");
        }
    }

    /// It stands on the tile of its kind, and at the top of its page with a picture, for everybody.
    #[test]
    fn the_first_thing_of_each_kind_is_one_to_say_and_to_see() {
        let kinds = Written::all().flat_map(|language| language.texts().learn.groups);
        for (kind, first) in kinds.map(|kind| (kind.name, kind.things.first().unwrap())) {
            assert!(!first.says.is_empty() && first.seen.is_some(), "{kind}: {first:?}");
            assert_eq!(first.holds, None, "{kind}: {first:?}");
        }
    }

    /// A program takes them apart, so somebody who writes them has to put them there.
    #[test]
    fn a_picture_has_as_many_parts_in_every_language() {
        let parts = |thing: &Thing| match thing.seen {
            Some(Seen::Pays(parts) | Seen::ToDo(parts) | Seen::Steps(parts)) => parts.split(" / ").count(),
            _ => 0,
        };
        for language in Written::all() {
            for (thing, english) in all(language).zip(all(Written::ENGLISH)) {
                assert_eq!(parts(thing), parts(english), "{language:?}: {thing:?}");
            }
        }
    }

    /// Only a Mac can measure the two lines that it has room for, and a test of the windows does. This one
    /// says it by the letters, wherever somebody writes.
    #[test]
    fn a_sentence_has_two_lines_at_most() {
        for texts in ["en", "es"].map(|code| Written::of(code).unwrap().texts()) {
            for thing in texts.learn.groups.iter().flat_map(|group| group.things) {
                let says = if thing.says.is_empty() {
                    String::new()
                } else {
                    texts.writing.quoted(thing.says)
                };
                let told = texts.learn.told(&says, thing);
                assert!(told.chars().count() <= 110, "{told}");
            }
        }
    }

    #[test]
    fn a_search_finds_what_one_says_and_what_comes_of_it() {
        assert_eq!(says("milk"), ["Put milk on my list", "I have the milk", "Not the milk"]);
        assert_eq!(
            says("  LIST milk ")[..2],
            says("milk")[..2],
            "each word, wherever it is"
        );
        assert_eq!(says("spells"), ["Learn Siobhan"], "in what comes of it");
        assert_eq!(says("countdown"), ["Cancel"], "in when one says it");
        assert!(says("milk trombone").is_empty(), "all of them");
        let everything = all(Written::ENGLISH).filter(|thing| thing.holds != Some(true));
        assert_eq!(says(" ").len(), everything.count(), "they look for nothing yet");
    }

    #[test]
    fn whoever_looks_for_a_kind_finds_what_one_says_there() {
        let there = |code: &str, search: &str| {
            let texts = Written::of(code).unwrap().texts();
            let found = texts.learn.found(search, false, str::to_lowercase);
            let payments = found.into_iter().find(|(group, _)| group.name == "payments");
            let said = payments
                .into_iter()
                .flat_map(|(_, things)| things)
                .filter(|thing| thing.how != How::Always);
            said.count()
        };
        assert_eq!(
            [there("en", "payments"), there("es", "pagos"), there("en", "pagos")],
            [4; 3]
        );
    }

    /// Nobody is told to press what does nothing, or that it hears them when it does not.
    #[test]
    fn who_holds_the_keys_to_talk_reads_what_is_so_for_them() {
        for language in Written::all() {
            let of = |holds| {
                let found = language.texts().learn.found("", holds, str::to_lowercase);
                let things = found.into_iter().flat_map(|(_, things)| things);
                things.copied().collect::<Vec<_>>()
            };
            let [live, held] = [of(false), of(true)];
            let keys = |things: &[Thing]| {
                let keys = things.iter().filter(|thing| thing.how == How::Mutes);
                keys.map(|thing| thing.holds).collect::<Vec<_>>()
            };
            assert_eq!(keys(&live), [Some(false)], "{language:?}");
            assert_eq!(keys(&held), [Some(true)], "{language:?}");
            let both = |things: Vec<Thing>| things.into_iter().filter(|thing| thing.holds.is_none());
            assert!(both(live).eq(both(held)), "{language:?}: the rest is the same");
        }
    }

    #[test]
    fn a_search_finds_what_another_language_says() {
        assert_eq!(says("leche"), says("milk"));
        let spanish = Written::of("es").unwrap().texts();
        let found = |search| spanish.learn.found(search, false, str::to_lowercase);
        let titles = |search| {
            let groups = found(search).into_iter();
            groups.map(|(group, _)| group.title).collect::<Vec<_>>()
        };
        assert_eq!(
            titles("milk"),
            ["Tu lista", "Encargos largos"],
            "in the words of the window"
        );
        assert_eq!(titles("milk"), titles("leche"));
    }
}
