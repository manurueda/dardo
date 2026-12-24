//! A line that waits for the user: what they read in the terminal, what they
//! answer there, and what it means when they say nothing.
//!
//! In Drive mode the terminal comes to the front for that, and what was there
//! comes back before the line runs: a click and keys go to what is in front.

use std::time::{Duration, Instant};

use dardo_gate::{Question, Reply};
use dardo_protocol::brain::{ConfirmReply, InputTextAppend};
use dardo_protocol::{ConfirmRequest, Mode, ev};

use super::Client;

/// How long there is to stop what is only announced. Longer than on the Mac:
/// they look at another window than the terminal.
pub(super) const ANNOUNCED: Duration = Duration::from_secs(5);

/// How long the window that it works in may take to come back.
pub(super) const COMES_BACK: Duration = Duration::from_secs(1);

/// How long they have to go back to it, where no program can bring it.
pub(super) const GO_BACK: Duration = Duration::from_secs(3);

pub(super) struct Asked {
    question: Question,
    summary: String,
    /// What was in front, if that was not the terminal.
    behind: Option<u64>,
    turn: Turn,
    until: Instant,
}

/// Who has to do something until then.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Turn {
    /// They have not answered yet.
    Answer,
    /// They have, and the window is on its way back.
    Return { approved: bool },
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
        if self.stopping {
            return;
        }
        if !self.terms.answers {
            self.reply(request.confirm_id.clone(), false);
            let why = "not done without your yes, and nobody is here to give it";
            return self.words.push(format!("{why}: {}", request.summary));
        }
        let by_itself = request.by_itself == Some(true);
        let lasts = match by_itself {
            true => ANNOUNCED,
            false => Duration::try_from_secs_f64(request.countdown_s).unwrap_or_default(),
        };
        self.asked = Some(Asked {
            question: Question {
                name: request.confirm_id.clone(),
                by_itself,
            },
            summary: request.summary.clone(),
            behind: self.comes_forward(),
            turn: Turn::Answer,
            until: self.link.now() + lasts,
        });
    }

    /// The terminal does, for them to read and to type in. Returns what was in
    /// front of it.
    fn comes_forward(&mut self) -> Option<u64> {
        let front = self.in_front().filter(|front| self.terminal != Some(*front))?;
        self.backends.desk.bring(self.terminal?);
        Some(front)
    }

    /// Where it matters which window that is, and somebody tells.
    pub(super) fn in_front(&mut self) -> Option<u64> {
        let is_drive = self.terms.mode == Mode::Drive;
        self.backends.desk.windows().filter(|_| is_drive)?.front
    }

    /// What waits for them now, with the seconds that are left.
    pub fn standing(&self) -> Option<Standing> {
        let Asked {
            question,
            summary,
            turn,
            until,
            ..
        } = self.asked.as_ref()?;
        let left = until.saturating_duration_since(self.link.now()).as_secs_f64().ceil();
        let line = match turn {
            // Esc twice does it too, but not on every system.
            Turn::Answer if question.by_itself => self.tongue.pick([
                format!("{summary} in {left} s. Type no to stop it."),
                format!("{summary} en {left} s. Escribe no para pararlo."),
            ]),
            Turn::Answer => format!("{summary} {}", self.tongue.pick(["yes or no:", "sí o no:"])),
            Turn::GoBack => self.tongue.pick([
                format!("Click the window that it works in. It goes on in {left} s."),
                format!("Haz clic en la ventana en la que trabaja. Sigue en {left} s."),
            ]),
            Turn::Return { .. } => return None,
        };
        Some(Standing {
            name: question.name.clone(),
            line,
        })
    }

    /// What they typed while a question stands.
    pub fn answer(&mut self, words: &str) -> Result<(), String> {
        // The keys that they typed it with are for the question.
        self.heed_the_user()?;
        let waits = self.asked.as_ref().filter(|asked| asked.turn == Turn::Answer);
        let Some(Asked { question, .. }) = waits else {
            return Ok(());
        };
        self.tongue.hears(words);
        let words = in_full(words);
        match question.reply(words, Some(question)) {
            // They are in the terminal, and nobody can bring them back.
            Some(Reply::Yes) if self.terms.mode == Mode::Drive && self.backends.desk.windows().is_none() => {
                self.turns(Turn::GoBack, GO_BACK);
            }
            Some(Reply::Yes) => self.settle(true),
            Some(Reply::Else(words)) => {
                // The brain stops that line, and the agent reads them.
                self.leave_the_question();
                self.write(&words);
            }
            Some(Reply::No | Reply::Nothing) => self.settle(false),
            None if question.by_itself => {}
            None => {
                let which = self.tongue.pick(["Type yes or no.", "Escribe sí o no."]);
                self.words.push(which.into());
            }
        }
        if self.asked.as_ref().is_none_or(|asked| asked.turn != Turn::GoBack) {
            self.backends.input.terminal_is_in_front();
        }
        Ok(())
    }

    /// Silence is a no, but for what was only announced.
    pub(super) fn heed_the_question(&mut self) {
        let now = self.link.now();
        let Some(asked) = &self.asked else {
            return;
        };
        let (turn, is_over, behind) = (asked.turn, asked.until <= now, asked.behind);
        match turn {
            Turn::Answer if is_over => self.settle(asked.question.by_itself),
            Turn::GoBack if is_over => self.reply_with(true),
            Turn::Return { approved } => {
                let is_back = self.in_front() == behind;
                if approved && is_over && !is_back {
                    let why = [
                        "not done: the window that it works in did not come back to the front",
                        "no se ha hecho: la ventana en la que trabaja no ha vuelto al frente",
                    ];
                    self.words.push(self.tongue.pick(why).into());
                }
                if is_back || is_over {
                    self.reply_with(approved && is_back);
                }
            }
            Turn::Answer | Turn::GoBack => {}
        }
    }

    fn settle(&mut self, approved: bool) {
        match self.asked.as_ref().and_then(|asked| asked.behind) {
            Some(window) => {
                self.backends.desk.bring(window);
                self.turns(Turn::Return { approved }, COMES_BACK);
            }
            None => self.reply_with(approved),
        }
    }

    fn turns(&mut self, turn: Turn, lasts: Duration) {
        let until = self.link.now() + lasts;
        if let Some(asked) = &mut self.asked {
            (asked.turn, asked.until) = (turn, until);
        }
    }

    /// Nobody waits for an answer any more.
    pub(super) fn leave_the_question(&mut self) {
        if let Some(window) = self.asked.take().and_then(|asked| asked.behind) {
            self.backends.desk.bring(window);
        }
    }

    fn reply_with(&mut self, approved: bool) {
        if let Some(asked) = self.asked.take() {
            self.reply(asked.question.name, approved);
        }
    }

    fn reply(&self, confirm_id: String, approved: bool) {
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
