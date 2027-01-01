//! Control held once, as this Mac tells of it, and all that begins with the same key. No app gets
//! what it presses.
//!
//! `DARDO_MAC=1 cargo test -p dardo-hands --test control`
//!
//! It needs the permissions of the app, for the terminal that runs it.

#[cfg(target_os = "macos")]
mod window;

#[cfg(not(target_os = "macos"))]
fn main() {}

#[cfg(target_os = "macos")]
fn main() {
    if std::env::args().any(|arg| arg == window::ARGUMENT) {
        window::show();
    } else {
        dardo_system::testing::on_this_mac("it holds Control and presses keys", control::try_all);
    }
}

#[cfg(target_os = "macos")]
mod control {
    use std::collections::BTreeSet;
    use std::ffi::c_void;
    use std::ptr::{NonNull, null_mut};
    use std::sync::{Arc, mpsc};
    use std::thread::{sleep, spawn};
    use std::time::{Duration, Instant};

    use dardo_hands::testing::real_runner;
    use dardo_hands::{Action, Brake, Layout, Order, Scope, Takeover, Tap, Target, Touched, Twice};
    use dardo_protocol::Mode;
    use dardo_system::{Desk, EVENT_TAG, Mac};
    use objc2::MainThreadMarker;
    use objc2_app_kit::NSApplication;
    use objc2_core_foundation::{CFMachPort, CFRetained, CFRunLoop, CGPoint, kCFRunLoopCommonModes};
    use objc2_core_graphics::{
        CGEvent, CGEventField, CGEventFlags, CGEventSource, CGEventSourceStateID, CGEventTapLocation,
        CGEventTapOptions, CGEventTapPlacement, CGEventTapProxy, CGEventType, CGMouseButton, CGScrollEventUnit,
    };
    use tokio::sync::mpsc::UnboundedReceiver;

    use crate::window::Window;

    /// What the events of this test say of who sent them.
    const OURS: i64 = 0x7E57;
    /// What an event says while no modifier is down, and while the one on the left or on the right is.
    const NONE: u64 = 0x100;
    const LEFT: u64 = CGEventFlags::MaskControl.0 | 0x101;
    const RIGHT: u64 = CGEventFlags::MaskControl.0 | 0x2100;
    const CAPS_LOCK: u64 = CGEventFlags::MaskAlphaShift.0;
    const OPTION: u64 = CGEventFlags::MaskAlternate.0 | 0x20;
    /// Of an arrow.
    const ARROW: u64 = CGEventFlags::MaskSecondaryFn.0 | CGEventFlags::MaskNumericPad.0;

    /// What a hand does.
    #[derive(Debug, Clone, Copy)]
    enum Does {
        /// A modifier goes down or up, and these are down now.
        Holds(u16, u64),
        /// Another key.
        Presses(u16, u64),
        Clicks,
        /// The wheel of a mouse, by a line.
        Turns,
        /// Fingers on a trackpad, by so many points.
        Scrolls(i32),
        /// The page runs on after them.
        RunsOn,
        Moves,
        /// For so many milliseconds.
        Rests(u64),
    }
    use Does::{Clicks, Holds, Moves, Presses, Rests, RunsOn, Scrolls, Turns};

    const HOLDS: Does = Holds(59, LEFT);
    const LETS_GO: Does = Holds(59, NONE);
    /// Between the modifier and the key of a shortcut, and between two events of a hand.
    const SOON: Does = Rests(100);
    /// Somebody talks, or thinks about which key it was.
    const A_WHILE: Does = Rests(900);

    const TALKS: [Takeover; 2] = [Takeover::Held(Twice::Down), Takeover::Held(Twice::Up)];
    const LOST: [Takeover; 2] = [Takeover::Held(Twice::Down), Takeover::Held(Twice::Lost)];

