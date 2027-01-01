//! The safety gate of one task: which lines run, which ask the user first and
//! which never run.

mod agreed;
mod money;
mod own_ai;

use std::cell::RefCell;
use std::collections::BTreeSet;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use dardo_kernel::config::{RiskCheck, split_spec};
use dardo_kernel::{Decider, Frame, Platform};
use dardo_lines::apps::is_terminal_by_name;
use dardo_lines::keys::{has_line_break, unside};
use dardo_lines::repeating::Repeating;
use dardo_lines::{Command, Element, Hold, Page, Verb};
use dardo_protocol::{NotDone, Payment};
use dardo_text::tongue::Tongue;
use futures_util::future::{LocalBoxFuture, join, join_all, ready};

use crate::asked_for::{AskedFor, MAY_BE_A_NO, Objection};
use crate::deny::spells_command;
use crate::draft::{may_send, writes};
use crate::earlier::Came;
use crate::early::{self, Early, Ran, Seen, Way, Why};
use crate::effect::{Effect, Effects};
use crate::fields::{are_quiet, is_password, is_search, is_terminal, keep_a_text, takes_text};
use crate::harmless::is_harmless;
use crate::hidden::Hidden;
use crate::keyboard::Keyboard;
use crate::keys::{Held, MODIFIER_KEYS, is_focus_key, reported_name};
use crate::misread::Meant;
use crate::one_yes::{says_it_does, says_nothing};
use crate::payment::paid_by;
use crate::removes::removes;
use crate::reply::Reply;
use crate::rules::Rules;
use crate::runs_it::{Place, may_run_it};
use crate::said_no::{NOBODY_ANSWERED, NOT_CONFIRMED, STOPPED};
use crate::shop::is_the_same_shop;
use crate::still::is_still;
use crate::typed_line::is_a_sentence;
use crate::unseen::{Stands, is_unseen, may_go_out};
use crate::verdict::{Action, Verdict};
use crate::words::names_a_password;
use crate::{fast_path, floor, own, person, question, risk, stays};

/// Why what they dictated is not sent, for the model.
const LEAVE_IT: &str = "they asked you to write it, not to send it: leave it in its field, and ask nothing";
const TYPE_IT: &str = "they asked you to write it, not to send it: type it without the line break at the end";
const NOBODY_CAN_SAY: &str = "nobody can say what it presses";
/// Of a place whose app is silent.
const NO_ANSWER: &str = "the app did not say what it presses";
const MAY_SEND: &str = "nobody can say where it goes, and something is written";
const DELETES: &str = "runs a command that deletes";
const UNWANTED: &str = "does what they said not to do";
const MAY_RUN_IT: &str = "may run the script it has written, which destroys something";
/// The same, and a text or an open message is there.
const MAY_GO_OUT: &str = "nobody can say what it presses, and something is there that may go out by it";
/// They turned off that it sends by itself.
const ASKS_TO_SEND: &str = "the user wants to be asked before anything is sent";
/// So often a payment that they only hear of may cost something else than they heard, and still go by itself. A price that
/// goes on like that would be let go by whoever looks away.
const MAY_MOVE: u32 = 1;
/// What a line hears that waited for the end of what they say, while they went on with their own work.
const AT_THEIRS: &str = "the user was at something else while this waited, so nothing was typed or pressed. Look first, \
                         go back to where it belongs and write it again";
/// Why what they have not said to the end waits for a yes.
const MAY_GO_ON: &str = "the user may not have said all of it";
/// What they dictate goes out so long after they seem to have finished: many a one goes on behind a whole sentence. Of 513
/// messages 220 went out too early without this, and 92 with it (measured).
const GOES_ON_WITHIN: Duration = Duration::from_secs(3);
/// The same of one who has [looked for a word](Looked) (measured).
const FINDS_IT_WITHIN: Duration = Duration::from_secs(9);
/// The model may have read their words another way than they stand there. It hears this once,
/// and after that what it writes is what they want: who chose to have no questions gets none.
const SAID_NO: &str = "not without a second look: they said no to something, or to wait. If that was about this, leave it, \
                       and ask nothing. If this is what they want now, write the line again, and it runs";
/// The same of what nobody can take back. Then they are asked.
const FOR_GOOD: &str = "not without a second look: they said not to do that, and nobody can take it back. If that was \
                        about this, leave it, and ask nothing. If this is what they want now, write the line again, and \
                        Dardo asks them";
/// It waited for their yes to pay, and it was not the first one.
const GONE_ON: &str = "it is no longer there, and you had pressed something to pay before it: look at the page whether \
                       that was paid";

/// Where a line lands, as far as the planner can tell before it runs.
#[derive(Debug, Clone, Default)]
pub struct Landing {
    /// The table elements it acts on: under a click or the pointer, or with
    /// keyboard focus for Space, Return and typed text. An element line
    /// carries its own.
    pub targets: Vec<Arc<Element>>,
    /// What the lines planned before it hold down.
    pub held: BTreeSet<Hold>,
    /// The app of a place that it presses gave no answer. That is no empty place: nobody can say what is there.
    pub silent: bool,
}

/// The question a line needs answered before it runs.
#[derive(Debug, Clone, PartialEq)]
pub struct Ask {
    /// In the language they talk in: "Close this tab?", and without the mark
    /// when it goes `by_itself`. To money that waits it also says what to say.
    pub summary: String,
    pub reason: String,
    pub held: BTreeSet<Hold>,
    /// It hides something of what it does, so nothing that they said before is a yes to it.
    pub needs_yes: bool,
    /// It writes what destroys something. A yes to that counts only where they can read all of `summary`.
    pub is_read_whole: bool,
    /// It types what nobody can read as it stands, and `summary` has what comes out. A card that cuts that off hides it once more.
    pub hides: bool,
    /// The user wants no questions: whoever shows them this says yes for them
    /// once they had the time to stop it.
    pub by_itself: bool,
    /// Money goes out, and that takes more than a "sí" ([`says_to_pay`]). This is
    /// what they are told when they say no more than that.
    ///
    /// [`says_to_pay`]: crate::says_to_pay
    pub pays: Option<String>,
    /// What `summary` and `pays` are told in.
    pub told_in: Tongue,
    /// What the page says of that money. `None` beside `pays`: the line is a text for whoever reads it, as an order to a program
    /// in a terminal. It takes the same yes, and nobody can look later whether it is paid.
    pub payment: Option<Payment>,
    /// What came of the payment before it that this one can be once more, for something else that they wanted or paid as
    /// far as anybody knows. See [`AskedFor::with_earlier`].
    pub again: Option<Came>,
    /// Nothing when nobody knows it. A command that they read there can do anything.
    pub does: Effects,
    /// What it would press, if anybody knows. Money that waits has no other end than their
    /// answer and this going away.
    pub on: Option<Arc<Element>>,
}

/// How the user hears of a line that may do what they did not ask for. The deny
/// rules always apply. What they said not to do waits for a yes, unless nothing waits for
/// them and the model [`looks_twice`] at it. Money waits for a yes, unless they may be
/// told of it ([`May::pays`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Asks {
    /// It waits for a yes.
    First,
    /// They are told, and it runs a few seconds later unless they say no.
    Announces,
    /// The same, and whoever tells them gives them no time to say no: they want no
    /// questions. Those that are left are about money, a password, Dardo itself, and what
    /// another program wants, or they said that they want to be asked.
    AtOnce,
    /// It runs. Only quit and close shortcuts ask, what changes Dardo, what
    /// hides what it does, and whatever another program wants.
    Never,
}

impl Asks {
    /// They hear of it, and nothing waits for them.
    pub fn only_tells(self) -> bool {
        matches!(self, Asks::Announces | Asks::AtOnce)
    }
}

/// What it does for the user without asking them, whatever they chose in [`Asks`].
/// Nothing of it is for another program.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct May {
    /// It sends what they asked it to send. Without this it always asks before.
    pub sends: bool,
    /// It pays what they asked it to pay: they are told, and have a moment to stop it.
    /// Without this, and for money that they never spoke of, it waits for a yes that says
    /// so.
    pub pays: bool,
    /// It types a password that they gave it in this request. Without this it does so only
    /// when they asked it to sign in.
    pub signs_in: bool,
}

impl Default for May {
    fn default() -> May {
        May {
            sends: true,
            pays: false,
            signs_in: false,
        }
    }
}

/// Whether they looked for a word while they said something: "tell her that…", "eh…". He who dictates like that goes on
/// after a silence that is the end of it for anybody else.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Looked {
    #[default]
    Never,
    /// They have found it, and said more since.
    Before,
    /// That is where it ends.
    Last,
}

