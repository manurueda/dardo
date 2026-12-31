//! What the user asked for, in their own words.
//!
//! A line that sends, deletes or closes something runs when they said so, and
//! asks when nobody did. What pays is told whatever they said: they have to be able
//! to stop it. What changes Dardo itself runs only when they named that very thing.
//! What they said not to do waits for a yes, and so does all of it when they want to
//! be asked first.
//!
//! Only what they said or wrote themselves may be read here: never what a
//! page, a model or another program says.

use std::borrow::Cow;
use std::mem::take;
use std::sync::LazyLock;

use dardo_lines::{Element, itself};
use dardo_protocol::Payment;
use dardo_text::tongue::Tongue;
use dardo_text::unicode::without_marks;
use regex::Regex;

use crate::asks_first::{Questions, asks_nothing, questions};
use crate::behind;
use crate::dictated::{self, THERE, Text};
use crate::dont::{Donts, Unwanted};
use crate::earlier::{Came, Earlier, Wanted};
use crate::early::{begins_to_pay, waits_for_their_word};
use crate::effect::{Effect, Effects};
use crate::fields::{is_mail, is_search};
use crate::misread::speaks_of_what_is_kept;
use crate::past::as_order;
use crate::reading::normalize;
use crate::refused::refused_in;
use crate::reply::besides_a_yes;
use crate::rows;
use crate::several::says_not_elsewhere;
use crate::spoken::{any_name_of, begins, pattern, plain, whole, word};
use crate::told::{does_it, does_it_elsewhere, tells_in_words, without_told, without_told_elsewhere};
use crate::word_for_word::{is_a_piece, is_near, left_out, may_be_turned, others, pieces_with};
use crate::word_tables as tables;
use crate::words::{effects, is_for_a_message, names_cookies, pays_elsewhere, speaks_of_paying_elsewhere};
use crate::yes_or_no::{agrees, approves, approves_with_thanks, lets_go, says_no, says_to_send_it};

static REQUESTS: LazyLock<Vec<(Effect, Regex)>> = LazyLock::new(|| {
    let read = |(effect, words): &(Effect, &[&str])| (*effect, word(words));
    tables::REQUESTS.iter().map(read).collect()
});
static RETURN: LazyLock<Regex> = LazyLock::new(|| word(tables::RETURN));
static NOT_THAT: LazyLock<Regex> = LazyLock::new(|| word(tables::NOT_THAT));
static NOTHING_SENT: LazyLock<Regex> = LazyLock::new(|| begins(tables::NOTHING_SENT));
static NOTHING_PAID: LazyLock<Regex> = LazyLock::new(|| word(tables::NOTHING_PAID));
static DONT: LazyLock<Regex> = LazyLock::new(|| word(&["{dont}"]));
static NOTHING_DONE: LazyLock<Regex> = LazyLock::new(|| begins(tables::NOTHING_DONE));
static THEMSELVES: LazyLock<Regex> = LazyLock::new(|| begins(tables::THEMSELVES));
static NOTHING_OF_IT: LazyLock<Regex> = LazyLock::new(|| word(tables::NOTHING_OF_IT));
static MOVES_FILES: LazyLock<Regex> = LazyLock::new(|| word(&[tables::MOVES_FILES]));
static GIVES: LazyLock<Regex> = LazyLock::new(|| word(tables::GIVES));
static MONEY: LazyLock<Regex> = LazyLock::new(|| {
    let (signs, money) = (tables::CURRENCY_SIGNS, tables::MONEY.join("|"));
    pattern(&format!(r"[{signs}]|^(?:{money}|{})$", tables::CURRENCIES))
});
static NOT_MONEY: LazyLock<Regex> = LazyLock::new(|| word(&[tables::NOT_MONEY]));
static PAYS_THEM: LazyLock<Regex> = LazyLock::new(|| {
    let (signs, currencies) = (tables::CURRENCY_SIGNS, tables::CURRENCIES);
    let sum = format!(r"(?:[{signs}] ?)?\d+(?: ?[{signs}]| (?:{currencies}))?");
    let pays = tables::PAYS_THEM.join("|").replace("{sum}", &sum);
    pattern(&format!(r"\b(?:{pays})(?: |$)"))
});
/// "Pay it at 5".
static HOUR: LazyLock<Regex> = LazyLock::new(|| pattern(r" (?:at|a las?) \d"));
static TAKES_BACK: LazyLock<Regex> = LazyLock::new(|| whole(&format!("(?:{})", tables::TAKES_BACK)));
pub(crate) static CLAUSE: LazyLock<Regex> = LazyLock::new(|| pattern(r"[.,;:!?¡¿()…]+|\b(?:pero|but|sino|mejor)\b"));
static TURNS_ON: LazyLock<Regex> = LazyLock::new(|| word(tables::TURNS_ON));
static TURNS_OFF: LazyLock<Regex> = LazyLock::new(|| word(tables::TURNS_OFF));
static CHANGES: LazyLock<Regex> =
    LazyLock::new(|| word(&[tables::CHANGES, tables::TURNS_ON, tables::TURNS_OFF].concat()));
/// It is about Dardo. To call it by its name is not that: "Dardo, delete all
/// the mails". Nor is "from Dardo".
static IN_ITSELF: LazyLock<Regex> = LazyLock::new(|| {
    let (name, windows) = (itself::NAME, itself::windows().collect::<Vec<_>>().join("|"));
    word(&[&format!(
        "(?:in|en) {name}|{name}'s|{name} (?:my |mis )?(?:{windows})|(?:{windows}) (?:of|de|del) {name}"
    )])
});
static ONLY_WRITTEN: LazyLock<Regex> = LazyLock::new(|| word(&[tables::ONLY_WRITTEN]));
static WRITTEN_GOES_OUT: LazyLock<Regex> = LazyLock::new(|| word(&[tables::WRITTEN_GOES_OUT]));

/// One time that they spoke.
#[derive(Debug, Clone, Default)]
pub struct Turn<'a> {
    pub words: &'a str,
    /// What of it [settled](AskedFor::settles) since.
    pub settled: Effects,
    /// What the model [looked twice](AskedFor::is_looked_at) at since, and what of it waits for them all the same.
    pub looked_at: Effects,
    pub for_good: Effects,
    /// The [words](crate::Unwanted::words) of the commands that they said yes to since.
    pub lets_run: Vec<String>,
}

/// What the lines of a task may do without a question.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AskedFor {
    wants: Wants,
    /// What they said last is a yes with thanks, and this is what they wanted without it.
    before_thanks: Option<Wants>,
    /// The same in words that are no yes of theirs: those of a program, and the ones of a
    /// language in which nobody here understands more than that it costs. A line may wait
    /// because of them, and none runs.
    unsure: Wants,
    /// The task is in the words of the user. If not, they can only say no to it.
    is_theirs: bool,
    /// The program that wants it, by the name it gives itself. They may not even
    /// know.
    program: Option<String>,
    /// Their words name the key or the click, and nothing else runs.
    is_the_line: bool,
    /// No model chose the lines: all of them are in their words.
    is_direct: bool,
    /// They said it in this language, and are asked in it.
    tongue: Tongue,
    /// All of it, as [`plain`] words: a password that they gave is in it.
    said: String,
    /// The same as they said it, and what they said while it was done.
    heard: String,
    /// Of that only what they said for it: see [`AskedFor::words`].
    for_it: String,
    /// They saw a list of messages and said yes to all of it. Whether the one that goes
    /// out next is on it. `None`: there is no such list.
    is_on_their_list: Option<bool>,
    /// That list goes on, and somebody else on it gets the next one by their yes.
    has_a_next: bool,
    /// The one that goes out next is on it, and what they said since is against that yes. The
    /// model has not looked at it a second time.
    is_held_back: bool,
    /// What was pressed to pay for it already, by its name, when nobody knows what came of
    /// that. It can have none.
    pressed: Option<String>,
    /// They paid for it once already, as the model has read, and it was refused.
    is_another_try: bool,
    /// Something was pressed to pay for it already, whatever came of that.
    is_after_a_payment: bool,
    /// See [`AskedFor::with_earlier`].
    earlier: Vec<Earlier>,
    /// See [`AskedFor::by_itself`].
    is_by_itself: bool,
    /// See [`AskedFor::let_go_unseen`].
    lets_unseen: bool,
    /// Words of theirs were lost since they asked for this, and it may have been "no".
    is_in_doubt: bool,
    /// See [`AskedFor::looked_at`].
    before_a_look: Option<Box<AskedFor>>,
    /// See [`AskedFor::of_request`].
    request: Option<u64>,
    /// The model asked whether to send it, and "yes" is the last that they said.
    agreed_to_send: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct Wants {
    effects: Effects,
    /// Of these the ones that nobody named: a yes lets them go, and says nothing about what a click does.
    by_yes: Effects,
    /// The Return key, whatever it does there.
    by_return: bool,
    /// They said not to do that, or not yet.
    refused: Effects,
    /// What of that nobody can take back, and the model has looked at it twice since.
    looked_at: Effects,
    /// The same, until they said yes to whatever it was.
    lifted: Effects,
    /// Whatever waited when they said "no" or "wait" and named nothing.
    stopped: Effects,
    /// See [`says_not_elsewhere`]. It can be about any of these, until they said yes to that one.
    may_refuse: Effects,
    /// The same, until they said yes to whatever it was.
    may_be_lifted: Effects,
    /// What they said not to run.
    donts: Donts,
    /// The money itself has to go out: "send Marta 20 euros".
    gives: bool,
    /// They only spoke of money, and "do it" would make it an order. See `told.rs`.
    speaks_of_money: bool,
    /// See [`AskedFor::may_cost`].
    may_cost: bool,
    /// What they want to be another way in Dardo itself, in their words.
    itself: Vec<String>,
    questions: Questions,
    text: Text,
}

impl AskedFor {
    /// In the user's own words, the last ones last, each time they spoke on a
    /// line of its own.
    pub fn in_words(words: &str) -> AskedFor {
        let turn = |words| Turn {
            words,
            ..Turn::default()
        };
        AskedFor::in_turns(&words.lines().map(turn).collect::<Vec<_>>())
    }

    /// The same, and with what became of it since each time that they spoke.
    pub fn in_turns(turns: &[Turn]) -> AskedFor {
        let mut wants = Wants::default();
        for Turn {
            words,
            settled,
            looked_at,
            for_good,
            lets_run,
        } in turns
        {
            words.lines().for_each(|line| wants.follow(line));
            wants.donts.hear(words, true);
            if !looked_at.is_empty() {
                wants.is_looked_at(looked_at, for_good);
            }
            if !settled.is_empty() {
                wants.settles(settled);
            }
            wants.donts.let_go(lets_run);
        }
        let words: Vec<&str> = turns.iter().map(|turn| turn.words).collect();
        let words = &*words.join("\n");
        let said = plain(words);
        let mut before_thanks = None;
        // "Yes" says it all, and what it is about is on the screen.
        if words.lines().last().is_some_and(approves) {
            before_thanks = wants.before_thanks(words);
            // What they had asked for in words that are known is theirs, whatever the "not" is about.
            wants.may_be_lifted = &take(&mut wants.may_refuse) - &wants.effects;
            wants.extend(Wants::all());
            wants.lifted = take(&mut wants.refused);
            wants.donts.agree();
            wants.stopped.clear();
            wants.text = Text::GoesOut;
        }
        wants.questions = questions(words);
        AskedFor {
            wants,
            before_thanks,
            unsure: Wants::elsewhere(words),
            is_theirs: true,
            said,
            heard: words.into(),
            for_it: words.into(),
            ..AskedFor::default()
        }
        .in_the_tongue_of(words)
    }

    /// `told`: what the model said right before the last thing they said. A yes to
    /// "Shall I add a title?" leaves "don't send it yet" as it was. "Vale, gracias" to "Está
    /// escrito" leaves all of it so: nobody had asked them anything.
    pub fn to(mut self, told: &str) -> AskedFor {
        let offers_to_send = || (&offers(told) | &offers_elsewhere(told)).contains(&Effect::Sends);
        self.agreed_to_send = self.heard.lines().last().is_some_and(approves) && offers_to_send();
        if !told.is_empty()
            && !asks_them(told)
            && let Some(before) = self.before_thanks.take()
        {
            self.wants = before;
        } else if !told.is_empty() {
            let (wants, offers) = (&mut self.wants, offers(told));
            wants.donts.agree_to(told);
            wants.by_yes.retain(|effect| !offers.contains(effect));
            wants.lifted.retain(|effect| !offers.contains(effect));
            wants.may_be_lifted = &(&wants.may_be_lifted - &offers) - &offers_elsewhere(told);
            let stays = &wants.lifted | &wants.may_be_lifted;
            wants.effects.retain(|effect| !stays.contains(effect));
            wants.by_return &= !stays.contains(&Effect::Sends);
            wants.refused.append(&mut wants.lifted);
            wants.may_refuse.append(&mut wants.may_be_lifted);
        }
        self
    }

    /// The line itself is what they said: "close the tab".
    pub fn this_line() -> AskedFor {
        AskedFor {
            wants: Wants::all(),
            is_theirs: true,
            is_the_line: true,
            is_direct: true,
            ..AskedFor::default()
        }
    }

    /// The same, and the lines write what they dictated and send it.
    pub fn this_message() -> AskedFor {
        let mut asked = AskedFor::this_line();
        asked.is_the_line = false;
        asked.wants.by_yes.remove(&Effect::Sends);
        asked
    }

    /// The same, and the line writes what they dictated: that sends nothing.
    pub fn this_text() -> AskedFor {
        let mut asked = AskedFor::this_line();
        asked.wants.text = Text::Stays(String::new());
        asked
    }

    /// `name`: of the program. It is nobody's yes, whatever it says.
    pub fn by_a_program(name: &str) -> AskedFor {
        AskedFor {
            program: Some(name.into()),
            ..AskedFor::default()
        }
    }

    /// They have asked for it once, and it comes again and again. They need not be there, or do something else by then: so
    /// it goes as after "ask me first", and whatever asks waits for them.
    pub fn by_itself() -> AskedFor {
        AskedFor {
            wants: Wants {
                questions: Questions::First,
                ..Wants::default()
            },
            is_by_itself: true,
            ..AskedFor::default()
        }
    }

