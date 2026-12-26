//! What Claude has to be told now. It remembers the conversation, so a question
//! says only what it does not know: nothing that it was told before, and nothing
//! that it wrote itself.

use std::collections::{BTreeMap, BTreeSet};
use std::mem::take;

use dardo_kernel::Sentence;
use dardo_lines::quote;
use dardo_list::{By, Entry, Id, Line, Quest, State, Step, What};
use dardo_text::text::{prefix, squash};

use crate::read::spelled;
use crate::{Front, Now};

/// So many letters of what somebody typed, or of a line that nobody can read: that
/// says which one it is.
pub(crate) const LONGEST: usize = 200;
const TAKEN_BACK: &str = "taken back";

/// What Claude knows.
#[derive(Debug, Default)]
pub(crate) struct Told {
    remembered: Option<String>,
    front: Option<Front>,
    entries: BTreeMap<Id, Known>,
    /// Those that its `UNDO ALL` takes back.
    last: BTreeSet<Id>,
    /// The numbers of the sentences that it has read.
    read: BTreeSet<u64>,
    /// And of those that it has answered. What follows from them is on the list, so
    /// that stays when it forgets.
    answered: BTreeSet<u64>,
    /// So many were new in the last question.
    new: u32,
}

/// An entry as it knows it.
#[derive(Debug, Clone, PartialEq)]
struct Known {
    /// A text without its words: it wrote those itself.
    what: What,
    by: By,
    /// `None`: somebody is at it, or will be.
    became: Option<String>,
}

impl Told {
    /// The words of the next question. `None`: nothing is new, so nothing is asked.
    /// `remembered`: what they want kept in mind, as it is now. `forgot`: it
    /// remembers nothing.
    pub fn next(&mut self, now: &Now, remembered: Option<&str>, forgot: bool) -> Option<String> {
        if forgot {
            let answered = take(&mut self.answered);
            *self = Told {
                answered,
                ..Told::default()
            };
        }
        let is_answered = |(number, _): &(u64, String)| self.answered.contains(number);
        let (answered, new): (Vec<_>, Vec<_>) = self.unread(now.sentences).into_iter().partition(is_answered);
        if new.is_empty() && now.refused.is_empty() && !now.finished {
            return None;
        }
        self.new = new.len() as u32;
        self.read.extend(answered.iter().chain(&new).map(|(number, _)| *number));

        let mut lines: Vec<String> = vec![];
        lines.extend(self.remembers(remembered));
        lines.extend(self.sees(now.front));
        lines.extend(self.lists(now.entries, forgot));
        lines.extend(now.refused.iter().map(|line| not_taken(line)));
        lines.extend(answered.into_iter().map(|(_, said)| format!("[answered] {said}")));
        lines.extend(new.into_iter().map(|(_, said)| said));
        lines.extend(now.finished.then(|| "[finished]".to_owned()));
        Some(lines.join("\n"))
    }

    /// It wrote this line itself, so it knows that.
    pub fn wrote(&mut self, line: &Line) {
        let (id, what) = match line {
            Line::Now(id, step) | Line::Ready(id, step) => (*id, What::from(step.clone())),
            Line::Change(id, step) => (*id, self.changed(*id, step)),
            Line::Find(id, quest) => (*id, What::Find(quest.clone())),
            Line::Text(id, to) => (*id, text_to(to)),
            // They want that text again, if they did not any more.
            Line::Add(id, _) | Line::Mend(id, ..) => return self.becomes(*id, None),
            Line::Undo(id) => return self.becomes(*id, Some(TAKEN_BACK)),
            Line::UndoAll => {
                let all = take(&mut self.last);
                return all.into_iter().for_each(|id| self.becomes(id, Some(TAKEN_BACK)));
            }
            Line::Wait | Line::Done => return,
        };
        let known = Known {
            what,
            by: By::Voice,
            became: None,
        };
        self.entries.insert(id, known);
    }

    /// The answer to the last question came to its end: it is one to all that it has
    /// read.
    pub fn answered(&mut self) {
        self.answered.extend(&self.read);
    }

