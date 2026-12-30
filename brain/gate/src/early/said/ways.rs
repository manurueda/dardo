//! Finds the ways of `acts.rs` and `around.rs` in the words of a step. They lie in a table by the word at their edge, so
//! that a step is read in some microseconds, however many ways there are.

use std::cmp::Reverse;
use std::collections::HashMap;
use std::ops::Range;
use std::sync::LazyLock;

use dardo_text::Language::{self, Arabic, Dutch, German, Italian};
use dardo_text::answers::ANSWERS;

use super::around::{AROUND, Around, LEADS};
use super::parts::{Word, parts};
use crate::reading::normalize;

/// The end of a part that a way is held against.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Edge {
    Start,
    End,
}

/// As it is written, or without its accents. "Drück" presses, and "druck" prints: so the second counts only where the
/// first one finds nothing.
#[derive(Clone, Copy)]
enum Reading {
    Marked,
    Plain,
}

const READINGS: [Reading; 2] = [Reading::Marked, Reading::Plain];

struct Way<T> {
    language: Language,
    /// Other words may stand between two of these.
    pieces: Vec<Vec<String>>,
    says: T,
}

pub(super) struct Found<T> {
    pub says: T,
    pub language: Language,
    /// From its first word to its last one.
    pub at: Range<usize>,
    /// How many of those are its own.
    size: usize,
    /// It stands there with its accents.
    is_marked: bool,
}

type ByWord<T> = HashMap<String, Vec<Way<T>>>;

/// The ways that stand at one edge, by their word there.
pub(super) struct Table<T> {
    edge: Edge,
    marked: ByWord<T>,
    plain: ByWord<T>,
}

impl<T: Copy> Table<T> {
    /// `cells`: as `around.rs` writes them.
    pub fn new(edge: Edge, cells: impl IntoIterator<Item = (Language, &'static str, T)>) -> Table<T> {
        let ways = cells
            .into_iter()
            .flat_map(|(language, cell, says)| cell.split('|').map(move |way| (language, way.to_owned(), says)));
        Table::of(edge, ways)
    }

    /// Each way alone.
    pub fn of(edge: Edge, ways: impl IntoIterator<Item = (Language, String, T)>) -> Table<T> {
        let mut table = Table {
            edge,
            marked: HashMap::new(),
            plain: HashMap::new(),
        };
        for (language, way, says) in ways {
            table.add(Reading::Marked, language, &way, says);
            if !needs_marks(language) {
                table.add(Reading::Plain, language, &way, says);
            }
        }
        table
    }

    /// An empty one is none.
    fn add(&mut self, reading: Reading, language: Language, way: &str, says: T) {
        let pieces: Vec<Vec<String>> = way.split('…').map(|piece| words_of(piece, reading)).collect();
        let edge = match self.edge {
            Edge::Start => pieces.first().and_then(|piece| piece.first()),
            Edge::End => pieces.last().and_then(|piece| piece.last()),
        };
        let Some(edge) = edge.cloned() else { return };
        let ways = match reading {
            Reading::Marked => &mut self.marked,
            Reading::Plain => &mut self.plain,
        };
        ways.entry(edge).or_default().push(Way { language, pieces, says });
    }

    /// The one that stands at the edge of the `words`, in a language that `counts`.
    pub fn find(&self, words: &[Word], counts: impl Fn(Language) -> bool) -> Option<Found<T>> {
        let edge = match self.edge {
            Edge::Start => words.first(),
            Edge::End => words.last(),
        }?;
        let mut readings = READINGS.into_iter();
        readings.find_map(|reading| self.longest(reading, edge.read(reading), words, &counts))
    }

    /// The same at the start, where more may be written onto a verb: "bórrala".
    pub fn find_verb(&self, words: &[Word]) -> Option<Found<T>> {
        let first = words.first()?;
        let with_more = |reading: Reading| {
            let cores = cores(first.read(reading)).into_iter();
            let found = cores.filter_map(|(language, core)| {
                let counts = |one: Language| one == language;
                self.longest(reading, &core, words, &counts)
            });
            found.max_by_key(Found::length)
        };
        self.find(words, |_| true)
            .or_else(|| READINGS.into_iter().find_map(with_more))
    }

    /// Of those with this word at their edge, and with all the others where the `words` have them.
    fn longest(
        &self,
        reading: Reading,
        edge: &str,
        words: &[Word],
        counts: &impl Fn(Language) -> bool,
    ) -> Option<Found<T>> {
        let ways = match reading {
            Reading::Marked => &self.marked,
            Reading::Plain => &self.plain,
        };
        let ways = ways.get(edge).into_iter().flatten().filter(|way| counts(way.language));
        let found = ways.filter_map(|way| {
            let at = match self.edge {
                Edge::Start => way.at_the_start(words, reading),
                Edge::End => way.at_the_end(words, reading),
            }?;
            Some(Found {
                says: way.says,
                language: way.language,
                at,
                size: way.pieces.iter().map(Vec::len).sum(),
                is_marked: matches!(reading, Reading::Marked),
            })
        });
        found.max_by_key(Found::length)
    }
}

impl<T> Found<T> {
    /// More words say more. Of two that say as much the one counts that is over first.
    fn length(&self) -> (usize, Reverse<usize>) {
        (self.size, Reverse(self.at.end))
    }

