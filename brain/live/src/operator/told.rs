//! What the model has heard of an order, and the words in which it hears what to do next.
//!
//! It gets one part after another while the user still talks, so each note says again whether they do. All of these words
//! were tried with a real model on invented orders. Whoever changes one tries them again.

use std::collections::BTreeSet;

use dardo_kernel::Sentence;
use dardo_list::{Given, Id};
use dardo_text::sentences::{ENDS, needs_no_space};

use crate::in_hand::numbered;

/// Of the commands behind one that has to wait, and of that one.
pub const WAITS: &str = "not run: it waits until they have finished";
/// Of what was dropped, because they changed it or do not want it.
pub const ANOTHER_WAY: &str = "not run: they want it another way";
pub const NOT_WANTED: &str = "not run: they no longer want it";
/// Nobody could cut the rest of the order into parts any more.
pub const ALL_OF_IT: &str = "They have finished. All that they said is yours now: do what of it is not done yet.";

const TALK: &str = "They are still talking";
const FINISHED: &str = "They have finished";
/// What stands between two pieces of what somebody says, beside the [`ENDS`] of a sentence.
const BETWEEN: [char; 9] = [',', ';', ':', '，', '、', '；', '：', '،', '؛'];

#[derive(Debug, Clone, Default)]
pub struct Told {
    /// The order that they are in. `None`: nobody has said which.
    order: Option<u32>,
    /// The sentences that it has heard. None comes twice.
    heard: BTreeSet<u64>,
    parts: Vec<Part>,
}

/// Something that it knows of, or that was done without it.
#[derive(Debug, Clone)]
struct Part {
    id: Id,
    /// As it was then.
    words: String,
    /// The order in which it was told to do it. `None`: it was not.
    asked_in: Option<u32>,
    /// The words of it that are done.
    done: Option<String>,
}

impl Told {
    /// What comes now is of that `order`. One of an order before can come back in this one,
    /// for they want it in another way. `is_known`: that part can still come back.
    pub fn turns_to(&mut self, order: u32, is_known: impl Fn(Id) -> bool) {
        self.order = self.order.max(Some(order));
        self.parts.retain(|part| is_known(part.id));
    }

    /// What is new to it of all that they `said`. From now on it knows that.
    pub fn hears(&mut self, said: &[Sentence]) -> String {
        let is_new = |sentence: &&Sentence| self.heard.insert(sentence.number);
        said.iter()
            .filter(is_new)
            .fold(String::new(), |before, sentence| sentence.after(&before))
    }

    /// The same of one thing that it is to do as they said it: only of the sentences that
    /// this comes from. `None`: it knows nothing of them, so they are a question of their own.
    /// Else some of it may be done, or it was at this one before.
    pub fn hears_whole(&mut self, given: &Given) -> Option<String> {
        let is_known = |number: &u64| self.heard.contains(number);
        let of_it = given
            .said
            .iter()
            .filter(|sentence| given.from.contains(&sentence.number));
        let of_it: Vec<Sentence> = of_it.cloned().collect();
        // One of these can stand for another that it has heard wrong.
        let mut numbers = given
            .from
            .iter()
            .chain(of_it.iter().flat_map(|sentence| &sentence.replaces));
        let is_new = self.words_of(given.id).is_none() && !numbers.any(is_known);
        let new = self.hears(&of_it);
        (!is_new).then_some(new)
    }

    /// What that part was when it was done last.
    pub fn words_of(&self, id: Id) -> Option<&str> {
        self.parts.iter().find(|part| part.id == id).map(|part| &*part.words)
    }

    /// That one is done now, and it was told no part for it: it needs no model, or all their words are the question.
    pub fn did(&mut self, id: Id, words: &str) {
        self.knows_of(id, words, None);
    }

    /// What it hears of these parts, which are all that it is to do now. From now on it knows them.
    pub fn note(&mut self, parts: &[(Id, String)], have_finished: bool) -> String {
        let is_first = self.is_first();
        let asked = |id: Id| self.parts.iter().find(|part| part.id == id && part.asked_in.is_some());
        let note = match parts {
            [(id, now)] => one(now, asked(*id).map(|part| &*part.words), is_first, have_finished),
            _ => several(parts, have_finished),
        };
        for (id, words) in parts {
            self.knows_of(*id, words, self.order);
        }
        note
    }

