//! What there is to see in the windows of the app.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use std::time::Duration;

use dardo_data::Lack;
use dardo_kernel::Account;
use dardo_kernel::config::Book;
use dardo_knows::Last;
use dardo_language::Written;
use dardo_protocol::Label;
use dardo_protocol::brain::{Order, OrderBegan, Repeat, Tokens};
use dardo_providers::{Choice, Offer, Trouble};
use dardo_text::tongue::Tongue;
use dardo_update::Update;
use dardo_usage::Sent;

use crate::claude::{Brings, Missing};
use crate::limits::Used;
use crate::notice::Notice;
use crate::ports::{Provider, SpeechModel};
use crate::settings::Settings;
use crate::sharing::Sharing;

#[derive(Debug, Clone, PartialEq, Default)]
pub struct View {
    /// Of the program.
    pub version: &'static str,
    pub settings: Arc<Settings>,
    /// What the windows and the cards are written in, whatever they speak.
    /// `None`: nobody has asked their Mac yet.
    pub shown_in: Option<Written>,
    /// What they speak. An order in it cannot be a shortcut of theirs.
    pub tongue: Tongue,
    /// The letters of the two keys after Shift, on the keyboard of this Mac. `None`: it has none of ours there.
    pub after_shift: Option<[char; 2]>,
    /// What the user has to put right before anything can be done.
    pub problem: Option<Problem>,
    /// Who gets what. `None` until it is known.
    pub sharing: Option<Sharing>,
    /// The user has to say yes to that first.
    pub asks: bool,
    /// What comes for somebody who is to think, and what did not come.
    pub brings: Vec<Brings>,
    /// It is among the tools of Claude Code, since they wanted that just now.
    pub added_to_claude: bool,
    /// What the agent is doing. `None`: nobody is there yet.
    pub doing: Option<Label>,
    /// Nothing acts, and the model thinks about what they said in the conversation, or what they
    /// said with the keys held is not done yet. There is nothing to stop, and they go on with
    /// what they do.
    pub thinks: bool,
    pub talk: Talk,
    /// Why nobody hears them although they want it, when `problem` and `asks`
    /// do not say it. It goes on by itself once it can.
    pub live_waits: Option<Notice>,
    /// The lid of this Mac is closed over its microphone. Any other one hears.
    pub is_shut: bool,
    /// There is no internet, and what needs it waits until it is back.
    pub is_offline: bool,
    pub rehearsal: Option<Rehearsal>,
    /// What they asked for lately and what came of it, from the one that they
    /// said last.
    pub orders: Arc<Vec<Order>>,
    /// What they asked for last and is not over yet. It is in none of `orders`.
    pub goes_on: Option<OrderBegan>,
    /// What macOS does not let the app do.
    pub lacks: BTreeSet<Lack>,
    /// What they are asked for now, one after another, and how it can come.
    pub asked: Option<(Lack, Way)>,
    /// It wants to show them its icon in the menu bar, or something beside it, and only the
    /// windows know where that is. They answer with [`Wish::Icon`](crate::Wish::Icon), and again
    /// when it moves.
    pub seeks_icon: bool,
    /// Empty until somebody asked them what they need.
    pub providers: Vec<Provider>,
    /// Everybody who could think for them, in the order to show them in. Empty until
    /// they look at them.
    pub offers: Vec<Offer>,
    /// What there is to choose of whoever thinks for them, the one first that does while they have chosen
    /// none. `None`: nobody has said it yet.
    pub choices: Option<Vec<Choice>>,
    /// Whom they took last.
    pub taken: Option<Taken>,
    /// Who thinks for them now. `None`: nobody of the table, or it is not known yet.
    pub thinker: Option<Thinks>,
    /// Who pays for the model that thinks, with an account of theirs. Only the windows have it: it is in nothing that
    /// is written down or sent.
    pub account: Option<Account>,
    pub speech: Vec<SpeechModel>,
    pub download: Option<Download>,
    /// The model knows something about the user: what they asked for or said
    /// they prefer, or how they want it in one of their apps.
    pub knows_them: bool,
    /// All that they told it to remember. Nothing, for whoever wants no memory.
    pub known: Arc<Known>,
    /// How much of what they said is kept as sound.
    pub recorded: Duration,
    /// An older version of the app kept a list of tasks, and it is still there.
    pub has_old_tasks: bool,
    /// What is known of newer versions. `None`: nobody has looked yet, or
    /// nobody does.
    pub update: Option<Update>,
    /// What the models have read and written on one day, and when that was, in
    /// seconds since 1970. `None`: the brain has not said it.
    pub tokens: Option<(Tokens, f64)>,
    /// How much of their plan with Claude is used, while they want to see it.
    pub used: Used,
    /// What goes on by itself for them, the one that is due next first.
    pub repeats: Arc<Vec<Repeat>>,
    /// What left lately for those who make Dardo, from the oldest, letter for letter.
    pub sent: Arc<Vec<Sent>>,
    /// They may know how it is used. `None`: from here nobody can tell them.
    pub usage: Option<bool>,
    /// They hear how the voice sounds that reads aloud.
    pub is_sample: bool,
}

