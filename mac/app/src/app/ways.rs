//! The buttons under what did not work: how to go on.

use dardo_data::Lack;
use dardo_eyes::Hold;
use dardo_language::Texts;
use dardo_protocol::Way as Proposed;
use dardo_stage::{Icon, Touch, Way};
use dardo_text::sentences::sentences;

use super::{App, Request};

/// So many of them there is room for, besides the one that reports it.
const MOST: usize = 2;
/// Without these nothing goes on.
const NEEDED: [Lack; 2] = [Lack::Screen, Lack::Accessibility];

impl App {
    /// What the brain proposes. None of that helps while macOS keeps the screen or the apps from Dardo, and only the app
    /// knows of it.
    pub(super) fn ways_on(&self, proposed: Vec<Proposed>) -> Vec<Way> {
        if self.hides == Some(Hold::NoAccess) || self.forbidden().is_some() {
            return vec![opens_settings(self.tongue.texts())];
        }
        let way = |way: Proposed| Way {
            icon: Icon::named(way.icon.as_deref().unwrap_or_default()),
            says: way.says,
            press: Touch::GoesOn(way.order),
        };
        proposed.into_iter().take(MOST).map(way).collect()
    }

    /// They pressed one. Whoever thinks may have written its `order`, so it goes to the brain as what it is: no words of
    /// theirs.
    pub(super) fn go_on(&mut self, order: String) {
        self.view.rehearsal = None;
        self.show.stage.user_begins();
        self.listens_to_them();
        self.want(Request::GoOn(order));
    }

    pub(super) fn forbidden(&self) -> Option<Lack> {
        NEEDED.into_iter().find(|lack| self.view.lacks.contains(lack))
    }

    /// macOS took it away while Dardo was at what they had asked for.
    pub(super) fn tell_forbidden(&mut self) {
        if let Some(lack) = self.forbidden() {
            let ways = vec![opens_settings(self.tongue.texts())];
            self.show_failure(self.goes_without(lack), vec![], ways, false);
        }
    }

    /// They gave it back, and nobody has to read that it is missing.
    pub(super) fn is_allowed_again(&mut self) {
        for lack in NEEDED {
            self.show.stage.works_after_all(&self.goes_without(lack));
        }
    }

    /// What is the matter. How to mend it they are told at the switch.
    fn goes_without(&self, lack: Lack) -> String {
        let full = lack.told(&self.tongue.texts().notices).full;
        sentences(full, self.tongue).first().copied().unwrap_or(full).into()
    }
}

/// Where macOS lets them allow it.
fn opens_settings(texts: &Texts) -> Way {
    Way {
        says: texts.first_steps.open_system_settings.into(),
        icon: Icon::Settings,
        press: Touch::OpenSettings,
    }
}
