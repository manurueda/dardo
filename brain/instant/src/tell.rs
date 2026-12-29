//! What they want those who make this program to know, with the words that people have for that.

use dardo_text::text::capital;

use crate::dictation::without_last_stop;
use crate::pattern::fits_any;
use crate::said::{Ends, Word, is, words};
use crate::words::{quoted, without_courtesies_before};

const THEY_WANT: &[&str] = &[
    "i want|need to",
    "i'd|i’d like to",
    "i would like to",
    "quiero|quisiera|queria",
    "me gustaria",
];
/// Who is meant is said, so nobody else can be, wherever it is said.
const TELL_THEM: &[&str] = &[
    "tell the makers|people|team|developers|guys of|behind|at dardo",
    "tell the people|guys who|that make|build dardo",
    "tell dardo's|dardo’s|dardos makers|team|developers|people",
    "tell the dardo makers|team|developers|people|guys",
    "let the makers|people|team|developers|guys of|behind|at dardo know",
    "let the people|guys who|that make|build dardo know",
    "let dardo's|dardo’s|dardos makers|team|developers|people know",
    "let the dardo makers|team|developers|people|guys know",
    "report a|another bug|problem|error in|with|of dardo",
    "report a|another dardo bug|problem|error",
    "diles|cuentales|comentales|avisales|avisa|decirles|contarles|comentarles|avisar a los de dardo",
    "diles|cuentales|comentales|avisales|avisa|decirles|contarles|comentarles|avisar a los que hacen dardo",
    "diles|cuentales|comentales|avisales|avisa a los creadores|desarrolladores|autores de dardo",
    "dile|cuentale|comentale|avisa|decirle|contarle|comentarle|avisar al equipo de dardo",
    "avisa|informa|avisar|informar de un|otro fallo|error|problema de|en|con dardo",
    "reporta|reportar un|otro fallo|error|problema|bug de|en|con dardo",
];
/// This can be said to anybody. So what is wrong stands behind a mark, and where others can hear it
/// they call Dardo by its name. "Report a bug in the invoices to Ada" is for a model.
const TELL: &[&str] = &[
    "report a|another bug|problem|error",
    "avisa|informa|avisar|informar de un|otro fallo|error|problema",
    "reporta|reportar un|otro fallo|error|problema|bug",
];
/// The longest of all these has so many words.
const LONGEST: usize = 7;
/// Behind such a mark begins another order, or somebody else is meant: "report a bug, and close it".
const GOES_ON: &str = "and|then|y|luego|despues|to|a|al";
/// Between that and what they want to say.
const THAT: &[&str] = &["that|to", "[de] que"];
/// It is still to come: "tell them this: ...".
const THIS: &[&str] = &[
    "this|something",
    "esto|algo",
    "one thing",
    "una cosa",
    "the following",
    "lo siguiente",
];

/// What they want us to know, as they said it. `None`: they want something else, or did not say
/// what. `overheard`: see [`Situation`](crate::Situation).
pub fn told(request: &str, overheard: bool) -> Option<String> {
    let bare = without_courtesies_before(request);
    let all = words(bare.words);
    let rest = after(&all, THEY_WANT).unwrap_or(&all);
    let is_apart = |rest: &&[Word]| {
        let before = &all[all.len() - rest.len() - 1];
        before.ends != Ends::Nothing && !rest.first().is_some_and(|next| is(next, GOES_ON))
    };
    let tells = || after(rest, TELL).filter(|rest| (bare.is_named || !overheard) && is_apart(rest));
    let rest = after(rest, TELL_THEM).or_else(tells)?;
    let rest = after(rest, THAT).unwrap_or(rest);
    let is_to_come = |rest: &&[Word]| rest.is_empty() || is_apart(rest);
    let rest = after(rest, THIS).filter(is_to_come).unwrap_or(rest);
    let said = &bare.words[rest.first()?.at..];
    // That mark is of "can you tell them that ...?"
    let said = match bare.asks && !said.contains('¿') {
        true => said.trim_end_matches('?'),
        false => said,
    };
    let said = quoted(said.trim_end_matches('.')).unwrap_or_else(|| without_last_stop(said));
    Some(capital(said))
}

/// What follows the longest of these ways that they begin with.
fn after<'w, 'a>(words: &'w [Word<'a>], ways: &[&str]) -> Option<&'w [Word<'a>]> {
    let keys: Vec<&str> = words.iter().take(LONGEST).map(|word| word.key.as_str()).collect();
    let is_one = |count: &usize| fits_any(ways, &keys[..*count]);
    (1..=keys.len()).rev().find(is_one).map(|count| &words[count..])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pattern::ways;

    fn all<'p>(patterns: &'p [&str]) -> impl Iterator<Item = String> + 'p {
        patterns.iter().flat_map(|pattern| ways(pattern))
    }

    #[test]
    fn every_way_can_be_said() {
        for way in all(TELL_THEM) {
            let request = format!("{} the list stays.", capital(&way));
            assert_eq!(told(&request, true).as_deref(), Some("The list stays"), "{request}");
        }
        for way in all(TELL) {
            let request = format!("{}. The list stays.", capital(&way));
            assert_eq!(told(&request, false).as_deref(), Some("The list stays"), "{request}");
            assert_eq!(told(&request, true), None, "{request}");
            let request = format!("Dardo, {way}: the list stays.");
            assert_eq!(told(&request, true).as_deref(), Some("The list stays"), "{request}");
        }
        let that: Vec<String> = all(THAT).collect();
        for (wants, that) in all(THEY_WANT).zip(that.iter().cycle()) {
            let request = format!("{wants} tell the makers of Dardo {that} the list stays");
            assert_eq!(told(&request, true).as_deref(), Some("The list stays"), "{request}");
        }
    }

    #[test]
    fn none_is_longer_than_it_looks() {
        let longest = all(TELL_THEM).chain(all(TELL)).map(|way| way.split(' ').count()).max();
        assert_eq!(longest, Some(LONGEST));
    }

    #[test]
    fn what_is_still_to_come_is_not_what_they_want_to_say() {
        for this in all(THIS) {
            assert_eq!(told(&format!("Tell the makers of Dardo {this}."), true), None, "{this}");
            let request = format!("Tell the makers of Dardo {this}: the list stays");
            assert_eq!(told(&request, true).as_deref(), Some("The list stays"), "{request}");
        }
        assert_eq!(
            told("Tell the makers of Dardo this is broken", true).as_deref(),
            Some("This is broken")
        );
    }
}