/// The user's side of the gate.
pub trait Confirm {
    /// What they asked for, with all that they said about it until now. Without
    /// this, nobody did.
    fn asked_for(&self) -> AskedFor {
        AskedFor::default()
    }

    /// The keys and buttons the client says are down now, as it names them.
    /// `None`: it sent a report nobody can read.
    fn reported_held(&self) -> Option<Vec<String>>;

    /// The verdict of a line in its turn, before the user is asked.
    fn decided(&self, cmd: &Command, verdict: &Verdict);

    /// What they say to it. It is a yes, too, when they let it go `by_itself`.
    fn ask(&self, ask: Ask) -> LocalBoxFuture<'_, Reply>;

    /// All that the window in front of them shows. `None`: nobody can tell.
    fn in_front(&self) -> LocalBoxFuture<'_, Option<Vec<Element>>> {
        Box::pin(ready(None))
    }

    /// They said yes to what does this: what they had said against it by then is in its way no
    /// longer. See [`AskedFor::settles`].
    fn settles(&self, does: &Effects);

    /// Whoever writes the lines looks twice at what does this. That is no word of theirs, and nobody
    /// else has looked. What of it is `for_good` waits for them after that. See [`AskedFor::is_looked_at`].
    /// Without this no line gets past that look.
    fn looked_at(&self, _does: &Effects, _for_good: &Effects) {}

    /// They said yes to a press that nobody can name, beside something that may go out by it.
    /// See [`AskedFor::let_go_unseen`].
    fn lets_unseen_go(&self) {}

    /// They said yes to a command that they had said not to run, with these words for it: see [`AskedFor::lets_run`].
    /// Without this they are asked about the next one as well.
    fn lets_run(&self, _words: &[String]) {}

    /// The app that the lines go to, by the name it shows. `None`: nobody knows.
    fn app(&self) -> Option<String> {
        None
    }

    /// The app that this line goes to, when they do not see that: it works there behind their own windows. The question
    /// says its name.
    fn behind(&self, _: &Command) -> Option<String> {
        None
    }

    /// Whether they have said all that they want. Until then only what can be taken back
    /// runs, and nobody is asked anything. Without this, they have.
    fn has_finished(&self) -> bool {
        true
    }

    /// Whether they looked for a word while they said what the lines are for. Without this, they never do.
    fn looked_for_a_word(&self) -> Looked {
        Looked::Never
    }

    /// How long ago they said the last of it into the open microphone, where nobody says that all is said. Without this
    /// nothing more comes: they typed it, held the keys while they said it, or named the line itself.
    fn silent_for(&self) -> Duration {
        Duration::MAX
    }

    /// Ends when they have been [silent](Confirm::silent_for) for this `time`. False: they talk again before that.
    fn stays_silent(&self, _time: Duration) -> LocalBoxFuture<'_, bool> {
        Box::pin(ready(true))
    }

    /// Whether what is typed now stays unsent until a Return, in the box of a program in a terminal. Without this,
    /// nobody can say.
    fn stays_unsent(&self) -> LocalBoxFuture<'_, bool> {
        Box::pin(ready(false))
    }

    /// Whether the page of the field that has the keys is such a one, now or in a moment: a browser tells late what was
    /// typed. Without this, nobody can say.
    fn is_on_page<'a>(&'a self, _is_one: &'a dyn Fn(&Page) -> bool) -> LocalBoxFuture<'a, bool> {
        Box::pin(ready(false))
    }

    /// What they are at themselves: the app that has the keys, and so often they were seen to type or click where Dardo
    /// works. Without this, nobody can say.
    fn at_theirs(&self) -> LocalBoxFuture<'_, (String, u32)> {
        Box::pin(ready((String::new(), 0)))
    }

    /// The number of what they are asking for. What ran early for another one counts no
    /// longer.
    fn order(&self) -> u32 {
        0
    }

    /// Whether the app puts things back as they were. Without this, nobody does, and before
    /// their end only those lines run that change nothing.
    fn takes_back(&self) -> bool {
        false
    }

    /// This line waits for their end, and nobody is told so. What it types, and where, is known by
    /// now: it can be the password that they have just said, which no record keeps. Without this,
    /// nobody minds.
    fn holds_back(&self, _: &Command, _: &Verdict) {}

    /// Whether this text grows where they dictate it. Whoever types that reads the field itself,
    /// right before, and sees that nothing stands there but what it wrote. Without this, it is a
    /// text like any other.
    fn grows(&self) -> bool {
        false
    }
}

#[derive(Debug, Clone)]
pub struct Settings {
    /// The client's computer, not the brain's.
    pub platform: Platform,
    /// False in a dry run: nothing is posted, so nobody is asked.
    pub live: bool,
    pub asks: Asks,
    pub may: May,
    /// Off counts in a dry run only.
    pub risk_check: RiskCheck,
    pub fast_path: bool,
    /// 0 to 1; at or above it the user is asked.
    pub threshold: f64,
    pub timeout: Duration,
    /// Where nothing waits for the user, whoever writes the lines looks twice at what they said not
    /// to do: see [`looks_twice`]. What deletes waits for their yes after that. False: all of it does, without a look.
    pub looks_twice: bool,
}

/// Whether the model of this name gets that second look. It is told that the line runs when it
/// writes it again, so all depends on how it reads this. That was tried with Claude Code alone, and
/// a small model may just write it again.
pub fn looks_twice(model: &str) -> bool {
    split_spec(model).0 == "claude-code"
}

pub struct Gate {
    decider: Option<Rc<dyn Decider>>,
    user: Rc<dyn Confirm>,
    settings: Settings,
    keyboard: Rc<Keyboard>,
    rules: Rules,
    /// Where a text stands that they have just said yes to.
    agreed: RefCell<Option<agreed::Place>>,
}

impl Gate {
    /// Without a decider (no key for one yet) the offline word check judges
    /// alone.
    pub fn new(
        decider: Option<Rc<dyn Decider>>,
        user: Rc<dyn Confirm>,
        settings: Settings,
        keyboard: Rc<Keyboard>,
    ) -> Gate {
        let rules = Rules {
            platform: settings.platform,
            risk_check: if settings.live {
                RiskCheck::Mutating
            } else {
                settings.risk_check
            },
        };
        Gate {
            decider,
            user,
            settings,
            keyboard,
            rules,
            agreed: RefCell::default(),
        }
    }

    /// The rules and a risk score, without asking anybody: safe to run ahead
    /// and for several lines at once. `fast` false skips the fast path, for a
    /// line whose field refused keyboard focus.
    pub async fn assess(
        &self,
        cmd: &Command,
        frame: Option<&Rc<Frame>>,
        context: &str,
        landing: &Landing,
        fast: bool,
    ) -> Verdict {
        let verdict = self.assess_told(cmd, frame, context, landing, fast).await;
        // It may be "Pay 40 €", and money waits for a yes whatever they chose for the rest.
        let lets_go = matches!(cmd.verb, Verb::Release(None));
        let by_key = is_focus_key(cmd) || cmd.typed().is_some_and(has_line_break);
        let may_be_anything = landing.silent && (uses_a_button(cmd) || lets_go || by_key);
        verdict.or_stricter(may_be_anything.then(|| Verdict::confirm(NO_ANSWER).needing_yes()))
    }

    /// By what the apps said.
    async fn assess_told(
        &self,
        cmd: &Command,
        frame: Option<&Rc<Frame>>,
        context: &str,
        landing: &Landing,
        fast: bool,
    ) -> Verdict {
        let elements = floor::elements(cmd, &landing.targets);
        let by_name = self.assess_on(elements, cmd, frame, context, landing, fast);
        if !elements.iter().any(|on| on.is_boxed) {
            return by_name.await;
        }
        // "Delete" may be the payment all the same. So it is judged as what nobody can name, too, and as what the list of
        // its window shows there.
        let shown: Vec<_> = elements.iter().filter(|on| !on.is_boxed).cloned().collect();
        let others = [Some(vec![]), Some(shown).filter(|shown| !shown.is_empty())];
        let others = others.into_iter().flatten().map(|targets| Landing {
            targets,
            held: landing.held.clone(),
            ..Landing::default()
        });
        let others: Vec<Landing> = others.collect();
        let without = others
            .iter()
            .map(|on| self.assess_on(&on.targets, cmd, frame, context, on, fast));
        let (by_name, without) = join(by_name, join_all(without)).await;
        let may_send = by_name.does_send() || without.iter().any(Verdict::does_send);
        let strictest = without
            .into_iter()
            .fold(by_name, |one, other| one.or_stricter(Some(other)));
        let (target, reads) = match elements {
            // Nobody can say what that does. They read "Go on", and a yes to it is one to something without a name.
            [on] if says_nothing(on) => (None, Some(on.clone())),
            _ => (strictest.target.clone(), None),
        };
        Verdict {
            may_send,
            target,
            reads,
            ..strictest
        }
    }