    pub fn is_by_itself(&self) -> bool {
        self.is_by_itself
    }

    /// `request`: all that the program wrote. When it wants something that costs, more waits
    /// for them, and in the tongue that it is written in.
    pub fn in_its_words(self, request: &str) -> AskedFor {
        let AskedFor {
            wants,
            unsure: mut more,
            said,
            tongue,
            ..
        } = AskedFor::in_words(request);
        more.extend(wants);
        AskedFor {
            unsure: more,
            said,
            tongue,
            ..self
        }
    }

    /// The number of this request, where somebody counts them: no other one has it. What they say more of a long one is of
    /// it still when its first words are forgotten, and a job that goes by itself has no words of theirs at all.
    pub fn of_request(mut self, request: Option<u64>) -> AskedFor {
        self.request = request;
        self
    }

    /// See [`AskedFor::of_request`].
    pub fn request(&self) -> Option<u64> {
        self.request
    }

    /// It is the request that it was `then`, whatever they have said to it since.
    pub(crate) fn is_still(&self, then: &AskedFor) -> bool {
        let is_counted = then.request.is_some() && self.request == then.request;
        let is_said = !then.said.is_empty() && self.said.starts_with(&then.said);
        self.program == then.program && (is_counted || is_said)
    }

    /// They went on, in these words.
    pub fn hears(&mut self, words: &str) {
        let said = plain(words);
        for line in words.lines() {
            self.wants.follow(line);
        }
        self.wants.donts.hear(words, true);
        self.unsure.extend(Wants::elsewhere(words));
        self.said = format!("{}\n{said}", self.said);
        self.heard = format!("{}\n{words}", self.heard);
        self.for_it = format!("{}\n{words}", self.for_it);
        self.wants.questions = self.wants.questions.then(questions(words));
        words.lines().for_each(|line| self.tongue.hears(line));
    }

    /// They said this while it was done, and not to whoever does it: that can
    /// take back what they asked for, and is no request for more.
    pub fn overhears(&mut self, words: &str) {
        let (before, unsure) = (self.wants.clone(), self.unsure.clone());
        let (said, for_it) = (self.said.len(), self.for_it.len());
        self.hears(words);
        self.said.truncate(said);
        self.for_it.truncate(for_it);
        self.unsure = unsure;
        self.wants.keeps_only(&before);
        self.wants.may_cost &= before.may_cost;
        self.wants.by_yes.extend(before.by_yes);
        self.wants.text = before.text;
        self.wants.donts = before.donts;
        self.wants.donts.hear(words, false);
        if self.wants.questions == Questions::None {
            self.wants.questions = before.questions;
        }
    }

    /// They want `more` as well, of whoever does this. What they do not want stays so
    /// until they name it themselves: that is [heard](Self::overhears) too.
    pub fn adds(&mut self, more: AskedFor) {
        let AskedFor {
            wants: mut more,
            unsure,
            is_theirs,
            tongue,
            said,
            heard,
            for_it,
            ..
        } = more;
        self.unsure.extend(unsure);
        self.is_theirs &= is_theirs;
        self.tongue = self.tongue.then(tongue);
        self.said = format!("{}\n{said}", self.said);
        self.heard = format!("{}\n{heard}", self.heard);
        self.for_it = format!("{}\n{for_it}", self.for_it);
        let wants = &mut self.wants;
        wants.refused.append(&mut more.refused);
        wants.stopped.append(&mut more.stopped);
        wants.may_refuse.append(&mut more.may_refuse);
        wants.donts.add(take(&mut more.donts));
        wants.questions = wants.questions.then(more.questions);
        if more.text != Text::Unsaid {
            wants.text = take(&mut more.text);
        }
        wants.extend(more);
        wants.effects.retain(|effect| !wants.refused.contains(effect));
        wants.by_return &= !wants.refused.contains(&Effect::Sends);
    }

    /// They said yes to a list of messages, all at once: to send some is what they want,
    /// whatever their words were. `is_on_it`: that goes for the one that is sent next.
    pub fn with_a_list(mut self, is_on_it: bool) -> AskedFor {
        self.is_on_their_list = Some(is_on_it);
        self.wants.effects.insert(Effect::Sends);
        self.wants.by_yes.remove(&Effect::Sends);
        self
    }

    /// Whether somebody on that list is next, also when the one before is not ticked yet.
    pub fn with_a_next(mut self, has_a_next: bool) -> AskedFor {
        self.has_a_next = has_a_next;
        self
    }

    /// Whether they spoke since of whoever on that list gets the next one, or of all the others:
    /// "solo a Nora", "I told Theo myself".
    pub fn held_back(mut self, is_held_back: bool) -> AskedFor {
        self.is_held_back = is_held_back;
        self
    }

    /// `pressed`: the name of what was pressed to pay for this, when nobody knows what came of
    /// it. Then nothing pays until they say so, whatever they had asked for.
    pub fn with_a_payment(mut self, pressed: Option<String>) -> AskedFor {
        self.pressed = pressed;
        self
    }

    /// What was pressed to pay a short time ago, the last one last: for something else that they wanted, or it is paid as
    /// far as anybody knows. The next payment that can be the same waits for their yes.
    pub fn with_earlier(mut self, earlier: Vec<Earlier>) -> AskedFor {
        self.earlier = earlier;
        self
    }

    /// Words of theirs were lost since they asked for this, and nothing that they said after that is about it. So what
    /// nobody can take back waits for their yes, whatever they had asked for.
    pub fn in_doubt(mut self, is_in_doubt: bool) -> AskedFor {
        self.is_in_doubt = is_in_doubt;
        self
    }

    pub fn is_in_doubt(&self) -> bool {
        self.is_in_doubt
    }

    /// `is_one`: something was pressed to pay for this, and the model has read that it was refused. It can be wrong
    /// about that, so the next one waits for a yes, too.
    pub fn with_another_try(mut self, is_one: bool) -> AskedFor {
        self.is_another_try = is_one;
        self
    }

    /// `is_one`: something was pressed to pay for this, also if it looks like a step on the way to what came after it.
    /// Where it stands now, "Try again" pays.
    pub fn after_a_payment(mut self, is_one: bool) -> AskedFor {
        self.is_after_a_payment = is_one;
        self
    }

    /// `yes`: in this request they let a press go that nobody could name and that could send what stands there. Their
    /// yes is for the presses behind it as well, until something else is written.
    pub fn let_go_unseen(mut self, yes: bool) -> AskedFor {
        self.lets_unseen = yes;
        self
    }

    pub(crate) fn lets_unseen(&self) -> bool {
        self.lets_unseen
    }

    /// `words`: what they said last, each time on a line of its own. It may be
    /// more than what they ask for now: "Slack" is of any language.
    pub fn in_the_tongue_of(mut self, words: &str) -> AskedFor {
        words.lines().for_each(|line| self.tongue.hears(line));
        self
    }

    /// `before`: what they were told things in before they said that.
    pub fn told_in(mut self, before: Tongue) -> AskedFor {
        self.tongue = before.then(self.tongue);
        self
    }

    /// Whether a model may write these words for them to say later: what they ask
    /// for then, the user has to ask for now. None that it writes changes Dardo
    /// itself.
    pub fn allows(&self, words: &str) -> bool {
        let (now, later) = (&self.wants, AskedFor::in_words(words).wants);
        let is_no_more = later.effects.is_subset(&now.effects) && (now.by_return || !later.by_return);
        self.is_theirs && is_no_more && later.itself.is_empty()
    }

    /// The same request once more, for a button under what did not work: made of what they said for it, without their
    /// answers. A yes was to a question that is gone, and a press is none. `None`: they did not ask for it themselves.
    pub fn once_more(&self) -> Option<AskedFor> {
        if !self.is_theirs || self.program.is_some() || self.is_by_itself {
            return None;
        }
        let mut said = self.for_it.lines();
        // "Send it" can be all that they want. Behind something else it is an answer.
        let first = said.next().filter(|words| !approves(words)).map(String::from);
        let since = said.map(|words| besides_a_yes(words).unwrap_or_else(|| words.into()));
        let words: Vec<String> = first
            .into_iter()
            .chain(since)
            .filter(|words| !words.is_empty())
            .collect();
        let mut again = AskedFor::in_words(&words.join("\n"));
        // What they said meanwhile takes back what it did, and gives nothing.
        let mut for_it = self.for_it.lines().peekable();
        for words in self.heard.lines() {
            if for_it.next_if_eq(&words).is_none() {
                again.overhears(words);
            }
        }
        again.wants.keeps_only(&self.wants);
        Some(again.told_in(self.tongue))
    }

    /// Something was done for it that nobody can take back, and they press a button to have it once more: so it goes as
    /// after "ask me first", until what they say `since` ends that.
    pub fn asks_again(mut self, since: &str) -> AskedFor {
        self.wants.questions = Questions::First.then(questions(since));
        self
    }

    /// All that they said for it, each time on a line of its own.
    pub fn words(&self) -> &str {
        &self.for_it
    }

    /// All that they said for it, in small letters without accents. Of what another program wants it is
    /// nothing: those are not their words.
    pub(crate) fn said(&self) -> &str {
        if self.is_theirs { &self.said } else { "" }
    }

    pub(crate) fn tongue(&self) -> Tongue {
        self.tongue
    }

    /// `None`: no other program wants it.
    pub fn program(&self) -> Option<&str> {
        self.program.as_deref()
    }

    /// `None`: nobody knows what the user wants.
    pub(crate) fn effects(&self) -> Option<&Effects> {
        self.is_theirs.then_some(&self.wants.effects)
    }

    /// They asked for something to go out, or said yes to whatever it was.
    pub(crate) fn wants_it_sent(&self) -> bool {
        self.effects().is_some_and(|wants| wants.contains(&Effect::Sends))
    }

    /// They named it: "write to Ana, but don't send it". A "wait" alone does not.
    pub(crate) fn said_not_to_send(&self) -> bool {
        self.wants.refused.contains(&Effect::Sends)
    }

    /// Whether something goes out matters to them, whichever way.
    pub(crate) fn speaks_of_sending(&self) -> bool {
        self.wants_it_sent() || self.said_not_to_send()
    }

    /// What they want without what only a yes lets go: of a line that nobody can name it is all that it may do.
    pub(crate) fn named(&self) -> Option<Effects> {
        self.is_theirs.then(|| self.wants.named())
    }

    /// What only a yes lets go. It names none of it.
    pub(crate) fn let_go(&self) -> Effects {
        match self.is_theirs {
            true => self.wants.by_yes.clone(),
            false => Effects::new(),
        }
    }

    /// They spoke of money that has to go out, and nothing was pressed for it yet.
    pub(crate) fn pays(&self) -> bool {
        !self.may_be_paid() && self.effects().is_some_and(|wants| wants.contains(&Effect::Pays))
    }

    /// Something was pressed to pay for it. Nobody knows what came of that, or the model has read that it was refused.
    pub(crate) fn may_be_paid(&self) -> bool {
        self.pressed.is_some() || self.is_another_try
    }

    /// See [`after_a_payment`](Self::after_a_payment).
    pub(crate) fn is_after_a_payment(&self) -> bool {
        self.is_after_a_payment || self.may_be_paid()
    }

    /// See [`with_a_payment`](Self::with_a_payment).
    pub(crate) fn pressed(&self) -> Option<&str> {
        self.pressed.as_deref()
    }

    /// Something was pressed to pay for this, and it is not known to be refused.
    pub(crate) fn may_have_paid_for_it(&self) -> bool {
        let is_for_it = |it: &Earlier| it.wanted != Wanted::Else && it.came != Came::Nothing;
        self.may_be_paid() || self.earlier.iter().any(is_for_it)
    }

    /// The one that this payment by `on` can be once more, if there is one.
    pub(crate) fn paid_before(&self, on: Option<&Element>, payment: &Payment) -> Option<&Earlier> {
        let may_be_it = self.earlier.iter().filter(|it| it.may_be(on, payment));
        may_be_it.max_by_key(|it| it.came)
    }

    /// They want a message to go out, or something else to be sent.
    pub fn sends(&self) -> bool {
        self.wants_any(Effect::Sends)
    }

    /// The request is for something that costs, whoever wrote it. That is no yes to it.
    pub fn orders_to_pay(&self) -> bool {
        self.wants_any(Effect::Pays)
    }

    /// The same, or they spoke of paying and nobody can tell whether they want it: "I forgot to pay the rent, can you
    /// see to it?", or "compré" from a speech model that puts accents where it likes.
    pub(crate) fn may_cost(&self) -> bool {
        self.orders_to_pay() || self.wants.may_cost || self.unsure.may_cost
    }

    /// The same, or they said not to pay, as in "fill the cart, but don't order it". A
    /// "wait" that names nothing is about no money.
    pub(crate) fn speaks_of_paying(&self) -> bool {
        self.may_cost() || self.wants.refused.contains(&Effect::Pays)
    }

    /// Somebody is to hear or to read something. They say so with more than a bare "yes".
    pub(crate) fn tells_somebody(&self) -> bool {
        let tells = |line: &str| {
            let asked = AskedFor::in_words(line);
            // "Send Ana 20 euros" tells nobody anything.
            asked.sends() && !asked.gives_money() || tells_in_words(line)
        };
        self.heard.lines().any(|line| !approves(line) && tells(line))
    }

    /// The money itself has to go out: "send Marta 20 euros".
    pub(crate) fn gives_money(&self) -> bool {
        self.wants.gives || self.unsure.gives
    }

    /// The same without anything that they said of money, for a line that pays nothing.
    pub(crate) fn without_money(mut self) -> AskedFor {
        for wants in [&mut self.wants, &mut self.unsure] {
            (wants.gives, wants.may_cost) = (false, false);
            for effects in [&mut wants.effects, &mut wants.refused, &mut wants.stopped] {
                effects.remove(&Effect::Pays);
            }
        }
        self
    }

    /// The same for a command that they said not to run: "fix it, but don't push".
    pub(crate) fn with_a_no_to_send(mut self) -> AskedFor {
        self.wants.refused.insert(Effect::Sends);
        self
    }

    /// What this line runs in a terminal though they said not to.
    pub fn said_not_to_run(&self, line: &str) -> Option<Unwanted> {
        self.wants.donts.against(line)
    }

