//! The hands on Wayland. Nobody tells there which window is in front, nor what
//! the user does: only the shortcut stops Dardo.
//!
//! While the user holds the keys for the voice, the hands wait. Super is one
//! of them, and what is typed meanwhile would become a shortcut with it:
//! Mutter has one state of the modifiers for all keyboards, the one of
//! RemoteDesktop too (`seat_impl->xkb` in
//! src/backends/native/meta-seat-impl.c), and so has KWin (`m_xkb` in
//! src/keyboard_input.cpp). The desktop tells of these keys once both are
//! down, and of Super alone nobody tells: what goes out between the two goes
//! out with it.

use std::time::Duration;

use dardo_console::backend::{GoesOn, Input};
use dardo_console::plan::{Held, PlannedEvent};
use dardo_console::privacy::TargetBinding;
use dardo_protocol::{Mode, NotDone};

use super::{
    ANOTHER_WINDOW, BETWEEN_CHARACTERS, LOOKS, RELEASE, STEP, TAKES_THE_DROP, WAITS, holds_a_button, is_for_the_window,
    is_typed, names_no_place, on_the_way,
};
use crate::input::{ElementsOnly, Op, ops};
use crate::keysyms::{FOR_THE_DESKTOP, keysym};
use crate::monitor::Touched;

/// For the model, which can do something about it.
const NOBODY_TELLS: &str = "on Wayland nobody tells which window is in front, and it can be the terminal that Dardo \
                            runs in. Click the window you mean first";

/// What the user let Dardo use in the dialog of the desktop.
pub trait Remote {
    fn send(&mut self, op: &Op) -> Result<(), String>;
}

/// Whether the terminal that Dardo runs in has the keys, by what the apps say.
/// `None`: none does.
pub type InTheTerminal = Box<dyn FnMut() -> Option<bool>>;

pub struct BlindHands<R: Remote> {
    remote: R,
    held: Held,
    /// Where they went last.
    at: Option<(f64, f64)>,
    /// They clicked something or used a shortcut of the desktop since the user
    /// was in the terminal that Dardo runs in. Until then that is in front.
    led_out: bool,
    in_the_terminal: InTheTerminal,
    /// The user pressed the shortcut that stops, or holds the one for the
    /// voice.
    stopped: Touched,
    /// How long this line has waited for them.
    waited: Duration,
}

impl<R: Remote> BlindHands<R> {
    pub fn new(remote: R, stopped: Touched, in_the_terminal: InTheTerminal) -> BlindHands<R> {
        BlindHands {
            remote,
            held: Held::default(),
            at: None,
            led_out: false,
            in_the_terminal,
            stopped,
            waited: Duration::ZERO,
        }
    }

    fn line(&mut self, events: &[PlannedEvent], goes_on: GoesOn<'_>) -> Result<(), String> {
        // What nobody can do is refused before any of it goes out.
        ops(events)?;
        if is_for_the_window(events, &self.held) && self.may_be_in_the_terminal() {
            return Err(NotDone::OffTargetWindow.saying(NOBODY_TELLS));
        }
        self.waited = Duration::ZERO;
        if self.may_go_on(goes_on)?
            && names_no_place(events)
            && let Some((x, y)) = self.at
        {
            // Nobody tells whether the user has moved it meanwhile.
            self.remote.send(&Op::Motion { x, y })?;
        }
        for event in events {
            self.nobody_stopped_it()?;
            if is_typed(event) && !self.held.keys().is_empty() {
                self.stopped.note_own_shortcut();
            }
            match (event, self.at) {
                (PlannedEvent::MouseMove { x, y }, Some(from)) if holds_a_button(&self.held) => {
                    for (x, y) in on_the_way(from, (*x, *y)) {
                        self.may_go_on(goes_on)?;
                        self.remote.send(&Op::Motion { x, y })?;
                        self.rest(STEP)?;
                    }
                    self.rest(TAKES_THE_DROP)?;
                    while self.may_go_on(goes_on)? {
                        self.remote.send(&Op::Motion { x: *x, y: *y })?;
                        self.rest(TAKES_THE_DROP)?;
                    }
                }
                (PlannedEvent::Unicode { .. }, _) => {
                    for stroke in ops(std::slice::from_ref(event))?.chunks(2) {
                        self.may_go_on(goes_on)?;
                        stroke.iter().try_for_each(|op| self.remote.send(op))?;
                        self.rest(BETWEEN_CHARACTERS)?;
                    }
                }
                _ => {
                    let ops = ops(std::slice::from_ref(event))?;
                    ops.iter().try_for_each(|op| self.remote.send(op))?;
                }
            }
            self.held.apply(event);
            match event {
                PlannedEvent::MouseMove { x, y } => self.at = Some((*x, *y)),
                PlannedEvent::MouseDown { .. } => self.led_out = true,
                PlannedEvent::KeyDown { .. } => self.led_out |= self.holds_one_for_the_desktop(),
                _ => {}
            }
        }
        Ok(())
    }

