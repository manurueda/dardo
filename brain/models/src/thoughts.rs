//! Takes the thoughts out of a reply. Some servers leave them in it, between
//! `<think>` and `</think>`, before what the model writes for others. Some give the
//! model the beginning themselves, and only the end stands in its reply.

use std::cell::RefCell;
use std::collections::HashMap;

const BEGIN: &str = "<think>";
const END: &str = "</think>";

thread_local! {
    /// Of each model that has answered since this program started: whether a thought of it ended with no beginning in
    /// the reply. A task makes its model anew, and would have to wait for that each time.
    static ENDS_ALONE: RefCell<HashMap<(String, String), bool>> = RefCell::default();
}

/// Of a reply that comes in pieces. Nothing in it tells a thought without its beginning from what is for others,
/// before it ends. So a reply is held back, until a whole one has shown that this model does no such thing.
#[derive(Debug)]
pub struct Thoughts {
    /// Its address and its name.
    model: (String, String),
    at: At,
    /// What came and is not handed on yet, or the last line of what is.
    held: String,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum At {
    /// Nothing is written yet.
    Start,
    /// In a thought that began here.
    Inside,
    /// All of it may be one.
    Unsure,
    /// It is handed on as it comes, by what the replies before it have shown.
    Trusted,
    /// Behind a thought. From here on everything is for others.
    After,
}

/// A thought ended where all of it had been handed on. The replies that follow are held back.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WasAThought;

impl Thoughts {
    /// Of a reply of the `model` at this `address`.
    pub fn of(address: &str, model: &str) -> Thoughts {
        Thoughts {
            model: (address.into(), model.into()),
            at: At::Start,
            held: String::new(),
        }
    }

    /// What of the reply so far is for others and was not handed on yet.
    pub fn without(&mut self, piece: &str) -> Result<String, WasAThought> {
        if self.at == At::After {
            return Ok(piece.into());
        }
        self.held += piece;
        if self.at == At::Start {
            let text = self.held.trim_start();
            if text.starts_with(BEGIN) {
                self.at = At::Inside;
            } else if BEGIN.starts_with(text) {
                return Ok(String::new());
            } else if ENDS_ALONE.with_borrow(|known| known.get(&self.model) == Some(&false)) {
                self.at = At::Trusted;
                return self.hands_on(self.held.clone());
            } else {
                self.at = At::Unsure;
            }
        }
        if self.at == At::Trusted {
            return self.hands_on(piece.into());
        }
        // The end may come in several pieces.
        let new = self.held.len().saturating_sub(piece.len() + END.len());
        let new = self.held.floor_char_boundary(new);
        let Some(end) = self.held[new..].find(END) else {
            return Ok(String::new());
        };
        if self.at == At::Unsure {
            self.ends_alone();
        }
        self.at = At::After;
        Ok(self.held.split_off(new + end + END.len()))
    }

    fn hands_on(&mut self, text: String) -> Result<String, WasAThought> {
        // Somebody may want those letters written, and then they stand in quotes.
        let is_open = |before: &str| before.matches('"').count() % 2 == 1;
        let ends = |line: &str| line.split_once(END).is_some_and(|(before, _)| !is_open(before));
        if self.held.lines().any(ends) {
            self.ends_alone();
            return Err(WasAThought);
        }
        let last = self.held.rfind('\n').map_or(0, |at| at + 1);
        self.held.drain(..last);
        Ok(text)
    }

    fn ends_alone(&self) {
        ENDS_ALONE.with_borrow_mut(|known| known.insert(self.model.clone(), true));
    }

    /// What was held back when the reply ended. One that `is_cut` may have come no further than its thought.
    pub fn rest(&mut self, is_cut: bool) -> String {
        match self.at {
            At::Start => {}
            At::Unsure if !is_cut => answered(&self.model.0, &self.model.1),
            _ => return String::new(),
        }
        std::mem::take(&mut self.held)
    }