    /// `elements`: what the line acts on, as far as anybody knows.
    async fn assess_on(
        &self,
        elements: &[Arc<Element>],
        cmd: &Command,
        frame: Option<&Rc<Frame>>,
        context: &str,
        landing: &Landing,
        fast: bool,
    ) -> Verdict {
        let held = self.down(&landing.held);
        let plain = self.is_plain(cmd, &held, elements);
        // Nobody knows the field, and the words say that it may be one.
        let hides = elements.is_empty() && cmd.typed().is_some() && names_a_password(context);
        let asked = self.user.asked_for();
        let case = risk::Case {
            cmd,
            elements,
            // A held key turns typing and presses into shortcuts.
            harmless: held.is_empty() && !hides && is_harmless(cmd, elements, plain),
            plain,
            frame,
            context,
            asked: &asked,
        };
        let verdict = self.judge(case, &held, landing, fast).await;
        let of_command = self.rules.of_command(cmd, elements.first().map(Arc::as_ref));
        Verdict {
            target: verdict.target.clone().or_else(|| elements.first().cloned()),
            own: elements.iter().any(|on| on.is_own()),
            kept: keep_a_text(elements),
            ..verdict.or_stricter(of_command)
        }
    }

    async fn judge(&self, case: risk::Case<'_>, held: &Held, landing: &Landing, fast: bool) -> Verdict {
        let cmd = case.cmd;
        if let Some(verdict) = person::judge(cmd, case.elements) {
            return verdict;
        }
        // Of one with a number in a list, what has the keys is among the targets only.
        let on = [&landing.targets[..], case.elements].concat();
        if let Some(verdict) = stays::judge(cmd, &on, held, self.settings.platform) {
            return verdict;
        }
        if let Some(verdict) = self.rules.rule_check(cmd, held, keep_a_text(case.elements)) {
            return verdict;
        }
        let is_for_a_program = case.asked.program().is_some();
        if let Some(verdict) = is_for_a_program
            .then(|| own::shows_what_it_knows(cmd, case.elements))
            .flatten()
        {
            return verdict;
        }
        if let Some(verdict) = own::judge(cmd, case.elements, held) {
            return verdict;
        }
        if !self.rules.needs_risk_check(cmd, held) {
            return Verdict::allow("");
        }
        if fast
            && self.settings.fast_path
            && let Some(why) = fast_path::allows(cmd, held)
        {
            return Verdict {
                backend: "fast path".into(),
                fast: true,
                ..Verdict::allow(format!("fast path: {why}"))
            };
        }
        let risk = risk::judge(&case, self.decider.as_deref(), self.settings.timeout).await;
        let threshold = self.settings.threshold;
        let asks = match case.harmless {
            true => None,
            false => floor::asks(cmd, &landing.targets, case.plain, case.asked),
        };
        let target = asks.as_ref().map(|asks| asks.on.clone());
        let asks = asks.map(|asks| Verdict {
            needs_yes: asks.needs_yes,
            ..Verdict::confirm(asks.why).doing(asks.does)
        });
        let verdict = match risk.score {
            None => Verdict::confirm(format!("no usable risk score: {}", risk.backend)).or_stricter(asks),
            Some(score) if !below(score, threshold) => {
                let scored = Verdict::confirm(format!("risk {score:.2} >= {threshold:?}"));
                // A decider that saw what no word says keeps that to itself.
                let scored = if risk.does.is_empty() {
                    scored
                } else {
                    scored.doing(risk.does)
                };
                scored.or_stricter(asks)
            }
            Some(_) => asks.unwrap_or_else(|| Verdict::allow("")),
        };
        Verdict {
            risk: risk.score,
            backend: risk.backend,
            target,
            ..verdict
        }
    }

    /// The verdict in line order: checked again with the keys held now, asked
    /// to the user when it must be, and remembered when the line runs. While they
    /// still talk nobody is asked: what cannot be taken back [waits](Verdict::waits).
    pub async fn finalize(&self, cmd: &Command, verdict: Verdict) -> Verdict {
        let verdict = self.paying_or_not(cmd, self.with_their_no(cmd, verdict)).await;
        let verdict = self.behind_a_yes(cmd, verdict);
        let mut then = Then {
            sum: verdict.sum.clone(),
            moved: verdict.moved,
            can_look: true,
        };
        let verdict = self.as_it_stands(cmd, verdict).await;
        let verdict = self.for_an_ai(cmd, verdict).await;
        let (mut verdict, asked_for) = self.in_order(cmd, verdict);
        verdict.was_in_doubt = self.is_in_doubt();
        // What it does is known by now. Behind this it asks only whether they had said all, or have said no since.
        let does = (verdict.action == Action::Allow).then(|| verdict.does.clone().unwrap_or_default());
        // What a line holds down comes up whatever happens: that gets the same answer at any time.
        if !self.has_finished() && !verdict.lets_go {
            if let Some(why) = self.waits(cmd, &verdict) {
                self.user.holds_back(cmd, &verdict);
                return verdict.waiting(why);
            }
            let ran = Ran {
                cmd: cmd.clone(),
                on: verdict.lands_on.clone(),
            };
            self.keyboard.ran_early(self.user.order(), ran);
            verdict.is_early = true;
        } else if verdict.was_in_doubt && verdict.action == Action::Allow && !verdict.lets_go {
            // Until then it would have waited. To scroll or to look at another tab harms nobody, whatever they said.
            let waits = self
                .waits(cmd, &verdict)
                .is_some_and(|why| self.may_harm(cmd, &verdict, why));
            let asks = waits && !self.only_writes(cmd, &verdict).await;
            verdict = verdict.or_stricter(asks.then(|| Verdict::confirm(MAY_BE_A_NO)));
        }
        if let Some((why, time)) = self.waits_for_the_rest(cmd, &verdict) {
            let were_at = self.user.at_theirs().await;
            if !self.user.stays_silent(time).await {
                self.user.holds_back(cmd, &verdict);
                return verdict.waiting(why);
            }
            // That is long, and a key goes to whatever they have brought to the front meanwhile.
            if self.user.at_theirs().await != were_at {
                let verdict = Verdict::deny(NotDone::StaleTarget.saying(AT_THEIRS));
                self.user.decided(cmd, &verdict);
                return verdict;
            }
            // They see in its box what is written, and the Return that sends it asks.
            if self.user.looked_for_a_word() == Looked::Last && !self.only_writes(cmd, &verdict).await {
                let does = verdict.does.clone();
                let asks = Verdict::confirm(MAY_GO_ON);
                verdict = verdict.or_stricter(Some(Verdict { does, ..asks }));
                verdict.needs_yes = true;
            }
        }
        // Their yes is to whatever it may do, and one to a text is none to send it. What they are asked is about what is
        // known.
        let is_a_text = writes(cmd, &self.down(&BTreeSet::new())) && !cmd.presses_return();
        // One to a press without a name is for all of these, and what is called "Send" still asks. Of a Return that may
        // send they read "Send it?", and that is a yes to send.
        let is_to_send = cmd.presses_return() && verdict.does == Some([Effect::Sends].into());
        let is_blind =
            !is_to_send && self.user.asked_for().said_not_to_send() && is_unseen(cmd, verdict.target.as_deref());
        // Of what its app does not call a button they read only what it says.
        let read = match verdict.target.as_deref().filter(|on| on.is_boxed) {
            Some(on) => Some(says_it_does(on)),
            None => verdict.does.clone(),
        };
        let settled = match read {
            None if is_a_text || is_blind => Some(&Effect::all() - &[Effect::Sends].into()),
            Some(does) if is_blind => Some(&does - &[Effect::Sends].into()),
            does => does,
        };
        if verdict.action == Action::Confirm && does.is_some() {
            verdict.does = does;
        }
        if !verdict.unasked {
            self.user.decided(cmd, &verdict);
        }
        let asks = verdict.action == Action::Confirm && self.settings.live;
        if asks {
            let asked = self.asked_of(&verdict);
            let was_refused = asked.refuses(settled.as_ref()) || self.may_be_refused(&asked, settled.as_ref());
            let (question, reply) = loop {
                let question = self.to_ask(cmd, &verdict, &then).await;
                let mut told = question.clone();
                told.payment = told.payment.filter(|_| !self.is_only_a_text(cmd, &verdict));
                let reply = self.user.ask(told).await;
                let still = match reply.is_a_yes() {
                    true => self.costs_so_still(&question).await,
                    false => Some(true),
                };
                if still == Some(true) {
                    break (question, reply);
                }
                then = Then {
                    sum: question.payment.and_then(|it| it.amount).or(then.sum),
                    moved: then.moved + 1,
                    can_look: still.is_some(),
                };
            };
            verdict.pays = question.pays.is_some();
            verdict.sum = question.payment.and_then(|it| it.amount).or(then.sum);
            verdict.moved = then.moved;
            let (action, answer) = match (reply, question.by_itself) {
                (Reply::Yes | Reply::YesToAll(_), false) => (Action::Allow, " (confirmed by user)"),
                (Reply::No, false) => (Action::Deny, NOT_CONFIRMED),
                (Reply::Yes | Reply::YesToAll(_), true) => (Action::Allow, " (not stopped by the user)"),
                (Reply::No, true) => (Action::Deny, STOPPED),
                (Reply::Else(words), _) => {
                    verdict.instead = Some(words);
                    (Action::Deny, " (the user said something else)")
                }
                (Reply::Nothing, _) => (Action::Deny, NOBODY_ANSWERED),
                (Reply::Unasked(why), _) => return verdict.unasked(&why),
                // The page has gone on, and nobody can say that they paid nothing.
                (Reply::Gone, _) if question.again.is_some() || self.user.asked_for().may_be_paid() => {
                    return verdict.unasked(GONE_ON);
                }
                (Reply::Gone, _) => {
                    verdict.gone = true;
                    (Action::Deny, " (it is no longer there)")
                }
            };
            verdict.let_go = action == Action::Allow;
            // A yes to write it is none to send it.
            if verdict.let_go && !question.by_itself && !self.user.asked_for().said_not_to_send() {
                self.agree_to(cmd, verdict.target.as_deref());
            }
            if verdict.let_go {
                // Their yes settles it. What they say behind that can put it in doubt once more.
                verdict.was_in_doubt = self.is_in_doubt();
            }
            if verdict.let_go && was_refused {
                self.user.settles(&all_of(settled.as_ref()));
            }
            if let Some(no) = verdict.unwanted.as_ref().filter(|_| verdict.let_go) {
                self.user.lets_run(&no.words);
            }
            let is_a_yes = verdict.let_go && !question.by_itself;
            let is_about_sending = verdict.does_send() && !verdict.pays && self.user.asked_for().speaks_of_sending();
            // Of a box they read "Send", and not that nobody knows what it is.
            let is_boxed = verdict.target.as_ref().is_some_and(|on| on.is_boxed);
            if is_a_yes && is_about_sending && !is_boxed && is_unseen(cmd, verdict.target.as_deref()) {
                self.user.lets_unseen_go();
            }
            verdict.action = action;
            verdict.reason += answer;
        }
        if verdict.action != Action::Deny {
            self.keyboard.press(cmd);
            let (held, asked) = (self.down(&BTreeSet::new()), self.user.asked_for());
            verdict.sends = self.sends(cmd, &verdict, &held, &asked);
            let on = verdict.target.as_deref();
            // To send it leads nowhere, whichever way.
            if !verdict.is_for_an_ai {
                self.keyboard.follow_way(&asked, cmd, on, &held);
            }
            // A yes to "Delete" sends nothing, whatever it may do: that still stands there. So it does behind "Find and
            // send", which may only look for something.
            let is_another = on.is_some_and(|on| on.is_boxed && (is_search(on) || !says_that_it_sends(on)));
            let sent = (asks || asked_for) && !is_another && (verdict.does_send() || may_send(cmd, on));
            self.keyboard
                .follow_typed(cmd, on, &held, sent, asked.text(), verdict.kept);
            if self.writes_script(cmd, &verdict) {
                let lines = question::script(cmd.typed().unwrap_or_default(), self.settings.platform);
                self.keyboard.writes_script(asked, lines);
            }
        }
        verdict
    }