    /// Asked before a line, every letter and every step of a drag. `true`: it
    /// had to wait for the user.
    fn may_go_on(&mut self, goes_on: GoesOn<'_>) -> Result<bool, String> {
        goes_on()?;
        self.nobody_stopped_it()?;
        if !self.stopped.talks() {
            return Ok(false);
        }
        let before = self.may_be_in_the_terminal();
        while self.stopped.talks() {
            if self.waited >= WAITS {
                return Err(NotDone::BadCommand.saying(RELEASE));
            }
            self.rest(LOOKS)?;
            self.waited += LOOKS;
            goes_on()?;
            self.nobody_stopped_it()?;
        }
        // Of all other windows nobody tells anything.
        match self.may_be_in_the_terminal() == before {
            true => Ok(true),
            false => Err(NotDone::OffTargetWindow.saying(ANOTHER_WINDOW)),
        }
    }

    /// Where no app says it, it is so until the agent has left.
    fn may_be_in_the_terminal(&mut self) -> bool {
        (self.in_the_terminal)().unwrap_or(!self.led_out)
    }

    fn nobody_stopped_it(&self) -> Result<(), String> {
        match self.stopped.take() {
            true => Err(NotDone::Interrupted.saying("the user took over")),
            false => Ok(()),
        }
    }

    fn holds_one_for_the_desktop(&self) -> bool {
        let mut held = self.held.keys().iter().flat_map(|key| keysym(key));
        held.any(|symbol| FOR_THE_DESKTOP.contains(&symbol))
    }

    fn rest(&mut self, time: Duration) -> Result<(), String> {
        self.remote.send(&Op::Sleep {
            ms: time.as_millis() as u64,
        })
    }

    fn release(&mut self, events: Vec<PlannedEvent>) -> Result<Vec<String>, String> {
        for op in ops(&events)? {
            self.remote.send(&op)?;
        }
        let names = self.held.names();
        self.held.clear();
        Ok(names)
    }
}

impl<R: Remote> Input for BlindHands<R> {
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
        let done = self.line(events, goes_on);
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

    fn let_go(&mut self) -> Result<Vec<String>, String> {
        // The session has heard of it.
        self.stopped.take();
        self.release(self.held.let_go_events())
    }

    fn terminal_is_in_front(&mut self) {
        self.led_out = false;
        // One of before is not for what they want now.
        self.stopped.take();
    }
}

#[cfg(test)]
mod tests {
    use std::ops::Range;

    use dardo_console::plan::{Mapping, plan};
    use dardo_lines::testing::line;

    use super::*;
    use crate::monitor::{STOP_SHORTCUT_ID, shortcut_activated};

    /// What went out, and after how many of them the desktop is gone or the user
    /// presses the shortcut.
    struct Portal {
        sent: Vec<Op>,
        lasts: usize,
        stops: Option<(usize, Touched)>,
        /// When they hold the keys for the voice, and what went out meanwhile.
        /// Time passes only while the hands rest.
        talks: Option<(Range<Duration>, Touched)>,
        meanwhile: Vec<Op>,
        clock: Duration,
    }