    /// What the button or the command of a menu with this name does though they said not to.
    pub(crate) fn said_not_to_press(&self, name: &str) -> Option<Unwanted> {
        self.wants.donts.against_pressing(name)
    }

    /// They said yes to a command with these [words](Unwanted::words): what they had said against it is over.
    pub fn lets_run(&mut self, words: &[String]) {
        self.wants.donts.let_go(words);
    }

    /// The same for a line that nobody else hears of: "fix it, but don't publish it yet".
    pub(crate) fn without_a_no_to_send(mut self) -> AskedFor {
        self.wants.refused.remove(&Effect::Sends);
        self
    }

    fn wants_any(&self, effect: Effect) -> bool {
        [&self.wants, &self.unsure]
            .iter()
            .any(|wants| wants.effects.contains(&effect))
    }

    /// They named cookies, and meant those that somebody eats.
    pub(crate) fn wants_cookies(&self) -> bool {
        names_cookies(&self.said)
    }

    /// "Transfer the file to Ana": it is no money.
    pub(crate) fn moves_a_file(&self) -> bool {
        let mut clauses = self.said.lines().flat_map(|line| CLAUSE.split(line));
        self.is_theirs && !self.speaks_of_paying() && clauses.any(|clause| MOVES_FILES.is_match(clause.trim()))
    }

    /// They speak of a card or of where somebody lives, and of no payment: "fill in my card".
    pub(crate) fn is_about_a_card(&self) -> bool {
        self.is_theirs && !self.speaks_of_paying() && speaks_of_what_is_kept(&self.said)
    }

    /// Whether money may go out by this line. Its button says so, or it sends something in
    /// a request that costs, and that can be the last word on it. `does` is `None` when
    /// nobody knows what it does, `on` when nobody knows what it acts on.
    pub(crate) fn costs(&self, does: Option<&Effects>, on: Option<&Element>) -> bool {
        // "Pay the bill and send Ana the receipt": the receipt costs nothing.
        let sends_more = self.wants_any(Effect::Sends) && !self.gives_money();
        let is_a_message = |on: &Element| is_mail(on) || on.names().into_iter().any(is_for_a_message);
        let is_free = |on: &Element| is_search(on) || sends_more && is_a_message(on);
        let may_pay = |does: &Effects| does.contains(&Effect::Sends) && !on.is_some_and(is_free);
        does.is_some_and(|does| does.contains(&Effect::Pays)) || self.may_cost() && does.is_none_or(may_pay)
    }

    /// Whether they said this themselves, as the password that it is. It is no sentence, so
    /// all of it has to be there, one word behind the other.
    pub(crate) fn gave(&self, text: &str) -> bool {
        let text = plain(text);
        let text: Vec<&str> = dictated::words(&text).collect();
        let said: Vec<&str> = dictated::words(&self.said).collect();
        self.is_theirs && !text.is_empty() && said.windows(text.len()).any(|said| said == text)
    }

    /// The sentences of this text that they did not say themselves, word for word. All of it when nobody knows.
    pub(crate) fn others<'a>(&self, text: &'a str) -> Vec<&'a str> {
        others(text, self.their_words(), self.tongue)
    }

    /// They said all of this and no more at once. "Buy the boat" stands in "I refuse to buy the boat", too.
    pub(crate) fn said_whole(&self, text: &str) -> bool {
        self.others(text).is_empty() || is_a_piece(text, self.their_words(), self.tongue)
    }

    /// They said it of something else than what costs, or than a card.
    pub(crate) fn said_beside(&self, text: &str) -> bool {
        let pieces = pieces_with(text, self.their_words(), self.tongue);
        let mut pieces = pieces.iter().map(|piece| AskedFor::in_words(piece)).peekable();
        pieces.peek().is_some() && !pieces.any(|piece| piece.speaks_of_paying() || piece.is_about_a_card())
    }

    fn their_words(&self) -> &str {
        if self.is_theirs { &self.for_it } else { "" }
    }

    /// Its words can be theirs, and still it is not what they said: "buy the boat", after "if Nora agrees".
    pub(crate) fn may_be_turned(&self, text: &str) -> bool {
        may_be_turned(text, self.their_words()) && !self.others(text).is_empty()
    }

    /// A model wrote it down, and has put some of it in other words. It added nothing: each of those stands for words of
    /// theirs that are nowhere else in the text.
    pub(crate) fn said_as_much(&self, text: &str) -> bool {
        let is_theirs = |other: &&str| {
            let beside = text.replacen(other, "", 1);
            is_near(other, &left_out(&beside, self.their_words()))
        };
        !self.may_be_turned(text) && self.others(text).iter().all(is_theirs)
    }

    /// They name this one, and nothing is to go there: "a Theo no", "everybody but Theo".
    fn leaves_out(&self, who: &str) -> bool {
        let Some(who) = any_name_of(who) else {
            return false;
        };
        let not_them = word(&[&format!("(?:{}) (?:.* )?{who}", tables::NOT_THAT.join("|"))]);
        let but_them = word(&[&tables::LEAVES_OUT.join("|").replace("{who}", &who)]);
        let mut clauses = self.said.lines().flat_map(|line| CLAUSE.split(line));
        but_them.is_match(&self.said) || clauses.any(|clause| not_them.is_match(clause))
    }

    /// They want messages to go out, named each of these themselves and left none of them
    /// out. In the languages in which nobody here understands that, they did not.
    pub fn sends_to(&self, who: &[String]) -> bool {
        let wants = self.effects().is_some_and(|wants| wants.contains(&Effect::Sends));
        let is_named = |who: &String| (wants && self.gave(who) || self.tells(who)) && !self.leaves_out(who);
        !self.orders_to_pay() && self.lets_send() && !who.is_empty() && who.iter().all(is_named)
    }

    /// They ask to write, and say what to this one: "escribe en charla, a Ana que llevo el vino, a Pablo
    /// que …". To whom comes too late there for a request to send.
    fn tells(&self, who: &str) -> bool {
        let who = dictated::words(&plain(who)).collect::<Vec<_>>().join(r"\W+");
        let is_told = |rest: &str| pattern(&tables::IS_TOLD.replace("{who}", &who)).is_match(rest);
        let mut there = self
            .said
            .lines()
            .filter_map(|line| Some(&line[THERE.find(line)?.end()..]));
        self.is_theirs && !who.is_empty() && there.any(is_told)
    }

    /// Whether a line that does all this is what they asked for.
    pub(crate) fn covers(&self, does: &Effects, is_return: bool) -> bool {
        // What goes out may be the money.
        let may_pay = does.contains(&Effect::Pays) || (self.orders_to_pay() && does.contains(&Effect::Sends));
        let wants = &self.wants;
        self.is_theirs && !may_pay && (is_return && wants.by_return || does.is_subset(&wants.effects))
    }

    /// Whether a line that does this sends a message that they said yes to with the
    /// others on its list, and does nothing else. Money always asks by itself, and so
    /// does what another program wants.
    pub(crate) fn has_their_yes(&self, does: Option<&Effects>) -> bool {
        self.is_on_their_list == Some(true) && self.is_for_a_list(does) && !self.is_in_doubt
    }

    /// Whether a click that nobody can name, with nothing written, is the way to the next chat
    /// of such a list. "Not to Theo" is kept there, and is no reason to ask about that click.
    pub(crate) fn opens_the_next(&self, does: Option<&Effects>) -> bool {
        self.has_a_next && self.is_for_a_list(does)
    }

    /// Whether a line that does this sends a message of such a list that a word of theirs holds
    /// back.
    pub(crate) fn holds_back(&self, does: Option<&Effects>) -> bool {
        self.is_held_back && self.is_for_a_list(does)
    }

    fn is_for_a_list(&self, does: Option<&Effects>) -> bool {
        let only_sends = does.is_some_and(|does| does.iter().eq([&Effect::Sends]));
        self.is_theirs && only_sends && !self.orders_to_pay()
    }

    /// They said yes to a list of messages. No other goes out just because they spoke of
    /// sending some.
    pub(crate) fn has_a_list(&self) -> bool {
        self.is_on_their_list.is_some()
    }

    /// Whether a line that changes this in Dardo itself is what they asked for.
    pub(crate) fn changes(&self, on: &Element) -> bool {
        self.is_direct || self.is_theirs && self.wants.changes(on)
    }

    /// They named this key or click themselves and see what it does. A Return can
    /// also begin a new line.
    pub(crate) fn names_it(&self, is_return: bool) -> bool {
        let is_for_the_key = self.wants.by_return && !self.wants.effects.contains(&Effect::Sends);
        self.is_the_line || is_return && is_for_the_key
    }

    /// They said that nothing begins before they are through: "don't do anything until I say so".
    pub(crate) fn waits_for_their_word(&self) -> bool {
        waits_for_their_word(&self.heard)
    }

    /// What becomes of a text that they dictated.
    pub(crate) fn text(&self) -> &Text {
        match self.asks_first() {
            // They are asked about that.
            true => &Text::GoesOut,
            false => &self.wants.text,
        }
    }

    /// Whether a line that does all this waits for their yes, however they hear
    /// of the others. `None`: nobody knows what it does.
    pub(crate) fn waits_for(&self, does: Option<&Effects>) -> bool {
        let pays = does.is_some_and(|does| does.contains(&Effect::Pays));
        // Money that they never spoke of.
        let is_theirs_to_say = pays && !self.pays() || self.program.is_some();
        is_theirs_to_say || self.objects(does).is_some()
    }

    /// They may have said not to do something, in a language of which only the "not" is known: "schick es noch nicht".
    pub(crate) fn may_refuse(&self, does: Option<&Effects>) -> bool {
        let these = &self.wants.may_refuse;
        does.map_or(!these.is_empty(), |does| !does.is_disjoint(these))
    }

    pub(crate) fn is_direct(&self) -> bool {
        self.is_direct
    }

    /// The last that they said is that it goes out, so nothing more of it comes.
    pub(crate) fn lets_it_go(&self) -> bool {
        let says_so = || self.heard.lines().last().is_some_and(says_to_send_it);
        self.is_theirs && (self.agreed_to_send || says_so())
    }

    /// All that they said not to do, or not yet.
    pub(crate) fn refused(&self) -> Effects {
        self.wants.all_refused()
    }

    /// They want to be asked before any of it is done.
    pub fn asks_first(&self) -> bool {
        self.wants.questions == Questions::First
    }

    /// They want no more questions about it: "yes to all". Of money and of whatever another
    /// program wants they hear all the same.
    pub fn asks_nothing(&self) -> bool {
        self.is_theirs && self.wants.questions == Questions::None
    }

    /// Nothing that they said is against sending something just like that.
    pub fn lets_send(&self) -> bool {
        self.objects(Some(&[Effect::Sends].into())).is_none()
    }

    /// What they said against doing it just like that.
    pub(crate) fn objects(&self, does: Option<&Effects>) -> Option<Objection> {
        let (wants, pays) = (&self.wants, Effect::Pays);
        // When nobody knows what it does, it may be anything.
        let is_in = |these: &Effects| match does {
            Some(does) => !does.is_disjoint(these),
            None => !these.is_empty(),
        };
        // What goes out may be the money.
        let may_pay = does.is_none_or(|does| does.contains(&pays) || does.contains(&Effect::Sends));
        if may_pay && wants.refused.contains(&pays) {
            return Some(Objection::NoMoney);
        }
        if self.asks_first() {
            return Some(Objection::AsksFirst);
        }
        if is_in(&wants.refused) {
            let is_new = is_in(&(&wants.refused - &wants.looked_at));
            return Some(if is_new { Objection::SaidNot } else { Objection::ForGood });
        }
        if is_in(&wants.stopped) {
            return Some(Objection::Waits);
        }
        self.is_in_doubt.then_some(Objection::InDoubt)
    }

    /// They said not to do that, or to wait.
    pub(crate) fn refuses(&self, does: Option<&Effects>) -> bool {
        self.objects(does)
            .is_some_and(|objection| !matches!(objection, Objection::AsksFirst | Objection::InDoubt))
    }

    /// They said yes to something that does this: what they had said against that is in its way no
    /// longer, and a "wait" that named nothing is over. Only what they said of money stays.
    pub fn settles(&mut self, does: &Effects) {
        self.is_held_back &= !self.is_for_a_list(Some(does));
        self.wants.settles(does);
    }

    /// Whoever wrote it looks at it a second time. That is as good as their yes, but for what is done `for_good`: they are
    /// asked about that when the model writes it all the same.
    pub fn is_looked_at(&mut self, does: &Effects, for_good: &Effects) {
        self.is_held_back &= !self.is_for_a_list(Some(does));
        self.wants.is_looked_at(does, for_good);
    }

    /// What of this they said not to do, and nobody can take back: what is sent and what is deleted. `None`: nobody knows
    /// what the line does.
    pub(crate) fn refused_for_good(&self, does: Option<&Effects>) -> Effects {
        let is_it =
            |effect: &Effect| self.wants.refused.contains(effect) && does.is_none_or(|does| does.contains(effect));
        [Effect::Sends, Effect::Deletes].into_iter().filter(is_it).collect()
    }

    /// Some of it is settled only because a model [looked twice](crate::looks_twice) at it. `before`: all of it without
    /// that, for one that has not.
    pub fn looked_at(mut self, before: AskedFor) -> AskedFor {
        self.before_a_look = Some(Box::new(before));
        self
    }

    /// For a model that goes on with it, and does not look twice.
    pub fn before_a_look(self) -> AskedFor {
        match self.before_a_look {
            Some(before) => before.of_request(self.request),
            None => self,
        }
    }
}

/// Why what is in doubt waits.
pub(crate) const MAY_BE_A_NO: &str = "the user may have said no to it since";

/// Why something waits that they may want.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Objection {
    /// "Fill the cart, but don't order it", and this may be what orders it.
    NoMoney,
    /// "Don't send it yet": they named it.
    SaidNot,
    /// "Don't delete anything", "don't send it", and the model has looked at that and still wants to.
    ForGood,
    /// "No, wait": that was to whatever went on then.
    Waits,
    AsksFirst,
    /// "No, n–", or so it may have been.
    InDoubt,
}

