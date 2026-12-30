//! The answer, in a window of its own: its words can be selected, and it takes
//! the keyboard only for that. What did not work has one, too.

use std::rc::Rc;
use std::sync::Arc;
use std::time::Instant;

use dardo_language::texts;
use dardo_system::{Display, Rect};

use super::card::Card;
use super::panel::{Closes, Level, Setting, Window};
use super::watching::hear_moves;
use crate::board::Mark;
use crate::geometry::display_of;
use crate::life::{Presence, earliest};
use crate::mood::Mood;
use crate::scene::Scene;
use crate::standing::Standing;
use crate::taken::Taken;
use crate::theme::Look;
use crate::touch::Touch;
use crate::underline::grown;

#[derive(Default)]
pub(super) struct OnAnswer {
    shown: Option<Shown>,
    /// Of the buttons on its card.
    buttons: Presence,
}

struct Shown {
    number: u64,
    /// With letters of the usual size.
    wide: f64,
    card: Card,
    window: Window,
    /// By what it is about, and its display.
    standing: Standing<(Option<Rect>, Rect)>,
}

impl OnAnswer {
    /// `card`: what is on it, and how wide it is. `taken`: what it leaves free on each display.
    /// Returns when it looks different the next time by itself.
    pub fn show(
        &mut self,
        card: Option<(&Arc<Mark>, f64)>,
        scene: &Scene,
        setting: &Setting,
        touch: &Rc<dyn Fn(Touch)>,
        taken: impl Fn(Display) -> Taken,
        now: Instant,
    ) -> Option<Instant> {
        let there = card.and_then(|(mark, wide)| Some((mark, wide, home(mark, &setting.displays)?)));
        let Some((mark, wide, home)) = there else {
            self.clear();
            return None;
        };
        let (shown, _before) = match self.shown.take() {
            Some(shown) if (shown.number, shown.wide) == (mark.number, wide) => (shown, None),
            // That one goes when this one is there.
            before => (Shown::new(setting, home, mark, wide, touch), before),
        };
        let shown = self.shown.insert(shown);
        let life = mark.life.seen_with(setting.look);
        shown.window.fade(life.opacity(now));
        let lines = grown(life.arrived(), now);
        shown.card.underline(lines);
        shown.place(mark.drawing.shape.bounds(), home.area, &taken(home));
        shown.window.show();
        if scene.moods.at(now).mood == Mood::Working {
            // The agent is about to type into an app.
            shown.window.give_back_keyboard();
        }
        earliest([life.changes(now), (lines < 1.0).then_some(now)])
    }

    pub fn clear(&mut self) {
        *self = OnAnswer::default();
    }

    /// `is_on`: the user has the pointer on it. Returns when it looks different
    /// the next time by itself.
    pub fn hover(&mut self, is_on: bool, look: Look, now: Instant) -> Option<Instant> {
        let buttons = &self.shown.as_ref()?.card.buttons;
        buttons.follow(is_on, &mut self.buttons, look, now)
    }

    pub fn window(&self) -> Option<&Window> {
        self.shown.as_ref().map(|shown| &shown.window)
    }

    /// How wide the card is, if it is the one with that number.
    pub fn wide(&self, number: u64) -> Option<f64> {
        self.shown
            .as_ref()
            .filter(|shown| shown.number == number)
            .map(|shown| shown.wide)
    }

    /// Its number, and where it is.
    pub fn area(&self) -> Option<(u64, Rect)> {
        self.shown.as_ref().map(|shown| (shown.number, shown.window.area()))
    }
}

/// It is there to be read also when its display is not: then it is on the
/// nearest one.
pub(super) fn home(mark: &Mark, displays: &[Display]) -> Option<Display> {
    let same = displays.iter().find(|display| display.id == mark.home.id);
    same.copied().or_else(|| display_of(mark.home.area.center(), displays))
}

impl Shown {
    fn new(setting: &Setting, home: Display, mark: &Mark, wide: f64, touch: &Rc<dyn Fn(Touch)>) -> Shown {
        let number = mark.number;
        let canvas = setting.canvas(home);
        let card = Card::new(
            setting.marker,
            canvas,
            texts(setting.shown_in),
            number,
            &mark.drawing,
            Card::most(canvas, wide, home.area),
            touch.clone(),
        );
        if setting.look.is_glass() {
            card.plate.blur(setting.marker);
        }
        hear_moves(&card.plate.view);
        let touch = touch.clone();
        let closes = Closes::new(card.cross, move || touch(Touch::Dismiss(number)));
        let area = card.place(None, home.area, &Taken::default());
        let window = Window::new(setting, Level::Answer, &card.plate.view, area, Some(closes));
        Shown {
            number,
            wide,
            card,
            window,
            standing: Standing::nowhere(),
        }
    }

    fn place(&mut self, about: Option<Rect>, display: Rect, taken: &Taken) {
        let best = || Some(self.card.place(about, display, taken));
        self.window.place(self.standing.stand((about, display), taken, best));
    }
}
