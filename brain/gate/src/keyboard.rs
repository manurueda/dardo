//! What the lines that ran left behind for the ones after them.

use std::cell::RefCell;
use std::collections::BTreeSet;

use dardo_lines::{Command, Element, Hold, Verb};

use crate::asked_for::AskedFor;
use crate::dictated::Text;
use crate::draft::Draft;
use crate::early::Ran;
use crate::keys::Held;
use crate::rules::Rules;
use crate::typed_line::TypedLine;
use crate::verdict::Verdict;

/// The keys and buttons the lines of a session hold down, what they typed
/// since the last Return, and which of them ran before the user had finished.
/// One per session, shared by the gates of its tasks.
#[derive(Debug, Default)]
pub struct Keyboard {
    held: RefCell<BTreeSet<Hold>>,
    typed: RefCell<TypedLine>,
    /// The same in a text that they keep, such as a script in an editor: that is on no line of a terminal.
    kept: RefCell<TypedLine>,
    /// What was written there last that destroys what it names.
    script: RefCell<Option<Script>>,
    draft: RefCell<Draft>,
    begun: RefCell<Begun>,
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
        let before = self.script(&asked);
        let lines = before.map_or(lines.clone(), |before| format!("{before} … {lines}"));
        *self.script.borrow_mut() = Some(Script { asked, lines });
    }

    /// Those that were written for this same request, whatever they have said to it since.
    pub(crate) fn script(&self, asked: &AskedFor) -> Option<String> {
        let is_the_same = |then: &AskedFor| then.program() == asked.program() && asked.said().starts_with(then.said());
        let script = self.script.borrow();
        let script = script.as_ref().filter(|script| is_the_same(&script.asked));
        script.map(|script| script.lines.clone())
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

    /// Something is written, and it has not gone out.
    pub(crate) fn has_a_draft(&self) -> bool {
        self.draft.borrow().waits
    }

    /// The line that was to send what is written did not.
    pub(crate) fn keep_draft(&self) {
        self.draft.borrow_mut().waits = true;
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
        let script = |said: &str| keyboard.script(&AskedFor::in_words(said));
        assert_eq!(script("write it"), None);
        keyboard.writes_script(AskedFor::in_words("write it"), "rm -rf old".into());
        for (said, lines) in [
            ("write it", Some("rm -rf old")),
            ("write it\nand run it", Some("rm -rf old")),
            ("run my script", None),
        ] {
            assert_eq!(script(said).as_deref(), lines, "{said}");
        }
        keyboard.writes_script(AskedFor::in_words("write it\nand another"), "rm -rf new".into());
        assert_eq!(
            script("write it\nand another").as_deref(),
            Some("rm -rf old … rm -rf new")
        );
        keyboard.writes_script(AskedFor::in_words("write the next one"), "rm -rf next".into());
        assert_eq!(script("write the next one").as_deref(), Some("rm -rf next"));
    }
}