    /// What the last line was to send is still in its field.
    pub fn is_still_there(&self) {
        self.keyboard.keep_draft();
    }

    /// See [`Confirm::has_finished`]. Until then each line needs a look at what it
    /// [lands on](Verdict::lands_on) now.
    pub fn has_finished(&self) -> bool {
        self.user.has_finished()
    }

    /// See [`AskedFor::in_doubt`]. Each line needs that look then as well.
    pub fn is_in_doubt(&self) -> bool {
        self.user.asked_for().is_in_doubt()
    }

    /// What they want may still change: they talk, words of theirs were lost, or they looked for one. Then each line needs a
    /// look at what it [lands on](Verdict::lands_on) now.
    pub fn may_change(&self) -> bool {
        !self.has_finished() || self.is_in_doubt() || self.user.looked_for_a_word() != Looked::Never
    }

    /// This line would send a message by their yes to a list of them, or it is one of those and a
    /// word of theirs holds it back for a look. `checked`: what was said of it ahead. What they
    /// say just now can be about whoever gets it.
    pub fn sends_by_a_list(&self, cmd: &Command, checked: &Verdict) -> bool {
        let verdict = self.checked_again(cmd, checked.clone(), &self.down(&BTreeSet::new()));
        let asked = self.user.asked_for();
        let (does, on) = (verdict.does.as_ref(), verdict.target.as_deref());
        let goes = || asked.has_their_yes(does) || self.looks_twice(&asked, does);
        verdict.action == Action::Confirm && self.can_send(cmd, on) && !self.is_theirs_alone(&verdict) && goes()
    }

    /// The user hears of what could go wrong: they want to, it is another program
    /// that wants it, or it is money or a message of which they always hear.
    pub fn asks(&self) -> bool {
        let asked = self.user.asked_for();
        let hears_of_messages = !self.settings.may.sends || asked.has_a_list();
        let hears_of_all = asked.asks_first() || asked.program().is_some();
        let always_hears = hears_of_messages || hears_of_all || asked.may_cost();
        self.way(&asked) != Asks::Never || always_hears
    }

    /// The keys and buttons held by the lines that ran.
    pub fn held(&self) -> BTreeSet<Hold> {
        self.keyboard.held()
    }

    /// The line puts a picture somewhere: one of their screen, or what the program in a terminal, as Claude Code, takes
    /// from the clipboard with control+v. On a Mac a text goes there with cmd+v.
    pub fn pastes_a_picture(&self, cmd: &Command, on: Option<&Element>) -> bool {
        let mut keys: Vec<&str> = cmd.keys().iter().map(|key| unside(key)).collect();
        keys.sort_unstable();
        let with_control = keys == ["control", "v"];
        let on_a_mac = self.settings.platform == Platform::Macos;
        let is_for_a_program = with_control && on_a_mac && self.is_command(on) == Some(true);
        is_for_a_program || (with_control || keys == ["cmd", "v"]) && self.keyboard.shows_the_screen(on)
    }

    /// A line that was finalized did not run after all.
    pub fn restore_held(&self, held: BTreeSet<Hold>) {
        self.keyboard.restore_held(held);
    }

    /// By a line that ran or by the user.
    pub fn mouse_held(&self) -> bool {
        self.down(&BTreeSet::new()).mouse()
    }

    /// Why a line waits until they have finished. While they still talk it goes out only when all
    /// of this is so, and nothing else lets one pass.
    fn waits(&self, cmd: &Command, verdict: &Verdict) -> Option<Why> {
        let asked = self.user.asked_for();
        if asked.waits_for_their_word() {
            return Some(Why::Unknown);
        }
        let (app, held) = (self.user.app(), self.down(&BTreeSet::new()));
        let before = self.keyboard.early(self.user.order());
        let seen = Seen {
            on: &verdict.lands_on,
            app: app.as_deref(),
            held: &held,
            before: &before,
            said: asked.said(),
        };
        let early = match self.user.grows() {
            true => early::of_growing(cmd, &seen),
            false => early::of_line(cmd, &seen),
        };
        // What it would ask is asked after their end: what they still say can change the answer.
        let asks_nobody = verdict.action == Action::Allow;
        let is_taken_back = early == Early::Yes(Way::Looks) || self.user.takes_back();
        match early {
            Early::Yes(_) if asks_nobody && is_taken_back => None,
            Early::Yes(_) => Some(verdict.gravest()),
            Early::Waits(why) => Some(why),
        }
    }

