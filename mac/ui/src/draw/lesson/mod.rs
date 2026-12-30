//! How the key to talk goes: a drawing that moves by itself, and that follows their own key.

mod board;
mod clock;
mod line;
mod scene;

use std::cell::{Cell, RefCell};
use std::ptr::NonNull;
use std::time::Instant;

use block2::RcBlock;
use dardo_app::Shortcut;
use dardo_stage::lettering::Weight;
use dardo_stage::shapes::{self, area, blend, capsule, clipped, fill, plate, rim};
use dardo_stage::upright;
use objc2::rc::{Retained, Weak};
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, Message, define_class, msg_send, sel};
use objc2_app_kit::{
    NSAccessibility, NSAccessibilityImageRole, NSView, NSWindowDidChangeOcclusionStateNotification,
    NSWindowDidResignKeyNotification, NSWindowOcclusionState,
};
use objc2_foundation::{
    NSEdgeInsets, NSNotification, NSNotificationCenter, NSPoint, NSRect, NSSize, NSString, NSTimer,
};

use self::clock::{Clock, Press};
use self::scene::{SCENE, eased};
use super::look::{CHOSEN, INK, PALE, Theme, WHITE, lit};
use super::mirror::{draw_as_read, is_from_right};
use super::moving::is_still;
use super::plates::edged;
use super::words::Setting;
use crate::page::{Lesson, Style};

pub use self::clock::Shows;

/// Over the scene, which has corners like the cards of the question before it.
const OVER: f64 = 2.0;
const ROUND: f64 = 19.0;
/// What one does, under it: how far down, how wide each is, how far from the next, and how high the line is that fills.
const STEPS: f64 = OVER + SCENE.height + 14.0;
const WIDE: f64 = 120.0;
const APART: f64 = 10.0;
const LINE: f64 = 3.0;
/// The word is so far down from there, and so high.
const WORD: [f64; 2] = [10.0, 21.0];
const HEIGHT: f64 = STEPS + WORD[0] + WORD[1];
/// The button to go on stands beside the words, and a little higher than their end.
const BESIDE: f64 = 6.0;
/// In seconds: from one picture to the next. After a longer pause it goes on from where it was.
const PICTURE: f64 = 1.0 / 60.0;
const PAUSE: f64 = 0.1;

pub struct Ivars {
    lesson: RefCell<Option<Lesson>>,
    /// What there is to read of what somebody says, after each letter.
    says: RefCell<Vec<String>>,
    clock: RefCell<Clock>,
    press: Cell<Press>,
    /// What moves it, and when it did so last.
    timer: RefCell<Option<Retained<NSTimer>>>,
    last: Cell<Option<Instant>>,
}

define_class!(
    // SAFETY: a view that draws itself. It calls the original of the other method it changes.
    #[unsafe(super(NSView))]
    #[thread_kind = MainThreadOnly]
    #[ivars = Ivars]
    pub struct LessonView;

    impl LessonView {
        #[unsafe(method(isFlipped))]
        fn is_flipped(&self) -> bool {
            true
        }

        #[unsafe(method(drawRect:))]
        fn draw(&self, _: NSRect) {
            if let Some(lesson) = &*self.ivars().lesson.borrow() {
                draw_as_read(self, || self.draw_all(lesson));
            }
        }

        #[unsafe(method(intrinsicContentSize))]
        fn size(&self) -> NSSize {
            NSSize::new(SCENE.width, HEIGHT - BESIDE)
        }

        #[unsafe(method(alignmentRectInsets))]
        fn insets(&self) -> NSEdgeInsets {
            NSEdgeInsets {
                top: 0.0,
                left: 0.0,
                bottom: BESIDE,
                right: 0.0,
            }
        }

        #[unsafe(method(viewDidMoveToWindow))]
        fn has_another_window(&self) {
            // SAFETY: with what it was called with.
            let () = unsafe { msg_send![super(self), viewDidMoveToWindow] };
            self.hear_of_the_window();
            self.turns();
        }

        /// The key goes up elsewhere now.
        #[unsafe(method(windowLosesKeyboard:))]
        fn loses_keyboard(&self, _: &NSNotification) {
            self.presses(Press::Up);
        }

        #[unsafe(method(windowIsSeen:))]
        fn is_seen(&self, _: &NSNotification) {
            self.turns();
        }
    }
);

impl LessonView {
    pub fn new(mtm: MainThreadMarker) -> Retained<LessonView> {
        let view = LessonView::alloc(mtm).set_ivars(Ivars {
            lesson: RefCell::default(),
            says: RefCell::default(),
            clock: RefCell::new(Clock::new(0, is_still())),
            press: Cell::default(),
            timer: RefCell::default(),
            last: Cell::default(),
        });
        // SAFETY: `init` of an NSView.
        let view: Retained<LessonView> = unsafe { msg_send![super(view), init] };
        view.setAccessibilityElement(true);
        // SAFETY: a constant of AppKit.
        view.setAccessibilityRole(Some(unsafe { NSAccessibilityImageRole }));
        view
    }

    /// It begins anew only with other words: the app says the same ones again and again.
    pub fn show(&self, lesson: &Lesson) {
        if self.ivars().lesson.borrow().as_ref() == Some(lesson) {
            return;
        }
        // What has no room is read whole under the pointer.
        let is_cut = lesson.steps.iter().any(|step| stepped().width(step) > WIDE);
        let steps = NSString::from_str(&lesson.steps.join(", "));
        self.setToolTip(is_cut.then_some(&*steps));
        self.ivars().says.replace(letter_by_letter(&lesson.says));
        self.ivars().lesson.replace(Some(lesson.clone()));
        self.begin(is_still());
    }

