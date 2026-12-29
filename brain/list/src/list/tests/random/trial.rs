//! All that they say goes to one hand, and goes away again when they go on before
//! anything came of it.

use super::*;

/// What somebody who looks on knows of an answer that may still be taken back.
pub struct OnTrial {
    pub id: Id,
    /// The last sentence before the round that it is from.
    pub round: u64,
    /// What else was there before it.
    pub before: Vec<Entry>,
    /// Somebody has changed that since.
    pub is_changed: bool,
    /// They go on behind it, and have not finished.
    pub is_early: bool,
}

impl Life {
    pub fn is_on_trial(&self, id: Id) -> bool {
        self.on_trial.as_ref().is_some_and(|trial| trial.id == id)
    }

    /// Nobody can take it away any more.
    pub fn comes_of(&mut self, id: Id) {
        self.on_trial.take_if(|trial| trial.id == id);
    }

    /// The hand has begun a line for one of them.
    pub fn begins_a_line(&mut self) {
        let id = self.any();
        self.notes(format!("something comes of {id}"));
        self.list.came_of(id);
        self.comes_of(id);
    }

    /// All that is new, or else that it goes on. Nothing has come of the answer before, so that goes away first.
    pub fn goes_whole(&mut self, have_finished: bool) -> Holds {
        if let Some(id) = self.on_trial.as_ref().map(|trial| trial.id) {
            self.not_yet(id)?;
        }
        let (before, round) = (self.list.entries().to_vec(), self.finished);
        let new = self.list.heard().iter().filter(|sentence| sentence.number > round);
        let from: Vec<u64> = new.clone().map(|sentence| sentence.number).collect();
        let words = if from.is_empty() { "Go on.".into() } else { joined(new) };
        self.notes(format!("goes whole: {words}, have finished: {have_finished}"));
        // One that they were not told yet they do not answer.
        let unseen: Vec<Id> = self.list.untold.iter().map(|(id, _)| *id).collect();
        let (given, _) = match have_finished {
            true => self.list.goes_whole(words, self.now),
            false => self.list.goes_early(words, self.now),
        };
        if have_finished {
            self.have_finished();
        }
        self.takes(0, given.id, false);
        self.on_trial = Some(OnTrial {
            id: given.id,
            round,
            before: before.clone(),
            is_changed: false,
            is_early: !have_finished,
        });

        // What had asked them goes on with the answer, and knows what it is about.
        let had = before.iter().find(|was| was.id == given.id);
        self.holds(had.is_none_or(has_asked), "it goes on, and nothing was asked")?;
        let is_from = |entry: &Entry| entry.from.ends_with(&from);
        self.holds(
            self.list.get(given.id).is_some_and(is_from),
            "it is not what they have just said",
        )?;
        self.holds(given.said == self.list.heard(), "it does not know all that they said")?;
        for was in before.iter().filter(|was| was.id != given.id) {
            let is = self.list.get(was.id);
            if has_asked(was) && !unseen.contains(&was.id) && was.by != By::Program("Notes".into()) {
                self.unwanted.insert(was.id);
                let is_answered = is.is_some_and(|is| is.state == State::Dropped && is.ran == was.ran);
                self.holds(is_answered, "a question is not answered")?;
            } else if was.state.is_open() {
                let is_there = is.is_some_and(|is| (&is.state, &is.what, &is.ran) == (&was.state, &was.what, &was.ran));
                // What the Director wrote down of these words goes along.
                let goes_along = !was.from.is_empty() && was.from.iter().all(|number| given.from.contains(number));
                self.holds(is_there || goes_along, "what was open before is not there any more")?;
            }
        }
        Ok(())
    }

    /// Whoever says so has let go of it.
    pub fn not_yet(&mut self, id: Id) -> Holds {
        let entries = self.list.entries().to_vec();
        if self.is_on_trial(id) {
            self.hands[0].1.retain(|has| has.id != id);
        }
        self.notes(format!("nothing came of {id} yet"));
        let events = self.list.not_yet(id);
        let Some(trial) = self.on_trial.take_if(|trial| trial.id == id) else {
            let is_same = events.is_empty() && self.list.entries() == entries;
            return self.holds(is_same, "what is not on trial goes away");
        };
        self.finished = trial.round;
        self.answered = self.answered.min(trial.round);
        self.has_answered.retain(|number| *number <= trial.round);
        if let Some(question) = &mut self.asked {
            question.is_moot |= question.trial.is_some();
        }
        let asks = self.list.entries().iter().filter(|entry| has_asked(entry));
        for entry in asks {
            self.unwanted.remove(&entry.id);
        }

        self.holds(
            events.first() == Some(&Event::Changed(id)),
            "nobody hears that it is gone",
        )?;
        let hears = self.list.turn(id).is_some();
        self.holds(!hears, "a hand still hears of it")?;
        let was_there = trial.before.iter().any(|was| was.id == id);
        let knows_it = |entry: &Entry| entry.id == id || entry.after.contains(&id);
        let is_known = self.list.standing().ended == Some(id) || self.list.entries().iter().any(knows_it);
        self.holds(was_there || !is_known, "somebody still knows what was on trial")?;
        let theirs = |entries: &[Entry]| -> Vec<Entry> {
            let theirs = entries.iter().filter(|entry| entry.by == By::Voice).cloned();
            // A number that the Director has heard meanwhile stays.
            theirs.map(|entry| Entry { also: vec![], ..entry }).collect()
        };
        let is_as_before = theirs(self.list.entries()) == theirs(&trial.before);
        self.holds(trial.is_changed || is_as_before, "something is left of the trial")
    }
}