    /// How surely it is meant, beside what another table has for the same words.
    pub fn weight(&self) -> (bool, usize) {
        (self.is_marked, self.size)
    }
}

impl<T> Way<T> {
    /// The first of the `words` is known to fit.
    fn at_the_start(&self, words: &[Word], reading: Reading) -> Option<Range<usize>> {
        let (first, others) = self.pieces.split_first()?;
        if !self.is_at(&first[1..], words, 1, reading) {
            return None;
        }
        let mut end = first.len();
        if !others.is_empty() {
            let words = up_to_and(words, self.language);
            for piece in others {
                end = self.behind(piece, words, end, reading)? + piece.len();
            }
        }
        Some(0..end)
    }

    /// Where the `piece` stands, at `from` or later.
    fn behind(&self, piece: &[String], words: &[Word], from: usize, reading: Reading) -> Option<usize> {
        // The second half of a German or a Dutch verb is the last word. Before that "an", "zu" and "op" are others.
        let is_half = piece.len() == 1 && matches!(self.language, German | Dutch);
        let from = match is_half {
            true => from.max(words.len().saturating_sub(1)),
            false => from,
        };
        (from..words.len()).find(|&at| self.is_at(piece, words, at, reading))
    }

    fn at_the_end(&self, words: &[Word], reading: Reading) -> Option<Range<usize>> {
        let (last, others) = self.pieces.split_last()?;
        let end = words.len().checked_sub(last.len())?;
        if !self.is_at(last, words, end, reading) {
            return None;
        }
        let (mut start, mut from) = (end, 0);
        for piece in others {
            let at = (from..end).find(|&at| self.is_at(piece, words, at, reading))?;
            start = start.min(at);
            from = at + piece.len();
        }
        (from <= end).then_some(start..words.len())
    }

    fn is_at(&self, piece: &[String], words: &[Word], at: usize, reading: Reading) -> bool {
        let words = words.get(at..at + piece.len());
        words.is_some_and(|words| words.iter().zip(piece).all(|(word, own)| word.read(reading) == own))
    }
}

impl Word {
    fn read(&self, reading: Reading) -> &str {
        match reading {
            Reading::Marked => &self.marked,
            Reading::Plain => &self.plain,
        }
    }
}

/// Its marks tell words apart: "mở" opens in Vietnamese, and "mơ" dreams.
fn needs_marks(language: Language) -> bool {
    ANSWERS.iter().any(|row| row.language == language && row.needs_marks)
}

fn words_of(text: &str, reading: Reading) -> Vec<String> {
    let words = parts(&normalize(text)).into_iter().flatten();
    let read = |word: Word| match reading {
        Reading::Marked => word.marked,
        Reading::Plain => word.plain,
    };
    words.map(read).collect()
}

/// The verbs that may be in a word with more written onto it: "borra" of "bórrala", "احذف" of "فاحذفها".
pub(super) fn cores(word: &str) -> Vec<(Language, String)> {
    let led = word.strip_prefix(LEADS);
    let mut cores: Vec<(Language, String)> = led.map(|word| (Arabic, word.to_owned())).into_iter().collect();
    for around in &AROUND {
        let words = [Some(word), led.filter(|_| around.language == Arabic)];
        for joined in around.joined.split('|').filter(|joined| !joined.is_empty()) {
            for core in words.iter().flatten().filter_map(|word| word.strip_suffix(joined)) {
                cores.push((around.language, core.to_owned()));
                // The infinitive loses its last letter there: "inviarlo".
                if around.language == Italian {
                    cores.push((Italian, format!("{core}e")));
                }
            }
        }
    }
    cores
}

/// What stands in one cell of `around.rs`, in all the languages.
pub(super) fn of_cell(edge: Edge, cell: fn(&Around) -> &'static str) -> Table<()> {
    Table::new(edge, AROUND.iter().map(|around| (around.language, cell(around), ())))
}

/// What is said before the first "and" of this language.
pub(super) fn up_to_and(words: &[Word], language: Language) -> &[Word] {
    static AND: LazyLock<Table<()>> = LazyLock::new(|| of_cell(Edge::Start, |around| around.and));
    let is_and = |at: &usize| AND.find(&words[*at..], |one| one == language).is_some();
    let end = (1..words.len()).find(is_and).unwrap_or(words.len());
    &words[..end]
}
