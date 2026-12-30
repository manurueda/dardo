//! What they dictate for an AI goes out without a question where nobody else reads that chat, also of who wants to be
//! asked before anything is sent.

use std::collections::BTreeSet;
use std::ptr;

use dardo_kernel::redact::holds_a_secret;
use dardo_lines::keys::LINE_BREAKS;
use dardo_lines::{Button, Command, Deed, Page, Verb};

use super::Gate;
use crate::early::is_browser;
use crate::effect::Effect;
use crate::misread::has_money;
use crate::own_ai::{AIS, Ai, alone_reads};
use crate::own_words::{Named, orders};
use crate::verdict::{Action, Verdict};
use crate::went::Went;
use crate::words::names_a_password;
use crate::yes_or_no::approves;

impl Gate {
    /// The line with that known of it.
    pub(super) async fn for_an_ai(&self, cmd: &Command, verdict: Verdict) -> Verdict {
        let is_for_an_ai = self.is_for_an_ai(cmd, &verdict).await;
        Verdict {
            is_for_an_ai,
            ..verdict
        }
    }

    /// All that it does is to send their own words to an AI that they are for, in a chat that nobody else reads. Asked
    /// only of who hears of all that is sent: it takes a look at the page.
    async fn is_for_an_ai(&self, cmd: &Command, verdict: &Verdict) -> bool {
        let (asked, held) = (self.user.asked_for(), self.down(&BTreeSet::new()));
        let hears_of_it = !self.settings.may.sends && held.is_empty() && (cmd.presses_return() || is_a_click(cmd));
        let is_said = self.has_finished() && !asked.is_in_doubt() && !asked.is_by_itself() && !asked.has_a_list();
        if !hears_of_it || !is_said {
            return false;
        }
        let checked = self.checked_again(cmd, verdict.clone(), &held);
        let only_sends = checked.does == Some([Effect::Sends].into()) && !checked.needs_yes;
        let is_there = checked.target.as_deref().filter(|on| is_browser(&on.app));
        let Some(on) = is_there.filter(|_| checked.action == Action::Confirm && only_sends) else {
            return false;
        };
        let Some((there, text)) = self.sent_with(cmd, &on.app).filter(|(_, text)| is_only_told(text)) else {
            return false;
        };
        let went = self.keyboard.went(&asked);
        let is_for = |ai: &&Ai| match orders(asked.said(), &text, &ai.calls) {
            Some(Named::Yes) => went <= Went::ToAPage,
            Some(Named::No) => went == Went::Nowhere,
            None => false,
        };
        let those: Vec<&Ai> = AIS.iter().filter(is_for).collect();
        let button = Some(on).filter(|_| is_a_click(cmd));
        let is_theirs = |page: &Page| {
            let reads = alone_reads(page, &there, button);
            reads.is_some_and(|ai| those.iter().any(|one| ptr::eq(*one, ai)))
        };
        !those.is_empty() && self.user.is_on_page(&is_theirs).await
    }

    /// What the lines wrote there before this one, and all that goes out by it. `None`: nobody knows, or its text has
    /// more than one line, and the first Return sends what stands before it.
    fn sent_with(&self, cmd: &Command, app: &str) -> Option<(String, String)> {
        let there = match self.keyboard.has_a_draft() {
            true => self.keyboard.message(app)?,
            false => String::new(),
        };
        let typed = match &cmd.verb {
            Verb::Press(keys) => (keys[..] == ["return"]).then_some("")?,
            _ if is_a_click(cmd) => "",
            _ => cmd.typed()?.strip_suffix(LINE_BREAKS)?,
        };
        let text = format!("{there}{typed}");
        (!text.contains(LINE_BREAKS)).then_some((there, text))
    }
}

fn is_a_click(cmd: &Command) -> bool {
    let is_one = |button: &Button, times: u8| *button == Button::Left && times == 1;
    match &cmd.verb {
        Verb::Click { button, times, .. } => is_one(button, *times),
        Verb::Use(_, deed) => *deed == Deed::Press,
        _ => false,
    }
}

/// It speaks of no money and no password, for which they have rules of their own, and says yes to nothing: an AI that
/// has asked "Shall I book it?" goes and does it.
fn is_only_told(text: &str) -> bool {
    let is_more = [has_money, names_a_password, holds_a_secret, approves];
    !is_more.iter().any(|is| is(text))
}
