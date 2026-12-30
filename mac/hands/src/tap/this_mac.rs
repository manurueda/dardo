//! Listens to the events of this Mac, on a thread of its own.

use std::cell::{Cell, OnceCell, RefCell};
use std::ffi::c_void;
use std::ptr::NonNull;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError, mpsc};
use std::thread::{self, JoinHandle};
use std::time::Instant;

use dardo_lines::Button;
use dardo_system::{Desk, EVENT_TAG, Mac, Point};
use objc2_core_foundation::{
    CFAbsoluteTimeGetCurrent, CFMachPort, CFRetained, CFRunLoop, CFRunLoopTimer, CFRunLoopTimerContext,
    kCFRunLoopCommonModes,
};
use objc2_core_graphics::{
    CGEvent, CGEventField, CGEventFlags, CGEventSource, CGEventSourceStateID, CGEventTapLocation, CGEventTapOptions,
    CGEventTapPlacement, CGEventTapProxy, CGEventType,
};
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};

use super::Takeover;
use crate::brake::Brake;
use crate::layout::Stroke;
use crate::takeover::{Arbiter, Stops, Tolerance, Touch, Verdict};
use crate::touched::{Did, Touched};
use crate::twice::{ControlHeld, ControlTwice, Together, Twice};

const ESCAPE: i64 = 53;

/// In seconds. Another key of a shortcut comes sooner after its modifiers, and
/// whoever begins to talk has said nothing yet.
const A_MOMENT: f64 = 0.3;
/// The same: by then macOS has counted a key that it let nobody hear. Those it counts only every half a
/// second, and says the wrong time of them.
const COUNTED: f64 = 0.6;
/// A date that never comes, in seconds.
const NEVER: f64 = 1e10;

const HEARD: [CGEventType; 10] = [
    CGEventType::KeyDown,
    CGEventType::FlagsChanged,
    CGEventType::LeftMouseDown,
    CGEventType::RightMouseDown,
    CGEventType::OtherMouseDown,
    CGEventType::LeftMouseDragged,
    CGEventType::RightMouseDragged,
    CGEventType::OtherMouseDragged,
    CGEventType::ScrollWheel,
    CGEventType::MouseMoved,
];

/// It hears these, too. They stop nothing, and only [`Touched`] is told of them.
const LET_GO: [CGEventType; 3] = [
    CGEventType::LeftMouseUp,
    CGEventType::RightMouseUp,
    CGEventType::OtherMouseUp,
];

/// Of these a tap does not hear all: not what somebody types where a password is asked for, or in a
/// terminal that keeps its keys to itself, and maybe not the scrolling that macOS zooms with.
const KEPT: [CGEventType; 2] = [CGEventType::KeyDown, CGEventType::ScrollWheel];

/// The modifiers of a shortcut, and nothing about which side of the keyboard.
const OF_SHORTCUTS: u64 = CGEventFlags::MaskShift.0
    | CGEventFlags::MaskControl.0
    | CGEventFlags::MaskAlternate.0
    | CGEventFlags::MaskCommand.0;

/// All of them.
const MODIFIERS: u64 = OF_SHORTCUTS | CGEventFlags::MaskAlphaShift.0 | CGEventFlags::MaskSecondaryFn.0;

/// Listens from its own thread until it is dropped.
pub struct Tap {
    heeded: Arc<Heeded>,
    run_loop: RunLoop,
    thread: Option<JoinHandle<()>>,
}

#[derive(Default)]
struct Heeded {
    stops: Mutex<Stops>,
    tolerance: Mutex<Tolerance>,
    /// The modifiers alone that they talk with. 0: they talk with other keys.
    talk: AtomicU64,
    /// What they press for this program itself.
    ours: Mutex<Vec<Stroke>>,
}

impl Heeded {
    fn is_ours(&self, key: &CGEvent) -> bool {
        let code = CGEvent::integer_value_field(Some(key), CGEventField::KeyboardEventKeycode);
        let flags = CGEvent::flags(Some(key)).0 & OF_SHORTCUTS;
        let ours = self.ours.lock().unwrap_or_else(PoisonError::into_inner);
        ours.iter().any(|one| i64::from(one.code) == code && one.flags == flags)
    }
}

struct RunLoop(CFRetained<CFRunLoop>);

// SAFETY: a run loop may be stopped from any thread, and nothing else is done
// with this one.
unsafe impl Send for RunLoop {}

