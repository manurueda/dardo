//! The user's mouse and keyboard in Drive mode on X11: what goes out for a
//! line, how fast, what holds it up and what ends it in the middle.
//!
//! X11 knows keys and no characters, and what a key types depends on the
//! layout, on Caps Lock and on what else is down. So a text is typed on the
//! first layout and without Caps Lock, and what has no key there is lent one
//! that types nothing.

mod blind;
#[cfg(test)]
mod fake;
pub mod keyboard;
mod keys;
mod own_terminal;
#[cfg(test)]
mod tests;

use std::time::Duration;

use dardo_console::backend::{GoesOn, Input};
use dardo_console::plan::{Held, PlannedEvent};
use dardo_console::privacy::TargetBinding;
use dardo_protocol::{Mode, NotDone};

pub use self::blind::{BlindHands, InTheTerminal, Remote};
use self::keyboard::Keyboard;
use self::keys::Keys;
use self::own_terminal::OwnTerminal;
pub use self::own_terminal::{Owners, Place, is_the_terminal, window_of_the_terminal};
use crate::input::{ElementsOnly, symbols};
use crate::keysyms::{FOR_THE_DESKTOP, MODIFIERS, is_media, keysym, scroll_buttons, x_button};

/// Between two characters. The server loses none, but an input method can mix
/// up what comes all at once.
const BETWEEN_CHARACTERS: Duration = Duration::from_millis(8);
/// A click brings its window to the front and a key can open one, and until
/// then the keys go to the window before it.
const SETTLES: Duration = Duration::from_millis(100);
/// Of a drag.
const STEPS: u8 = 8;
const STEP: Duration = Duration::from_millis(12);
/// What something is dropped on has to say first that it takes it.
const TAKES_THE_DROP: Duration = Duration::from_millis(100);
/// How often the hands look whether the user still holds the key for the voice.
const LOOKS: Duration = Duration::from_millis(10);
/// So long one line waits for that in all. The brain waits 30 s for a line
/// (`RUNS_WITHIN` in brain/server/src/session/client.rs).
const WAITS: Duration = Duration::from_secs(10);

const RELEASE: &str = "release Shift, Ctrl, Alt and Super before Dardo types";
const ANOTHER_WINDOW: &str = "another window came to the front while Dardo waited";
/// For the model: nobody else knows what such a shortcut does.
const WITH_CONTROL: &str = "the user pressed Ctrl just as a letter went out, so that was a shortcut and no letter. \
                            The text ends there: look what it did before you go on";

/// For the model, which can do something about it. The hands on Windows say the
/// same.
const NO_KEYS: &str = "the window in front is the terminal that Dardo runs in, which takes no keys of the agent. \
                       Click the window you mean first, or open its app";
/// Not even to select something: the middle button pastes, line ends and all,
/// and so does what is dropped there.
const NO_CLICKS: &str =
    "that is the terminal that Dardo runs in, which takes no clicks of the agent. Open the app you mean instead";

/// What stays on without a finger on it.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Locks {
    /// Which one of those that the user has set up, from 0.
    pub layout: u8,
    pub caps: bool,
}

/// A key such as Shift, Ctrl or AltGr, which changes what the others do.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Modifier {
    /// 0: it stays without one.
    pub key: u8,
    pub is_control: bool,
}

/// What the mouse and the keyboard of an X server do and tell.
pub trait Server {
    fn key(&mut self, key: u8, down: bool) -> Result<(), String>;
    /// By its number in X.
    fn button(&mut self, button: u8, down: bool) -> Result<(), String>;
    fn point_at(&mut self, place: Place) -> Result<(), String>;
    fn pointer(&mut self) -> Result<Place, String>;
    /// The one that these keys are of.
    fn keyboard(&mut self) -> Result<Keyboard, String>;
    /// The keys that type nothing on any keyboard here.
    fn free_keys(&mut self) -> Result<Vec<u8>, String>;
    /// From now on the key types this and nothing else; 0 is nothing at all.
    fn set_key(&mut self, key: u8, symbol: u32) -> Result<(), String>;
    fn locks(&mut self) -> Result<Locks, String>;
    fn set_locks(&mut self, locks: Locks) -> Result<(), String>;
    /// Those that are down, whoever holds them, once all of the above is
    /// done: nothing else gets between it and this.
    fn modifiers_down(&mut self) -> Result<Vec<Modifier>, String>;
    /// The user pressed or turned something since this was last asked.
    fn user_did_something(&mut self) -> bool;
    /// Waits that long, once the server has done all of the above.
    fn rest(&mut self, time: Duration) -> Result<(), String>;
    /// Waits until the window manager has let all clicks through. They pass
    /// through its hands before an app gets them, and the keys do not.
    fn manager_is_through(&mut self) -> Result<(), String>;
}

