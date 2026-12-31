//! The hands of Drive mode: what they look at before and while they post
//! something, and what they hold. What only Windows can say or do is a
//! [`Desktop`], so a test can be one.

use std::cell::{Cell, RefCell};

use dardo_console::backend::{GoesOn, Input};
use dardo_console::plan::{Held, PlannedEvent};
use dardo_console::privacy::TargetBinding;
use dardo_protocol::Mode;

use super::drive::{HeldLayout, drive};
use super::guard::{
    has_moved, held_vks, keep_out_of_our_terminal, keep_within_reach, modifier_guard, require_as_before,
    require_on_target,
};
use super::records::{Record, VirtualScreen, let_go_records, release_records};
use super::typing::{TYPE_GAP_MS, TypingWatch, WAITS_MS, no_input_since};

/// The mouse, the keyboard and the windows of a computer, one call each. A window
/// and a keyboard layout are known by their numbers.
pub trait Desktop {
    /// Whoever holds that key.
    fn is_down(&self, vk: u16) -> bool;
    /// The window in front.
    fn front(&self) -> isize;
    /// The window, or a part of it, is that of the terminal that this program runs in.
    fn is_our_terminal(&self, window: isize) -> bool;
    fn pointer(&self) -> (f64, f64);
    fn window_at(&self, x: f64, y: f64) -> isize;
    fn is_of(&self, window: isize, target: TargetBinding) -> bool;
    /// The program of the window, when it runs as administrator and this one does
    /// not.
    fn above_us(&self, window: isize) -> Option<String>;
    fn screen(&self) -> VirtualScreen;
    /// The keyboard layout of a window.
    fn layout(&self, window: isize) -> isize;
    /// The key for a character on a layout, as `VkKeyScanExW` says it.
    fn key_for(&self, c: char, layout: isize) -> Option<i16>;
    /// How often the user pressed or scrolled something so far. `u64::MAX`:
    /// nobody sees that any more.
    fn user_input(&self) -> u64;
    /// Returns how many of them Windows took.
    fn send(&self, records: &[Record]) -> usize;
    /// The field that has the keys, if it mixes up letters that wait there together, and loses some.
    fn field(&self) -> Option<Field> {
        None
    }
    /// Puts a letter there without a key.
    fn hands_over(&self, _letter: u16) {}
    /// In milliseconds, from any moment on.
    fn now(&self) -> u64;
    fn sleep(&self, ms: u64);
}

#[derive(Default)]
pub struct Hands<D> {
    desktop: D,
    /// What the agent holds down: no modifier of the user, and let go of at the
    /// end.
    held: Held,
    /// The layout that these keys went down with.
    layout: HeldLayout<isize>,
}

impl<D: Desktop> Hands<D> {
    pub fn new(desktop: D) -> Hands<D> {
        Hands {
            desktop,
            held: Held::default(),
            layout: HeldLayout::default(),
        }
    }

