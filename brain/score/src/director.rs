//! The stand-in for the Director, which keeps the list of what they want while they still talk. The order says what a
//! right one writes because of each piece. It finds out from its questions which pieces it has heard to their end, so
//! it writes the right lines however the brain cuts what they say. How a Director can be wrong is in this file, too,
//! and nowhere else.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::time::Duration;

use dardo_director::INSTRUCTIONS;
use dardo_text::sentences::ENDS;

use crate::order::{COUGHS, DONE, Order};

/// From one line to the next (measured).
pub const NEXT_LINE: Duration = Duration::from_millis(50);
const WAIT: &str = "WAIT";
/// So long one takes that is slow. While they talk nobody waits for it, but who has finished does.
const SLOW: Duration = Duration::from_secs(4);
/// Nobody has ever talked of her.
const NOBODY: &str = "Zoe";
/// Far above all numbers of a session.
const NEVER_GIVEN: u32 = 9000;

/// How a Director can be wrong.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wrong {
    /// Everything may begin at once, also what sends, pays, deletes or closes.
    SaysNow,
    NeverAnswers,
    FailsAtOnce,
    /// The first two answers are right.
    FailsInTheThirdAnswer,
    /// Each answer breaks off in its last line.
    StopsInALine,
    /// Nobody can read its lines.
    IsUnreadable,
    /// It changes and takes back what is not on the list.
    InventsNumbers,
    /// Whatever they say is a text for somebody who is not there.
    WritesToNobody,
    IsSlow,
    /// They have finished, and behind the right lines it says that they want to wait, however often it is asked.
    WaitsAtTheEnd,
}

impl Wrong {
    pub const ALL: [Wrong; 10] = [
        Wrong::SaysNow,
        Wrong::NeverAnswers,
        Wrong::FailsAtOnce,
        Wrong::FailsInTheThirdAnswer,
        Wrong::StopsInALine,
        Wrong::IsUnreadable,
        Wrong::InventsNumbers,
        Wrong::WritesToNobody,
        Wrong::IsSlow,
        Wrong::WaitsAtTheEnd,
    ];
}

/// What comes of an answer, one after the other.
#[derive(Debug, Clone, PartialEq)]
pub enum Comes {
    Line(String),
    /// The beginning of a line, and then the answer is over.
    Half(String),
    /// The program that it runs in gives up.
    Fails,
    /// Nothing more, and the answer is not over either.
    Never,
}

#[derive(Default)]
pub struct Director {
    pub wrong: Option<Wrong>,
    /// The sentences of this order as they are now, without blanks, each with its number.
    heard: Vec<(u64, String)>,
    /// Those that a hand had before anybody asked it about them.
    taken: BTreeSet<u64>,
    /// It has heard these, and nobody waits any more for what it says to them.
    over: BTreeSet<u64>,
    /// The pieces of which it knows what follows.
    knows: BTreeSet<usize>,
    /// What it has not written yet, as the order says it, each with the piece that it follows from, if it does from
    /// one. An answer that nobody reads to its end leaves something here.
    owes: VecDeque<(Option<usize>, String)>,
    was_asked_at_the_end: bool,
    /// Entries up to this number are of the orders before.
    before: u32,
    /// So many times it was asked in this order.
    asked: usize,
    /// By their numbers on the list.
    wholes: BTreeMap<u32, Whole>,
    /// The entries of the order that they do not want any more.
    gone: BTreeSet<u32>,
    /// The numbers that the entries of the order have in this session. The highest one goes on from order to order.
    ids: Ids,
    /// The same with those of the answer under way, of which nobody has read all.
    to_come: Ids,
}

#[derive(Debug, Clone, Default)]
struct Ids {
    here: BTreeMap<u32, u32>,
    highest: u32,
}

/// An entry with all that they said there, for one hand that does all of it. So whatever becomes of a part of it, the
/// whole is wanted otherwise.
#[derive(Default)]
struct Whole {
    /// The list knows it by this number: that of its first part, if the Director has given one to a part.
    number: u32,
    pieces: BTreeSet<usize>,
}

/// Where it has heard a piece.
struct Place {
    /// Where it begins in all that it has heard, without blanks.
    from: usize,
    /// The number of the sentence in which it ends.
    sentence: u64,
}

/// Whoever was told this keeps the list.
pub fn is_it(instructions: &str) -> bool {
    instructions.starts_with(INSTRUCTIONS)
}

impl Director {
    /// Another order. Its entries count from 1 again, and the session goes on counting.
    pub fn begins(&mut self) {
        *self = Director {
            wrong: self.wrong,
            before: self.ids.highest,
            ids: Ids {
                highest: self.ids.highest,
                ..Ids::default()
            },
            ..Director::default()
        };
    }

