//! What they say and do, and what the Director makes of it.

use super::*;

/// What the Director answers to.
pub struct Question {
    /// All that they said up to this one, and those that are new to it.
    until: u64,
    new: Vec<u64>,
    finished: bool,
    waits: bool,
    /// Nobody needs the answer any more: they stopped everything, all of it went to
    /// one hand, or it is about nothing that they said.
    pub is_moot: bool,
}

impl Life {
    pub fn make_a_sound(&mut self) {
        self.notes("they make a sound".into());
        self.list.talks();
        self.talks = true;
    }

    pub fn say(&mut self) {
        self.list.stands(self.said);
        self.said += 1;
        let all = ["Open the mail.", "No, the notes.", "Send it to Ana.", "One moment."];
        let mut sentence = sentence(self.said, self.dice.one_of(&all));
        // What they said before they had finished stays as it is.
        let last = self.list.heard().last().map(|last| last.number);
        if let Some(last) = last.filter(|last| *last > self.finished)
            && self.dice.roll(8) == 0
        {
            sentence.replaces = vec![last];
            if self.dice.roll(2) == 0 {
                sentence.words.clear();
            }
        }
        self.notes(format!(
            "s{} {:?} for {:?}",
            self.said, sentence.words, sentence.replaces
        ));
        let instead = (!sentence.words.is_empty()).then_some(self.said);
        sentence.replaces.iter().for_each(|gone| self.is_gone(*gone, instead));
        self.list.hears(sentence);
        (self.talks, self.is_held) = (true, false);
        if let Some(question) = &mut self.asked {
            question.finished = false;
        }
    }

    fn is_gone(&mut self, number: u64, instead: Option<u64>) {
        if let Some(question) = &mut self.asked
            && let Some(at) = question.new.iter().position(|new| *new == number)
        {
            question.new.splice(at..=at, instead);
            question.is_moot |= question.new.is_empty();
        }
    }

    /// When nothing has begun, the first hand may have an answer to all of it by now.
    pub fn finish(&mut self) {
        if !self.talks {
            return;
        }
        let is_free = self.hands[0].1.is_empty() && self.list.may_go_whole();
        // Else they only made a sound, or said nothing after all.
        let has_words = self.said > self.finished && !self.list.heard().is_empty();
        if is_free && has_words && self.dice.roll(2) == 0 {
            return self.goes_whole();
        }
        self.notes("they have finished".into());
        (self.talks, self.finished) = (false, self.said);
        let events = self.list.finishes();
        self.settles(&events);
    }

    pub fn goes_whole(&mut self) {
        (self.talks, self.finished) = (false, self.said);
        let words = self.list.said();
        self.notes(format!("goes whole: {words}"));
        let (given, events) = self.list.goes_whole(words, self.now);
        self.settles(&events);
        self.nobody_waits_for_the_director();
        self.takes(0, given.id, false);
    }

    pub fn stop(&mut self) {
        self.notes("stop".into());
        (self.talks, self.finished) = (false, self.said);
        let events = self.list.stops();
        self.nobody_wants(&events);
        self.nobody_waits_for_the_director();
        // A hand says a moment later that it has let go, or begins anew.
        if self.dice.roll(2) == 0 {
            self.notes("the hands begin anew".into());
            self.hands.iter_mut().for_each(|(_, has)| has.clear());
        }
    }

    pub fn take_back(&mut self) {
        let which = match self.dice.roll(3) {
            0 => Which::All,
            1 => Which::Last(self.now - Duration::from_millis(300)),
            _ => Which::This(self.any()),
        };
        self.notes(format!("take back {which:?}"));
        let events = self.list.takes_back(which);
        self.nobody_wants(&events);
        self.settles(&events);
    }

    /// The last one was the answer to what waited for them.
    pub fn leave_out(&mut self) {
        self.notes(format!("s{} is for nobody", self.said));
        self.is_gone(self.said, None);
        let events = self.list.leaves_out(self.said);
        self.settles(&events);
    }

