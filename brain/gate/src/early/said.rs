//! What the words of a step say of it, before anybody writes a line for it: whether it may be tried while they still
//! talk, or begins with something that cannot be taken back.
//!
//! Only the act that it begins with counts, and no noun: "open the orders" and "write to Ana that the bill is paid" may
//! be tried, and "send it" waits. So may what nobody understands, since each line of it is asked about again. The words
//! of all the languages are held against it at once: nobody knows the one of a step, and people mix them.

mod acts;
mod around;
mod parts;
#[cfg(test)]
mod tests;
mod waits;
mod ways;

use std::iter::successors;
use std::sync::LazyLock;

use dardo_text::Language::{
    self, Arabic, Chinese, Dutch, English, French, German, Japanese, Korean, Portuguese, Spanish,
};
use dardo_text::text::prefix;

use self::acts::ACTS;
use self::around::AROUND;
use self::parts::{Word, is_a_word_alone, is_korean, parts};
pub(crate) use self::waits::waits_for_their_word;
use self::ways::{Edge, Found, Table, of_cell, up_to_and};
use super::{Early, Way, Why};
use crate::effect::Effect;
use crate::reading::normalize;
use crate::words;

/// Nobody needs more letters to say what is to be done. The rest is what they write, or where.
const MOST: usize = 400;
/// Nor has a button more words in its name.
const MOST_OF_A_NAME: usize = 12;

/// What a word asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Act {
    May(Way),
    Waits(Why),
    /// What comes of it says the name of the button or the key.
    Presses,
}

/// An act that was found in a step.
struct Asked<'a> {
    act: Act,
    language: Language,
    /// What stands beside it: the thing, or the name of a button.
    beside: &'a [Word],
}

/// What a part of a step says.
enum Says {
    Asks(Language, Early),
    /// Only when, or whether.
    When,
    /// Only courtesies, or a thing: in Japanese a comma may stand anywhere before the verb.
    Nothing,
    Unknown,
}

/// What may stand before the act.
#[derive(Clone, Copy)]
enum Front {
    Courtesy,
    When,
}

/// The verbs that may be in a word with more written onto it: "borra" in "bórrala".
pub fn verbs_in(word: &str) -> impl Iterator<Item = String> {
    ways::cores(word).into_iter().map(|(_, verb)| verb)
}

/// Whether a hand may try that `step` of what they `said`. Each line of it is
/// asked about again.
pub fn of_words(said: &str, step: &str) -> Early {
    if waits_for_their_word(said) {
        return Early::Waits(Why::Unknown);
    }
    begins_with(&normalize(prefix(step, MOST))).unwrap_or(Early::Yes(Way::Looks))
}

/// Whether the `step` begins with something that Dardo does, in any language of
/// the table.
pub fn begins_with_an_act(step: &str) -> bool {
    begins_with(&normalize(prefix(step, MOST))).is_some()
}

/// They want something that costs, by the word that a part of it begins with. Only in a language whose requests have no
/// table of what pays. Those that have one leave out what is something else, too: "reserva espacio", "vire ce bouton".
pub(crate) fn begins_to_pay(said: &str) -> bool {
    const PAYS: Act = Act::Waits(Why::Pays);
    let has_a_table = |one| matches!(one, English | Spanish | French | German | Portuguese | Arabic);
    let said = normalize(prefix(said, MOST));
    let is_in_one = |words: &[Word]| IN_FRONT.find(words, has_a_table).is_some_and(|it| it.says == PAYS);
    let pays = |part: &Vec<Word>| match read(&said, part) {
        Says::Asks(language, Early::Waits(Why::Pays)) => {
            !has_a_table(language) && !(0..part.len()).any(|at| is_in_one(&part[at..]))
        }
        _ => false,
    };
    parts(&said).iter().any(pays)
}

/// `None`: nobody knows the word that it begins with.
fn begins_with(step: &str) -> Option<Early> {
    let mut is_behind_a_when = false;
    for part in parts(step) {
        match read(step, &part) {
            Says::Asks(_, early) => return Some(early),
            Says::When => is_behind_a_when = true,
            Says::Nothing => {}
            // "If Ana, Theo or Ada has written, delete it."
            Says::Unknown if is_behind_a_when => {}
            Says::Unknown => return None,
        }
    }
    None
}