    /// How many sentences the last question told for the first time.
    pub fn sentences(&self) -> u32 {
        self.new
    }
}

/// The parts of a question.
impl Told {
    fn remembers(&mut self, now: Option<&str>) -> Option<String> {
        if self.remembered.as_deref() == now {
            return None;
        }
        self.remembered = now.map(str::to_owned);
        Some(format!("[remembered] {}", now.unwrap_or("nothing any more")))
    }

    fn sees(&mut self, front: &Front) -> Option<String> {
        if self.front.as_ref() == Some(front) {
            return None;
        }
        self.front = Some(front.clone());
        let keys = if front.writes {
            ", a text field has the keys"
        } else {
            ""
        };
        // Somewhere nobody knows which app that is.
        (!front.app.is_empty()).then(|| format!("[in front] {}{keys}", squash(&front.app)))
    }

    /// The entries that it does not know as they are. When it `forgot`, a text comes
    /// with its words. One that is not handed over any more is over for good.
    fn lists(&mut self, entries: &[Entry], forgot: bool) -> Vec<String> {
        let (mut lines, mut known) = (vec![], BTreeMap::new());
        for entry in entries {
            let is = self.known(entry);
            if self.entries.get(&entry.id) != Some(&is) {
                let words = match &entry.what {
                    What::Text { text, .. } if forgot => text.whole(),
                    _ => String::new(),
                };
                lines.push(is.told(entry.id, &words));
            }
            known.insert(entry.id, is);
        }
        (self.entries, self.last) = (known, last_order(entries));
        lines
    }

    fn known(&self, entry: &Entry) -> Known {
        let what = match &entry.what {
            What::Text { to, .. } => text_to(to),
            what => what.clone(),
        };
        // It took that back itself, and a hand still has it or puts it back.
        let goes_back = matches!(entry.state, State::Taken(_) | State::Undoing);
        let was = self.entries.get(&entry.id).and_then(|known| known.became.clone());
        let was = was.filter(|was| goes_back && was == TAKEN_BACK);
        Known {
            what,
            by: entry.by.clone(),
            became: was.or_else(|| became(entry)),
        }
    }

    /// The sentences that it has not read, each with its number.
    fn unread(&self, all: &[Sentence]) -> Vec<(u64, String)> {
        let is_heard_wrong = |it: &Sentence| all.iter().any(|other| other.replaces.contains(&it.number));
        let (mut unread, mut before) = (vec![], None);
        for sentence in all.iter().filter(|it| !is_heard_wrong(it)) {
            if !self.read.contains(&sentence.number) {
                let said = self.says(sentence, before);
                unread.extend(said.map(|said| (sentence.number, said)));
            }
            if !sentence.words.is_empty() {
                before = Some(sentence.number);
            }
        }
        unread
    }

    /// `before`: the number of the one before it. `None`: it was a noise, and Claude
    /// has read nothing of that.
    fn says(&self, sentence: &Sentence, before: Option<u64>) -> Option<String> {
        let read = sentence.replaces.iter().filter(|old| self.read.contains(*old));
        let read: Vec<String> = read.map(|old| format!("s{old}")).collect();
        let words = match sentence.words.is_empty() {
            true if read.is_empty() => return None,
            true => "[nothing was said]".to_owned(),
            false => squash(&sentence.words),
        };
        let beside = match before.filter(|_| sentence.goes_on.is_some()) {
            _ if !read.is_empty() => format!(", in place of {}", read.join(" and ")),
            Some(before) => format!(", goes on with s{before}"),
            None => String::new(),
        };
        Some(format!("s{}{beside}: {words}", sentence.number))
    }

    /// As the list takes it: other words for a question or for a whole order leave it
    /// what it is.
    fn changed(&self, id: Id, step: &Step) -> What {
        match (self.entries.get(&id).map(|known| &known.what), step) {
            (Some(What::Find(quest)), Step::Do(asks)) => What::Find(Quest {
                asks: asks.clone(),
                within: quest.within,
            }),
            (Some(What::Whole(_)), Step::Do(words)) => What::Whole(words.clone()),
            (_, step) => step.clone().into(),
        }
    }