    /// `target`: Private mode, and the pointer and the keys stay on that app.
    fn drive(
        &mut self,
        events: &[PlannedEvent],
        target: Option<TargetBinding>,
        goes_on: GoesOn<'_>,
    ) -> Result<(), String> {
        let desktop = &self.desktop;
        let goes_on = RefCell::new(goes_on);
        let user_input = || desktop.user_input();
        // All that it waits is of this one line.
        let (at_start, left) = (user_input(), Cell::new(WAITS_MS));
        let wait = || {
            let Some(rest) = left.get().checked_sub(TYPE_GAP_MS) else {
                return Ok(false);
            };
            left.set(rest);
            desktop.sleep(TYPE_GAP_MS);
            (goes_on.borrow_mut())()?;
            no_input_since(at_start, user_input()).map(|()| true)
        };
        let modifiers = |held: &Held| modifier_guard(&|vk| desktop.is_down(vk), &held_vks(held), &wait);
        let place = || (desktop.front(), desktop.pointer());
        let before = place();
        modifiers(&self.held)?;
        let (in_front, pointer) = place();
        if left.get() < WAITS_MS {
            require_as_before(events, before, (in_front, pointer))?;
        }
        let is_ours = |x, y| desktop.is_our_terminal(desktop.window_at(x, y));
        keep_out_of_our_terminal(events, &self.held, desktop.is_our_terminal(in_front), pointer, &is_ours)?;
        let above = |x, y| desktop.above_us(desktop.window_at(x, y));
        keep_within_reach(events, pointer, &|| desktop.above_us(in_front), &above)?;
        if let Some(target) = target {
            let is_there = |x, y| desktop.is_of(desktop.window_at(x, y), target);
            let has_the_keys = desktop.is_of(in_front, target);
            require_on_target(events, pointer, &is_there, has_the_keys)?;
        }
        let layout = self.layout.for_batch(desktop.layout(in_front));
        // Looked at again before each character after the first: Esc, somebody who
        // takes over, a modifier that is held or another window in front end the
        // line within one pause. Ctrl alone holds it up.
        let front = || desktop.front();
        let takes_keys =
            |window| !desktop.is_our_terminal(window) && target.is_none_or(|target| desktop.is_of(window, target));
        let mut watch = TypingWatch::new(&user_input, &modifiers, &front, &takes_keys);
        let driven = drive(
            events,
            desktop.screen(),
            &|c| desktop.key_for(c, layout),
            &mut self.held,
            &mut |records| one_by_one(desktop, records, &left),
            &mut |ms| desktop.sleep(ms),
            &mut |ms, held| {
                desktop.sleep(ms);
                (goes_on.borrow_mut())()?;
                watch.check(held)
            },
        );
        self.layout.after_batch(&self.held, layout);
        driven?;
        has_moved(events, desktop.pointer(), &above)
    }

    fn release_with(&mut self, records_for: Records) -> Result<Vec<String>, String> {
        if self.held.is_empty() {
            return Ok(vec![]);
        }
        let (desktop, names) = (&self.desktop, self.held.names());
        let layout = self.layout.for_release(desktop.layout(desktop.front()));
        let records = records_for(&self.held, desktop.screen(), &|c| desktop.key_for(c, layout));
        // Forgotten either way: to try a blocked release again would only repeat it.
        self.held.clear();
        if desktop.send(&records) < records.len() {
            return Err(format!("input: Windows blocked releasing {}", names.join(", ")));
        }
        Ok(names)
    }
}

type Records = fn(&Held, VirtualScreen, &dyn Fn(char) -> Option<i16>) -> Vec<Record>;

impl<D: Desktop> Input for Hands<D> {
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
        match mode {
            Mode::Drive => self.drive(events, target, goes_on),
            _ => Err("bad_command: these are the hands of Drive mode".into()),
        }
    }

    fn held(&self) -> Vec<String> {
        self.held.names()
    }

    fn release_all(&mut self) -> Result<Vec<String>, String> {
        self.release_with(release_records)
    }

    fn let_go(&mut self) -> Result<Vec<String>, String> {
        self.release_with(let_go_records)
    }
}

/// What stands in a field, as far as a letter changes it.
#[derive(Debug, Clone, Copy)]
pub struct Field {
    pub window: isize,
    pub length: usize,
    /// Where what is selected begins and ends. Nothing is: twice where the caret is.
    pub selected: [usize; 2],
}

impl Field {
    /// A letter makes the text longer, or it takes the place of what was selected or of the next one. A shortcut that is
    /// late, as Home or Control+A, does nothing of that.
    fn has_more_than(self, before: Field) -> bool {
        let is_other = (self.window, self.length) != (before.window, before.length);
        let ([begins, ends], [caret, end]) = (before.selected, self.selected);
        is_other || caret == end && (begins < ends || caret == ends + 1)
    }
}

/// A letter that does not show by then was lost. The slowest one took 0.45 s, in a Notepad that had just been opened.
const SHOWS_WITHIN_MS: u64 = 2_000;