fn read(step: &str, part: &[Word]) -> Says {
    if let Some(asked) = at_the_end(part) {
        return Says::Asks(asked.language, asked.early(step));
    }
    let is_signs = part.iter().any(|word| word.marked.starts_with(is_a_word_alone));
    // The verb is still to come there, and the signs before it are other words in Chinese.
    let runs_to_the_end = |word: &Word| word.marked.starts_with(|c: char| is_korean(c) || is_kana(c));
    if part[0].marked.starts_with(is_a_word_alone) && part.iter().any(runs_to_the_end) {
        return Says::Nothing;
    }
    let mut words = part;
    while !words.is_empty() {
        let front = FRONT.find(words, |_| true);
        // "Làm ơn" is a courtesy, though "làm" makes something, and "le" is no "lê" without its accent.
        let least = front.as_ref().map(Found::weight);
        if let Some(asked) = in_front(words, least) {
            return Says::Asks(asked.language, asked.early(step));
        }
        words = match front {
            Some(found) => match found.says {
                Front::Courtesy => &words[found.at.end..],
                Front::When => match behind_then(words, found.language) {
                    Some(words) => words,
                    None => return Says::When,
                },
            },
            None => break,
        };
    }
    match infinitive(words).or_else(|| in_chinese(words)) {
        Some(asked) => Says::Asks(asked.language, asked.early(step)),
        None if words.is_empty() || is_signs => Says::Nothing,
        None => Says::Unknown,
    }
}

impl Asked<'_> {
    fn early(&self, step: &str) -> Early {
        match self.act {
            Act::May(way) => Early::Yes(way),
            Act::Waits(why) => Early::Waits(why),
            Act::Presses => pressed(step, self.beside),
        }
    }
}

/// What comes of a button or a key by its `name`, which may stand among other words: "the button that says send".
fn pressed(step: &str, name: &[Word]) -> Early {
    static ENTER: LazyLock<Table<()>> = LazyLock::new(|| of_cell(Edge::Start, |around| around.enter));
    let Some(last) = name.last() else {
        return Early::Yes(Way::Turns);
    };
    if (0..name.len()).any(|at| ENTER.find(&name[at..], |_| true).is_some()) {
        return Early::Waits(Why::Sends);
    }
    let from = |word: &Word| &step[word.at.start..last.at.end];
    // In some languages only the whole name is known: "Versturen" of "op de knop Versturen".
    let mut ends = name[name.len().saturating_sub(MOST_OF_A_NAME)..].iter().map(from);
    let effect = ends.find_map(words::button_does);
    match effect.or_else(|| words::effects(from(&name[0])).pop_first()) {
        Some(effect) => Early::Waits(why(effect)),
        None => Early::Yes(Way::Turns),
    }
}

fn why(effect: Effect) -> Why {
    match effect {
        Effect::Sends => Why::Sends,
        Effect::Deletes => Why::Deletes,
        Effect::Pays => Why::Pays,
        Effect::SignsIn => Why::SignsIn,
        Effect::Closes => Why::Closes,
        Effect::Leaves | Effect::Itself => Why::Changes,
    }
}

static FRONT: LazyLock<Table<Front>> = LazyLock::new(|| {
    let cells = AROUND.iter().flat_map(|around| {
        [
            (around.language, around.before, Front::Courtesy),
            (around.language, around.when, Front::When),
        ]
    });
    Table::new(Edge::Start, cells)
});
/// The acts by the edge where they stand.
static IN_FRONT: LazyLock<Table<Act>> = LazyLock::new(|| Table::of(Edge::Start, acts(Edge::Start)));
static AT_THE_END: LazyLock<Table<Act>> = LazyLock::new(|| Table::of(Edge::End, acts(Edge::End)));

fn acts(edge: Edge) -> impl Iterator<Item = (Language, String, Act)> {
    let cells = ACTS
        .iter()
        .flat_map(|(act, cells)| Language::ALL.into_iter().zip(cells).map(move |cell| (*act, cell)));
    cells.flat_map(move |(act, (language, cell))| {
        let ways = cell.split('|').filter_map(move |way| stands_at(edge, language, way));
        ways.map(move |way| (language, way, act))
    })
}

/// The way as it stands at this edge. `None`: it does not.
fn stands_at(edge: Edge, language: Language, way: &str) -> Option<String> {
    let is_last = matches!(language, Japanese | Korean);
    let has_infinitives = matches!(language, German | Dutch);
    match edge {
        Edge::Start if is_last => None,
        // "Löschen Sie das." With nothing behind it an infinitive asks at the end: "das löschen".
        Edge::Start if has_infinitives && way.ends_with('n') && !way.contains([' ', '…']) => {
            Some(format!("{way} sie"))
        }
        Edge::Start => Some(way.to_owned()),
        // Not "teile" or "miete", which are things there.
        Edge::End if has_infinitives => {
            let is_one = way.ends_with(['n', 't']) && !way.contains('…');
            is_one.then(|| way.to_owned())
        }
        Edge::End => is_last.then(|| way.to_owned()),
    }
}