    impl Remote for &mut Portal {
        fn send(&mut self, op: &Op) -> Result<(), String> {
            if self.sent.len() == self.lasts {
                self.lasts = usize::MAX;
                return Err("portal: gone".into());
            }
            self.sent.push(op.clone());
            match op {
                Op::Sleep { ms } => self.clock += Duration::from_millis(*ms),
                op if self.holds_the_keys() => self.meanwhile.push(op.clone()),
                _ => {}
            }
            if let Some((_, hands)) = &self.talks {
                hands.note_talk_keys(self.holds_the_keys());
            }
            if let Some((_, stopped)) = self.stops.take_if(|(after, _)| self.sent.len() == *after) {
                shortcut_activated(STOP_SHORTCUT_ID, &stopped);
            }
            Ok(())
        }
    }

    impl Portal {
        fn holds_the_keys(&self) -> bool {
            let when = self.talks.as_ref().map(|(when, _)| when);
            when.is_some_and(|when| when.contains(&self.clock))
        }

        /// Without the time that passed between them.
        fn done(&self) -> Vec<&Op> {
            let sent = self.sent.iter();
            sent.filter(|op| !matches!(op, Op::Sleep { .. })).collect()
        }
    }

    fn portal() -> Portal {
        Portal {
            sent: vec![],
            lasts: usize::MAX,
            stops: None,
            talks: None,
            meanwhile: vec![],
            clock: Duration::ZERO,
        }
    }

    /// The user holds the keys for the voice then.
    fn talks(portal: &mut Portal, when: Range<Duration>) -> Touched {
        let hands = Touched::default();
        hands.note_talk_keys(when.contains(&portal.clock));
        portal.talks = Some((when, hands.clone()));
        hands
    }

    /// No app says who has the keys.
    fn blind(portal: &mut Portal) -> BlindHands<&mut Portal> {
        BlindHands::new(portal, Touched::default(), Box::new(|| None))
    }

    fn post(hands: &mut BlindHands<&mut Portal>, text: &str) -> Result<(), String> {
        let picture = Mapping {
            region: [0.0, 0.0, 100.0, 100.0],
            frame: [100, 100],
        };
        let events = plan(&line(text), Some(&picture), &hands.held()).unwrap();
        hands.post(&events, Mode::Drive, None)
    }

    fn keys(portal: &Portal) -> Vec<(u32, bool)> {
        let key = |op: &Op| match op {
            Op::Key { keysym, press } => Some((*keysym, *press)),
            _ => None,
        };
        portal.sent.iter().filter_map(key).collect()
    }

    #[test]
    fn no_key_goes_out_before_the_agent_has_left_the_terminal() {
        for (leaves, line) in [
            (true, "click 10 10"),
            (true, "press cmd"),
            (true, "press option+tab"),
            (false, "press shift"),
            (false, "press volumeup"),
            (false, "move 10 10"),
            (false, "scroll 10 10 down"),
        ] {
            let mut portal = portal();
            let mut hands = blind(&mut portal);
            // And so again whenever the user was there.
            for _ in 0..2 {
                for text in ["type \"yes\"", "press return"] {
                    let refused = NotDone::OffTargetWindow.saying(NOBODY_TELLS);
                    assert_eq!(post(&mut hands, text), Err(refused));
                }
                assert_eq!(post(&mut hands, line), Ok(()), "{line}");
                assert_eq!(post(&mut hands, "press return").is_ok(), leaves, "{line}");
                hands.terminal_is_in_front();
            }
        }
    }

    #[test]
    fn what_the_apps_say_of_the_keys_counts_for_more() {
        for in_the_terminal in [true, false] {
            let mut portal = portal();
            let mut hands = BlindHands::new(&mut portal, Touched::default(), Box::new(move || Some(in_the_terminal)));
            for before in ["move 10 10", "click 10 10"] {
                assert_eq!(post(&mut hands, before), Ok(()));
                assert_eq!(post(&mut hands, "type \"yes\"").is_err(), in_the_terminal, "{before}");
            }
        }
    }

    #[test]
    fn the_shortcut_ends_a_text_and_a_drag_where_they_are() {
        let took_over = Err(NotDone::Interrupted.saying("the user took over"));
        // In the second letter, and in the second step. The button goes up again
        // where it went down.
        for (line, after, sent) in [("type \"train\"", 5, 6), ("drag 10 10 90 10", 6, 8)] {
            let mut portal = portal();
            let stopped = Touched::default();
            portal.stops = Some((after, stopped.clone()));
            let mut hands = BlindHands::new(&mut portal, stopped, Box::new(|| Some(false)));
            assert_eq!(post(&mut hands, line), took_over, "{line}");
            assert_eq!((hands.held(), hands.remote.sent.len()), (vec![], sent), "{line}");
            assert_eq!(post(&mut hands, line), Ok(()), "it is over: {line}");
        }
    }