    fn becomes(&mut self, id: Id, became: Option<&str>) {
        if let Some(known) = self.entries.get_mut(&id) {
            known.became = became.map(str::to_owned);
        }
    }
}

impl Known {
    /// `words`: those of a text.
    fn told(&self, id: Id, words: &str) -> String {
        let by = match self.by {
            By::Voice => "",
            By::Typed => ", typed",
            By::Program(_) => ", from another program",
        };
        let words = (!words.is_empty()).then(|| quote(&squash(words)));
        let after: String = words.iter().chain(&self.became).map(|it| format!(": {it}")).collect();
        format!("[list] {id} {}{by}{after}", told_as(&self.what))
    }
}

/// A line of Claude's that was not taken, and why.
pub(crate) fn not_taken(line: &str) -> String {
    format!("[not taken] {}", squash(line))
}

/// As a line of its own would say it, and always on one: a break would begin another.
fn told_as(what: &What) -> String {
    match what {
        What::Whole(words) => quote(prefix(&squash(words), LONGEST)),
        What::Do(step) => squash(step),
        What::Answer(question) => format!("answer: {}", squash(question)),
        What::Find(quest) => format!("{} {}", spelled(quest.within), quote(&squash(&quest.asks))),
        What::Text { to, .. } => format!("to {}", squash(to)),
        What::Send(text) => format!("send {text}"),
    }
}

/// The words that come with `Done` and `Failed` stay here: the name of a tab or a
/// window can stand in them, and no model gets those.
fn became(entry: &Entry) -> Option<String> {
    Some(match &entry.state {
        State::Now | State::Ready(_) | State::Taken(_) | State::Undoing => return None,
        State::Done(_) if matches!(entry.what, What::Send(_)) => "sent".into(),
        State::Done(_) => "done".into(),
        State::Failed(_) => "did not work".into(),
        State::Asks(question) => format!("asks them {}", quote(&squash(question))),
        State::Dropped | State::Undone(_) => TAKEN_BACK.into(),
        State::Left => "left from before".into(),
    })
}

/// Without any words yet.
fn text_to(to: &str) -> What {
    What::Text {
        to: to.to_owned(),
        text: Default::default(),
    }
}

/// `UNDO ALL` is about the last order of theirs, and never about what another
/// program wants.
fn last_order(entries: &[Entry]) -> BTreeSet<Id> {
    let theirs = entries.iter().filter(|entry| !matches!(entry.by, By::Program(_)));
    let last = theirs.clone().map(|entry| entry.order).max();
    let of_it = theirs.filter(|entry| Some(entry.order) == last);
    of_it.map(|entry| entry.id).collect()
}

#[cfg(test)]
mod tests {
    use dardo_list::{Hand, Hold, Part, Within};
    use dardo_writer::Text;
    use tokio::time::Instant;

    use super::*;
    use crate::INSTRUCTIONS;

    /// All that there is, as whoever asks hands it over each time.
    struct Here {
        told: Told,
        front: Front,
        entries: Vec<Entry>,
        sentences: Vec<Sentence>,
        refused: Vec<String>,
        finished: bool,
        remembered: Option<&'static str>,
    }

    impl Here {
        /// It was told of the first sentence, and that the mail is in front.
        fn after_the_first() -> Here {
            let mut here = Here {
                told: Told::default(),
                front: front("Mail", false),
                entries: vec![],
                sentences: vec![sentence(1, "Open the mail.")],
                refused: vec![],
                finished: false,
                remembered: None,
            };
            assert_eq!(here.asks(true), "[in front] Mail\ns1: Open the mail.");
            here
        }

        fn next(&mut self, forgot: bool) -> Option<String> {
            let now = Now {
                front: &self.front,
                entries: &self.entries,
                sentences: &self.sentences,
                refused: &self.refused,
                finished: self.finished,
            };
            self.told.next(&now, self.remembered, forgot)
        }

