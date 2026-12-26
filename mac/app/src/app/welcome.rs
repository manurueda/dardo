//! Whoever has never used it has a list of what to do first, and then sees where
//! it lives. Nobody else is told any of it.

use std::time::Duration;

use dardo_language::Texts;
use dardo_lines::Verb;
use dardo_stage::FirstSteps;
use dardo_system::Point;

use super::did::Did;
use super::live::Live;
use super::whats_new::ALL_OF_IT;
use super::{App, Errand};
use crate::shortcut::TalkKey;
use crate::show::now;
use crate::view::Download;

const LOOKS: Duration = Duration::from_secs(1);

/// What they do first, in this order. Every Mac has what that takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum First {
    /// Who holds the keys to talk can say nothing before they know that.
    Hold,
    Open,
    Write,
    Mute,
    Report,
}

const ALL: [First; 5] = [First::Hold, First::Open, First::Write, First::Mute, First::Report];

#[derive(Default)]
pub(super) struct Welcome {
    at: At,
    /// What they have done of it.
    done: Vec<First>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum At {
    /// Something else is missing, and they are told so elsewhere.
    #[default]
    Waits,
    List,
    /// Its icon in the menu bar. Only the windows know where that is.
    Home,
}

impl First {
    /// `keys`: those that mute it, or that they hold to talk. `None`: they cannot do that.
    fn says(self, texts: &Texts, keys: Option<&TalkKey>, holds: bool) -> Option<String> {
        let welcome = &texts.welcome;
        Some(match self {
            First::Hold if !holds => return None,
            First::Mute if holds => return None,
            First::Hold => {
                let [before, after] = texts.keys.to_hold;
                [before, &keys?.shown(&texts.keys), after].concat()
            }
            First::Open => welcome.open.into(),
            First::Write => welcome.write.into(),
            First::Mute => match keys? {
                TalkKey::ControlTwice => welcome.mute_with_control.into(),
                TalkKey::Keys(keys) => (welcome.mute)(&keys.shown(&texts.keys.names)),
            },
            First::Report => welcome.report.into(),
        })
    }

    /// Whether they have done it, when that came of what they said or pressed.
    fn is_it(self, did: Did) -> bool {
        match self {
            First::Hold => did == Did::Talked,
            First::Open => matches!(did, Did::Ran(Verb::Open { .. })),
            First::Write => did == Did::Wrote,
            First::Mute => did == Did::Unmuted,
            First::Report => did == Did::Reported,
        }
    }
}

impl Welcome {
    pub fn did(&mut self, did: Did) {
        let new = ALL.into_iter().filter(|first| first.is_it(did));
        self.done.extend(new);
    }

    /// `download`: what they wait for. The rest as in [`First::says`].
    fn steps(&self, download: Option<&Download>, keys: Option<&TalkKey>, holds: bool, texts: &Texts) -> FirstSteps {
        let tries = ALL.into_iter().filter_map(|first| {
            let says = first.says(texts, keys, holds)?;
            Some((says, self.done.contains(&first)))
        });
        FirstSteps {
            waits: download.map(|download| loads(download, texts)),
            tries: tries.collect(),
        }
    }
}

impl App {
    /// What they have to click on is beside the pointer until they do.
    pub(super) fn hint(&mut self) {
        let hint = self.is_at_the_switch().then_some(self.shown().welcome.click_here);
        self.show.stage.hint(hint, now());
    }

    pub(super) fn follow_welcome(&mut self) {
        self.view.seeks_icon = self.welcomes(At::Home);
        // Whatever else it lacks, they are told before its speech model comes.
        let (is_deaf, holds) = (self.view.download.is_some(), self.view.settings.holds_to_talk);
        let waits = || is_deaf && self.live_waits(self.shown()).is_some();
        // Nobody hears those who hold the keys to talk before they do.
        let is_ready = || holds && self.open.is_some() && self.problem(self.shown()).is_none();
        if self.welcomes(At::Waits) && (self.live.is_on() || waits() || is_ready()) {
            self.begin_welcome(is_deaf && !holds);
        }
        let is_list = self.welcomes(At::List);
        self.look_while(is_list, Errand::Welcome, LOOKS, App::look_at_welcome);
        if let Some(welcome) = self.welcome.as_ref().filter(|_| is_list) {
            let keys = self.talk_keys.as_ref().ok();
            let steps = welcome.steps(self.view.download.as_ref(), keys, holds, self.shown());
            self.show.stage.first_steps(Some(&steps), now());
        }
    }

    fn welcomes(&self, at: At) -> bool {
        self.welcome.as_ref().is_some_and(|welcome| welcome.at == at)
    }

    fn begin_welcome(&mut self, is_deaf: bool) {
        let Some(welcome) = &mut self.welcome else { return };
        welcome.at = At::List;
        if is_deaf {
            self.show.stage.say(self.shown().welcome.not_yet, now());
        }
    }

    /// Once they have done all of it, or want no more of it.
    fn look_at_welcome(&mut self) {
        let is_over = !self.show.stage.shows_first_steps(now());
        // First they look at what it did for them.
        let is_free = !self.live.hears_somebody() && !self.is_at_work() && !self.show.stage.is_read(now());
        if is_over && is_free {
            self.show.stage.first_steps(None, now());
            self.welcome.iter_mut().for_each(|welcome| welcome.at = At::Home);
        }
    }

    /// `None`: nobody sees its icon there. The others leave it no room, or the
    /// whole menu bar is hidden.
    pub(super) fn found_home(&mut self, place: Option<Point>) {
        let Some(welcome) = self.welcome.take_if(|welcome| welcome.at == At::Home) else {
            return;
        };
        let shown = self.shown();
        let texts = &shown.welcome;
        let (home, [before, after]) = match place {
            Some(_) => (texts.home, texts.home_with_keys),
            None => (texts.no_home, texts.no_home_with_keys),
        };
        let is_known = welcome.done.contains(&First::Mute) || self.live == Live::Off;
        let keys = match place {
            Some(_) => self.talk_keys.clone().ok().filter(|_| !is_known),
            None => self.view.settings.open.clone().map(TalkKey::Keys),
        };
        if let Some(place) = place {
            self.show.stage.point(place, now());
        }
        match keys {
            Some(keys) => {
                let text = [before, &keys.shown(&shown.keys), after];
                self.show.stage.say_keys(text, keys.keys(&shown.keys.names), now());
            }
            None => self.show.stage.say(home, now()),
        }
        self.change(|settings| {
            settings.welcomed = true;
            settings.known_news = ALL_OF_IT;
        });
    }
}

/// How far its speech model is, or why that does not come.
fn loads(download: &Download, texts: &Texts) -> String {
    match &download.share {
        Ok(share) => (texts.welcome.loads)(100.0 * share),
        Err(why) => why.clone(),
    }
}
