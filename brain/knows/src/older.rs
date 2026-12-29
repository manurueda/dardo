//! What an older version of Dardo reads of all this. It keeps sentences in a file of its own, `memory.json`, and has never
//! heard of cards. So what is known stands there too, a card on one line, for whoever goes back to one. And what they
//! told it there, or had it forget, holds here once they are back.

use std::collections::BTreeSet;

use dardo_kernel::config::{Book, Card, MOST_OF_CARDS};
use dardo_language::Texts;
use dardo_text::text::len;

use crate::fits::fits;
use crate::page::Page;

/// It keeps 40 at most, and the rest of them is for what they tell it there.
const MOST: usize = 32;
/// It stands among them, and says that the list is this one: whoever has that takes out what they no longer want, and
/// leaves the others. A version before 0.4.80 drops the list, and the next one begins a new one: nobody has forgotten
/// what is not on that.
const OURS: &str = "-";
const TITLE: &str = "What an older version of Dardo reads in memory.json";

/// All of it that stood there when that was written last.
#[derive(Default)]
pub struct Older(Book);

impl Older {
    /// `book`: what may stand there. The cards `asleep` come last, when there is room.
    pub fn of(book: Book, asleep: &BTreeSet<String>) -> Older {
        let (last, mut cards): (Vec<Card>, _) = book.cards.into_iter().partition(|card| asleep.contains(&card.name));
        cards.extend(last);
        let mut room = MOST_OF_CARDS;
        let has_room = |card: &Card| {
            let left = room.checked_sub(len(&card.told()));
            room = left.unwrap_or_default();
            left.is_some()
        };
        let most = MOST.saturating_sub(book.sentences.len());
        Older(Book {
            cards: cards.into_iter().take(most).take_while(has_room).collect(),
            sentences: book.sentences,
        })
    }

    pub fn read(text: &str) -> Older {
        Older(Page::read(text).book)
    }

    pub fn write(self, texts: &Texts) -> String {
        let page = Page {
            title: Some(TITLE.into()),
            book: self.0,
        };
        page.write(texts)
    }

    /// The newest last.
    pub fn lines(&self) -> Vec<String> {
        let Older(book) = self;
        if *book == Book::default() {
            return vec![];
        }
        let cards = book.cards.iter().map(Card::told);
        let all = book.sentences.iter().cloned().chain(cards);
        [OURS.into()].into_iter().chain(all).collect()
    }

    /// Done to what is known: what came of it in the hands of an older version. `there`: the lines that it left.
    /// `is_deleted`: their file is not there any more.
    pub fn back(self, there: &[String], book: &mut Book, is_deleted: bool) {
        let stood = self.lines();
        let mut new: Vec<&String> = there.iter().filter(|one| !stood.contains(one)).collect();
        let Older(before) = self;
        let is_ours = there.iter().any(|one| one == OURS);
        // 0.5.8 without cards takes the sentences out of their file, and then none is left in it. When one before 0.4.80
        // came next, they stand nowhere else.
        let no_sentence = !before.sentences.iter().any(|one| book.sentences.contains(one));
        let no_card = !before.cards.iter().any(|card| at(book, card).is_some());
        // With cards 0.5.8 has the whole list in their file, and then that line stands there.
        let is_dropped = !is_ours && !is_deleted && !book.sentences.iter().any(|one| one == OURS);

        if is_ours {
            let stays = |one: &String| !before.sentences.contains(one) || there.contains(one);
            book.sentences.retain(stays);
            for card in before.cards.iter().filter(|card| !there.contains(&card.told())) {
                // One that they have changed here since then stays.
                let Some(at) = at(book, card).filter(|at| book.cards[*at] == *card) else {
                    continue;
                };
                match new.iter().position(|one| is_about(one, card)) {
                    // There it was one sentence, and they had that put right.
                    Some(one) => book.cards[at].text.clone_from(new.remove(one)),
                    None => drop(book.cards.remove(at)),
                }
            }
        }

        let is_back = |card: &&Card| no_card && there.contains(&card.told());
        book.cards.extend(before.cards.iter().filter(is_back).cloned());
        let is_back = |one: &&String| no_sentence && (is_dropped || there.contains(one));
        let sentences = before.sentences.iter().filter(is_back);
        for one in sentences.chain(new) {
            if !book.sentences.contains(one) {
                book.sentences.push(one.clone());
            }
        }
        // With cards, 0.5.8 puts all of these lines into their file as sentences.
        let stood = before.cards.iter().filter(|card| at(book, card).is_some());
        let on_cards: Vec<String> = stood.chain(&book.cards).map(Card::told).collect();
        book.sentences.retain(|one| one != OURS && !on_cards.contains(one));
    }
}

/// Where the one with this name stands now.
fn at(book: &Book, card: &Card) -> Option<usize> {
    book.cards.iter().position(|one| one.name == card.name)
}

fn is_about(sentence: &str, card: &Card) -> bool {
    let only = Book {
        sentences: vec![],
        cards: vec![card.clone()],
    };
    !fits(&only, sentence).is_empty()
}

#[cfg(test)]
mod tests {
    use dardo_language::ENGLISH;

    use super::*;

    const THEIRS: &str = "- I walk\n- I use Zed\n## Marta\nopens: Slack\nMy partner\n## Nora\nMy sister";
    const LINES: [&str; 5] = [
        "-",
        "I walk",
        "I use Zed",
        "Marta (opens: Slack): My partner",
        "Nora: My sister",
    ];

