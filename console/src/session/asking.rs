//! A line that waits for the user: what they read in the terminal, what they
//! answer there, and what it means when they say nothing.
//!
//! In Drive mode the terminal comes to the front for that, and what was there
//! [comes back](super::coming_back) before the line runs: a click and keys go to
//! what is in front. The brain sees nothing of it: it gets no picture as long as
//! the question stands, and a new one before it hears the answer.

use std::time::{Duration, Instant};

use dardo_gate::{Effect, Matter, Question, Reply, to_pay};
use dardo_protocol::brain::{ConfirmReply, InputTextAppend};
use dardo_protocol::{ConfirmRequest, Mode, ev};
use dardo_text::answers::ToSay;
use dardo_text::text::{lower, without_stop};
use dardo_text::tongue::Tongue;

use super::Client;
use super::coming_back::About;
use crate::safety::{EVENT_TAG, UserEvent, UserEventKind};

/// How long there is to stop what is only announced. Longer than on the Mac:
/// they look at another window than the terminal.
pub(super) const ANNOUNCED: Duration = Duration::from_secs(5);

/// The same on Wayland. There they have to go to the terminal themselves, and no
/// program sees that they have begun to type.
pub(super) const ANNOUNCED_UNSEEN: Duration = Duration::from_secs(10);

/// How long what has no end waits: until they answer. It takes a while to find a card, and
/// silence pays nothing. What only they can do is over when the brain says so.
const NO_END: Duration = Duration::from_secs(24 * 60 * 60);

/// How long they have to go back to it, where no program can bring it.
pub(super) const GO_BACK: Duration = Duration::from_secs(3);

pub(super) struct Asked {
    question: Question,
    summary: String,
    /// What `summary` is told in, and so what stands beside it.
    tongue: Tongue,
    /// What was in front, if that was not the terminal.
    behind: Option<u64>,
    about: Option<About>,
    turn: Turn,
    /// How long they have for an answer, and how much of it was left when somebody last
    /// looked at the clock.
    lasts: Duration,
    left: Duration,
    looked: Instant,
    /// They type one.
    types: bool,
}

impl Asked {
    /// The clock does. `talks`: they say something, and it may be the answer, or another
    /// one than before.
    fn stands_still(&self, talks: bool) -> bool {
        self.types || talks
    }

    /// How much is left of their time.
    fn left(&self, now: Instant, talks: bool) -> Duration {
        match self.stands_still(talks) {
            true => self.left,
            false => self.left.saturating_sub(now.saturating_duration_since(self.looked)),
        }
    }
}

/// What they have to do until then.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Turn {
    Answer,
    /// They said yes, and go back to the window themselves.
    GoBack,
}

/// What waits for the user, as the terminal shows it.
#[derive(Debug, Clone, PartialEq)]
pub struct Standing {
    /// Another question has another one.
    pub name: String,
    pub line: String,
}

impl Client {
    pub(super) fn asks(&mut self, request: &ConfirmRequest) {
        // It was on its way when they stopped everything.
        if self.is_stopping() {
            return;
        }
        let (by_itself, pays) = (request.by_itself == Some(true), request.pays == Some(true));
        let matter = match request.theirs {
            _ if pays => Matter::Money,
            Some(true) => Matter::Theirs,
            _ => Matter::Line,
        };
        if !self.terms.answers {
            self.reply(request.confirm_id.clone(), false);
            let why = match matter {
                Matter::Theirs => "nobody is here to do it",
                _ => "not done without your yes, and nobody is here to give it",
            };
            return self.words.push(format!("{why}: {}", request.summary));
        }
        // What it works in lies behind the terminal already, or is on its way back.
        let before = self.asked.take().map(|asked| (asked.question.name, asked.behind));
        let is_again = before.as_ref().is_some_and(|(name, _)| *name == request.confirm_id);
        let covered = before.and_then(|(_, behind)| behind);
        let covered = covered.or_else(|| self.back.take()?.window);
        let lasts = match by_itself {
            true if self.backends.desk.windows().is_none() => ANNOUNCED_UNSEEN,
            true => ANNOUNCED,
            false if matter != Matter::Line => NO_END,
            false => Duration::try_from_secs_f64(request.countdown_s).unwrap_or_default(),
        };
        self.asked = Some(Asked {
            question: Question {
                name: request.confirm_id.clone(),
                by_itself,
                matter,
                does: request.does.as_deref().map(Effect::named).unwrap_or_default(),
                tongue: self.tongue,
            },
            summary: request.summary.clone(),
            tongue: self.tongue.beside(request.language.as_deref()),
            behind: match matter {
                // They do it in the window that it works in.
                Matter::Theirs => covered.or_else(|| self.over_the_terminal()),
                // They know that it is there: they have said something to it.
                _ if is_again => covered,
                _ => self.comes_forward(covered),
            },
            about: request.cmd_id.clone().map(|cmd_id| About {
                cmd_id,
                on: self.told.take(),
            }),
            turn: Turn::Answer,
            lasts,
            left: lasts,
            looked: self.link.now(),
            types: false,
        });
    }