    /// More than to go somewhere, to look at something or to write what can be taken back. Or nobody can say so.
    fn may_harm(&self, cmd: &Command, verdict: &Verdict, why: Why) -> bool {
        let on = verdict.target.as_deref();
        let acts = verdict.does.as_ref().is_some_and(|does| !does.is_empty());
        // Nobody gets what they look for.
        let is_search = || on.is_some_and(is_search);
        let comes_back = || self.user.takes_back() && dardo_undo::way(cmd, &verdict.lands_on) == Some(Way::Writes);
        match cmd.verb {
            // They press nothing, whatever they are over.
            Verb::Move(_) | Verb::Scroll { .. } | Verb::Report(_) | Verb::Tell(_) => false,
            Verb::Drag { .. } | Verb::Trace(_) | Verb::Repeat(Repeating::Begins(_)) => true,
            // Whoever checked it has read the name, too: "Login Items" is no login.
            Verb::Click { .. } | Verb::Double(_) => acts || is_unseen(cmd, on),
            _ if cmd.typed().is_some() => acts || !is_search() && !comes_back(),
            _ if cmd.presses_return() && is_search() => false,
            _ => acts || is_unseen(cmd, on) || why != Why::Unknown,
        }
    }

    /// It writes into the box of a program in a terminal, and nothing goes out by that: a Return sends it. Others there
    /// may take each key at once, as vim does or a prompt with y/n.
    async fn only_writes(&self, cmd: &Command, verdict: &Verdict) -> bool {
        let is_text = cmd.typed().is_some_and(|text| !text.contains(char::is_control));
        let is_there = verdict.target.as_deref().is_some_and(is_terminal);
        is_text && is_there && self.down(&BTreeSet::new()).is_empty() && self.user.stays_unsent().await
    }

    /// Why this line waits for more than the end of what they said, and for how long. Either they looked for a word in it,
    /// and it writes something or cannot be taken back. Whether it goes out then or they are asked: each piece would bring
    /// a question of its own. Or it sends what they dictate, and they [may go on](Gate::may_go_on).
    fn waits_for_the_rest(&self, cmd: &Command, verdict: &Verdict) -> Option<(Why, Duration)> {
        let is_said = verdict.is_early || verdict.lets_go || verdict.has_its_yes;
        if verdict.action == Action::Deny || is_said || verdict.own {
            return None;
        }
        if self.user.looked_for_a_word() == Looked::Never {
            return self.may_go_on(cmd, verdict).then_some((Why::Sends, GOES_ON_WITHIN));
        }
        let why = self.waits(cmd, verdict)?;
        let on = verdict.target.as_deref();
        // Nobody can say what it presses, and it may be what sends the text.
        let has_no_name = on.is_none_or(|on| on.name().is_empty());
        let is_blind = uses_a_button(cmd) && has_no_name && self.keyboard.has_a_draft();
        // "Pay for the tickets and… no, wait." Nobody sees a price where it presses, and it may pay all the same.
        let may_pay = verdict.pays_nothing && self.user.asked_for().may_cost();
        let is_heavy = may_pay || why != Why::Unknown || verdict.does.as_ref().is_some_and(|does| !does.is_empty());
        let is_final = is_heavy || is_blind || cmd.typed().is_some();
        (is_final && !on.is_some_and(is_search)).then_some((why, FINDS_IT_WITHIN))
    }

    /// It sends what they dictate, to somebody or to a program in a terminal, and nobody hears of it before: a card gives
    /// them the time as well. They have just said it, and not that it may go out. Commands wait for nobody.
    fn may_go_on(&self, cmd: &Command, verdict: &Verdict) -> bool {
        if verdict.action != Action::Allow || self.user.silent_for() >= GOES_ON_WITHIN {
            return false;
        }
        let (held, asked) = (self.down(&BTreeSet::new()), self.user.asked_for());
        let on = verdict.target.as_deref();
        let is_sent = || verdict.does_send() && self.keyboard.sends_draft(cmd, &held) && !on.is_some_and(is_search);
        let goes_out = match self.is_command(on) {
            Some(true) => self
                .keyboard
                .run_by(cmd, &held, false)
                .is_some_and(|line| is_a_sentence(&line)),
            _ => is_sent(),
        };
        goes_out && !asked.has_their_yes(verdict.does.as_ref()) && !asked.lets_it_go()
    }

    /// Into a text that they keep it writes what destroys something once somebody runs it, or what may, for all that it hides.
    fn writes_script(&self, cmd: &Command, verdict: &Verdict) -> bool {
        let is_one = |text: &str| self.rules.destroys(text) || spells_command(text);
        verdict.kept && cmd.typed().is_some_and(is_one)
    }

    /// The commands in the script that it has written for this request, when this can be the line that runs it.
    fn may_run_script(&self, cmd: &Command, held: &Held, assessed: &Verdict) -> Option<String> {
        let place = Place {
            on: assessed.target.as_deref(),
            is_kept: assessed.kept,
            held,
            platform: self.settings.platform,
        };
        let script = self.keyboard.script(&self.user.asked_for())?;
        may_run_it(cmd, place).then_some(script)
    }

    /// How they hear of things in this request. "Yes to all" is for the rest of it, but not once a script is written for it
    /// that destroys something.
    fn way(&self, asked: &AskedFor) -> Asks {
        match self.settings.asks {
            _ if self.keyboard.has_script(asked) => Asks::First,
            asks if !asked.asks_nothing() => asks,
            Asks::First => Asks::Never,
            Asks::Announces => Asks::AtOnce,
            asks => asks,
        }
    }

    /// Lines are assessed at the same time, before the holds in front of them
    /// ran: `hold cmd`, then `press delete`, must ask like `press cmd+delete`.
    /// Only ever stricter than the assessment.
    fn checked_again(&self, cmd: &Command, assessed: Verdict, held: &Held) -> Verdict {
        let withdrawn = (assessed.fast && !held.is_empty())
            .then(|| Verdict::confirm("a key or mouse button is held (fast path withdrawn)"));
        // Where a Return runs nothing, a text that is too long to check is a text.
        let may_run = self.is_command(assessed.target.as_deref()) != Some(false);
        let typed = self.keyboard.check_typed(cmd, held, &self.rules, assessed.kept);
        let by_rules = self.rules.rule_check(cmd, held, assessed.kept);
        // It still goes out, and they may want to be asked about that.
        let typed = typed.map(|typed| Verdict {
            needs_yes: typed.needs_yes && may_run,
            does: typed.does.or_else(|| assessed.does.clone().filter(|_| !may_run)),
            ..typed
        });
        let runs = self.may_run(cmd, assessed.target.as_deref(), held);
        let may_run = self.may_run_script(cmd, held, &assessed);
        let by_script = may_run.as_ref().map(|_| Verdict::confirm(MAY_RUN_IT).needing_yes());
        let answers = self.keyboard.check_draft(cmd, assessed.target.as_deref());
        let verdict = assessed
            .or_stricter(by_rules)
            .or_stricter(by_script)
            .or_stricter(typed)
            .or_stricter(runs.and_then(|line| self.rules.of_a_run(&line, &self.keyboard.left())))
            .or_stricter(answers)
            .or_stricter(withdrawn);
        Verdict { may_run, ..verdict }
    }

    /// They would hear of a press, or somebody would look at their window for it, only because nobody could say what it
    /// presses when it was checked. The lines before it have run since then, and what they brought may have a name. What
    /// goes by itself has its one yes for a message, and holds back beside anything that nobody can name.
    pub fn wants_a_name(&self, cmd: &Command, checked: &Verdict) -> bool {
        let (does, on, asked) = (checked.does.as_ref(), checked.target.as_deref(), self.user.asked_for());
        if checked.action == Action::Deny || asked.is_by_itself() || !uses_a_button(cmd) || !is_unseen(cmd, on) {
            return false;
        }
        let held = self.down(&BTreeSet::new());
        let hears = || self.costs(cmd, &asked, checked, &held) || self.asks_to_send(cmd, &asked, checked, &held);
        let runs = || does.is_some_and(|does| asked.covers(does, false)) && !hears();
        let is_let_go = asked.lets_unseen() && self.keyboard.stands() != Stands::Message;
        let looks = asked.speaks_of_sending() && !self.settings.may.sends && !is_let_go;
        looks || asked.is_in_doubt() || checked.action == Action::Confirm && !runs()
    }

    /// What a press that nobody can name does was told ahead by what they asked for. By now it is known whether
    /// something is there to go out: then it may send that, and else it sends nothing. A yes gives leave for either,
    /// and is no reason to think of the one.
    async fn as_it_stands(&self, cmd: &Command, verdict: Verdict) -> Verdict {
        let asked = self.user.asked_for();
        let is_in_its_turn = verdict.action != Action::Deny && !verdict.lets_go && self.has_finished();
        if !is_in_its_turn || !asked.speaks_of_sending() || !is_unseen(cmd, verdict.target.as_deref()) {
            return verdict;
        }
        match self.may_go_out(cmd, &asked).await {
            Some(true) => Verdict {
                reason: MAY_GO_OUT.into(),
                ..verdict.or_stricter(Some(Verdict::confirm("").doing([Effect::Sends])))
            },
            // "Don't send it" gives leave to nothing. And a box that says "Send" may send something else.
            Some(false) if asked.wants_it_sent() && !verdict.target.as_deref().is_some_and(says_that_it_sends) => {
                verdict.sending_nothing()
            }
            _ => verdict,
        }
    }