impl Tap {
    /// `brake`, `touched`: of the hands. The one is pulled and the other written before anybody hears of it. `None`:
    /// macOS does not let Dardo hear them, or keeps that switched off.
    pub fn start(brake: Brake, touched: Touched) -> Option<(Tap, UnboundedReceiver<Takeover>)> {
        let heeded = Arc::new(Heeded::default());
        let (told, takeovers) = unbounded_channel();
        let (started, start) = mpsc::channel();
        let ear = heeded.clone();
        let listen = move || {
            let ears = Ears::new(ear, brake, touched.clone(), told);
            let run_loop = ears.open();
            // However this thread ends, nobody listens any more then.
            let listening = run_loop.is_some().then(|| touched.listening());
            let _ = started.send(run_loop);
            if listening.is_some() {
                CFRunLoop::run();
                ears.close();
            }
        };
        let thread = thread::Builder::new().name("takeover".into()).spawn(listen).ok()?;
        let run_loop = start.recv().ok().flatten()?;
        let tap = Tap {
            heeded,
            run_loop,
            thread: Some(thread),
        };
        Some((tap, takeovers))
    }

    /// Whether there is something now that the user can interrupt, and with what.
    pub fn heed(&self, stops: Stops) {
        *self.heeded.stops.lock().unwrap_or_else(PoisonError::into_inner) = stops;
    }

    pub fn tolerate(&self, tolerance: Tolerance) {
        *self.heeded.tolerance.lock().unwrap_or_else(PoisonError::into_inner) = tolerance;
    }

    /// `modifiers`: what an event says while those are down that they talk with,
    /// when they come alone.
    pub fn talk_with(&self, modifiers: Option<u64>) {
        self.heeded.talk.store(modifiers.unwrap_or_default(), Ordering::Relaxed);
    }

    /// `ours`: what they press for this program itself. It takes nothing over.
    pub fn leave(&self, ours: Vec<Stroke>) {
        *self.heeded.ours.lock().unwrap_or_else(PoisonError::into_inner) = ours;
    }
}

