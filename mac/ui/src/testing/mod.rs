//! What a user does with a page, without a window, and the windows without
//! the user's screen.

pub mod choosing;
pub mod options;
mod picture;
pub mod samples;

use dardo_app::{Settings, View, Wish};
use objc2::MainThreadMarker;
use objc2::rc::Retained;
use objc2_app_kit::{NSButton, NSColor};
use objc2_foundation::NSSize;

use crate::page::{Control, How, Kind, Lines, Page, Seconds, Tally, ToPress};
use crate::pages::how::behind;
use crate::pages::limits::beside_the_icon;
use crate::pages::repeats::beside_the_dart;
use crate::shell::icon::dress;

pub use crate::app::App;
pub use crate::draw::{Act, Floor, LessonView, List, Sheet, turn};
pub use crate::own::{Own, Todo};
pub use crate::pages::knows::{Knows, Refused, Which, Whole};
pub use crate::pages::place::At;
pub use crate::run::run_on;
pub use crate::shown::{Body, Content, Looked, Pages, Shown, Window};
pub use crate::windows::Windows;
pub use picture::OffScreen;

/// What there is of it in the menu bar, without one, and how large that is.
pub fn in_the_menu_bar(view: &View, own: &Own, mtm: MainThreadMarker) -> (Retained<NSButton>, NSSize) {
    let button = NSButton::new(mtm);
    // What stands in the menu bar has the colour of its letters.
    button.setContentTintColor(Some(&NSColor::labelColor()));
    button.setBordered(false);
    let used = beside_the_icon(view, || own.clock);
    let number = used.as_ref().map_or("", |(number, _)| number);
    let beside = beside_the_dart(view, || own.clock);
    dress(&button, view.status(), behind(view).is_some(), beside.as_ref(), number);
    let size = NSSize::new(button.fittingSize().width, 24.0);
    (button, size)
}

/// What a page is made of.
pub mod page {
    pub use crate::page::*;
}

/// The Mac the windows are on.
pub mod host {
    pub use crate::clock::Clock;
    pub use crate::host::*;
    pub use crate::own::{Login, Trouble};
    pub use crate::place::Display;
    pub use crate::shortcuts::Key;
    pub use crate::this_mac::ThisMac;
}

/// What stands in a field of many lines once they press Return there.
fn another_line(text: &str) -> String {
    format!("{text}\n")
}

/// What there is to read in it, first its line and then what is under that.
fn used(tally: &Tally) -> Vec<&str> {
    let counts = tally.counts.iter().flat_map(|count| [&*count.number, count.of]);
    let plan = tally.plan.iter().flat_map(|plan| [plan.renews, &*plan.at]);
    [&*tally.of].into_iter().chain(counts).chain(plan).collect()
}

impl Page {
    /// All there is to read, in its order.
    pub fn words(&self) -> Vec<&str> {
        let texts = self.0.iter().flat_map(|row| {
            let used = row.controls.iter().filter_map(|control| match &control.kind {
                Kind::Tally(tally) => Some(used(tally)),
                _ => None,
            });
            [&*row.words, &*row.then, &*row.note].into_iter().chain(used.flatten())
        });
        texts.filter(|text| !text.is_empty()).collect()
    }

    pub fn has(&self, name: &str) -> bool {
        self.find(name).is_some()
    }

    fn find(&self, name: &str) -> Option<&Kind> {
        let controls = self.0.iter().flat_map(|row| &row.controls);
        let Control { kind, .. } = controls.into_iter().find(|control| control.name == name)?;
        Some(kind)
    }

    pub fn control(&self, name: &str) -> &Kind {
        let names = || {
            self.0
                .iter()
                .flat_map(|row| &row.controls)
                .map(|control| &*control.name)
        };
        self.find(name)
            .unwrap_or_else(|| panic!("no {name:?} in {:?}", names().collect::<Vec<_>>()))
    }

    pub fn press(&self, name: &str, own: &mut Own) {
        match self.control(name) {
            Kind::Button { press, .. } => press.run((), own),
            _ => panic!("{name:?} is no button"),
        }
    }

    /// The words of a row, which can be clicked.
    pub fn open(&self, words: &str, own: &mut Own) {
        let row = self.0.iter().find(|row| row.words == words);
        let press = row.and_then(|row| row.press.as_ref());
        press.unwrap_or_else(|| panic!("{words:?} opens nothing")).run((), own);
    }