    /// None of that is done any more. What they want of it now is a part like any other.
    pub fn forgets(&mut self, id: Id) {
        self.parts.retain(|part| part.id != id);
    }

    /// All of that is done, as it knows it.
    pub fn is_done(&mut self, id: Id) {
        if let Some(part) = self.parts.iter_mut().find(|part| part.id == id) {
            part.done = Some(part.words.clone());
        }
    }

    /// The same of one that it does as they said it. What is done of that it is not told to do once more.
    pub fn note_whole(&mut self, id: Id, now: &str, have_finished: bool) -> String {
        let part = self.parts.iter().find(|part| part.id == id);
        let done = part.and_then(|part| part.done.as_deref());
        let before = part.map(|part| &*part.words).filter(|before| *before != now).or(done);
        let note = match self.is_first() && !have_finished {
            true => {
                let more = done.and_then(|done| rest_of(now, done)).filter(|more| !more.is_empty());
                one(more.unwrap_or(now), None, true, false)
            }
            false => one(now, before, false, have_finished),
        };
        self.knows_of(id, now, self.order);
        note
    }

    /// It was told no part in this order yet.
    fn is_first(&self) -> bool {
        let is_told = |part: &Part| part.asked_in.is_some() && part.asked_in == self.order;
        !self.parts.iter().any(is_told)
    }

    fn knows_of(&mut self, id: Id, words: &str, asked_in: Option<u32>) {
        let at = self.parts.iter().position(|part| part.id == id);
        let before = at.map(|at| self.parts.remove(at));
        self.parts.push(Part {
            id,
            words: words.to_owned(),
            asked_in: asked_in.or(before.as_ref().and_then(|before| before.asked_in)),
            done: before.and_then(|before| before.done),
        });
    }
}

/// Of one part as it is `now`. `before`: the words in which the model was told to do it. `is_first`: it was told to do
/// none in this order.
fn one(now: &str, before: Option<&str>, is_first: bool, have_finished: bool) -> String {
    let they = if have_finished { FINISHED } else { TALK };
    match before.map(|before| (before, rest_of(now, before))) {
        Some((before, None)) => format!("{they}. Instead of \"{before}\" they want: \"{now}\""),
        Some((before, Some(more))) if !more.is_empty() => format!("{they}, and add to \"{before}\": \"{more}\""),
        None if is_first && !have_finished => format!(
            "{TALK}, and what they want comes to you part by part. Do only this part now, to its end: \"{now}\". What \
             sends, pays, deletes or closes something waits until they have finished: stop right before it. Until then \
             no words to them and no plan, only commands, and DONE alone, or DONE and the answer if they ask for one."
        ),
        _ => format!("{they}. Your next part: \"{now}\""),
    }
}

fn several(parts: &[(Id, String)], have_finished: bool) -> String {
    let (all, first) = (numbered(parts), parts.first().map_or(0, |(id, _)| *id));
    let tick = format!("After the last command of a part cross it off by its number: tick {first}.");
    match have_finished {
        true => format!(
            "{FINISHED}. Do what is left, in this order, all in one reply: {all}. {tick} Write no plan: they see one."
        ),
        false => format!("{TALK}. Your next parts, in this order, all in one reply: {all}. {tick}"),
    }
}

/// What the model hears of a part that nobody had begun with, and that they took back without a word.
pub fn is_not_wanted(part: &str) -> String {
    format!("\"{part}\" is not wanted any more.")
}

/// The same of one that was put back, or of which not `all` could be.
pub fn is_back(part: &str, all: bool) -> String {
    let what = match all {
        true => "it back as it was.",
        false => "back what it could. Look at the screen.",
    };
    format!("\"{part}\" is not wanted any more, and Dardo has put {what}")
}

/// What stands behind `before` in `now`. `None`: `now` does not begin with it, or goes on in the middle of a word. A
/// sentence that had only seemed to be over loses its full stop.
fn rest_of<'a>(now: &'a str, before: &str) -> Option<&'a str> {
    if before.is_empty() {
        return Some(now);
    }
    let before = before.trim_end_matches(ENDS);
    let rest = now.strip_prefix(before)?;
    let is_of_a_word = |c: char| c.is_alphanumeric() && !needs_no_space(c);
    let is_cut = before.ends_with(is_of_a_word) && rest.starts_with(is_of_a_word);
    let is_between = |c: char| c.is_whitespace() || ENDS.contains(&c) || BETWEEN.contains(&c);
    (!is_cut).then(|| rest.trim_start_matches(is_between))
}