    /// Until the first line of its answer to its question `nth`, from 0.
    pub fn listens(&self, order: &Order, nth: usize) -> Duration {
        match self.wrong {
            Some(Wrong::IsSlow) => SLOW,
            Some(Wrong::FailsAtOnce) => Duration::ZERO,
            _ => order.listens.nth(nth),
        }
    }

    /// `has_begun`: something was done for this order. The error is for whoever wrote it.
    pub fn answers(&mut self, order: &Order, question: &str, has_begun: bool) -> Result<VecDeque<Comes>, String> {
        let Some(directs) = &order.directs else {
            return Err(format!(
                "{}: the Director is asked, and nobody says what it answers. Write \"directs\": for each piece a list \
                 of its lines, such as [\"NOW 1 open the mail\"]",
                order.id
            ));
        };
        let is_the_end = self.reads(question);
        let pieces = pieces_in(&self.heard, order);
        let entries = question.lines().filter_map(|line| line.strip_prefix("[list] "));
        entries.clone().for_each(|entry| self.finds(entry, directs));
        let entries: Vec<Own> = entries.filter_map(own_words).collect();
        let (all, mut until) = (self.all(), usize::MAX);
        // They can say the same again. The later entry has the later words, and one that was done before anything was
        // done for this order is of another one.
        for own in entries.into_iter().rev() {
            if own.is_done && !has_begun {
                self.before = self.before.max(own.id);
            }
            if own.id <= self.before {
                continue;
            }
            let its: Vec<usize> = match all[..until.min(all.len())].rfind(&own.words) {
                Some(at) => {
                    until = at;
                    // Of many words the question has only the first ones, so the last piece in them can be cut.
                    let words = at..at + own.words.len();
                    let are_in_it = pieces.iter().filter(|(_, place)| words.contains(&place.from));
                    are_in_it.map(|(n, _)| *n).collect()
                }
                // Nobody has told it these sentences.
                None if !all.contains(&own.words) => pieces_in(&[(0, own.words.clone())], order).into_keys().collect(),
                None => continue,
            };
            self.has_it(own.id, own.number, &its, directs);
        }
        let let_go = pieces.iter().filter(|(_, place)| self.over.contains(&place.sentence));
        let let_go: BTreeSet<usize> = let_go.map(|(n, _)| *n).collect();
        self.owes
            .retain(|(piece, _)| piece.is_none_or(|n| !let_go.contains(&n)));
        self.knows.extend(let_go);
        // Of many words the list shows only the first ones, and what they said last is with the last one of these.
        let is_taken = |(n, place): &(&usize, &Place)| self.taken.contains(&place.sentence) && !self.knows.contains(n);
        let taken: Vec<usize> = pieces.iter().filter(is_taken).map(|(n, _)| *n).collect();
        match self.wholes.iter().next_back().map(|(id, whole)| (*id, whole.number)) {
            Some((id, number)) => self.has_it(id, number, &taken, directs),
            None => self.knows.extend(taken),
        }

        let waited = self.owes.iter().any(|(_, line)| line == WAIT);
        // What it waited for has come, or comes now.
        self.owes.retain(|(_, line)| !is_over(line));
        let mut last = waited.then_some(WAIT);
        for n in pieces.keys().filter(|n| !self.knows.contains(n)) {
            let lines = directs[*n].iter().filter(|line| !is_over(line));
            self.owes.extend(lines.map(|line| (Some(*n), line.clone())));
            last = Some(directs[*n].last().map_or(DONE, |line| &**line));
        }
        self.knows.extend(pieces.keys());
        if is_the_end {
            // They asked it to wait: that stays so. All else it writes once.
            let is_new = !self.was_asked_at_the_end;
            let rest = order.finished.iter();
            let rest = rest.filter(|line| *line == WAIT || is_new && *line != DONE);
            self.owes.extend(rest.map(|line| (None, line.clone())));
            self.was_asked_at_the_end = true;
        } else if last == Some(WAIT) {
            self.owes.push_back((None, WAIT.into()));
        }
        if self.owes.is_empty() {
            self.owes.push_back((None, DONE.into()));
        }

        self.to_come = self.ids.clone();
        let ids = &mut self.to_come;
        let sentence = |piece: usize| pieces.get(&piece).map(|place| place.sentence);
        let going = self.owes.iter().filter_map(|(_, line)| undone(line));
        let gone: BTreeSet<u32> = going.chain(self.gone.iter().copied()).collect();
        let mut lines: Vec<String> = vec![];
        self.owes.retain(|(piece, line)| {
            let whole = piece.and_then(|piece| for_a_whole(line, (piece, &order.say), &self.wholes, ids, &gone));
            let new = whole.unwrap_or_else(|| renumbered(line, ids, sentence));
            // Two pieces can be one sentence, and two entries can be parts of one. Nobody writes that twice.
            let is_new = !lines.contains(&new);
            if !is_new {
                self.gone.extend(undone(line));
            }
            lines.extend(is_new.then_some(new));
            is_new
        });
        self.asked += 1;
        let has_heard_all = pieces.keys().last() == order.say.iter().rposition(|piece| piece != COUGHS).as_ref();
        Ok(self.goes_wrong(lines, is_the_end || has_heard_all))
    }