impl Drop for Tap {
    fn drop(&mut self) {
        self.run_loop.0.stop();
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// On the thread of the tap.
struct Ears {
    heeded: Arc<Heeded>,
    brake: Brake,
    touched: Touched,
    told: UnboundedSender<Takeover>,
    since: Instant,
    arbiter: RefCell<Arbiter>,
    control: RefCell<ControlTwice>,
    held: RefCell<ControlHeld>,
    together: RefCell<Together>,
    /// When the last of each of [`KEPT`] was heard.
    heard: Cell<[f64; 2]>,
    /// How many seconds ago the last of this kind was, as the keyboard and the mouse know it.
    ago: Cell<fn(CGEventType) -> f64>,
    /// The modifiers that are down now, whoever heard of it.
    down: Cell<fn() -> u64>,
    /// Those that were down when it last heard of them.
    known: Cell<u64>,
    /// Whether macOS lets nobody hear the keys now.
    are_kept: Cell<fn() -> bool>,
    /// How many it has counted so far.
    count: Cell<fn() -> u32>,
    /// So many when Control went down, if nobody could hear them.
    before: Cell<Option<u32>>,
    /// The same once it is up, as long as a key that came with it may not be counted yet.
    unsure: Cell<Option<u32>>,
    /// It goes off when those have waited for a moment.
    timer: OnceCell<CFRetained<CFRunLoopTimer>>,
    port: OnceCell<CFRetained<CFMachPort>>,
}

impl Ears {
    fn new(heeded: Arc<Heeded>, brake: Brake, touched: Touched, told: UnboundedSender<Takeover>) -> Ears {
        Ears {
            heeded,
            brake,
            touched,
            told,
            since: Instant::now(),
            arbiter: RefCell::default(),
            control: RefCell::default(),
            held: RefCell::default(),
            together: RefCell::default(),
            heard: Cell::default(),
            ago: Cell::new(|kind| {
                let hands = CGEventSourceStateID::HIDSystemState;
                CGEventSource::seconds_since_last_event_type(hands, kind)
            }),
            down: Cell::new(|| {
                let all = CGEventSourceStateID::CombinedSessionState;
                CGEventSource::flags_state(all).0 & MODIFIERS
            }),
            known: Cell::default(),
            are_kept: Cell::new(|| Mac.types_in_secret()),
            count: Cell::new(|| {
                let hands = CGEventSourceStateID::HIDSystemState;
                CGEventSource::counter_for_event_type(hands, CGEventType::KeyDown)
            }),
            before: Cell::default(),
            unsure: Cell::default(),
            timer: OnceCell::new(),
            port: OnceCell::new(),
        }
    }

    fn open(&self) -> Option<RunLoop> {
        let all = HEARD.iter().chain(&LET_GO);
        let mask = all.fold(0, |mask, kind| mask | 1 << kind.0);
        // SAFETY: `self` stays where it is until the run loop of this thread
        // ends, and with it the calls.
        let port = unsafe {
            CGEvent::tap_create(
                CGEventTapLocation::SessionEventTap,
                CGEventTapPlacement::HeadInsertEventTap,
                CGEventTapOptions::ListenOnly,
                mask,
                Some(hear),
                std::ptr::from_ref(self).cast_mut().cast(),
            )
        }?;
        let source = CFMachPort::new_run_loop_source(None, Some(&port), 0)?;
        let run_loop = CFRunLoop::current()?;
        // SAFETY: a name of the system, there for as long as the program runs.
        run_loop.add_source(Some(&source), unsafe { kCFRunLoopCommonModes });
        self.add_timer(&run_loop)?;
        CGEvent::tap_enable(&port, true);
        let is_on = CGEvent::tap_is_enabled(&port);
        self.port.set(port).ok()?;
        self.keep(is_on)?;
        Some(RunLoop(run_loop))
    }

    /// macOS may give a tap that stays off whoever enables it, and no error: seen with a permission that was from
    /// another signature of the app. It hears nothing.
    fn keep(&self, is_on: bool) -> Option<()> {
        if !is_on {
            self.close();
        }
        is_on.then_some(())
    }

    /// One for all the times that they wait. Whoever wants it to go off gives it
    /// another date, and only one that repeats can have that again and again.
    fn add_timer(&self, run_loop: &CFRunLoop) -> Option<()> {
        let mut context = CFRunLoopTimerContext {
            version: 0,
            info: std::ptr::from_ref(self).cast_mut().cast(),
            retain: None,
            release: None,
            copyDescription: None,
        };
        // SAFETY: `self` stays where it is until the run loop of this thread
        // ends, and with it the calls. The timer keeps a copy of the rest.
        let timer = unsafe { CFRunLoopTimer::new(None, NEVER, NEVER, 0, 0, Some(waited), &raw mut context) }?;
        // SAFETY: a name of the system, there for as long as the program runs.
        run_loop.add_timer(Some(&timer), unsafe { kCFRunLoopCommonModes });
        self.timer.set(timer).ok()
    }

    fn close(&self) {
        if let Some(timer) = self.timer.get() {
            timer.invalidate();
        }
        if let Some(port) = self.port.get() {
            CGEvent::tap_enable(port, false);
            port.invalidate();
        }
    }

    fn hear(&self, kind: CGEventType, event: &CGEvent) {
        let at = self.since.elapsed().as_secs_f64();
        if matches!(
            kind,
            CGEventType::TapDisabledByTimeout | CGEventType::TapDisabledByUserInput
        ) {
            // The Mac gives up on a tap that was slow once.
            if let Some(port) = self.port.get() {
                CGEvent::tap_enable(port, true);
            }
            // What they let go of meanwhile nobody has told, and the microphone would stay open. What went down
            // meanwhile opens none: it can be Dardo that holds it, for a click with Control.
            return self.tell_of_keys(Touch::Modifiers(self.down.get()() & self.known.get()), at);
        }
        let mut heard = self.heard.get();
        for (_, last) in KEPT.iter().zip(&mut heard).filter(|(kept, _)| **kept == kind) {
            *last = at;
        }
        self.heard.set(heard);
        let touch = touch(kind, event);
        let is_ours = touch == Some(Touch::Key) && self.heeded.is_ours(event);
        if !is_ours && let Some(did) = did(kind, event) {
            self.touched.note(did, Instant::now());
        }
        let touch = match touch {
            None => return,
            Some(_) if is_ours => Touch::Ours,
            Some(touch) => touch,
        };
        let stops = *self.heeded.stops.lock().unwrap_or_else(PoisonError::into_inner);
        let tolerance = *self.heeded.tolerance.lock().unwrap_or_else(PoisonError::into_inner);
        let verdict = self
            .arbiter
            .borrow_mut()
            .observe(touch, at, stops.counts(touch), tolerance);
        if verdict != Verdict::Nothing {
            self.brake.pull();
        }
        let escape = (touch == Touch::Escape).then_some(Takeover::Escape);
        let takeover = match verdict {
            Verdict::Nothing => None,
            Verdict::Interrupt if matches!(touch, Touch::Motion(_)) => Some(Takeover::Moves),
            Verdict::Interrupt => Some(Takeover::Interrupt),
            Verdict::StopAll => Some(Takeover::StopAll),
        };
        for told in escape.into_iter().chain(takeover) {
            let _ = self.told.send(told);
        }
        self.tell_of_keys(touch, at);
    }

    /// Of all that they talk with.
    fn tell_of_keys(&self, touch: Touch, at: f64) {
        if let Touch::Modifiers(down) = touch {
            self.known.set(down);
        }
        let control = self.control.borrow_mut().observe(touch, at).map(Takeover::Control);
        let held = self.held(touch, at).map(Takeover::Held);
        let modifiers = self.modifiers(touch).iter().copied().map(Takeover::Modifiers);
        for told in control.into_iter().chain(held).chain(modifiers) {
            let _ = self.told.send(told);
        }
    }

    /// What comes of those that they talk with.
    fn modifiers(&self, touch: Touch) -> &'static [Twice] {
        let mut together = self.together.borrow_mut();
        let waited = together.waits();
        let comes = together.observe(touch, self.heeded.talk.load(Ordering::Relaxed));
        if !waited && together.waits() {
            self.wait(A_MOMENT);
        }
        comes
    }

    /// What comes of Control when they press it once.
    fn held(&self, touch: Touch, at: f64) -> Option<Twice> {
        let mut held = self.held.borrow_mut();
        let lost = self.missed(&held, at).and_then(|other| held.observe(other, at, false));
        let waited = held.waits();
        let comes = held.observe(touch, at, self.control.borrow().is_held());
        if !waited && held.waits() {
            let ended = self.ended();
            self.before.set(self.are_kept.get()().then(self.count.get()));
            self.wait(A_MOMENT);
            return ended;
        }
        if comes == Some(Twice::Up)
            && let Some(before) = self.before.take()
        {
            self.unsure.set(Some(before));
            self.wait(COUNTED);
            return None;
        }
        lost.or(comes)
    }

    /// Control went up some time ago, and what came with it is counted now.
    fn ended(&self) -> Option<Twice> {
        let before = self.unsure.take()?;
        match self.count.get()() == before {
            true => Some(Twice::Up),
            false => Some(Twice::Lost),
        }
    }

    /// Something else came since Control went down, and this did not hear of it.
    fn missed(&self, held: &ControlHeld, at: f64) -> Option<Touch> {
        let since = held.since()?;
        let is_missed = |(kind, heard): (CGEventType, f64)| heard < since && at - self.ago.get()(kind) > since;
        KEPT.into_iter()
            .zip(self.heard.get())
            .any(is_missed)
            .then_some(Touch::Key)
    }

    /// One timer does for both: what the one waits for is over with the key that the other needs.
    fn wait(&self, seconds: f64) {
        if let Some(timer) = self.timer.get() {
            timer.set_next_fire_date(CFAbsoluteTimeGetCurrent() + seconds);
        }
    }

    fn waited(&self) {
        let at = self.since.elapsed().as_secs_f64();
        let mut held = self.held.borrow_mut();
        if let Some(other) = self.missed(&held, at) {
            held.observe(other, at, false);
        }
        let held = self.ended().or_else(|| held.waited()).map(Takeover::Held);
        let modifiers = self.together.borrow_mut().waited().map(Takeover::Modifiers);
        for told in held.into_iter().chain(modifiers) {
            let _ = self.told.send(told);
        }
    }
}

/// Dardo has sent it itself.
fn is_sent(event: &CGEvent) -> bool {
    CGEvent::integer_value_field(Some(event), CGEventField::EventSourceUserData) == EVENT_TAG
}

/// What their own hands did by it. `None`: ours, or it says nothing of whether they are at work.
fn did(kind: CGEventType, event: &CGEvent) -> Option<Did> {
    if is_sent(event) {
        return None;
    }
    let comes_again = || CGEvent::integer_value_field(Some(event), CGEventField::KeyboardEventAutorepeat) != 0;
    match kind {
        CGEventType::KeyDown if comes_again() => Some(Did::HeldKey),
        CGEventType::KeyDown => Some(Did::Key),
        CGEventType::LeftMouseDown => Some(Did::Press(Button::Left)),
        CGEventType::RightMouseDown => Some(Did::Press(Button::Right)),
        CGEventType::OtherMouseDown => Some(Did::Press(Button::Middle)),
        CGEventType::LeftMouseDragged => Some(Did::Drag(Button::Left)),
        CGEventType::RightMouseDragged => Some(Did::Drag(Button::Right)),
        CGEventType::OtherMouseDragged => Some(Did::Drag(Button::Middle)),
        CGEventType::LeftMouseUp => Some(Did::LetGo(Button::Left)),
        CGEventType::RightMouseUp => Some(Did::LetGo(Button::Right)),
        CGEventType::OtherMouseUp => Some(Did::LetGo(Button::Middle)),
        CGEventType::MouseMoved => Some(Did::Move),
        _ => None,
    }
}

/// So far in points, whatever the direction. 0: their fingers are off, and it runs out.
fn scrolled(event: Option<&CGEvent>) -> f64 {
    let field = |field| CGEvent::integer_value_field(event, field);
    if field(CGEventField::ScrollWheelEventMomentumPhase) != 0 {
        return 0.0;
    }
    let across = field(CGEventField::ScrollWheelEventPointDeltaAxis2).abs();
    (field(CGEventField::ScrollWheelEventPointDeltaAxis1).abs() + across) as f64
}

/// `None`: ours, or nothing that counts.
fn touch(kind: CGEventType, event: &CGEvent) -> Option<Touch> {
    if is_sent(event) {
        return None;
    }
    let event = Some(event);
    let field = |field| CGEvent::integer_value_field(event, field);
    match kind {
        CGEventType::KeyDown => match field(CGEventField::KeyboardEventKeycode) {
            // For as long as it is held, it is pressed once.
            ESCAPE => (field(CGEventField::KeyboardEventAutorepeat) == 0).then_some(Touch::Escape),
            _ => Some(Touch::Key),
        },
        CGEventType::FlagsChanged => Some(Touch::Modifiers(CGEvent::flags(event).0 & MODIFIERS)),
        CGEventType::MouseMoved => {
            let at = CGEvent::location(event);
            Some(Touch::Motion(Point::new(at.x, at.y)))
        }
        CGEventType::ScrollWheel if field(CGEventField::ScrollWheelEventIsContinuous) != 0 => {
            Some(Touch::Scroll(scrolled(event)))
        }
        kind if HEARD.contains(&kind) => Some(Touch::Mouse),
        _ => None,
    }
}

unsafe extern "C-unwind" fn hear(
    _: CGEventTapProxy,
    kind: CGEventType,
    event: NonNull<CGEvent>,
    ears: *mut c_void,
) -> *mut CGEvent {
    // SAFETY: the tap was opened with it, and it outlives the run loop that
    // makes these calls.
    let ears = unsafe { &*ears.cast::<Ears>() };
    // SAFETY: the event is there for as long as this call.
    ears.hear(kind, unsafe { event.as_ref() });
    event.as_ptr()
}

unsafe extern "C-unwind" fn waited(_: *mut CFRunLoopTimer, ears: *mut c_void) {
    // SAFETY: the timer was made with it, and it outlives the run loop that
    // makes these calls.
    let ears = unsafe { &*ears.cast::<Ears>() };
    ears.waited();
}

#[cfg(test)]
mod tests {
    use objc2_core_foundation::{CGPoint, kCFRunLoopDefaultMode};
    use objc2_core_graphics::{CGMouseButton, CGScrollEventUnit};