#[cfg(test)]
mod tests {
    use dardo_list::What;
    use tokio::time::Instant;

    use super::*;

    fn part(id: Id, words: &str) -> (Id, String) {
        (id, words.into())
    }

    /// Letter by letter as the words were tried.
    #[test]
    fn each_note_is_for_what_the_model_knows_and_whether_they_still_talk() {
        const FIRST: &str = "They are still talking, and what they want comes to you part by part. Do only this part \
                             now, to its end: \"open the mail\". What sends, pays, deletes or closes something waits \
                             until they have finished: stop right before it. Until then no words to them and no plan, \
                             only commands, and DONE alone, or DONE and the answer if they ask for one.";
        let mail = || vec![part(1, "open the mail")];
        for (knows, parts, talking, finished) in [
            (
                vec![],
                mail(),
                FIRST,
                "They have finished. Your next part: \"open the mail\"",
            ),
            (
                vec![part(1, "open the notes")],
                vec![part(2, "find the bill")],
                "They are still talking. Your next part: \"find the bill\"",
                "They have finished. Your next part: \"find the bill\"",
            ),
            // It was dropped, and nothing of it has changed.
            (
                mail(),
                mail(),
                "They are still talking. Your next part: \"open the mail\"",
                "They have finished. Your next part: \"open the mail\"",
            ),
            (
                mail(),
                vec![part(1, "open the mail, and find the bill")],
                "They are still talking, and add to \"open the mail\": \"and find the bill\"",
                "They have finished, and add to \"open the mail\": \"and find the bill\"",
            ),
            (
                mail(),
                vec![part(1, "open the mailbox")],
                "They are still talking. Instead of \"open the mail\" they want: \"open the mailbox\"",
                "They have finished. Instead of \"open the mail\" they want: \"open the mailbox\"",
            ),
            (
                mail(),
                vec![part(1, "open the notes")],
                "They are still talking. Instead of \"open the mail\" they want: \"open the notes\"",
                "They have finished. Instead of \"open the mail\" they want: \"open the notes\"",
            ),
            // Among several a part stands only as it is now.
            (
                mail(),
                vec![part(1, "open the notes"), part(4, "find the bill")],
                "They are still talking. Your next parts, in this order, all in one reply: 1. \"open the notes\" 4. \
                 \"find the bill\". After the last command of a part cross it off by its number: tick 1.",
                "They have finished. Do what is left, in this order, all in one reply: 1. \"open the notes\" 4. \"find \
                 the bill\". After the last command of a part cross it off by its number: tick 1. Write no plan: they \
                 see one.",
            ),
        ] {
            for (have_finished, note) in [(false, talking), (true, finished)] {
                let mut told = Told::default();
                told.turns_to(1, |_| true);
                if !knows.is_empty() {
                    told.note(&knows, false);
                }
                assert_eq!(told.note(&parts, have_finished), note);
                for (id, words) in &parts {
                    assert_eq!(told.words_of(*id), Some(&**words), "it knows it now");
                }
            }
        }
        assert_eq!(
            [true, false].map(|all| is_back("open the mail", all)),
            [
                "\"open the mail\" is not wanted any more, and Dardo has put it back as it was.",
                "\"open the mail\" is not wanted any more, and Dardo has put back what it could. Look at the screen."
            ]
        );
    }

    /// They said these, one after the other.
    fn said(all: &[&str]) -> Vec<Sentence> {
        let sentence = |(at, words): (usize, &&str)| Sentence {
            number: at as u64 + 1,
            words: (*words).into(),
            goes_on: None,
            replaces: vec![],
            began: Instant::now(),
            ended: Instant::now(),
            may_change: false,
        };
        all.iter().enumerate().map(sentence).collect()
    }

    fn whole(id: Id, words: &str, said: &[Sentence], from: &[u64]) -> Given {
        Given {
            id,
            what: What::Whole(words.into()),
            said: said.to_vec(),
            from: from.to_vec(),
            is_named: true,
            found: vec![],
            not_wanted: vec![],
            undoes: vec![],
        }
    }

