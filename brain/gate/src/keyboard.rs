//! What the lines that ran left behind for the ones after them.

use std::cell::{Ref, RefCell};
use std::collections::BTreeSet;

use dardo_lines::{Command, Element, Hold, Verb};

use crate::asked_for::AskedFor;
use crate::deny::Left;
use crate::dictated::Text;
use crate::draft::Draft;
use crate::early::Ran;
use crate::fields::is_terminal;
use crate::keys::Held;
use crate::rules::Rules;
use crate::typed_line::TypedLine;
use crate::unseen::Stands;
use crate::verdict::Verdict;
use crate::went::{Ways, Went};

/// The keys and buttons the lines of a session hold down, what they typed
/// since the last Return, and which of them ran before the user had finished.
/// One per session, shared by the gates of its tasks.
#[derive(Debug, Default)]
pub struct Keyboard {
    held: RefCell<BTreeSet<Hold>>,
    typed: RefCell<TypedLine>,
    /// The same in a text that they keep, such as a script in an editor: that is on no line of a terminal.
    kept: RefCell<TypedLine>,
    /// What was written there that destroys what it names. Each has had their yes.
    scripts: RefCell<Vec<Script>>,
    /// What the lines have set and written that a terminal ran.
    left: RefCell<Left>,
    draft: RefCell<Draft>,
    begun: RefCell<Begun>,
    ways: Ways,
}

/// Commands in a text that they keep. They run once somebody runs that.
#[derive(Debug)]
struct Script {
    /// What they asked for when it was written.
    asked: AskedFor,
    /// Those that destroy something, as their question had them.
    lines: String,
}

/// What ran before the end of one order.
#[derive(Debug, Default)]
struct Begun {
    order: u32,
    ran: Vec<Ran>,
}

impl Keyboard {
    pub(crate) fn held(&self) -> BTreeSet<Hold> {
        self.held.borrow().clone()
    }

    pub fn restore_held(&self, held: BTreeSet<Hold>) {
        *self.held.borrow_mut() = held;
    }

    /// The line runs: what it holds and lets go.
    pub(crate) fn press(&self, cmd: &Command) {
        let mut held = self.held.borrow_mut();
        match &cmd.verb {
            Verb::Hold(what) => drop(held.insert(*what)),
            Verb::Release(Some(what)) => drop(held.remove(what)),
            Verb::Release(None) => held.clear(),
            _ => {}
        }
    }

    /// What the rules say about the whole line typed so far, when `cmd` runs
    /// it.
    pub(crate) fn check_typed(&self, cmd: &Command, held: &Held, rules: &Rules, is_kept: bool) -> Option<Verdict> {
        self.line(is_kept).borrow().check(cmd, held, rules, is_kept)
    }

    /// `is_kept`: of the text that they keep, where nothing runs it.
    fn line(&self, is_kept: bool) -> &RefCell<TypedLine> {
        if is_kept { &self.kept } else { &self.typed }
    }

    /// Commands that destroy are in a text that they keep, for whoever asked for this. `lines`: those commands.
    pub(crate) fn writes_script(&self, asked: AskedFor, lines: String) {
        self.scripts.borrow_mut().push(Script { asked, lines });
    }

    /// All that were written for this same request. A job can be at work on it while another one writes some, too.
    pub(crate) fn script(&self, asked: &AskedFor) -> Option<String> {
        let scripts = self.scripts.borrow();
        let written = scripts.iter().filter(|script| asked.is_still(&script.asked));
        let lines: Vec<&str> = written.map(|script| &*script.lines).collect();
        (!lines.is_empty()).then(|| lines.join(" … "))
    }

    /// Whether there are some, so that nothing may begin that could run them without a yes.
    pub fn has_script(&self, asked: &AskedFor) -> bool {
        self.script(asked).is_some()
    }

    /// The whole line typed so far, when `cmd` runs it.
    pub(crate) fn run_by(&self, cmd: &Command, held: &Held, is_kept: bool) -> Option<String> {
        self.line(is_kept).borrow().run_by(cmd, held)
    }