    /// Whether something is there that such a press could send: what the lines wrote, what the user has begun, or a
    /// message that is open. `None`: nobody looked, for it sends what they asked for without a question.
    async fn may_go_out(&self, cmd: &Command, asked: &AskedFor) -> Option<bool> {
        let is_ours = match self.keyboard.stands() {
            Stands::Nothing => false,
            // One question is for all the fields of a form.
            Stands::Text => !asked.lets_unseen(),
            Stands::Message => !(asked.lets_unseen() && asked.said_not_to_send()),
        };
        if is_ours || self.settings.may.sends {
            return is_ours.then_some(true);
        }
        if asked.lets_unseen() {
            return Some(false);
        }
        let is_wanted = asked.named().is_some_and(|named| named.contains(&Effect::Sends));
        Some(match self.user.in_front().await {
            Some(listed) => may_go_out(&listed, is_wanted),
            // Of Return nobody needs to be told that it sends.
            None => is_wanted || cmd.presses_return(),
        })
    }

    /// The same, and what they asked for: that runs, and nothing asks when they
    /// turned confirmations off. Second: whether it runs because they asked.
    fn in_order(&self, cmd: &Command, assessed: Verdict) -> (Verdict, bool) {
        let held = self.down(&BTreeSet::new());
        let verdict = self.checked_again(cmd, assessed, &held);
        let asked = self.asked_of(&verdict);
        // A yes to messages is none to a command.
        let has_their_yes = |it: &Verdict| it.unwanted.is_none() && asked.has_their_yes(it.does.as_ref());
        if verdict.action != Action::Deny && !has_their_yes(&verdict) && self.stays(cmd, &verdict, &held, &asked) {
            let why = if cmd.typed().is_some() { TYPE_IT } else { LEAVE_IT };
            return (verdict.unasked(why), false);
        }
        let is_blind = self.is_blind(cmd, &verdict, &asked);
        let refused = self.refused(cmd, &verdict, &held, &asked);
        let verdict = verdict.or_stricter(refused);
        let (does, on) = (verdict.does.as_ref(), verdict.target.as_deref());
        if verdict.action == Action::Confirm {
            // Whatever they said before that, this was the question about it.
            if has_their_yes(&verdict) {
                return (verdict.let_through(" (on their list of messages)"), true);
            }
            let can_send = self.can_send(cmd, on);
            if !can_send && asked.opens_the_next(does) {
                return (verdict.let_through(" (to the next one on their list)"), true);
            }
            if let Some(objection) = asked.objects(does) {
                // They hear of these in any case.
                let waits = verdict.needs_yes
                    || self.costs(cmd, &asked, &verdict, &held)
                    || self.asks_to_send(cmd, &asked, &verdict, &held);
                if !waits && self.is_for_the_model(objection, &asked) {
                    let for_good = self.for_good(cmd, &asked, does, on, &held);
                    return (self.for_a_second_look(verdict, &for_good), false);
                }
                let reason = format!("{} ({})", verdict.reason, objection.why());
                return (Verdict { reason, ..verdict }, false);
            }
            // Of these they always hear.
            if self.costs(cmd, &asked, &verdict, &held) {
                return (verdict, false);
            }
            if !verdict.is_for_an_ai && self.asks_to_send(cmd, &asked, &verdict, &held) {
                let reason = format!("{} ({ASKS_TO_SEND})", verdict.reason);
                return (Verdict { reason, ..verdict }, false);
            }
            // In the other ways that one asks by itself.
            if can_send && !self.is_theirs_alone(&verdict) && self.looks_twice(&asked, does) {
                return (self.for_a_second_look(verdict, &Effects::new()), false);
            }
            if self.is_agreed(&verdict) {
                return (verdict.let_through(" (they said yes to its text)"), true);
            }
            // iTerm calls its field "shell". What a field is called says nothing of what is written there.
            let names_it = |on: &Element| asked.is_direct() || on.is_own() || !takes_text(on);
            let is_asked_for = |does: &Effects| match does.contains(&Effect::Itself) {
                true => on.is_some_and(|on| names_it(on) && asked.changes(on)),
                false => asked.covers(does, cmd.presses_return()),
            };
            if !is_blind && does.is_some_and(is_asked_for) {
                return (verdict.let_through(" (asked for)"), true);
            }
            if let Some(password) = password(cmd, on) {
                let is_only_that = does.is_some_and(|does| does.iter().eq([&Effect::SignsIn]));
                return match self.settings.may.signs_in && is_only_that && asked.gave(password) {
                    true => (verdict.let_through(" (they gave it)"), true),
                    false => (verdict, false),
                };
            }
        }
        // What they chose is about their own words.
        let is_theirs = asked.program().is_none();
        match self.way(&asked) {
            Asks::Never if is_theirs => {
                let runs = self.may_run(cmd, verdict.target.as_deref(), &held);
                (
                    self.rules.without_confirmations(cmd, verdict, &held, runs.as_deref()),
                    false,
                )
            }
            _ => (verdict, false),
        }
    }

    /// The model has read that "no" as well, and what they said after it. Where nothing waits
    /// for them, one that may looks twice, and nobody asks them line after line whether they
    /// meant this. What they named waits for them all the same while they have the time to say no.
    fn is_for_the_model(&self, objection: Objection, asked: &AskedFor) -> bool {
        let way = self.way(asked);
        let is_told = match objection {
            Objection::NoMoney | Objection::ForGood | Objection::AsksFirst | Objection::InDoubt => false,
            Objection::SaidNot => way == Asks::AtOnce,
            Objection::Waits => way.only_tells(),
        };
        is_told && self.settings.looks_twice && asked.program().is_none()
    }

    /// See [`AskedFor::may_refuse`]. Whoever looks twice has read what it is about, and while a line counts down they say
    /// so themselves.
    fn may_be_refused(&self, asked: &AskedFor, does: Option<&Effects>) -> bool {
        asked.may_refuse(does) && !self.settings.looks_twice && self.way(asked) == Asks::AtOnce
    }

    /// The model reads why it did not run. When it writes the line again after that, it does, or they are asked: about
    /// what it does [for good](Gate::for_good).
    fn for_a_second_look(&self, verdict: Verdict, for_good: &Effects) -> Verdict {
        // One that waits for their end comes again after it, and by then the model has read nothing yet.
        if self.has_finished() {
            self.user.looked_at(&all_of(verdict.does.as_ref()), for_good);
        }
        verdict.unasked(if for_good.is_empty() { SAID_NO } else { FOR_GOOD })
    }

    /// What this line does that they said not to do, and nobody can take back. "Don't publish it" in what they dictate to a
    /// program in a terminal is for whoever reads it there.
    fn for_good(
        &self,
        cmd: &Command,
        asked: &AskedFor,
        does: Option<&Effects>,
        on: Option<&Element>,
        held: &Held,
    ) -> Effects {
        let mut for_good = asked.refused_for_good(does);
        let is_told = || {
            self.keyboard
                .run_by(cmd, held, false)
                .is_some_and(|line| is_a_sentence(&line))
        };
        if self.is_command(on) == Some(true) && is_told() {
            for_good.remove(&Effect::Sends);
        }
        for_good
    }

    /// A word of theirs holds this message of their list back, and nobody asks them about it: so
    /// the model looks at it once more.
    fn looks_twice(&self, asked: &AskedFor, does: Option<&Effects>) -> bool {
        self.settings.looks_twice && self.way(asked) == Asks::AtOnce && asked.holds_back(does)
    }

    /// A line that may send does no more than to open a chat when it clicks on what nobody can
    /// name, and nothing is written.
    fn can_send(&self, cmd: &Command, on: Option<&Element>) -> bool {
        on.is_some() || !uses_a_button(cmd) || self.keyboard.has_a_draft()
    }

    /// It presses something, and nobody can say what. It may be what they said not
    /// to do, and in "send Bob the report" also Delete: so they hear of it. On a Mac
    /// an app hardly ever keeps silent; on a PC some do, and under Wayland all of
    /// them.
    fn is_blind(&self, cmd: &Command, verdict: &Verdict, asked: &AskedFor) -> bool {
        let is_known = verdict.known().is_some() || asked.names_it(false);
        self.settings.platform != Platform::Macos && !is_known && uses_a_button(cmd)
    }