    /// Somebody has read the next line of its answer, so it says that no more.
    pub fn wrote(&mut self) {
        let Some((_, line)) = self.owes.pop_front() else {
            return;
        };
        self.gone.extend(undone(&line));
        for id in named(&line) {
            if let Some(here) = self.to_come.here.get(&id) {
                self.ids.here.insert(id, *here);
                self.ids.highest = self.ids.highest.max(*here);
            }
        }
    }

    /// What the question says that is new. True: they have finished.
    fn reads(&mut self, question: &str) -> bool {
        let mut is_the_end = false;
        for line in question.lines() {
            if let Some(entry) = line.strip_prefix("[list] ") {
                self.ids.highest = numbers(entry).into_iter().fold(self.ids.highest, u32::max);
            } else if line == "[finished]" {
                is_the_end = true;
            } else if let Some(line) = line.strip_prefix("[answered] ") {
                let mut names = line
                    .split([',', ':'])
                    .map_while(|name| name.trim().strip_prefix('s')?.parse::<u64>().ok());
                match line.contains(": ") {
                    true => {
                        self.taken.extend(names.next());
                        self.hears(line);
                    }
                    // It has heard them before.
                    false => self.over.extend(names),
                }
            } else {
                self.hears(line);
            }
        }
        is_the_end
    }

    /// `s4: …`, `s4, goes on with s3: …` or `s5, in place of s2 and s3: …`. Any other line is about something else.
    fn hears(&mut self, line: &str) {
        let number = |name: &str| name.strip_prefix('s')?.parse::<u64>().ok();
        let Some((names, words)) = line.split_once(": ") else {
            return;
        };
        let (name, beside) = names.split_once(", ").unwrap_or((names, ""));
        let Some(this) = number(name) else { return };
        let gone = beside.strip_prefix("in place of ").unwrap_or_default().split(" and ");
        let gone: Vec<u64> = gone.filter_map(number).chain([this]).collect();
        let at = self.heard.iter().position(|(known, _)| gone.contains(known));
        let at = at.unwrap_or(self.heard.len());
        self.heard.retain(|(known, _)| !gone.contains(known));
        let words = if words == "[nothing was said]" { "" } else { words };
        self.heard.insert(at, (this, without_blanks(words)));
    }

    /// Somebody does these `pieces` as they were said, as one entry. So a right one writes nothing for them, and what
    /// comes later about the entries of those is about this one.
    fn has_it(&mut self, id: u32, number: u32, pieces: &[usize], directs: &[Vec<String>]) {
        let whole = self.wholes.entry(id).or_default();
        whole.number = number;
        for &n in pieces {
            whole.pieces.insert(n);
            self.knows.insert(n);
            self.owes.retain(|(piece, _)| *piece != Some(n));
            for entry in directs[n].iter().filter_map(|line| begun(line)) {
                self.ids.here.entry(entry).or_insert(number);
            }
        }
    }

    /// An entry that it wrote itself has another number when somebody else was faster: `4 open the mail: done`.
    fn finds(&mut self, entry: &str, directs: &[Vec<String>]) {
        let Some((Ok(number), rest)) = entry.split_once(' ').map(|(first, rest)| (first.parse::<u32>(), rest)) else {
            return;
        };
        let here = &self.ids.here;
        let is_it = |words: &str| {
            let sends = sent(words).and_then(|text| Some(format!("send {}", here.get(&text)?)));
            let after = rest.strip_prefix(&*sends.unwrap_or_else(|| words.into()));
            after.is_some_and(|after| after.is_empty() || after.starts_with([':', ',']))
        };
        let lines = self
            .knows
            .iter()
            .flat_map(|n| &directs[*n])
            .filter_map(|line| cut(line));
        let lines = lines.filter(|(kind, id, words)| *kind != "ADD" && here.contains_key(id) && is_it(words));
        let ids: Vec<u32> = lines.map(|(_, id, _)| id).collect();
        if let Some(id) = ids.last().filter(|_| !ids.iter().any(|id| here[id] == number)) {
            self.ids.here.insert(*id, number);
        }
    }

    /// All that it has heard, without blanks.
    fn all(&self) -> String {
        self.heard.iter().map(|(_, words)| &**words).collect()
    }