/// Sends the next letter once the last one shows, and hands over what was lost. `left`: so long the line may still wait,
/// and no more at all where nothing shows, for nothing can be typed there. Returns how many records Windows took.
fn one_by_one(desktop: &impl Desktop, records: &[Record], left: &Cell<u64>) -> usize {
    let shows = |before| desktop.field().is_none_or(|now| now.has_more_than(before));
    let mut sent = 0;
    for some in records.chunk_by(|_, next| !next.begins_a_letter()) {
        let waits = some[0].begins_a_letter() && left.get() >= SHOWS_WITHIN_MS;
        let before = if waits { desktop.field() } else { None };
        let took = desktop.send(some);
        sent += took;
        if took < some.len() {
            break;
        }
        let Some(before) = before else {
            continue;
        };
        let since = desktop.now();
        let waited = || desktop.now() - since;
        while !shows(before) && waited() < SHOWS_WITHIN_MS {
            desktop.sleep(1);
        }
        left.set(left.get().saturating_sub(waited()));
        if waited() < SHOWS_WITHIN_MS || shows(before) {
            continue;
        }
        if let Record::Key { vk, scan, .. } = some[0] {
            // A line break and a tab have the numbers of their keys.
            desktop.hands_over(if vk == 0 { scan } else { vk });
        }
        if !shows(before) {
            left.set(0);
        }
    }
    sent
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::ops::Range;
    use std::slice;

    use dardo_console::plan::Button;

    use super::*;
    use crate::keys::{KEYEVENTF_KEYUP, VK_RETURN};

    const LEFT_CTRL: u16 = 0xA2;
    const RIGHT_CTRL: u16 = 0xA3;
    const SHIFT: u16 = 0xA0;
    const ALT: u16 = 0xA4;
    const ALTGR: u16 = 0xA5;
    const WIN: u16 = 0x5B;

    const LINE: &str = "abcdefghijklmnopqrst";
    /// Three characters are out, and the fourth is not.
    const AFTER_THREE: u64 = 2 * TYPE_GAP_MS + 1;
    const RELEASE: &str = "bad_command: release Shift, Ctrl, Alt and Win before Dardo types";

    /// A computer where time passes only while the hands sleep.
    #[derive(Default)]
    struct Pc {
        now: Cell<u64>,
        /// Which modifiers the user holds, from when until when.
        holds: Vec<(u16, Range<u64>)>,
        /// From when on the hooks have counted something else, and how much.
        counts: Option<(u64, u64)>,
        /// When another window comes to the front by itself.
        comes: Option<u64>,
        /// When the user moves the pointer.
        moves: Option<u64>,
        typed: RefCell<Vec<(u64, u16)>>,
        /// What has the keys is as the Notepad of Windows 11.
        late: Option<Late>,
        /// How much was done with the mouse.
        clicked: Cell<usize>,
    }

    /// A field that looks at its keys only every so many milliseconds, up to the first one that is no letter. The letters
    /// that it takes together are all the last one.
    #[derive(Default)]
    struct Late {
        every: u64,
        /// The numbers of the key and of the letter.
        waits: RefCell<Vec<(u16, u16)>>,
        /// These never come to it from the keyboard.
        loses: &'static str,
    }

    impl Late {
        fn takes(&self) -> Vec<u16> {
            let mut waits = self.waits.borrow_mut();
            let until = waits
                .iter()
                .position(|(key, _)| *key != 0)
                .map_or(waits.len(), |at| at + 1);
            let taken: Vec<(u16, u16)> = waits.drain(..until).collect();
            let last = taken.iter().rfind(|(key, _)| *key == 0).map(|(_, letter)| *letter);
            let types = |key| match key {
                0 => last,
                VK_RETURN => Some(key),
                _ => None,
            };
            let letters = taken.iter().filter_map(|(key, _)| types(*key));
            letters
                .filter(|letter| self.loses.encode_utf16().all(|lost| lost != *letter))
                .collect()
        }
    }

    impl Desktop for Pc {
        fn is_down(&self, vk: u16) -> bool {
            let is_held = |(key, when): &(u16, Range<u64>)| *key == vk && when.contains(&self.now.get());
            self.holds.iter().any(is_held)
        }
        fn front(&self) -> isize {
            1 + isize::from(self.is_past(self.comes))
        }
        fn is_our_terminal(&self, _: isize) -> bool {
            false
        }
        fn pointer(&self) -> (f64, f64) {
            (f64::from(u8::from(self.is_past(self.moves))), 0.0)
        }
        fn window_at(&self, _: f64, _: f64) -> isize {
            1
        }
        fn is_of(&self, _: isize, _: TargetBinding) -> bool {
            true
        }
        fn above_us(&self, _: isize) -> Option<String> {
            None
        }
        fn screen(&self) -> VirtualScreen {
            [0, 0, 1280, 800]
        }
        fn layout(&self, _: isize) -> isize {
            0
        }
        fn key_for(&self, _: char, _: isize) -> Option<i16> {
            None
        }
        fn now(&self) -> u64 {
            self.now.get()
        }
        fn user_input(&self) -> u64 {
            let counted = self.counts.filter(|(from, _)| self.is_past(Some(*from)));
            counted.map_or(0, |(_, count)| count)
        }
        fn send(&self, records: &[Record]) -> usize {
            for record in records {
                match *record {
                    Record::Key { vk, scan, flags } if flags & KEYEVENTF_KEYUP == 0 => match &self.late {
                        Some(late) => late.waits.borrow_mut().push((vk, scan)),
                        None => self.typed.borrow_mut().push((self.now.get(), scan)),
                    },
                    Record::Mouse { .. } => self.clicked.set(self.clicked.get() + 1),
                    _ => {}
                }
            }
            records.len()
        }
        fn field(&self) -> Option<Field> {
            let length = self.typed.borrow().len();
            self.late.as_ref().map(|_| Field {
                window: 1,
                length,
                selected: [length; 2],
            })
        }
        fn hands_over(&self, letter: u16) {
            if self.late.as_ref().is_some_and(|late| late.every < u64::MAX) {
                self.typed.borrow_mut().push((self.now.get(), letter));
            }
        }
        fn sleep(&self, ms: u64) {
            let now = self.now.get() + ms;
            if let Some(late) = &self.late
                && now / late.every > self.now.get() / late.every
            {
                self.typed
                    .borrow_mut()
                    .extend(late.takes().iter().map(|letter| (now, *letter)));
            }
            self.now.set(now);
        }
    }

    impl Pc {
        fn is_past(&self, when: Option<u64>) -> bool {
            when.is_some_and(|when| when <= self.now.get())
        }

        fn text(&self) -> String {
            let units: Vec<u16> = self.typed.borrow().iter().map(|(_, unit)| *unit).collect();
            String::from_utf16(&units).unwrap()
        }
    }

    fn does(events: &[PlannedEvent], pc: Pc) -> (Pc, Result<(), String>) {
        let mut hands = Hands::new(pc);
        let end = hands.post(events, Mode::Drive, None);
        (hands.desktop, end)
    }

    /// The agent types [`LINE`] there.
    fn types(pc: Pc) -> (Pc, Result<(), String>) {
        does(&[PlannedEvent::Unicode { text: LINE.into() }], pc)
    }

    /// As the Notepad of Windows 11 where that is slow.
    #[test]
    fn a_text_comes_whole_into_a_field_that_looks_at_its_keys_now_and_then() {
        const TEXT: &str = "Sí\rno 🙂";
        let types = |every, loses| {
            let events = [
                PlannedEvent::KeyDown { key: "home" },
                PlannedEvent::KeyUp { key: "home" },
                PlannedEvent::Unicode { text: TEXT.into() },
            ];
            let late = Late {
                every,
                loses,
                ..Late::default()
            };
            let pc = Pc {
                late: Some(late),
                ..Pc::default()
            };
            let (pc, end) = does(&events, pc);
            assert_eq!(end, Ok(()));
            pc
        };
        assert_eq!(types(60, "").text(), TEXT);
        assert_eq!(types(60, "\rn").text(), TEXT, "what was lost is handed over");
        let pc = types(u64::MAX, "");
        assert_eq!(pc.text(), "", "nothing can be typed there");
        assert!(
            pc.now.get() < SHOWS_WITHIN_MS + 200,
            "it waits once, and not for each letter"
        );
        let pc = types(SHOWS_WITHIN_MS - 100, "");
        assert!(pc.now.get() < WAITS_MS + 200, "the brain does not wait for ever");
    }

    #[test]
    fn a_letter_is_told_from_a_shortcut_that_is_late() {
        let field = |length, selected| Field {
            window: 1,
            length,
            selected,
        };
        for (before, letter) in [
            (field(5, [5, 5]), field(6, [6, 6])),
            (field(5, [0, 5]), field(1, [1, 1])),
            (field(1, [0, 1]), field(1, [1, 1])),
            // They pressed Insert, and it takes the place of the next one.
            (field(5, [2, 2]), field(5, [3, 3])),
        ] {
            assert!(letter.has_more_than(before), "{before:?}, {letter:?}");
            assert!(!before.has_more_than(before), "{before:?}");
        }
        for shortcut in [field(5, [0, 0]), field(5, [0, 5]), field(5, [0, 3])] {
            assert!(!shortcut.has_more_than(field(5, [3, 3])), "{shortcut:?}");
        }
    }

    /// They say stop, and somebody has to hear that before the text is over.
    #[test]
    fn a_line_ends_between_two_letters_or_while_it_waits_once_nobody_wants_it() {
        for (holds, typed, ends) in [
            (vec![], "abcd", 4 * TYPE_GAP_MS),
            (vec![(LEFT_CTRL, 0..5_000)], "", 4 * TYPE_GAP_MS),
        ] {
            let mut hands = Hands::new(Pc { holds, ..Pc::default() });
            let (mut asked, line) = (0, PlannedEvent::Unicode { text: LINE.into() });
            let end = hands.post_while(&[line], Mode::Drive, None, &mut || {
                asked += 1;
                (asked < 4).then_some(()).ok_or("nobody wants it".into())
            });
            assert_eq!(
                (end, hands.desktop.text(), hands.desktop.now.get()),
                (Err("nobody wants it".into()), typed.into(), ends)
            );
        }
    }

    #[test]
    fn a_line_waits_while_the_user_holds_control() {
        for ctrl in [&[LEFT_CTRL][..], &[RIGHT_CTRL], &[LEFT_CTRL, RIGHT_CTRL]] {
            // Before it begins, and in the middle.
            for (down, before) in [(0..5_000, 0), (AFTER_THREE..5_000, 3)] {
                let holds = ctrl.iter().map(|key| (*key, down.clone())).collect();
                let (pc, end) = types(Pc { holds, ..Pc::default() });
                assert_eq!((end, pc.text()), (Ok(()), LINE.into()), "{ctrl:x?} {down:?}");
                let typed = pc.typed.borrow();
                assert!(typed.iter().all(|(at, _)| !down.contains(at)), "{typed:?}");
                assert_eq!(typed.iter().filter(|(at, _)| *at < down.start).count(), before);
                assert!(
                    typed[before].0 < down.end + TYPE_GAP_MS,
                    "it goes on at once: {typed:?}"
                );
            }
        }
    }

    #[test]
    fn a_line_waits_ten_seconds_in_all() {
        // It may be all at once.
        let (pc, end) = types(Pc {
            holds: vec![(LEFT_CTRL, 0..9_900)],
            ..Pc::default()
        });
        assert_eq!((end, pc.text()), (Ok(()), LINE.into()));
        // The third time is one too many, long before the line is over.
        let times = [AFTER_THREE..4_000, 4_100..8_000, 8_100..12_000];
        let (pc, end) = types(Pc {
            holds: times.map(|when| (LEFT_CTRL, when)).into(),
            ..Pc::default()
        });
        assert_eq!(end, Err(RELEASE.into()));
        assert!(LINE.starts_with(&pc.text()) && pc.text() != LINE, "{}", pc.text());
        let typing = LINE.len() as u64 * TYPE_GAP_MS;
        assert!((WAITS_MS - TYPE_GAP_MS..=WAITS_MS + typing).contains(&pc.now.get()));
    }

    #[test]
    fn whatever_else_the_user_does_ends_it_while_it_waits() {
        for (down, typed) in [(0..5_000, ""), (AFTER_THREE..5_000, "abc")] {
            // Another key or a click, and hooks that are lost.
            for (count, why) in [(1, "user input"), (u64::MAX, "hooks are lost")] {
                let (pc, end) = types(Pc {
                    holds: vec![(LEFT_CTRL, down.clone())],
                    counts: Some((1_000, count)),
                    ..Pc::default()
                });
                let told = end.unwrap_err();
                assert!(told.starts_with("interrupted") && told.contains(why), "{told}");
                assert_eq!(pc.text(), typed);
                assert!(pc.now.get() < 1_000 + TYPE_GAP_MS, "at once");
            }
        }
    }

    #[test]
    fn with_another_modifier_it_does_not_wait() {
        for other in [SHIFT, ALT, ALTGR, WIN] {
            // From the beginning, in the middle, and while it waits already.
            for (with, ends, typed) in [(0, 0, ""), (AFTER_THREE, 3 * TYPE_GAP_MS, "abc"), (1_000, 1_005, "abc")] {
                let ctrl = with.min(AFTER_THREE);
                let (pc, end) = types(Pc {
                    holds: vec![(LEFT_CTRL, ctrl..5_000), (other, with..5_000)],
                    ..Pc::default()
                });
                assert_eq!((end, pc.text()), (Err(RELEASE.into()), typed.into()), "{other:x}");
                assert_eq!(pc.now.get(), ends, "{other:x}");
            }
        }
    }

    #[test]
    fn what_was_written_for_one_window_goes_to_no_other() {
        // Before it begins, after the first character, and in the middle.
        for (down, typed) in [(0..5_000, ""), (1..5_000, "a"), (AFTER_THREE..5_000, "abc")] {
            let (pc, end) = types(Pc {
                holds: vec![(LEFT_CTRL, down)],
                comes: Some(1_000),
                ..Pc::default()
            });
            let told = end.unwrap_err();
            assert!(told.starts_with("off_target_window: another window"), "{told}");
            assert_eq!(pc.text(), typed);
        }
    }

    #[test]
    fn a_button_is_not_pressed_where_the_user_has_moved_the_pointer() {
        let button = Button::Left;
        let (down, up) = (PlannedEvent::MouseDown { button }, PlannedEvent::MouseUp { button });
        let meanwhile = |moves| Pc {
            holds: vec![(LEFT_CTRL, 0..5_000)],
            moves,
            ..Pc::default()
        };
        for here in [&down, &up] {
            let (pc, end) = does(slice::from_ref(here), meanwhile(Some(1_000)));
            assert!(end.unwrap_err().starts_with("interrupted: the user moved the pointer"));
            assert_eq!(pc.clicked.get(), 0);
            let (pc, end) = does(slice::from_ref(here), meanwhile(None));
            assert_eq!((end, pc.clicked.get()), (Ok(()), 1), "it stayed there");
        }
        // One that goes to its own place does not mind, and neither does a text.
        let there = PlannedEvent::MouseMove { x: 9.0, y: 9.0 };
        assert_eq!(does(&[there, down, up], meanwhile(Some(1_000))).1, Ok(()));
        assert_eq!(types(meanwhile(Some(1_000))).1, Ok(()));
    }
}