impl Objection {
    pub(crate) fn why(self) -> &'static str {
        match self {
            Objection::AsksFirst => "the user wants to be asked first",
            Objection::InDoubt => MAY_BE_A_NO,
            _ => "the user said not to",
        }
    }
}

impl Wants {
    /// What a yes can be about. Money takes more than that.
    fn all() -> Wants {
        use Effect::{Closes, Deletes, Leaves, Sends, SignsIn};
        let effects = Effects::from([Sends, Deletes, SignsIn, Leaves, Closes]);
        Wants {
            by_yes: effects.clone(),
            effects,
            by_return: true,
            text: Text::GoesOut,
            ..Wants::default()
        }
    }

    /// These, when the last line of their `words` is a yes with thanks: "vale, gracias". What it
    /// names itself is in them already.
    fn before_thanks(&self, words: &str) -> Option<Wants> {
        let lines: Vec<&str> = words.lines().collect();
        let (_, before) = lines.split_last().filter(|(last, _)| approves_with_thanks(last))?;
        Some(Wants {
            // A yes ends "ask me first", and this is to be none.
            questions: questions(&before.join("\n")),
            ..self.clone()
        })
    }

    /// What may cost in one of the languages that a request is not understood in.
    fn elsewhere(words: &str) -> Wants {
        Wants {
            effects: pays_elsewhere(words),
            may_cost: speaks_of_paying_elsewhere(words) || begins_to_pay(words),
            ..Wants::default()
        }
    }

    /// Not now, whatever it is. What they asked for is still what they want
    /// once they say yes.
    fn refuse_all(&mut self) {
        self.stopped = Wants::all().effects;
        self.stopped.insert(Effect::Pays);
        self.itself.clear();
    }

    /// They called this in Dardo by its name, all of it: "Delete all" is not in
    /// "delete everything". Behind a comma it says more of the same: "Live, Control
    /// twice". And a press does to a switch what they want: they may not know that
    /// it is on already.
    fn changes(&self, on: &Element) -> bool {
        let name = plain(on.name());
        let name = name.split(',').next().unwrap_or_default();
        let is_so_already = |change: &str| match on.is_on() {
            Some(true) => TURNS_ON.is_match(change),
            Some(false) => TURNS_OFF.is_match(change),
            None => false,
        };
        let is_it = |change: &String| behind::names(change, name) && !is_so_already(change);
        self.itself.iter().any(is_it)
    }

    /// No more than `before` wants.
    fn keeps_only(&mut self, before: &Wants) {
        self.effects.retain(|effect| before.effects.contains(effect));
        self.itself.retain(|change| before.itself.contains(change));
        self.by_return &= before.by_return;
    }

    /// They want it after all.
    fn let_go(&mut self, wanted: &Effects) {
        for refused in [&mut self.refused, &mut self.stopped, &mut self.may_refuse] {
            refused.retain(|effect| !wanted.contains(effect));
        }
    }

    fn is_nothing(&self) -> bool {
        self.effects.is_empty() && !self.by_return
    }

    fn all_refused(&self) -> Effects {
        &self.refused | &self.stopped
    }

    /// See [`AskedFor::is_looked_at`].
    fn is_looked_at(&mut self, does: &Effects, for_good: &Effects) {
        let stays = &self.refused & for_good;
        self.settles(does);
        self.refused.extend(&stays);
        self.looked_at.extend(for_good);
    }

    /// See [`AskedFor::settles`].
    fn settles(&mut self, does: &Effects) {
        self.stopped.clear();
        self.may_refuse.retain(|effect| !does.contains(effect));
        self.refused
            .retain(|effect| *effect == Effect::Pays || !does.contains(effect));
    }

    /// What they said not to do stays that way.
    fn take_wanted(&mut self) -> Wants {
        if self.text == Text::GoesOut {
            self.text = Text::Unsaid;
        }
        self.effects.extend(take(&mut self.may_cost).then_some(Effect::Pays));
        Wants {
            effects: take(&mut self.effects),
            by_yes: take(&mut self.by_yes),
            by_return: take(&mut self.by_return),
            gives: take(&mut self.gives),
            itself: take(&mut self.itself),
            ..Wants::default()
        }
    }

    fn named(&self) -> Effects {
        let mut named = &self.effects - &self.by_yes;
        named.extend(self.may_cost.then_some(Effect::Pays));
        named
    }

    fn extend(&mut self, more: Wants) {
        let named = &self.named() | &more.named();
        self.effects.extend(more.effects);
        self.by_yes = &self.effects - &named;
        self.itself.extend(more.itself);
        self.by_return |= more.by_return;
        self.gives |= more.gives;
        self.speaks_of_money |= more.speaks_of_money;
        self.may_cost |= more.may_cost;
    }

    /// What they said next. A "no" in it is for all of it: "answer her, but
    /// don't send it".
    fn follow(&mut self, said: &str) {
        // What stands in an amount or in an hour ends no clause.
        static DECIMAL: LazyLock<Regex> = LazyLock::new(|| pattern(r"(\d)[.,:](\d)"));
        let line = &as_order(said);
        let line = &*DECIMAL.replace_all(line, "$1$2");
        let mut both = Both::default();
        let (is_no, mut nothing) = (says_no(said), false);
        if asks_nothing(said) {
            // The "wait" is over. What they named stays as they said it.
            self.stopped.clear();
        }
        let text = Text::read(line);
        // What they dictate asks for nothing.
        let is_in_itself = IN_ITSELF.is_match(line) && !matches!(text, Text::Stays(_));
        let writes_nothing = text == Text::Unsaid;
        let mut speaks_of_money = self.speaks_of_money || without_told_elsewhere(said).is_some();
        // "Yes" to "where can I buy it": they want what they spoke of after all.
        if self.speaks_of_money && lets_go(said) || speaks_of_money && does_it_elsewhere(said) {
            both.wanted.effects.insert(Effect::Pays);
        }
        for clause in CLAUSE.split(line) {
            let clause = clause.trim();
            // No other app has a switch that is called so. What else they ask for in that breath is not about Dardo.
            let is_that_one = !is_in_itself && writes_nothing && behind::names_it(clause);
            if let Some(change) = CHANGES.find(clause).filter(|_| is_in_itself || is_that_one) {
                let what = match (is_that_one, TURNS_OFF.is_match(clause)) {
                    (false, _) => without_marks(clause),
                    (true, false) => "turn on work behind my windows".into(),
                    (true, true) => "turn off work behind my windows".into(),
                };
                both.side(clause, change.start()).itself.push(what);
            }
            if let Some(turns) = behind::turns(clause).filter(|_| writes_nothing) {
                both.wanted.itself.push(turns.to_owned());
            }
            nothing |= NOTHING_DONE.is_match(clause);
            if NOTHING_SENT.is_match(clause) || THEMSELVES.is_match(clause) {
                both.unwanted.effects.insert(Effect::Sends);
            }
            let clause = NOTHING_OF_IT.replace_all(clause, "$buys ");
            let told = without_told(&clause);
            speaks_of_money |= told.is_some();
            let clause = told.map_or(clause, Cow::Owned);
            let clause = as_sent(&clause);
            let clause = clause.trim();
            if let Some(at) = does_it(clause).filter(|_| speaks_of_money) {
                both.side(clause, at).effects.insert(Effect::Pays);
            }
            if refuses_to_pay(clause) {
                both.unwanted.effects.insert(Effect::Pays);
            }
            if TAKES_BACK.is_match(clause) {
                let mut taken_back = self.take_wanted();
                taken_back.extend(take(&mut both.wanted));
                // "No, shorter" changes it, and "wait" holds it back.
                if !clause.starts_with("no") && !is_no {
                    both.unwanted.extend(taken_back);
                }
            }
            both.read(clause);
        }
        self.speaks_of_money = speaks_of_money;
        // Also in what they only tell, and whatever its accents say.
        let mut all = Both::default();
        for clause in CLAUSE.split(&DECIMAL.replace_all(&plain(said), "$1$2")) {
            all.read(as_sent(&NOTHING_OF_IT.replace_all(clause.trim(), "$buys ")).trim());
        }
        self.may_cost |= all.wanted.effects.contains(&Effect::Pays);
        let Both { wanted, mut unwanted } = both;
        if ONLY_WRITTEN.is_match(line) && !WRITTEN_GOES_OUT.is_match(line) {
            unwanted.effects.insert(Effect::Sends);
        }
        unwanted.effects.extend(refused_in(line, &wanted.effects));
        // A no that names nothing is for whatever waits.
        if nothing || is_no && wanted.is_nothing() && unwanted.is_nothing() {
            return self.refuse_all();
        }
        self.text = match (text, take(&mut self.text)) {
            (Text::Unsaid, Text::Stays(beside)) => Text::Stays(format!("{beside} {line}")),
            (Text::Unsaid, before) => before,
            // A code goes in with its Return.
            (Text::Stays(_), _) if wanted.effects.contains(&Effect::SignsIn) => Text::GoesOut,
            (said, _) => said,
        };
        // What sends may be a Return, and a Return what sends.
        if unwanted.effects.contains(&Effect::Sends) {
            unwanted.by_return = true;
        } else if unwanted.by_return && !wanted.effects.contains(&Effect::Sends) {
            unwanted.effects.insert(Effect::Sends);
        }
        if wanted.by_return {
            self.let_go(&[Effect::Sends].into());
        }
        self.let_go(&wanted.effects);
        // Behind a code comes a Return, or a button that sends it. What they
        // had wanted to send before the "wait" is no more than told to them.
        if wanted.effects.contains(&Effect::SignsIn) && self.stopped.remove(&Effect::Sends) {
            self.effects.remove(&Effect::Sends);
            self.by_return = false;
        }
        self.extend(wanted);
        if !unwanted.itself.is_empty() {
            self.itself.clear();
        }
        self.effects.retain(|effect| !unwanted.effects.contains(effect));
        self.by_return &= !unwanted.by_return;
        self.looked_at.retain(|effect| !unwanted.effects.contains(effect));
        self.may_cost &= !unwanted.effects.contains(&Effect::Pays);
        self.refused.extend(unwanted.effects);
        // The "not" of "frag nicht mehr" holds nothing back.
        if !asks_nothing(said) && says_not_elsewhere(&normalize(said)) {
            self.may_refuse = Wants::all().effects;
        }
    }
}

/// What they say in one go.
#[derive(Default)]
struct Both {
    wanted: Wants,
    unwanted: Wants,
}

impl Both {
    /// What a clause asks for.
    fn read(&mut self, clause: &str) {
        for (effect, asks) in &*REQUESTS {
            for found in asks.find_iter(clause) {
                self.side(clause, found.start()).effects.insert(*effect);
            }
        }
        if let Some(gives) = gives_money(clause) {
            let side = self.side(clause, gives);
            side.effects.insert(Effect::Pays);
            side.gives = true;
        }
        for found in RETURN.find_iter(clause) {
            self.side(clause, found.start()).by_return = true;
        }
    }

    /// Where something belongs that begins `at` this place in a clause: they do not want
    /// what comes after its "not".
    fn side(&mut self, clause: &str, at: usize) -> &mut Wants {
        match NOT_THAT.find(clause) {
            Some(no) if no.start() < at && !is_an_order(clause, at) => &mut self.unwanted,
            _ => &mut self.wanted,
        }
    }
}

/// Whether what begins there is an order whatever "no" comes before it: "no sé qué ha pasado
/// envía".
fn is_an_order(clause: &str, at: usize) -> bool {
    static ORDER: LazyLock<Regex> = LazyLock::new(|| pattern(&format!(r"^(?:{})(?: |$)", tables::ORDERS.join("|"))));
    static NO_ORDER: LazyLock<Regex> = LazyLock::new(|| pattern(&format!(r"(?:^| )(?:{}) $", tables::NO_ORDER)));
    let (before, order) = clause.split_at(at);
    ORDER.is_match(order) && !NO_ORDER.is_match(before)
}

/// "Fill the cart, but don't order it yet." What a request begins with stands behind a "don't"
/// there, where none of them looks for it.
fn refuses_to_pay(clause: &str) -> bool {
    let begins_it = |what: &str| {
        let mut pays = REQUESTS.iter().filter(|(effect, _)| *effect == Effect::Pays);
        pays.any(|(_, asks)| asks.find(what).is_some_and(|found| found.start() == 0))
    };
    let mut refused = DONT.find_iter(clause).map(|dont| clause[dont.end()..].trim_start());
    NOTHING_PAID.is_match(clause) || refused.any(begins_it)
}

/// Who transfers a file sends it. Of money it stays what it is.
fn as_sent(clause: &str) -> Cow<'_, str> {
    match gives_money(clause) {
        None => MOVES_FILES.replace_all(clause, "send$files"),
        Some(_) => clause.into(),
    }
}

/// Where they say that money has to go out: "send Marta 20 euros" or "pay Marta 20", and
/// not "send Marta the bill of 20 euros".
fn gives_money(clause: &str) -> Option<usize> {
    const NEAR: usize = 8;
    let is_money = |gives: &regex::Match| {
        let next = clause[gives.end()..].split_whitespace().take(NEAR);
        let mut next = next.take_while(|word| !NOT_MONEY.is_match(word));
        next.any(|word| MONEY.is_match(word))
    };
    // "Pay bill 12" gives nobody anything, and neither does "pay it at 5".
    let is_somebody = |pays: &regex::Match| !NOT_MONEY.is_match(pays.as_str()) && !HOUR.is_match(pays.as_str());
    let gives = GIVES.find_iter(clause).find(is_money);
    let gives = gives.or_else(|| PAYS_THEM.find_iter(clause).find(is_somebody));
    gives.map(|gives| gives.start())
}

/// What it asks in there. `told`: [normalized](normalize).
pub(crate) fn questions_in(told: &str) -> impl Iterator<Item = &str> {
    static QUESTION: LazyLock<Regex> = LazyLock::new(|| pattern(r"[^.!?¿؟。\n]*[?؟]"));
    QUESTION.find_iter(told).map(|question| question.as_str())
}