    impl Does {
        fn act(self, at: CGPoint) {
            let key = |code, is_down| CGEvent::new_keyboard_event(None, code, is_down);
            let mouse = |kind| CGEvent::new_mouse_event(None, kind, at, CGMouseButton::Left);
            let wheel = |unit, by| CGEvent::new_scroll_wheel_event2(None, unit, 1, by, 0, 0);
            match self {
                Holds(code, down) => {
                    let event = key(code, true);
                    CGEvent::set_type(event.as_deref(), CGEventType::FlagsChanged);
                    post(event, down);
                }
                Presses(code, down) => {
                    post(key(code, true), down);
                    post(key(code, false), down);
                }
                Clicks => {
                    post(mouse(CGEventType::LeftMouseDown), LEFT);
                    post(mouse(CGEventType::LeftMouseUp), LEFT);
                }
                Turns => post(wheel(CGScrollEventUnit::Line, 1), LEFT),
                Scrolls(points) => post(wheel(CGScrollEventUnit::Pixel, points), LEFT),
                RunsOn => {
                    let event = wheel(CGScrollEventUnit::Pixel, 40);
                    let field = CGEventField::ScrollWheelEventMomentumPhase;
                    CGEvent::set_integer_value_field(event.as_deref(), field, 2);
                    post(event, LEFT);
                }
                Moves => post(mouse(CGEventType::MouseMoved), LEFT),
                Rests(millis) => sleep(Duration::from_millis(millis)),
            }
        }
    }

    /// As a keyboard or a mouse sends it.
    fn post(event: Option<CFRetained<CGEvent>>, flags: u64) {
        let event = event.expect("an event");
        CGEvent::set_flags(Some(&event), CGEventFlags(flags));
        CGEvent::set_integer_value_field(Some(&event), CGEventField::EventSourceUserData, OURS);
        CGEvent::post(CGEventTapLocation::HIDEventTap, Some(&event));
    }

    struct World {
        heard: UnboundedReceiver<Takeover>,
        at: CGPoint,
        _tap: Tap,
    }

    impl World {
        fn new() -> World {
            let (tap, heard) = Tap::start(Brake::default(), Touched::default()).unwrap();
            let at = Mac.pointer();
            World {
                heard,
                at: CGPoint { x: at.x, y: at.y },
                _tap: tap,
            }
        }

        fn does(&self, all: &[Does]) {
            all.iter().for_each(|one| one.act(self.at));
        }

        /// What it has told since the last time.
        fn told(&mut self) -> Vec<Takeover> {
            std::iter::from_fn(|| self.heard.try_recv().ok()).collect()
        }

        /// What comes of these. In the end no key is down.
        fn comes(&mut self, what: &str, all: &[Does], comes: &[Takeover]) {
            self.does(all);
            self.does(&[LETS_GO, SOON]);
            let told = self.told();
            println!("  {what}: {told:?}");
            assert_eq!(told, comes, "{what}: {all:?}");
        }
    }

    pub fn try_all() {
        let main = MainThreadMarker::new().unwrap();
        // AppKit says nothing of the windows to a program that is no app.
        NSApplication::sharedApplication(main);
        nobody_gets_ours();
        let desk: &dyn Desk = &Mac;
        let ids = || -> BTreeSet<u32> { desk.windows().iter().map(|window| window.id).collect() };
        let (before, front) = (ids(), desk.front());
        let mut world = World::new();
        it_is_told_in_a_moment(&mut world);
        whoever_talks_is_told_of(&mut world);
        shortcuts_are_left_alone(&mut world);
        what_is_too_short_says_nothing(&mut world);
        the_second_time_is_what_it_was(&mut world);
        no_app_keeps_a_key_from_it(&mut world);
        // One of macOS may go meanwhile: before 26, the mark that the screen was recorded a moment ago.
        assert!(ids().is_subset(&before), "something has opened");
        assert_eq!(desk.front(), front, "all of it did nothing else");
        what_the_hands_press_ends_nothing(&mut world, main);
        println!("all of it works");
    }