    #[test]
    fn it_hears_each_sentence_once() {
        let mut said = said(&["Open the male.", "Find the bill", "of May."]);
        let mut told = Told::default();
        assert_eq!(told.hears(&said[..1]), "Open the male.");
        said[2].goes_on = Some(" ".into());
        assert_eq!(told.hears(&said), "Find the bill of May.");
        assert_eq!(told.hears(&said), "", "it knows that now");
        // It was heard wrong, and the same words once more are another sentence.
        (said[0].number, said[0].replaces, said[0].words) = (4, vec![1], "Open the mail.".into());
        said.push(Sentence {
            number: 5,
            replaces: vec![],
            ..said[0].clone()
        });
        assert_eq!(told.hears(&said), "Open the mail. Open the mail.");
    }

    /// Without it whatever is done would be done again, and with it all the others would.
    #[test]
    fn what_goes_to_it_as_a_whole_is_all_of_it_or_a_question_of_its_own() {
        let said = said(&["Open the mail.", "Write to Ana.", "Close it."]);
        for (knows, from, new) in [
            (0, &[1, 2, 3][..], None),
            (1, &[1, 2, 3], Some("Write to Ana. Close it.")),
            (3, &[1, 2, 3], Some("")),
            // Only the sentences of a text are.
            (1, &[2], None),
            (2, &[2, 3], Some("Close it.")),
        ] {
            let mut told = Told::default();
            told.hears(&said[..knows]);
            let given = whole(7, "Those words.", &said, from);
            assert_eq!(told.hears_whole(&given).as_deref(), new, "{knows}: {from:?}");
            // It was broken off, and comes again as it was.
            assert_eq!(told.hears_whole(&given).as_deref(), Some(""));
            // The rest of them is another part.
            let rest: Vec<u64> = (1..=3)
                .filter(|number| *number > knows as u64 && !from.contains(number))
                .collect();
            let others = whole(8, "The rest.", &said, &rest);
            assert_eq!(told.hears_whole(&others), None);
        }
    }

    /// It is not told to do once more what it has done, and what it had only begun with
    /// it hears whole.
    #[test]
    fn of_a_whole_that_grows_it_is_told_what_is_not_done() {
        const MAIL: &str = "Open the mail.";
        let both = format!("{MAIL} And the notes.");
        let told = |is_done: bool| {
            let mut told = Told::default();
            told.turns_to(1, |_| true);
            told.did(1, MAIL);
            if is_done {
                told.is_done(1);
            }
            told
        };
        for (is_done, part) in [(true, "And the notes."), (false, &*both)] {
            let note = told(is_done).note_whole(1, &both, false);
            assert!(note.contains(&format!("to its end: \"{part}\".")), "{note}");
        }
        let add = "and add to \"Open the mail.\": \"And the notes.\"";
        let mut first = told(false);
        assert_eq!(first.note_whole(1, &both, true), format!("{FINISHED}, {add}"));
        // It was broken off.
        assert_eq!(
            first.note_whole(1, &both, false),
            format!("{TALK}. Your next part: \"{both}\"")
        );
        let mut first = told(true);
        first.note_whole(1, &both, true);
        assert_eq!(first.note_whole(1, &both, false), format!("{TALK}, {add}"));
        // Some of it was heard wrong.
        let other = first.note_whole(1, "Open the map.", true);
        assert_eq!(
            other,
            format!("{FINISHED}. Instead of \"{both}\" they want: \"Open the map.\"")
        );
    }

    #[test]
    fn another_order_is_new_to_it() {
        let said = said(&["Open the mail.", "Open the mail."]);
        let mut told = Told::default();
        told.turns_to(1, |_| true);
        told.did(1, "open the notes");
        let first = told.note(&[part(2, "open the mail")], false);
        assert!(
            first.contains("part by part"),
            "nobody had told it to do the one before: {first}"
        );
        assert_eq!(
            (told.hears(&said[..1]), told.hears(&said[..1])),
            ("Open the mail.".into(), "".into())
        );
        // That one can still go back.
        told.turns_to(2, |_| true);
        assert_eq!(told.words_of(2), Some("open the mail"));
        assert_eq!(told.hears(&said[1..]), "Open the mail.", "they say it once more");
        assert!(told.note(&[part(3, "open the mail")], false).contains("part by part"));
        // And come again in this order, in another way.
        told.turns_to(1, |_| true);
        assert_eq!(told.hears(&said[1..]), "");
        told.turns_to(2, |id| id > 2);
        assert_eq!((told.hears(&said[1..]), told.words_of(2)), ("".into(), None));
    }
}
