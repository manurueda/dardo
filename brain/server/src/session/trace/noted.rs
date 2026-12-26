//! What is told of an order while somebody works for it, until the record gets it
//! in numbers.

use std::rc::Weak;

use dardo_data::early::{Asked, Early, Finish, Held, Line, Sentence, Stopped, Text, Turned, Undone};
use dardo_kernel::noted::{Noted, Notes, Who};
use tokio::time::Instant;

use super::Worker;

/// Something that was told, and when.
pub type Note = (Instant, Noted);

/// For whoever has a part in an order. It holds nothing open: once nobody works
/// for that order any more, what is told is lost.
pub struct OfOrder(pub(super) Weak<Worker>);

impl Notes for OfOrder {
    fn note(&self, what: Noted) {
        if let Some(worker) = self.0.upgrade() {
            worker.notes.borrow_mut().push((Instant::now(), what));
        }
    }
}

/// The last one of all that they said. `None`: nobody told of a sentence.
pub fn last_sound(notes: &[Note]) -> Option<Instant> {
    let ended = |(_, what): &Note| match what {
        Noted::Sentence { ended, .. } => Some(*ended),
        _ => None,
    };
    notes.iter().filter_map(ended).max()
}

/// As the record has it. `after`: how many milliseconds after their last sound
/// something was.
pub fn in_numbers(notes: &[Note], after: impl Fn(Instant) -> i64) -> Early {
    let mut early = Early::default();
    for &(then, what) in notes {
        let at = after(then);
        match what {
            Noted::Sentence {
                number: _,
                letters,
                began,
                ended,
                goes_on,
                replaces,
            } => {
                let said = &mut early.said;
                said.truncate(said.len().saturating_sub(replaces as usize));
                // Without a letter it only says that what it replaces was never said.
                if letters > 0 {
                    said.push(Sentence {
                        from: after(began),
                        to: after(ended),
                        known: at,
                        letters,
                        goes_on,
                    });
                }
            }
            // It is there as it was told.
            Noted::Stands(_) => {}
            Noted::Finished => early.finished.push(Finish { at, not: false }),
            Noted::GoesOn => {
                if let Some(last) = early.finished.last_mut() {
                    last.not = true;
                }
            }
            Noted::Asked { who, sentences } => {
                // Nobody told how the one before ended, and by now it has.
                if let Some(before) = open(&mut early.asked, who) {
                    before.end = Some(at);
                }
                early.asked.push(Asked {
                    who: who.to_string(),
                    new: sentences,
                    at,
                    line: None,
                    end: None,
                    how: None,
                    tokens: None,
                });
            }
            Noted::FirstLine(who) => {
                if let Some(asked) = open(&mut early.asked, who) {
                    asked.line.get_or_insert(at);
                }
            }
            Noted::Answered { who, how, tokens } => {
                if let Some(asked) = open(&mut early.asked, who) {
                    (asked.end, asked.how, asked.tokens) = (Some(at), Some(how), tokens);
                }
            }
            Noted::Entry { id, state, from } => early.entries.push(Turned {
                id,
                is: state.into(),
                from,
                at,
            }),
            Noted::Held { id, why } => early.held.push(Held {
                id,
                why: why.into(),
                at,
            }),
            Noted::Line {
                id,
                who,
                verb,
                began,
                ok,
            } => early.lines.push(Line {
                who: who.to_string(),
                id,
                verb: verb.into(),
                from: after(began),
                to: at,
                ok,
            }),
            Noted::Stopped { id, why } => early.stopped.push(Stopped {
                id,
                why: why.into(),
                at,
            }),
            Noted::Whole(id) => text(&mut early.texts, id).whole = Some(at),
            Noted::Sent(id) => text(&mut early.texts, id).sent = Some(at),
            Noted::Undone { id, back, stuck } => early.undone.push(Undone { id, back, stuck, at }),
        }
    }
    early.cut()
}

/// The question of theirs that has no end yet. Each of them asks one at a time.
fn open(asked: &mut [Asked], who: Who) -> Option<&mut Asked> {
    let who = who.to_string();
    let mut asked = asked.iter_mut();
    asked.rfind(|asked| asked.who == who && asked.end.is_none())
}

/// The row of that text.
fn text(texts: &mut Vec<Text>, id: u32) -> &mut Text {
    let nth = texts.iter().position(|text| text.id == id).unwrap_or(texts.len());
    if nth == texts.len() {
        texts.push(Text {
            id,
            whole: None,
            sent: None,
        });
    }
    &mut texts[nth]
}

#[cfg(test)]
mod tests;