    /// The same without what may be in another field.
    pub(crate) fn run_here(&self, cmd: &Command, held: &Held) -> Option<String> {
        self.typed.borrow().run_here(cmd, held)
    }

    /// Whether `cmd` may send what is written. `on`: what it acts on.
    pub(crate) fn check_draft(&self, cmd: &Command, on: Option<&Element>) -> Option<Verdict> {
        self.draft.borrow().check(cmd, on)
    }

    /// Whether `cmd`, which sends, has to leave what is written. `text`: what
    /// becomes of that.
    pub(crate) fn keeps_draft(&self, cmd: &Command, on: Option<&Element>, held: &Held, text: &Text) -> bool {
        self.draft.borrow().stays(cmd, on, held, text)
    }

    /// Whether `cmd`, which sends, is there to send what is written.
    pub(crate) fn sends_draft(&self, cmd: &Command, held: &Held) -> bool {
        self.draft.borrow().goes(cmd, held)
    }

    /// What the lines that a terminal ran have left behind for the next one.
    pub(crate) fn left(&self) -> Ref<'_, Left> {
        self.left.borrow()
    }

    /// Something is written, and it has not gone out.
    pub(crate) fn has_a_draft(&self) -> bool {
        self.draft.borrow().waits
    }

    /// What the lines typed in this app and nobody sent. `None`: something else stands there, too, or nothing.
    pub(crate) fn message(&self, app: &str) -> Option<String> {
        let draft = self.draft.borrow();
        let words = draft.words.as_ref().filter(|(there, _)| draft.waits && there == app);
        words.map(|(_, words)| words.clone())
    }

    /// Whether a picture of their screen goes out with what is sent there.
    pub(crate) fn shows_the_screen(&self, on: Option<&Element>) -> bool {
        self.draft.borrow().shows_the_screen(on)
    }

    /// What of it could go out by a button that nobody can name.
    pub(crate) fn stands(&self) -> Stands {
        self.draft.borrow().stands
    }

    /// How far the lines of this request went from where it began.
    pub(crate) fn went(&self, asked: &AskedFor) -> Went {
        self.ways.of(asked)
    }

    /// The line runs. `on`: what it acts on. After `press`.
    pub(crate) fn follow_way(&self, asked: &AskedFor, cmd: &Command, on: Option<&Element>, held: &Held) {
        self.ways.follow(asked, Went::by(cmd, on, held));
    }

    /// The line that was to send what is written did not.
    pub(crate) fn keep_draft(&self) {
        let mut draft = self.draft.borrow_mut();
        (draft.waits, draft.stands) = (true, Stands::Message);
    }

    /// The line runs: what it types, into what, whether it sent something as the
    /// user wants, and what becomes of a text. After `press`.
    /// `is_kept`: it lands in a text that they keep.
    pub(crate) fn follow_typed(
        &self,
        cmd: &Command,
        on: Option<&Element>,
        held: &Held,
        sent: bool,
        text: &Text,
        is_kept: bool,
    ) {
        // What goes to the keys goes to one of the two. A click may lead from one to the other.
        let has_the_keys = cmd.typed().is_some() || !cmd.keys().is_empty();
        if let Some(line) = self
            .run_by(cmd, held, false)
            .filter(|_| !is_kept && on.is_none_or(is_terminal))
        {
            self.left.borrow_mut().follow(&line);
        }
        self.line(is_kept).borrow_mut().follow(cmd, held);
        if !has_the_keys {
            self.line(!is_kept).borrow_mut().follow(cmd, held);
        }
        self.draft.borrow_mut().follow(cmd, on, held, sent, text);
    }

    /// The line runs, and the user still talks: two that do no harm can be one that does.
    /// What ran for another order counts no longer.
    pub(crate) fn ran_early(&self, order: u32, ran: Ran) {
        let mut begun = self.begun.borrow_mut();
        if begun.order != order {
            *begun = Begun { order, ran: vec![] };
        }
        begun.ran.push(ran);
    }

    /// What ran for this order before its end, one after the other. Whoever asks about another
    /// one takes nothing from it.
    pub fn early(&self, order: u32) -> Vec<Ran> {
        let begun = self.begun.borrow();
        match begun.order == order {
            true => begun.ran.clone(),
            false => vec![],
        }
    }
}