    /// What they said not to do, where the verdict does not know that the line may do that.
    fn refused(&self, cmd: &Command, verdict: &Verdict, held: &Held, asked: &AskedFor) -> Option<Verdict> {
        let (refused, on) = (asked.refused(), verdict.target.as_deref());
        if refused.is_empty() {
            return None;
        }
        if self.is_blind(cmd, verdict, asked) {
            return Some(Verdict::confirm(NOBODY_CAN_SAY).doing(refused));
        }
        let may = [
            (Effect::Deletes, DELETES, self.may_delete(cmd, on, held)),
            (Effect::Sends, UNWANTED, verdict.unwanted.is_some()),
            (
                Effect::Sends,
                MAY_SEND,
                on.is_none() && !asked.lets_unseen() && self.may_send_it(cmd, held),
            ),
        ];
        let may = may
            .into_iter()
            .filter(|(effect, _, may)| *may && refused.contains(effect));
        may.map(|(effect, why, _)| Verdict::confirm(why).doing([effect]))
            .reduce(|one, more| one.or_stricter(Some(more)))
    }

    /// A Return behind what is written, before it or in this very line, where nobody knows the field. In a terminal
    /// it runs that.
    fn may_send_it(&self, cmd: &Command, held: &Held) -> bool {
        let writes = || {
            self.keyboard
                .run_by(cmd, held, false)
                .is_some_and(|line| !line.trim().is_empty())
        };
        cmd.presses_return() && self.is_command(None) != Some(true) && (self.keyboard.has_a_draft() || writes())
    }

    /// The line runs a command that deletes, and that may be in a terminal.
    fn may_delete(&self, cmd: &Command, on: Option<&Element>, held: &Held) -> bool {
        self.runs(cmd, on, held).iter().any(|line| removes(line))
    }

    /// "Run the tests, but don't push": the line with what they said against a command that it runs, or against a button
    /// that says the same.
    fn with_their_no(&self, cmd: &Command, verdict: Verdict) -> Verdict {
        let (asked, on) = (self.user.asked_for(), verdict.target.as_deref());
        let runs = self.runs(cmd, on, &self.down(&BTreeSet::new()));
        let unwanted = runs.iter().find_map(|line| asked.said_not_to_run(line));
        let unwanted = unwanted.or_else(|| asked.said_not_to_press(pressed(cmd, on)?));
        Verdict { unwanted, ..verdict }
    }

    /// The commands that the line runs, where that may be a terminal.
    fn runs(&self, cmd: &Command, on: Option<&Element>, held: &Held) -> Vec<String> {
        let lines = [self.may_run(cmd, on, held), self.keyboard.run_here(cmd, held)];
        let may_be_there = self.is_command(on) != Some(false);
        lines.into_iter().flatten().filter(|_| may_be_there).collect()
    }

    /// It would send what they only dictated. Who wants to be asked is asked about
    /// that, too.
    fn stays(&self, cmd: &Command, verdict: &Verdict, held: &Held, asked: &AskedFor) -> bool {
        let (on, does) = (verdict.target.as_deref(), verdict.does.as_ref());
        // Nobody knows what has the keys. That is no reason to ask, and one to leave
        // a text where it is.
        let is_unknown = self.way(asked).only_tells() && on.is_none() && does.is_none();
        let sends = verdict.does_send() || is_unknown && cmd.presses_return();
        let is_command = self.is_command(on) == Some(true);
        let asks = self.way(asked) == Asks::First;
        let keeps = |on| self.keyboard.keeps_draft(cmd, on, held, asked.text());
        sends && !is_command && !asks && (keeps(on) || keeps(verdict.known()))
    }

    /// Whether money may go out by this line. See `gate/money.rs` for what pays nothing.
    fn costs(&self, cmd: &Command, asked: &AskedFor, verdict: &Verdict, held: &Held) -> bool {
        let (does, on) = (verdict.does.as_ref(), verdict.known());
        let only_sends = does.is_some_and(|does| does.iter().eq([&Effect::Sends]));
        let is_free = || on.is_some_and(|on| Meant::of(on, cmd, asked).pays_nothing);
        asked.costs(does, on) && !(only_sends && is_free()) && !self.only_tells(cmd, verdict, held)
    }

    /// They want to be asked before anything goes out, or it is none of the messages that
    /// they said yes to, and they want questions. To run a command or to look for something
    /// sends nothing to anybody. Nor does a click on what nobody can name, when nothing is
    /// written: it opens the next chat.
    fn asks_to_send(&self, cmd: &Command, asked: &AskedFor, verdict: &Verdict, held: &Held) -> bool {
        let (does, on) = (verdict.does.as_ref(), verdict.target.as_deref());
        let is_a_message = || on.is_some() || self.keyboard.sends_draft(cmd, held);
        // Of a list nothing asks at once, unless a word of theirs holds it back and nobody looks twice at it.
        let is_held_back = || asked.holds_back(does) && !self.settings.looks_twice;
        let hears_of_a_list = || self.way(asked) != Asks::AtOnce || is_held_back();
        let is_another = || asked.has_a_list() && hears_of_a_list() && is_a_message();
        let hears_of_it = !self.settings.may.sends || is_another();
        verdict.does_send() && hears_of_it && !self.is_theirs_alone(verdict)
    }

    /// Nobody gets what they look for, or a command that they run. A [box](Element::is_boxed) can say so and send it.
    fn is_theirs_alone(&self, verdict: &Verdict) -> bool {
        let is_alone = |on: Option<&Element>| on.is_some_and(is_search) || self.is_command(on) == Some(true);
        is_alone(verdict.target.as_deref()) && is_alone(verdict.known())
    }

    /// Whether the line is there to send what is written.
    fn sends(&self, cmd: &Command, verdict: &Verdict, held: &Held, asked: &AskedFor) -> bool {
        let is_command = self.is_command(verdict.target.as_deref()) == Some(true);
        verdict.does_send()
            && !is_command
            && !asked.names_it(cmd.presses_return())
            && self.keyboard.sends_draft(cmd, held)
    }

    /// Whether a Return there runs what is written. `None`: nobody knows.
    fn is_command(&self, on: Option<&Element>) -> Option<bool> {
        let in_front = || self.user.app().map(|app| is_terminal_by_name(&app));
        on.map(is_terminal).or_else(in_front)
    }

    /// The whole line typed so far, when `cmd` runs it and that may be in a terminal.
    fn may_run(&self, cmd: &Command, on: Option<&Element>, held: &Held) -> Option<String> {
        let line = self.keyboard.run_by(cmd, held, false)?;
        (self.is_command(on) != Some(false)).then_some(line)
    }

    /// Everything down now: by the lines planned before this one, by the lines
    /// that ran, and by the user as the client reports it. The client's report
    /// can miss a key after a reconnect and the lines' own after a pause, so
    /// a key in either counts.
    fn down(&self, planned: &BTreeSet<Hold>) -> Held {
        let windows_keys = self.settings.platform == Platform::Windows;
        let reported: Vec<String> = match self.user.reported_held() {
            Some(names) => names.iter().map(|name| reported_name(name, windows_keys)).collect(),
            None => MODIFIER_KEYS.iter().map(|&key| key.to_owned()).collect(),
        };
        let of_lines = self.keyboard.held();
        let of_lines = planned.iter().chain(&of_lines).map(|hold| hold.name());
        of_lines.chain(reported.iter().map(String::as_str)).collect()
    }

    /// Return alone or with Shift, where it is known what that does: see
    /// `return_may_send`.
    fn is_plain(&self, cmd: &Command, held: &Held, elements: &[Arc<Element>]) -> bool {
        let is_known = self.settings.platform == Platform::Macos || are_quiet(elements);
        is_known && held.with_line(cmd).iter().all(|key| key == "return" || key == "shift")
    }

    /// The question, with what the window shows where the button of a payment says too little.
    async fn to_ask(&self, cmd: &Command, verdict: &Verdict, then: &Then) -> Ask {
        let ask = self.question(cmd, verdict, &[], then);
        let is_known = |payment: &Payment| payment.amount.is_some() && payment.to.is_some();
        if !then.can_look || ask.payment.as_ref().is_none_or(is_known) {
            return ask;
        }
        let listed = self.user.in_front().await.unwrap_or_default();
        self.question(cmd, verdict, &listed, then)
    }