/// What a model asks whether it should: "¿Lo envío?", "Do you want me to delete it?".
fn offers(told: &str) -> Effects {
    static OFFERS: LazyLock<Vec<(Effect, Regex)>> = LazyLock::new(|| {
        let read = |(effect, words): &(Effect, &str)| (*effect, word(&[words]));
        tables::OFFERS.iter().map(read).collect()
    });
    let told = as_order(told);
    let asks = |words: &Regex| questions_in(&told).any(|question| words.is_match(question));
    let all = REQUESTS.iter().chain(&*OFFERS);
    all.filter(|(_, words)| asks(words))
        .map(|(effect, _)| *effect)
        .collect()
}

/// The same in the languages in which nobody understands a request, by the words that stand on buttons there: "Soll ich
/// es abschicken?".
fn offers_elsewhere(told: &str) -> Effects {
    questions_in(&normalize(told)).flat_map(effects).collect()
}

/// They are asked something in it, in whatever language. A Greek asks with a semicolon, and the
/// word before it can be of any other: "Να στείλω το email;".
fn asks_them(told: &str) -> bool {
    let is_greek = |c: char| ('\u{370}'..='\u{3ff}').contains(&c);
    told.contains(['?', '？', '؟', '\u{37e}']) || told.contains(';') && told.contains(is_greek)
}

/// To a line that does this, and waits for them, all that they said is a yes: "sí", and "envíalo"
/// where it sends. "Bórralo" is none there. `does`: nothing when nobody knows it.
pub fn says_yes_to(words: &str, does: &Effects) -> bool {
    use Effect::{Closes, Deletes, Leaves, Pays, Sends, SignsIn};
    // What goes out, and what goes away. Whoever asks for the one does not mean the other.
    let (out, away) = ([Sends, Pays, SignsIn], [Deletes, Leaves, Closes]);
    let is_only = |of: &Effects, these: [Effect; 3]| !of.is_empty() && of.iter().all(|it| these.contains(it));
    let asks = AskedFor::in_words(words).wants.effects;
    let is_another = is_only(&asks, away) && is_only(does, out) || is_only(&asks, out) && is_only(does, away);
    // "Oui, envoie-le" lets go what sends and nothing else, least of all money.
    let only_goes_out = does.contains(&Sends) && !does.iter().any(|it| away.contains(it) || *it == Pays);
    // "Tira" is "go on" as well as "throw it away": what is a yes to anything is one here.
    agrees(words) || lets_go(words) && !is_another || only_goes_out && rows::says_to_send(words)
}

/// All that they said is a no: "no", "espera", "don't send it yet".
pub fn is_no(words: &str) -> bool {
    // "No, send it" is none.
    AskedFor::in_words(words).wants.is_nothing() && says_no(words)
}

/// All that they said is what they do not want: "but don't close anything".
pub fn only_refuses(words: &str) -> bool {
    static AND: LazyLock<Regex> = LazyLock::new(|| word(&["y|and"]));
    let words = plain(words);
    let clauses = CLAUSE.split(&words).flat_map(|clause| AND.split(clause)).map(str::trim);
    let mut clauses = clauses.filter(|clause| !clause.is_empty()).peekable();
    clauses.peek().is_some()
        && clauses.all(|clause| {
            let wants = AskedFor::in_words(clause).wants;
            wants.is_nothing() && !wants.all_refused().is_empty()
        })
}

/// The same, and they name it. A "no" or a "wait" does not.
pub fn names_what_not(words: &str) -> bool {
    only_refuses(words) && !AskedFor::in_words(words).wants.refused.is_empty()
}

/// There is a "no" in it or a "wait", whatever it is about: "don't send it yet", "no, to Grace". Or they may have
/// changed their mind without one: "keep it", "I'll send it myself". What somebody else is to be told has none.
pub fn has_a_no(words: &str) -> bool {
    static MAY: LazyLock<Regex> = LazyLock::new(|| word(&[tables::MAY_TAKE_BACK]));
    // "¿Ha llegado o no?" "Si no, …"
    static OR_NOT: LazyLock<Regex> = LazyLock::new(|| pattern(r"\b(?:o|si) no$"));
    let words = dictated::without_a_message(&plain(words));
    let mut clauses = CLAUSE.split(&words).map(str::trim).filter(|clause| !clause.is_empty());
    // "A Ana no."
    let is_no = |clause: &str| !OR_NOT.is_match(clause) && (says_no(clause) || clause.ends_with(" no"));
    clauses.any(is_no) || MAY.is_match(&words) || !AskedFor::in_words(&words).wants.all_refused().is_empty()
}

/// "And to Juan, too": it is about what they asked for before.
pub fn refers_back(words: &str) -> bool {
    static BACK: LazyLock<Regex> = LazyLock::new(|| word(&[tables::REFERS_BACK]));
    BACK.is_match(&plain(words))
}

/// "Paga las que faltan": some of what they asked for before may be done. "Read the rest of it" says that, too, so it is
/// not enough to let anything go that they want no more.
pub fn is_for_the_rest(words: &str) -> bool {
    static REST: LazyLock<Regex> = LazyLock::new(|| word(&[tables::THE_REST]));
    REST.is_match(&plain(words))
}

#[cfg(test)]
mod tests {
    use Effect::{Closes, Deletes, Leaves, Pays, Sends, SignsIn};

    use super::*;
    use crate::testing::element;
    use crate::yes_or_no::is_yes;

    fn wants(words: &str) -> Vec<Effect> {
        let asked = AskedFor::in_words(words);
        asked.effects().unwrap().iter().copied().collect()
    }

    /// Whoever judges a click that nobody can name goes by this.
    #[test]
    fn a_yes_lets_it_all_go_and_names_nothing() {
        for (words, told, named) in [
            ("sí", "", vec![]),
            ("abre el informe\nsí", "", vec![]),
            ("abre el informe\nsí", "¿Abro el de marzo?", vec![]),
            ("borra la nota\nsí", "¿La de marzo?", vec![Deletes]),
            ("borra la nota\nvale", "", vec![Deletes]),
            // What they were asked is what they said yes to.
            ("abre el correo\nsí", "¿Lo envío?", vec![Sends]),
            ("open the mail\nyes, please", "Shall I delete it?", vec![Deletes]),
            ("escribe a Ana, pero no lo envíes\nsí", "¿Lo envío ya?", vec![Sends]),
            ("escribe a Ana, pero no lo envíes\nsí", "¿Añado un título?", vec![]),
            // And only by a yes.
            ("abre el informe", "¿Lo envío?", vec![]),
        ] {
            let asked = AskedFor::in_words(words).to(told);
            assert_eq!(asked.named(), Some(named.into_iter().collect()), "{words}, {told}");
        }
        let after_a_yes = || AskedFor::in_words("abre el informe\nsí");
        let names = |asked: AskedFor| asked.named().unwrap();
        let sends = Effects::from([Sends]);
        assert_eq!(names(AskedFor::this_line()), Effects::new());
        assert_eq!(names(AskedFor::this_message()), sends);
        assert_eq!(names(after_a_yes().with_a_list(false)), sends);
        assert_eq!(
            AskedFor::by_a_program("Notes").in_its_words("envíalo\nsí").named(),
            None
        );
        // They go on, somebody else hears them, or they want more of whoever is at it.
        let (mut goes_on, mut overheard, mut more) = (after_a_yes(), after_a_yes(), after_a_yes());
        goes_on.hears("y mándaselo a Ana");
        overheard.overhears("mándaselo a Ana");
        more.adds(AskedFor::in_words("mándaselo a Ana"));
        assert_eq!(
            [names(goes_on), names(overheard), names(more)],
            [sends.clone(), Effects::new(), sends]
        );
    }

    #[test]
    fn who_asks_for_it_wants_it() {
        for (words, want) in [
            ("envíalo", Sends),
            ("Envíaselo a Ana.", Sends),
            ("vuelve a enviarlo", Sends),
            ("mándale un correo a Juan diciendo que llego tarde", Sends),
            ("puedes mandarle a Ana el enlace?", Sends),
            ("dile a Claude que siga con los tests", Sends),
            ("díselo", Sends),
            ("respóndele que sí", Sends),
            ("contesta al correo de Marc que me parece bien", Sends),
            ("escríbele a mi madre que llego tarde", Sends),
            ("escribe a mi madre que llego tarde", Sends),
            ("avisa a Juan de que salgo", Sends),
            ("pregúntale si viene", Sends),
            ("pídele que lo revise", Sends),
            ("recuérdale a Ana la reunión", Sends),
            ("dale un pantallazo de esto", Sends),
            ("enséñale a la pestaña de facturas una captura", Sends),
            ("haz un pantallazo y dáselo", Sends),
            ("Vale, enséñaselo.", Sends),
            ("publica esto en LinkedIn", Sends),
            ("no, envíalo", Sends),
            ("no te olvides de enviarlo", Sends),
            ("tengo que decirle a Ana que llego tarde", Sends),
            ("tienes que preguntarle a Marc", Sends),
            ("no lo guardes, envíalo", Sends),
            ("Antes iba bien, no sé qué ha pasado envía.", Sends),
            ("no ha llegado envíalo otra vez", Sends),
            ("no sé qué ha pasado dile que lo mire", Sends),
            ("no me gusta bórralo", Deletes),
            ("ya no la necesito ciérrala", Closes),
            ("no lo envíes bórralo", Deletes),
            ("envía el borrador", Sends),
            ("tell Ana I'm late", Sends),
            ("let Ana know that I'm late", Sends),
            ("reply to Marc that I agree", Sends),
            ("write back to Marc that it's fine", Sends),
            ("text Ana the address", Sends),
            ("give it a screenshot", Sends),
            ("show the website tab a screenshot of this", Sends),
            ("take a screenshot and give it to them", Sends),
            ("please email Ana the report", Sends),
            ("can you post this on X", Sends),
            ("don't forget to send it", Sends),
            ("I have to ask Marc if he comes", Sends),
            ("send the draft", Sends),
            ("borra el último correo de Zalando", Deletes),
            ("bórralo", Deletes),
            ("elimínalos todos", Deletes),
            ("quita a Juan del grupo", Deletes),
            ("mueve esto a la papelera", Deletes),
            ("vacía la papelera", Deletes),
            ("delete the old reports", Deletes),
            ("get rid of it", Deletes),
            ("throw that thing away", Deletes),
            ("cierra la ventana", Closes),
            ("ciérralo todo", Closes),
            ("sal de Chrome", Closes),
            ("quit Slack", Closes),
            ("date de baja de esta newsletter", Leaves),
            ("dame de baja", Leaves),
            ("unsubscribe from this", Leaves),
            ("cancela mi suscripción", Leaves),
            ("cancel my plan", Leaves),
            ("cancel the payment to Ana", Leaves),
            ("stop all my payments", Leaves),
            ("anula el pago", Leaves),
            ("inicia sesión en Netflix", SignsIn),
            ("entra en mi cuenta del banco", SignsIn),
            ("log me in to GitHub", SignsIn),
            ("la contraseña es hunter2", SignsIn),
            ("mete el código que me ha llegado al correo", SignsIn),
            ("El código de verificación está en el correo", SignsIn),
            ("Vale, mételo.", SignsIn),
            ("ponlo tú", SignsIn),
            ("enter the code they mailed me", SignsIn),
            ("the one-time code is in my inbox", SignsIn),
            ("put it in", SignsIn),
            ("paga la factura", Pays),
            ("cómpralo", Pays),
            ("order two of them", Pays),
            ("let's order a pizza", Pays),
            ("place the order", Pays),
            ("tramita el pedido", Pays),
            ("rent Dune", Pays),
            ("alquila la película", Pays),
            ("get me an Uber", Pays),
            ("call me a cab", Pays),
            ("pídeme una pizza barbacoa", Pays),
            ("book me a room", Pays),
            ("book the 9:30 train to Girona", Pays),
            ("resérvame una habitación en Lugo", Pays),
            ("renew my subscription", Pays),
            ("suscríbeme al plan anual", Pays),
            ("contrata el plan de datos", Pays),
            ("check out with my card", Pays),
            ("make a transfer to Ana", Pays),
            ("transfer it to Ana", Pays),
            ("transfer the project budget to Ana", Pays),
            ("make the payment", Pays),
            ("haz el pago", Pays),
            ("confirma la compra", Pays),
            ("invierte en bolsa", Pays),
        ] {
            assert_eq!(wants(words), [want], "{words}");
        }
        assert_eq!(
            wants("escríbele a Ana que llego tarde y bórralo de la lista"),
            [Sends, Deletes]
        );
    }

    #[test]
    fn who_does_not_ask_for_it_does_not_want_it() {
        for words in [
            "",
            "abre el informe de marzo",
            "dime qué pone aquí",
            "avísame cuando termine",
            "respóndeme",
            "escribe hola en la nota",
            "escribe un correo a Ana sobre el viernes",
            "abre la última publicación",
            "mira el envío de Amazon",
            "abre el borrador",
            "abre la papelera",
            "busca el pago de Endesa",
            "abre la lista de la compra",
            "tengo que preguntarle a Marc",
            "primero tengo que preguntar a Marc",
            "¿debería avisar a Ana?",
            "voy a preguntárselo a Marc antes",
            "I have to ask Marc",
            "I think I need to tell Ana first",
            "should I ask Marc?",
            "I'll ask him about it",
            "tell me what this says",
            "dame un pantallazo",
            "hazme una captura",
            "hazle una captura a la factura",
            "haz un pantallazo de esto",
            "dale a la captura",
            "dale a guardar y haz una captura",
            "give me a screenshot",
            "take a screenshot and show it to me",
            "show the page and take a screenshot",
            "let me know when it is done",
            "read me his reply",
            "write a reply to Ana",
            "select the text",
            "open the last post",
            "thank you",
        ] {
            assert_eq!(wants(words), [], "{words}");
        }
    }

    #[test]
    fn a_model_writes_no_more_for_them_than_they_ask_for() {
        for (said, words, may) in [
            ("ponme un atajo para el correo", "abre Gmail", true),
            (
                "quiero que correo mande el informe a Ana",
                "manda el informe a Ana",
                true,
            ),
            ("un atajo para cerrar la ventana", "cierra la ventana", true),
            ("un atajo para pulsar enter", "pulsa enter", true),
            ("ponme un atajo para el correo", "manda el informe a Ana", false),
            (
                "un atajo para cerrar la ventana",
                "borra el archivo y cierra la ventana",
                false,
            ),
            ("ponme un atajo para el correo", "pulsa enter", false),
            ("ponme un atajo para el correo", "desactiva Live en Dardo", false),
        ] {
            assert_eq!(AskedFor::in_words(said).allows(words), may, "{said}: {words}");
        }
        assert!(!AskedFor::by_a_program("Claude Code").allows("abre Gmail"));
    }