        fn asks(&mut self, forgot: bool) -> String {
            self.next(forgot).expect("something is new")
        }

        /// The next question without the sentence that they say for it.
        fn says(&mut self, forgot: bool) -> Vec<String> {
            let number = 1 + self.sentences.last().map_or(0, |sentence| sentence.number);
            self.sentences.push(sentence(number, "And so on."));
            let asked = self.asks(forgot);
            let rest = asked.strip_suffix(&format!("s{number}: And so on.")).unwrap();
            rest.lines().map(str::to_owned).collect()
        }

        fn wrote(&mut self, lines: impl IntoIterator<Item = Line>) {
            lines.into_iter().for_each(|line| self.told.wrote(&line));
        }
    }

    fn front(app: &str, writes: bool) -> Front {
        Front {
            app: app.into(),
            writes,
        }
    }

    fn sentence(number: u64, words: &str) -> Sentence {
        Sentence {
            number,
            words: words.into(),
            goes_on: None,
            replaces: vec![],
            began: Instant::now(),
            ended: Instant::now(),
            may_change: true,
        }
    }

    fn instead_of(replaces: &[u64], sentence: Sentence) -> Sentence {
        Sentence {
            replaces: replaces.into(),
            ..sentence
        }
    }

    fn going_on(sentence: Sentence) -> Sentence {
        Sentence {
            goes_on: Some(" ".into()),
            ..sentence
        }
    }

    fn a_step(words: &str) -> Step {
        Step::Do(words.into())
    }

    fn quest(asks: &str) -> Quest {
        Quest {
            asks: asks.into(),
            within: Within::Web,
        }
    }

    fn entry(id: Id, words: &str) -> Entry {
        Entry::new(id, What::Do(words.into()))
    }

    fn text(id: Id, to: &str, said: &[Sentence]) -> Entry {
        let mut text = Text::default();
        said.iter().for_each(|sentence| text.add(sentence));
        Entry::new(id, What::Text { to: to.into(), text })
    }

    fn by(by: By, entry: Entry) -> Entry {
        Entry { by, ..entry }
    }

    fn is(state: State, entry: Entry) -> Entry {
        Entry { state, ..entry }
    }

    fn done() -> State {
        State::Done("in the tab of the bank".into())
    }

    #[test]
    fn a_question_says_only_what_is_new() {
        let mut here = Here::after_the_first();
        assert_eq!(here.told.sentences(), 1);
        assert_eq!(here.next(false), None, "nothing is");
        here.sentences.push(sentence(2, "And look for the bill from May."));
        here.sentences.push(sentence(3, "The one of the plumber."));
        assert_eq!(
            here.asks(false),
            "s2: And look for the bill from May.\ns3: The one of the plumber."
        );
        assert_eq!((here.told.sentences(), here.next(false)), (2, None));
    }

    #[test]
    fn another_app_is_told_with_the_next_sentence_and_is_no_reason_to_ask() {
        let mut here = Here::after_the_first();
        for (app, writes, told) in [
            ("Notes", true, "[in front] Notes, a text field has the keys"),
            ("Notes", false, "[in front] Notes"),
            ("Mail", false, "[in front] Mail"),
        ] {
            here.front = front(app, writes);
            assert_eq!(here.next(false), None);
            assert_eq!(here.says(false), [told]);
            assert!(here.says(false).is_empty(), "it knows that now");
        }
        here.front = Front::default();
        assert!(here.says(false).is_empty(), "nobody knows which");
    }