    /// Behind the tap of the hands nothing is left of what this test presses.
    fn nobody_gets_ours() {
        unsafe extern "C-unwind" fn take(
            _: CGEventTapProxy,
            _: CGEventType,
            event: NonNull<CGEvent>,
            _: *mut c_void,
        ) -> *mut CGEvent {
            // SAFETY: the event is there for as long as this call.
            let said = CGEvent::integer_value_field(Some(unsafe { event.as_ref() }), CGEventField::EventSourceUserData);
            if said == OURS { null_mut() } else { event.as_ptr() }
        }
        let (started, start) = mpsc::channel();
        spawn(move || {
            // SAFETY: it keeps nothing, and stays until the program ends.
            let port = unsafe {
                CGEvent::tap_create(
                    CGEventTapLocation::AnnotatedSessionEventTap,
                    CGEventTapPlacement::HeadInsertEventTap,
                    CGEventTapOptions::Default,
                    u64::MAX,
                    Some(take),
                    null_mut(),
                )
            };
            let port = port.expect("macOS lets it");
            let source = CFMachPort::new_run_loop_source(None, Some(&port), 0);
            // SAFETY: a name of the system, there for as long as the program runs.
            CFRunLoop::current()
                .unwrap()
                .add_source(source.as_deref(), unsafe { kCFRunLoopCommonModes });
            CGEvent::tap_enable(&port, true);
            started.send(CGEvent::tap_is_enabled(&port)).unwrap();
            CFRunLoop::run();
        });
        assert!(start.recv().unwrap());
    }

    fn it_is_told_in_a_moment(world: &mut World) {
        let start = Instant::now();
        world.does(&[HOLDS]);
        let told = std::iter::repeat_with(|| {
            sleep(Duration::from_millis(5));
            world.told()
        });
        let told = told.take(400).find(|told| !told.is_empty());
        let took = start.elapsed();
        println!("  Control goes down, and {took:.0?} later: {told:?}");
        assert_eq!(told.as_deref(), Some(&TALKS[..1]));
        assert!(took >= Duration::from_millis(290) && took < Duration::from_millis(500));
        world.does(&[A_WHILE]);
        // What the tap asks when macOS had turned it off.
        let is_down = |by| CGEventSource::flags_state(by).0 & CGEventFlags::MaskControl.0 != 0;
        let (all, keyboard) = (
            CGEventSourceStateID::CombinedSessionState,
            CGEventSourceStateID::HIDSystemState,
        );
        assert!(is_down(all), "for the keyboard: {}", is_down(keyboard));
        world.comes("it goes up", &[], &TALKS[1..]);
        assert!(!is_down(all));
    }

    fn whoever_talks_is_told_of(world: &mut World) {
        let caps = |flags| flags | CAPS_LOCK;
        let mut talks = |what, all: &[Does]| world.comes(what, all, &TALKS);
        talks("on the right", &[Holds(62, RIGHT), A_WHILE]);
        talks(
            "both of them",
            &[HOLDS, SOON, Holds(62, LEFT | RIGHT), A_WHILE, Holds(62, LEFT)],
        );
        talks(
            "with Caps Lock on",
            &[Holds(57, caps(NONE)), Holds(59, caps(LEFT)), A_WHILE],
        );
        talks("a remapper says it once more", &[HOLDS, HOLDS, A_WHILE, HOLDS]);
        talks("the pointer moves", &[HOLDS, SOON, Moves, A_WHILE, Moves]);
        talks(
            "a finger rests on the trackpad",
            &[HOLDS, SOON, Scrolls(4), A_WHILE, Scrolls(-4)],
        );
        talks("a page runs on", &[HOLDS, SOON, RunsOn, A_WHILE, RunsOn]);
    }