    /// They say stop, and somebody has to hear that before the text is over.
    #[test]
    fn a_text_ends_between_two_letters_or_while_it_waits_once_nobody_wants_it() {
        for (is_held, letters) in [(false, 3), (true, 0)] {
            let mut portal = portal();
            let held = match is_held {
                true => talks(&mut portal, Duration::ZERO..SECOND * 5),
                false => Touched::default(),
            };
            let mut hands = BlindHands::new(&mut portal, held, Box::new(|| Some(false)));
            let (mut asked, text) = (0, PlannedEvent::Unicode { text: "train".into() });
            let end = hands.post_while(&[text], Mode::Drive, None, &mut || {
                asked += 1;
                (asked < 5).then_some(()).ok_or("nobody wants it".into())
            });
            assert_eq!(end, Err("nobody wants it".into()));
            // Each goes down and up.
            assert_eq!(keys(&portal).len(), 2 * letters);
            assert!(portal.clock < SECOND);
        }
    }

    const SECOND: Duration = Duration::from_secs(1);
    const TEXT: &str = "type \"train\"";
    const DRAG: &str = "drag 10 10 90 10";

    #[test]
    fn a_line_waits_while_the_user_holds_the_keys_for_the_voice() {
        // Before it begins, in the middle, and when all that is left is to let
        // go.
        for (line, from) in [
            (TEXT, Duration::ZERO),
            (TEXT, BETWEEN_CHARACTERS * 2),
            (DRAG, STEP * 2),
            (DRAG, STEP * 8 + TAKES_THE_DROP / 2),
        ] {
            let mut usual = portal();
            let mut hands = BlindHands::new(&mut usual, Touched::default(), Box::new(|| Some(false)));
            assert_eq!(post(&mut hands, line), Ok(()));
            let mut portal = portal();
            let held = talks(&mut portal, from..SECOND * 5);
            let mut hands = BlindHands::new(&mut portal, held, Box::new(|| Some(false)));
            assert_eq!(post(&mut hands, line), Ok(()));
            assert_eq!(portal.meanwhile, [], "{line} {from:?}");
            assert!((SECOND * 5..SECOND * 6).contains(&portal.clock), "{:?}", portal.clock);
            let mut done = portal.done();
            // Where it was to go, as nobody tells whether the pointer is still
            // there.
            done.dedup();
            assert_eq!(done, usual.done(), "{line} {from:?}");
        }
    }

    #[test]
    fn a_wait_has_an_end_and_so_has_the_line_that_was_for_another_window() {
        let mut long = portal();
        let held = talks(&mut long, BETWEEN_CHARACTERS * 2..SECOND * 60);
        let mut hands = BlindHands::new(&mut long, held.clone(), Box::new(|| Some(false)));
        assert_eq!(post(&mut hands, TEXT), Err(NotDone::BadCommand.saying(RELEASE)));
        assert!(hands.remote.clock < WAITS + SECOND);
        // The shortcut that stops ends it at once.
        hands.remote.stops = Some((hands.remote.sent.len() + 3, held));
        let before = hands.remote.clock;
        assert_eq!(
            post(&mut hands, TEXT),
            Err(NotDone::Interrupted.saying("the user took over"))
        );
        assert_eq!(hands.remote.clock, before + LOOKS * 3);

        // The terminal that Dardo runs in came to the front, and its app tells
        // that. The one before it may have told nothing.
        for before in [Some(false), None] {
            let mut portal = portal();
            let held = talks(&mut portal, BETWEEN_CHARACTERS * 2..SECOND);
            let mut asked = 0;
            let in_the_terminal = move || {
                asked += 1;
                if asked > 2 { Some(true) } else { before }
            };
            let mut hands = BlindHands::new(&mut portal, held, Box::new(in_the_terminal));
            hands.led_out = true;
            assert_eq!(
                post(&mut hands, TEXT),
                Err(NotDone::OffTargetWindow.saying(ANOTHER_WINDOW)),
                "{before:?}"
            );
            assert_eq!(keys(&portal).len(), 4, "two letters, down and up");
        }
    }