/// For the page where they see it, and change it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Known {
    pub book: Book,
    /// When each card was needed last, by its name.
    pub last: BTreeMap<String, Last>,
    /// Those that nobody needed for long. No model is told of them, until somebody names them.
    pub asleep: BTreeSet<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    /// See [`View::problem`] and [`View::asks`].
    NeedsYou,
    /// The same, and there is nothing that they left undone.
    Broken,
    Starting,
    /// Nothing comes of what they say until the internet is back.
    Offline,
    /// Live is off, or waits for another app: they hold the talk keys while
    /// they speak.
    Ready,
    Listening,
    Thinking,
    Working,
    /// There is a question on the screen.
    Asking,
    Paused,
}

impl View {
    /// Whether there is anything of them that can be forgotten. A record has
    /// something in it from the first order on.
    pub fn keeps_anything(&self) -> bool {
        let is_in_a_file = self.has_old_tasks || self.settings.record || !self.recorded.is_zero();
        is_in_a_file || self.knows_them || !self.orders.is_empty() || !self.sent.is_empty()
    }

    /// All of it in one word, for the icon in the menu bar and for whoever
    /// opens the box.
    pub fn status(&self) -> Status {
        match self.does() {
            Status::Starting | Status::Listening | Status::Thinking if self.is_offline => Status::Offline,
            status => status,
        }
    }

    /// The same, whether or not there is internet.
    fn does(&self) -> Status {
        match self.doing {
            Some(Label::Asking) => Status::Asking,
            Some(Label::Working) => Status::Working,
            // Who mutes it sees that at once.
            _ if self.thinks && (self.hears() || self.settings.holds_to_talk) => Status::Thinking,
            _ if self.hears() => Status::Listening,
            Some(Label::Thinking) => Status::Thinking,
            _ if self.is_broken() => Status::Broken,
            _ if self.problem.is_some() || self.asks => Status::NeedsYou,
            None => Status::Starting,
            // Who holds the keys to talk can say at once what to do instead.
            Some(Label::Listening | Label::Paused) if self.live_waits.is_some() => Status::Starting,
            Some(Label::Paused) if !self.settings.holds_to_talk => Status::Paused,
            Some(Label::Listening) if self.talk == Talk::LiveStarts => Status::Starting,
            Some(Label::Listening | Label::Paused) => Status::Ready,
        }
    }

    /// Something does not work, and it is not for want of their yes.
    pub fn is_broken(&self) -> bool {
        let fix = self.problem.as_ref().map(|problem| problem.fix);
        matches!(fix, Some(Fix::Models | Fix::Again))
    }

    /// Whether what they say now is for it.
    pub fn hears(&self) -> bool {
        self.live_waits.is_none() && matches!(self.talk, Talk::Held | Talk::Live { .. })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Problem {
    pub notice: Notice,
    pub fix: Fix,
}

/// What puts a problem right.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fix {
    /// To have that brought.
    Bring(Missing),
    /// To ask macOS for it.
    Allow(Lack),
    /// To change it in the settings of macOS, which asks nothing more.
    OpenSettings,
    /// To look at the models again.
    Models,
    /// To try once more.
    Again,
}

/// How something can still come that macOS was asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Way {
    /// They have its question or its settings in front of them.
    Asks,
    /// They did not allow it, and its settings are left.
    Settings,
    /// They were there, and only an app that begins sees what they changed.
    Restart,
}

/// Who hears the microphone.
#[derive(Debug, Clone, PartialEq, Default)]
pub enum Talk {
    #[default]
    Off,
    /// For as long as they hold the talk keys.
    Held,
    LiveStarts,
    /// Another app, as on a call, and this says which. Live goes on after that.
    Waits(String),
    /// With whom, and how many pictures a second they get.
    Live {
        with: String,
        fps: Option<f64>,
    },
}

/// Something that is only shown, and not done.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Rehearsal {
    Runs,
    /// The newest task has its steps.
    Done,
    Failed(String),
}

/// Who thinks.
#[derive(Debug, Clone, PartialEq)]
pub struct Thinks {
    pub provider: &'static dardo_providers::Provider,
    pub model: String,
    /// How much it is to, as they chose it. `None`: as Dardo asks for by itself.
    pub effort: Option<String>,
    /// Where it is, if the user said that. Empty: where the table has it.
    pub address: String,
    /// On this Mac: nothing goes anywhere for it.
    pub is_here: bool,
    /// Nothing is missing for it, as far as one sees from here.
    pub can: bool,
    /// What is, when the app can have it brought.
    pub missing: Option<Missing>,
}