    #[test]
    fn what_it_wrote_itself_is_told_only_when_something_became_of_it() {
        let mut here = Here::after_the_first();
        here.wrote([
            Line::Now(1, a_step("open the mail")),
            Line::Text(2, "Ana".into()),
            Line::Add(2, Part::Words("I arrive at five.".into())),
            Line::Ready(3, Step::Send(2)),
            Line::Find(4, quest("when does the last train leave")),
            Line::Ready(5, Step::Answer("is it far?".into())),
            Line::Done,
        ]);
        here.entries = vec![
            is(State::Taken(Hand::Operator(0)), entry(1, "open the mail")),
            text(2, "Ana", &[sentence(2, "I arrive at five.")]),
            is(State::Ready(Hold::SaidSo), Entry::new(3, What::Send(2))),
            Entry::new(4, What::Find(quest("when does the last train leave"))),
            is(
                State::Ready(Hold::SaidSo),
                Entry::new(5, What::Answer("is it far?".into())),
            ),
        ];
        assert!(here.says(false).is_empty());

        here.entries[0].state = done();
        here.entries[2].state = done();
        assert_eq!(here.next(false), None, "that is no reason to ask");
        assert_eq!(
            here.says(false),
            ["[list] 1 open the mail: done", "[list] 3 send 2: sent"]
        );
        assert!(here.says(false).is_empty());
    }

    #[test]
    fn what_it_changed_or_took_back_itself_is_no_news() {
        let mut here = Here::after_the_first();
        here.entries = vec![
            entry(1, "open the mail"),
            Entry::new(2, What::Find(quest("when does the zoo close"))),
            Entry::new(3, What::Whole("Play some jazz".into())),
            text(4, "Ana", &[]),
            Entry::new(5, What::Send(4)),
        ];
        here.says(false);
        here.wrote([
            Line::Undo(1),
            Line::Change(2, a_step("when does the zoo close on Sunday")),
            Line::Change(3, a_step("play the radio")),
            Line::Text(4, "Tom".into()),
        ]);
        here.entries[1].what = What::Find(quest("when does the zoo close on Sunday"));
        here.entries[2].what = What::Whole("play the radio".into());
        here.entries[3] = text(4, "Tom", &[]);
        // A hand still has the first one, puts it back, and has done so.
        for state in [State::Taken(Hand::Operator(0)), State::Undoing, State::Undone(vec![])] {
            here.entries[0].state = state;
            assert!(here.says(false).is_empty());
        }

        // With a text goes what sends it, and that it did not write.
        here.wrote([Line::Undo(4)]);
        here.entries[3].state = State::Dropped;
        here.entries[4].state = State::Dropped;
        assert_eq!(here.says(false), ["[list] 5 send 4: taken back"]);
        // It wants the text again.
        here.wrote([Line::Add(4, Part::Said(2))]);
        here.entries[3].state = State::Now;
        assert!(here.says(false).is_empty());
    }

    #[test]
    fn all_of_the_last_order_is_taken_back_and_nothing_else() {
        let mut here = Here::after_the_first();
        let of = |order, entry| Entry { order, ..entry };
        here.entries = vec![
            of(1, is(done(), entry(1, "open the notes"))),
            of(2, is(done(), entry(2, "open the mail"))),
            of(2, entry(3, "play some jazz")),
            of(2, by(By::Program("Clock".into()), entry(4, "Ring at nine"))),
        ];
        here.says(false);
        here.wrote([Line::UndoAll]);
        here.entries[1].state = State::Undoing;
        here.entries[2].state = State::Dropped;
        assert!(here.says(false).is_empty());
    }

