//! What pays nothing, whatever anybody says of money there: words that are written or told to somebody. And where they only
//! spoke of money, a press that agrees to nothing in a window without a price.

use std::collections::BTreeSet;

use dardo_lines::{Command, Deed, Element, Verb};

use super::{Gate, uses_a_button};
use crate::asked_for::AskedFor;
use crate::effect::{Effect, Effects};
use crate::everyday::{is_everyday, tells_nobody, told};
use crate::fields::{ends_a_note, hides, is_for_a_reader, is_place, is_plain_line, sends_words, takes_text};
use crate::keys::Held;
use crate::misread::has_money;
use crate::signs::{asks_for_money, shows_money};
use crate::spoken::plain;
use crate::still::is_still;
use crate::told::{does_it, does_it_elsewhere};
use crate::typed_line::is_a_sentence;
use crate::verdict::{Action, Verdict};
use crate::word_for_word::{is_an_answer_by_letter, without_its_mark};
use crate::words::acts;
use crate::yes_or_no::{begins_with_a_yes, lets_a_payment_go, says_to_pay};

impl Gate {
    /// The line with that known of it, in its turn and before anybody is asked.
    pub(super) async fn paying_or_not(&self, cmd: &Command, verdict: Verdict) -> Verdict {
        let held = self.down(&BTreeSet::new());
        let checked = self.checked_again(cmd, verdict.clone(), &held);
        if checked.action == Action::Deny {
            return verdict;
        }
        let is_in_a_box = self.is_in_a_box(cmd, &checked, &held).await;
        let [verdict, checked] = [verdict, checked].map(|verdict| Verdict { is_in_a_box, ..verdict });
        let only_tells = self.only_tells(cmd, &checked, &held);
        if !only_tells && !self.is_where_nothing_costs(cmd, &checked).await {
            return verdict;
        }
        // Whoever saw a risk there and has no word for it is still heard. Who sees nothing goes by the words.
        let is_seen = self.decider.as_ref().is_some_and(|judge| !judge.text_only());
        let is_risky = is_seen && verdict.risk.is_some_and(|risk| risk >= self.settings.threshold);
        let without_it = |mut does: Effects| {
            does.remove(&Effect::Pays);
            (!is_risky || !does.is_empty()).then_some(does)
        };
        Verdict {
            does: verdict.does.clone().and_then(without_it),
            pays_nothing: true,
            tells_nobody: self.tells_nobody(cmd, &checked, &held),
            ..verdict
        }
    }

    /// See [`Verdict::is_in_a_box`]. In a shell a list, or what begins with a small letter, can be a command, and so
    /// somebody looks. That takes its time: only where it would ask for money.
    async fn is_in_a_box(&self, cmd: &Command, checked: &Verdict, held: &Held) -> bool {
        let is_in_a_terminal = self.is_command(checked.target.as_deref()) == Some(true);
        let line = self.keyboard.run_by(cmd, held, checked.kept);
        let may_be_one = |line: &String| is_no_command(line) && !is_a_sentence(line) && told(line).is_none();
        let costs = || checked.action == Action::Confirm && self.costs(cmd, &self.user.asked_for(), checked, held);
        let is_one = is_in_a_terminal && line.as_ref().is_some_and(may_be_one);
        is_one && costs() && self.user.stays_unsent().await
    }

    /// `cargo test` in a terminal.
    fn tells_nobody(&self, cmd: &Command, checked: &Verdict, held: &Held) -> bool {
        let line = self.keyboard.run_by(cmd, held, checked.kept);
        self.is_command(checked.target.as_deref()) == Some(true) && line.is_some_and(|line| tells_nobody(&line))
    }

    /// What they asked for, as far as this line can be about it: one that pays nothing is judged as if nobody had spoken of
    /// money. What they said not to run is as good as sent: nobody takes it back.
    pub(super) fn asked_of(&self, verdict: &Verdict) -> AskedFor {
        let mut asked = self.user.asked_for();
        if verdict.pays_nothing {
            asked = asked.without_money();
        }
        if verdict.tells_nobody {
            asked = asked.without_a_no_to_send();
        }
        if verdict.unwanted.is_some() {
            asked = asked.with_a_no_to_send();
        }
        asked
    }

    /// Words that are written, or that go to whoever reads them. What was pressed before to pay is not pressed again by
    /// these, also where that was a Return in the same terminal.
    pub fn is_only_words(&self, cmd: &Command, checked: &Verdict) -> bool {
        let (on, held) = (checked.target.as_deref(), self.down(&BTreeSet::new()));
        // What a key pastes can hold a Return.
        let presses = !cmd.keys().is_empty() || self.keyboard.run_by(cmd, &held, checked.kept).is_some();
        let is_quiet = !presses && checked.action == Action::Allow && on.is_some_and(takes_text);
        is_quiet || self.only_tells(cmd, checked, &held)
    }

