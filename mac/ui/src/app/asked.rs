//! What the agent wants of the windows, as the user asks it to.

use dardo_language::ENGLISH;
use dardo_lines::itself::Part;
use objc2_app_kit::NSWindow;

use super::App;
use crate::pages::{knows, place};
use crate::shown::Window;

pub enum Asked {
    Open {
        part: Part,
        /// The user has it before them. Otherwise it takes nothing from what they
        /// have there.
        in_front: bool,
        /// Hears the number that macOS has for the window. `None`: it does not open.
        tell: Box<dyn FnOnce(Option<u32>) + Send>,
    },
    /// What they ask goes away, as if the user had pressed Cancel there. It hears
    /// whether one of them asked anything.
    Cancel(Box<dyn FnOnce(bool) + Send>),
}

impl App {
    pub fn answer(&self, asked: Asked) {
        match asked {
            Asked::Open { part, in_front, tell } => {
                let window = self.open_part(part, in_front);
                self.follow(true);
                tell(window.and_then(|window| self.host.number(window)));
            }
            Asked::Cancel(tell) => tell(self.cancel()),
        }
    }

    /// As their button that keeps everything. Whether a window asked anything.
    pub(super) fn cancel(&self) -> bool {
        let asked = self.own.borrow_mut().turn_away();
        self.follow(false);
        asked
    }

    /// To the question of the first window. Whether they were somewhere else in it.
    pub(super) fn goes_back(&self) -> bool {
        let goes = place::back(&self.view.borrow(), &mut self.own.borrow_mut());
        self.follow(false);
        goes
    }

    fn open_part(&self, part: Part, in_front: bool) -> Option<&NSWindow> {
        let window = match part {
            Part::Settings => Window::Settings,
            Part::History => Window::History,
            Part::Knows(_) | Part::MyWords | Part::Shortcuts => Window::Knows,
            // It is gone as soon as the user is elsewhere, and they are.
            Part::Menu if !in_front => return None,
            Part::Menu => return self.open_box(),
            // The app shows it by itself.
            Part::News | Part::ToDo | Part::Steps | Part::SignIn => return None,
        };
        // All that a page has, and not the one that they looked at there.
        let mut own = self.own.borrow_mut();
        own.order = None;
        let name = match &part {
            Part::Knows(name) => name.as_deref(),
            Part::MyWords => Some(ENGLISH.window.my_words),
            _ => None,
        };
        knows::show(name, &self.view.borrow(), &mut own);
        drop(own);
        Some(self.open(window, in_front))
    }
}