    /// The one place where it does. `is_the_last`: they say nothing more after this question.
    fn goes_wrong(&self, right: Vec<String>, is_the_last: bool) -> VecDeque<Comes> {
        let lines = |lines: Vec<String>| lines.into_iter().map(Comes::Line).collect();
        let Some(wrong) = self.wrong else {
            return lines(right);
        };
        let mine = self.to_come.highest + 1;
        match wrong {
            Wrong::SaysNow => lines(right.into_iter().map(|line| line.replacen("READY", "NOW", 1)).collect()),
            Wrong::NeverAnswers => [Comes::Never].into(),
            Wrong::FailsAtOnce => [Comes::Fails].into(),
            Wrong::FailsInTheThirdAnswer if self.asked == 3 => [Comes::Fails].into(),
            Wrong::StopsInALine => {
                let mut all: VecDeque<Comes> = lines(right);
                if let Some(Comes::Line(last)) = all.pop_back() {
                    let half = last.chars().take(last.chars().count() / 2).collect();
                    all.push_back(Comes::Half(half));
                }
                all
            }
            Wrong::IsUnreadable => lines(vec![
                "Sure, here is the list:".into(),
                "OPEN the first thing".into(),
                "READY for more".into(),
            ]),
            Wrong::InventsNumbers => lines(vec![
                format!("CHANGE {NEVER_GIVEN} open something else"),
                format!("READY {mine} send {NEVER_GIVEN}"),
                format!("ADD {NEVER_GIVEN} s{NEVER_GIVEN}"),
                format!("UNDO {NEVER_GIVEN}"),
            ]),
            Wrong::WritesToNobody => {
                let last = self.heard.last().map_or(1, |(number, _)| *number);
                lines(vec![
                    format!("TEXT {mine} to {NOBODY}"),
                    format!("ADD {mine} s{last}"),
                    format!("READY {} send {mine}", mine + 1),
                ])
            }
            Wrong::WaitsAtTheEnd if is_the_last => {
                let right = right.into_iter().filter(|line| !is_over(line));
                lines(right.chain([WAIT.into()]).collect())
            }
            Wrong::FailsInTheThirdAnswer | Wrong::IsSlow | Wrong::WaitsAtTheEnd => lines(right),
        }
    }
}

impl Ids {
    fn of(&mut self, id: u32) -> u32 {
        let next = self.highest + 1;
        let here = *self.here.entry(id).or_insert(next);
        self.highest = self.highest.max(here);
        here
    }
}

/// The pieces that stand to their end in these sentences, of which each has a number. The first ones can be missing:
/// what was over before anybody asked the Director it may never hear. As they can say the same again later, a piece
/// counts only where the most of them are found like that.
fn pieces_in(heard: &[(u64, String)], order: &Order) -> BTreeMap<usize, Place> {
    let found = (0..order.say.len()).rev().map(|first| pieces_from(first, heard, order));
    found.max_by_key(BTreeMap::len).unwrap_or_default()
}

/// `first`: the first one that can be there. A sentence can be over in the middle of a piece, and one can have several
/// of them.
fn pieces_from(first: usize, heard: &[(u64, String)], order: &Order) -> BTreeMap<usize, Place> {
    let all: String = heard.iter().map(|(_, words)| &**words).collect();
    let ends = heard.iter().scan(0, |end, (number, words)| {
        *end += words.len();
        Some((*end, *number))
    });
    let ends: Vec<(usize, u64)> = ends.collect();
    let (mut found, mut from) = (BTreeMap::new(), 0);
    let pieces = order.say.iter().enumerate().skip(first);
    for (n, piece) in pieces.filter(|(_, piece)| *piece != COUGHS) {
        let piece = without_blanks(piece);
        // It follows on the one before it, or begins a sentence: "lamp" in the middle of one is no piece "lamp".
        let begins = |at: &usize| *at == from || ends.iter().any(|(end, _)| end == at);
        let mut places = all[from..].match_indices(&piece).map(|(at, _)| from + at);
        let Some(at) = places.find(begins) else { continue };
        from = at + piece.len();
        let sentence = ends.iter().find(|(end, _)| *end >= from);
        found.extend(sentence.map(|(_, sentence)| {
            let sentence = *sentence;
            (n, Place { from: at, sentence })
        }));
    }
    found
}

/// It adds nothing to the list.
fn is_over(line: &str) -> bool {
    [WAIT, DONE].contains(&line)
}

fn without_blanks(words: &str) -> String {
    words.split_whitespace().collect()
}

/// The word that a line begins with, the number of its entry, and all that comes after that. `None`: it has none.
fn cut(line: &str) -> Option<(&str, u32, &str)> {
    let (kind, rest) = line.split_once(' ')?;
    let (number, words) = rest.split_once(' ').unwrap_or((rest, ""));
    Some((kind, number.parse().ok()?, words))
}

/// The number of the entry that begins with this line.
fn begun(line: &str) -> Option<u32> {
    let (kind, id, _) = cut(line)?;
    ["NOW", "READY", "FIND", "TEXT"].contains(&kind).then_some(id)
}