    #[test]
    fn an_entry_says_what_it_is_whose_it_is_and_what_became_of_it() {
        let whole = |words: &str| Entry::new(7, What::Whole(words.into()));
        for (entry, told) in [
            (entry(7, "look for the bill"), "7 look for the bill"),
            (entry(7, "open\nthe mail"), "7 open the mail"),
            (
                Entry::new(7, What::Find(quest("when does the last train leave"))),
                "7 web \"when does the last train leave\"",
            ),
            (text(7, "Ana", &[sentence(1, "I am late.")]), "7 to Ana"),
            (text(7, "here", &[]), "7 to here"),
            (Entry::new(7, What::Send(3)), "7 send 3"),
            (Entry::new(7, What::Answer("is it far?".into())), "7 answer: is it far?"),
            (
                by(By::Typed, whole("Rename the\n  folder \"May\"")),
                "7 \"Rename the folder \\\"May\\\"\", typed",
            ),
            (
                is(done(), by(By::Program("Clock".into()), whole("Play a song"))),
                "7 \"Play a song\", from another program: done",
            ),
            (is(done(), Entry::new(7, What::Send(3))), "7 send 3: sent"),
            (
                is(
                    State::Failed("the tab of the bank is gone".into()),
                    entry(7, "open the page"),
                ),
                "7 open the page: did not work",
            ),
            (
                is(
                    State::Asks("Which Ana?\nThere are two.".into()),
                    entry(7, "write to Ana"),
                ),
                "7 write to Ana: asks them \"Which Ana? There are two.\"",
            ),
            (is(State::Dropped, entry(7, "open it")), "7 open it: taken back"),
            (is(State::Undone(vec![]), entry(7, "open it")), "7 open it: taken back"),
            (is(State::Left, entry(7, "open it")), "7 open it: left from before"),
            (is(State::Undoing, entry(7, "open it")), "7 open it"),
        ] {
            let mut here = Here::after_the_first();
            here.entries = vec![entry];
            assert_eq!(here.says(false), [format!("[list] {told}")]);
        }
        let mut here = Here::after_the_first();
        here.entries = vec![whole(&"é".repeat(500))];
        assert_eq!(here.says(false), [format!("[list] 7 \"{}\"", "é".repeat(LONGEST))]);
    }

    #[test]
    fn when_the_list_gave_its_line_another_number_it_hears_the_true_one() {
        let mut here = Here::after_the_first();
        here.wrote([Line::Now(3, a_step("open the calendar"))]);
        here.entries = vec![
            by(By::Typed, Entry::new(3, What::Whole("Rename the folder".into()))),
            entry(4, "open the calendar"),
        ];
        assert_eq!(
            here.says(false),
            ["[list] 3 \"Rename the folder\", typed", "[list] 4 open the calendar"]
        );
        assert!(here.says(false).is_empty());
    }

    #[test]
    fn a_sentence_says_what_it_goes_on_with_and_what_it_stands_for() {
        // Each row: what is new, and how that is told.
        let rows = [
            (
                vec![going_on(sentence(2, "and find the bill."))],
                "s2, goes on with s1: and find the bill.",
            ),
            (
                vec![instead_of(&[2], sentence(3, "and find the pill."))],
                "s3, in place of s2: and find the pill.",
            ),
            // This one it never reads.
            (
                vec![
                    sentence(4, "Open the male."),
                    instead_of(&[4], sentence(5, "Open them all.")),
                ],
                "s5: Open them all.",
            ),
            (
                vec![instead_of(&[4, 5], sentence(6, "Open the mail."))],
                "s6, in place of s5: Open the mail.",
            ),
            (
                vec![instead_of(&[3, 6], sentence(7, ""))],
                "s7, in place of s3 and s6: [nothing was said]",
            ),
            // What goes on with a sentence that was heard wrong goes on with the right one.
            (
                vec![
                    sentence(8, "Rite to Ana."),
                    instead_of(&[8], sentence(9, "Write to Ana.")),
                    going_on(sentence(10, "and to\nTom.")),
                ],
                "s9: Write to Ana.\ns10, goes on with s9: and to Tom.",
            ),
        ];
        let mut here = Here::after_the_first();
        for (new, told) in rows {
            here.sentences.extend(new);
            assert_eq!(here.asks(false), told);
            assert_eq!(here.next(false), None);
        }
        // Nor of a noise that it never read of.
        here.sentences
            .extend([sentence(11, "Hm."), instead_of(&[11], sentence(12, ""))]);
        assert_eq!(here.next(false), None);
    }