    use super::*;

    fn key(code: u16) -> CFRetained<CGEvent> {
        CGEvent::new_keyboard_event(None, code, true).unwrap()
    }

    fn mouse(kind: CGEventType) -> CFRetained<CGEvent> {
        let at = CGPoint { x: 10.0, y: 20.0 };
        CGEvent::new_mouse_event(None, kind, at, CGMouseButton::Left).unwrap()
    }

    #[test]
    fn a_tap_that_macos_keeps_switched_off_is_closed_and_counts_as_none() {
        let (told, _takeovers) = unbounded_channel();
        let ears = Ears::new(Arc::default(), Brake::default(), Touched::default(), told);
        ears.add_timer(&CFRunLoop::current().unwrap()).unwrap();
        let is_there = || ears.timer.get().unwrap().is_valid();
        assert!(ears.keep(true).is_some() && is_there());
        assert!(ears.keep(false).is_none() && !is_there());
    }

    #[test]
    fn an_event_is_reduced_to_what_counts() {
        assert_eq!(touch(CGEventType::KeyDown, &key(53)), Some(Touch::Escape));
        assert_eq!(touch(CGEventType::KeyDown, &key(0)), Some(Touch::Key));
        let (press, moved) = (CGEventType::LeftMouseDown, CGEventType::MouseMoved);
        assert_eq!(touch(press, &mouse(press)), Some(Touch::Mouse));
        assert_eq!(touch(moved, &mouse(moved)), Some(Touch::Motion(Point::new(10.0, 20.0))));
        assert_eq!(touch(CGEventType::KeyUp, &key(0)), None);
        let shift = key(56);
        // As a keyboard remapper sends it: the left one, and not coalesced.
        CGEvent::set_flags(Some(&shift), CGEventFlags(CGEventFlags::MaskShift.0 | 0x102));
        let held = Touch::Modifiers(CGEventFlags::MaskShift.0);
        assert_eq!(touch(CGEventType::FlagsChanged, &shift), Some(held));
    }