#[cfg(test)]
impl Keyboard {
    pub(crate) fn holding(held: BTreeSet<Hold>, typed: &str, overflow: bool) -> Keyboard {
        let typed = TypedLine {
            text: typed.to_owned(),
            overflow,
            here: 0,
        };
        Keyboard {
            held: held.into(),
            typed: typed.into(),
            ..Keyboard::default()
        }
    }

    pub(crate) fn typed(&self) -> (String, bool) {
        let typed = self.typed.borrow();
        (typed.text.clone(), typed.overflow)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::line;

    #[test]
    fn a_key_is_held_until_a_line_lets_it_go() {
        let keyboard = Keyboard::default();
        for (text, held) in [
            ("hold cmd", vec!["cmd"]),
            ("hold mouse", vec!["cmd", "mouse"]),
            ("press shift+a", vec!["cmd", "mouse"]),
            ("release cmd", vec!["mouse"]),
            ("hold rightshift", vec!["rightshift", "mouse"]),
            // Another button than the one that is down.
            ("release mouse right", vec!["rightshift", "mouse"]),
            ("release all", vec![]),
        ] {
            keyboard.press(&line(text));
            let names: Vec<&str> = keyboard.held().into_iter().map(Hold::name).collect();
            assert_eq!(names, held, "{text}");
        }
    }

    /// What they ask for later is an order of its own, also when it is to run that file.
    #[test]
    fn a_script_is_of_the_request_that_it_was_written_for() {
        let keyboard = Keyboard::default();
        for (said, lines) in [
            ("write it", "rm -rf old"),
            ("write another", "rm -rf other"),
            ("write it\nand one more", "rm -rf new"),
        ] {
            keyboard.writes_script(AskedFor::in_words(said), lines.into());
        }
        for (said, lines) in [
            ("write it", Some("rm -rf old")),
            ("write it\nand run it", Some("rm -rf old")),
            ("write it\nand one more", Some("rm -rf old … rm -rf new")),
            ("write another", Some("rm -rf other")),
            ("run my script", None),
        ] {
            assert_eq!(keyboard.script(&AskedFor::in_words(said)).as_deref(), lines, "{said}");
        }
    }

    /// Their words can be the line, or those of a program. The server forgets the first ones of a long request, and nobody
    /// has said any to a job that goes by itself.
    #[test]
    fn a_request_is_known_by_its_number_where_it_has_no_words() {
        let is_still = |then: &AskedFor, now: &AskedFor| {
            let keyboard = Keyboard::default();
            keyboard.writes_script(then.clone(), "rm -rf old".into());
            keyboard.has_script(now)
        };
        let they = AskedFor::in_words;
        let program = |said: &str| AskedFor::by_a_program("Claude Code").in_its_words(said);
        for (then, now, is_the_same) in [
            (AskedFor::this_text(), AskedFor::this_line(), false),
            (AskedFor::this_text(), they("open Notes"), false),
            (program("write it"), program("write it"), true),
            (program("write it"), program("open Notes"), false),
            (program("write it"), they("write it"), false),
        ] {
            assert_eq!(is_still(&then, &now), is_the_same, "{then:?} {now:?}");
        }
        for (then, now) in [
            (they("write it"), they("and a line below it")),
            (AskedFor::by_itself(), AskedFor::by_itself()),
            (they("write it"), AskedFor::by_itself().looked_at(AskedFor::by_itself())),
        ] {
            let then = then.of_request(Some(3));
            for (request, is_the_same) in [(Some(3), true), (Some(4), false), (None, false)] {
                let now = now.clone().of_request(request);
                assert_eq!(is_still(&then, &now), is_the_same, "{request:?} {now:?}");
                assert_eq!(is_still(&then, &now.before_a_look()), is_the_same, "{request:?}");
            }
        }
    }
}