    /// The window in front that is another one.
    fn over_the_terminal(&mut self) -> Option<u64> {
        // In the background nothing depends on what is in front.
        if self.terms.mode != Mode::Drive {
            return None;
        }
        self.in_front().filter(|front| self.terminal != Some(*front))
    }

    /// The terminal does, for them to read and to type in. Returns what lies
    /// behind it then. `covered`: what did already.
    fn comes_forward(&mut self, covered: Option<u64>) -> Option<u64> {
        let behind = covered.or_else(|| self.over_the_terminal())?;
        self.backends.desk.bring(self.terminal?);
        Some(behind)
    }

    /// The terminal is over what the agent works in, or they go there themselves. In
    /// a picture of that the place of a click looks different, and the brain would
    /// not click there after their yes. What they do themselves it has to see.
    pub(super) fn covers_the_screen(&mut self) -> bool {
        let is_theirs = |asked: &Asked| asked.question.matter == Matter::Theirs;
        match self.asked.as_ref().map(is_theirs) {
            _ if self.terms.mode != Mode::Drive => false,
            Some(true) => self.is_in_the_terminal(),
            asked => asked.is_some() || self.back.is_some(),
        }
    }

    /// The terminal has the keys, if somebody tells.
    pub(super) fn is_in_the_terminal(&mut self) -> bool {
        self.terminal.is_some() && self.in_front() == self.terminal
    }

    /// If somebody tells.
    pub(super) fn in_front(&mut self) -> Option<u64> {
        self.backends.desk.windows()?.front
    }

    /// Whoever begins to type an answer has all the time that they need for it.
    pub(super) fn heed_the_key(&mut self, event: UserEvent) {
        let is_theirs = event.tag != EVENT_TAG && matches!(event.kind, UserEventKind::KeyDown { .. });
        let waits = |asked: &Asked| asked.turn == Turn::Answer && !asked.types;
        if !is_theirs || !self.asked.as_ref().is_some_and(waits) {
            return;
        }
        let (terminal, front) = (self.terminal, self.in_front());
        // It is for another window, as far as anybody can tell.
        if front.is_some() && terminal.is_some() && front != terminal {
            return;
        }
        self.looks_at_the_clock();
        if let Some(asked) = &mut self.asked {
            asked.types = true;
        }
    }

    /// Whether their time for an answer is over.
    fn looks_at_the_clock(&mut self) -> bool {
        let (now, talks) = (self.link.now(), self.may_answer());
        let Some(asked) = &mut self.asked else {
            return false;
        };
        (asked.left, asked.looked) = (asked.left(now, talks), now);
        asked.left.is_zero() && !asked.stands_still(talks)
    }

    /// What waits for them now, with the seconds that are left.
    pub fn standing(&self) -> Option<Standing> {
        let asked = self.asked.as_ref()?;
        let Asked {
            question,
            summary,
            tongue,
            turn,
            ..
        } = asked;
        let left = asked.left(self.link.now(), self.may_answer());
        let left = left.as_secs_f64().ceil().to_string();
        let ([yes, no], says) = (Client::what_to_type(question, *tongue), &tongue.texts().terminal);
        let line = match turn {
            // Esc twice does it too, but not on every system.
            Turn::Answer if question.by_itself => says.goes_by_itself(&no, &left, summary),
            // The question says itself which words pay.
            Turn::Answer if question.matter == Matter::Money => says.pay_or_no(&no, summary),
            Turn::Answer if question.matter == Matter::Theirs => says.theirs(&no, without_stop(summary), &yes),
            Turn::Answer => says.yes_or_no(&no, summary, &yes),
            Turn::GoBack => says.go_back(&left),
        };
        Some(Standing {
            name: question.name.clone(),
            line,
        })
    }

    /// A yes and a no to that, in words of theirs.
    fn what_to_type(question: &Question, tongue: Tongue) -> [String; 2] {
        let &ToSay {
            yes, no, done, leave, ..
        } = tongue.to_say();
        let words = match question.matter {
            Matter::Theirs => [done, leave],
            _ => [yes, no],
        };
        words.map(lower)
    }