    #[test]
    fn when_it_forgot_it_hears_all_again_and_what_it_has_answered_already() {
        let mut here = Here::after_the_first();
        here.sentences.push(sentence(2, "Tell Ana that"));
        here.sentences.push(going_on(sentence(3, "I arrive at five.")));
        here.asks(false);
        here.wrote([Line::Now(1, a_step("open the mail")), Line::Text(2, "Ana".into())]);
        here.told.answered();
        // To this one there was no answer.
        here.sentences.push(sentence(4, "I bring the cake."));
        assert_eq!(here.asks(false), "s4: I bring the cake.");

        here.entries = vec![
            is(done(), entry(1, "open the mail")),
            text(2, "Ana", &here.sentences[2..3]),
            is(done(), text(3, "Tom", &[])),
        ];
        here.sentences
            .push(instead_of(&[4], sentence(5, "I bring the plants.")));
        here.remembered = Some("The user takes the train.");
        let all = [
            "[remembered] The user takes the train.",
            "[in front] Mail",
            "[list] 1 open the mail: done",
            "[list] 2 to Ana: \"I arrive at five.\"",
            "[list] 3 to Tom: done",
            "[answered] s1: Open the mail.",
            "[answered] s2: Tell Ana that",
            "[answered] s3, goes on with s2: I arrive at five.",
            "s5: I bring the plants.",
        ];
        assert_eq!(here.asks(true), all.join("\n"));
        assert_eq!((here.told.sentences(), here.next(false)), (1, None));
        // Nobody asks it only because it forgot.
        here.told.answered();
        assert_eq!(here.next(true), None);
    }

    #[test]
    fn a_line_that_was_not_taken_and_the_end_are_reasons_to_ask() {
        let mut here = Here::after_the_first();
        here.refused = vec![
            "ADD 1 \"On\nFriday.\": they did not say \"Friday\"".into(),
            "9: there is no 9".into(),
        ];
        assert_eq!(
            here.asks(false),
            "[not taken] ADD 1 \"On Friday.\": they did not say \"Friday\"\n[not taken] 9: there is no 9"
        );
        assert_eq!(here.told.sentences(), 0);
        here.refused.clear();
        assert_eq!(here.next(false), None);
        here.finished = true;
        assert_eq!(here.asks(false), "[finished]");
        here.sentences.push(sentence(2, "That is all."));
        assert_eq!(here.asks(false), "s2: That is all.\n[finished]");
    }

    #[test]
    fn what_they_want_remembered_comes_first_and_only_when_it_is_another() {
        let mut here = Here::after_the_first();
        here.told.answered();
        let (one, two) = ("They wanted this kept:\n- a", "They wanted this kept:\n- a\n- b");
        for (now, forgot, told) in [
            (Some(one), false, Some("[remembered] They wanted this kept:\n- a")),
            (Some(one), false, None),
            (Some(two), false, Some("[remembered] They wanted this kept:\n- a\n- b")),
            (None, false, Some("[remembered] nothing any more")),
            (None, false, None),
            (Some(one), false, Some("[remembered] They wanted this kept:\n- a")),
            // This one never heard of any.
            (None, true, None),
        ] {
            here.remembered = now;
            here.finished = false;
            assert_eq!(here.next(forgot), None, "it is no reason to ask");
            here.finished = true;
            let asked = here.asks(forgot);
            let rest = told.map_or(String::new(), |told| format!("{told}\n"));
            assert!(asked.starts_with(&rest), "{asked}");
            assert_eq!(asked.contains("[remembered]"), told.is_some(), "{asked}");
        }
    }

    /// The instructions and this file say the same.
    #[test]
    fn every_word_in_brackets_is_explained_and_none_other() {
        fn in_brackets(text: &str) -> BTreeSet<&str> {
            let parts = text.split('[').skip(1);
            parts
                .filter_map(|part| part.split_once(']'))
                .map(|(word, _)| word)
                .collect()
        }
        let mut here = Here::after_the_first();
        here.told.answered();
        here.sentences.push(sentence(2, "Hm."));
        here.remembered = Some("The user takes the train.");
        here.entries = vec![entry(1, "open the mail")];
        here.refused = vec!["9: there is no 9".into()];
        let mut asked = here.asks(true);
        here.sentences.push(instead_of(&[2], sentence(3, "")));
        here.finished = true;
        asked += &here.asks(false);

        let mut explained = in_brackets(INSTRUCTIONS);
        assert!(explained.remove("brackets"));
        assert_eq!(in_brackets(&asked), explained);
    }
}