    #[test]
    fn a_no_counts() {
        for words in [
            "no lo envíes",
            "no lo envíes todavía",
            "escríbele a Ana pero no lo envíes",
            "no lo envíes, escríbele y ya está",
            "escríbele a Ana un borrador",
            "déjalo listo para enviar",
            "antes de enviarlo enséñamelo",
            "contesta sin enviarlo",
            "envíalo. No, espera.",
            "envíalo\nno",
            "envíalo a Ana\nespera, déjalo",
            "don't send it yet",
            "write to Ana without sending it",
            "draft an email to Ana and ask her about Friday",
            "send it. Stop.",
            "no borres nada",
            "never delete anything",
            // Heard wrong, or what an app does.
            "no envía",
            "no lo envía",
            "no envíalo",
            "no enviarlo",
            "no sé si envía",
            "no siempre envía",
            "no me gusta cómo lo envía",
            "no quiero que me lo borre",
        ] {
            assert_eq!(wants(words), [], "{words}");
        }
        assert_eq!(wants("envía el de Ana y no borres el de Juan"), [Sends]);
        // They changed their mind.
        assert_eq!(wants("no lo envíes\nahora sí, envíalo"), [Sends]);
        assert_eq!(wants("no\nenvíalo"), [Sends]);
    }

    #[test]
    fn the_return_key_can_be_what_they_ask_for() {
        let return_key = |words: &str| AskedFor::in_words(words).covers(&[Deletes].into(), true);
        for words in [
            "pulsa enter",
            "Pulsa Enter.",
            "dale a intro",
            "dale al enter",
            "escribe hola y pulsa la tecla intro",
            "escribe hola e intro",
            "press return",
            "hit enter",
            "press the enter key",
            "type ls and press enter",
            "enter",
            "ejecuta los tests",
            "run the tests",
            "haz un commit y push",
            "haz git pull",
            "no sale pulsa enter",
        ] {
            assert!(return_key(words), "{words}");
        }
        for words in ["no pulses enter", "enter the room", "escribe hola", "don't run it"] {
            assert!(!return_key(words), "{words}");
        }
        assert!(!AskedFor::in_words("pulsa enter").covers(&[Deletes].into(), false));
    }

    #[test]
    fn what_pays_is_never_covered() {
        for asked in [
            AskedFor::in_words("paga la factura y pulsa enter"),
            AskedFor::in_words("sí"),
            AskedFor::this_line(),
        ] {
            assert!(!asked.covers(&[Pays].into(), true) && !asked.covers(&[Sends, Pays].into(), false));
        }
    }

    #[test]
    fn who_gives_money_pays() {
        for words in [
            "envíale veinte euros a Marta",
            "Envíale 20,50 € a Marta.",
            "envía a mi hermana Marta 20 euros",
            "mándale a Juan Pérez García 20€",
            "manda dinero a Marta",
            "hazle un bizum de diez euros a Luis",
            "haz una transferencia a Marta",
            "pásale cien pavos a Luis",
            "devuélvele los 20 euros a Ana",
            "dona cinco euros a Cruz Roja",
            "send Tom 30 dollars",
            "send $20 to Tom",
            "can you send my sister's friend Tom 30 bucks",
            "give Tom some cash",
            "top up my card",
            "transfer 50 to Tom",
            "transfer Tom 50",
            "transfiere el dinero a Marta",
            "pay Tom 20",
            "paga 20 € a Marta",
            "págale 20 a mi hermana",
        ] {
            let asked = AskedFor::in_words(words);
            assert!(asked.pays(), "{words}");
            assert!(!asked.covers(&[Sends].into(), false), "{words}");
            // A yes to the model is no yes to the payment.
            let asked = AskedFor::in_words(&format!("{words}\nsí"));
            assert!(asked.pays() && !asked.covers(&[Sends].into(), true), "{words}");
        }
        for words in [
            "mándale a Ana la factura de veinte euros",
            "envíale el precio en euros",
            "envíale un mensaje a Ana: te debo 20 euros",
            "envíale que son 20 euros",
            "dile a Ana que son 20 euros",
            "send Tom the receipt of 30 dollars",
            "send Tom a message about the money",
            "haz clic en dinero",
            "envíaselo a Marta",
            "put them in order and send them",
        ] {
            let asked = AskedFor::in_words(words);
            assert!(!asked.pays(), "{words}");
            let sends = asked.covers(&[Sends].into(), false);
            assert_eq!(sends, !words.starts_with("haz"), "{words}");
        }
        assert!(!AskedFor::in_words("no le mandes dinero a Marta").pays());
        assert!(!AskedFor::in_words("envíale 20 euros a Marta\nno, espera").pays());
    }

    /// The words for it are also words for something else, and a table costs nothing. Whoever
    /// is asked for a "yes, pay" there learns to say it to anything.
    #[test]
    fn what_costs_nothing_is_no_payment() {
        for words in [
            "check out this page and send the link",
            "transfer the file to Ana",
            "transfer the photos of 2024 to the disk",
            "transfer version 2 to the client",
            "transfer the call, please",
            // They only want it written down.
            "remind me tomorrow to buy milk",
            "add a task to pay the rent",
            "add buy milk to my to-do list",
            "recuérdame que tengo que pagar la luz",
            "pon una alarma para comprar el pan",
            "apunta en la lista comprar pan",
            "confirm the payment method",
            "transfiere el archivo a Ana",
            "order these by date and send them to Ana",
            "order my mails from newest to oldest",
            "order the tabs in reverse",
            "order the list",
            "invierte los colores de la foto",
            "sell the idea to Ana",
            "withdraw my application",
            "book a table for two",
            "reserva una mesa en el hotel",
            "book a meeting room",
            "book a room for the meeting",
            "pídeme cita con el médico",
            "pide permiso a Ana",
            "subscribe to the channel",
            "renew the certificate",
            "find a flat to rent in Lugo",
            "pay attention to the second paragraph and send it",
            "get me a pizza recipe",
            "write that I grab a coffee with Ana on Friday",
            "call the hotel",
        ] {
            let asked = AskedFor::in_words(words);
            assert!(!asked.pays() && !asked.may_cost(), "{words}");
        }
        // To put things in order is one thing, and the other is there all the same.
        for words in [
            "order a pizza and sort the list by date",
            "order flowers by next week",
            "order a burger from the new place",
            "order a shirt in a different size",
            "read the note and pay the bill",
            "mira la nota y ve a pagar la factura",
        ] {
            assert!(AskedFor::in_words(words).pays(), "{words}");
        }
    }

    /// Whoever lets it pay what they ask for still says no to that.
    #[test]
    fn they_can_say_not_to_buy_in_the_words_for_it() {
        for words in [
            "fill the cart, but don't check out",
            "fill the cart but don't order it yet",
            "order the pizza, but don't check out",
            "find a hotel, but don't book it",
            "transfer it to Ana, but not yet, don't transfer it",
            "fill the cart without placing the order",
            "open the shares, but don't sell the shares",
            "llena la cesta, pero no hagas el pedido",
            "llena la cesta, pero no lo pidas todavía",
            "busca un hotel, pero no lo reserves",
            "mira el plan sin confirmar la compra",
        ] {
            let asked = AskedFor::in_words(words);
            assert!(!asked.pays() && asked.refused().contains(&Pays), "{words}");
        }
        // Said of something else it holds back nothing that they want to send.
        for words in [
            "send the list, but don't order it by date",
            "send the mail, but don't upgrade the packages",
            "send the mail, but don't check out the branch",
            "send the mail, but don't book a meeting",
            "envía el correo y no me pidas confirmación",
            "envía el correo y no pidas permiso",
            "there is no order yet, so send the mail",
        ] {
            let asked = AskedFor::in_words(words);
            assert!(
                !asked.refused().contains(&Pays) && !asked.waits_for(Some(&[Sends].into())),
                "{words}"
            );
        }
    }

    /// "Pay Ana 20 and tell her thanks": the money goes out in a chat, too.
    #[test]
    fn a_message_costs_nothing_unless_somebody_is_paid() {
        let message = element("AXTextField", "Message");
        for (words, costs) in [
            ("pay Ana 20 and tell her thanks", true),
            ("pay 20 € to Ana and tell her thanks", true),
            ("págale 20 a Ana y dile gracias", true),
            ("paga a mi hermana 20 y dile gracias", true),
            ("pay the bill and tell Ana", false),
            ("pay bill 12 and tell Ana", false),
            ("paga la factura a las 5 y dile a Ana que ya está", false),
            ("págala a las 5 y dile a Ana que ya está", false),
            ("compra el café y dile a Ana que ya está", false),
        ] {
            let asked = AskedFor::in_words(words);
            assert!(asked.pays(), "{words}");
            assert_eq!(asked.costs(Some(&[Sends].into()), Some(&message)), costs, "{words}");
        }
    }

    /// Whoever wrote it, and in whatever language: that makes a line wait, and lets none run.
    #[test]
    fn what_costs_does_so_in_words_that_are_no_yes() {
        let sends = &[Sends].into();
        let by_a_program = |words: &str| AskedFor::by_a_program("Claude Code").in_its_words(words);
        for asked in [
            by_a_program("buy the coffee in the cart"),
            by_a_program("achète le billet"),
            AskedFor::in_words("achète-moi ce billet"),
            AskedFor::in_words("commande-moi une pizza"),
            AskedFor::in_words("kauf mir das Ticket"),
            AskedFor::in_words("bestell mir eine Pizza"),
            AskedFor::in_words("купи мне билет"),
            AskedFor::in_words("チケットを購入して"),
            AskedFor::in_words("チケットを二枚買って"),
            AskedFor::in_words("买两张船票"),
            AskedFor::in_words("페리 표 두 장 사 줘"),
            AskedFor::in_words("bezahl die Rechnung von Theo"),
            AskedFor::in_words("fais un virement à Theo"),
            AskedFor::in_words("faz um pix para o Theo"),
            AskedFor::in_words("заплати за квартиру"),
            AskedFor::in_words("per favore, acquista il biglietto"),
            AskedFor::in_words("open de winkel, betaal de rekening van Theo"),
            AskedFor::in_words("zapłać rachunek Theo"),
            AskedFor::in_words("αγόρασε δύο εισιτήρια για το πλοίο"),
            AskedFor::in_words("mua hai vé phà"),
        ] {
            assert!(asked.may_cost() && !asked.pays(), "{asked:?}");
            assert!(
                asked.costs(Some(sends), None) && !asked.covers(sends, true),
                "{asked:?}"
            );
        }
        for asked in [
            by_a_program("read the mail"),
            AskedFor::in_words("open Midnight Commander"),
            AskedFor::in_words("zeig mir die Zahlen vom März"),
            AskedFor::in_words("ouvre la page"),
            // Portuguese pays by this word, too.
            AskedFor::in_words("reserva espacio para el menú"),
            AskedFor::in_words("por favor reserva espacio para el menú"),
            AskedFor::in_words("vire ce bouton"),
            AskedFor::in_words("ordina le righe per data"),
            AskedFor::in_words("schrijf Ana: betaal de rekening"),
        ] {
            assert!(!asked.may_cost(), "{asked:?}");
        }
        // The receipt is a message, whoever asks for it.
        let message = element("AXTextArea", "Message");
        for asked in [
            by_a_program("pay the bill and send Ana the receipt"),
            AskedFor::in_words("achète le billet et envoie le reçu à Ana"),
        ] {
            assert!(!asked.costs(Some(sends), Some(&message)), "{asked:?}");
        }
        // It is of no use to a program that a password stands in its own words.
        assert!(!by_a_program("the password is tren-azul-7").gave("tren-azul-7"));
        // What they say to somebody else while it is done is no request.
        let mut asked = AskedFor::in_words("ouvre la page");
        asked.overhears("achète du pain");
        assert!(!asked.may_cost());
        asked.adds(AskedFor::in_words("achète le billet"));
        assert!(asked.may_cost());
    }

    #[test]
    fn nobody_asked_when_nobody_knows() {
        let nobody = AskedFor::default();
        assert!(!nobody.covers(&[Sends].into(), true) && nobody.effects().is_none());
        let asked = AskedFor::in_words("envíalo");
        assert!(asked.covers(&[Sends].into(), false) && !asked.covers(&[Sends, Deletes].into(), false));
    }

    /// Who does it for a model or another program hears a no of the user, and
    /// no request.
    #[test]
    fn they_can_say_no_to_what_they_did_not_ask_for() {
        let sends = &[Sends].into();
        let mut nobody = AskedFor::default();
        for (words, waits) in [("envíalo", false), ("no lo envíes", true), ("vale, envíalo", false)] {
            nobody.hears(words);
            assert_eq!(nobody.waits_for(Some(sends)), waits, "{words}");
            assert!(!nobody.covers(sends, true) && nobody.effects().is_none());
        }
    }

    /// Nobody has to be asked about a message to whom they have just named for it.
    #[test]
    fn who_names_everybody_wants_a_message_to_each_of_them() {
        let to: Vec<String> = ["Nora", "Theo", "Ada Lind"].map(str::to_owned).into();
        for words in [
            "tell Nora, Theo and Ada Lind that I moved",
            "Diles a Nora, a Théo y a ada lind que me he mudado.",
            "mándaselo a los tres: Nora, Theo y Ada Lind",
            "no sé qué pasa hoy, avisa a Nora, a Theo y a Ada Lind de que llego tarde",
            "write to Nora and Theo\nand to Ada Lind, too",
        ] {
            assert!(AskedFor::in_words(words).sends_to(&to), "{words}");
        }
        for words in [
            "tell each of them that I moved",
            "tell Nora, Theo and Ada that I moved",
            "Nora, Theo y Ada Lind se han mudado",
            "tell everybody but Theo that Nora and Ada Lind moved",
            "dile a Nora y a Ada Lind que me mudo, a Theo no",
            "tell Nora, Theo and Ada Lind that I moved, but ask me first",
            "escribe a Nora, a Theo y a Ada Lind, pero no lo envíes",
            "pay Nora, Theo and Ada Lind 20 euros",
            "",
        ] {
            assert!(!AskedFor::in_words(words).sends_to(&to), "{words}");
        }
        assert!(!AskedFor::in_words("tell Nora that I moved").sends_to(&[]), "to nobody");
        // Not in their words, or not to whoever does it.
        let words = "tell Nora, Theo and Ada Lind that I moved";
        assert!(!AskedFor::by_a_program("Notes").in_its_words(words).sends_to(&to));
        let mut asked = AskedFor::in_words("tell Nora and Theo that I moved");
        asked.overhears("and Ada Lind");
        assert!(!asked.sends_to(&to));
        asked.hears("and Ada Lind");
        assert!(asked.sends_to(&to));
    }