    #[test]
    fn esc_that_is_held_is_pressed_once() {
        let repeated = |code: u16| {
            let again = key(code);
            CGEvent::set_integer_value_field(Some(&again), CGEventField::KeyboardEventAutorepeat, 1);
            touch(CGEventType::KeyDown, &again)
        };
        assert_eq!((repeated(53), repeated(0)), (None, Some(Touch::Key)));
    }

    #[test]
    fn ours_are_nobodys_hand() {
        let ours = key(53);
        CGEvent::set_integer_value_field(Some(&ours), CGEventField::EventSourceUserData, EVENT_TAG);
        assert_eq!(touch(CGEventType::KeyDown, &ours), None);
        assert_eq!(did(CGEventType::KeyDown, &ours), None);
    }

    #[test]
    fn an_event_says_what_their_hands_did() {
        for code in [0, 53] {
            let pressed = key(code);
            assert_eq!(did(CGEventType::KeyDown, &pressed), Some(Did::Key));
            CGEvent::set_integer_value_field(Some(&pressed), CGEventField::KeyboardEventAutorepeat, 1);
            assert_eq!(did(CGEventType::KeyDown, &pressed), Some(Did::HeldKey));
        }
        let press = [
            CGEventType::LeftMouseDown,
            CGEventType::RightMouseDown,
            CGEventType::OtherMouseDown,
        ];
        let drag = [
            CGEventType::LeftMouseDragged,
            CGEventType::RightMouseDragged,
            CGEventType::OtherMouseDragged,
        ];
        let says = |kind| did(kind, &mouse(kind));
        let buttons = [Button::Left, Button::Right, Button::Middle];
        assert_eq!(press.map(says), buttons.map(Did::Press).map(Some));
        assert_eq!(drag.map(says), buttons.map(Did::Drag).map(Some));
        assert_eq!(LET_GO.map(says), buttons.map(Did::LetGo).map(Some));
        assert_eq!(says(CGEventType::MouseMoved), Some(Did::Move));
        for kind in [CGEventType::ScrollWheel, CGEventType::FlagsChanged, CGEventType::KeyUp] {
            assert_eq!(did(kind, &key(56)), None, "{kind:?}");
        }
    }