    fn nobody_waits_for_the_director(&mut self) {
        (self.answered, self.is_held) = (self.said, false);
        if let Some(question) = &mut self.asked {
            question.is_moot = true;
        }
    }
}

/// What the Director does.
impl Life {
    pub fn directs(&mut self) -> Holds {
        let Some(mut question) = self.asked.take() else {
            return self.asks();
        };
        match self.dice.roll(10) {
            0..7 => {
                let line = self.line();
                self.notes(format!("{line:?}"));
                question.waits |= line == Line::Wait;
                let is_undo = matches!(line, Line::Undo(_) | Line::UndoAll);
                let events = self.list.tells(line, allows);
                self.holds(!question.is_moot || events.is_empty(), "nobody needs that line")?;
                if is_undo {
                    self.nobody_wants(&events);
                } else {
                    let wanted: Vec<Id> = events.iter().filter_map(speaks_of).collect();
                    self.unwanted.retain(|id| !wanted.contains(id));
                }
                self.asked = Some(question);
            }
            7 if !question.is_moot => {
                self.notes("the Director is lost".into());
                self.answered = self.said;
                let events = self.list.lost();
                self.settles(&events);
            }
            _ => self.answers(&question),
        }
        Ok(())
    }

    fn asks(&mut self) -> Holds {
        let Some(asked) = self.list.asks() else {
            return Ok(());
        };
        self.notes(format!("{asked:?}"));
        let heard = self.list.heard().iter().map(|sentence| sentence.number);
        self.asked = Some(Question {
            until: self.said,
            new: heard.filter(|number| *number > self.answered).collect(),
            finished: asked.finished,
            waits: false,
            is_moot: false,
        });
        self.holds(asked.finished != self.talks, "it hears that they have finished")
    }

    fn answers(&mut self, question: &Question) {
        self.notes("it has answered".into());
        if !question.is_moot {
            self.answered = question.until;
            self.is_held = question.finished && question.waits;
        }
        let events = self.list.answered();
        self.settles(&events);
    }

    /// To all that it is asked. What a hand asked them they do not want any more.
    pub fn director_answers(&mut self) -> Holds {
        for _ in 0..6 {
            let Some(question) = self.asked.take() else {
                self.asks()?;
                continue;
            };
            let asks = self.list.entries().iter().filter(|entry| has_asked(entry));
            let asks: Vec<Id> = asks.map(|entry| entry.id).collect();
            for id in asks {
                self.notes(format!("Undo({id})"));
                let events = self.list.tells(Line::Undo(id), allows);
                self.nobody_wants(&events);
            }
            self.answers(&question);
        }
        Ok(())
    }

    /// Most of them make sense.
    fn line(&mut self) -> Line {
        let highest = self.list.entries().iter().map(|entry| entry.id).max().unwrap_or(0);
        let number = match self.dice.roll(8) {
            0..4 => self.any(),
            4..7 => highest + 1,
            _ => 99,
        };
        let all = ["open the mail", "open the notes", "delete the last one"];
        let step = step(self.dice.one_of(&all));
        let is_text = |entry: &&Entry| matches!(entry.what, What::Text { .. });
        let text = self.list.entries().iter().rev().find(is_text);
        let text = text.map_or(number, |entry| entry.id);
        let asks = String::from("when does it close");
        match self.dice.roll(20) {
            0..5 => Line::Now(number, step),
            5..7 => Line::Ready(number, step),
            7..9 => Line::Text(number, "Ana".into()),
            9 => Line::Add(text, Part::Words("I come.".into())),
            10 => Line::Add(text, Part::Said(self.said)),
            11..13 => Line::Ready(highest + 1, Step::Send(text)),
            13 => Line::Now(number, Step::Answer(asks)),
            14 => Line::Find(
                number,
                Quest {
                    asks,
                    within: Within::Web,
                },
            ),
            15..17 => Line::Change(number, step),
            17 => Line::Undo(number),
            18 if self.dice.roll(3) == 0 => Line::UndoAll,
            18 => Line::Done,
            _ => Line::Wait,
        }
    }
}