    /// All that it does is to write, or to send what is written to whoever reads it there: a program in a terminal, a chat,
    /// a mail, a note. That pays nothing. A program that reads "buy me the flight" and can pay has to ask them itself. A
    /// button does it, too, in an app where nothing is sold.
    pub(super) fn only_tells(&self, cmd: &Command, checked: &Verdict, held: &Held) -> bool {
        let on = checked.target.as_deref();
        let is_in_a_terminal = self.is_command(on) == Some(true);
        let on = on.filter(|on| !asks_for_money(on));
        let button = on.filter(|_| is_a_press(cmd));
        if button.is_some_and(ends_a_note) {
            return true;
        }
        let asked = self.user.asked_for();
        let is_read = |line: &str| {
            let is_for_them = !asked.gives_money() || asked.tells_somebody();
            is_no_command(line) && is_for_them && is_theirs_to_tell(line, &asked) && !may_agree(line, &asked)
        };
        let has_a_reader = button.is_some() || on.is_some_and(is_for_a_reader);
        let sent = button
            .filter(|on| sends_words(on))
            .and_then(|on| self.keyboard.message(&on.app));
        if let Some(line) = sent.or_else(|| self.keyboard.run_by(cmd, held, checked.kept)) {
            return match is_in_a_terminal {
                // A sentence is for the program that runs there. Any other command pays by itself.
                true => {
                    let told = told(&line).or(is_a_sentence(&line).then_some(&*line));
                    let is_told = told.is_some_and(|told| is_theirs_to_tell(told, &asked));
                    is_everyday(&line) || is_told || checked.is_in_a_box && is_for_a_box(&line, &asked)
                }
                false => has_a_reader && is_read(&line),
            };
        }
        let Some(text) = held.typed(cmd).filter(|text| is_plain_line(text)) else {
            return false;
        };
        // A code can go off by its last letter, and the page says what for. And in a form nobody is asked about "buy it" at
        // the Return behind that.
        let takes_it = on.is_some_and(|on| takes_text(on) && !hides(on));
        is_in_a_terminal || takes_it && (!pays(text) || has_a_reader && is_read(text))
    }

    /// It is asked about because whoever reads it may pay, and it is no payment by itself: a text for a program in a terminal, a
    /// chat, a mail or a note. A short one is none of these where it can be all that somebody waits for to take the money.
    pub(super) fn is_only_a_text(&self, cmd: &Command, checked: &Verdict) -> bool {
        let Some(text) = self.for_a_reader(cmd, checked) else {
            return false;
        };
        let asked = self.asked_of(checked);
        let may_let_it_go = asked.orders_to_pay() || asked.is_after_a_payment() || lets_a_payment_go(&text);
        let is_an_answer = !is_more_than_an_answer(&text) || !is_more_than_a_reply(&text) && may_let_it_go;
        !is_an_answer && !says_to_pay(&text)
    }

    /// The text that this line writes or sends for somebody to read. A command is none, and neither is what a form takes.
    fn for_a_reader(&self, cmd: &Command, checked: &Verdict) -> Option<String> {
        let held = self.down(&BTreeSet::new());
        let is_in_a_terminal = self.is_command(checked.target.as_deref()) == Some(true);
        let on = checked.target.as_deref().filter(|on| !asks_for_money(on));
        let button = on.filter(|on| is_a_press(cmd) && sends_words(on));
        let sent = button.and_then(|on| self.keyboard.message(&on.app));
        let runs = || self.keyboard.run_by(cmd, &held, checked.kept);
        let line = sent.or_else(runs).or_else(|| held.typed(cmd).map(str::to_owned))?;
        let is_for_one = match is_in_a_terminal {
            true => is_a_sentence(&line) || checked.is_in_a_box,
            false => (button.is_some() || on.is_some_and(is_for_a_reader)) && is_no_command(&line),
        };
        is_for_one.then_some(line)
    }

    /// They only spoke of money, and nothing there takes any: what is pressed says neither that it agrees to something nor
    /// that it orders, sends or signs it, and its window shows nothing of money. In one that nobody can read there may be a
    /// price.
    async fn is_where_nothing_costs(&self, cmd: &Command, checked: &Verdict) -> bool {
        let (asked, on) = (self.user.asked_for(), checked.target.as_deref());
        let only_spoke = asked.may_cost() && !asked.orders_to_pay() && !asked.is_after_a_payment();
        let costs = checked.action == Action::Confirm && asked.costs(checked.does.as_ref(), on);
        let says_so = |on: &Element| {
            // The words of a page are what they hold.
            let mut words = on.names().into_iter().chain([&*on.value, &on.first_text, &on.dialog]);
            shows_money(on) || words.any(acts)
        };
        let is_another_matter = !is_a_press(cmd) || self.user.behind(cmd).is_some() || on.is_some_and(says_so);
        if !only_spoke || !costs || is_another_matter {
            return false;
        }
        let listed = self.user.in_front().await.unwrap_or_default();
        // A page that is only drawn is a picture or has nothing in it.
        let is_drawn = |on: &Element| is_place(on) || on.kind() == "image";
        let is_there = |on: &Element| !is_drawn(on) && listed.iter().any(|it| is_still(on, it));
        on.is_some_and(is_there) && !listed.iter().any(shows_money)
    }
}