pub struct Hands<S: Server + Owners> {
    server: S,
    own_terminal: OwnTerminal,
    held: Held,
    keys: Keys,
    /// Another window may be on its way to the front since the last line.
    clicked: bool,
    pressed: bool,
    /// How long this line has waited for the user.
    waited: Duration,
}

impl<S: Server + Owners> Hands<S> {
    pub fn new(mut server: S) -> Result<Hands<S>, String> {
        Ok(Hands {
            own_terminal: OwnTerminal::find(&mut server)?,
            server,
            held: Held::default(),
            keys: Keys::default(),
            clicked: false,
            pressed: false,
            waited: Duration::ZERO,
        })
    }

    fn line(
        &mut self,
        events: &[PlannedEvent],
        target: Option<TargetBinding>,
        goes_on: GoesOn<'_>,
    ) -> Result<(), String> {
        // Of what they did until now the session has heard.
        self.server.user_did_something();
        self.waited = Duration::ZERO;
        let front = loop {
            let front = match events.iter().any(is_typed) {
                true => Some(self.front(events.iter().any(is_a_text))?),
                false => None,
            };
            self.may_reach(events, front, target)?;
            let pointer = self.server.pointer()?;
            // The last thing before any of it goes out, and what was looked at
            // before a wait is old after it.
            if !self.waits(goes_on)? {
                break front;
            }
            if names_no_place(events) && self.server.pointer()? != pointer {
                return Err(NotDone::Interrupted.saying("the user moved the pointer while Dardo waited"));
            }
        };
        match events.iter().any(is_a_character) {
            true => self.unlocked(|hands| hands.perform(events, front, goes_on)),
            false => self.perform(events, front, goes_on),
        }
    }

    /// The window that gets the keys, once the one that may be on its way there
    /// has come. A text waits for what a key opened, too; a key that follows
    /// another one goes where that one went.
    fn front(&mut self, is_a_text: bool) -> Result<u32, String> {
        self.pressed &= is_a_text;
        self.settle()?;
        self.keys.read(&mut self.server)?;
        self.server.window_in_front()
    }

    fn settle(&mut self) -> Result<(), String> {
        if self.clicked || self.pressed {
            self.server.manager_is_through()?;
            self.server.rest(SETTLES)?;
        }
        (self.clicked, self.pressed) = (false, false);
        Ok(())
    }

    /// While the user holds Control, nothing goes out: with it a letter is a
    /// shortcut, and what is dropped a copy. It is the key for the voice, so it
    /// is no reason to give up, as any other modifier is. `false`: it is not
    /// down. Between this answer and the next event is a fraction of a
    /// millisecond, and X11 has no way to close that: a text has hundreds of
    /// such moments, so [`write`](Self::write) asks once more.
    fn waits(&mut self, goes_on: GoesOn<'_>) -> Result<bool, String> {
        if !self.they_hold_control()? {
            return Ok(false);
        }
        // The window that Dardo itself has called is not another one.
        self.settle()?;
        let front = self.server.window_in_front()?;
        while self.they_hold_control()? {
            if self.waited >= WAITS {
                return Err(NotDone::BadCommand.saying(RELEASE));
            }
            self.server.rest(LOOKS)?;
            self.waited += LOOKS;
            goes_on()?;
            self.nobody_took_over()?;
        }
        match self.server.window_in_front()? == front {
            true => Ok(true),
            false => Err(NotDone::OffTargetWindow.saying(ANOTHER_WINDOW)),
        }
    }

    /// Control and nothing else. What Dardo itself holds does not count.
    fn they_hold_control(&mut self) -> Result<bool, String> {
        let mut theirs = self.server.modifiers_down()?;
        theirs.retain(|modifier| !self.keys.is_down(modifier.key));
        match theirs.iter().all(|modifier| modifier.is_control) {
            true => Ok(!theirs.is_empty()),
            false => Err(NotDone::BadCommand.saying(RELEASE)),
        }
    }