/// All of the words, and then what is left each time that a courtesy behind them is taken away.
fn without_courtesies(words: &[Word]) -> impl Iterator<Item = &[Word]> {
    static BEHIND: LazyLock<Table<()>> = LazyLock::new(|| of_cell(Edge::End, |around| around.behind));
    successors(Some(words), |words| {
        BEHIND.find(words, |_| true).map(|found| &words[..found.at.start])
    })
}

/// "Borra la nota", "schick sie ab". `least`: the weight of what else these words can be.
fn in_front(words: &[Word], least: Option<(bool, usize)>) -> Option<Asked<'_>> {
    let words = without_courtesies(words).last()?;
    let found = IN_FRONT.find_verb(words)?;
    if Some(found.weight()) < least {
        return None;
    }
    let is_foreign = !matches!(found.language, German | Dutch) && matches!(found.says, Act::Waits(_));
    // "Post" is the mail in "Post öffnen", which no English sentence ends with.
    if is_foreign
        && let Some(asked) = infinitive(words)
        && matches!(asked.act, Act::May(_))
    {
        return Some(asked);
    }
    Some(Asked {
        act: found.says,
        language: found.language,
        // Also what stands between two halves: "push the send button".
        beside: up_to_and(&words[1..], found.language),
    })
}

/// "Die Nachricht abschicken", "de mail versturen".
fn infinitive(words: &[Word]) -> Option<Asked<'_>> {
    [German, Dutch].into_iter().find_map(|language| {
        let words = without_courtesies(up_to_and(words, language)).last()?;
        let found = AT_THE_END.find(words, |one| one == language)?;
        let beside = &words[..found.at.start];
        // What is "zu löschen" belongs to another word.
        let is_apart = beside
            .last()
            .is_none_or(|word| !["zu", "te"].contains(&word.plain.as_str()));
        is_apart.then_some(Asked {
            act: found.says,
            language: found.language,
            beside,
        })
    })
}

/// "メモを消して", "메모 지워 줘". The first of several things counts: "메모 지우고 달력 열어".
fn at_the_end(part: &[Word]) -> Option<Asked<'_>> {
    let part = up_to_and(up_to_and(part, Japanese), Korean);
    let goes_on = |end: &usize| ends_with_and(&part[..*end], &part[*end]);
    let mut ends = (1..part.len()).filter(goes_on).chain([part.len()]);
    ends.find_map(|end| {
        without_courtesies(&part[..end]).find_map(|words| {
            let found = AT_THE_END.find(words, |language| matches!(language, Japanese | Korean))?;
            // "사" buys, and "복사" copies.
            let is_a_word = found.language == Japanese || words[found.at.start].is_apart;
            is_a_word.then_some(Asked {
                act: found.says,
                language: found.language,
                beside: &words[..found.at.start],
            })
        })
    })
}

/// The last of these is a verb with "and" in it: "지우고", and "消して" where the next thing follows, which begins with no
/// small letter. "지우라고" is what somebody is told.
fn ends_with_and(words: &[Word], next: &Word) -> bool {
    const TELLS: [&str; 4] = ["라", "다", "자", "냐"];
    let is_small = |c: char| matches!(c, '\u{3041}'..='\u{309f}');
    let mut words = words.iter().rev().map(|word| word.marked.as_str());
    match words.next() {
        Some("고") => next.is_apart && words.next().is_some_and(|word| !TELLS.contains(&word)),
        Some("て" | "で") => !next.marked.starts_with(is_small),
        _ => false,
    }
}

/// In Chinese much can stand before the act: "把笔记删掉", "给Ana打电话". Behind "把" and its thing the last one counts.
fn in_chinese(words: &[Word]) -> Option<Asked<'_>> {
    const TAKES: [&str; 3] = ["把", "将", "將"];
    let words = up_to_and(words, Chinese);
    let (mut at, mut last) = (0, None);
    while at < words.len() {
        let Some(found) = IN_FRONT.find(&words[at..], |language| language == Chinese) else {
            at += 1;
            continue;
        };
        let asked = Asked {
            act: found.says,
            language: found.language,
            beside: &words[at + 1..],
        };
        if !words[..at].iter().any(|word| TAKES.contains(&word.marked.as_str())) {
            return Some(asked);
        }
        (at, last) = (at + found.at.end, Some(asked));
    }
    last
}

/// What is to be done when the "if" has no comma behind it: "如果有空就订两张".
fn behind_then(words: &[Word], language: Language) -> Option<&[Word]> {
    static THEN: LazyLock<Table<()>> = LazyLock::new(|| of_cell(Edge::Start, |around| around.then));
    (1..words.len()).find_map(|at| {
        let then = THEN.find(&words[at..], |one| one == language)?;
        Some(&words[at + then.at.end..])
    })
}

/// The letters that only Japanese has.
fn is_kana(c: char) -> bool {
    matches!(c, '\u{3041}'..='\u{30ff}')
}