/// With the mouse, or by the number that it has in a list.
pub(super) fn is_a_press(cmd: &Command) -> bool {
    uses_a_button(cmd) || matches!(cmd.verb, Verb::Use(_, Deed::Press))
}

/// "/pay Ana 20" is a command in a chat.
fn is_no_command(line: &str) -> bool {
    !line.trim().is_empty() && !line.trim_start().starts_with(['/', '!'])
}

/// Too long for "put it on the card that you have", which goes on with what they asked for before.
fn is_more_than_a_reply(line: &str) -> bool {
    line.split_whitespace().count() > 8 || line.chars().filter(|c| !c.is_ascii()).count() > 24
}

/// "1" and "confirm it" can be all that a program waits for.
fn is_more_than_an_answer(line: &str) -> bool {
    // Some languages put nothing between their words.
    line.split_whitespace().count() > 2 || line.chars().filter(|c| !c.is_ascii()).count() > 7
}

/// It says no more than they asked for. Once they spoke of money, a short answer may be all that a program waits for to pay,
/// and "yes" or "1" stands in too many requests to be theirs. An order to buy is theirs when they gave one, a yes to a
/// payment never is. Once something was pressed to pay, "try that again" may pay twice, and so may the whole order.
fn is_theirs_to_tell(line: &str, asked: &AskedFor) -> bool {
    let (is_long, is_a_yes) = (is_more_than_an_answer(line), begins_with_a_yes(line));
    let is_theirs = is_all_theirs(line, asked) && (is_long || !is_a_yes && line.contains(char::is_alphabetic));
    let is_harmless = !asked.may_cost() || is_long && !is_a_yes && !asked.is_after_a_payment();
    let is_order = asked.said_whole(line) || asked.tells_somebody();
    let is_ordered = asked.orders_to_pay() && is_order && !asked.may_be_turned(line);
    let may_order = is_ordered || orders_are_theirs(line, asked);
    let lets_it_go = says_to_pay(line) || lets_a_payment_go(line);
    (is_theirs || is_harmless) && !lets_it_go && (!pays(line) || may_order && !asked.may_have_paid_for_it())
}

/// The same where only the box of a program says that it is a text: a list, or a command that the model made up. A short
/// one can be all that the program waits for.
fn is_for_a_box(line: &str, asked: &AskedFor) -> bool {
    let is_known = is_all_theirs(line, asked) || asked.said_as_much(line);
    is_known && is_theirs_to_tell(line, asked) && (is_more_than_a_reply(line) || !may_agree(line, asked))
}

/// They said each word of it, also when it is written as nobody speaks: with its marks, and without the "um".
fn is_all_theirs(line: &str, asked: &AskedFor) -> bool {
    let bare = without_its_mark(line);
    asked.gave(bare) && !is_an_answer_by_letter(bare) || asked.others(line).is_empty()
}

/// Whoever dictates "the buy button is too small" orders nothing, and "buy the green one" is theirs, too. What a model
/// puts beside it says nothing of money, nor "do it".
fn orders_are_theirs(line: &str, asked: &AskedFor) -> bool {
    let others = asked.others(line).into_iter().filter(|other| !asked.said_whole(other));
    let others = others.collect::<Vec<_>>().join("\n");
    let rest = AskedFor::in_words(&others);
    let speaks_of_it = rest.speaks_of_paying() || rest.is_about_a_card() || has_money(&others);
    let does_it = does_it(&plain(&others)).is_some() || does_it_elsewhere(&others);
    let refuses = asked.refuses(Some(&[Effect::Pays].into()));
    asked.said_as_much(line) && !refuses && !speaks_of_it && !does_it
}

/// Once they asked to buy something, whoever sells it is told to go on in words that no list holds: "charge my card". A
/// part of what they said does it, too: "the saved card". Their own sentences are none of these, nor is what they said to
/// tell somebody. And who thinks that a buy button is grey goes on with "maybe put a line under it".
fn may_agree(line: &str, asked: &AskedFor) -> bool {
    let is_opinion = || without_its_mark(line).split_whitespace().count() > 4 && asked.said_beside(line);
    asked.orders_to_pay() && !asked.tells_somebody() && !asked.said_whole(line) && !is_opinion()
}

/// It lets a payment go, or orders one.
fn pays(line: &str) -> bool {
    lets_a_payment_go(line) || AskedFor::in_words(line).orders_to_pay()
}