    #[test]
    fn a_button_that_goes_up_stops_nothing_and_the_session_hears_nothing_of_it() {
        let (told, mut takeovers) = unbounded_channel();
        let (brake, touched) = (Brake::default(), Touched::default());
        let ears = Ears::new(Arc::default(), brake.clone(), touched.clone(), told);
        *ears.heeded.stops.lock().unwrap() = Stops::All;
        let down = CGEventType::LeftMouseDown;
        ears.hear(down, &mouse(down));
        assert_eq!(takeovers.try_recv(), Ok(Takeover::Interrupt));
        assert!(touched.holds_a_button());
        let ticket = brake.ticket();
        let control = key(59);
        for flags in [CGEventFlags::MaskControl, CGEventFlags(0), CGEventFlags::MaskControl] {
            for up in LET_GO {
                assert_eq!(touch(up, &mouse(up)), None);
                ears.hear(up, &mouse(up));
            }
            CGEvent::set_flags(Some(&control), flags);
            ears.hear(CGEventType::FlagsChanged, &control);
        }
        assert_eq!(
            takeovers.try_recv(),
            Ok(Takeover::Control(Twice::Down)),
            "as without them"
        );
        assert!(ticket.holds() && takeovers.try_recv().is_err());
        assert_eq!((touched.presses(), touched.holds_a_button()), (1, false));
    }

    /// They hold it for as long as they talk.
    #[test]
    fn the_key_that_they_talk_with_keeps_no_hand_busy() {
        const SPACE: u16 = 49;
        let (touched, option) = (Touched::default(), CGEventFlags::MaskAlternate);
        let ears = Ears::new(Arc::default(), Brake::default(), touched.clone(), unbounded_channel().0);
        *ears.heeded.ours.lock().unwrap() = vec![Stroke {
            code: SPACE,
            flags: option.0,
        }];
        let press = |flags, again| {
            let pressed = key(SPACE);
            CGEvent::set_flags(Some(&pressed), flags);
            CGEvent::set_integer_value_field(Some(&pressed), CGEventField::KeyboardEventAutorepeat, again);
            ears.hear(CGEventType::KeyDown, &pressed);
        };
        press(option, 0);
        press(option, 1);
        assert_eq!((touched.presses(), touched.last()), (0, None));
        press(CGEventFlags(0), 0);
        assert!(
            touched.presses() == 1 && touched.last().is_some(),
            "without Option it is a space"
        );
    }

    #[test]
    fn the_hands_have_stopped_when_the_session_hears_of_it() {
        let (told, mut takeovers) = unbounded_channel();
        let brake = Brake::default();
        let ears = Ears::new(Arc::default(), brake.clone(), Touched::default(), told);
        let ticket = brake.ticket();
        ears.hear(CGEventType::KeyDown, &key(0));
        assert!(ticket.holds() && takeovers.try_recv().is_err(), "nothing to interrupt");
        ears.hear(CGEventType::KeyDown, &key(53));
        assert_eq!(takeovers.try_recv(), Ok(Takeover::Escape));
        assert!(ticket.holds());
        *ears.heeded.stops.lock().unwrap() = Stops::All;
        ears.hear(CGEventType::KeyDown, &key(0));
        assert_eq!(takeovers.try_recv(), Ok(Takeover::Interrupt));
        assert!(!ticket.holds());
        let ticket = brake.ticket();
        ears.hear(CGEventType::KeyDown, &key(53));
        assert_eq!(
            [takeovers.try_recv(), takeovers.try_recv()],
            [Ok(Takeover::Escape), Ok(Takeover::StopAll)]
        );
        assert!(!ticket.holds());

        // Whoever only moves the pointer can be on the way to look at something.
        let ticket = brake.ticket();
        for _ in 0..3 {
            ears.hear(CGEventType::MouseMoved, &mouse(CGEventType::MouseMoved));
        }
        assert_eq!(takeovers.try_recv(), Ok(Takeover::Moves));
        assert!(!ticket.holds() && takeovers.try_recv().is_err());

        *ears.heeded.stops.lock().unwrap() = Stops::Nothing;
        let ticket = brake.ticket();
        let control = key(59);
        for flags in [CGEventFlags::MaskControl, CGEventFlags(0), CGEventFlags::MaskControl] {
            CGEvent::set_flags(Some(&control), flags);
            ears.hear(CGEventType::FlagsChanged, &control);
        }
        assert_eq!(takeovers.try_recv(), Ok(Takeover::Control(Twice::Down)));
        assert!(ticket.holds());
    }