/// Somebody who thinks from now on, once they have said a word.
#[derive(Debug, Clone, PartialEq)]
pub struct Taken {
    /// It is their first one, their second one: two may end alike.
    pub nth: u32,
    pub provider: &'static dardo_providers::Provider,
    /// `None`: they are asked right now, and the one before goes on.
    pub end: Option<Result<(), Trouble>>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Download {
    pub spec: String,
    /// How much of it is here, from 0 to 1, or why it did not come.
    pub share: Result<f64, String>,
    /// It comes again only when they want it.
    pub is_over: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_word_says_how_things_are() {
        let ready = View {
            doing: Some(Label::Listening),
            ..View::default()
        };
        assert_eq!(View::default().status(), Status::Starting);
        assert_eq!(ready.status(), Status::Ready);
        let paused = View {
            doing: Some(Label::Paused),
            ..View::default()
        };
        assert_eq!(paused.status(), Status::Paused);
        let mut holds = paused;
        Arc::make_mut(&mut holds.settings).hold_to_talk(true);
        assert_eq!(holds.status(), Status::Ready, "they can say what to do instead");
        holds.thinks = true;
        assert_eq!(holds.status(), Status::Thinking, "about what they have just said");
        let asks = View {
            asks: true,
            ..View::default()
        };
        assert_eq!(asks.status(), Status::NeedsYou);
        let broken = View {
            problem: Some(Problem {
                notice: Notice::line("Pick a model"),
                fix: Fix::Models,
            }),
            ..ready.clone()
        };
        assert_eq!(broken.status(), Status::Broken, "nothing that they left undone");
        let mut waits = broken;
        waits.problem.as_mut().unwrap().fix = Fix::Allow(Lack::Screen);
        assert_eq!(waits.status(), Status::NeedsYou);
    }

    #[test]
    fn without_internet_it_does_only_what_needs_none() {
        for (doing, talk, status) in [
            (None, Talk::Off, Status::Offline),
            (Some(Label::Listening), Talk::Held, Status::Offline),
            (Some(Label::Listening), Talk::LiveStarts, Status::Offline),
            (Some(Label::Thinking), Talk::Off, Status::Offline),
            (Some(Label::Listening), Talk::Off, Status::Ready),
            (Some(Label::Paused), Talk::Off, Status::Paused),
            (Some(Label::Working), Talk::Held, Status::Working),
            (Some(Label::Asking), Talk::Held, Status::Asking),
        ] {
            let view = View {
                doing,
                talk,
                is_offline: true,
                ..View::default()
            };
            assert_eq!(view.status(), status, "{doing:?}");
        }
        let asks = View {
            asks: true,
            is_offline: true,
            ..View::default()
        };
        assert_eq!(asks.status(), Status::NeedsYou, "they can say yes meanwhile");
    }

    #[test]
    fn what_goes_on_comes_before_what_is_missing() {
        let mut view = View {
            doing: Some(Label::Listening),
            talk: Talk::Held,
            asks: true,
            ..View::default()
        };
        assert_eq!(view.status(), Status::Listening);
        for (label, status) in [
            (Label::Thinking, Status::Listening),
            (Label::Working, Status::Working),
            (Label::Asking, Status::Asking),
        ] {
            view.doing = Some(label);
            assert_eq!(view.status(), status);
        }
        (view.doing, view.thinks) = (Some(Label::Listening), true);
        assert_eq!(view.status(), Status::Thinking, "about what they have just said");
        view.talk = Talk::Off;
        assert_eq!(view.status(), Status::NeedsYou, "they have muted it");
        view.thinks = false;
        view.talk = Talk::LiveStarts;
        view.doing = Some(Label::Thinking);
        assert_eq!(view.status(), Status::Thinking);
        (view.doing, view.asks) = (Some(Label::Listening), false);
        assert_eq!(view.status(), Status::Starting, "nobody hears them yet");
        view.talk = Talk::Waits("Zoom uses the microphone".into());
        for (label, status) in [(Label::Listening, Status::Ready), (Label::Working, Status::Working)] {
            view.doing = Some(label);
            assert_eq!(view.status(), status, "it is as if they had muted it");
        }
        view.live_waits = Some(Notice::line("The lid is closed"));
        for (label, status) in [
            (Label::Listening, Status::Starting),
            (Label::Paused, Status::Starting),
            (Label::Thinking, Status::Thinking),
            (Label::Working, Status::Working),
        ] {
            (view.doing, view.talk) = (Some(label), Talk::Held);
            assert_eq!(view.status(), status, "nobody hears them now");
        }
    }
}