    /// Asked before any of the line goes out: it reaches no window that is not
    /// for it.
    fn may_reach(
        &mut self,
        events: &[PlannedEvent],
        front: Option<u32>,
        target: Option<TargetBinding>,
    ) -> Result<(), String> {
        let (mut clicked, mut scrolled) = (vec![], vec![]);
        let mut place = self.server.pointer()?;
        for event in events {
            match event {
                PlannedEvent::MouseMove { x, y } => place = pixel((*x, *y)),
                PlannedEvent::MouseDown { .. } | PlannedEvent::MouseUp { .. } => {
                    clicked.push(self.server.window_at(place)?);
                }
                PlannedEvent::Scroll { .. } => scrolled.push(self.server.window_at(place)?),
                _ => {}
            }
        }
        let mut is_ours = |window: u32| self.own_terminal.is(window, &mut self.server);
        if front.is_some_and(&mut is_ours) && is_for_the_window(events, &self.held) {
            return Err(NotDone::OffTargetWindow.saying(NO_KEYS));
        }
        if clicked.iter().copied().any(is_ours) {
            return Err(NotDone::OffTargetWindow.saying(NO_CLICKS));
        }
        let Some(target) = target else {
            return Ok(());
        };
        let mut is_there = |window: u32| self.server.owner(window) == Some(target);
        if !front.is_none_or(&mut is_there) {
            return Err(NotDone::OffTargetWindow.saying("the target app is not in front"));
        }
        match clicked.into_iter().chain(scrolled).all(is_there) {
            true => Ok(()),
            false => Err(NotDone::OffTargetWindow.as_str().into()),
        }
    }

    /// On the first layout and without Caps Lock. Then both are again as the
    /// user had them.
    fn unlocked(&mut self, work: impl FnOnce(&mut Self) -> Result<(), String>) -> Result<(), String> {
        let theirs = self.server.locks()?;
        if theirs == Locks::default() {
            return work(self);
        }
        self.server.set_locks(Locks::default())?;
        let done = work(self);
        self.server.set_locks(theirs)?;
        done
    }

    fn perform(&mut self, events: &[PlannedEvent], front: Option<u32>, goes_on: GoesOn<'_>) -> Result<(), String> {
        for event in events {
            match event {
                PlannedEvent::MouseMove { x, y } => self.go_to((*x, *y), goes_on)?,
                PlannedEvent::MouseDown { button } => self.server.button(x_button(*button), true)?,
                PlannedEvent::MouseUp { button } => {
                    self.server.button(x_button(*button), false)?;
                    self.clicked = true;
                }
                PlannedEvent::Scroll { dx, dy } => {
                    for (button, notches) in scroll_buttons(*dx, *dy) {
                        for _ in 0..notches {
                            self.server.button(button, true)?;
                            self.server.button(button, false)?;
                        }
                    }
                }
                PlannedEvent::KeyDown { key } => self.keys.press(keysym(key)?, &mut self.server)?,
                PlannedEvent::KeyUp { key } => {
                    self.keys.let_up(keysym(key)?, &mut self.server)?;
                    self.pressed = true;
                }
                PlannedEvent::Unicode { text } => self.write(text, front, goes_on)?,
                PlannedEvent::Sleep { ms } => self.server.rest(Duration::from_millis(*ms))?,
            }
            self.held.apply(event);
        }
        self.server.rest(Duration::ZERO)
    }

    fn go_to(&mut self, there: (f64, f64), goes_on: GoesOn<'_>) -> Result<(), String> {
        if !holds_a_button(&self.held) {
            return self.server.point_at(pixel(there));
        }
        let (x, y) = self.server.pointer()?;
        for step in on_the_way((x.into(), y.into()), there) {
            self.may_go_on(None, goes_on)?;
            self.server.point_at(pixel(step))?;
            self.server.rest(STEP)?;
        }
        self.server.rest(TAKES_THE_DROP)?;
        while self.may_go_on(None, goes_on)? {
            // The user may have moved the pointer meanwhile.
            self.server.point_at(pixel(there))?;
            self.server.rest(TAKES_THE_DROP)?;
        }
        Ok(())
    }

    fn write(&mut self, text: &str, front: Option<u32>, goes_on: GoesOn<'_>) -> Result<(), String> {
        for (nth, symbol) in symbols(text)?.into_iter().enumerate() {
            if nth > 0 {
                self.server.rest(BETWEEN_CHARACTERS)?;
            }
            self.keys.find(symbol, &mut self.server)?;
            self.may_go_on(front, goes_on)?;
            self.keys.press(symbol, &mut self.server)?;
            // This reaches the server together with the key, so it tells what the letter went out with.
            let with_control = self.they_hold_control();
            self.keys.let_up(symbol, &mut self.server)?;
            if with_control? {
                // They want to talk, and take nothing over. `Interrupted` would end the task.
                return Err(NotDone::NotSeen.saying(WITH_CONTROL));
            }
        }
        Ok(())
    }

    /// In the middle of a line: neither has the user taken over, nor would the
    /// rest of a text go to another window than its beginning. `true`: it had to
    /// wait for that.
    fn may_go_on(&mut self, front: Option<u32>, goes_on: GoesOn<'_>) -> Result<bool, String> {
        goes_on()?;
        self.nobody_took_over()?;
        match front {
            Some(front) if self.server.window_in_front()? != front => {
                Err(NotDone::OffTargetWindow.saying("another window came to the front while typing"))
            }
            _ => self.waits(goes_on),
        }
    }