    pub fn write(&self, name: &str, text: &str, own: &mut Own) {
        match self.control(name) {
            Kind::Field { typed, .. } | Kind::Writes { typed, .. } => typed.run(text.into(), own),
            _ => panic!("{name:?} is no field"),
        }
    }

    pub fn enter(&self, name: &str, own: &mut Own) {
        match self.control(name) {
            Kind::Writes {
                text,
                lines: Lines::Each,
                typed,
                ..
            } => typed.run(another_line(text), own),
            Kind::Field { entered, .. } | Kind::Writes { entered, .. } => entered.run((), own),
            _ => panic!("{name:?} is no field"),
        }
    }

    pub fn is_on(&self, name: &str) -> bool {
        match self.control(name) {
            Kind::Switch { is_on, .. } | Kind::Play { is_on, .. } => *is_on,
            _ => panic!("{name:?} is no switch"),
        }
    }

    pub fn turn(&self, name: &str, on: bool, own: &mut Own) {
        match self.control(name) {
            Kind::Switch { turn, .. } | Kind::Play { turn, .. } => turn.run(on, own),
            _ => panic!("{name:?} is no switch"),
        }
    }

    pub fn seconds(&self, name: &str) -> Seconds {
        match self.control(name) {
            Kind::Seconds { seconds, .. } => *seconds,
            _ => panic!("{name:?} has no seconds"),
        }
    }

    pub fn set(&self, name: &str, seconds: u32, own: &mut Own) {
        match self.control(name) {
            Kind::Seconds { set, .. } => set.run(seconds, own),
            _ => panic!("{name:?} has no seconds"),
        }
    }

    /// The options, the ways or who could think, and the one that is chosen.
    pub fn options(&self, name: &str) -> (Vec<&str>, Option<&str>) {
        let (options, chosen): (Vec<&str>, _) = match self.control(name) {
            Kind::Choice { options, chosen, .. } => (options.iter().map(|option| &*option.words).collect(), chosen),
            Kind::Ways { ways, chosen, .. } => (ways.iter().map(|(_, words)| &**words).collect(), chosen),
            Kind::Listens { ways, chosen, .. } => (ways.iter().map(|way| &*way.heard).collect(), chosen),
            Kind::Minds { minds, .. } => {
                let lit = minds.iter().position(|mind| mind.how == How::Lit);
                (minds.iter().map(|mind| &*mind.name).collect(), &lit.clone())
            }
            Kind::Places { places, .. } => (places.iter().map(|place| &*place.name).collect(), &None),
            _ => panic!("{name:?} is no choice"),
        };
        let chosen = chosen.map(|place| options[place]);
        (options, chosen)
    }

    /// Those of the table who are on small keys.
    pub fn find_others(&self) -> Option<Vec<String>> {
        let mut kinds = self.0.iter().flat_map(|row| &row.controls).map(|control| &control.kind);
        kinds.find_map(|kind| match kind {
            Kind::Minds {
                minds, are_small: true, ..
            } => Some(minds.iter().map(|mind| mind.name.clone()).collect()),
            _ => None,
        })
    }

    /// What each option shows in place of its words.
    pub fn keys(&self, name: &str) -> Vec<Option<&ToPress>> {
        match self.control(name) {
            Kind::Choice { options, .. } => options.iter().map(|option| option.keys.as_ref()).collect(),
            _ => panic!("{name:?} is no choice"),
        }
    }

    pub fn choose(&self, name: &str, option: &str, own: &mut Own) {
        let (options, _) = self.options(name);
        let place = options.iter().position(|one| *one == option);
        let place = place.unwrap_or_else(|| panic!("no {option:?} in {options:?}"));
        if let Kind::Choice { choose, .. }
        | Kind::Ways { choose, .. }
        | Kind::Listens { choose, .. }
        | Kind::Minds { press: choose, .. }
        | Kind::Places { press: choose, .. } = self.control(name)
        {
            choose.run(place, own);
        }
    }
}

impl Own {
    /// What has gone to the app since the last time.
    pub fn wishes(&mut self) -> Vec<Wish> {
        let mut wishes = vec![];
        for todo in self.take_todo() {
            match todo {
                Todo::Wish(wish) => wishes.push(wish),
                other => self.todo.push(other),
            }
        }
        wishes
    }

    /// These settings, once the app has done what the user wants.
    pub fn changed(&mut self, settings: &Settings) -> Settings {
        let mut settings = settings.clone();
        for wish in self.wishes() {
            match wish {
                Wish::Change(change) => change(&mut settings),
                _ => panic!("it is no change of the settings"),
            }
        }
        settings
    }
}