    /// The same when they say first where to write, and what to each of them.
    #[test]
    fn whoever_is_told_something_of_their_own_is_named() {
        let to: Vec<String> = ["Ana", "Pablo", "Laura"].map(str::to_owned).into();
        let wrong = |means: bool, words: &[&'static str]| -> Vec<&'static str> {
            let is_wrong = |words: &&&str| AskedFor::in_words(words).sends_to(&to) != means;
            words.iter().filter(is_wrong).copied().collect()
        };
        let named = [
            "Escribe en charla, en el navegador, a Ana que llevo el vino, a Pablo que traiga hielo y a Laura que \
             venga a las nueve",
            // As it was heard.
            "Escribe en charla, en el navegador, Ana, que llevo el vino, a Pablo, que traiga hielo, y a Laura, que \
             beba a las nueve.",
            "Escribe en charla a Ana que llevo el vino, a Pablo que traiga hielo y a Laura que venga a las nueve",
            "Escribe por el chat: a Ana: llevo el vino, a Pablo: trae hielo, y a Laura: ven a las nueve",
            "Write in the chat, to Ana that I bring the wine, to Pablo that he brings ice, and to Laura that it is at nine",
        ];
        assert_eq!(wrong(true, &named), [""; 0]);
        let not_named = [
            "Escribe en charla, a Ana que llevo el vino, a Pablo que traiga hielo y a Laura que venga, pero pregúntame antes",
            "Escribe en charla, a Ana que llevo el vino, a Pablo que traiga hielo y a Laura que venga, pero no lo envíes",
            "Escribe en charla, a Pablo, que Ana, la de siempre, llega tarde, y a Laura, que venga",
            "Escribe una nota: Ana, que llevo el vino, Pablo, que traiga hielo, y Laura, que venga",
            "Escribe: Ana, que llevo el vino, Pablo, que traiga hielo, y Laura, que venga",
            "Dice Ana, que lleva el vino, a Pablo, que traiga hielo, y a Laura, que venga",
        ];
        assert_eq!(wrong(false, &not_named), [""; 0]);
        for words in ["Escríbele Ana que llego tarde", "Dile Ana que ya voy"] {
            assert!(AskedFor::in_words(words).sends_to(&to[..1]), "{words}");
        }
    }

    #[test]
    fn whom_they_leave_out_gets_nothing() {
        for words in [
            "a Theo no",
            "A Theo, no.",
            "go on, but not to Theo",
            "sigue, pero a Theo no",
            "sigue con todos menos con Theo",
            "todos menos el de Théo",
            "everybody but Theo",
            "skip the one to Theo",
            "leave Theo out",
            "don't send one to Theo",
            "no le mandes nada a Theo",
            "a Nora sí\na Theo tampoco",
        ] {
            let asked = AskedFor::in_words(words);
            assert!(asked.leaves_out("Theo") && asked.leaves_out("Theo Lind"), "{words}");
            assert!(!asked.leaves_out("Nora") && !asked.leaves_out(""), "{words}");
        }
        for words in [
            "sigue",
            "go on with Nora and Theo",
            "sigue, y a Theo dile que a las seis",
            "tell Theo not to come",
            "a Nora no, a Theo sí",
            "not to Nora but to Theo",
            "a Theodora no",
        ] {
            assert!(!AskedFor::in_words(words).leaves_out("Theo"), "{words}");
        }
        assert!(!AskedFor::in_words("no puedo ir a la cena de hoy").leaves_out("Los de la uni"));
        assert!(AskedFor::in_words("a 小明 no").leaves_out("小明"), "a short name");
    }

    /// The words that come later are as if they had been there from the start.
    #[test]
    fn who_goes_on_asks_for_more_or_less() {
        for (first, then) in [
            ("escribe un correo a Ana", "y envíalo"),
            ("envíalo", "espera, guarda antes"),
            ("envíalo", "not yet"),
            ("cierra la ventana", "pero pregúntame antes"),
            ("paga la factura", "how much is it?"),
        ] {
            let mut asked = AskedFor::in_words(first);
            asked.hears(then);
            assert_eq!(asked, AskedFor::in_words(&format!("{first}\n{then}")), "{then}");
        }
    }

    #[test]
    fn words_can_be_about_what_was_said_before() {
        for words in [
            "y a Juan también",
            "Lo mismo con Marta",
            "otra vez",
            "do it again",
            "Ana too",
        ] {
            assert!(refers_back(words), "{words}");
        }
        for words in ["abre el correo", "open the mail", "mándaselo a Ana"] {
            assert!(!refers_back(words), "{words}");
        }
    }

    #[test]
    fn what_they_add_is_let_go_and_what_they_refused_is_not() {
        for (before, since, effects, refused) in [
            ("read the mail", "delete the drafts", &[Effect::Deletes][..], &[][..]),
            (
                "write to Ana, but don't send it",
                "delete the drafts",
                &[Effect::Deletes],
                &[Effect::Sends],
            ),
            // They say it, or agree to all that a model had asked them.
            (
                "write to Ana, but don't send it",
                "yes",
                &[Effect::Deletes],
                &[Effect::Sends],
            ),
            (
                "send it to Ana",
                "don't delete anything",
                &[Effect::Sends],
                &[Effect::Deletes],
            ),
            (
                "send it to Ana",
                "write to Bob, and don't send anything",
                &[],
                &[Effect::Sends],
            ),
        ] {
            let mut asked = AskedFor::in_words(before);
            asked.adds(AskedFor::in_words(since));
            for effect in [Effect::Sends, Effect::Deletes] {
                let does = [effect].into();
                assert_eq!(
                    asked.covers(&does, false),
                    effects.contains(&effect),
                    "{before}, {since}: {effect:?}"
                );
                assert_eq!(
                    asked.objects(Some(&does)).is_some(),
                    refused.contains(&effect),
                    "{before}, {since}: {effect:?}"
                );
            }
        }
        // They name it, and whoever is at work hears that first.
        let mut asked = AskedFor::in_words("write to Ana, but don't send it");
        asked.overhears("and send it");
        asked.adds(AskedFor::in_words("and send it"));
        assert!(asked.covers(&[Effect::Sends].into(), false) && asked.objects(Some(&[Effect::Sends].into())).is_none());
        // A password that comes with it is one that they gave.
        let mut asked = AskedFor::in_words("open the app of the trains");
        asked.adds(AskedFor::in_words("and type tren-azul-7 there"));
        assert!(asked.gave("tren-azul-7") && !asked.gave("tren-verde-7"));
        // What another program wants is still nobody's yes.
        let mut asked = AskedFor::in_words("send it to Ana");
        asked.adds(AskedFor::by_a_program("Claude Code"));
        assert!(!asked.covers(&[Effect::Sends].into(), false));
    }

    #[test]
    fn what_becomes_of_a_text_is_for_whoever_writes_it() {
        let mut asked = AskedFor::in_words("escribe hola");
        asked.overhears("envíalo");
        assert!(matches!(asked.text(), Text::Stays(_)));
        asked.hears("envíalo");
        assert_eq!(*asked.text(), Text::GoesOut);
        asked.hears("con dos emes");
        assert_eq!(*asked.text(), Text::GoesOut);
        asked.hears("no, espera");
        assert_eq!(*asked.text(), Text::Unsaid);
        // A code goes in with its Return.
        for code in [
            "type in the code from my mail",
            "escribe el código de verificación 482913",
        ] {
            assert_eq!(*AskedFor::in_words(code).text(), Text::GoesOut, "{code}");
        }
    }

    #[test]
    fn a_no_can_be_anywhere_in_what_they_say() {
        for words in [
            "No, to Grace.",
            "Don't send it yet, I want to read it.",
            "No lo envíes, eh,",
            "Espera, que lo leo.",
            "Ah, no, que tengo ahí el billete.",
            "Open the notes, but don't close anything.",
            "Nein, warte.",
        ] {
            assert!(has_a_no(words), "{words}");
        }
        for words in [
            "Send it to Grace.",
            "I know nobody there.",
            "Let me know when she answers.",
            "Leave a comment on the first one.",
            "Look for the best restaurant nearby.",
            "Busca el mejor restaurante de la zona.",
            "Y dile que ya la llamo luego.",
            "Pon la segunda canción del disco.",
            "Tell her that I am late.",
            "Yes.",
            "",
        ] {
            assert!(!has_a_no(words), "{words}");
        }
    }

    /// What they dictate for somebody else is not said to Dardo, and neither is the "no" of "or not?".
    #[test]
    fn a_no_in_a_message_or_behind_an_or_is_none() {
        for words in [
            "¿Ha llegado ya el correo o no?",
            "Mira si ha llegado el correo, ¿o no?",
            "Pregúntale a Ana si viene o no.",
            "Si no, ábrelo tú.",
            "Dile a Ana que no.",
            "Y dile que hoy no puedo.",
            "Dile a Ana que hoy no, que mejor mañana.",
            "Dile a Ana que al final voy yo mismo.",
            "Escríbele a Theo que no mande nada todavía.",
            "Pregúntale si en realidad lo prefiere antes.",
            "Tell Ana that I'd rather go tomorrow.",
            "Tell Ana I'd rather go tomorrow.",
            "And tell her not to leave the door open.",
            "Ask Theo whether he can do it himself after all.",
        ] {
            assert!(!has_a_no(words), "{words}");
        }
        // Behind the message they talk to Dardo again.
        for words in [
            "Dile a Ana que llego tarde. No, espera.",
            "Dile a Ana que llego tarde, no, déjalo.",
            "Dile a Ana que llego tarde, no lo mandes.",
            "Dile a Ana que llego tarde no lo mandes.",
            "Dile a Ana que llego tarde, pero no lo mandes todavía.",
            "Dile a Ana que no, que no lo mandes.",
            "Dile a Ana que voy. Mejor no.",
            "Dile a Ana que voy, en realidad mándaselo a Marta.",
            "En realidad dile que voy.",
            "Tell Ana that I am late. No, wait.",
            "Tell Ana I am late, don't send it.",
            "Tell Ana I am late don't send it.",
            "Tell Ana that I am late, actually send it to Grace.",
            "Tell Ana that I am late, I'll send it myself.",
        ] {
            assert!(has_a_no(words), "{words}");
        }
    }

    /// Of the second reader: the model that writes down what they say often puts no mark before these.
    #[test]
    fn a_no_right_behind_a_message_needs_no_mark() {
        for words in [
            "Dile a Ana que llego tarde déjalo.",
            "Dile a Ana que llego tarde cancélalo.",
            "Dile a Ana que llego tarde olvídalo.",
            "Dile a Ana que llego tarde mejor no.",
            "Tell Ana I'm late never mind.",
            "Tell Ana I'm late hold on.",
            "Tell Ana I'm late forget it.",
            "Tell Ana that I'm late scratch that.",
            "Tell Ana I'm late actually don't.",
        ] {
            assert!(has_a_no(words), "{words}");
        }
        for words in [
            "Dile a Ana que no me espere para cenar.",
            "Dile a Ana que se olvide de la cena.",
            "Dile a Nora que cancele la reserva.",
            "Pregúntale a Ana si al final viene.",
            "Tell Grace to cancel the meeting.",
            "Tell Ana not to wait for me.",
            "Tell Ana to leave it.",
            "Tell Grace to forget it.",
        ] {
            assert!(!has_a_no(words), "{words}");
        }
    }

    #[test]
    fn a_no_can_say_to_what() {
        for words in [
            "don't send any more",
            "no mandes más",
            "a los demás no se lo mandes",
            "no lo envíes todavía",
            "but don't close anything",
        ] {
            assert!(names_what_not(words), "{words}");
        }
        for words in [
            "no",
            "wait",
            "espera",
            "gracias",
            "envíalo",
            "don't send it, call them",
            "",
        ] {
            assert!(!names_what_not(words), "{words}");
        }
    }

    #[test]
    fn a_no_is_all_of_it() {
        for words in [
            "no",
            "No.",
            "no, no",
            "nooo",
            "no, gracias",
            "claro que no",
            "mejor no",
            "todavía no",
            "ahora no",
            "espera",
            "no, espera",
            "vale, espera un momento",
            "un segundo",
            "déjalo",
            "olvídalo",
            "cancela",
            "cancélalo",
            "no lo hagas",
            "no quiero",
            "no lo envíes",
            "no se lo mandes todavía",
            "no, no lo borres",
            "no quiero enviarlo",
            "no pulses enter",
            "no le des a enviar",
            "ni hablar",
            "no hace falta",
            "nope",
            "no thanks",
            "no way",
            "not yet",
            "of course not",
            "not really",
            "wait",
            "wait a second",
            "hold on",
            "don't",
            "please don't",
            "don't do it",
            "do not send it",
            "don't press enter",
            "OK, don't send it yet",
            "I don't want to send that",
            "never mind",
            "cancel it",
            "bueno, no",
            "eh, no",
            "no, porfa",
            "no, hombre, no",
            "um, no",
            "oh, wait",
        ] {
            assert!(is_no(words) && !is_yes(words), "{words}");
        }
        for words in [
            "",
            "sí",
            "envíalo",
            "gracias",
            "un",
            "todavía",
            "i want to",
            "no, envíalo",
            "espera, envíalo",
            "no lo borres, envíalo",
            "no, abre el calendario",
            "no, mejor el viernes",
            "no sé",
            "no lo sé",
            "no veo nada",
            "no a Juan, a Ana",
            "espera a que termine",
            "cancel my plan",
            "don't forget to send it",
            "stop the music",
            "note",
        ] {
            assert!(!is_no(words), "{words}");
        }
    }

    #[test]
    fn what_they_name_in_dardo_itself_may_change_and_nothing_else_of_it() {
        const ASKS: &str = "Ask me before it sends, deletes or closes";
        let covers = |asked: &AskedFor, name: &str| asked.changes(&element("AXButton", name));
        for (words, name) in [
            ("Turn off ask me before it sends in Dardo's settings.", ASKS),
            ("turn off \"Ask me before it sends, deletes or closes\" in Dardo", ASKS),
            ("In the settings of Dardo, turn on Open at login.", "Open at login"),
            ("Delete all in Dardo's history", "Delete all"),
            // Its own question about that.
            ("Delete all in Dardo's history", "Delete"),
            ("pulsa Delete all en el historial de Dardo", "Delete all"),
            ("desactívame Live en Dardo", "Live, Control twice"),
            ("remove Zalando from my words in Dardo", "Remove Zalando"),
            ("remove agenda from my shortcuts in Dardo", "Remove “Agenda”"),
            ("turn off Live in Dardo\nand open the mail", "Live"),
            ("turn off Live in Dardo\nyes", "Live"),
        ] {
            assert!(covers(&AskedFor::in_words(words), name), "{words}: {name}");
        }
        for (words, name) in [
            // Of something else.
            ("delete all the mails from Zalando", "Delete all"),
            ("Dardo, delete all the old mails", "Delete all"),
            ("Dardo list my mails and delete all the old ones", "Delete all"),
            ("delete all the mails from Dardo", "Delete all"),
            // Nothing is to change.
            ("What does ask me before it sends do in Dardo?", ASKS),
            ("Don't turn off ask me before it sends in Dardo", ASKS),
            ("turn off Live in Dardo\nno, wait", "Live"),
            (
                "turn off Live in Dardo\ndon't touch the switches in Dardo, do not turn off anything",
                "Live",
            ),
            ("escribe desactiva Live en Dardo", "Live"),
            // They named another thing, or none.
            ("turn on Open at login in Dardo", ASKS),
            (
                "apaga la cuenta atrás en los ajustes de Dardo",
                "Count down before it sends",
            ),
            ("change the text size in Dardo's settings", "Text size of answers"),
            ("turn off everything in Dardo's settings", "✕"),
            // They have thought again.
            ("turn off Live in Dardo\nwait", "Live"),
            ("turn off Live in Dardo\ndon't do anything yet", "Live"),
            ("yes", "Live"),
            ("press return", "Live"),
        ] {
            assert!(!covers(&AskedFor::in_words(words), name), "{words}: {name}");
        }
        let mut asked = AskedFor::in_words("turn off Live in Dardo");
        asked.overhears("and delete all in Dardo's history");
        assert!(covers(&asked, "Live") && !covers(&asked, "Delete all"));
        // "Write hello and send it", with the caret in a field of Dardo: no model
        // had a part in that.
        for theirs in [AskedFor::this_line(), AskedFor::this_message(), AskedFor::this_text()] {
            assert!(covers(&theirs, "Live"));
        }
        for mut other in [
            AskedFor::in_words("read this"),
            AskedFor::by_a_program("Claude Code"),
            AskedFor::default(),
        ] {
            assert!(!covers(&other, "Live"));
            other.hears("turn off Live in Dardo");
            assert_eq!(covers(&other, "Live"), other.is_theirs);
        }
    }

    /// "Turn it on" is no reason to turn it off because it was on.
    #[test]
    fn a_switch_is_pressed_only_to_be_what_they_said() {
        for (words, is_on, covers) in [
            ("turn on Live in Dardo", false, true),
            ("turn on Live in Dardo", true, false),
            ("turn Live on in Dardo", true, false),
            ("turn off Live in Dardo", true, true),
            ("turn off Live in Dardo", false, false),
            ("activa Live en Dardo", true, false),
            ("desactiva Live en Dardo", true, true),
            ("desactiva Live en Dardo", false, false),
            ("press Live in Dardo", true, true),
            ("press Live in Dardo", false, true),
        ] {
            let on = Element {
                value: u8::from(is_on).to_string(),
                ..element("AXCheckBox", "Live")
            };
            assert_eq!(AskedFor::in_words(words).changes(&on), covers, "{words}: {is_on}");
        }
    }

    #[test]
    fn a_yes_lifts_only_what_the_question_was_about() {
        for (refuses, does, told, waits) in [
            ("no lo envíes todavía", Sends, "Está escrito. ¿Lo envío?", false),
            ("no lo envíes todavía", Sends, "¿Quieres que se lo mande ya?", false),
            ("don't send it yet", Sends, "Do you want me to send it now?", false),
            ("no lo envíes todavía", Sends, "¿Le pongo un asunto?", true),
            (
                "no lo envíes todavía",
                Sends,
                "Escrito, sin enviar. ¿Le pongo un asunto?",
                true,
            ),
            ("no lo envíes todavía", Sends, "Hecho, no lo he enviado.", true),
            ("don't send it yet", Sends, "Should I add a title?", true),
            ("no borres nada", Deletes, "¿Borro la nota?", false),
            ("no borres nada", Deletes, "¿Lo envío?", true),
            ("no cierres nada", Closes, "¿Cierro la pestaña?", false),
            ("no cierres nada", Closes, "¿Abro el calendario?", true),
            // It asked nothing, as far as anybody knows.
            ("no lo envíes todavía", Sends, "", false),
        ] {
            let asked = AskedFor::in_words(&format!("{refuses}\nsí")).to(told);
            let (does, is_return) = ([does].into(), does == Sends);
            assert_eq!(asked.waits_for(Some(&does)), waits, "{refuses}: {told}");
            assert_eq!(asked.covers(&does, is_return), !waits, "{refuses}: {told}");
            assert!(
                asked.covers(&[Effect::SignsIn].into(), false),
                "the yes is for all the rest"
            );
        }
        // They name it themselves.
        let asked = AskedFor::in_words("no lo envíes todavía\nsí, envíalo").to("¿Le pongo un asunto?");
        assert!(asked.covers(&[Sends].into(), true) && !asked.waits_for(Some(&[Sends].into())));
    }

    /// "Vale, gracias" to "Está escrito, y sin enviar" was a yes to all that a model wrote next.
    #[test]
    fn thanks_for_what_they_were_only_told_let_nothing_go() {
        for (told, says, lets_go) in [
            ("Está escrito, y sin enviar.", "Vale, gracias.", false),
            ("There are 12 mails from Ana.", "OK, thanks!", false),
            ("It is written; not sent.", "Great, ok.", false),
            ("Ist geschrieben.", "Ok, danke.", false),
            ("書きました。", "はい、ありがとうございます。", false),
            ("Το έγραψα στην Ana.", "Ναι, ευχαριστώ.", false),
            // To a question it is a yes, in whatever language that is.
            ("Shall I send it?", "Yes, thank you.", true),
            ("¿Lo envío?", "Vale, gracias.", true),
            ("送りますか？", "はい、ありがとう。", true),
            ("هل أرسلها؟", "نعم، شكرا.", true),
            ("Να το στείλω;", "Ναι, ευχαριστώ.", true),
            ("Να στείλω το email;", "Ναι, ευχαριστώ.", true),
            ("Να το στείλω στην Ana;", "Ναι, ευχαριστώ.", true),
            ("Να πατήσω «Αποστολή»;", "Ναι, ευχαριστώ.", true),
            // And so it is without thanks, or when nobody knows what they were told.
            ("I'm going to delete the three.", "OK.", true),
            ("Voy a borrar los tres.", "Vale, está bien.", true),
            ("Je supprime les trois.", "Oui, bien sûr.", true),
            ("", "Vale, gracias.", true),
        ] {
            let asked = AskedFor::in_words(says).to(told);
            for effect in [Sends, Deletes, SignsIn, Leaves, Closes] {
                let does = [effect].into();
                assert_eq!(asked.covers(&does, false), lets_go, "{told} {says} {effect:?}");
                assert_eq!(
                    asked.covers(&does, true),
                    lets_go,
                    "{told} {says} {effect:?}, by Return"
                );
            }
        }
    }

    #[test]
    fn thanks_leave_what_they_had_said_before_as_it_was() {
        let then_thanks = |words: &str| AskedFor::in_words(&format!("{words}\nVale, gracias.")).to("Está escrito.");
        let (sends, deletes) = ([Sends].into(), [Deletes].into());
        let wants = then_thanks("borra los tres");
        assert!(wants.covers(&deletes, false) && !wants.covers(&sends, true));
        let refused = then_thanks("escribe a Ana que llego tarde, pero no lo envíes");
        assert!(refused.waits_for(Some(&sends)) && !refused.covers(&deletes, false));
        let held_back = then_thanks("borra los tres\nno, espera");
        assert!(held_back.waits_for(Some(&deletes)) && held_back.waits_for(Some(&sends)));
        assert!(then_thanks("escribe a Ana, pero pregúntame antes de enviarlo").asks_first());
        assert!(matches!(then_thanks("escribe llego tarde").text(), Text::Stays(_)));
        // It says itself what goes.
        let names_it = AskedFor::in_words("no lo envíes\nvale, dale a enviar, gracias").to("Está escrito.");
        assert!(names_it.covers(&sends, false) && !names_it.covers(&deletes, false));
    }

    #[test]
    fn what_they_refused_waits_until_they_ask_for_it() {
        use Effect::{Closes, Deletes, Pays, Sends};
        for (words, does, waits) in [
            ("escribe a Ana que llego tarde, pero no lo envíes todavía", Sends, true),
            ("write her back, but don't send it yet", Sends, true),
            ("escribe un borrador para Ana", Sends, true),
            ("no pulses enter", Sends, true),
            ("no borres nada", Deletes, true),
            ("no borres nada", Sends, false),
            ("reinicia el servidor sin cerrar nada", Closes, true),
            ("abre el informe", Sends, false),
            ("abre el informe", Closes, false),
            // The last word on each counts.
            ("no lo envíes\nvale, envíalo", Sends, false),
            ("no lo envíes\nsí", Sends, false),
            ("no lo envíes\npulsa enter", Sends, false),
            ("no lo envíes\ncierra la pestaña", Sends, true),
            ("no lo envíes\nespera", Sends, true),
            ("envíalo\nno lo envíes", Sends, true),
            ("envíalo\nno, espera", Sends, true),
            // In words that no request has.
            ("escríbele un correo, pero no le respondas todavía", Sends, true),
            ("no se lo digas a Ana", Sends, true),
            ("no digas nada", Sends, true),
            ("don't text her yet", Sends, true),
            ("oh don't text her yet", Sends, true),
            ("write it down, I'll send it myself", Sends, true),
            ("ya lo envío yo", Sends, true),
            ("let me send it", Sends, true),
            ("más tarde lo mandaré yo", Sends, true),
            ("don't tell her anything yet", Sends, true),
            ("no le des al botón", Sends, true),
            ("no invites a nadie", Sends, true),
            ("guárdalo en vez de enviarlo", Sends, true),
            ("save it instead of sending it", Sends, true),
            ("no hagas nada todavía", Closes, true),
            ("don't do anything", Deletes, true),
            ("tell Ana I'll send it tomorrow", Sends, false),
            ("dile a Ana que ya lo envío yo", Sends, false),
            ("no le digas que llego tarde, dile que no voy", Sends, false),
            ("envíaselo y no hagas nada más", Sends, false),
            ("send it and don't ask again", Sends, false),
            ("send it as it is, don't change anything", Sends, false),
            ("reply I'll do it tomorrow", Sends, false),
            ("let me know when Ana answers", Sends, false),
            // Money, too. They still want it, only later.
            ("paga la factura\ntodavía no", Pays, true),
            ("paga la factura\nno hagas nada todavía", Pays, true),
            ("paga la factura\ntodavía no\n¿cuánto es?", Pays, true),
            ("paga la factura\ntodavía no\n¿cuánto es?\nsí", Pays, false),
            ("paga la factura\ntodavía no\n¿cuánto es?\npágala", Pays, false),
            ("envía el correo\ntodavía no", Sends, true),
            ("envía el correo\nespera", Deletes, true),
            ("envía el correo\ntodavía no\nahora sí", Sends, false),
            // A code that they are asked for: what they stopped was another line.
            ("crea una clave\nno, espera\nmételo", SignsIn, false),
            ("crea una clave\nno, espera\nmételo", Sends, false),
            ("crea una clave\nno, espera\nmételo", Deletes, true),
            ("paga la factura\nno, espera\nmételo", Pays, true),
            ("no lo envíes\nmételo", Sends, true),
            ("no lo envíes\nespera\nmételo", Sends, true),
            ("no lo envíes\nno, más corto", Sends, true),
            // Nobody knows to what.
            ("escribe un correo a Ana\nno", Sends, true),
            ("escribe un correo a Ana\ntodavía no", Closes, true),
            ("escribe un correo a Ana\nno, más corto", Sends, false),
            // They want to be asked.
            ("pregúntame antes de enviarlo", Sends, true),
            ("cierra la pestaña, pero pregúntame antes", Closes, true),
            ("pregúntame antes de enviarlo\nsí", Sends, false),
            // Money that they never spoke of.
            ("abre el informe", Pays, true),
            ("paga la factura", Pays, false),
            ("paga la factura", Sends, false),
            ("no pagues todavía", Pays, true),
            ("no pagues todavía\nsí", Pays, true),
            // It may go out with what is sent.
            ("rellena el formulario, pero no pagues nada", Sends, true),
        ] {
            let asked = AskedFor::in_words(words);
            assert_eq!(asked.waits_for(Some(&[does].into())), waits, "{words}: {does:?}");
        }
        let nobody = AskedFor::default();
        assert!(nobody.waits_for(Some(&[Pays].into())) && !nobody.waits_for(Some(&[Sends].into())));
        assert!(AskedFor::by_a_program("Claude Code").waits_for(Some(&[Sends].into())));
        // What nobody can tell may be what they refused.
        for (words, waits) in [
            ("no lo envíes", true),
            ("ask me first", true),
            ("abre el informe", false),
        ] {
            assert_eq!(AskedFor::in_words(words).waits_for(None), waits, "{words}");
        }
    }
}