    fn book(text: &str) -> Book {
        Page::read(text).book
    }

    fn none() -> BTreeSet<String> {
        BTreeSet::new()
    }

    #[test]
    fn a_card_is_a_line_for_an_older_version() {
        assert_eq!(Older::of(book(THEIRS), &none()).lines(), LINES);
        assert_eq!(Older::of(Book::default(), &none()).lines(), [""; 0]);
        // The same once it was written down.
        let written = Older::of(book(THEIRS), &none()).write(ENGLISH);
        assert_eq!(Older::read(&written).lines(), LINES);
    }

    #[test]
    fn they_can_tell_it_more_there() {
        let cards: String = (0..60).map(|n| format!("## Job {n}\nA folder\n")).collect();
        let slept = ["Job 0", "Job 1"].map(String::from).into();
        let lines = Older::of(book(&format!("- I walk\n{cards}")), &slept).lines();
        assert_eq!(lines[..3], ["-", "I walk", "Job 2: A folder"]);
        assert_eq!(lines.len(), 1 + MOST);
        let sentences: String = (0..40).map(|n| format!("- I know {n}\n")).collect();
        let lines = Older::of(book(&(sentences + &cards)), &none()).lines();
        assert_eq!(lines.len(), 1 + 40, "no sentence is left out");
        let long: String = (0..30).map(|n| format!("## Job {n}\n{}\n", "x".repeat(390))).collect();
        assert_eq!(Older::of(book(&long), &none()).lines().len(), 1 + 10);
        // They wake up last.
        let few = Older::of(book("## Job 0\nA folder\n## Job 2\nA site"), &slept);
        assert_eq!(few.lines()[1..], ["Job 2: A site", "Job 0: A folder"]);
    }

    /// What stands in their file, what the older version left, and what is known then.
    #[test]
    fn what_they_did_there_holds_and_nothing_else_goes() {
        const ONLY_CARDS: &str = "## Marta\nopens: Slack\nMy partner\n## Nora\nMy sister";
        let [ours, walk, zed, marta, nora] = LINES;
        let all = LINES.to_vec();
        let with_run = [&all[..], &["I run"]].concat();
        let all_with_run = vec![ours, walk, zed, "I run", marta, nora];
        for (now, there, known) in [
            (THEIRS, all.clone(), all.clone()),
            (THEIRS, with_run.clone(), all_with_run.clone()),
            (THEIRS, vec![ours, walk, marta, nora], vec![ours, walk, marta, nora]),
            (THEIRS, vec![ours, walk, zed, nora], vec![ours, walk, zed, nora]),
            // She is put right there, where all of it was one sentence.
            (
                THEIRS,
                vec![ours, walk, zed, nora, "Marta is my boss"],
                vec![ours, walk, zed, "Marta (opens: Slack): Marta is my boss", nora],
            ),
            // One before 0.4.80 dropped the list, and the next one began another.
            (THEIRS, vec!["I run"], all_with_run.clone()),
            (THEIRS, vec![zed], all.clone()),
            (THEIRS, vec![], all.clone()),
            // 0.5.8 had taken the sentences out.
            (
                ONLY_CARDS,
                vec![ours, walk, marta, nora, "I run"],
                vec![ours, walk, "I run", marta, nora],
            ),
            (ONLY_CARDS, vec!["I run"], all_with_run.clone()),
            // Or, with cards, had put all of the lines in.
            (
                "- -\n- I walk\n- I use Zed\n- Marta (opens: Slack): My partner\n- Nora: My sister\n\
                 ## Marta\nopens: Slack\nMy partner, on leave\n## Nora\nMy sister",
                vec![],
                vec![ours, walk, zed, "Marta (opens: Slack): My partner, on leave", nora],
            ),
            // There they had all but one forgotten.
            ("- -\n- I run", vec![], vec![ours, "I run"]),
            // It was dropped in between, and the file has only what they told that one.
            ("- I run", vec![], vec![ours, "I run", walk, zed]),
            // They took one out of their file themselves, and changed another one.
            (
                "- I use Zed\n## Marta\nMy boss\n## Nora\nMy sister",
                vec![ours, walk, zed, nora, "I run"],
                vec![ours, zed, "I run", "Marta: My boss", nora],
            ),
            // And here they deleted the file, and there all that it knew.
            ("", with_run, all_with_run),
            ("", vec!["I run"], vec![ours, "I run"]),
        ] {
            let there: Vec<String> = there.iter().map(|one| (*one).into()).collect();
            let mut book = book(now);
            Older::of(self::book(THEIRS), &none()).back(&there, &mut book, now.is_empty());
            assert_eq!(Older(book).lines(), known, "{now:?} {there:?}");
        }
    }

    /// The first time, and when somebody has deleted what stood beside their file.
    #[test]
    fn without_a_list_of_before_all_of_it_is_new() {
        let there: Vec<String> = LINES.map(String::from).into();
        let mut known = Book::default();
        Older::default().back(&there, &mut known, false);
        assert_eq!((&known.sentences[..], known.cards.len()), (&there[1..], 0));
        let mut known = book(THEIRS);
        Older::default().back(&there, &mut known, false);
        assert!(known == book(THEIRS));
    }
}
