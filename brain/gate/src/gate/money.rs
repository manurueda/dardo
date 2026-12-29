//! What pays nothing, whatever anybody says of money there: words that are written or told to somebody, and a press on a
//! page that shows neither a price nor a button that buys.

use std::collections::BTreeSet;

use dardo_lines::{Command, Element};

use super::Gate;
use crate::asked_for::AskedFor;
use crate::effect::{Effect, Effects};
use crate::fields::{hides, is_for_a_reader, is_plain_line, takes_requests, takes_text};
use crate::keys::Held;
use crate::signs::{asks_for_money, is_about_money, shows_money};
use crate::still::is_still;
use crate::typed_line::is_a_sentence;
use crate::verdict::{Action, Verdict};
use crate::words::agrees_to_more;
use crate::yes_or_no::{begins_with_a_yes, lets_a_payment_go, says_to_pay};

impl Gate {
    /// The line with that known of it, in its turn and before anybody is asked.
    pub(super) async fn paying_or_not(&self, cmd: &Command, verdict: Verdict) -> Verdict {
        let held = self.down(&BTreeSet::new());
        let checked = self.checked_again(cmd, verdict.clone(), &held);
        if checked.action == Action::Deny {
            return verdict;
        }
        let only_tells = self.only_tells(cmd, checked.target.as_deref(), &held);
        if !only_tells && !self.is_where_nothing_costs(cmd, &checked, &held).await {
            return verdict;
        }
        // Whoever saw a risk there and has no word for it is still heard.
        let is_risky = verdict.risk.is_some_and(|risk| risk >= self.settings.threshold);
        let without_it = |mut does: Effects| {
            does.remove(&Effect::Pays);
            (!is_risky || !does.is_empty()).then_some(does)
        };
        Verdict {
            does: verdict.does.clone().and_then(without_it),
            pays_nothing: true,
            ..verdict
        }
    }

    /// What they asked for, as far as this line can be about it: one that pays nothing is judged as if nobody had spoken of
    /// money.
    pub(super) fn asked_of(&self, verdict: &Verdict) -> AskedFor {
        let asked = self.user.asked_for();
        match verdict.pays_nothing {
            true => asked.without_money(),
            false => asked,
        }
    }

    /// Words that are written, or that go to whoever reads them. What was pressed before to pay is not pressed again by
    /// these, also where that was a Return in the same terminal.
    pub fn is_only_words(&self, cmd: &Command, checked: &Verdict) -> bool {
        let (on, held) = (checked.target.as_deref(), self.down(&BTreeSet::new()));
        // What a key pastes can hold a Return.
        let presses = !cmd.keys().is_empty() || self.keyboard.run_by(cmd, &held).is_some();
        let is_quiet = !presses && checked.action == Action::Allow && on.is_some_and(takes_text);
        is_quiet || self.only_tells(cmd, on, &held)
    }

    /// All that it does is to write, or to send what is written to whoever reads it there: a program in a terminal, a chat,
    /// a mail, a note. That pays nothing. A program that reads "buy me the flight" and can pay has to ask them itself.
    pub(super) fn only_tells(&self, cmd: &Command, on: Option<&Element>, held: &Held) -> bool {
        let is_in_a_terminal = self.is_command(on) == Some(true);
        let Some(line) = self.keyboard.run_by(cmd, held) else {
            // A code can go off by its last letter, and the page says what for.
            let takes_it = |on: &Element| takes_text(on) && !hides(on) && !asks_for_money(on);
            let is_text = held.typed(cmd).is_some_and(is_plain_line);
            return is_text && (is_in_a_terminal || on.is_some_and(takes_it));
        };
        let asked = self.user.asked_for();
        let has_a_reader = match on {
            // A command pays by itself. A sentence is for the program that runs there.
            _ if is_in_a_terminal => is_a_sentence(&line),
            // "/pay Ana 20" is a command in a chat.
            Some(on) if is_for_a_reader(on) && !asks_for_money(on) => {
                let is_a_text = !line.trim().is_empty() && !line.trim_start().starts_with(['/', '!']);
                is_a_text && !asked.gives_money()
            }
            _ => false,
        };
        let is_theirs = || asked.gave(&line) || is_theirs_to_tell(&line, &asked);
        has_a_reader && !says_to_pay(&line) && is_theirs()
    }

    /// They want to buy something, and that is all that makes a payment of this line: neither what it presses speaks of
    /// money nor anything else in that window. In one that nobody can read there may be a price.
    async fn is_where_nothing_costs(&self, cmd: &Command, checked: &Verdict, held: &Held) -> bool {
        let asked = self.user.asked_for();
        let Some(on) = checked.target.as_deref() else {
            return false;
        };
        let costs = checked.action == Action::Confirm
            && asked.may_mean_to_pay()
            && asked.costs(checked.does.as_ref(), Some(on));
        // There it is the words that do it, whatever stands around them.
        let runs_words = self.is_command(Some(on)) == Some(true) || takes_requests(on);
        let line = self.keyboard.run_by(cmd, held);
        let says_so = || agrees_to_more(on.name()) || shows_money(on) || line.is_some_and(|line| is_about_money(&line));
        let is_another_matter = asked.gives_money() || asked.is_after_a_payment() || self.user.behind(cmd).is_some();
        if !costs || runs_words || is_another_matter || says_so() {
            return false;
        }
        let listed = self.user.in_front().await.unwrap_or_default();
        listed.iter().any(|it| is_still(on, it)) && !listed.iter().any(shows_money)
    }
}

/// "1" and "confirm it" can be all that a program waits for.
fn is_more_than_an_answer(line: &str) -> bool {
    // Some languages put nothing between their words.
    line.split_whitespace().count() > 2 || line.chars().filter(|c| !c.is_ascii()).count() > 7
}

/// It says no more than they asked for. When they want to buy, a yes to a program that wants to pay is theirs to give, and
/// so is an order to buy, unless they said to tell it. Once something was pressed to pay, "try that again" may pay twice.
fn is_theirs_to_tell(line: &str, asked: &AskedFor) -> bool {
    let orders = AskedFor::in_words(line).may_cost();
    if !asked.may_cost() {
        return !lets_a_payment_go(line) && !orders;
    }
    let is_an_answer = !is_more_than_an_answer(line) || begins_with_a_yes(line);
    !is_an_answer && !asked.is_after_a_payment() && (!orders || asked.tells_somebody())
}