    /// With their own keys for it, as with Control twice.
    #[test]
    fn whoever_mutes_it_while_it_works_stops_nothing() {
        const M: u16 = 46;
        let (told, mut takeovers) = unbounded_channel();
        let brake = Brake::default();
        let ears = Ears::new(Arc::default(), brake.clone(), Touched::default(), told);
        *ears.heeded.stops.lock().unwrap() = Stops::All;
        let option = CGEventFlags::MaskAlternate;
        let press = |code: u16, flags: u64| {
            let pressed = key(code);
            CGEvent::set_flags(Some(&pressed), CGEventFlags(flags));
            ears.hear(CGEventType::KeyDown, &pressed);
        };
        let ticket = brake.ticket();
        *ears.heeded.ours.lock().unwrap() = vec![Stroke {
            code: M,
            flags: option.0,
        }];
        let modifier = key(58);
        for flags in [option, CGEventFlags(0)] {
            CGEvent::set_flags(Some(&modifier), flags);
            ears.hear(CGEventType::FlagsChanged, &modifier);
        }
        // As a keyboard sends it: the left one, with Caps Lock on.
        press(M, option.0 | CGEventFlags::MaskAlphaShift.0 | 0x120);
        assert!(ticket.holds() && takeovers.try_recv().is_err());
        for (code, flags) in [(M, 0), (M, option.0 | CGEventFlags::MaskShift.0), (M + 1, option.0)] {
            let ticket = brake.ticket();
            press(code, flags);
            assert!(!ticket.holds(), "{code} with {flags:x} is for the app in front");
            assert_eq!(takeovers.try_recv(), Ok(Takeover::Interrupt));
        }
    }

    #[test]
    fn scrolling_says_how_far_and_what_runs_on_by_itself_says_nothing() {
        let scrolls = |unit| CGEvent::new_scroll_wheel_event2(None, unit, 2, -30, 5, 0).unwrap();
        let kind = CGEventType::ScrollWheel;
        assert_eq!(
            touch(kind, &scrolls(CGScrollEventUnit::Line)),
            Some(Touch::Mouse),
            "a wheel"
        );
        let fingers = scrolls(CGScrollEventUnit::Pixel);
        assert_eq!(touch(kind, &fingers), Some(Touch::Scroll(35.0)));
        CGEvent::set_integer_value_field(Some(&fingers), CGEventField::ScrollWheelEventMomentumPhase, 2);
        assert_eq!(touch(kind, &fingers), Some(Touch::Scroll(0.0)));
    }

    /// Ears that wait on this thread, and what they tell. Nobody types on this Mac.
    fn that_wait() -> (Box<Ears>, UnboundedReceiver<Takeover>) {
        let (told, takeovers) = unbounded_channel();
        // The timer has to find them where they were.
        let ears = Box::new(Ears::new(Arc::default(), Brake::default(), Touched::default(), told));
        ears.add_timer(&CFRunLoop::current().unwrap()).unwrap();
        ears.ago.set(|_| NEVER);
        ears.are_kept.set(|| false);
        (ears, takeovers)
    }

    /// These modifiers are down from now on.
    fn hold(ears: &Ears, flags: CGEventFlags) {
        let control = key(59);
        CGEvent::set_flags(Some(&control), flags);
        ears.hear(CGEventType::FlagsChanged, &control);
    }

    /// The first that they tell in so many thirds of a moment.
    fn comes(takeovers: &mut UnboundedReceiver<Takeover>, thirds: usize) -> Option<Takeover> {
        (0..thirds).find_map(|_| {
            // SAFETY: a name of the system, there for as long as the program
            // runs.
            CFRunLoop::run_in_mode(unsafe { kCFRunLoopDefaultMode }, A_MOMENT / 3.0, false);
            takeovers.try_recv().ok()
        })
    }

    #[test]
    fn control_is_told_of_once_it_has_been_down_for_a_moment() {
        let (ears, mut takeovers) = that_wait();
        for _ in 0..2 {
            hold(&ears, CGEventFlags::MaskControl);
            assert!(takeovers.try_recv().is_err(), "a shortcut may begin like that");
            assert_eq!(comes(&mut takeovers, 100), Some(Takeover::Held(Twice::Down)));
            ears.hear(CGEventType::KeyDown, &key(0));
            assert_eq!(takeovers.try_recv(), Ok(Takeover::Held(Twice::Lost)));
            hold(&ears, CGEventFlags(0));
            assert!(takeovers.try_recv().is_err());
        }
        ears.close();
    }