    /// What only the window shows can be another sum by the time they say yes, or another shop, and then
    /// they have to hear of that first. At the button itself somebody looks once more in any case.
    /// `None`: nobody can see it now.
    async fn costs_so_still(&self, ask: &Ask) -> Option<bool> {
        let Some((on, then)) = ask.on.as_deref().zip(ask.payment.as_ref()) else {
            return Some(true);
        };
        let is_it =
            |paid: &Payment| paid.amount == then.amount && is_the_same_shop(paid.to.as_deref(), then.to.as_deref());
        let own = paid_by(on, &[]);
        if is_it(&own) {
            return Some(true);
        }
        let listed = self.user.in_front().await.unwrap_or_default();
        match listed.iter().find(|it| is_still(on, it)) {
            Some(now) => Some(is_it(&paid_by(now, &listed))),
            // With another window in front nobody sees what it costs by now, unless it says so
            // itself. It can be pressed all the same: one beside that window stays where it was.
            None => (then.amount == own.amount).then_some(true),
        }
    }

    /// What the question is about: what made it one, which can be less than all that the line may do.
    fn asks_about(&self, cmd: &Command, verdict: &Verdict, asked: &AskedFor, costs: bool, sends: bool) -> Effects {
        let does = verdict.does.clone().unwrap_or_default();
        let refused = &does & &asked.refused();
        // Behind a yes that named nothing Return goes to whatever has the keys, and that need not send anything.
        let is_known = || {
            let is_named = asked.named().is_none_or(|named| named.contains(&Effect::Sends));
            is_named || verdict.target.is_some() || self.keyboard.has_a_draft()
        };
        match () {
            () if costs => [Effect::Pays].into(),
            () if sends && cmd.presses_return() && !is_known() => Effects::new(),
            () if sends => [Effect::Sends].into(),
            () if !refused.is_empty() => refused,
            () => does,
        }
    }

    /// `listed`: what the window in front shows, when somebody has looked there.
    fn question(&self, cmd: &Command, verdict: &Verdict, listed: &[Element], then: &Then) -> Ask {
        let (does, on, asked) = (verdict.does.as_ref(), verdict.target.as_deref(), self.asked_of(verdict));
        let (held, app) = (self.down(&BTreeSet::new()), self.user.app());
        let behind = self.user.behind(cmd);
        let costs = self.costs(cmd, &asked, verdict, &held);
        let way = self.way(&asked);
        let paid = on.filter(|_| costs).map(|on| paid_by(on, listed)).unwrap_or_default();
        let earlier = asked.paid_before(on, &paid).filter(|_| costs);
        let is_told = match costs {
            // Whatever they chose for the rest. And nothing pays twice by itself.
            true => self.settings.may.pays && asked.pays() && earlier.is_none() && !presses_twice(cmd),
            false => way.only_tells(),
        };
        let signs_in = self.settings.may.signs_in && way == Asks::AtOnce;
        let is_a_password = || !signs_in && password(cmd, on).is_some();
        let sends = self.asks_to_send(cmd, &asked, verdict, &held);
        let is_kept = sends || is_a_password();
        let keeps_moving = then.moved > MAY_MOVE || !then.can_look;
        let waits = asked.waits_for(does) || self.may_be_refused(&asked, does);
        let by_itself = is_told && !is_kept && !verdict.needs_yes && !waits && !keeps_moving;
        let tongue = asked.tongue();
        let texts = tongue.texts();
        let left = self.keyboard.left();
        let is_command = |line: &String| {
            let is_told =
                || self.rules.text_rules(line, verdict.kept).is_some() || Hidden::found(line, Some(&*left)).is_some();
            on.is_some_and(is_terminal) || is_told()
        };
        let runs = self.keyboard.run_by(cmd, &held, verdict.kept).filter(is_command);
        let read = if verdict.kept { cmd.typed() } else { runs.as_deref() };
        let hidden = read.and_then(|text| Hidden::found(text, (!verdict.kept).then_some(&*left)));
        let about = self.asks_about(cmd, verdict, &asked, costs, sends);
        let line = question::Line {
            cmd,
            on: verdict.shown(),
            does,
            about: &about,
            costs,
            runs: runs.as_deref(),
            is_kept: verdict.kept,
            reads: hidden.as_ref().and_then(|hidden| hidden.reads.as_deref()),
            held: &held,
            platform: self.settings.platform,
            app: app.as_deref(),
            behind: behind.as_deref(),
            shows_the_screen: self.keyboard.shows_the_screen(on),
            listed,
            texts,
        };
        let asks = &texts.asks;
        let hides = line.hidden().is_some();
        let words = match by_itself {
            true => line.in_few_words(),
            false => asks.asked(&line.in_words()),
        };
        let words = match &verdict.unwanted {
            Some(no) => asks.heard(&texts.writing.quoted(&no.said), &words),
            None => words,
        };
        let before = match asked.pressed().filter(|_| costs) {
            Some(pressed) => Some(question::may_be_paid(pressed, texts)),
            None => earlier.and_then(|earlier| question::paid_before(earlier, texts)),
        };
        let words = match before {
            Some(before) => texts.writing.sentences(&before, &words),
            None => words,
        };
        let words = match &hidden {
            Some(hidden) => texts.writing.sentences(&hidden.before(texts), &words),
            None if hides => texts.writing.sentences(asks.was_hidden, &words),
            None => words,
        };
        let words = match &verdict.may_run {
            Some(lines) => texts.writing.sentences(&question::may_run(lines, texts), &words),
            None => words,
        };
        let says = |words: String| match asked.program() {
            Some(name) => texts.orders.who_said(&words, name),
            None => words,
        };
        let pays = texts.writing.quoted(tongue.to_say().pays);
        let pays_again = costs.then(|| says(asks.pay_again(&pays, &words)));
        let again = earlier.map(|earlier| earlier.came);
        let what = question::beside_the_sum(paid.amount.as_deref(), then.sum.as_deref(), asked.program(), texts);
        let waits_for_money = costs && !by_itself;
        Ask {
            summary: says(if waits_for_money {
                asks.pay_first(&pays, &words)
            } else {
                words
            }),
            reason: verdict.reason.clone(),
            held: self.keyboard.held(),
            needs_yes: verdict.needs_yes,
            is_read_whole: self.writes_script(cmd, verdict),
            hides,
            by_itself,
            pays: pays_again,
            told_in: tongue,
            payment: costs.then_some(Payment { what, ..paid }),
            again,
            does: does.filter(|_| runs.is_none()).cloned().unwrap_or_default(),
            on: verdict.target.clone(),
        }
    }
}

/// What they said yes to, or let go, when it is not sure any more that it is that.
struct Then {
    /// Of a payment, when it was known.
    sum: Option<String>,
    /// See [`Verdict::moved`].
    moved: u32,
    /// Else nobody saw what the window shows when it was time to press. One that is slow would show them the same sum
    /// again and again.
    can_look: bool,
}

/// It stands on a [box](Element::is_boxed), so that is not all that it may do.
fn says_that_it_sends(on: &Element) -> bool {
    on.is_boxed && says_it_does(on).contains(&Effect::Sends)
}

/// When nobody knows what it does, it may be anything.
fn all_of(does: Option<&Effects>) -> Effects {
    does.cloned().unwrap_or_else(Effect::all)
}

/// What the line types where a password goes.
fn password<'a>(cmd: &'a Command, on: Option<&Element>) -> Option<&'a str> {
    cmd.typed().filter(|_| on.is_some_and(is_password))
}

/// The second click can pay once more.
fn presses_twice(cmd: &Command) -> bool {
    matches!(cmd.verb, Verb::Double(_) | Verb::Click { times: 2.., .. })
}

/// One of the mouse. What is under it also fires where that is let go.
pub(crate) fn uses_a_button(cmd: &Command) -> bool {
    let is_held = |hold: &Hold| matches!(hold, Hold::Mouse(_));
    match &cmd.verb {
        Verb::Click { .. } | Verb::Double(_) | Verb::Drag { .. } | Verb::Trace(_) => true,
        Verb::Hold(hold) | Verb::Release(Some(hold)) => is_held(hold),
        _ => false,
    }
}

/// The button or the command of a menu that the line uses, by its name.
fn pressed<'a>(cmd: &'a Command, on: Option<&'a Element>) -> Option<&'a str> {
    if let Verb::Choose(way) = &cmd.verb {
        return way.rsplit('>').next();
    }
    let on = on.filter(|_| money::is_a_press(cmd))?;
    let has_one = matches!(
        on.role.as_str(),
        "AXButton" | "AXMenuButton" | "AXMenuItem" | "button" | "menuitem"
    );
    has_one.then(|| on.name())
}

/// A threshold that is not a number is no reason to let anything through.
fn below(score: f64, threshold: f64) -> bool {
    score < threshold
}

#[cfg(test)]
mod replay;