    #[test]
    fn a_button_goes_down_where_the_agent_had_put_the_pointer() {
        let mut portal = portal();
        let held = talks(&mut portal, Duration::ZERO..SECOND);
        let mut hands = blind(&mut portal);
        assert_eq!(post(&mut hands, "move 10 10"), Ok(()));
        hands.stopped = held;
        assert_eq!(post(&mut hands, "hold mouse"), Ok(()));
        let down = Op::Button {
            button: dardo_console::plan::Button::Left,
            press: true,
        };
        let there = Op::Motion { x: 10.5, y: 10.5 };
        assert_eq!(portal.done(), [&there, &there, &down]);
    }

    /// Else the agent could switch on a microphone that the user has muted.
    #[test]
    fn a_shortcut_that_the_agent_presses_is_noted_as_its_own() {
        for (lines, is_one) in [
            (&["press cmd+return"][..], true),
            (&["hold cmd", "press return"], true),
            (&["press return", TEXT, "click 10 10"], false),
        ] {
            let mut portal = portal();
            let touched = Touched::default();
            let mut hands = BlindHands::new(&mut portal, touched.clone(), Box::new(|| Some(false)));
            for line in lines {
                assert_eq!(post(&mut hands, line), Ok(()));
            }
            assert_eq!(touched.may_be_own(), is_one, "{lines:?}");
        }
    }

    #[test]
    fn a_stop_between_two_lines_counts_until_somebody_has_heard_of_it() {
        let mut portal = portal();
        let stopped = Touched::default();
        let mut hands = BlindHands::new(&mut portal, stopped.clone(), Box::new(|| Some(false)));
        let press = || shortcut_activated(STOP_SHORTCUT_ID, &stopped);
        press();
        assert!(post(&mut hands, "press return").is_err());
        press();
        assert_eq!(hands.let_go(), Ok(vec![]));
        assert_eq!(post(&mut hands, "press return"), Ok(()));
        press();
        hands.terminal_is_in_front();
        assert_eq!(post(&mut hands, "press return"), Ok(()));
    }

    #[test]
    fn a_text_goes_out_one_character_after_another() {
        let mut portal = portal();
        let mut hands = blind(&mut portal);
        assert_eq!(post(&mut hands, "click 10 10"), Ok(()));
        assert_eq!(post(&mut hands, "type \"a€\""), Ok(()));
        let euro = 0x0100_20ac;
        assert_eq!(
            keys(&portal),
            [(0x61, true), (0x61, false), (euro, true), (euro, false)]
        );
        let rests = portal.sent.iter().filter(|op| matches!(op, Op::Sleep { ms: 8 }));
        assert_eq!(rests.count(), 2);
    }

    #[test]
    fn what_is_held_goes_up_when_the_line_fails() {
        let mut portal = portal();
        let mut hands = blind(&mut portal);
        assert_eq!(post(&mut hands, "hold cmd"), Ok(()));
        assert_eq!(hands.held(), ["cmd"]);
        // The desktop answers no more after the button went down.
        hands.remote.lasts = 4;
        assert_eq!(post(&mut hands, "drag 10 10 90 10"), Err("portal: gone".into()));
        assert!(hands.held().is_empty());
        let left = Op::Button {
            button: dardo_console::plan::Button::Left,
            press: false,
        };
        let back = Op::Motion { x: 10.5, y: 10.5 };
        let cmd = Op::Key {
            keysym: 0xffeb,
            press: false,
        };
        assert_eq!(portal.sent[portal.sent.len() - 3..], [back, left, cmd]);
    }

    #[test]
    fn a_drag_goes_in_steps() {
        let mut portal = portal();
        assert_eq!(post(&mut blind(&mut portal), "drag 10 10 90 10"), Ok(()));
        let moves = portal.sent.iter().filter(|op| matches!(op, Op::Motion { .. }));
        assert_eq!(moves.count(), 9);
        assert!(portal.sent.contains(&Op::Motion { x: 90.5, y: 10.5 }));
    }
}