    /// Whether its thought ended with no beginning.
    pub fn ended_alone(&self) -> bool {
        self.at == At::After && !self.held.trim_start().starts_with(BEGIN)
    }
}

/// This model has answered with a whole reply, and no thought ended alone in it.
pub fn answered(address: &str, model: &str) {
    ENDS_ALONE.with_borrow_mut(|known| {
        known.entry((address.into(), model.into())).or_insert(false);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What each piece gives, and then the end.
    fn read_of(model: &str, pieces: &[&str], is_cut: bool) -> Vec<String> {
        let mut thoughts = Thoughts::of("http://localhost/v1", model);
        let mut given: Vec<_> = pieces.iter().map(|piece| thoughts.without(piece).unwrap()).collect();
        given.push(thoughts.rest(is_cut));
        given
    }

    /// All that the first reply of a model gives.
    fn read(pieces: &[&str]) -> String {
        read_of("anew", pieces, false).concat()
    }

    /// Each piece is given at once, and nothing is left for the end.
    fn as_it_came<'a>(pieces: &[&'a str]) -> Vec<&'a str> {
        [pieces, &[""]].concat()
    }

    fn letters(text: &str) -> Vec<&str> {
        text.split_inclusive(|_: char| true).collect()
    }

    #[test]
    fn a_thought_before_the_reply_is_left_out_however_it_is_cut() {
        for begins in ["\n<think>\n", ""] {
            let reply = format!("{begins}click 1 2 </ or </thin? No.\n</think>\n\nwait 1\n");
            assert_eq!(read(&[&reply]), "\n\nwait 1\n");
            assert_eq!(read(&letters(&reply)), "\n\nwait 1\n");
        }
        assert_eq!(read(&["<think>", "</think>", "ok"]), "ok");
        assert_eq!(read(&["é</thi", "nk>ok"]), "ok");
        // It thought until there was no room left.
        assert_eq!(read(&["<think>I would click 1 2"]), "");
    }

    /// Whole lines of a thought would run before anybody knew.
    #[test]
    fn nothing_of_a_first_reply_is_handed_on_before_its_end() {
        let ends = ["click 1 2\n", "click 3 4\n", "</think>wait 1\n", "wait 2\n"];
        assert_eq!(read_of("a", &ends, false), ["", "", "wait 1\n", "wait 2\n", ""]);
        // Each of its replies is held back from then on, also after one without a thought.
        for _ in 0..2 {
            assert_eq!(read_of("a", &ends[..2], false), ["", "", "click 1 2\nclick 3 4\n"]);
        }
        // Where it was cut nobody knows whether it had come to its end.
        for _ in 0..2 {
            assert_eq!(read_of("b", &ends[..2], true).concat(), "");
        }
    }

    #[test]
    fn a_reply_is_handed_on_as_it_comes_after_one_that_had_no_thought() {
        let pieces = [
            "cli",
            "ck 1 2\n",
            "say \"<think>\"\n",
            "type \"</thi",
            "nk>\"\n",
            "wait 1",
        ];
        assert_eq!(read_of("a", &["wait 1\n", "wait 2"], false), ["", "", "wait 1\nwait 2"]);
        for _ in 0..2 {
            assert_eq!(read_of("a", &pieces, false), as_it_came(&pieces));
        }
        assert_eq!(read_of("a", &["cli", "ck"], true), as_it_came(&["cli", "ck"]));
        assert_eq!(read_of("b", &pieces[..1], false), ["", "cli"], "another model");
        // What looks like the beginning of a thought and is none.
        assert_eq!(read(&["  <", "th", "ing>"]), "  <thing>");
        assert_eq!(read(&[" <thi"]), " <thi");
        assert_eq!(read(&["", " ", ""]), " ");
    }

    /// Their server was started in another way meanwhile.
    #[test]
    fn a_thought_that_ends_where_nobody_expected_one_is_said() {
        for cut in [vec!["click 1 2\nNo \"Send\".</think>"], letters("click 1 2\n</think>")] {
            answered("", "a");
            let mut thoughts = Thoughts::of("", "a");
            let came: Result<String, _> = cut.iter().map(|piece| thoughts.without(piece)).collect();
            assert_eq!(came, Err(WasAThought));
            assert_eq!(Thoughts::of("", "a").without("click 1 2\n").as_deref(), Ok(""));
            ENDS_ALONE.take();
        }
    }
}