    #[test]
    fn a_key_that_macos_lets_nobody_hear_makes_a_shortcut_of_it_too() {
        let (ears, mut takeovers) = that_wait();
        let just_now: fn(CGEventType) -> f64 = |kind| if kind == CGEventType::KeyDown { 0.0 } else { NEVER };
        hold(&ears, CGEventFlags::MaskControl);
        assert_eq!(comes(&mut takeovers, 100), Some(Takeover::Held(Twice::Down)));
        ears.ago.set(just_now);
        hold(&ears, CGEventFlags(0));
        assert_eq!(takeovers.try_recv(), Ok(Takeover::Held(Twice::Lost)));
        ears.close();
        let (ears, mut takeovers) = that_wait();
        ears.ago.set(just_now);
        hold(&ears, CGEventFlags::MaskControl);
        assert_eq!(comes(&mut takeovers, 6), None, "before anybody hears of it");
        hold(&ears, CGEventFlags(0));
        assert!(takeovers.try_recv().is_err());
        ears.close();
    }

    #[test]
    fn who_lets_go_while_the_tap_is_off_is_told_of_too() {
        let (ears, mut takeovers) = that_wait();
        let is_off = |down: fn() -> u64| {
            ears.down.set(down);
            ears.hear(CGEventType::TapDisabledByTimeout, &key(59));
        };
        hold(&ears, CGEventFlags::MaskControl);
        assert_eq!(comes(&mut takeovers, 100), Some(Takeover::Held(Twice::Down)));
        is_off(|| CGEventFlags::MaskControl.0);
        assert_eq!(comes(&mut takeovers, 6), None, "they still hold it");
        is_off(|| 0);
        assert_eq!(takeovers.try_recv(), Ok(Takeover::Held(Twice::Up)));
        ears.close();
    }

    /// Dardo can hold it for a click of its own, and nobody has heard who it was.
    #[test]
    fn what_goes_down_while_the_tap_is_off_opens_no_microphone() {
        let (ears, mut takeovers) = that_wait();
        ears.down.set(|| CGEventFlags::MaskControl.0);
        ears.hear(CGEventType::TapDisabledByTimeout, &key(59));
        assert_eq!(comes(&mut takeovers, 6), None);
        // From now on it is heard again.
        hold(&ears, CGEventFlags::MaskControl);
        assert_eq!(comes(&mut takeovers, 100), Some(Takeover::Held(Twice::Down)));
        ears.close();
    }

    #[test]
    fn what_came_with_control_where_keys_are_kept_is_known_later() {
        for ends in [Twice::Lost, Twice::Up] {
            let (ears, mut takeovers) = that_wait();
            let talks = |takeovers: &mut _| {
                ears.count.set(|| 7);
                ears.are_kept.set(|| true);
                hold(&ears, CGEventFlags::MaskControl);
                assert_eq!(comes(takeovers, 100), Some(Takeover::Held(Twice::Down)));
                assert_eq!(comes(takeovers, 6), None);
                // ⌃C has ended what asked for the password.
                ears.are_kept.set(|| false);
                hold(&ears, CGEventFlags(0));
            };
            talks(&mut takeovers);
            assert!(takeovers.try_recv().is_err(), "nobody knows it yet");
            if ends == Twice::Lost {
                ears.count.set(|| 8);
            }
            assert_eq!(comes(&mut takeovers, 100), Some(Takeover::Held(ends)));
            // They hold it again at once.
            talks(&mut takeovers);
            hold(&ears, CGEventFlags::MaskControl);
            assert_eq!(takeovers.try_recv(), Ok(Takeover::Held(Twice::Up)));
            assert_eq!(comes(&mut takeovers, 100), Some(Takeover::Held(Twice::Down)));
            ears.close();
        }
    }

    #[test]
    fn modifiers_alone_are_told_of_once_they_have_been_down_for_a_moment() {
        let (told, mut takeovers) = unbounded_channel();
        let ears = Ears::new(Arc::default(), Brake::default(), Touched::default(), told);
        ears.add_timer(&CFRunLoop::current().unwrap()).unwrap();
        let both = CGEventFlags(CGEventFlags::MaskAlternate.0 | CGEventFlags::MaskCommand.0);
        ears.heeded.talk.store(both.0, Ordering::Relaxed);
        let hold = |flags: CGEventFlags| {
            let modifier = key(55);
            CGEvent::set_flags(Some(&modifier), flags);
            ears.hear(CGEventType::FlagsChanged, &modifier);
        };
        for _ in 0..2 {
            hold(both);
            assert!(takeovers.try_recv().is_err(), "a shortcut may begin like that");
            let told = (0..100).find_map(|_| {
                // SAFETY: a name of the system, there for as long as the program
                // runs.
                CFRunLoop::run_in_mode(unsafe { kCFRunLoopDefaultMode }, A_MOMENT / 3.0, false);
                takeovers.try_recv().ok()
            });
            assert_eq!(told, Some(Takeover::Modifiers(Twice::Down)));
            hold(CGEventFlags(0));
            assert_eq!(takeovers.try_recv(), Ok(Takeover::Modifiers(Twice::Up)));
        }
        ears.close();
    }
}