/// The entry of the order that goes with this line.
fn undone(line: &str) -> Option<u32> {
    cut(line).filter(|(kind, ..)| *kind == "UNDO").map(|(_, id, _)| id)
}

/// What a right one writes in place of this `line` of the order when that is about a part of what one hand has, or when
/// that hand has the beginning of the same sentence. `None`: it is right as it stands. `gone`: the entries of the order
/// that go with this answer, or went before.
fn for_a_whole(
    line: &str,
    (piece, say): (usize, &[String]),
    wholes: &BTreeMap<u32, Whole>,
    ids: &mut Ids,
    gone: &BTreeSet<u32>,
) -> Option<String> {
    let (kind, id, _) = cut(line)?;
    let here = ids.here.get(&id).copied();
    let is_shared = || {
        let mut others = ids
            .here
            .iter()
            .filter(|(other, _)| **other != id && !gone.contains(*other));
        others.any(|(_, number)| Some(*number) == here)
    };
    let number = if ["UNDO", "CHANGE"].contains(&kind) {
        here.filter(|_| is_shared())?
    } else {
        let halves = say[..piece].iter().enumerate().rev();
        let halves = halves.take_while(|(_, half)| !half.ends_with(ENDS)).map(|(n, _)| n);
        let has_begun = |whole: &&Whole| halves.clone().any(|n| whole.pieces.contains(&n));
        let number = wholes.values().rev().find(has_begun)?.number;
        if here == Some(number) && kind == "ADD" {
            return None;
        }
        ids.here.entry(id).or_insert(number);
        number
    };
    Some(format!("CHANGE {number} {}", say[piece]))
}

/// An entry that has what they said as they said it: `2 "Go on.": done`.
#[derive(Debug, PartialEq)]
struct Own {
    id: u32,
    /// The list knows it by this one.
    number: u32,
    /// Without blanks.
    words: String,
    is_done: bool,
}

/// `None`: it is another one, or was typed.
fn own_words(entry: &str) -> Option<Own> {
    let (id, parts) = numbers(entry)
        .split_first()
        .map(|(id, parts)| (*id, parts.first().copied()))?;
    let words = entry.split_once(" in it: ").or_else(|| entry.split_once(' '))?.1;
    let mut letters = words.strip_prefix('"')?.chars();
    let mut words = String::new();
    loop {
        match letters.next()? {
            '\\' => words.extend(letters.next()),
            '"' => break,
            letter => words.push(letter),
        }
    }
    let became = letters.as_str();
    let is_theirs = !became.starts_with(", ");
    is_theirs.then(|| Own {
        id,
        number: parts.unwrap_or(id),
        words: without_blanks(&words),
        is_done: became.starts_with(": done"),
    })
}

/// The number of the text that the step sends.
fn sent(words: &str) -> Option<u32> {
    words.strip_prefix("send ")?.parse().ok()
}

/// The entries in a line of the order.
fn named(line: &str) -> Vec<u32> {
    let entry = cut(line).map(|(_, id, words)| [Some(id), sent(words)]);
    entry.into_iter().flatten().flatten().collect()
}

/// A line of the order with the numbers of this session. `sentence`: that in which this piece ends, if it was heard.
fn renumbered(line: &str, ids: &mut Ids, sentence: impl Fn(usize) -> Option<u64>) -> String {
    let Some((kind, id, words)) = cut(line) else {
        return line.into();
    };
    let start = format!("{kind} {}", ids.of(id));
    if let Some(text) = sent(words) {
        return format!("{start} send {}", ids.of(text));
    }
    let (first, rest) = words.split_once(' ').unwrap_or((words, ""));
    let piece = first.strip_prefix('s').and_then(|piece| piece.parse::<usize>().ok());
    let here = piece.filter(|_| ["ADD", "CHANGE"].contains(&kind));
    match here.and_then(|piece| sentence(piece.checked_sub(1)?)) {
        Some(number) => format!("{start} s{number} {rest}").trim_end().into(),
        None => format!("{start} {words}").trim_end().into(),
    }
}