    fn nobody_took_over(&mut self) -> Result<(), String> {
        match self.server.user_did_something() {
            true => Err(NotDone::Interrupted.saying("the user took over")),
            false => Ok(()),
        }
    }

    fn release(&mut self, events: Vec<PlannedEvent>) -> Result<Vec<String>, String> {
        for event in &events {
            match event {
                PlannedEvent::MouseMove { x, y } => self.server.point_at(pixel((*x, *y)))?,
                PlannedEvent::MouseUp { button } => self.server.button(x_button(*button), false)?,
                // The keys know more: also of one that is halfway.
                _ => {}
            }
        }
        self.keys.let_up_all(&mut self.server)?;
        self.server.rest(Duration::ZERO)?;
        let names = self.held.names();
        self.held.clear();
        Ok(names)
    }
}

impl<S: Server + Owners> Input for Hands<S> {
    fn post(&mut self, events: &[PlannedEvent], mode: Mode, target: Option<TargetBinding>) -> Result<(), String> {
        self.post_while(events, mode, target, &mut || Ok(()))
    }

    fn post_while(
        &mut self,
        events: &[PlannedEvent],
        mode: Mode,
        target: Option<TargetBinding>,
        goes_on: GoesOn<'_>,
    ) -> Result<(), String> {
        if mode != Mode::Drive {
            return ElementsOnly.post(events, mode, target);
        }
        let done = self.line(events, target, goes_on);
        if done.is_err() {
            // The first error says more.
            let _ = self.let_go();
        }
        done
    }

    fn held(&self) -> Vec<String> {
        self.held.names()
    }

    fn release_all(&mut self) -> Result<Vec<String>, String> {
        self.release(self.held.release_events())
    }

    /// The keys that were lent go back, too, and not only at the end: Ctrl+C
    /// ends Dardo before anything is dropped.
    fn let_go(&mut self) -> Result<Vec<String>, String> {
        let names = self.release(self.held.let_go_events())?;
        self.keys.give_back(&mut self.server)?;
        Ok(names)
    }
}

impl<S: Server + Owners> Drop for Hands<S> {
    fn drop(&mut self) {
        // Nobody is left to tell.
        let _ = self.let_go();
    }
}

fn pixel((x, y): (f64, f64)) -> Place {
    (x.floor() as i16, y.floor() as i16)
}

/// A drag goes in steps: an app takes one jump for no drag at all.
fn on_the_way(from: (f64, f64), to: (f64, f64)) -> impl Iterator<Item = (f64, f64)> {
    (1..=STEPS).map(move |step| {
        let part = f64::from(step) / f64::from(STEPS);
        (from.0 + (to.0 - from.0) * part, from.1 + (to.1 - from.1) * part)
    })
}

fn holds_a_button(held: &Held) -> bool {
    let up = |event: &PlannedEvent| matches!(event, PlannedEvent::MouseUp { .. });
    held.release_events().iter().any(up)
}

/// A button goes down or up where the pointer is.
fn names_no_place(events: &[PlannedEvent]) -> bool {
    use PlannedEvent::{MouseDown, MouseUp};
    matches!(events.first(), Some(MouseDown { .. } | MouseUp { .. }))
}

fn is_a_text(event: &PlannedEvent) -> bool {
    matches!(event, PlannedEvent::Unicode { .. })
}

fn is_typed(event: &PlannedEvent) -> bool {
    is_a_text(event) || matches!(event, PlannedEvent::KeyDown { .. })
}

/// Whether the window in front gets any of it. A shortcut with Super or Alt and
/// a key such as the one for the volume are for the desktop, and the way to
/// another window; Shift alone types nothing.
fn is_for_the_window(events: &[PlannedEvent], held: &Held) -> bool {
    let mut down: Vec<u32> = held.keys().iter().flat_map(|key| keysym(key)).collect();
    events.iter().any(|event| match event {
        PlannedEvent::Unicode { .. } => true,
        PlannedEvent::KeyDown { key } => match keysym(key) {
            Ok(symbol) if MODIFIERS.contains(&symbol) => {
                down.push(symbol);
                false
            }
            Ok(symbol) => !is_media(symbol) && !down.iter().any(|held| FOR_THE_DESKTOP.contains(held)),
            Err(_) => true,
        },
        _ => false,
    })
}

/// What it types depends on the layout and on Caps Lock.
fn is_a_character(event: &PlannedEvent) -> bool {
    match event {
        PlannedEvent::KeyDown { key } => key.chars().count() == 1,
        _ => is_a_text(event),
    }
}
