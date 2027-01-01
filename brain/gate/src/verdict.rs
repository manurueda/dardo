//! What the gate says about one line.

use std::sync::Arc;

use dardo_lines::{Command, Element, quote};
use dardo_protocol::NotDone;

use crate::dont::Unwanted;
use crate::early::Why;
use crate::effect::{Effect, Effects};
use crate::fields::{is_search, is_terminal};
use crate::one_yes::is_send;
use crate::question::short;

const NAME_CHARS: usize = 60;

/// From the loosest to the strictest.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Action {
    Allow,
    /// Ask the user first.
    Confirm,
    Deny,
}

impl Action {
    pub fn as_str(self) -> &'static str {
        match self {
            Action::Allow => "allow",
            Action::Confirm => "confirm",
            Action::Deny => "deny",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Verdict {
    pub action: Action,
    /// Why, in words for the user and the model. Empty for a plain allow.
    pub reason: String,
    /// 0 to 1, when something usable judged it.
    pub risk: Option<f64>,
    /// What judged it, for logs. Empty when only a rule did.
    pub backend: String,
    /// Allowed without asking the decider: the client must refuse the line
    /// when the field does not take keyboard focus (`ax_focus_failed`).
    pub fast: bool,
    /// The element the line acts on, if anybody knows, and of two the one
    /// that made it ask.
    pub target: Option<Arc<Element>>,
    /// What stands on something that [its app does not name](Element::is_boxed), when that does not say what it does:
    /// "Go on". Whoever reads of it hears that, and to the rules it has no name: `target` is `None`.
    pub reads: Option<Arc<Element>>,
    /// It acts in a window of Dardo itself, and that was checked.
    pub own: bool,
    /// All that it lands on is a text that they keep, such as a script in an editor. Nothing runs there what it types.
    pub kept: bool,
    /// It may run a script that was written for this request, with these commands in it that destroy something.
    pub may_run: Option<String>,
    /// Of one that asks: what the user has to have asked for, so that it runs
    /// without a question. `None`: nothing they said is enough.
    pub does: Option<Effects>,
    /// Of one that asks: it does not go by itself, because it hides what it does.
    pub needs_yes: bool,
    /// It is the Return behind a text that they said yes to.
    pub has_its_yes: bool,
    /// No money can go out by it, whatever they said of that.
    pub pays_nothing: bool,
    /// Nobody else hears of it, so "don't publish it yet" is not about this one.
    pub tells_nobody: bool,
    /// It goes to the program in a terminal whose box takes it, as somebody has seen: a list is no command there.
    pub is_in_a_box: bool,
    /// All that it does is to send their own words to an AI, in a chat that nobody else reads.
    pub is_for_an_ai: bool,
    /// It runs a command that they said not to run.
    pub unwanted: Option<Unwanted>,
    /// They were asked or told what it does, and it may run.
    pub let_go: bool,
    /// They were asked or told that money goes out by it.
    pub pays: bool,
    /// The sum that they let go, when it was known. Of one that is checked again because it costs
    /// something else by now, it is the one before.
    pub sum: Option<String>,
    /// So often it cost something else than they were told, by the time it was to run.
    pub moved: u32,
    /// Of one that is denied: what it would have pressed went away while it waited for
    /// them.
    pub gone: bool,
    /// It is there to send what is written, and that has to leave its field.
    pub sends: bool,
    /// Its name says that it sends, or the same press would if nobody could name it. Of what
    /// [its app does not call a button](Element::is_boxed), also when nobody knows all that it does.
    pub may_send: bool,
    /// What they said to the question, when it was neither a yes nor a no.
    pub instead: Option<String>,
    /// Of one that is denied: they asked for less than that. Only the model hears
    /// of it, and goes on without it.
    pub unasked: bool,
    /// While they still talk: all that it lands on now, as somebody has just looked. Empty:
    /// nobody knows.
    pub lands_on: Vec<Arc<Element>>,
    /// It lets go of what an earlier line holds down. That waits for nobody.
    pub lets_go: bool,
    /// Of one that is denied: they still talk, and it cannot be taken back in this way. It is
    /// no refusal: whoever wrote it tries it again when they have finished.
    pub waits: Option<Why>,
    /// They still talk, and it runs all the same, since it can be taken back. Of every other one that
    /// runs they had finished when it was judged.
    pub is_early: bool,
    /// It was [in doubt](crate::AskedFor::in_doubt) when this was said.
    pub was_in_doubt: bool,
}

impl Verdict {
    /// Money may go out by it, as far as anybody can tell.
    pub fn may_pay(&self) -> bool {
        let pays = |does: &Effects| does.contains(&Effect::Pays);
        self.action == Action::Confirm && self.does.as_ref().is_none_or(pays)
    }

    /// It sends something, as far as anybody can tell.
    pub(crate) fn does_send(&self) -> bool {
        self.may_send || self.does.as_ref().is_some_and(|does| does.contains(&Effect::Sends))
    }

    /// The same, and somebody gets it: nobody does in a search or a terminal.
    pub fn sends_to_somebody(&self) -> bool {
        let is_theirs_alone = |on: &Element| is_search(on) || is_terminal(on);
        self.does_send() && !self.target.as_deref().is_some_and(is_theirs_alone)
    }

    /// Once this line has run, "sent" can be true: somebody gets it, or a program in a terminal does, or nobody knows
    /// what has the keys.
    pub fn may_have_sent(&self, cmd: &Command) -> bool {
        let is_for_a_program = || self.target.as_deref().is_none_or(is_terminal);
        self.sends || self.sends_to_somebody() || cmd.presses_return() && is_for_a_program()
    }

    /// What nobody can take back once this line has run, as far as anybody knows. Nobody gets what one looks for.
    pub fn for_good(&self) -> Effects {
        let is_looked_for = || self.known().is_some_and(is_search);
        let deletes = |does: &Effects| does.contains(&Effect::Deletes);
        let all = [
            (Effect::Sends, self.sends || self.does_send() && !is_looked_for()),
            (Effect::Deletes, self.does.as_ref().is_some_and(deletes)),
            (Effect::Pays, self.pays),
        ];
        all.into_iter()
            .filter_map(|(effect, is_it)| is_it.then_some(effect))
            .collect()
    }

    /// One message goes out by it: what is written, or something without words, as a photo.
    /// Then the button is called just "Send". A row that says "send me that" opens a chat.
    pub fn is_a_message(&self) -> bool {
        let on = self.target.as_deref().filter(|_| self.does_send());
        self.sends || on.is_some_and(is_send)
    }

    /// The gravest of what it does, for a line that waits because of that.
    pub(crate) fn gravest(&self) -> Why {
        let Some(does) = self.does.as_ref().filter(|does| !does.is_empty()) else {
            return Why::Unknown;
        };
        let from_the_gravest = [
            (Effect::Pays, Why::Pays),
            (Effect::Sends, Why::Sends),
            (Effect::Deletes, Why::Deletes),
            (Effect::SignsIn, Why::SignsIn),
            (Effect::Closes, Why::Closes),
        ];
        let first = from_the_gravest.into_iter().find(|(effect, _)| does.contains(effect));
        first.map_or(Why::Changes, |(_, why)| why)
    }

    fn new(action: Action, reason: impl Into<String>) -> Verdict {
        Verdict {
            action,
            reason: reason.into(),
            risk: None,
            backend: String::new(),
            fast: false,
            target: None,
            reads: None,
            own: false,
            kept: false,
            may_run: None,
            does: None,
            needs_yes: false,
            has_its_yes: false,
            pays_nothing: false,
            tells_nobody: false,
            is_in_a_box: false,
            is_for_an_ai: false,
            unwanted: None,
            let_go: false,
            pays: false,
            sum: None,
            moved: 0,
            gone: false,
            sends: false,
            may_send: false,
            instead: None,
            unasked: false,
            lands_on: vec![],
            lets_go: false,
            waits: None,
            is_early: false,
            was_in_doubt: false,
        }
    }

    pub fn allow(reason: impl Into<String>) -> Verdict {
        Verdict::new(Action::Allow, reason)
    }

    pub fn confirm(reason: impl Into<String>) -> Verdict {
        Verdict::new(Action::Confirm, reason)
    }

    pub fn deny(reason: impl Into<String>) -> Verdict {
        Verdict::new(Action::Deny, reason)
    }

    /// It asks because of this.
    pub(crate) fn doing(self, does: impl IntoIterator<Item = Effect>) -> Verdict {
        Verdict {
            does: Some(does.into_iter().collect()),
            ..self
        }
    }

    pub(crate) fn needing_yes(self) -> Verdict {
        Verdict {
            needs_yes: true,
            ..self
        }
    }

    /// It does not run, and nobody is asked. `why`: for the model.
    pub(crate) fn unasked(self, why: &str) -> Verdict {
        Verdict {
            action: Action::Deny,
            reason: why.into(),
            unasked: true,
            ..self
        }
    }

    /// Nothing is there that it could send.
    pub(crate) fn sending_nothing(mut self) -> Verdict {
        if let Some(does) = &mut self.does {
            does.remove(&Effect::Sends);
        }
        self.may_send = false;
        self
    }

    /// They still talk, and it does not run before they have finished. Whatever it was until
    /// now, it is no refusal.
    pub(crate) fn waiting(self, why: Why) -> Verdict {
        Verdict {
            action: Action::Deny,
            reason: NotDone::OnlyAfterTheEnd.saying(why.as_str()),
            unasked: false,
            waits: Some(why),
            ..self
        }
    }

    /// It asks no more. `why`: after the reason that it had to.
    pub(crate) fn let_through(self, why: &str) -> Verdict {
        Verdict {
            action: Action::Allow,
            reason: self.reason + why,
            ..self
        }
    }

    /// What the line acts on, where its app says itself what that is: only of that is a name a reason to ask less. See
    /// [`Element::is_boxed`].
    pub(crate) fn known(&self) -> Option<&Element> {
        self.target.as_deref().filter(|on| !on.is_boxed)
    }

    /// What the line acts on, for whoever reads of it.
    pub fn shown(&self) -> Option<&Element> {
        self.target.as_deref().or(self.reads.as_deref())
    }

    /// The app's name for what the line acts on, in quotes: `"Send"`.
    pub fn on(&self) -> Option<String> {
        self.shown().map(name)
    }

    /// `other` when it is stricter, with what judged this one. When both ask,
    /// it is about what each of them is about. When nobody knows what one of them
    /// does, all that stays known is that money may go out by the other.
    pub(crate) fn or_stricter(self, other: Option<Verdict>) -> Verdict {
        match other {
            Some(other) if other.action > self.action => Verdict {
                action: other.action,
                reason: other.reason,
                does: other.does,
                needs_yes: other.needs_yes,
                fast: false,
                ..self
            },
            Some(other) if other.action == self.action => Verdict {
                does: match (self.does, other.does) {
                    (Some(one), Some(more)) => Some(&one | &more),
                    (one, more) => one.or(more).filter(|does| does.contains(&Effect::Pays)),
                },
                needs_yes: self.needs_yes || other.needs_yes,
                ..self
            },
            _ => self,
        }
    }
}

/// `"OK" in "Delete Report 12?"`. One without a name by its kind.
fn name(element: &Element) -> String {
    let short = |text: &str| quote(&short(text, NAME_CHARS));
    let name = match element.name() {
        "" => format!("the {}", element.describe()),
        name => short(name),
    };
    match element.dialog.as_str() {
        "" => name,
        dialog => format!("{name} in {}", short(dialog)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_rule_only_makes_a_verdict_stricter() {
        let scored = Verdict {
            risk: Some(0.2),
            backend: "vendor:model".into(),
            fast: true,
            ..Verdict::allow("low")
        };
        let asks = scored.clone().or_stricter(Some(Verdict::confirm("sends")));
        assert_eq!(
            (asks.action, asks.reason.as_str(), asks.fast),
            (Action::Confirm, "sends", false)
        );
        assert_eq!((asks.risk, asks.backend.as_str()), (Some(0.2), "vendor:model"));
        for other in [None, Some(Verdict::allow("rule"))] {
            assert_eq!(scored.clone().or_stricter(other), scored);
        }
        let denied = Verdict::deny("never").or_stricter(Some(Verdict::confirm("sends")));
        assert_eq!(denied, Verdict::deny("never"));
    }

    #[test]
    fn a_message_goes_out_with_or_without_words() {
        use crate::testing::element;
        let of = |name: &str, does: &[Effect]| Verdict {
            target: Some(element("AXButton", name).into()),
            ..Verdict::allow("").doing(does.iter().copied())
        };
        for (verdict, is_one) in [
            (of("Send", &[Effect::Sends]), true),
            (of("Enviar (⌘↩)", &[Effect::Sends]), true),
            (of("Nora: can you send me that?", &[Effect::Sends]), false),
            (of("Delete", &[Effect::Deletes]), false),
            (Verdict::allow(""), false),
        ] {
            assert_eq!(verdict.is_a_message(), is_one, "{verdict:?}");
            let writes = Verdict { sends: true, ..verdict };
            assert!(writes.is_a_message());
        }
    }

    #[test]
    fn what_goes_out_or_away_is_for_good() {
        use crate::testing::element;
        for (role, name, does, for_good) in [
            ("AXButton", "Send", Effect::Sends, true),
            ("AXButton", "Publish", Effect::Sends, true),
            ("AXButton", "Delete", Effect::Deletes, true),
            ("AXSearchField", "Search", Effect::Sends, false),
            ("AXButton", "Close", Effect::Closes, false),
        ] {
            let verdict = Verdict {
                target: Some(element(role, name).into()),
                ..Verdict::allow("").doing([does])
            };
            let those: Vec<Effect> = verdict.for_good().into_iter().collect();
            assert_eq!(
                those,
                for_good.then_some(does).into_iter().collect::<Vec<_>>(),
                "{name}"
            );
        }
        let pays = Verdict {
            pays: true,
            ..Verdict::allow("")
        };
        assert_eq!(pays.for_good(), [Effect::Pays].into());
    }

    #[test]
    fn a_return_can_have_sent_something_but_in_a_search() {
        use crate::testing::element;

        let on = |field: Option<Element>, does: &[Effect]| Verdict {
            target: field.map(Arc::new),
            ..Verdict::allow("").doing(does.iter().copied())
        };
        let terminal = Element {
            app: "com.apple.Terminal".into(),
            ..element("AXTextArea", "shell")
        };
        for (line, verdict, sent) in [
            (
                "press enter",
                on(Some(element("AXTextArea", "Message")), &[Effect::Sends]),
                true,
            ),
            (
                "click 5 5",
                on(Some(element("AXButton", "Send")), &[Effect::Sends]),
                true,
            ),
            ("press enter", on(Some(terminal.clone()), &[]), true),
            ("press enter", on(None, &[]), true),
            (
                "press enter",
                on(Some(element("AXSearchField", "Search")), &[Effect::Sends]),
                false,
            ),
            ("press enter", on(Some(element("AXTextField", "Address")), &[]), false),
            ("type \"I am late\"", on(Some(terminal), &[]), false),
            ("click 5 5", on(None, &[]), false),
        ] {
            let cmd = dardo_lines::testing::line(line);
            assert_eq!(verdict.may_have_sent(&cmd), sent, "{line}: {verdict:?}");
        }
    }

    /// The planner says where it lands before the rules have had their say.
    #[test]
    fn where_it_lands_and_that_it_lets_go_stay_with_a_verdict() {
        let there = vec![Arc::new(crate::testing::element("AXTextArea", "Note"))];
        let verdict = || Verdict {
            lands_on: there.clone(),
            lets_go: true,
            ..Verdict::allow("")
        };
        for made in [
            verdict().or_stricter(Some(Verdict::deny("never"))),
            verdict().or_stricter(Some(Verdict::allow("rule"))),
            verdict().or_stricter(None),
            verdict().doing([Effect::Sends]).needing_yes().let_through(""),
            verdict().unasked("they did not ask for it"),
            verdict().waiting(Why::Unknown),
        ] {
            assert!(made.lands_on == there && made.lets_go, "{made:?}");
        }
        let waits = Verdict::allow("").unasked("not that").waiting(Why::Sends);
        let stricter = waits.clone().or_stricter(Some(Verdict::confirm("closes")));
        assert_eq!(stricter, waits);
        assert_eq!(
            (waits.action, &*waits.reason, waits.waits, waits.unasked),
            (Action::Deny, "only_after_the_end: sends", Some(Why::Sends), false)
        );
    }

    #[test]
    fn a_line_waits_because_of_the_gravest_that_it_does() {
        use Effect::{Closes, Deletes, Itself, Leaves, Pays, Sends, SignsIn};
        for (does, why) in [
            (&[Closes, SignsIn, Deletes, Sends, Pays][..], Why::Pays),
            (&[Closes, SignsIn, Deletes, Sends], Why::Sends),
            (&[Closes, SignsIn, Deletes], Why::Deletes),
            (&[Closes, SignsIn], Why::SignsIn),
            (&[Leaves, Closes], Why::Closes),
            (&[Leaves, Itself], Why::Changes),
            (&[], Why::Unknown),
        ] {
            let asks = Verdict::confirm("").doing(does.iter().copied());
            assert_eq!(asks.gravest(), why, "{does:?}");
        }
        assert_eq!(Verdict::confirm("no usable risk score").gravest(), Why::Unknown);
    }

    #[test]
    fn two_that_ask_are_about_both() {
        use Effect::{Closes, Pays, Sends};
        let sends = || Verdict::confirm("sends").doing([Sends]);
        let both = sends().or_stricter(Some(Verdict::confirm("closes").doing([Closes])));
        assert_eq!(both, Verdict::confirm("sends").doing([Sends, Closes]));
        let one = Verdict::allow("").or_stricter(Some(sends()));
        assert_eq!(one, sends());
        // Nothing that anybody says is enough for the other.
        let never = sends().or_stricter(Some(Verdict::confirm("starts another agent")));
        assert_eq!(never, Verdict::confirm("sends"));
        let (pays, risky) = (|| Verdict::confirm("").doing([Pays]), || Verdict::confirm(""));
        assert_eq!(pays().or_stricter(Some(risky())), pays());
        assert_eq!(risky().or_stricter(Some(pays())), pays());
    }
}