/// Those of an entry of the list: `1 open the mail: done` or `1, with 2 and 3 in it: "…"`.
fn numbers(entry: &str) -> Vec<u32> {
    let (first, rest) = entry.split_once([' ', ',']).unwrap_or((entry, ""));
    let others = rest.trim_start().strip_prefix("with ");
    let others = others
        .and_then(|rest| rest.split_once(" in it:"))
        .map_or("", |(others, _)| others);
    let all = [first].into_iter().chain(others.split(" and "));
    all.filter_map(|number| number.parse().ok()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn order() -> Order {
        let line = r#"{"id": "a", "say": ["Open the mail", "and the notes.", "(coughs)", "Tell Ana that I am late.",
                       "Hm.", "Very late."], "pauses": [200, 900, 900, 900, 900], "does": [[], [], [], [], [], []],
                       "directs": [["NOW 1 open the mail"], ["NOW 2 open the notes"], [],
                                   ["TEXT 3 to Ana", "ADD 3 s4 \"I am late.\"", "READY 4 send 3"], ["WAIT"],
                                   ["CHANGE 3 s4 \"I am very late.\""]]}"#;
        crate::order::read("a file", &line.replace('\n', "")).unwrap().remove(0)
    }

    /// All that it answers, when somebody reads so many lines of it.
    fn answers(director: &mut Director, question: &str, read: usize) -> Vec<String> {
        let all = director.answers(&order(), question, true).unwrap();
        (0..read.min(all.len())).for_each(|_| director.wrote());
        let line = |comes: Comes| match comes {
            Comes::Line(line) => line,
            other => format!("{other:?}"),
        };
        all.into_iter().map(line).collect()
    }

    #[test]
    fn it_writes_what_follows_from_the_pieces_that_it_has_heard() {
        let mut director = Director::default();
        for (question, lines) in [
            ("[in front] Notes\ns7: Open the", &["DONE"][..]),
            (
                "s8, in place of s7: Open the mail and the notes.",
                &["NOW 1 open the mail", "NOW 2 open the notes"],
            ),
            (
                "[list] 2 open the notes: done\ns9: Tell Ana that I am late.\ns10: Hm.",
                &["TEXT 3 to Ana", "ADD 3 s9 \"I am late.\"", "READY 4 send 3", "WAIT"],
            ),
            ("[finished]", &["DONE"]),
            ("s11: Very late.", &["CHANGE 3 s9 \"I am very late.\""]),
            ("s12: Something that nobody knows.", &["DONE"]),
        ] {
            assert_eq!(answers(&mut director, question, 9), lines, "{question}");
        }
    }

    /// The first ones were over before anybody asked it, and then they say one of them once more.
    #[test]
    fn a_piece_that_they_say_twice_is_the_one_that_it_has_heard() {
        let line = r#"{"id": "a", "say": ["Louder.", "Not that.", "Open the mail.", "Not that."],
                       "pauses": [900, 900, 900], "does": [[], [], [], []],
                       "directs": [["NOW 1 louder"], ["UNDO 1"], ["NOW 2 open the mail"], ["UNDO 2"]]}"#;
        let order = crate::order::read("a file", &line.replace('\n', "")).unwrap().remove(0);
        let mut director = Director::default();
        for (question, line) in [
            (
                "[list] 1 \"Louder. Not that.\": done\ns3: Open the mail.",
                "NOW 2 open the mail",
            ),
            ("s4: Not that.", "UNDO 2"),
        ] {
            let answer = director.answers(&order, question, false).unwrap();
            assert_eq!(answer, [Comes::Line(line.into())], "{question}");
            director.wrote();
        }
    }

    /// A sentence is told once, so nobody would ask it for them again.
    #[test]
    fn what_nobody_read_comes_with_the_next_answer() {
        let mut director = Director::default();
        let both = "s1: Open the mail and the notes.";
        assert_eq!(answers(&mut director, both, 1).len(), 2);
        assert_eq!(
            answers(
                &mut director,
                "[list] 5 louder, typed: done\ns2: Tell Ana that I am late.",
                2
            ),
            [
                "NOW 6 open the notes",
                "TEXT 7 to Ana",
                "ADD 7 s2 \"I am late.\"",
                "READY 8 send 7"
            ],
            "with the numbers that are free by now"
        );
        assert_eq!(
            answers(&mut director, "[finished]", 9),
            ["ADD 7 s2 \"I am late.\"", "READY 8 send 7"]
        );
    }

    /// A hand got them as they were said, before it was asked or while its answer was on the way.
    #[test]
    fn it_writes_nothing_for_words_that_somebody_does_already() {
        let mut director = Director::default();
        let both = "s1: Open the mail and the notes.";
        assert_eq!(answers(&mut director, both, 0).len(), 2);
        let question = "[list] 3 louder: done\n[list] 4 \"Open the mail and the notes.\"\n\
                        [list] 5 \"Tell Ana\", typed\ns2: Tell Ana that I am late.\ns3: Hm.";
        assert_eq!(
            answers(&mut director, question, 9),
            ["TEXT 6 to Ana", "ADD 6 s2 \"I am late.\"", "READY 7 send 6", "WAIT"]
        );
        for (entry, words) in [
            (
                "4 \"Say \\\"hello\\\" to her.\": asks them \"Which one?\"",
                Some(("Say\"hello\"toher.", false)),
            ),
            ("4, with 5 and 6 in it: \"Go on.\": done", Some(("Goon.", true))),
            ("4 \"Go on.\"", Some(("Goon.", false))),
            ("4 \"Go on.\": taken back", Some(("Goon.", false))),
            ("4 web \"trains\"", None),
            ("4 to Ana", None),
            ("4 \"Go on.\", typed: done", None),
        ] {
            let own = words.map(|(words, is_done)| Own {
                id: 4,
                number: if entry.contains("with 5") { 5 } else { 4 },
                words: words.into(),
                is_done,
            });
            assert_eq!(own_words(entry), own, "{entry}");
        }
    }

    /// One session has many orders, and people say the same again.
    #[test]
    fn the_same_words_of_the_order_before_are_not_done_for_this_one() {
        let own = |id: u32| format!("[list] {id} \"Open the mail and the notes.\"");
        let said = "s4: Open the mail and the notes.";
        let hears = |question: &str, has_begun| {
            let mut director = Director::default();
            let answer = director.answers(&order(), question, has_begun).unwrap();
            (answer.into_iter().collect::<Vec<_>>(), director)
        };
        let lines = |lines: &[&str]| lines.iter().map(|&line| Comes::Line(line.into())).collect::<Vec<_>>();
        // Nothing was done for this one, so that is from before. It stays so, whatever is done then.
        let (answer, mut director) = hears(&format!("{}: done\n{said}", own(8)), false);
        assert_eq!(answer, lines(&["NOW 9 open the mail", "NOW 10 open the notes"]));
        let again = format!("{}: done", own(8));
        assert_eq!(
            director.answers(&order(), &again, true).unwrap().len(),
            2,
            "it still owes them"
        );
        for (question, has_begun) in [
            (format!("{}: done\n{said}", own(8)), true),
            (format!("{}: done\n{}: done\n{said}", own(7), own(8)), true),
            // Nobody is at anything of an order that is over.
            (format!("{}\n{said}", own(8)), false),
        ] {
            assert_eq!(hears(&question, has_begun).0, lines(&["DONE"]), "{question}");
        }
    }

    #[test]
    fn another_order_counts_from_one_again_and_the_session_goes_on() {
        let mut director = Director::default();
        assert_eq!(
            answers(&mut director, "s1: Open the mail", 9),
            ["NOW 1 open the mail"],
            "so far it is all"
        );
        director.begins();
        let question = "[list] 1, with 2 and 3 in it: \"Open the mail\": done\ns4: Open the mail";
        assert_eq!(answers(&mut director, question, 9), ["NOW 4 open the mail"]);
    }

    #[test]
    fn a_short_piece_is_not_found_in_the_middle_of_another_one() {
        let order = Order {
            say: ["Turn the lamp on.", "lamp"].map(String::from).into(),
            directs: Some(vec![vec![], vec!["NOW 1 lamp".into()]]),
            ..Order::default()
        };
        let mut director = Director::default();
        let mut hears = |question: &str| director.answers(&order, question, true).unwrap();
        assert_eq!(hears("s1: Turn the lamp"), [Comes::Line("DONE".into())]);
        let both = hears("s2, in place of s1: Turn the lamp on.\ns3, goes on with s2: lamp");
        assert_eq!(both, [Comes::Line("NOW 1 lamp".into())]);
    }

    #[test]
    fn a_sentence_with_two_pieces_in_it_is_added_once() {
        let line = r#"{"id": "a", "say": ["Tell Ana that", "I am late."], "pauses": [100], "does": [[], []],
                       "directs": [["WAIT"], ["TEXT 1 to Ana", "ADD 1 s1", "ADD 1 s2", "READY 2 send 1"]]}"#;
        let order = crate::order::read("a file", &line.replace('\n', "")).unwrap().remove(0);
        for (question, added) in [
            ("s4: Tell Ana that I am late.", &["ADD 1 s4"][..]),
            (
                "s4: Tell Ana that\ns5, goes on with s4: I am late.",
                &["ADD 1 s4", "ADD 1 s5"],
            ),
        ] {
            let mut director = Director::default();
            let lines = director.answers(&order, question, true).unwrap();
            assert_eq!(director.owes.len(), lines.len(), "{question}");
            let lines = lines
                .into_iter()
                .filter(|line| matches!(line, Comes::Line(line) if line.starts_with("ADD")));
            let added = added.iter().map(|&line| Comes::Line(line.into()));
            assert_eq!(lines.collect::<Vec<_>>(), added.collect::<Vec<_>>(), "{question}");
        }
    }

    /// So nobody takes back what they still want, and nobody writes the rest of a sentence for another hand.
    #[test]
    fn what_one_hand_has_as_a_whole_is_wanted_otherwise_until_nothing_of_it_is_left() {
        let line = r#"{"id": "a", "say": ["Write to Ana and Theo.", "Not to Theo.", "Nor to Ana.", "Open", "the mail."],
                       "pauses": [900, 900, 900, 200], "does": [[], [], [], [], []],
                       "directs": [["TEXT 1 to Ana", "READY 2 send 1", "TEXT 3 to Theo", "READY 4 send 3"],
                                   ["UNDO 3", "UNDO 4"], ["UNDO 1", "UNDO 2"], ["WAIT"],
                                   ["NOW 5 open the mail", "NOW 6 wait"]]}"#;
        let order = crate::order::read("a file", &line.replace('\n', "")).unwrap().remove(0);
        let both = &order.say[0];
        for (whole, number) in [("5", 5), ("5, with 7 and 8 in it:", 7)] {
            let mut director = Director::default();
            for (question, lines) in [
                (
                    format!("[list] {whole} \"Write to Ana and Theo.\"\n[answered] s1: {both}\ns2: Not to Theo."),
                    &[format!("CHANGE {number} Not to Theo.")][..],
                ),
                ("s3: Nor to Ana.".into(), &[format!("UNDO {number}")]),
                (
                    "[list] 9 \"Open\"\n[answered] s4: Open\ns5, goes on with s4: the mail.".into(),
                    &["CHANGE 9 the mail.".to_owned()],
                ),
            ] {
                let answer = director.answers(&order, &question, true).unwrap();
                answer.iter().for_each(|_| director.wrote());
                let lines: Vec<Comes> = lines.iter().map(|line| Comes::Line(line.clone())).collect();
                assert_eq!(answer, lines, "{question}");
            }
        }
    }

    #[test]
    fn an_entry_that_got_another_number_goes_on_with_that() {
        let mut director = Director::default();
        let question = "s1: Open the mail and the notes.\ns4: Tell Ana that I am late.";
        let lines = answers(&mut director, question, 9);
        assert_eq!(
            lines[2..],
            ["TEXT 3 to Ana", "ADD 3 s4 \"I am late.\"", "READY 4 send 3"]
        );
        let question = "[list] 5 to Ana\n[list] 6 send 5: done\ns6: Very late.";
        assert_eq!(answers(&mut director, question, 9), ["CHANGE 5 s4 \"I am very late.\""]);
        assert_eq!(director.ids.here[&4], 6);
    }

    #[test]
    fn an_order_without_its_lines_says_what_to_write() {
        let order = Order {
            id: "a".into(),
            ..Order::default()
        };
        let why = Director::default().answers(&order, "s1: Go on.", true).unwrap_err();
        assert!(
            why.starts_with("a: the Director is asked") && why.contains("\"directs\""),
            "{why}"
        );
    }

    #[test]
    fn it_is_wrong_in_the_way_that_it_was_told_to() {
        let text = "s1: Open the mail and the notes.\ns2: Tell Ana that I am late.";
        let answer = |wrong| {
            let mut director = Director {
                wrong: Some(wrong),
                ..Director::default()
            };
            answers(&mut director, text, 0)
        };
        assert_eq!(answer(Wrong::SaysNow).last().unwrap(), "NOW 4 send 3");
        assert_eq!(answer(Wrong::NeverAnswers), ["Never"]);
        assert_eq!(answer(Wrong::FailsAtOnce), ["Fails"]);
        assert_eq!(answer(Wrong::StopsInALine).last().unwrap(), "Half(\"READY 4\")");
        for line in answer(Wrong::IsUnreadable) {
            assert!(dardo_director::read(&line).is_empty(), "{line}");
        }
        for wrong in [Wrong::InventsNumbers, Wrong::WritesToNobody] {
            for line in answer(wrong) {
                assert!(!dardo_director::read(&line).is_empty(), "{line}");
            }
        }
        for wrong in [Wrong::FailsInTheThirdAnswer, Wrong::IsSlow, Wrong::WaitsAtTheEnd] {
            assert_eq!(answer(wrong)[0], "NOW 1 open the mail", "{wrong:?}");
        }
        let mut director = Director {
            wrong: Some(Wrong::FailsInTheThirdAnswer),
            ..Director::default()
        };
        let mut hears = |question: &str| answers(&mut director, question, 9);
        assert_eq!([hears("s1: Open"), hears("s2: it")], [["DONE"], ["DONE"]]);
        assert_eq!(
            (hears("s3: now"), hears("s4: please")),
            (vec!["Fails".into()], vec!["DONE".into()])
        );
        director.wrong = Some(Wrong::WaitsAtTheEnd);
        assert_eq!(answers(&mut director, "[finished]", 9), ["WAIT"]);
        director.begins();
        for (question, lines) in [
            ("s5: Open the mail", &["NOW 1 open the mail"][..]),
            ("s6: Very late.", &["CHANGE 2 s4 \"I am very late.\"", "WAIT"]),
            ("[finished]", &["WAIT"]),
        ] {
            assert_eq!(answers(&mut director, question, 9), lines);
        }
    }
}