    /// `stands`: with Reduce Motion.
    pub fn begin(&self, stands: bool) {
        let letters = self.ivars().says.borrow().len();
        self.ivars().clock.replace(Clock::new(letters, stands));
        self.setNeedsDisplay(true);
        self.turns();
    }

    /// They pressed something in its window, or let go of it. `is_modifier`: a key that is only held.
    pub fn hears(&self, keys: &Shortcut, is_modifier: bool) {
        self.presses(self.ivars().press.get().after(keys, is_modifier));
    }

    fn presses(&self, now: Press) {
        let Ivars { press, clock, .. } = self.ivars();
        let mut clock = clock.borrow_mut();
        match (press.replace(now), now) {
            (Press::Up, Press::Down) => clock.goes_down(),
            (Press::Down, Press::Up) => clock.goes_up(),
            (Press::Down, Press::Other) => clock.drops(),
            _ => return,
        }
        drop(clock);
        self.turns();
    }

    pub fn shows(&self) -> Shows {
        self.ivars().clock.borrow().shows()
    }

    /// So many seconds go by.
    pub fn pass(&self, seconds: f64) {
        let was = self.shows();
        self.ivars().clock.borrow_mut().pass(seconds);
        if self.shows() != was {
            self.setNeedsDisplay(true);
        }
    }

    fn hear_of_the_window(&self) {
        let center = NSNotificationCenter::defaultCenter();
        // SAFETY: constants of AppKit.
        let news = unsafe {
            [
                (NSWindowDidResignKeyNotification, sel!(windowLosesKeyboard:)),
                (NSWindowDidChangeOcclusionStateNotification, sel!(windowIsSeen:)),
            ]
        };
        for (name, does) in news {
            // SAFETY: it has these methods, and AppKit forgets it when it is gone.
            unsafe {
                center.removeObserver_name_object(self, Some(name), None);
                if let Some(window) = self.window() {
                    center.addObserver_selector_name_object(self, does, Some(name), Some(&window));
                }
            }
        }
    }

    /// Only while somebody sees it, and something changes.
    fn turns(&self) {
        let seen = NSWindowOcclusionState::Visible;
        let is_seen = self
            .window()
            .is_some_and(|window| window.occlusionState().contains(seen));
        let does = is_seen && !self.ivars().clock.borrow().is_still();
        let timer = &self.ivars().timer;
        if does == timer.borrow().is_some() {
            return;
        }
        if let Some(over) = timer.take() {
            return over.invalidate();
        }
        self.ivars().last.set(Some(Instant::now()));
        let me = Weak::from_retained(&self.retain());
        let on = RcBlock::new(move |timer: NonNull<NSTimer>| match me.load() {
            Some(me) => me.goes_on(),
            // SAFETY: it is there while it calls.
            None => unsafe { timer.as_ref() }.invalidate(),
        });
        // SAFETY: the timer runs on this thread, the main one.
        timer.replace(Some(unsafe {
            NSTimer::scheduledTimerWithTimeInterval_repeats_block(PICTURE, true, &on)
        }));
    }

    fn goes_on(&self) {
        let now = Instant::now();
        let last = self.ivars().last.replace(Some(now)).unwrap_or(now);
        self.pass((now - last).as_secs_f64().min(PAUSE));
        self.turns();
    }

    fn draw_all(&self, lesson: &Lesson) {
        let theme = Theme::of(self);
        let shows = self.shows();
        let whole = area(0.0, OVER, SCENE.width, SCENE.height);
        let shape = |area: NSRect| plate(area, ROUND);
        clipped(&shape(whole), || {
            upright(whole, || {
                shapes::from(whole.origin, || {
                    let says = self.ivars().says.borrow();
                    let said = shows.letters.checked_sub(1).and_then(|last| says.get(last));
                    scene::draw(lesson, said.map_or("", String::as_str), shows, is_from_right(self));
                });
            });
        });
        let light = [0.16, 0.0, 0.0].map(|share| WHITE.faded(share));
        rim(whole, shape, &light, 90.0, 0.5);
        if theme.is_strong {
            edged(whole, shape);
        }
        for (place, step) in lesson.steps.iter().enumerate() {
            let at = NSPoint::new(place as f64 * (WIDE + APART), STEPS);
            draw_step(step, shows.steps[place], at, theme);
        }
    }
}

/// `share`: how much of its line is lit.
fn draw_step(words: &str, share: f64, at: NSPoint, theme: Theme) {
    let line = |wide: f64| capsule(area(at.x, at.y, wide, LINE));
    fill(&line(WIDE), CHOSEN);
    if share > 0.0 {
        blend(&line(WIDE * eased(share)), &lit()[..3], 0.0);
    }
    let ink = if share > 0.0 { INK } else { PALE };
    let [down, high] = WORD;
    stepped()
        .inked(ink)
        .write(words, area(at.x, at.y + down, WIDE, high), theme);
}

fn stepped() -> Setting {
    Setting::of(Style::Body).weighing(Weight::Medium)
}

/// What there is of these words after each of their letters, with all that goes along with it.
fn letter_by_letter(words: &str) -> Vec<String> {
    let all = NSString::from_str(words);
    let mut at = 0;
    std::iter::from_fn(|| {
        (at < all.length()).then(|| {
            at = all.rangeOfComposedCharacterSequenceAtIndex(at).end();
            all.substringToIndex(at).to_string()
        })
    })
    .collect()
}