    /// What they typed while a question stands.
    pub fn answer(&mut self, words: &str) -> Result<(), String> {
        // The keys that they typed it with are for the question.
        self.heed_the_user()?;
        self.sent = self.link.now();
        let waits = self.asked.as_ref().filter(|asked| asked.turn == Turn::Answer);
        let Some(asked) = waits else {
            return Ok(());
        };
        let (question, tongue, lasts) = (asked.question.clone(), asked.tongue, asked.lasts);
        if self.is_for_the_microphone(words) {
            // It is no answer, and their time begins again.
            self.turns(Turn::Answer, lasts);
            return Ok(());
        }
        self.tongue.hears(words);
        let words = in_full(words);
        match question.reply(words, Some(&question)) {
            // They are in the terminal, and nobody can bring them back.
            Some(Reply::Yes | Reply::YesToAll(_))
                if self.terms.mode == Mode::Drive && self.backends.desk.windows().is_none() =>
            {
                self.turns(Turn::GoBack, GO_BACK);
            }
            Some(Reply::Yes) => self.settle(true)?,
            Some(Reply::YesToAll(words)) => {
                self.settle(true)?;
                // What is still to come needs them, too.
                self.write(&words);
            }
            Some(Reply::Else(words)) if question.by_itself => {
                // The brain stops that line, and the agent reads them.
                self.leave_the_question();
                self.write(&words);
            }
            Some(Reply::No | Reply::Nothing | Reply::Gone | Reply::Unasked(_)) => self.settle(false)?,
            // A list of messages waits on in the brain, whatever else they ask for: whoever left
            // the question here would never see it again.
            Some(Reply::Else(_)) | None => {
                // Their time begins again, for another try.
                self.turns(Turn::Answer, lasts);
                if !question.by_itself {
                    let [yes, no] = Client::what_to_type(&question, tongue);
                    let which = match question.matter {
                        Matter::Money => to_pay(tongue),
                        _ => tongue.texts().terminal.type_yes_or_no(&no, &yes),
                    };
                    self.words.push(which);
                }
            }
        }
        if self.asked.as_ref().is_none_or(|asked| asked.turn != Turn::GoBack) {
            self.backends.input.terminal_is_in_front();
        }
        Ok(())
    }

    /// Silence is a no, but for what was only announced.
    pub(super) fn heed_the_question(&mut self) -> Result<(), String> {
        let is_over = self.looks_at_the_clock();
        match &self.asked {
            Some(asked) if is_over => {
                let approved = asked.question.by_itself || asked.turn == Turn::GoBack;
                self.settle(approved)
            }
            _ => Ok(()),
        }
    }

    /// They said something to it, and nobody will ever know what. That is no yes to what
    /// goes by itself.
    pub(super) fn is_misheard(&mut self) -> Result<(), String> {
        match self.asked.as_ref().is_some_and(|asked| asked.question.by_itself) {
            true => self.settle(false),
            false => Ok(()),
        }
    }

    fn settle(&mut self, approved: bool) -> Result<(), String> {
        let Some(asked) = self.asked.take() else {
            return Ok(());
        };
        let name = asked.question.name;
        if self.terms.mode != Mode::Drive {
            self.reply(name, approved);
            return Ok(());
        }
        self.comes_back(asked.behind, asked.about, Some((name, approved)));
        // It is there already when nothing lay over it.
        self.heed_the_return()
    }

    fn turns(&mut self, turn: Turn, lasts: Duration) {
        let now = self.link.now();
        if let Some(asked) = &mut self.asked {
            (asked.turn, asked.left, asked.looked, asked.types) = (turn, lasts, now, false);
        }
    }

    /// The brain waits for no answer any more, or it has heard one by itself.
    pub(super) fn leave_the_question(&mut self) {
        let Some(asked) = self.asked.take() else {
            return self.leave_the_reply();
        };
        // Whoever has done it themselves is there already.
        let is_there = asked.question.matter == Matter::Theirs && !self.is_in_the_terminal();
        if self.terms.mode == Mode::Drive && !is_there {
            self.comes_back(asked.behind, asked.about, None);
        }
    }

    /// Nothing is done any more, so nothing waits for them. Whoever types stays in the
    /// terminal, and whoever talks goes on where they were.
    pub(super) fn drop_the_question(&mut self) {
        if !self.listens() {
            (self.asked, self.back) = (None, None);
        } else if self.asked.is_some() {
            self.leave_the_question();
        } else if let Some(back) = &mut self.back {
            back.reply = None;
        }
    }

    pub(super) fn reply(&self, confirm_id: String, approved: bool) {
        let reply = ConfirmReply { confirm_id, approved };
        self.link.wire.tell(ev::CONFIRM_REPLY, &reply);
    }

    pub(super) fn write(&self, text: &str) {
        let text = InputTextAppend {
            text: text.into(),
            replay: None,
            spoken: None,
        };
        self.link.wire.tell(ev::INPUT_TEXT_APPEND, &text);
    }
}

/// People answer a terminal with one letter.
fn in_full(words: &str) -> &str {
    match words {
        "y" | "Y" => "yes",
        "s" | "S" => "sí",
        "n" | "N" => "no",
        words => words,
    }
}