    fn shortcuts_are_left_alone(world: &mut World) {
        let shortcuts: [(&str, &[Does]); 8] = [
            ("⌃C", &[Presses(8, LEFT)]),
            ("⌃X ⌃S", &[Presses(7, LEFT), SOON, Presses(1, LEFT)]),
            ("⌃→", &[Presses(124, LEFT | ARROW)]),
            ("⌃⇥", &[Presses(48, LEFT)]),
            ("⌃⌥, as VoiceOver", &[Holds(58, LEFT | OPTION)]),
            ("⌃ and a click", &[Clicks]),
            ("⌃ and the wheel", &[Turns]),
            ("⌃ and two fingers", &[Scrolls(8), Scrolls(8)]),
        ];
        for (what, keys) in shortcuts {
            world.comes(
                &format!("{what} at once"),
                &[&[HOLDS, SOON], keys, &[A_WHILE]].concat(),
                &[],
            );
            world.comes(
                &format!("{what} after a while"),
                &[&[HOLDS, A_WHILE], keys, &[SOON]].concat(),
                &LOST,
            );
        }
        world.comes("⌥⌃", &[Holds(58, OPTION), SOON, Holds(59, LEFT | OPTION), A_WHILE], &[]);
        // It stays down after it was tapped, until another key comes.
        world.comes("Sticky Keys", &[HOLDS, A_WHILE, A_WHILE, Presses(8, LEFT)], &LOST);
    }

    fn what_is_too_short_says_nothing(world: &mut World) {
        world.comes("a tap", &[HOLDS, SOON, LETS_GO, Rests(500)], &[]);
        world.comes("let go before a word", &[HOLDS, Rests(430)], &LOST);
    }

    fn the_second_time_is_what_it_was(world: &mut World) {
        let twice = [Takeover::Control(Twice::Down), Takeover::Control(Twice::Up)];
        world.comes("twice", &[HOLDS, SOON, LETS_GO, SOON, HOLDS, A_WHILE], &twice);
    }

    /// While somebody writes a password, macOS keeps the keys from whoever listens.
    fn no_app_keeps_a_key_from_it(world: &mut World) {
        #[link(name = "Carbon", kind = "framework")]
        unsafe extern "C" {
            safe fn EnableSecureEventInput() -> i32;
            safe fn DisableSecureEventInput() -> i32;
        }
        assert_eq!(EnableSecureEventInput(), 0);
        assert!(Mac.types_in_secret());
        let mut comes = |what, all: &[Does], comes: &[Takeover]| {
            world.does(all);
            // It is known a little later there.
            world.does(&[LETS_GO, A_WHILE]);
            let told = world.told();
            println!("  {what}: {told:?}");
            assert_eq!(told, comes, "{what}");
        };
        comes(
            "⌃C in a field for a password",
            &[HOLDS, A_WHILE, Presses(8, LEFT), SOON],
            &LOST,
        );
        comes("and somebody who talks there", &[HOLDS, A_WHILE], &TALKS);
        assert_eq!(DisableSecureEventInput(), 0);
    }

    /// They hold it to say the next thing while it is still at the last one.
    fn what_the_hands_press_ends_nothing(world: &mut World, main: MainThreadMarker) {
        const F18: u16 = 79;
        let (layout, _following) = Layout::follow(main);
        let desk: Arc<dyn Desk> = Arc::new(Mac);
        let mut runner = real_runner(desk.clone(), layout);
        let mut window = Window::open();
        let pid = window.pid();
        let is_there = || desk.windows().iter().any(|shown| shown.pid == pid) && desk.process(pid).is_some();
        assert!((0..50).any(|_| {
            sleep(Duration::from_millis(100));
            is_there()
        }));
        let app = Target {
            name: "the window of the test".into(),
            shared: desk.process(pid),
        };
        let scope = Scope {
            mode: Mode::Background,
            app: Some(app),
            own: false,
        };
        world.does(&[HOLDS, A_WHILE]);
        let order = Order::Act(Action::Press(vec!["escape"]));
        runner.run(&order, &scope, &Brake::default().ticket()).unwrap();
        assert_eq!(window.next(), "key \"\\u{1b}\" ", "without their Control");
        for is_down in [true, false] {
            let event = CGEvent::new_keyboard_event(None, F18, is_down).unwrap();
            CGEvent::set_flags(Some(&event), CGEventFlags(NONE));
            CGEvent::set_integer_value_field(Some(&event), CGEventField::EventSourceUserData, EVENT_TAG);
            CGEvent::post(CGEventTapLocation::HIDEventTap, Some(&event));
        }
        world.comes("the hands press keys", &[A_WHILE], &TALKS);
    }
}
