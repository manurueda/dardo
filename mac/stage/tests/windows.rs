//! The windows over the screen, as AppKit has them. None of them is ever
//! shown, so this runs anywhere.

#[cfg(not(target_os = "macos"))]
fn main() {}

#[cfg(target_os = "macos")]
mod appkit;

#[cfg(target_os = "macos")]
fn main() {
    windows::try_all();
}

#[cfg(target_os = "macos")]
mod windows {
    use std::collections::BTreeSet;
    use std::ptr::null_mut;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::time::{Duration, Instant};

    use dardo_language::Written;
    use dardo_lines::testing::line;
    use dardo_protocol::brain::{InkShape, PlanUpdated, StepWhy};
    use dardo_protocol::{Label, Payment};
    use dardo_stage::keys::{Cap, Keys};
    use dardo_stage::testing::{STRIP_HIGH, icon, to_do};
    use dardo_stage::{
        Choices, FirstSteps, Icon, Landing, Overlay, PayWords, Stage, Talk, TextSize, Touch, Waits, Way, WhatsNew,
    };
    use dardo_system::testing::FakeDesk;
    use dardo_system::{Display, EVENT_TAG, OVERLAY, OVERLAY_ID, OwnWindows, Point, Rect};
    use objc2::rc::{Retained, autoreleasepool};
    use objc2::runtime::AnyObject;
    use objc2::{MainThreadMarker, msg_send};
    use objc2_app_kit::{
        NSAccessibility, NSAccessibilityElement, NSAccessibilityStaticTextRole, NSApplication, NSButton, NSCell,
        NSCursor, NSEvent, NSEventModifierFlags, NSEventType, NSFont, NSFontAttributeName, NSTextView,
        NSTrackingAreaOptions, NSView, NSWindow, NSWindowSharingType,
    };
    use objc2_core_foundation::CGPoint;
    use objc2_core_graphics::{CGEvent, CGEventField};
    use objc2_foundation::{NSArray, NSNumber, NSPoint, NSRange, NSRect, NSString, ns_string};
    use objc2_quartz_core::{CAGradientLayer, CALayer};
    use tokio::sync::mpsc::{UnboundedReceiver, unbounded_channel};

    use crate::appkit::{parts_of, text_in, windows, words};

    const MAIN: Display = Display {
        id: 1,
        area: Rect::new(0.0, 0.0, 1512.0, 982.0),
        scale: 2.0,
    };
    const LEFT: Display = Display {
        id: 2,
        area: Rect::new(-1920.0, 100.0, 1920.0, 1080.0),
        scale: 1.0,
    };
    const ABOVE: Display = Display {
        id: 3,
        area: Rect::new(200.0, -1440.0, 2560.0, 1440.0),
        scale: 2.0,
    };
    /// A place on the main display with nothing to press.
    const AWAY: Point = Point::new(700.0, 500.0);
    /// The bar of a long request on the main display.
    const BAR: Rect = Rect::new(1116.0, 40.0, 380.0, STRIP_HIGH);

    /// The list that hangs from it, so high.
    const fn hangs(high: f64) -> Rect {
        Rect::new(BAR.x, BAR.y + BAR.h + 12.0, BAR.w, high)
    }

    // Over the menu bar, and one over the other.
    const DRAWINGS: isize = 997;
    const LIST: isize = 998;
    const ANSWER: isize = 999;
    const COMPANION: isize = 1000;
    const CATCHER: isize = 1001;

    pub fn try_all() {
        let marker = MainThreadMarker::new().unwrap();
        NSApplication::sharedApplication(marker);
        for (name, test) in TESTS {
            autoreleasepool(|_| test(marker));
            assert_eq!(windows(marker).len(), 0, "{name}: all of it goes with the overlay");
            println!("{name} ... ok");
        }
    }

    type Test = fn(MainThreadMarker);

    const TESTS: [(&str, Test); 76] = [
        ("each display has its own window", each_display_has_its_own_window),
        (
            "a full-screen window has no picture",
            a_full_screen_window_has_no_picture,
        ),
        ("nothing to show, no window", nothing_to_show_no_window),
        (
            "the companion comes when it is called",
            the_companion_comes_when_it_is_called,
        ),
        ("the displays wake up", the_displays_wake_up),
        (
            "an answer stays when its display goes",
            an_answer_stays_when_its_display_goes,
        ),
        ("an answer has its corner", an_answer_has_its_corner),
        ("an answer begins beside its sign", an_answer_begins_beside_its_sign),
        ("an answer hides no words", an_answer_hides_no_words),
        ("a long answer dissolves", a_long_answer_dissolves),
        ("a cap at an edge is whole", a_cap_at_an_edge_is_whole),
        ("a line under what matters", a_line_under_what_matters),
        ("the size of what is read", the_size_of_what_is_read),
        ("what fits has no bar", what_fits_has_no_bar),
        (
            "a large answer fits on a small display",
            a_large_answer_fits_on_a_small_display,
        ),
        ("pictures of the screen", pictures_of_the_screen),
        ("the agent hears of none of them", the_agent_hears_of_none_of_them),
        ("a yes comes only from the user", a_yes_comes_only_from_the_user),
        ("the agent clicks through", the_agent_clicks_through),
        (
            "the card of a payment takes its clicks",
            the_card_of_a_payment_takes_its_clicks,
        ),
        ("a click takes a drawing away", a_click_takes_a_drawing_away),
        ("a button has the arrow", a_button_has_the_arrow),
        ("buttons come with the pointer", buttons_come_with_the_pointer),
        ("buttons hide no words", buttons_hide_no_words),
        ("what the user does with an answer", what_the_user_does_with_an_answer),
        ("the agent takes its answer away", the_agent_takes_its_answer_away),
        (
            "what did not work is there to be read",
            what_did_not_work_is_there_to_be_read,
        ),
        (
            "each thing that did not work has a card",
            each_thing_that_did_not_work_has_a_card,
        ),
        ("the buttons make their card wider", the_buttons_make_their_card_wider),
        ("what is read waits for the pointer", what_is_read_waits_for_the_pointer),
        ("what VoiceOver finds", what_voice_over_finds),
        ("what VoiceOver finds on a card", what_voice_over_finds_on_a_card),
        ("whoever is signed out has a button", whoever_is_signed_out_has_a_button),
        ("a list has its corner", a_list_has_its_corner),
        ("an answer goes below the list", an_answer_goes_below_the_list),
        ("a copy of the screen is seen", a_copy_of_the_screen_is_seen),
        ("a list makes room for the agent", a_list_makes_room_for_the_agent),
        ("the bar makes room for the agent", the_bar_makes_room_for_the_agent),
        (
            "a list comes out from under the bar",
            a_list_comes_out_from_under_the_bar,
        ),
        ("a press on the bar opens its list", a_press_on_the_bar_opens_its_list),
        (
            "a pointer that rests on the bar opens its list",
            a_pointer_that_rests_on_the_bar_opens_its_list,
        ),
        (
            "the bar minds a pointer that comes or leaves",
            the_bar_minds_a_pointer_that_comes_or_leaves,
        ),
        (
            "without motion a list is there or not",
            without_motion_a_list_is_there_or_not,
        ),
        ("a list grows softly", a_list_grows_softly),
        ("the user closes the list", the_user_closes_the_list),
        ("what waits is a line", what_waits_is_a_line),
        ("the user hides what waits", the_user_hides_what_waits),
        ("what is new is in the middle", what_is_new_is_in_the_middle),
        (
            "what somebody does first is a list in the corner",
            what_somebody_does_first_is_a_list_in_the_corner,
        ),
        (
            "the pointer that lay there does not hold what is new",
            the_pointer_that_lay_there_does_not_hold_what_is_new,
        ),
        ("what VoiceOver finds in a list", what_voice_over_finds_in_a_list),
        ("a long list fits on its display", a_long_list_fits_on_its_display),
        ("a list costs nothing at rest", a_list_costs_nothing_at_rest),
        (
            "what they have to do has the corner",
            what_they_have_to_do_has_the_corner,
        ),
        (
            "what they have to do goes below the steps",
            what_they_have_to_do_goes_below_the_steps,
        ),
        (
            "the user closes what they have to do",
            the_user_closes_what_they_have_to_do,
        ),
        ("what does not fit is counted", what_does_not_fit_is_counted),
        (
            "what is small is in the other corner",
            what_is_small_is_in_the_other_corner,
        ),
        (
            "a click of the user opens what is small",
            a_click_of_the_user_opens_what_is_small,
        ),
        ("the user hides what is small", the_user_hides_what_is_small),
        ("what is small makes room", what_is_small_makes_room),
        ("what is small is over no film", what_is_small_is_over_no_film),
        (
            "what is small does not come up under the pointer",
            what_is_small_does_not_come_up_under_the_pointer,
        ),
        (
            "what is small costs nothing at rest",
            what_is_small_costs_nothing_at_rest,
        ),
        (
            "what begins by itself is seen for a moment",
            what_begins_by_itself_is_seen_for_a_moment,
        ),
        (
            "what it has kept is seen for a moment",
            what_it_has_kept_is_seen_for_a_moment,
        ),
        (
            "a press on what it has kept opens it",
            a_press_on_what_it_has_kept_opens_it,
        ),
        (
            "what it has found is where the bar is",
            what_it_has_found_is_where_the_bar_is,
        ),
        (
            "what is over waits until they put it away",
            what_is_over_waits_until_they_put_it_away,
        ),
        (
            "the user opens what it has found or closes it",
            the_user_opens_what_it_has_found_or_closes_it,
        ),
        (
            "what it has found goes below the lists",
            what_it_has_found_goes_below_the_lists,
        ),
        (
            "what it has found makes room for the agent",
            what_it_has_found_makes_room_for_the_agent,
        ),
        (
            "what it has found waits for the pointer",
            what_it_has_found_waits_for_the_pointer,
        ),
        (
            "what it asks about their data hangs from the arrow",
            what_it_asks_about_their_data_hangs_from_the_arrow,
        ),
        (
            "only they can answer what it asks about their data",
            only_they_can_answer_what_it_asks_about_their_data,
        ),
        (
            "what it asks about their data makes room for all else",
            what_it_asks_about_their_data_makes_room_for_all_else,
        ),
    ];

    struct World {
        marker: MainThreadMarker,
        desk: Arc<FakeDesk>,
        stage: Stage,
        overlay: Overlay,
        own: OwnWindows,
        touches: UnboundedReceiver<Touch>,
        posting: Arc<AtomicBool>,
        start: Instant,
    }

    impl World {
        fn new(marker: MainThreadMarker) -> World {
            World::with(marker, false)
        }

        /// `is_still`: the user wants no motion.
        fn with(marker: MainThreadMarker, is_still: bool) -> World {
            // A click counts by the clock of the Mac: by then the user had
            // time to read what came up at the start.
            let start = Instant::now() - Duration::from_secs(1);
            let desk = Arc::new(FakeDesk::new());
            desk.have_displays(&[MAIN, LEFT, ABOVE]);
            let (stage, scenes) = Stage::new(Choices::default(), start);
            let own = OwnWindows::default();
            let (touch, touches) = unbounded_channel();
            let posting = Arc::new(AtomicBool::new(false));
            let is_posting = {
                let posting = posting.clone();
                Arc::new(move || posting.load(Ordering::Relaxed))
            };
            let overlay = Overlay::unseen(marker, desk.clone(), scenes, own.clone(), touch, is_posting, is_still);
            World {
                marker,
                desk,
                stage,
                overlay,
                own,
                touches,
                posting,
                start,
            }
        }

        /// So long after the start, with the pointer there. Gives back when it
        /// wants the next one.
        fn frame(&self, pointer: Point, ms: u64) -> Option<Instant> {
            self.moved(pointer, false, ms)
        }

        /// By Dardo itself, or by the user.
        fn moved(&self, pointer: Point, is_posted: bool, ms: u64) -> Option<Instant> {
            self.desk.point(pointer);
            self.overlay.moved(is_posted);
            autoreleasepool(|_| self.overlay.frame(self.start + Duration::from_millis(ms)))
        }

        fn draw(&mut self, text: &str, on: Display) {
            self.draw_at(text, on, 0);
        }

        fn draw_at(&mut self, text: &str, on: Display, ms: u64) {
            let picture = on.picture_of(on.area, on.area.w as u32);
            let landing = Landing::find(&*self.desk, &line(text), Some(picture), None, None, |_| Vec::new());
            let now = self.start + Duration::from_millis(ms);
            self.stage.draw(landing, now).unwrap();
        }

        /// With these buttons, the likelier one first.
        fn failed(&mut self, what: &str, ways: &[&str]) {
            let way = |says: &&str| Way {
                says: (*says).into(),
                icon: Icon::GoesOn,
                press: Touch::GoesOn(format!("Do it: {says}")),
            };
            let landing = Landing::of_failure(&*self.desk, what, ways.iter().map(way).collect());
            self.stage.draw(landing, self.start).unwrap();
        }

        fn plan(&mut self, steps: &[&str], done: usize, ms: u64) {
            self.stage
                .plan(&to_do(steps, done), self.start + Duration::from_millis(ms));
        }

        /// The user has all of this to do now.
        fn has_to_do(&mut self, all: &[&str], ms: u64) {
            let all: Vec<String> = all.iter().map(|&one| one.to_owned()).collect();
            self.stage.to_do(&all, self.start + Duration::from_millis(ms));
        }

        fn label(&mut self, label: Label, ms: u64) {
            self.stage.label(label, self.start + Duration::from_millis(ms));
        }

        /// What goes on by itself does.
        fn finds(&mut self, what: &str, ms: u64) {
            self.stage.found(
                what,
                what,
                Some("Messages"),
                true,
                self.start + Duration::from_millis(ms),
            );
        }

        /// It does there what the user did.
        fn touched(&mut self, touch: &Touch, ms: u64) {
            self.stage.touched(touch, self.start + Duration::from_millis(ms));
        }

        /// But for the bar of a long request, which is at the level of the lists and none
        /// of them.
        fn windows_at(&self, level: isize) -> Vec<Retained<NSWindow>> {
            let mut windows = windows(self.marker);
            windows.retain(|window| window.level() == level && !is_bar(window));
            windows
        }

        fn bar_window(&self) -> Option<Retained<NSWindow>> {
            windows(self.marker).into_iter().find(|window| is_bar(window))
        }

        /// Where that is once it has come.
        fn bar(&self) -> Option<Rect> {
            self.bar_window().map(|bar| comes_down_to(&bar))
        }

        /// The same of what goes on by itself and has found something. It has something to press as well, and is
        /// under the cards.
        fn found(&self) -> Option<Rect> {
            self.small_window().map(|found| comes_down_to(&found))
        }

        fn window_at(&self, level: isize) -> Retained<NSWindow> {
            let mut windows = self.windows_at(level);
            assert_eq!(windows.len(), 1, "at {level}");
            windows.remove(0)
        }

        /// What VoiceOver finds in the window at that level.
        fn parts(&self, level: isize) -> Vec<Retained<NSAccessibilityElement>> {
            parts_of(&*self.window_at(level).contentView().unwrap())
        }

        /// The middle of a button of the pill.
        fn button(&self, says: &str) -> Point {
            let buttons = self
                .parts(COMPANION)
                .iter()
                .flat_map(|part| parts_of(&**part))
                .collect::<Vec<_>>();
            let button = buttons.iter().find(|button| words(button) == says);
            let area = button.unwrap_or_else(|| panic!("no {says}")).accessibilityFrame();
            let middle = area.origin.y + area.size.height / 2.0;
            Point::new(area.origin.x + area.size.width / 2.0, MAIN.area.h - middle)
        }

        /// Where the answer is, from the top left corner of the main display.
        fn answer(&self) -> Rect {
            area_of(&self.window_at(ANSWER), MAIN)
        }

        /// Where the list is. Its shadow is in its window too.
        fn list(&self) -> Rect {
            self.list_on(MAIN)
        }

        /// Where one sees its card. The window has room for what it was before.
        fn card(&self) -> Rect {
            autoreleasepool(|_| {
                let window = self.window_at(LIST);
                let card = window.contentView().unwrap().subviews().objectAtIndex(0).frame();
                let around = area_of(&window, MAIN);
                Rect::new(
                    around.x + card.origin.x,
                    around.y + card.origin.y,
                    card.size.width,
                    card.size.height,
                )
            })
        }

        /// Whether what is on its card ends where that does.
        fn has_edge(&self) -> bool {
            autoreleasepool(|_| {
                let around = self.window_at(LIST).contentView().unwrap();
                around.subviews().objectAtIndex(0).clipsToBounds()
            })
        }

        /// Of more than one, the highest first.
        fn lists(&self) -> Vec<Rect> {
            let windows = self.windows_at(LIST).into_iter();
            let mut lists: Vec<Rect> = windows.map(|window| area_of(&window, MAIN).grown(-60.0)).collect();
            lists.sort_by(|this, that| this.y.total_cmp(&that.y));
            lists
        }

        /// What is small in a corner, also while nobody sees it: of the windows under
        /// the cards the one with something to press.
        fn small_window(&self) -> Option<Retained<NSWindow>> {
            // Whoever has a view keeps its window.
            autoreleasepool(|_| {
                let mut windows = self.windows_at(DRAWINGS).into_iter();
                windows.find(|window| !buttons(&window.contentView().unwrap()).is_empty())
            })
        }

        /// Where one sees that. `None`: one does not.
        fn small(&self) -> Option<Rect> {
            let seen = self.small_window().filter(|window| window.alphaValue() > 0.0);
            seen.map(|window| area_of(&window, MAIN).grown(-60.0))
        }

        /// The same where that is the main display.
        fn list_on(&self, main: Display) -> Rect {
            area_of(&self.window_at(LIST), main).grown(-60.0)
        }

        fn touch(&mut self) -> Option<Touch> {
            self.touches.try_recv().ok()
        }

        /// In the window that takes the user's clicks. AppKit gives none to
        /// one that is not shown, so what is in it gets them.
        fn click(&self, at: Point) {
            autoreleasepool(|_| {
                let catcher = self.window_at(CATCHER);
                let view = catcher.contentView().unwrap();
                view.mouseDown(&click(&catcher, NSEventType::LeftMouseDown, at));
                view.mouseUp(&click(&catcher, NSEventType::LeftMouseUp, at));
            });
        }
    }

    /// What VoiceOver calls the card of a list. The bar has none.
    const CARDS: [&str; 3] = ["Dardo's list", "My list", "Mi lista"];

    fn is_bar(window: &NSWindow) -> bool {
        // Whoever has a view keeps its window.
        let is_list = || {
            autoreleasepool(|_| {
                let card = window.contentView().unwrap().subviews().objectAtIndex(0);
                let says = card.accessibilityLabel().map(|says| says.to_string());
                says.is_some_and(|says| CARDS.contains(&&*says))
            })
        };
        window.level() == LIST && !is_list()
    }

    fn click(window: &NSWindow, kind: NSEventType, at: Point) -> Retained<NSEvent> {
        let place = window.convertPointFromScreen(NSPoint::new(at.x, MAIN.area.h - at.y));
        let event = NSEvent::mouseEventWithType_location_modifierFlags_timestamp_windowNumber_context_eventNumber_clickCount_pressure(
            kind,
            place,
            NSEventModifierFlags::empty(),
            0.0,
            window.windowNumber(),
            None,
            0,
            1,
            1.0,
        );
        event.unwrap()
    }

    /// With cmd held, but for Esc.
    fn key(code: u16, letter: &str, is_posted: bool) -> Retained<NSEvent> {
        let flags = if code == 53 {
            NSEventModifierFlags::empty()
        } else {
            NSEventModifierFlags::Command
        };
        let letter = NSString::from_str(letter);
        let event = NSEvent::keyEventWithType_location_modifierFlags_timestamp_windowNumber_context_characters_charactersIgnoringModifiers_isARepeat_keyCode(
            NSEventType::KeyDown,
            NSPoint::ZERO,
            flags,
            0.0,
            0,
            None,
            &letter,
            &letter,
            false,
            code,
        );
        let event = event.unwrap();
        if is_posted {
            posted(&event.CGEvent().unwrap())
        } else {
            event
        }
    }

    /// The same by the agent.
    fn posted(event: &CGEvent) -> Retained<NSEvent> {
        CGEvent::set_integer_value_field(Some(event), CGEventField::EventSourceUserData, EVENT_TAG);
        NSEvent::eventWithCGEvent(event).unwrap()
    }

    /// At the same place in the window. When AppKit makes an event of another, a
    /// window that is new stands in the corner of the screen on macOS 26.
    fn posted_click(click: &NSEvent) -> Retained<NSEvent> {
        let event = click.CGEvent().unwrap();
        let (asked, told) = (click.locationInWindow(), posted(&event).locationInWindow());
        if told != asked {
            let at = CGEvent::location(Some(&event));
            let at = CGPoint::new(at.x + asked.x - told.x, at.y - asked.y + told.y);
            CGEvent::set_location(Some(&event), at);
        }
        posted(&event)
    }

    fn frame_of(window: &NSWindow) -> [f64; 4] {
        let area = window.frame();
        [area.origin.x, area.origin.y, area.size.width, area.size.height]
    }

    /// From the top left corner of the main display.
    fn area_of(window: &NSWindow, main: Display) -> Rect {
        let [x, y, w, h] = frame_of(window);
        Rect::new(x, main.area.h - y - h, w, h)
    }

    /// The place of what comes from above. Its shadow is in its window too, and above it as much
    /// room as it is high.
    fn comes_down_to(window: &NSWindow) -> Rect {
        let area = area_of(window, MAIN).grown(-60.0);
        let high = area.h / 2.0;
        Rect::new(area.x, area.y + high, area.w, high)
    }

    fn numbers(windows: &[Retained<NSWindow>]) -> BTreeSet<u32> {
        windows.iter().map(|window| window.windowNumber() as u32).collect()
    }

    fn each_display_has_its_own_window(marker: MainThreadMarker) {
        let mut world = World::new(marker);
        for display in [MAIN, LEFT, ABOVE] {
            world.draw("box 100 100 200 80", display);
        }
        world.frame(AWAY, 700);
        let drawings = world.windows_at(DRAWINGS);
        let frames: Vec<_> = drawings.iter().map(|window| frame_of(window)).collect();
        assert_eq!(
            frames,
            [
                [0.0, 0.0, 1512.0, 982.0],
                [-1920.0, -198.0, 1920.0, 1080.0],
                [200.0, 982.0, 2560.0, 1440.0],
            ]
        );
        let companion = world.window_at(COMPANION);
        assert_eq!(frame_of(&companion), frames[0], "where the pointer is");
        let windows: Vec<_> = drawings.iter().cloned().chain([companion]).collect();
        for window in &windows {
            assert!(window.ignoresMouseEvents() && !window.canBecomeKeyWindow() && !window.canBecomeMainWindow());
        }

        drop((windows, drawings));
        for ms in 0..200 {
            world.frame(Point::new(-500.0, 500.0), 800 + 16 * ms);
        }
        assert_eq!(
            frame_of(&world.window_at(COMPANION)),
            frames[1],
            "it goes with the pointer"
        );
    }

    /// Clicks fall through it, and it goes by itself.
    fn a_copy_of_the_screen_is_seen(marker: MainThreadMarker) {
        let mut world = World::new(marker);
        // Pictures that are there, and where one sees each.
        let seen = |world: &World| {
            let mut pictures = Vec::new();
            for window in world.windows_at(DRAWINGS) {
                assert!(window.ignoresMouseEvents() && !window.canBecomeKeyWindow());
                assert_eq!(window.alphaValue(), 1.0);
                window.display();
                pictures_in(&window.contentView().unwrap().layer().unwrap(), &mut pictures);
            }
            pictures
        };
        world.stage.copied(&icon(512), world.start);
        world.frame(AWAY, 700);
        assert_eq!(seen(&world), [[180.0, 180.0]], "of 256 points");
        world.stage.copied(&icon(128), world.start + Duration::from_millis(800));
        world.frame(AWAY, 1500);
        assert_eq!(seen(&world), [[64.0, 64.0]], "the newer one, as large as it is");
        world.frame(AWAY, 7000);
        assert_eq!(world.windows_at(DRAWINGS).len(), 0);
        world.stage.copied(b"no picture", world.start + Duration::from_secs(8));
        world.frame(AWAY, 9000);
        assert_eq!(world.windows_at(DRAWINGS).len(), 0, "nobody can read it");
    }

    /// One of the size of a display would take tens of megabytes.
    fn a_full_screen_window_has_no_picture(marker: MainThreadMarker) {
        let mut world = World::new(marker);
        world.draw("box 100 100 200 80 \"Search\"", MAIN);
        world.draw("card 400 400 \"Save it first.\"", MAIN);
        let look = Landing::of_look(&*world.desk, InkShape::Circle, MAIN.area, Duration::from_secs(5), None);
        world.stage.draw(look, world.start).unwrap();
        world.stage.label(Label::Working, world.start);
        world.stage.say("Opening the budget.", world.start);
        world.frame(AWAY, 700);
        let windows = [world.windows_at(DRAWINGS), world.windows_at(COMPANION)].concat();
        assert_eq!(windows.len(), 3);
        for window in windows {
            window.display();
            let view = window.contentView().unwrap();
            // SAFETY: the window holds the view that is around this one.
            let all = unsafe { view.superview() }.unwrap().layer().unwrap();
            let mut pictures = Vec::new();
            pictures_in(&all, &mut pictures);
            let is_of_words = |[wide, high]: &[f64; 2]| *wide < 450.0 && *high < 48.0;
            assert!(pictures.iter().all(is_of_words), "{pictures:?}");
        }
    }

    /// How large each picture is that a layer or one inside of it has.
    fn pictures_in(layer: &CALayer, found: &mut Vec<[f64; 2]>) {
        layer.displayIfNeeded();
        // SAFETY: it is only asked whether there is one.
        if unsafe { layer.contents() }.is_some() {
            let size = layer.bounds().size;
            found.push([size.width, size.height]);
        }
        // SAFETY: nobody changes them meanwhile.
        for inside in unsafe { layer.sublayers() }.iter().flatten() {
            pictures_in(&inside, found);
        }
    }

    fn nothing_to_show_no_window(marker: MainThreadMarker) {
        let mut world = World::new(marker);
        world.stage.choose(Choices {
            companion: false,
            ..Choices::default()
        });
        let count = || windows(marker).len();
        world.frame(AWAY, 0);
        assert_eq!(count(), 0);
        world.draw("box 100 100 200 80", MAIN);
        world.frame(AWAY, 700);
        assert_eq!(count(), 1);
        world.frame(AWAY, 10_000);
        assert_eq!(count(), 0, "it has faded");
        assert_eq!(world.own.drawings(), BTreeSet::new());
    }

    fn the_companion_comes_when_it_is_called(marker: MainThreadMarker) {
        let mut world = World::new(marker);
        let start = world.start;
        let at = |ms: u64| Some(start + Duration::from_millis(ms));
        let is_there = |world: &World| !world.windows_at(COMPANION).is_empty();
        world.frame(AWAY, 0);
        assert!(is_there(&world));
        world.stage.choose(Choices {
            companion: false,
            ..Choices::default()
        });
        assert_eq!(world.frame(AWAY, 1000), at(1180), "it fades");
        assert_eq!(world.frame(AWAY, 1180), None);
        assert!(!is_there(&world));
        assert_eq!(world.frame(Point::new(20.0, 20.0), 1200), None, "the pointer moves");

        world.label(Label::Working, 2000);
        world.frame(AWAY, 2000);
        assert!(is_there(&world), "it works");
        world.label(Label::Listening, 5000);
        for (ms, next) in [(5000, 5180), (5180, 6000), (6000, 6180)] {
            assert_eq!(world.frame(AWAY, ms), at(next), "after {ms} ms");
            assert!(is_there(&world));
        }
        assert_eq!(world.frame(AWAY, 6180), None);
        assert!(!is_there(&world));
    }

    fn the_displays_wake_up(marker: MainThreadMarker) {
        let mut world = World::new(marker);
        world.frame(AWAY, 0);
        world.desk.have_displays(&[]);
        world.overlay.looks_different();
        world.frame(AWAY, 10);
        assert_eq!(windows(marker).len(), 0, "a Mac that sleeps has none");
        world.stage.label(Label::Working, world.start);
        world.frame(AWAY, 20);
        world.desk.have_displays(&[MAIN]);
        world.frame(AWAY, 30);
        assert_eq!(world.windows_at(COMPANION).len(), 1, "also when nobody says so");
    }

    fn an_answer_stays_when_its_display_goes(marker: MainThreadMarker) {
        let mut world = World::new(marker);
        world.draw("answer 400 400 \"It is done.\"", LEFT);
        world.frame(AWAY, 700);
        assert!(frame_of(&world.window_at(ANSWER))[0] < 0.0);
        world.desk.have_displays(&[MAIN]);
        world.overlay.looks_different();
        world.frame(AWAY, 710);
        let [x, y, w, h] = frame_of(&world.window_at(ANSWER));
        assert!(x >= 0.0 && y >= 0.0 && x + w <= MAIN.area.w && y + h <= MAIN.area.h);
    }

    fn an_answer_has_its_corner(marker: MainThreadMarker) {
        let mut world = World::new(marker);
        let corner = |answer: Rect| (MAIN.area.w - answer.right(), answer.y);
        for (n, text) in [
            "\"It is done.\"",
            "320 180 \"It is **here**.\"",
            "900 700 \"And there.\"",
        ]
        .iter()
        .enumerate()
        {
            let ms = 100 * n as u64;
            world.draw_at(&format!("answer {text}"), MAIN, ms);
            world.frame(AWAY, ms);
            assert_eq!(world.windows_at(ANSWER).len(), 1, "one at a time");
            assert_eq!(corner(world.answer()), (16.0, 40.0), "{text}");
        }
        world.draw_at("answer 1400 60 \"This one.\"", MAIN, 400);
        world.frame(AWAY, 400);
        assert_eq!(world.answer().x, 16.0, "it does not hide what it is about");
    }

    fn an_answer_begins_beside_its_sign(marker: MainThreadMarker) {
        let seen = |words: &str| {
            autoreleasepool(|_| {
                let mut world = World::new(marker);
                world.draw(&format!("answer {words}"), MAIN);
                world.frame(AWAY, 700);
                let (area, card) = (world.answer(), world.window_at(ANSWER));
                let text = text_in(&card.contentView().unwrap()).unwrap();
                let close = button_of(&card, "Dismiss the answer (Esc)");
                let letters = letters_of(&text);
                let left = letters.iter().map(|ink| ink.x).fold(f64::MAX, f64::min);
                let right = letters.iter().map(|ink| ink.right()).fold(0.0, f64::max);
                // Its height, where its words begin and end, how far down the
                // first line is, and where the button is that closes it.
                let line = area.h - first_line(&text).center().y;
                (area.h, [left, right], line, [close.x - area.x, close.y - area.y])
            })
        };
        let near = |this: f64, that: f64| (this - that).abs() < 1.5;
        let (high, [left, _], line, close) = seen("\"It is **done**.\"");
        assert_eq!(
            (high, line, close),
            (48.0, 24.0, [356.0, 24.0]),
            "as a line of the list"
        );
        assert!(near(left, 44.0), "{left}");
        let (_, [left, _], line, _) = seen("\"## Today\\n- Lunch\\n\\nIt is all.\"");
        assert!(near(left, 44.0) && line == 24.0, "{left} {line}");
        let (high, [_, right], line, close) = seen("\"تم ذلك.\"");
        assert_eq!(
            (high, line, close),
            (48.0, 24.0, [24.0, 24.0]),
            "it begins at the right"
        );
        assert!(near(right, 380.0 - 44.0), "{right}");
        // These have no room there: what goes from side to side, what scrolls,
        // and what has a sign of its own.
        let long = format!("\"{}\"", "One more line of it. ".repeat(60));
        for words in [
            "\"```\\nls\\n```\"",
            "\"---\\nIt is.\"",
            &long,
            "\"It is.\" icon=star.fill",
        ] {
            let (_, [left, _], line, close) = seen(words);
            assert!(left < 34.0 && line > 37.0 + 12.0, "{words}: {left} {line}");
            assert_eq!(close, [356.0, 24.0]);
        }
    }

    fn an_answer_hides_no_words(marker: MainThreadMarker) {
        let label = "box 1100 60 100 40 \"Search\"";
        let answer = "answer \"It is **done**.\"";
        for [first, second] in [[label, answer], [answer, label]] {
            autoreleasepool(|_| {
                let mut world = World::new(marker);
                world.draw(first, MAIN);
                world.frame(AWAY, 0);
                world.draw(second, MAIN);
                world.frame(AWAY, 700);
                let answer = world.answer();
                let words = Rect::new(1210.0, 67.0, 80.0, 26.0);
                assert_eq!(answer.common(words), None, "{first} is there first");
                world.frame(AWAY, 900);
                assert_eq!(world.answer(), answer, "it stays there");
            });
        }
    }

    fn a_long_answer_dissolves(marker: MainThreadMarker) {
        let long = "One more line of it. ".repeat(60);
        for (words, is_long) in [("It is done.", false), (&long, true)] {
            autoreleasepool(|_| {
                let mut world = World::new(marker);
                world.draw(&format!("answer 400 400 \"{words}\""), MAIN);
                world.frame(AWAY, 700);
                let text = text_in(&world.window_at(ANSWER).contentView().unwrap()).unwrap();
                let scroll = text.enclosingScrollView().unwrap();
                // Whether it dissolves at its upper edge, and at its lower one.
                let ends = || {
                    let mask = scroll.layer().unwrap().mask().unwrap();
                    let places = mask.downcast::<CAGradientLayer>().unwrap().locations().unwrap();
                    let place = |n: usize| places.objectAtIndex(n).doubleValue();
                    [place(3) > 0.0, place(4) < 1.0]
                };
                assert_eq!(ends(), [false, is_long]);
                // As it was measured, also where bars take room from a text.
                let widths = [text.frame(), scroll.contentView().frame()].map(|area| area.size.width);
                assert_eq!(widths, if is_long { [380.0, 380.0] } else { [354.0, 354.0] });
                text.scrollRangeToVisible(NSRange::new(text.string().length(), 0));
                assert_eq!(ends(), [is_long, false]);
            });
        }
    }

    fn a_cap_at_an_edge_is_whole(marker: MainThreadMarker) {
        let mut world = World::new(marker);
        world.draw("answer \"`notes.md` has it.\"", MAIN);
        world.frame(AWAY, 700);
        let card = world.window_at(ANSWER);
        card.display();
        let text = text_in(&card.contentView().unwrap()).unwrap().layer().unwrap();
        text.displayIfNeeded();
        // SAFETY: nobody changes them meanwhile.
        for letters in unsafe { text.sublayers() }.iter().flatten() {
            let area = letters.frame();
            assert!(area.origin.x <= 13.0 && area.max().x >= 18.0 + 70.0, "{area:?}");
        }
    }

    fn a_line_under_what_matters(marker: MainThreadMarker) {
        let mut world = World::new(marker);
        let hours = "\\n- **10:00** Review of the budget".repeat(20);
        world.draw(&format!("answer \"## Today{hours}\""), MAIN);
        // How long each line is, on the sheet under the text, and whether the
        // next frame comes at once.
        let lines = |world: &World, ms: u64| -> (Vec<f64>, bool) {
            let next = world.frame(AWAY, ms);
            let text = text_in(&world.window_at(ANSWER).contentView().unwrap()).unwrap();
            let scroll = text.enclosingScrollView().unwrap();
            let sheet = scroll.documentView().unwrap();
            assert_eq!(
                sheet.frame().size.height,
                text.frame().size.height,
                "they scroll together"
            );
            // SAFETY: nobody changes them meanwhile.
            let layers = unsafe { sheet.layer().unwrap().sublayers() }.unwrap().to_vec();
            let lines = layers
                .into_iter()
                .filter_map(|layer| layer.downcast::<CAGradientLayer>().ok());
            let long = |line: &CAGradientLayer| if line.isHidden() { 0.0 } else { line.frame().size.width };
            let is_next = next == Some(world.start + Duration::from_millis(ms));
            (lines.map(|line| long(&line)).collect(), is_next)
        };
        let [(none, _), (half, goes_on), (all, _)] = [150, 270, 390].map(|ms| lines(&world, ms));
        assert_eq!(all.len(), 20, "none is under the title");
        assert!(all.iter().all(|long| *long > 30.0 && *long < 60.0), "{all:?}");
        assert!(
            none.iter().all(|long| *long == 0.0),
            "they wait until the card is there"
        );
        assert!(
            half.iter().zip(&all).all(|(half, all)| (half - all / 2.0).abs() < 0.5),
            "{half:?} {all:?}"
        );
        assert!(goes_on, "until all of them is there");
        assert_eq!(lines(&world, 700), (all, false));
    }

    fn the_size_of_what_is_read(marker: MainThreadMarker) {
        let mut world = World::new(marker);
        let answer = "It is **done**, and it has taken an hour. ".repeat(4);
        world.draw(&format!("answer \"{answer}\""), MAIN);
        world.stage.label(Label::Working, world.start);
        world.frame(AWAY, 900);
        // How wide and high the card and the button of the pill are, where the
        // card is, and how high its text is in points of its own.
        let seen = |world: &World| {
            let card = world.window_at(ANSWER);
            assert_eq!(card.alphaValue(), 1.0);
            let area = world.answer();
            let text = text_in(&card.contentView().unwrap()).unwrap();
            let bar = text.enclosingScrollView().unwrap().verticalScroller().unwrap();
            assert!(bar.isHidden(), "all of it shows");
            let text = text.frame().size;
            assert_eq!((MAIN.area.w - area.right(), area.y, text.width), (16.0, 40.0, 354.0));
            let stop = parts_of(&*world.parts(COMPANION)[0]).remove(0).accessibilityFrame();
            [area.w, area.h, stop.size.width, text.height]
        };
        let usual = seen(&world);
        for (size, by) in [
            (TextSize::Large, 1.25),
            (TextSize::ExtraLarge, 1.5),
            (TextSize::Standard, 1.0),
        ] {
            world.stage.choose(Choices {
                text_size: size,
                ..Choices::default()
            });
            world.frame(AWAY, 1000);
            let now = seen(&world);
            assert_eq!([now[0], now[2]], [usual[0] * by, usual[2] * by]);
            assert!((now[1] - usual[1] * by).abs() <= 3.0, "{size:?}: {now:?}");
            assert!((now[3] - usual[3]).abs() <= 2.0, "it has the same lines: {now:?}");
        }
        assert_eq!(seen(&world), usual);
    }

    fn what_fits_has_no_bar(marker: MainThreadMarker) {
        // Whether there is one, how high the text and its room are, and how far
        // it scrolls.
        let seen = |on: Display, text_size: TextSize, count: usize| {
            let mut world = World::new(marker);
            world.stage.choose(Choices {
                text_size,
                ..Choices::default()
            });
            let answer = "It has taken an hour. ".repeat(count);
            world.draw(&format!("answer \"{answer}\""), on);
            world.frame(AWAY, 900);
            let text = text_in(&world.window_at(ANSWER).contentView().unwrap()).unwrap();
            let scroll = text.enclosingScrollView().unwrap();
            let areas = [scroll.documentView().unwrap().frame(), scroll.contentView().bounds()];
            let [all, room] = areas.map(|area| area.size.height);
            let has_bar = !scroll.verticalScroller().unwrap().isHidden();
            let clip = scroll.contentView();
            let far = NSRect::new(NSPoint::new(0.0, 9000.0), clip.bounds().size);
            (has_bar, all, room, clip.constrainBoundsRect(far).origin.y)
        };
        let sizes = [
            (TextSize::Standard, 1.0),
            (TextSize::Large, 1.25),
            (TextSize::ExtraLarge, 1.5),
        ];
        for (on, (size, by)) in [MAIN, LEFT].into_iter().flat_map(|on| sizes.map(|size| (on, size))) {
            for count in [1, 4, 7, 10, 13, 60] {
                // The windows of one are gone before those of the next come.
                let (has_bar, all, room, end) = autoreleasepool(|_| seen(on, size, count));
                let what = format!("{size:?}, {count}: {all} in {room}, and up to {end}");
                assert_eq!(has_bar, count == 60, "{what}");
                if has_bar {
                    // It comes to rest where its letters are sharp.
                    let pixels = end * on.scale * by;
                    assert!(end > 0.0 && (pixels - pixels.round()).abs() < 1e-6, "{what}");
                } else {
                    assert!(all <= room && end == 0.0, "{what}");
                }
            }
        }
    }

    fn a_large_answer_fits_on_a_small_display(marker: MainThreadMarker) {
        let mut world = World::new(marker);
        let small = Display {
            area: Rect::new(0.0, 0.0, 1024.0, 640.0),
            ..MAIN
        };
        world.desk.have_displays(&[small]);
        world.stage.choose(Choices {
            text_size: TextSize::ExtraLarge,
            ..Choices::default()
        });
        world.draw(&format!("answer \"{}\"", "One more line of it. ".repeat(60)), small);
        world.frame(AWAY, 700);
        let card = world.window_at(ANSWER);
        let [x, y, w, h] = frame_of(&card);
        assert!(x >= 16.0 && y >= 16.0 && x + w <= 1008.0 && y + h <= 600.0, "{y} {h}");
        let text = text_in(&card.contentView().unwrap()).unwrap();
        let shows = text.enclosingScrollView().unwrap().frame().size.height;
        assert!(shows > 300.0 && text.frame().size.height > shows, "the rest scrolls");
    }

    /// Those of others have all of it or nothing. The model's have what it drew,
    /// whatever the user wants for the others.
    fn pictures_of_the_screen(marker: MainThreadMarker) {
        let mut world = World::new(marker);
        world.draw("box 100 100 200 80", MAIN);
        world.draw("answer 400 400 \"It is done.\"", MAIN);
        world.plan(&STEPS, 0, 0);
        world.stage.ask("Press Send", Duration::from_secs(60), world.start);
        for (ms, in_screenshots, drawings_seen) in [(0, true, true), (100, false, true), (200, true, false)] {
            world.stage.choose(Choices {
                in_screenshots,
                drawings_seen,
                ..Choices::default()
            });
            world.frame(AWAY, ms);
            world.frame(world.button("Yes"), ms + 10);
            let sharing = match in_screenshots {
                true => NSWindowSharingType::ReadOnly,
                false => NSWindowSharingType::None,
            };
            for level in [DRAWINGS, LIST, ANSWER, COMPANION, CATCHER] {
                assert_eq!(world.window_at(level).sharingType(), sharing, "at {level}");
            }
            assert_eq!(world.bar_window().unwrap().sharingType(), sharing, "the bar");
            let drawn = [world.window_at(DRAWINGS), world.window_at(ANSWER)];
            let seen = if drawings_seen {
                numbers(&drawn)
            } else {
                BTreeSet::new()
            };
            assert_eq!(world.own.drawings(), seen);
        }
        // While somebody takes one of what is under them, what comes up is not in it.
        world.own.step_aside(true);
        world.stage.choose(Choices {
            text_size: TextSize::Large,
            ..Choices::default()
        });
        world.frame(AWAY, 300);
        for level in [DRAWINGS, LIST, ANSWER, COMPANION] {
            let sharing = world.window_at(level).sharingType();
            assert_eq!(sharing, NSWindowSharingType::None, "at {level}");
        }
    }

    /// It asks accessibility of the ordinary windows of Dardo, and a press
    /// that comes that way counts as the user's.
    fn the_agent_hears_of_none_of_them(marker: MainThreadMarker) {
        let mut world = World::new(marker);
        world.draw("box 100 100 200 80", MAIN);
        world.draw("answer 400 400 \"It is done.\"", MAIN);
        world.plan(&STEPS, 0, 0);
        world.stage.ask("Press Send", Duration::from_secs(60), world.start);
        world.frame(AWAY, 0);
        world.frame(world.button("Yes"), 10);
        let windows = windows(marker);
        let levels: BTreeSet<_> = windows.iter().map(|window| window.level()).collect();
        assert_eq!(levels, BTreeSet::from([DRAWINGS, LIST, ANSWER, COMPANION, CATCHER]));
        for window in windows {
            let level = window.level();
            assert!(level as i64 >= OVERLAY, "at {level}");
            assert_eq!(
                window.accessibilityIdentifier().unwrap().to_string(),
                OVERLAY_ID,
                "at {level}"
            );
        }
    }

    fn a_yes_comes_only_from_the_user(marker: MainThreadMarker) {
        let mut world = World::new(marker);
        world.stage.ask("Press Send", Duration::from_secs(60), world.start);
        world.frame(AWAY, 0);
        let (yes, no) = (world.button("Yes"), world.button("No"));
        world.frame(yes, 10);
        let over = |since: Instant| Some(Touch::Over(Some(Waits::Question(since))));
        assert_eq!(world.touch(), over(world.start));
        world.click(yes);
        assert_eq!(world.touch(), Some(Touch::Yes));
        world.click(no);
        assert_eq!(world.touch(), Some(Touch::No));

        world.posting.store(true, Ordering::Relaxed);
        world.click(yes);
        assert_eq!(world.touch(), None, "Dardo itself presses something");
        world.click(no);
        assert_eq!(world.touch(), Some(Touch::No), "a no always counts");
        world.posting.store(false, Ordering::Relaxed);

        let since = Instant::now();
        world.stage.ask("Press Send", Duration::from_secs(60), since);
        world.frame(yes, 20);
        assert_eq!(world.touch(), over(since), "it is another question");
        world.click(yes);
        assert_eq!(world.touch(), None, "nobody has read that yet");

        world.frame(AWAY, 30);
        assert_eq!(world.touch(), Some(Touch::Over(None)));
        assert_eq!(world.windows_at(CATCHER).len(), 0);
    }

    fn the_agent_clicks_through(marker: MainThreadMarker) {
        let mut world = World::new(marker);
        world.stage.label(Label::Working, world.start);
        world.frame(AWAY, 900);
        let stop = world.button("Stop");
        world.moved(stop, true, 910);
        assert_eq!(world.windows_at(CATCHER).len(), 0, "Dardo took the pointer there");
        world.moved(stop, false, 910);
        let [x, y, w, h] = frame_of(&world.window_at(CATCHER));
        let area = Rect::new(x, MAIN.area.h - y - h, w, h);
        assert!(area.contains(stop) && h < 40.0);
        world.click(stop);
        assert_eq!(world.touch(), Some(Touch::Stop));
    }

    fn the_card_of_a_payment_takes_its_clicks(marker: MainThreadMarker) {
        let mut world = World::new(marker);
        let words = PayWords {
            say: ["Say ", " or ", ""],
            no: "cancel",
            yes: "yes, pay",
            paid: "Paid",
            cancelled: "Canceled",
        };
        let payment = Payment {
            amount: Some("18,40 €".into()),
            to: Some("Tostado".into()),
            what: None,
        };
        world
            .stage
            .ask_to_pay(payment, "Pay 18,40 €?".into(), words, world.start);
        world.frame(AWAY, 0);
        world.frame(AWAY, 700);
        let (yes, no) = (world.button("yes, pay"), world.button("cancel"));
        assert!(yes.x < no.x && yes.y == no.y);
        let on_the_card = Point::new(yes.x, yes.y - 120.0);
        world.frame(on_the_card, 710);
        assert_eq!(world.touch(), Some(Touch::Over(Some(Waits::Question(world.start)))));
        world.click(on_the_card);
        assert_eq!(
            world.touch(),
            None,
            "it is no button, and what is behind it gets nothing"
        );
        for window in windows(marker) {
            assert!(!window.canBecomeKeyWindow(), "they go on writing where they were");
        }
        world.frame(yes, 720);
        world.click(yes);
        assert_eq!(world.touch(), Some(Touch::Yes));
        world.touched(&Touch::Yes, 730);
        world.frame(yes, 730);
        assert_eq!(world.windows_at(CATCHER).len(), 0, "Dardo's own click goes through");
    }

    fn a_click_takes_a_drawing_away(marker: MainThreadMarker) {
        let mut world = World::new(marker);
        world.draw("box 100 100 200 80", MAIN);
        let (line, inside) = (Point::new(100.0, 140.0), Point::new(200.0, 140.0));
        world.frame(inside, 700);
        assert_eq!(world.windows_at(CATCHER).len(), 0, "that is for the app under it");
        world.frame(line, 710);
        world.click(line);
        let touch = world.touch().unwrap();
        assert_eq!(touch, Touch::Dismiss(1));
        world.stage.touched(&touch, world.start + Duration::from_millis(720));
        world.frame(line, 720);
        assert_eq!(world.windows_at(DRAWINGS).len() + world.windows_at(CATCHER).len(), 0);
    }

    /// Under them there may be words, and the pointer for those is another one.
    fn a_button_has_the_arrow(marker: MainThreadMarker) {
        let mut world = World::new(marker);
        world.draw("answer \"It is **done**.\"", MAIN);
        world.frame(AWAY, 700);
        let card = world.window_at(ANSWER);
        for button in buttons(&card.contentView().unwrap()) {
            let asks = NSTrackingAreaOptions::CursorUpdate | NSTrackingAreaOptions::ActiveInKeyWindow;
            let mut areas = button.trackingAreas().into_iter();
            assert!(areas.any(|area| area.options().contains(asks)));
            NSCursor::IBeamCursor().set();
            button.cursorUpdate(&click(&card, NSEventType::MouseMoved, AWAY));
            assert_eq!(NSCursor::currentCursor(), NSCursor::arrowCursor());
        }
    }

    fn buttons_come_with_the_pointer(marker: MainThreadMarker) {
        type Shows = fn(&mut World);
        let cards: [(isize, usize, Shows); 2] = [
            (ANSWER, 2, |world| world.draw("answer \"It is **done**.\"", MAIN)),
            (LIST, 1, |world| world.plan(&STEPS, 0, 0)),
        ];
        // How well one sees those of a card.
        let seen = |world: &World, level: isize| -> Vec<f64> {
            let buttons = buttons(&world.window_at(level).contentView().unwrap());
            buttons.iter().map(|button| button.alphaValue()).collect()
        };
        for (level, count, shows) in cards {
            autoreleasepool(|_| {
                let mut world = World::new(marker);
                world.label(Label::Working, 0);
                shows(&mut world);
                // By then the companion has its own, and the bar has come down.
                for ms in [0, 800, 1000] {
                    world.frame(AWAY, ms);
                }
                let on = area_of(&world.window_at(level), MAIN).center();
                for (pointer, is_posted, ms, share, goes_on) in [
                    (AWAY, false, 1000, 0.0, false),
                    // The agent took it there.
                    (on, true, 1000, 0.0, false),
                    (on, false, 1000, 0.0, true),
                    (on, false, 1060, 0.5, true),
                    (on, false, 1120, 1.0, false),
                    (AWAY, false, 1300, 1.0, true),
                    (AWAY, false, 1390, 0.5, true),
                    (AWAY, false, 1480, 0.0, false),
                ] {
                    let next = world.moved(pointer, is_posted, ms);
                    let is_next = next == Some(world.start + Duration::from_millis(ms));
                    assert_eq!(
                        (seen(&world, level), is_next),
                        (vec![share; count], goes_on),
                        "at {level}, after {ms} ms"
                    );
                }
            });
        }

        let mut world = World::new(marker);
        world.label(Label::Working, 0);
        world.plan(&STEPS, 0, 0);
        world.frame(AWAY, 700);
        let on = world.list().center();
        for ms in [1000, 1120] {
            world.frame(on, ms);
        }
        world.plan(&STEPS[..2], 0, 1200);
        world.frame(on, 1200);
        assert_eq!(seen(&world, LIST), [1.0], "another list is under the pointer");
    }

    /// The ink of each letter of a text, as its window counts.
    fn letters_of(text: &NSTextView) -> Vec<Rect> {
        // SAFETY: the view keeps them as long as it lives.
        let (lines, words) = unsafe { (text.layoutManager().unwrap(), text.textStorage().unwrap()) };
        let begins = text.textContainerOrigin();
        let letters = (0..lines.numberOfGlyphs()).map(|glyph| {
            let at = lines.locationForGlyphAtIndex(glyph);
            let letter = lines.characterIndexForGlyphAtIndex(glyph);
            // SAFETY: the letter is there, and the null pointers are for what is
            // not wanted.
            let (line, font) = unsafe {
                let font = words.attribute_atIndex_effectiveRange(NSFontAttributeName, letter, null_mut());
                let line = lines.lineFragmentRectForGlyphAtIndex_effectiveRange(glyph, null_mut());
                (line, font.unwrap().downcast::<NSFont>().unwrap())
            };
            let ink = font.boundingRectForCGGlyph(lines.CGGlyphAtIndex(glyph));
            let x = begins.x + line.origin.x + at.x + ink.origin.x;
            let y = begins.y + line.origin.y + at.y - ink.max().y;
            place(text.convertRect_toView(NSRect::new(NSPoint::new(x, y), ink.size), None))
        });
        letters.filter(|ink| ink.w > 0.0).collect()
    }

    fn place(area: NSRect) -> Rect {
        Rect::new(area.origin.x, area.origin.y, area.size.width, area.size.height)
    }

    /// The first line of a text, as its window counts.
    fn first_line(text: &NSTextView) -> Rect {
        // SAFETY: the view keeps it as long as it lives. There is a first
        // letter, and the null pointer is for what is not wanted.
        let mut line = unsafe {
            let lines = text.layoutManager().unwrap();
            lines.lineFragmentUsedRectForGlyphAtIndex_effectiveRange(0, null_mut())
        };
        let begins = text.textContainerOrigin();
        (line.origin.x, line.origin.y) = (line.origin.x + begins.x, line.origin.y + begins.y);
        place(text.convertRect_toView(line, None))
    }

    fn buttons_hide_no_words(marker: MainThreadMarker) {
        let line = "It is in the second sheet of the budget, below the one of October. ";
        let from_right = "إنه في الورقة الثانية من الميزانية، تحت ورقة أكتوبر. ";
        let texts = [
            "It is done.".to_owned(),
            line.repeat(4),
            line.repeat(40),
            // Longer than a line.
            "word".repeat(20),
            format!("## {line}\\n- {line}"),
            format!("- **{line}**\\n- {line}"),
            format!("```\\n{line}\\n```\\n{line}"),
            format!("---\\n{line}"),
            from_right.repeat(4),
            from_right.repeat(60),
            format!("## {from_right}\\n1. {from_right}"),
        ];
        let sizes = [TextSize::Standard, TextSize::Large, TextSize::ExtraLarge];
        let ways = [MAIN, LEFT].into_iter().flat_map(|on| sizes.map(|size| (on, size)));
        for ((on, text_size), words) in ways.flat_map(|way| texts.iter().map(move |words| (way, words))) {
            autoreleasepool(|_| {
                let mut world = World::new(marker);
                world.stage.choose(Choices {
                    text_size,
                    ..Choices::default()
                });
                world.draw(&format!("answer 400 400 \"{words}\""), on);
                world.frame(AWAY, 700);
                let card = world.window_at(ANSWER).contentView().unwrap();
                let text = text_in(&card).unwrap();
                let buttons = buttons(&card);
                assert_eq!(buttons.len(), 2);
                for above in [0.0, 6.0, 12.0, 18.0, 9000.0] {
                    text.scrollPoint(NSPoint::new(0.0, above));
                    let shows = place(text.convertRect_toView(text.visibleRect(), None));
                    let letters: Vec<Rect> = letters_of(&text).iter().filter_map(|ink| ink.common(shows)).collect();
                    assert!(!letters.is_empty());
                    for button in &buttons {
                        // To a pixel, as the system places what scrolls.
                        let button = place(button.convertRect_toView(button.bounds(), None)).grown(-0.5);
                        let hidden = letters.iter().find(|ink| ink.common(button).is_some());
                        assert_eq!(hidden, None, "{button:?} {text_size:?} {above} {words}");
                    }
                }
            });
        }
    }

    fn what_the_user_does_with_an_answer(marker: MainThreadMarker) {
        let mut world = World::new(marker);
        world.draw("answer 400 400 \"It is **done**.\"", MAIN);
        world.frame(AWAY, 700);
        let card = world.window_at(ANSWER);
        assert!(!card.ignoresMouseEvents() && card.canBecomeKeyWindow() && !card.canBecomeMainWindow());

        for (says, does) in [
            ("Copy the answer", Touch::Copy("It is done.".into())),
            ("Dismiss the answer (Esc)", Touch::Dismiss(1)),
        ] {
            let button = buttons(&card.contentView().unwrap())
                .into_iter()
                .find(|button| button.accessibilityLabel().unwrap().to_string() == says);
            // SAFETY: a click on it comes from nobody in particular.
            unsafe { button.unwrap().performClick(None) };
            assert_eq!(world.touch(), Some(does));
        }
        card.sendEvent(&key(53, "\u{1b}", true));
        assert_eq!(world.touch(), None, "the agent pressed it");
        card.sendEvent(&key(53, "\u{1b}", false));
        assert_eq!(world.touch(), Some(Touch::Dismiss(1)));

        let text = text_in(&card.contentView().unwrap()).unwrap();
        assert!(!text.isEditable() && text.needsPanelToBecomeKey());
        assert!(card.performKeyEquivalent(&key(0, "a", true)), "the agent's ends here");
        assert_eq!(text.selectedRange().length, 0);
        assert!(!text.performKeyEquivalent(&key(0, "a", false)), "they are elsewhere");
        // As a click on it does.
        card.makeFirstResponder(Some(&text));
        assert!(text.performKeyEquivalent(&key(0, "a", false)));
        assert_eq!(text.selectedRange().length, "It is done.".len());
    }

    /// The place of one of its buttons on the screen.
    fn button_of(card: &NSWindow, says: &str) -> Point {
        let button = buttons(&card.contentView().unwrap())
            .into_iter()
            .find(|button| button.accessibilityLabel().unwrap().to_string() == says);
        let button = button.unwrap();
        let area = card.convertRectToScreen(button.convertRect_toView(button.bounds(), None));
        let (middle, up) = (area.size.width / 2.0, area.size.height / 2.0);
        Point::new(area.origin.x + middle, MAIN.area.h - area.origin.y - up)
    }

    fn the_agent_takes_its_answer_away(marker: MainThreadMarker) {
        let mut world = World::new(marker);
        world.draw("answer \"It is done.\"", MAIN);
        world.frame(AWAY, 700);
        let press = |world: &mut World, says: &str| {
            // Whoever has a window keeps it among those of the app.
            autoreleasepool(|_| {
                let card = world.window_at(ANSWER);
                for kind in [NSEventType::LeftMouseDown, NSEventType::LeftMouseUp] {
                    card.sendEvent(&posted_click(&click(&card, kind, button_of(&card, says))));
                }
            });
            world.touch()
        };
        assert_eq!(press(&mut world, "Copy the answer"), None, "that is for the user");
        let closed = press(&mut world, "Dismiss the answer (Esc)").unwrap();
        assert_eq!(closed, Touch::Dismiss(1));
        world.touched(&closed, 800);
        world.frame(AWAY, 1000);
        assert_eq!(world.windows_at(ANSWER).len(), 0, "it has faded");

        world.draw_at("answer \"It is done.\"", MAIN, 1000);
        world.frame(AWAY, 1700);
        assert_eq!(world.windows_at(ANSWER).len(), 1);
        world.draw_at("clear", MAIN, 1700);
        world.frame(AWAY, 1900);
        assert_eq!(world.windows_at(ANSWER).len(), 0, "with a line as well");
    }

    fn what_did_not_work_is_there_to_be_read(marker: MainThreadMarker) {
        let mut world = World::new(marker);
        let what = "The budget and its copy from Monday do not open. Where do I put the 1,240 €?";
        world.failed(what, &["Another file", "Repeat"]);
        world.frame(AWAY, 700);
        let hour = 60 * 60 * 1000;
        world.frame(AWAY, hour);
        let card = world.window_at(ANSWER);
        assert_eq!((card.alphaValue(), MAIN.area.w - world.answer().right()), (1.0, 16.0));
        let content = card.contentView().unwrap();
        let buttons = buttons(&content);
        let says: Vec<_> = (buttons.iter())
            .map(|button| button.accessibilityLabel().unwrap().to_string())
            .collect();
        assert_eq!(says, ["Another file", "Repeat", REPORT, "Dismiss it (Esc)"]);
        let seen = buttons.iter().all(|button| button.alphaValue() == 1.0);
        assert!(seen, "nobody looks for a way out with the pointer");
        let text = text_in(&content).unwrap();
        let set = text.string().to_string();
        assert_eq!(
            set,
            what.replace("1,240 €", "1,240\u{a0}€"),
            "a number stays with its unit"
        );
        // The sign is beside the first line, and all the rest in a row under the words, which go as
        // far as the last button does.
        let [another, repeat, report, sign] =
            [0, 1, 2, 3].map(|n| place(buttons[n].convertRect_toView(buttons[n].bounds(), None)));
        let shown = place(text.convertRect_toView(text.visibleRect(), None));
        for button in [another, repeat, report] {
            assert!(
                button.y > 0.0 && button.bottom() <= shown.y + 0.5,
                "{button:?} {shown:?}"
            );
        }
        assert!(
            report.right() <= repeat.x && repeat.right() < another.x,
            "{report:?} {repeat:?} {another:?}"
        );
        let line = first_line(&text);
        assert!((line.center().y - sign.center().y).abs() <= 0.5, "{line:?} {sign:?}");
        let ink = letters_of(&text);
        let [begins, ends] = [ink.iter().map(|ink| ink.x).fold(f64::MAX, f64::min), another.right()];
        assert!(sign.right() < begins, "{begins} {sign:?}");
        assert!(ink.iter().all(|ink| ink.right() <= ends + 0.5), "{ends}");
        card.sendEvent(&key(53, "\u{1b}", false));
        assert_eq!(world.touch(), Some(Touch::Dismiss(1)));
    }

    /// The one that they read stays where it is, whatever comes and goes.
    fn each_thing_that_did_not_work_has_a_card(marker: MainThreadMarker) {
        let mut world = World::new(marker);
        let cards = |world: &World| -> Vec<Rect> {
            let cards = world.windows_at(ANSWER);
            cards.iter().map(|card| area_of(card, MAIN)).collect()
        };
        world.failed("It is gone.", &[]);
        world.frame(AWAY, 700);
        let first = world.answer();
        world.failed("It is locked.", &["Repeat"]);
        world.frame(AWAY, 1400);
        let both = cards(&world);
        assert!(both.len() == 2 && both.contains(&first), "{both:?}");
        let second = *both.iter().find(|card| **card != first).unwrap();
        assert!(
            second.y >= first.bottom() && second.right() == first.right(),
            "{both:?}"
        );
        world.frame(second.center(), 1410);
        assert_eq!(world.touch(), Some(Touch::Over(Some(Waits::Answer(2)))));
        world.touched(&Touch::Dismiss(1), 1500);
        world.frame(second.center(), 1510);
        assert_eq!(cards(&world), [second], "nothing jumps under the pointer");
    }

    /// Each has its picture and its words. The card over it is as wide, and stays so.
    fn the_buttons_make_their_card_wider(marker: MainThreadMarker) {
        let mut world = World::new(marker);
        let cards = |world: &World| -> Vec<Rect> {
            let cards = world.windows_at(ANSWER);
            cards.iter().map(|card| area_of(card, MAIN)).collect()
        };
        world.failed("It is gone.", &["Repeat"]);
        world.frame(AWAY, 700);
        let usual = world.answer();
        assert_eq!(usual.w, 380.0);
        world.failed("It is locked.", &["Write it in TextEdit", "Repeat"]);
        world.frame(AWAY, 1400);
        let both = cards(&world);
        let is_like_it = |card: &Rect| card.w > usual.w && card.w <= 430.0 && card.right() == usual.right();
        assert!(both.len() == 2 && both.iter().all(is_like_it), "{both:?}");
        assert_eq!(both[0].w, both[1].w);
        world.touched(&Touch::Dismiss(2), 1500);
        world.frame(AWAY, 1510);
        assert_eq!(cards(&world).iter().map(|card| card.w).collect::<Vec<_>>(), [both[0].w]);
    }

    fn what_is_read_waits_for_the_pointer(marker: MainThreadMarker) {
        let mut world = World::new(marker);
        world.stage.choose(Choices {
            follows_pointer: false,
            ..Choices::default()
        });
        world.frame(AWAY, 0);
        world.draw("answer \"It is done.\"", MAIN);
        world.stage.say("It is done too.", world.start);
        world.frame(AWAY, 700);
        assert_eq!(world.touch(), None);
        let answer = world.answer().center();
        world.moved(answer, true, 710);
        assert_eq!(world.touch(), None, "the agent took it there");
        world.moved(answer, false, 720);
        let over = world.touch().unwrap();
        assert_eq!(over, Touch::Over(Some(Waits::Answer(1))));
        world.touched(&over, 720);
        world.frame(answer, 60_000);
        assert_eq!(world.windows_at(ANSWER).len(), 1);
        world.frame(AWAY, 60_010);
        let left = world.touch().unwrap();
        assert_eq!(left, Touch::Over(None));
        world.touched(&left, 60_010);
        world.frame(AWAY, 64_000);
        assert_eq!(world.windows_at(ANSWER).len(), 0, "3 seconds later it goes");

        let said = world.start + Duration::from_secs(65);
        world.stage.say("It is done too.", said);
        world.frame(AWAY, 65_000);
        world.frame(AWAY, 66_000);
        // What it says hangs from the companion, which hangs from the pointer.
        world.frame(Point::new(AWAY.x + 100.0, AWAY.y + 64.0), 66_010);
        assert_eq!(world.touch(), Some(Touch::Over(Some(Waits::Words(said)))));
    }

    fn buttons(view: &NSView) -> Vec<Retained<NSButton>> {
        let parts = view.subviews().to_vec();
        let found = parts.into_iter().map(|part| match part.downcast() {
            Ok(button) => vec![button],
            Err(part) => buttons(&part),
        });
        found.flatten().collect()
    }

    fn what_voice_over_finds(marker: MainThreadMarker) {
        let mut world = World::new(marker);
        world.draw("card 400 400 \"Save it first.\"", MAIN);
        world.stage.label(Label::Working, world.start);
        world.frame(AWAY, 900);
        assert_eq!(words(&world.parts(DRAWINGS)[0]), "Dardo note: Save it first.");
        let buttons = world.parts(COMPANION).remove(0);
        assert_eq!(words(&buttons), "Dardo: Working");
        let stop = parts_of(&*buttons).remove(0);
        assert_eq!(words(&stop), "Stop");
        assert!(stop.accessibilityPerformPress());
        assert_eq!(world.touch(), Some(Touch::Stop));

        world.stage.ask("Press Send", Duration::from_secs(5), world.start);
        world.frame(AWAY, 910);
        let question = world.parts(COMPANION).remove(0);
        assert_eq!(words(&question), "Dardo: Press Send");
        world.frame(AWAY, 3_500);
        assert_eq!(world.parts(COMPANION)[0], question, "VoiceOver stays on it");
        let answers = parts_of(&*question);
        assert_eq!(
            answers.iter().map(|part| words(part)).collect::<Vec<_>>(),
            ["No", "Yes"]
        );
        world.posting.store(true, Ordering::Relaxed);
        assert!(
            !answers[1].accessibilityPerformPress(),
            "Dardo itself presses something"
        );
        world.posting.store(false, Ordering::Relaxed);
        assert!(answers[1].accessibilityPerformPress());
        assert_eq!(world.touch(), Some(Touch::Yes));
        assert_eq!(world.touch(), None);
    }

    /// The buttons that VoiceOver finds in there, and what each says. To AppKit
    /// a button is its cell, whose name is with its view.
    fn presses_in(part: &AnyObject, found: &mut Vec<(String, Retained<NSCell>)>) {
        // SAFETY: AppKit gives only what has this method.
        let parts: Option<Retained<NSArray>> = unsafe { msg_send![part, accessibilityChildren] };
        for part in parts.iter().flatten() {
            match part.downcast::<NSCell>() {
                Ok(button) => {
                    // SAFETY: the view is there as long as its window.
                    let view = unsafe { button.controlView() }.unwrap();
                    found.push((view.accessibilityLabel().unwrap().to_string(), button));
                }
                Err(part) => presses_in(&part, found),
            }
        }
    }

    fn what_voice_over_finds_on_a_card(marker: MainThreadMarker) {
        let mut world = World::new(marker);
        world.label(Label::Working, 0);
        world.plan(&STEPS, 0, 0);
        world.draw("answer \"It is **done**.\"", MAIN);
        world.frame(AWAY, 700);
        let answer = [
            ("Copy the answer", Touch::Copy("It is done.".into())),
            ("Dismiss the answer (Esc)", Touch::Dismiss(1)),
        ];
        let list = [("Close the list", Touch::DismissPlan)];
        let bar = [("Find the invoice, 1 of 3", Touch::OpenPlan)];
        let failure = [
            ("Another file", Touch::GoesOn("Do it: Another file".into())),
            ("Repeat", Touch::GoesOn("Do it: Repeat".into())),
            (REPORT, Touch::Report("No network.".into())),
            ("Dismiss it (Esc)", Touch::Dismiss(2)),
        ];
        for (level, expected) in [(ANSWER, &answer[..]), (LIST, &list), (LIST, &bar), (ANSWER, &failure)] {
            if expected == failure {
                world.touched(&Touch::Dismiss(1), 1300);
                world.failed("No network.", &["Another file", "Repeat"]);
                world.frame(AWAY, 1400);
            }
            let mut found = Vec::new();
            autoreleasepool(|_| {
                let window = match expected == bar {
                    true => world.bar_window().unwrap(),
                    false => world.window_at(level),
                };
                presses_in(&window.contentView().unwrap(), &mut found);
            });
            assert_eq!(found.len(), expected.len(), "at {level}");
            for (says, does) in expected {
                let button = found.iter().find(|(name, _)| name == says);
                let (_, button) = button.unwrap_or_else(|| panic!("nobody sees {says}, and it is there"));
                // SAFETY: a cell takes the actions that it names.
                let () = unsafe { msg_send![&**button, accessibilityPerformAction: ns_string!("AXPress")] };
                assert_eq!(world.touch().as_ref(), Some(does));
            }
        }
    }

    fn whoever_is_signed_out_has_a_button(marker: MainThreadMarker) {
        let mut world = World::new(marker);
        let what = "Dardo thinks with Claude Code. Sign in with your Claude plan.";
        let way = Way {
            says: "Sign in".into(),
            icon: Icon::Person,
            press: Touch::SignIn,
        };
        let landing = Landing::of_failure(&*world.desk, what, vec![way]);
        world.stage.draw(landing, world.start).unwrap();
        world.frame(AWAY, 700);
        let content = world.window_at(ANSWER).contentView().unwrap();
        assert_eq!(text_in(&content).unwrap().string().to_string(), what);
        let mut found = Vec::new();
        presses_in(&content, &mut found);
        let names: Vec<_> = found.iter().map(|(name, _)| name.as_str()).collect();
        assert_eq!(names, ["Sign in", REPORT, "Dismiss it (Esc)"]);
        // SAFETY: a cell takes the actions that it names.
        let () = unsafe { msg_send![&*found[0].1, accessibilityPerformAction: ns_string!("AXPress")] };
        assert_eq!(world.touch(), Some(Touch::SignIn));
    }

    const STEPS: [&str; 3] = ["Find the invoice", "Copy the total", "Write it to Ana"];
    const REPORT: &str = "Report this";

    /// The list hangs from the bar, which has the corner.
    fn a_list_has_its_corner(marker: MainThreadMarker) {
        let mut world = World::new(marker);
        world.label(Label::Working, 0);
        world.plan(&STEPS, 0, 0);
        world.frame(AWAY, 700);
        let numbers = |world: &World| {
            let windows = [world.bar_window().unwrap(), world.window_at(LIST)];
            windows.map(|window| (window.windowNumber(), window.alphaValue()))
        };
        assert_eq!((world.bar(), world.list()), (Some(BAR), hangs(104.0)));
        let first = numbers(&world);
        for (done, ms) in [(1, 1000), (3, 1500)] {
            world.plan(&STEPS, done, ms);
            world.frame(AWAY, ms);
            assert_eq!((world.bar(), world.list()), (Some(BAR), hangs(104.0)));
            assert_eq!(numbers(&world), first, "they do not come anew");
        }
        world.frame(AWAY, 5400);
        assert_eq!(world.list(), hangs(104.0), "it goes together with the bar");
        world.frame(AWAY, 7000);
        assert_eq!(
            (world.bar(), world.windows_at(LIST).len()),
            (None, 0),
            "all of it is done"
        );

        for (n, high) in [(1, 48.0), (2, 76.0), (4, 132.0)] {
            let ms = 10_000 * n as u64;
            // It is another one each time.
            world.plan(&[], 0, ms);
            world.plan(&[&STEPS[..], &["Close the page"]].concat()[..n], 0, ms);
            world.frame(AWAY, ms);
            world.frame(AWAY, ms + 700);
            assert_eq!((world.bar(), world.list()), (Some(BAR), hangs(high)), "with {n} steps");
        }
        for (text_size, by) in [(TextSize::Large, 1.25), (TextSize::ExtraLarge, 1.5)] {
            world.stage.choose(Choices {
                text_size,
                ..Choices::default()
            });
            world.frame(AWAY, 40_710);
            let (bar, list) = (world.bar().unwrap(), world.list());
            assert_eq!((bar.w, bar.h), (BAR.w * by, BAR.h * by), "{text_size:?}");
            assert_eq!((bar.right(), bar.y), (BAR.right(), BAR.y), "{text_size:?}");
            assert_eq!((list.x, list.w, list.y), (bar.x, bar.w, bar.bottom() + 12.0));
        }
    }

    fn an_answer_goes_below_the_list(marker: MainThreadMarker) {
        let answer = "answer \"It is **done**.\"";
        autoreleasepool(|_| {
            let mut world = World::new(marker);
            world.label(Label::Working, 0);
            world.draw(answer, MAIN);
            world.frame(AWAY, 700);
            let first = world.answer();
            assert_eq!((first.right(), first.y), (BAR.right(), BAR.y));
            world.plan(&STEPS, 0, 1000);
            for ms in [1000, 1010] {
                world.frame(AWAY, ms);
            }
            let below = world.answer();
            assert_eq!(
                (world.bar(), world.list()),
                (Some(BAR), hangs(104.0)),
                "they have the corner"
            );
            assert_eq!((below.right(), below.y), (BAR.right(), hangs(104.0).bottom() + 12.0));

            world.touched(&Touch::DismissPlan, 1300);
            for ms in [1300, 1520] {
                world.frame(AWAY, ms);
            }
            assert_eq!(world.windows_at(LIST).len(), 0);
            assert_eq!(world.answer(), below, "nobody pulls it away from who reads it");
            world.draw_at("answer \"It is **here**.\"", MAIN, 1600);
            world.frame(AWAY, 1600);
            assert_eq!(world.answer().y, BAR.bottom() + 12.0, "another one goes below the bar");
        });
        // There is no room below nine of them on a small one.
        let small = Display {
            area: Rect::new(0.0, 0.0, 1024.0, 380.0),
            ..MAIN
        };
        let mut world = World::new(marker);
        world.desk.have_displays(&[small]);
        world.label(Label::Working, 0);
        world.plan(&[STEPS[0]; 9], 0, 0);
        world.draw(answer, small);
        for ms in [0, 700] {
            world.frame(AWAY, ms);
        }
        let beside = area_of(&world.window_at(ANSWER), small);
        assert_eq!((world.list_on(small).right(), beside.x), (1024.0 - 16.0, 16.0));
    }

    /// One that hangs from nothing goes to another corner.
    fn a_list_makes_room_for_the_agent(marker: MainThreadMarker) {
        let mut world = World::new(marker);
        let two = [COURT[0], COURT[1], "+Find the invoice of November"];
        world.label(Label::Working, 0);
        world.plan(&two, 0, 0);
        world.frame(AWAY, 700);
        let first = world.list();
        assert_eq!((first.right(), first.y, first.h), (1496.0, 40.0, 62.0));
        world
            .stage
            .fly(Point::new(300.0, 80.0), world.start + Duration::from_millis(800));
        world.frame(AWAY, 800);
        assert_eq!(world.list(), first, "it is somewhere else");
        world
            .stage
            .fly(Point::new(1456.0, 58.0), world.start + Duration::from_millis(900));
        world.plan(&COURT, 0, 900);
        world.frame(AWAY, 900);
        let next = world.card();
        assert_eq!((next.x, next.y, next.h), (16.0, 40.0, 36.0), "it does not fly there");
        world.stage.fly(AWAY, world.start + Duration::from_millis(1000));
        world.frame(AWAY, 1000);
        assert_eq!(world.list(), next, "it stays there");
        world.plan(&two, 0, 1050);
        for ms in [1050, 1250] {
            world.frame(AWAY, ms);
        }
        let longer = Rect { x: next.x, ..first };
        assert_eq!(world.list(), longer, "also when it gets longer");
        world.draw_at("box 40 50 100 40 \"Search\"", MAIN, 1300);
        world.frame(AWAY, 2000);
        assert_eq!(world.list(), first, "nor does it hide what the agent shows");
    }

    /// How well one sees the bar, and its list.
    fn seen(world: &World) -> [f64; 2] {
        [world.bar_window().unwrap(), world.window_at(LIST)].map(|window| window.alphaValue())
    }

    fn the_bar_makes_room_for_the_agent(marker: MainThreadMarker) {
        autoreleasepool(|_| the_agent_acts_by_the_bar(marker));
        autoreleasepool(|_| the_agent_draws_on_the_bar(marker));
    }

    /// One that stays out.
    fn with_a_list(marker: MainThreadMarker) -> World {
        let mut world = World::new(marker);
        world.label(Label::Working, 0);
        world.plan(&STEPS, 0, 0);
        world.touched(&Touch::OpenPlan, 0);
        world
    }

    fn the_agent_acts_by_the_bar(marker: MainThreadMarker) {
        let mut world = with_a_list(marker);
        let start = world.start;
        let at = |ms: u64| start + Duration::from_millis(ms);
        let list = hangs(104.0);
        for ms in [0, 500, 1000] {
            world.frame(AWAY, ms);
        }
        assert_eq!(seen(&world), [1.0, 1.0]);
        for (n, (place, goes)) in [
            (BAR.center(), [true, true]),
            (Point::new(BAR.x - 23.0, 50.0), [true, true]),
            (Point::new(BAR.x - 25.0, 50.0), [false, false]),
            (Point::new(1300.0, list.bottom() + 23.0), [false, true]),
            (Point::new(1300.0, list.bottom() + 25.0), [false, false]),
        ]
        .into_iter()
        .enumerate()
        {
            let ms = 2000 * (n as u64 + 1);
            let so_far = |share: f64| goes.map(|goes| if goes { share } else { 1.0 });
            world.stage.fly(place, at(ms));
            for (later, share) in [(0, 1.0), (90, 0.5), (180, 0.0)] {
                world.frame(AWAY, ms + later);
                assert_eq!(seen(&world), so_far(share), "{place:?} after {later} ms");
            }
            assert_eq!(
                (world.bar(), world.list()),
                (Some(BAR), list),
                "their place stays theirs"
            );
            world.stage.fly(AWAY, at(ms + 1000));
            for (later, share) in [(1000, 0.0), (1060, 0.5), (1120, 1.0)] {
                world.frame(AWAY, ms + later);
                assert_eq!(seen(&world), so_far(share), "{place:?} after {later} ms");
            }
        }
        // What it did there last is over once it rests.
        world.stage.fly(BAR.center(), at(20_000));
        for (ms, share) in [(20_000, 1.0), (20_180, 0.0)] {
            world.frame(AWAY, ms);
            assert_eq!(seen(&world), [share; 2]);
        }
        world.label(Label::Listening, 21_000);
        for (ms, share) in [(21_000, 0.0), (21_120, 1.0)] {
            world.frame(AWAY, ms);
            assert_eq!(seen(&world), [share; 2]);
        }
    }

    /// Clicks go to what is under them then, and they hold no list.
    fn the_agent_draws_on_the_bar(marker: MainThreadMarker) {
        let mut world = with_a_list(marker);
        world.draw("box 1200 45 100 25", MAIN);
        for ms in [0, 700] {
            world.frame(AWAY, ms);
        }
        assert_eq!(seen(&world), [0.0, 0.0]);
        let (list, line) = (hangs(104.0).center(), Point::new(1200.0, 57.0));
        for on in [list, line] {
            world.frame(on, 710);
            let windows = [world.bar_window().unwrap(), world.window_at(LIST)];
            assert!(windows.iter().all(|window| window.ignoresMouseEvents()), "{on:?}");
            assert_eq!(world.touch(), None, "{on:?}");
        }
        world.click(line);
        assert_eq!(world.touch(), Some(Touch::Dismiss(1)));
        world.touched(&Touch::Dismiss(1), 720);
        for (ms, share) in [(720, 0.0), (840, 1.0)] {
            world.frame(list, ms);
            assert_eq!(seen(&world), [share; 2]);
        }
        assert_eq!(world.touch(), Some(Touch::Over(Some(Waits::Steps))));
    }

    fn a_list_comes_out_from_under_the_bar(marker: MainThreadMarker) {
        let mut world = World::new(marker);
        world.label(Label::Working, 0);
        world.plan(&STEPS, 0, 0);
        world.frame(AWAY, 0);
        assert_eq!((world.bar(), world.windows_at(LIST).len()), (Some(BAR), 0), "not yet");
        for (ms, high) in [(120, 97.0), (240, 104.0), (1000, 104.0)] {
            world.frame(AWAY, ms);
            assert_eq!(world.card(), hangs(high), "after {ms} ms");
            assert!(world.has_edge(), "what does not fit yet is not seen");
        }
        world.touched(&Touch::DismissPlan, 1000);
        for (ms, high, share) in [(1000, 104.0, 1.0), (1110, 55.0, 0.25)] {
            world.frame(AWAY, ms);
            assert_eq!(world.card(), hangs(high), "after {ms} ms");
            assert_eq!(seen(&world), [1.0, share], "after {ms} ms");
        }
        world.frame(AWAY, 1220);
        assert_eq!((world.bar(), world.windows_at(LIST).len()), (Some(BAR), 0));
    }

    fn a_press_on_the_bar_opens_its_list(marker: MainThreadMarker) {
        const SAYS: &str = "Copy the total, 2 of 3";
        let mut world = World::new(marker);
        world.label(Label::Working, 0);
        world.plan(&STEPS, 1, 0);
        world.frame(AWAY, 0);
        world.frame(AWAY, 700);
        let through = |world: &World| world.bar_window().unwrap().ignoresMouseEvents();
        assert!(through(&world));
        world.moved(BAR.center(), true, 710);
        assert!(through(&world), "Dardo has brought the pointer there");
        world.moved(BAR.center(), false, 720);
        assert!(!through(&world), "the user has");
        assert_eq!(world.touch(), Some(Touch::Over(Some(Waits::Steps))));
        autoreleasepool(|_| {
            let window = world.bar_window().unwrap();
            assert!(!window.canBecomeKeyWindow() && !window.canBecomeMainWindow());
            for kind in [NSEventType::LeftMouseDown, NSEventType::LeftMouseUp] {
                window.sendEvent(&posted_click(&click(&window, kind, BAR.center())));
            }
        });
        assert_eq!(world.touch(), None, "a click of the agent is for what lies under it");
        world.frame(AWAY, 730);
        assert_eq!(world.touch(), Some(Touch::Over(None)));

        // What it does, and whether the list is out a while after that.
        let does = |world: &World| {
            autoreleasepool(|_| {
                let button = buttons(&world.bar_window().unwrap().contentView().unwrap()).remove(0);
                button.toolTip().unwrap().to_string()
            })
        };
        for (ms, words, touch, is_out) in [
            (800, "Show the list", Touch::OpenPlan, true),
            (60_000, "Close the list", Touch::DismissPlan, false),
            (120_000, "Show the list", Touch::OpenPlan, true),
        ] {
            world.frame(AWAY, ms);
            assert_eq!(does(&world), words, "after {ms} ms");
            press(&world.bar_window().unwrap(), SAYS);
            assert_eq!(world.touch().as_ref(), Some(&touch));
            world.touched(&touch, ms);
            world.frame(AWAY, ms);
            world.frame(AWAY, ms + 30_000);
            assert_eq!(world.windows_at(LIST).len(), usize::from(is_out), "after {ms} ms");
        }
    }

    /// So does the list keep it, on the way there and for as long as they read.
    fn a_pointer_that_rests_on_the_bar_opens_its_list(marker: MainThreadMarker) {
        let mut world = World::new(marker);
        world.label(Label::Working, 0);
        world.plan(&STEPS, 0, 0);
        world.frame(AWAY, 0);
        let on = BAR.center();
        let gap = Point::new(on.x, BAR.bottom() + 6.0);
        for (ms, pointer, is_out) in [
            (9000, AWAY, false),
            // It only passes over the bar.
            (9100, on, false),
            (9300, AWAY, false),
            (9800, AWAY, false),
            // It rests there.
            (10_000, on, false),
            (10_249, on, false),
            (10_490, on, true),
            (12_000, gap, true),
            (12_300, hangs(104.0).center(), true),
            (60_000, hangs(104.0).center(), true),
            (61_000, AWAY, true),
            (61_619, AWAY, true),
            (61_620, AWAY, false),
        ] {
            world.frame(pointer, ms);
            while let Some(over) = world.touch() {
                world.touched(&over, ms);
            }
            assert_eq!(world.windows_at(LIST).len(), usize::from(is_out), "after {ms} ms");
        }
    }

    /// A bar at rest costs nothing.
    fn the_bar_minds_a_pointer_that_comes_or_leaves(marker: MainThreadMarker) {
        let mut world = World::new(marker);
        world.stage.choose(Choices {
            follows_pointer: false,
            ..Choices::default()
        });
        world.plan(&STEPS, 1, 0);
        let start = world.start;
        let ends = Some(start + Duration::from_secs(60));
        for ms in [0, 1000] {
            world.frame(AWAY, ms);
        }
        assert!(world.overlay.feels_pointer(), "the X on its list comes with each step");
        for ms in [1860, 2080] {
            world.frame(AWAY, ms);
        }
        assert_eq!(world.frame(AWAY, 3000), ends, "nobody goes on with it for a minute");
        let minds = |world: &World, pointer: Point| {
            world.desk.point(pointer);
            world.overlay.feels_pointer()
        };
        let (on, beside) = (BAR.center(), Point::new(BAR.x - 10.0, BAR.center().y));
        assert!(!minds(&world, AWAY.moved(40.0, 0.0)));
        assert!(!minds(&world, beside), "there is only its shadow");
        assert!(minds(&world, on), "it comes");
        assert_eq!(world.frame(on, 4000), ends);
        assert!(!minds(&world, on.moved(40.0, 5.0)), "it goes on, and is there already");
        assert!(minds(&world, beside), "it leaves");
        assert_eq!(world.frame(beside, 5000), ends);
        assert!(!minds(&world, AWAY));
        for over in [Some(Waits::Steps), None] {
            assert_eq!(world.touch(), Some(Touch::Over(over)));
        }
        assert_eq!(world.touch(), None);
    }

    fn without_motion_a_list_is_there_or_not(marker: MainThreadMarker) {
        let mut world = World::with(marker, true);
        world.label(Label::Working, 0);
        world.plan(&STEPS, 0, 0);
        // What is there of the list each ten milliseconds.
        let seen = |from: u64, until: u64| -> Vec<bool> {
            let there = (from..=until).step_by(10).map(|ms| {
                world.frame(AWAY, ms);
                let bar = world.bar_window().unwrap().alphaValue();
                assert_eq!((world.bar(), bar), (Some(BAR), 1.0), "after {ms} ms");
                let is_there = !world.windows_at(LIST).is_empty();
                if is_there {
                    assert_eq!(world.card(), hangs(104.0), "after {ms} ms");
                    assert_eq!(world.window_at(LIST).alphaValue(), 1.0, "after {ms} ms");
                }
                is_there
            });
            let mut there: Vec<bool> = there.collect();
            there.dedup();
            there
        };
        assert_eq!(seen(0, 1000), [false, true]);
        assert_eq!(seen(1010, 2500), [true, false]);
    }

    fn a_list_grows_softly(marker: MainThreadMarker) {
        let mut world = World::new(marker);
        world.label(Label::Working, 0);
        world.plan(&STEPS[..2], 0, 0);
        world.draw("answer \"It is **done**.\"", MAIN);
        world.frame(AWAY, 800);
        world.frame(AWAY, 1000);
        let small = world.card();
        assert_eq!((small, small.h), (world.list(), 76.0));
        let start = world.start;
        let at = |ms: u64| start + Duration::from_millis(ms);
        world.plan(&STEPS, 0, 1000);
        let mut highs = Vec::new();
        for ms in [1000, 1100, 1200] {
            assert_eq!(world.frame(AWAY, ms), Some(at(ms)), "after {ms} ms");
            let card = world.card();
            assert_eq!((card.x, card.y, card.w), (small.x, small.y, small.w));
            assert!(world.has_edge(), "what does not fit yet is not seen");
            assert_eq!(world.answer().y, small.y + 104.0 + 12.0, "it goes aside at once");
            highs.push(card.h);
        }
        assert_eq!(highs, [76.0, 76.0 + 28.0 * 0.875, 104.0]);
        assert_eq!(world.card(), world.list());
        let next = world.frame(AWAY, 1700);
        assert!(next > Some(at(1700)), "the light along the bar is there, too");

        world.plan(&STEPS[..1], 0, 2000);
        world.frame(AWAY, 2000);
        world.frame(AWAY, 2100);
        let high = world.card().h;
        assert!(high > 48.0 && high < 104.0, "{high}");
        world.frame(AWAY, 2200);
        assert_eq!(world.card(), Rect { h: 48.0, ..small });
    }

    fn the_user_closes_the_list(marker: MainThreadMarker) {
        let mut world = World::new(marker);
        world.label(Label::Working, 0);
        world.plan(&STEPS, 0, 0);
        world.frame(AWAY, 700);
        let on = world.list().center();
        // Whether clicks go through it.
        let through = |world: &World| world.window_at(LIST).ignoresMouseEvents();
        assert!(through(&world));
        world.moved(on, true, 710);
        assert!(through(&world), "that is a click of the agent");
        assert_eq!(world.touch(), None);
        world.moved(on, false, 720);
        assert!(!through(&world), "the user means the list");
        let over = world.touch().unwrap();
        assert_eq!(over, Touch::Over(Some(Waits::Steps)));
        world.touched(&over, 720);
        world.plan(&STEPS, 3, 800);
        world.frame(on, 60_000);
        assert_eq!(world.windows_at(LIST).len(), 1, "they read it");
        let shadow = Point::new(world.list().x - 10.0, on.y);
        world.frame(shadow, 60_100);
        assert!(through(&world), "there is only its shadow");
        world.frame(on, 60_200);

        // It is another list, which comes out anew.
        world.plan(&STEPS, 0, 61_000);
        world.frame(AWAY, 61_000);
        world.frame(AWAY, 61_300);
        assert!(through(&world));
        while let Some(over) = world.touch() {
            assert!(matches!(over, Touch::Over(_)));
        }
        autoreleasepool(|_| {
            let card = world.window_at(LIST);
            assert!(!card.canBecomeKeyWindow() && !card.canBecomeMainWindow());
            let close = buttons(&card.contentView().unwrap()).remove(0);
            assert_eq!(close.accessibilityLabel().unwrap().to_string(), "Close the list");
            // SAFETY: a click on it comes from nobody in particular.
            unsafe { close.performClick(None) };
        });
        let closes = world.touch().unwrap();
        assert_eq!(closes, Touch::DismissPlan);
        world.touched(&closes, 61_400);
        for (ms, count) in [(61_400, 1), (61_619, 1), (61_620, 0)] {
            world.frame(AWAY, ms);
            assert_eq!(world.windows_at(LIST).len(), count, "after {ms} ms");
        }
        assert_eq!(world.bar(), Some(BAR), "one still sees what it is at");
    }

    /// They asked for it while the agent was at something shorter than a list.
    const COURT: [&str; 2] = ["Write it to Ana", "+Book the court"];

    fn what_waits_is_a_line(marker: MainThreadMarker) {
        let mut world = World::new(marker);
        world.label(Label::Working, 0);
        world.plan(&COURT, 0, 0);
        world.frame(AWAY, 700);
        let line = world.list();
        assert_eq!((line.right(), line.y, line.h), (MAIN.area.w - 16.0, 40.0, 36.0));
        assert!(line.w > 120.0 && line.w < 180.0, "{line:?} is no wider than its words");

        for text_size in [TextSize::Large, TextSize::ExtraLarge, TextSize::Standard] {
            world.stage.choose(Choices {
                text_size,
                ..Choices::default()
            });
            world.frame(AWAY, 800);
            let wide = world.card().w;
            assert_eq!(wide, wide.round(), "{text_size:?}: a sharp edge at both sides");
        }

        world.plan(&[COURT[0], COURT[1], "+Find the invoice of November"], 0, 1000);
        let cards = [1000, 1100, 1200].map(|ms| {
            world.frame(AWAY, ms);
            world.card()
        });
        let [first, half, last] = cards;
        assert_eq!((first, last), (line, world.list()));
        assert_eq!((last.right(), last.y, last.h), (line.right(), line.y, 36.0 + 26.0));
        assert!((half.right() - line.right()).abs() < 0.001, "it grows from its corner");
        assert!(half.w > line.w && half.w < last.w && half.h > line.h && half.h < last.h);

        world.draw_at("answer \"It is **done**.\"", MAIN, 1300);
        world.frame(AWAY, 2000);
        let below = world.answer();
        assert_eq!((below.right(), below.y), (last.right(), last.bottom() + 12.0));

        // What they added turns out to be long.
        assert_eq!(world.bar(), None);
        world.plan(&[COURT[0], "Open the club", "Take the court", "Pay it"], 1, 3000);
        world.frame(AWAY, 3000);
        assert_eq!((world.bar(), world.windows_at(LIST).len()), (Some(BAR), 0));
        world.frame(AWAY, 3700);
        assert_eq!(world.list(), hangs(132.0));
    }

    fn the_user_hides_what_waits(marker: MainThreadMarker) {
        let mut world = World::new(marker);
        world.label(Label::Working, 0);
        world.plan(&COURT, 0, 0);
        world.frame(AWAY, 700);
        let line = world.list();
        let hide = button_of(&world.window_at(LIST), "Hide it (Dardo still does it)");
        assert_eq!(
            (hide.x - line.x, hide.y - line.y),
            (21.0, 18.0),
            "in the place of its circle"
        );
        autoreleasepool(|_| {
            let hide = buttons(&world.window_at(LIST).contentView().unwrap()).remove(0);
            assert_eq!(hide.alphaValue(), 0.0, "the circle is there");
            // SAFETY: a click on it comes from nobody in particular.
            unsafe { hide.performClick(None) };
        });
        let hides = world.touch().unwrap();
        assert_eq!(hides, Touch::DismissPlan);
        world.touched(&hides, 800);
        world.plan(&COURT, 1, 900);
        world.frame(AWAY, 1000);
        assert_eq!(world.windows_at(LIST).len(), 0, "also when it is its turn");
    }

    fn what_is_new_is_in_the_middle(marker: MainThreadMarker) {
        const LAST: f64 = 16.0;
        let mut world = World::new(marker);
        let new = |tried, talk: Option<Talk>| WhatsNew {
            title: "What’s new".into(),
            tries: ["Say “one”", "Say “two”"].map(|says| (says.into(), tried)).into(),
            talk,
        };
        let talk = Talk {
            text: ["Press ", "Control twice", " to talk"].map(String::from),
            keys: Keys::Twice(Cap {
                sign: Some('⌃'),
                name: "control".into(),
            }),
        };
        let start = world.start;
        world.stage.whats_new(Some(&new(false, None)), start);
        world.frame(AWAY, 700);
        // The title, a line for each thing to try, and what is between them.
        let high = 12.0 + 24.0 + 9.0 + 21.0 + 9.0 + 21.0 + LAST;
        let middle = |high: f64| {
            let Point { x, y } = MAIN.area.center();
            Rect::new(x - 190.0, (y - high / 2.0).round(), 380.0, high)
        };
        assert_eq!(world.list(), middle(high));

        // Nobody hears the user now: under the others there is one line more, and
        // those do not move.
        let muted = new(false, Some(talk.clone()));
        world.stage.whats_new(Some(&muted), start + Duration::from_millis(800));
        world.frame(AWAY, 1600);
        let line = 13.0 + 24.0;
        let grown = Rect {
            h: high + line,
            ..middle(high)
        };
        assert_eq!(world.list(), grown);
        let window = world.window_at(LIST).windowNumber();
        world
            .stage
            .whats_new(Some(&new(true, Some(talk))), start + Duration::from_millis(1700));
        world.frame(AWAY, 2400);
        assert_eq!((world.list(), world.window_at(LIST).windowNumber()), (grown, window));

        // What the agent does is in its corner all the same.
        world.label(Label::Working, 2500);
        world.plan(&STEPS, 1, 2500);
        world.frame(AWAY, 3300);
        assert_eq!((world.bar(), world.windows_at(LIST).len()), (Some(BAR), 2));
        assert_eq!(world.lists()[0], hangs(104.0));
        world.touched(&Touch::DismissPlan, 3400);
        world.frame(AWAY, 3400);
        world.frame(AWAY, 3620);

        press(&world.window_at(LIST), "Dismiss the list");
        assert_eq!(world.touch(), Some(Touch::DismissWhatsNew));
        world.touched(&Touch::DismissWhatsNew, 3700);
        world.frame(AWAY, 3700);
        assert_eq!((world.bar(), world.windows_at(LIST).len()), (Some(BAR), 0), "at once");
    }

    fn what_somebody_does_first_is_a_list_in_the_corner(marker: MainThreadMarker) {
        let mut world = World::new(marker);
        let first = |waits: Option<&str>, tried| FirstSteps {
            waits: waits.map(String::from),
            tries: vec![("Say “open Notes”".into(), tried), ("Mute me".into(), false)],
        };
        let at = |ms: u64| world.start + Duration::from_millis(ms);
        let [now, soon, later] = [0, 300, 800].map(at);
        world.stage.first_steps(Some(&first(Some("Getting ready"), false)), now);
        world.frame(AWAY, 200);
        let corner = |high: f64| Rect::new(MAIN.area.w - 16.0 - 380.0, 40.0, 380.0, high);
        assert_eq!(world.list(), corner(104.0), "one line more");
        world.stage.first_steps(Some(&first(None, false)), soon);
        world.frame(AWAY, 300);
        world.frame(AWAY, 700);
        let corner = corner(76.0);
        assert_eq!(world.list(), corner);
        let window = world.window_at(LIST).windowNumber();
        world.stage.first_steps(Some(&first(None, true)), later);
        world.frame(AWAY, 1500);
        assert_eq!((world.list(), world.window_at(LIST).windowNumber()), (corner, window));
        autoreleasepool(|_| {
            let close = buttons(&world.window_at(LIST).contentView().unwrap()).remove(0);
            // SAFETY: a click on it comes from nobody in particular.
            unsafe { close.performClick(None) };
        });
        assert_eq!(world.touch(), Some(Touch::DismissFirstSteps));
        world.touched(&Touch::DismissFirstSteps, 1600);
        world.frame(AWAY, 1600);
        assert_eq!(world.windows_at(LIST).len(), 0);
    }

    fn the_pointer_that_lay_there_does_not_hold_what_is_new(marker: MainThreadMarker) {
        let new = WhatsNew {
            title: "What’s new".into(),
            tries: vec![("Say “one”".into(), false)],
            talk: None,
        };
        let there = MAIN.area.center();
        let nearby = Point::new(there.x + 5.0, there.y);
        let mut world = World::new(marker);
        world.stage.whats_new(Some(&new), world.start);
        world.frame(there, 700);
        world.frame(there, 30_000);
        assert_eq!(world.touch(), None, "nobody has it there");
        world.frame(nearby, 30_100);
        assert_eq!(world.touch(), Some(Touch::Over(Some(Waits::News))));
        world.touched(&Touch::Over(Some(Waits::News)), 30_100);
        world.frame(nearby, 90_000);
        assert_eq!(world.windows_at(LIST).len(), 1, "they read it");
        // `AWAY` is on this card.
        world.frame(there.moved(-600.0, 0.0), 90_100);
        assert_eq!(world.touch(), Some(Touch::Over(None)));
    }

    fn what_voice_over_finds_in_a_list(marker: MainThreadMarker) {
        let mut world = World::new(marker);
        world.label(Label::Working, 0);
        world.plan(&STEPS, 1, 0);
        world.frame(AWAY, 700);
        // What each part says, and where it is on the card. Whoever has a view
        // keeps its window.
        let found = |world: &World| {
            autoreleasepool(|_| {
                let around = world.window_at(LIST).contentView().unwrap();
                let view = around.subviews().objectAtIndex(0);
                assert_eq!(view.accessibilityLabel().unwrap().to_string(), "Dardo's list");
                let mut lines = Vec::new();
                texts_in(&view, &mut lines);
                let area = world.list();
                let place = |line: &NSView| {
                    let line = line.accessibilityFrame();
                    [line.origin.x - area.x, MAIN.area.h - line.max().y - area.y]
                };
                let says = |line: &NSView| line.accessibilityLabel().unwrap().to_string();
                lines.iter().map(|line| (says(line), place(line))).collect::<Vec<_>>()
            })
        };
        let says = |found: &[(String, [f64; 2])]| found.iter().map(|(says, _)| says.clone()).collect::<Vec<_>>();
        let first = found(&world);
        assert_eq!(
            says(&first),
            [
                "Find the invoice, done",
                "Copy the total, in progress",
                "Write it to Ana"
            ]
        );
        let places: Vec<_> = first.iter().map(|(_, place)| *place).collect();
        assert_eq!(places, [[18.0, 13.5], [18.0, 41.5], [18.0, 69.5]]);
        world.plan(&STEPS, 2, 800);
        world.frame(AWAY, 800);
        assert_eq!(
            says(&found(&world)),
            [
                "Find the invoice, done",
                "Copy the total, done",
                "Write it to Ana, in progress"
            ]
        );

        world.plan(&[&STEPS[..], &["+Book the court"]].concat(), 2, 850);
        world.frame(AWAY, 850);
        assert_eq!(says(&found(&world))[3], "Book the court, waiting");

        // It begins where one begins to read, and its X is at the other side.
        world.plan(&["افتح الميزانية", "أرسلها إلى Ana"], 0, 900);
        world.frame(AWAY, 1700);
        let close = button_of(&world.window_at(LIST), "Close the list");
        assert_eq!(close.x - world.list().x, 11.0 + 13.0);
        assert!(found(&world).iter().all(|(_, [x, _])| *x >= 18.0));

        // A reason that comes while the list is out is on it, too. This one has no room beside
        // the words.
        const WHY: &str = "Ana has it already, and she sends it to all of them on Monday";
        let skipped = |why: &str| PlanUpdated {
            skipped: vec![StepWhy {
                step: 0,
                why: why.into(),
            }],
            ..to_do(&STEPS, 1)
        };
        let mut highs = Vec::new();
        for (why, ms) in [("", 2000), (WHY, 3000)] {
            let now = world.start + Duration::from_millis(ms);
            world.stage.plan(&skipped(why), now);
            world.stage.touched(&Touch::OpenPlan, now);
            world.frame(AWAY, ms);
            world.frame(AWAY, ms + 500);
            highs.push(world.list().h);
        }
        assert!(highs[1] > highs[0], "{highs:?}");
    }

    /// The views that are words, from the top to the bottom.
    fn texts_in(view: &NSView, found: &mut Vec<Retained<NSView>>) {
        for part in view.subviews() {
            // SAFETY: a constant of AppKit.
            if part.accessibilityRole().as_deref() == Some(unsafe { NSAccessibilityStaticTextRole }) {
                found.push(part);
            } else {
                texts_in(&part, found);
            }
        }
    }

    fn a_long_list_fits_on_its_display(marker: MainThreadMarker) {
        let long = "Look for the invoice of November in the mails that Ana has sent, and copy its total";
        let small = Display {
            area: Rect::new(0.0, 0.0, 1024.0, 640.0),
            ..MAIN
        };
        for (display, high) in [(MAIN, 460.0..470.0), (small, 400.0..600.0)] {
            autoreleasepool(|_| {
                let mut world = World::new(marker);
                world.desk.have_displays(&[display]);
                let text_size = if display == small {
                    TextSize::ExtraLarge
                } else {
                    TextSize::Standard
                };
                world.stage.choose(Choices {
                    text_size,
                    ..Choices::default()
                });
                world.label(Label::Working, 0);
                world.plan(&[long; 9], 4, 0);
                world.frame(AWAY, 700);
                let list = world.list_on(display);
                assert!(high.contains(&list.h), "{list:?}");
                assert!(list.x >= 16.0 && list.y >= 40.0 && list.right() <= display.area.w - 16.0);
                assert!(list.bottom() <= display.area.h - 16.0, "{list:?}");
            });
        }
    }

    fn a_list_costs_nothing_at_rest(marker: MainThreadMarker) {
        let mut world = World::new(marker);
        world.label(Label::Working, 0);
        world.plan(&STEPS, 0, 0);
        let start = world.start;
        let at = |ms: u64| start + Duration::from_millis(ms);
        assert_eq!(world.frame(AWAY, 100), Some(at(100)), "it comes");
        assert_eq!(world.frame(AWAY, 700), Some(at(800)), "the companion has a button then");
        world.frame(AWAY, 800);
        assert_eq!(world.frame(AWAY, 920), Some(at(1860)), "then it folds");
        for ms in [1860, 2079] {
            assert_eq!(world.frame(AWAY, ms), Some(at(ms)), "after {ms} ms");
        }
        assert_eq!(world.frame(AWAY, 2080), None, "it has folded");
        world.plan(&STEPS, 1, 3000);
        assert_eq!(world.frame(AWAY, 3000), Some(at(3000)), "the bar crosses one off");
        // How long that takes, and the next one after it, the painter knows.
        for ms in (3000..5000).step_by(10) {
            world.frame(AWAY, ms);
        }
        assert_eq!(world.frame(AWAY, 5000), None);

        // The same on the list while that is out.
        world.touched(&Touch::OpenPlan, 6000);
        for ms in [6000, 6240, 7000] {
            world.frame(AWAY, ms);
        }
        assert_eq!(world.frame(AWAY, 7100), None, "it stays");
        world.plan(&STEPS, 2, 8000);
        for ms in [8000, 8300, 9200] {
            assert_eq!(
                world.frame(AWAY, ms),
                Some(at(ms)),
                "one is crossed off, and its line cools down"
            );
        }
        for ms in (9200..10_000).step_by(10) {
            world.frame(AWAY, ms);
        }
        assert_eq!(world.frame(AWAY, 10_000), None, "the window server moves the sign");
        world.label(Label::Listening, 11_000);
        world.frame(AWAY, 11_000);
        assert_eq!(
            world.frame(AWAY, 11_180),
            Some(at(71_000)),
            "it waits a minute for a word"
        );
        assert_eq!(world.own.drawings(), BTreeSet::new(), "the model knows its list");
    }

    const TO_DO: [&str; 4] = ["Buy milk", "Call the dentist", "Look at the bill", "Book the court"];

    /// One of its buttons.
    fn press(window: &NSWindow, says: &str) {
        autoreleasepool(|_| {
            let mut buttons = buttons(&window.contentView().unwrap()).into_iter();
            let button = buttons.find(|button| button.accessibilityLabel().unwrap().to_string() == says);
            // SAFETY: a click on it comes from nobody in particular.
            unsafe { button.unwrap_or_else(|| panic!("no {says}")).performClick(None) };
        });
    }

    /// What VoiceOver reads on a card, from the top to the bottom.
    fn read_on(window: &NSWindow) -> Vec<String> {
        autoreleasepool(|_| {
            let mut lines = Vec::new();
            texts_in(&window.contentView().unwrap(), &mut lines);
            let says = |line: &Retained<NSView>| line.accessibilityLabel().unwrap().to_string();
            lines.iter().map(says).collect()
        })
    }

    fn what_they_have_to_do_has_the_corner(marker: MainThreadMarker) {
        let mut world = World::new(marker);
        world.has_to_do(&TO_DO[..3], 0);
        world.frame(AWAY, 0);
        assert_eq!(world.windows_at(LIST).len(), 0, "they knew that");
        world.has_to_do(&TO_DO, 100);
        world.frame(AWAY, 100);
        world.frame(AWAY, 800);
        // The title, a line for each thing, and what is between them.
        let high = 9.5 + 24.0 + 4.0 * 7.0 + 4.0 * 21.0 + 13.5;
        let corner = Rect::new(MAIN.area.w - 16.0 - 380.0, 40.0, 380.0, high);
        assert_eq!(world.list(), corner);
        assert_eq!(
            read_on(&world.window_at(LIST)),
            [
                "My list",
                "Buy milk",
                "Call the dentist",
                "Look at the bill",
                "Book the court, new"
            ]
        );
        let window = world.window_at(LIST).windowNumber();
        world.frame(AWAY, 3100);
        assert_eq!(read_on(&world.window_at(LIST))[4], "Book the court");
        world.has_to_do(&TO_DO[1..], 4000);
        world.frame(AWAY, 4000);
        world.frame(AWAY, 4600);
        assert_eq!((world.list(), world.window_at(LIST).windowNumber()), (corner, window));
        assert_eq!(read_on(&world.window_at(LIST))[1], "Buy milk, done");
        world.frame(AWAY, 12_000);
        assert_eq!(world.windows_at(LIST).len(), 0, "it goes by itself");
        let name = world.small_window().unwrap().accessibilityIdentifier();
        assert_eq!(name.unwrap().to_string(), OVERLAY_ID, "the agent hears nothing of it");
    }

    fn what_they_have_to_do_goes_below_the_steps(marker: MainThreadMarker) {
        let mut world = World::new(marker);
        world.has_to_do(&TO_DO[..3], 0);
        world.has_to_do(&TO_DO, 100);
        world.frame(AWAY, 100);
        world.frame(AWAY, 800);
        let alone = world.list();
        world.label(Label::Working, 1000);
        world.plan(&STEPS, 0, 1000);
        world.frame(AWAY, 1000);
        world.frame(AWAY, 1800);
        let [steps, theirs] = world.lists()[..] else {
            panic!("both are there")
        };
        assert_eq!((alone.x, alone.y), (BAR.x, BAR.y));
        assert_eq!((world.bar(), steps), (Some(BAR), hangs(104.0)), "they have the corner");
        assert_eq!(
            (theirs.x, theirs.y, theirs.h),
            (alone.x, steps.bottom() + 12.0, alone.h)
        );
        world.draw_at("answer \"It is **done**.\"", MAIN, 2000);
        world.frame(AWAY, 2000);
        world.frame(AWAY, 2700);
        let answer = world.answer();
        assert_eq!((answer.right(), answer.y), (alone.right(), theirs.bottom() + 12.0));
        assert_eq!(world.lists(), [steps, theirs]);
    }

    fn the_user_closes_what_they_have_to_do(marker: MainThreadMarker) {
        let mut world = World::new(marker);
        world.stage.choose(Choices {
            shown_in: Written::of("es"),
            ..Choices::default()
        });
        world.has_to_do(&TO_DO, 0);
        assert!(world.stage.show_to_do(world.start));
        world.frame(AWAY, 0);
        world.frame(AWAY, 700);
        assert_eq!(read_on(&world.window_at(LIST))[0], "Mi lista");
        let on = world.list().center();
        let through = |world: &World| world.window_at(LIST).ignoresMouseEvents();
        world.moved(on, true, 710);
        assert!(through(&world), "that is a click of the agent");
        world.moved(on, false, 720);
        assert!(!through(&world));
        let over = world.touch().unwrap();
        assert_eq!(over, Touch::Over(Some(Waits::ToDo)));
        world.touched(&over, 720);
        world.frame(on, 60_000);
        assert_eq!(world.windows_at(LIST).len(), 1, "they read it");
        // Its X has the same middle as the title.
        let close = autoreleasepool(|_| button_of(&world.window_at(LIST), "Cerrar la lista"));
        assert_eq!((world.list().right() - close.x, close.y - world.list().y), (24.0, 21.5));
        press(&world.window_at(LIST), "Cerrar la lista");
        assert_eq!(world.touch(), Some(Touch::DismissToDo));
        world.touched(&Touch::DismissToDo, 60_100);
        world.frame(AWAY, 60_100);
        assert_eq!(world.windows_at(LIST).len(), 0, "at once");
        world.frame(AWAY, 60_300);
        assert!(world.small().is_some(), "and it is small again");
    }

    fn what_does_not_fit_is_counted(marker: MainThreadMarker) {
        let mut world = World::new(marker);
        let all: Vec<String> = (1..=12).map(|number| format!("Thing {number}")).collect();
        let all: Vec<&str> = all.iter().map(String::as_str).collect();
        world.has_to_do(&all[..11], 0);
        world.has_to_do(&all, 100);
        world.frame(AWAY, 100);
        world.frame(AWAY, 800);
        let seen = read_on(&world.window_at(LIST));
        assert_eq!((seen.len(), &*seen[6], &*seen[7]), (8, "Thing 12, new", "6 more"));
        let high = 9.5 + 24.0 + 7.0 * 7.0 + 7.0 * 21.0 + 13.5;
        assert_eq!(world.list().h, high, "as high as with seven lines");
    }

    fn what_is_small_is_in_the_other_corner(marker: MainThreadMarker) {
        let mut world = World::new(marker);
        world.has_to_do(&TO_DO, 0);
        world.frame(AWAY, 0);
        world.frame(AWAY, 200);
        let small = world.small().unwrap();
        assert_eq!((small.right(), small.bottom(), small.h), (1496.0, 966.0, 33.0));
        assert!(small.w > 100.0 && small.w < 190.0, "{small:?}: no wider than its words");
        let long = "Look for the invoice of November in the mails that Ana has sent, and copy its total";
        world.has_to_do(&[long, TO_DO[0]], 1000);
        world.touched(&Touch::DismissToDo, 1100);
        for ms in [1100, 1400] {
            world.frame(AWAY, ms);
        }
        let wide = world.small().unwrap();
        assert_eq!((wide.right(), wide.h), (1496.0, 33.0));
        assert!(wide.w > 260.0 && wide.w < 320.0, "{wide:?}: it ends in dots");

        // It is on the display where they work.
        let left = Point::new(-500.0, 600.0);
        world.frame(left, 2000);
        world.frame(left, 2200);
        let there = world.small().unwrap();
        assert_eq!(
            (there.right(), there.bottom()),
            (LEFT.area.right() - 16.0, LEFT.area.bottom() - 16.0)
        );
        world.moved(AWAY, true, 3000);
        world.moved(AWAY, true, 3200);
        assert_eq!(world.small(), Some(there), "it does not follow the agent");

        for text_size in [TextSize::Large, TextSize::ExtraLarge] {
            world.stage.choose(Choices {
                text_size,
                ..Choices::default()
            });
            world.frame(AWAY, 4000);
            world.frame(AWAY, 4200);
            let large = world.small().unwrap();
            assert_eq!((large.right(), large.bottom()), (1496.0, 966.0), "{text_size:?}");
            assert!(large.h > 33.0 && large.w > there.w, "{text_size:?}");
        }
    }

    fn a_click_of_the_user_opens_what_is_small(marker: MainThreadMarker) {
        let mut world = World::new(marker);
        world.has_to_do(&TO_DO, 0);
        world.frame(AWAY, 0);
        world.frame(AWAY, 200);
        let on = world.small().unwrap().center();
        let through = |world: &World| world.small_window().unwrap().ignoresMouseEvents();
        assert!(through(&world));
        world.moved(on, true, 300);
        assert!(through(&world), "Dardo has brought the pointer there");
        world.moved(on, false, 400);
        assert!(!through(&world), "the user has");
        autoreleasepool(|_| {
            let window = world.small_window().unwrap();
            assert!(!window.canBecomeKeyWindow() && !window.canBecomeMainWindow());
            for kind in [NSEventType::LeftMouseDown, NSEventType::LeftMouseUp] {
                window.sendEvent(&posted_click(&click(&window, kind, on)));
            }
        });
        assert_eq!(world.touch(), None, "a click of the agent is for what lies under it");
        press(&world.small_window().unwrap(), "Buy milk, +3");
        assert_eq!(world.touch(), Some(Touch::OpenToDo));
        world.touched(&Touch::OpenToDo, 500);
        world.frame(on, 500);
        world.frame(on, 1200);
        assert_eq!((world.lists().len(), world.small()), (1, None), "all of it instead");

        // Something short that the agent is at comes in its place.
        world.touched(&Touch::DismissToDo, 2000);
        world.label(Label::Working, 2000);
        world.plan(&COURT, 1, 2000);
        world.touched(&Touch::DismissPlan, 2100);
        world.frame(AWAY, 2100);
        world.frame(AWAY, 2400);
        press(&world.small_window().unwrap(), "Book the court, in progress");
        assert_eq!(world.touch(), Some(Touch::OpenPlan));
        world.touched(&Touch::OpenPlan, 2500);
        world.frame(AWAY, 2500);
        world.frame(AWAY, 3200);
        assert_eq!(world.list().h, 36.0);
        press(&world.small_window().unwrap(), "Buy milk, +3");
        assert_eq!(world.touch(), Some(Touch::OpenToDo), "it is their own list again");

        // A long one has its bar, whether they see its list or not.
        world.plan(&[], 0, 4000);
        world.plan(&STEPS, 1, 4000);
        for ms in [4000, 4500, 9000] {
            world.frame(AWAY, ms);
            assert_eq!(world.bar(), Some(BAR), "after {ms} ms");
            press(&world.small_window().unwrap(), "Buy milk, +3");
            assert_eq!(world.touch(), Some(Touch::OpenToDo), "after {ms} ms");
        }
    }

    fn the_user_hides_what_is_small(marker: MainThreadMarker) {
        const HIDE: &str = "Hide it until something changes";
        let mut world = World::new(marker);
        world.has_to_do(&TO_DO, 0);
        world.frame(AWAY, 0);
        world.frame(AWAY, 1000);
        let small = world.small().unwrap();
        let hide = autoreleasepool(|_| button_of(&world.small_window().unwrap(), HIDE));
        assert_eq!(
            (small.right() - hide.x, hide.y - small.y),
            (16.5, 16.5),
            "in the middle of its round end"
        );
        let seen = |world: &World| {
            autoreleasepool(|_| buttons(&world.small_window().unwrap().contentView().unwrap())[1].alphaValue())
        };
        for (pointer, is_posted, ms, share) in [
            (AWAY, false, 1000, 0.0),
            (small.center(), true, 1000, 0.0),
            (small.center(), false, 1000, 0.0),
            (small.center(), false, 1060, 0.5),
            (small.center(), false, 1120, 1.0),
            (AWAY, false, 1300, 1.0),
            (AWAY, false, 1480, 0.0),
        ] {
            world.moved(pointer, is_posted, ms);
            assert_eq!(seen(&world), share, "after {ms} ms");
        }
        press(&world.small_window().unwrap(), HIDE);
        assert_eq!(world.touch(), Some(Touch::HideSmall));
        world.touched(&Touch::HideSmall, 2000);
        world.frame(AWAY, 2000);
        world.frame(AWAY, 2200);
        assert_eq!(world.windows_at(DRAWINGS).len(), 0);
        world.has_to_do(&TO_DO[1..], 3000);
        world.touched(&Touch::DismissToDo, 3100);
        world.frame(AWAY, 3100);
        world.frame(AWAY, 3300);
        assert!(world.small().is_some(), "it is another list now");
    }

    fn what_is_small_makes_room(marker: MainThreadMarker) {
        type Shows = fn(&mut World);
        let shows: [(&str, Shows, Point); 3] = [
            (
                "a drawing",
                |world| world.draw_at("box 1300 900 150 60", MAIN, 1000),
                AWAY,
            ),
            (
                "a picture of the screen",
                |world| {
                    let now = world.start + Duration::from_millis(1000);
                    world.stage.copied(&icon(512), now);
                },
                AWAY,
            ),
            (
                "what the companion says",
                |world| {
                    let now = world.start + Duration::from_millis(1000);
                    world.stage.say("It is on the second page of the invoice.", now);
                },
                Point::new(1502.0, 960.0),
            ),
        ];
        for (what, show, pointer) in shows {
            autoreleasepool(|_| {
                let mut world = World::new(marker);
                world.has_to_do(&TO_DO, 0);
                world.frame(pointer, 0);
                world.frame(pointer, 900);
                let small = world.small();
                assert!(small.is_some(), "before {what}");
                show(&mut world);
                for ms in [1000, 1800, 2100] {
                    world.frame(pointer, ms);
                }
                assert_eq!(world.small(), None, "for {what}");
                for ms in [40_000, 40_100, 41_000, 41_300] {
                    world.frame(pointer, ms);
                }
                assert_eq!(world.small(), small, "after {what}");
            });
        }
    }

    fn what_is_small_is_over_no_film(marker: MainThreadMarker) {
        let mut world = World::new(marker);
        world.has_to_do(&TO_DO, 0);
        world.frame(AWAY, 0);
        world.frame(AWAY, 200);
        let small = world.small();
        assert!(small.is_some());
        world.desk.open_window(1, 10, MAIN.area);
        world.overlay.looks_different();
        world.frame(AWAY, 1000);
        world.frame(AWAY, 1200);
        assert_eq!(world.windows_at(DRAWINGS).len(), 0);
        let left = Point::new(-500.0, 600.0);
        world.frame(left, 2000);
        world.frame(left, 2200);
        assert!(world.small().is_some(), "the film is on another display");
        world.desk.close_window(1);
        world.overlay.looks_different();
        world.frame(AWAY, 3000);
        world.frame(AWAY, 3200);
        assert_eq!(world.small(), small);
    }

    fn what_is_small_does_not_come_up_under_the_pointer(marker: MainThreadMarker) {
        let mut world = World::new(marker);
        let there = Point::new(1450.0, 950.0);
        world.has_to_do(&TO_DO, 0);
        world.frame(there, 0);
        world.frame(there, 300);
        assert_eq!(world.small(), None, "they are at something there");
        world.frame(AWAY, 400);
        world.frame(AWAY, 600);
        let small = world.small();
        assert!(small.is_some());
        world.frame(there, 700);
        world.frame(there, 900);
        assert_eq!(world.small(), small, "now they come for it");
    }

    fn what_is_small_costs_nothing_at_rest(marker: MainThreadMarker) {
        let mut world = World::new(marker);
        world.has_to_do(&TO_DO, 0);
        let at = |ms: u64| Some(world.start + Duration::from_millis(ms));
        assert_eq!(world.frame(AWAY, 0), at(0), "it fades in");
        for ms in [1000, 60_000, 3_600_000] {
            assert_eq!(world.frame(AWAY, ms), None, "after {ms} ms");
        }
        assert_eq!(world.own.drawings(), BTreeSet::new(), "the agent has not drawn it");
    }

    /// It moves only when it comes and when it goes.
    fn what_begins_by_itself_is_seen_for_a_moment(marker: MainThreadMarker) {
        let begins = || {
            let mut world = World::new(marker);
            world.frame(AWAY, 0);
            world.stage.goes_on_at(Some(Point::new(1000.0, 12.0)));
            let now = world.start + Duration::from_millis(1000);
            world.stage.begins(
                "r_1",
                "Every 10 min: See whether Ada has written",
                Some("Messages"),
                now,
            );
            world
        };
        autoreleasepool(|_| {
            let world = begins();
            for (ms, next) in [(1000, 1000), (1259, 1259), (1260, 3600), (3600, 3600), (3999, 3999)] {
                let next = world.start + Duration::from_millis(next);
                assert_eq!(world.frame(AWAY, ms), Some(next), "after {ms} ms");
            }
            assert_eq!(world.frame(AWAY, 4000), None);
            assert_eq!(world.windows_at(DRAWINGS).len(), 0);
            assert_eq!(world.own.drawings(), BTreeSet::new(), "the agent has not drawn it");
        });

        let mut world = begins();
        world.frame(BAR.center(), 1000);
        world.frame(BAR.center(), 1300);
        let window = world.window_at(DRAWINGS);
        assert!(window.ignoresMouseEvents() && !window.canBecomeKeyWindow());
        assert_eq!(world.touch(), None, "clicks fall through it");
    }

    /// Its ring turns, its glass grows, and then it costs nothing until it goes.
    fn what_it_has_kept_is_seen_for_a_moment(marker: MainThreadMarker) {
        let mut world = World::new(marker);
        let start = world.start;
        let at = |ms: u64| start + Duration::from_millis(ms);
        world.stage.kept("Saving", "Saved: I take the train", ADA, at(1000));
        for (ms, next) in [
            (1000, 1000),
            (2299, 2299),
            (2300, 2300),
            (3199, 3199),
            (3200, 5500),
            (5700, 5700),
        ] {
            assert_eq!(world.frame(BAR.center(), ms), Some(at(next)), "after {ms} ms");
        }
        assert_eq!(world.touch(), None, "the pointer has been there before it came");
        let window = world.window_at(DRAWINGS);
        assert!(!window.canBecomeKeyWindow());
        drop(window);
        assert_eq!(world.frame(BAR.center(), 5900), None, "the pointer does not hold it");
        assert_eq!(world.windows_at(DRAWINGS).len(), 0);
    }

    const ADA: &str = "Dardo knows about Ada";

    /// It looks like no button. While the pointer is on it, it stays.
    fn a_press_on_what_it_has_kept_opens_it(marker: MainThreadMarker) {
        let mut world = World::new(marker);
        let start = world.start;
        world.stage.kept("Saving", "Saved: Ada", ADA, start);
        for ms in [0, 700] {
            world.frame(AWAY, ms);
        }
        let on = world.found().unwrap().center();
        let through = |world: &World| world.small_window().unwrap().ignoresMouseEvents();
        world.moved(on, false, 800);
        assert!(through(&world), "it does not say yet what it keeps");
        world.frame(on, 1300);
        assert!(!through(&world), "and now it does");
        assert_eq!(world.touch(), Some(Touch::Over(Some(Waits::Found(start)))));
        world.touched(&Touch::Over(Some(Waits::Found(start))), 1300);
        world.frame(on, 60_000);
        assert_eq!(
            world.windows_at(DRAWINGS).len(),
            1,
            "it waits as long as they are there"
        );
        world.moved(on, true, 60_010);
        assert!(through(&world), "Dardo has brought the pointer there");
        world.moved(on, false, 60_020);
        while world.touch().is_some() {}
        autoreleasepool(|_| {
            let window = world.small_window().unwrap();
            assert!(!window.canBecomeKeyWindow() && !window.canBecomeMainWindow());
            let around = window.contentView().unwrap();
            let all = buttons(&around).remove(0);
            assert_eq!(all.toolTip(), None, "they have read all of it");
            assert_eq!(all.bounds().size, around.subviews().lastObject().unwrap().bounds().size);
            // Who cannot see it finds one button, and hears what it says.
            let mut found = Vec::new();
            presses_in(&around, &mut found);
            let found: Vec<&str> = found.iter().map(|(name, _)| &**name).collect();
            assert_eq!(found, ["Saved: Ada"]);
            for kind in [NSEventType::LeftMouseDown, NSEventType::LeftMouseUp] {
                let place = button_of(&window, "Saved: Ada");
                window.sendEvent(&posted_click(&click(&window, kind, place)));
            }
        });
        assert_eq!(world.touch(), None, "a click of the agent is for what lies under it");
        press(&world.small_window().unwrap(), "Saved: Ada");
        let opens = Touch::See(ADA.into());
        assert_eq!(world.touch().as_ref(), Some(&opens));
        world.touched(&opens, 61_000);
        for ms in [61_000, 61_400] {
            world.frame(on, ms);
        }
        assert_eq!(world.windows_at(DRAWINGS).len(), 0, "and it goes");
        let long = "Saved: My sister Marta is a vegetarian and comes for lunch on Thursdays";
        world.stage.kept("Saving", long, ADA, start + Duration::from_secs(62));
        world.frame(AWAY, 62_000);
        let all = autoreleasepool(|_| {
            let around = world.small_window().unwrap().contentView().unwrap();
            buttons(&around)[0].toolTip().map(|all| all.to_string())
        });
        assert_eq!(all.as_deref(), Some(long), "the rest of it is where the pointer is");
    }

    const FOUND: &str = "Ada has written";

    fn what_it_has_found_is_where_the_bar_is(marker: MainThreadMarker) {
        let mut world = World::new(marker);
        let start = world.start;
        let at = |ms: u64| Some(start + Duration::from_millis(ms));
        world.finds(FOUND, 0);
        assert_eq!(world.frame(AWAY, 0), at(0), "it comes down");
        assert_eq!(world.frame(AWAY, 1000), at(20_000), "and waits for them");
        let found = world.found().unwrap();
        assert_eq!((found.right(), found.y, found.h), (BAR.right(), BAR.y, BAR.h));
        assert!(
            found.w > 240.0 && found.w < 340.0,
            "{found:?}: no wider than what it says"
        );

        let long = "Ada has written that the court is booked for Monday, and wants to know who brings the balls";
        world.finds(long, 2000);
        world.frame(AWAY, 2000);
        assert_eq!(world.windows_at(DRAWINGS).len(), 1, "it takes its place");
        assert_eq!(world.found(), Some(BAR), "no wider than the bar");
        assert_eq!(world.frame(AWAY, 22_100), at(22_100), "it leaves");
        assert_eq!(world.frame(AWAY, 22_400), None);
        assert_eq!(world.windows_at(DRAWINGS).len(), 0);
    }

    fn what_is_over_waits_until_they_put_it_away(marker: MainThreadMarker) {
        let mut world = World::new(marker);
        let start = world.start;
        let at = |ms: u64| start + Duration::from_millis(ms);
        world.stage.found("r_1", FOUND, None, false, start);
        world.frame(AWAY, 0);
        assert_eq!(world.frame(AWAY, 1000), None, "it costs nothing at rest");
        let first = world.found().unwrap();
        // What comes again covers it for a while, and then it is back.
        world
            .stage
            .found("r_2", "Get up and walk a little", None, true, at(2000));
        world.frame(AWAY, 2000);
        assert_eq!(world.frame(AWAY, 3000), Some(at(22_000)));
        assert!(world.found().unwrap().w > first.w);
        for ms in [22_000, 22_399, 22_400, 23_400] {
            world.frame(AWAY, ms);
            assert_eq!(world.windows_at(DRAWINGS).len(), 1, "at {ms} ms");
        }
        assert_eq!(world.found(), Some(first));
        world.touched(&Touch::DismissFound, 600_000);
        world.frame(AWAY, 600_000);
        assert_eq!(world.frame(AWAY, 600_400), None);
        assert_eq!(world.windows_at(DRAWINGS).len(), 0);
    }

    fn the_user_opens_what_it_has_found_or_closes_it(marker: MainThreadMarker) {
        let buttons = [
            ("Close", Touch::DismissFound),
            ("See it", Touch::See("Messages".into())),
            ("See it", Touch::SeeDone),
        ];
        for (says, touch) in &buttons {
            let mut world = World::new(marker);
            match touch {
                Touch::SeeDone => world.stage.done_behind(Some(FOUND), "Messages", world.start),
                _ => world.finds(FOUND, 0),
            }
            world.frame(AWAY, 0);
            world.frame(AWAY, 700);
            let on = world.found().unwrap().center();
            let through = |world: &World| world.small_window().unwrap().ignoresMouseEvents();
            assert!(through(&world));
            world.moved(on, true, 710);
            assert!(through(&world), "Dardo has brought the pointer there");
            world.moved(on, false, 720);
            assert!(!through(&world), "the user has");
            assert_eq!(world.touch(), Some(Touch::Over(Some(Waits::Found(world.start)))));
            autoreleasepool(|_| {
                let window = world.small_window().unwrap();
                assert!(!window.canBecomeKeyWindow() && !window.canBecomeMainWindow());
                let place = button_of(&window, says);
                assert_eq!(place.y, on.y);
                for kind in [NSEventType::LeftMouseDown, NSEventType::LeftMouseUp] {
                    window.sendEvent(&posted_click(&click(&window, kind, place)));
                }
                // Who cannot see it finds the words, and both of the buttons in them.
                let around = window.contentView().unwrap();
                let words = around.subviews().lastObject().unwrap();
                assert_eq!(words.accessibilityLabel().unwrap().to_string(), FOUND);
                let mut found = Vec::new();
                presses_in(&around, &mut found);
                let mut found: Vec<&str> = found.iter().map(|(name, _)| &**name).collect();
                found.sort_unstable();
                assert_eq!(found, ["Close", "See it"]);
            });
            assert_eq!(world.touch(), None, "a click of the agent is for what lies under it");
            press(&world.small_window().unwrap(), says);
            assert_eq!(world.touch().as_ref(), Some(touch));
            world.touched(touch, 1000);
            world.frame(on, 1000);
            world.frame(on, 1400);
            assert_eq!(world.windows_at(DRAWINGS).len(), 0, "{says}");
        }
        // Nobody knows where they could see that.
        let mut world = World::new(marker);
        world.stage.found("r_1", "Get up", None, true, world.start);
        world.frame(AWAY, 0);
        let mut found = Vec::new();
        autoreleasepool(|_| presses_in(&world.small_window().unwrap().contentView().unwrap(), &mut found));
        assert_eq!(found.len(), 1);
    }

    /// All that is there goes below what was there before.
    fn what_it_has_found_goes_below_the_lists(marker: MainThreadMarker) {
        let mut world = World::new(marker);
        let (below_the_bar, below_the_list) = (BAR.bottom() + 12.0, hangs(104.0).bottom() + 12.0);
        world.label(Label::Working, 0);
        world.plan(&STEPS, 0, 0);
        for ms in [0, 700] {
            world.frame(AWAY, ms);
        }
        world.finds(FOUND, 1000);
        world.frame(AWAY, 1000);
        let first = world.found().unwrap();
        assert_eq!((first.right(), first.y), (BAR.right(), below_the_list));
        for ms in [1860, 2080, 3000] {
            world.frame(AWAY, ms);
        }
        assert_eq!(world.windows_at(LIST).len(), 0, "it has folded");
        assert_eq!(world.found(), Some(first), "nobody pulls it away from who reads it");

        world.finds("Grace has written", 4000);
        world.frame(AWAY, 4000);
        assert_eq!(
            world.found().unwrap().y,
            below_the_bar,
            "another one goes below the bar"
        );
        world.touched(&Touch::OpenPlan, 5000);
        let high = [5000, 5010, 5110, 5210].map(|ms| {
            world.frame(AWAY, ms);
            world.found().unwrap().y
        });
        assert_eq!((high[1], high[3]), (below_the_bar, below_the_list));
        assert!(
            high[2] > below_the_bar && high[2] < below_the_list,
            "it makes room softly: {high:?}"
        );
        world.draw_at("answer \"It is **done**.\"", MAIN, 6000);
        world.frame(AWAY, 6000);
        assert_eq!(world.answer().y, world.found().unwrap().bottom() + 12.0);
    }

    fn what_it_has_found_makes_room_for_the_agent(marker: MainThreadMarker) {
        let mut world = World::new(marker);
        let start = world.start;
        let at = |ms: u64| start + Duration::from_millis(ms);
        world.label(Label::Working, 0);
        world.finds(FOUND, 0);
        for ms in [0, 1000] {
            world.frame(AWAY, ms);
        }
        let place = world.found();
        let on = place.unwrap().center();
        let seen = |world: &World, ms: u64| {
            world.frame(AWAY, ms);
            world.small_window().unwrap().alphaValue()
        };
        world.stage.fly(on, at(2000));
        assert_eq!([2000, 2090, 2180].map(|ms| seen(&world, ms)), [1.0, 0.5, 0.0]);
        world.frame(on, 2200);
        assert!(world.small_window().unwrap().ignoresMouseEvents());
        assert_eq!(
            (world.found(), world.touch()),
            (place, None),
            "nobody has the pointer on it"
        );
        world.stage.fly(AWAY, at(3000));
        assert_eq!([3000, 3060, 3120].map(|ms| seen(&world, ms)), [0.0, 0.5, 1.0]);
    }

    /// And it costs nothing at rest.
    fn what_it_has_found_waits_for_the_pointer(marker: MainThreadMarker) {
        let mut world = World::new(marker);
        world.stage.choose(Choices {
            follows_pointer: false,
            ..Choices::default()
        });
        let start = world.start;
        let at = |ms: u64| Some(start + Duration::from_millis(ms));
        let there = Point::new(BAR.right() - 200.0, BAR.center().y);
        world.finds(FOUND, 0);
        for ms in [0, 1000] {
            world.frame(there, ms);
        }
        assert_eq!(world.touch(), None, "the pointer lay there before it came");
        let minds = |world: &World, pointer: Point| {
            world.desk.point(pointer);
            world.overlay.feels_pointer()
        };
        let on = there.moved(5.0, 0.0);
        assert!(minds(&world, on), "they come for it");
        world.frame(on, 2000);
        let over = Touch::Over(Some(Waits::Found(start)));
        assert_eq!(world.touch().as_ref(), Some(&over));
        world.touched(&over, 2000);
        assert_eq!(world.frame(on, 60_000), None, "for as long as they want");
        assert!(!minds(&world, on.moved(20.0, 5.0)), "it is there already");
        let beside = Point::new(world.found().unwrap().x - 10.0, on.y);
        assert!(minds(&world, beside), "it leaves");
        world.frame(beside, 61_000);
        assert_eq!(world.touch(), Some(Touch::Over(None)));
        world.touched(&Touch::Over(None), 61_000);
        assert!(!minds(&world, AWAY), "there was only its shadow");
        assert_eq!(world.frame(AWAY, 61_000), at(64_000), "it stays for a moment more");
        world.frame(AWAY, 64_400);
        assert_eq!(world.windows_at(DRAWINGS).len(), 0);
    }

    const ASKS: &str = "Send how it is used, without a word";
    const THANKS: &str = "Thank you. Change it in Settings.";
    /// Where the arrow in the menu bar ends.
    const ARROW: Point = Point::new(1200.0, 33.0);

    impl World {
        /// Whether those who make it may know how it is used.
        fn asks_consent(&mut self, hangs: Option<Point>, ms: u64) {
            let now = self.start + Duration::from_millis(ms);
            self.stage.ask_consent(ASKS, "Done", hangs, now);
        }

        /// The card with that or with the thanks, also while one does not see it.
        fn consent(&self) -> Option<Retained<NSWindow>> {
            let is_it = |window: &Retained<NSWindow>| {
                let says = window.contentView().unwrap().accessibilityLabel();
                says.is_some_and(|says| ["Dardo", THANKS].contains(&&*says.to_string()))
            };
            autoreleasepool(|_| self.windows_of(LIST).into_iter().find(is_it))
        }

        fn windows_of(&self, level: isize) -> Vec<Retained<NSWindow>> {
            let mut windows = windows(self.marker);
            windows.retain(|window| window.level() == level);
            windows
        }

        /// Where one sees it.
        fn consent_area(&self) -> Rect {
            area_of(&self.consent().unwrap(), MAIN).grown(-60.0)
        }

        /// Its check as VoiceOver finds it: what it is, what it says and whether it is ticked.
        fn check(&self) -> (Retained<NSCell>, String, bool) {
            autoreleasepool(|_| {
                let mut found = Vec::new();
                presses_in(&self.consent().unwrap().contentView().unwrap(), &mut found);
                let (says, check) = found.remove(0);
                assert_eq!(check.accessibilityRole().unwrap().to_string(), "AXCheckBox");
                let value = check.accessibilityValue().unwrap();
                let is_on = value.downcast::<NSNumber>().unwrap().boolValue();
                (check, says, is_on)
            })
        }
    }

    fn what_it_asks_about_their_data_hangs_from_the_arrow(marker: MainThreadMarker) {
        let mut world = World::new(marker);
        let start = world.start;
        let at = |ms: u64| Some(start + Duration::from_millis(ms));
        world.asks_consent(Some(ARROW), 0);
        assert_eq!(world.frame(AWAY, 0), at(0), "it fades in");
        assert_eq!(world.frame(AWAY, 1000), at(60_000), "nothing moves until it goes");
        assert_eq!(world.consent().unwrap().alphaValue(), 1.0);
        let hangs = |world: &World| (world.consent_area().center().x, world.consent_area().y);
        assert_eq!(hangs(&world), (ARROW.x, ARROW.y + 9.0));

        // The arrow goes a little to the left, and it goes along.
        let left = ARROW.moved(-40.0, 0.0);
        world.asks_consent(Some(left), 2000);
        world.frame(AWAY, 2000);
        assert_eq!((hangs(&world).0, world.windows_of(LIST).len()), (left.x, 1));
        // Not under the pointer.
        let on = world.consent_area().center();
        world.frame(on, 3000);
        world.asks_consent(Some(ARROW), 3100);
        world.frame(on, 3100);
        assert_eq!(hangs(&world).0, left.x);
        world.frame(AWAY, 3200);
        world.frame(AWAY, 3300);
        assert_eq!(hangs(&world).0, ARROW.x);

        // Nobody sees the arrow: it is in the middle of the display where they are.
        world.asks_consent(None, 4000);
        world.frame(AWAY, 4000);
        assert_eq!(hangs(&world), (MAIN.area.center().x, 40.0));

        // For who reads large letters it is as large, and still at the arrow.
        let small = world.consent_area();
        world.stage.choose(Choices {
            text_size: TextSize::ExtraLarge,
            ..Choices::default()
        });
        world.asks_consent(Some(ARROW), 5000);
        world.frame(AWAY, 5000);
        let large = world.consent_area();
        assert!((large.w / small.w - 1.5).abs() < 0.02, "{small:?} {large:?}");
        assert!(large.right() <= MAIN.area.right() - 16.0 && large.x < ARROW.x);
    }

    /// Neither the agent nor a press that was meant for something else.
    fn only_they_can_answer_what_it_asks_about_their_data(marker: MainThreadMarker) {
        let mut world = World::new(marker);
        world.asks_consent(Some(ARROW), 0);
        world.frame(AWAY, 0);
        world.frame(AWAY, 900);
        let through = |world: &World| world.consent().unwrap().ignoresMouseEvents();
        assert!(through(&world), "it is in the way of nothing");
        let on = world.consent_area().center();
        world.moved(on, true, 1000);
        assert!(through(&world), "Dardo has brought the pointer there");
        world.moved(on, false, 1100);
        assert!(!through(&world), "the user has");
        assert_eq!(world.touch(), Some(Touch::Over(Some(Waits::Consent))));

        let (check, says, is_on) = world.check();
        assert_eq!((&*says, is_on), (ASKS, false), "nobody ticked it for them");
        world.posting.store(true, Ordering::Relaxed);
        press(&world.consent().unwrap(), ASKS);
        press(&world.consent().unwrap(), "Done");
        assert_eq!(
            (world.touch(), world.check().2),
            (None, false),
            "Dardo presses something"
        );
        world.posting.store(false, Ordering::Relaxed);

        press(&world.consent().unwrap(), ASKS);
        assert_eq!(world.touch(), Some(Touch::Tick(true)));
        assert!(world.check().2, "VoiceOver reads it right after the press");
        world.touched(&Touch::Tick(true), 1200);
        world.frame(on, 1200);
        assert_eq!(world.check(), (check, ASKS.to_owned(), true), "it stays on it");
        press(&world.consent().unwrap(), "Done");
        assert_eq!((world.touch(), world.touch()), (Some(Touch::Agree(true)), None));

        // The thanks have nothing to press.
        world.stage.end_consent(
            Some("Thank you. Change it in **Settings**."),
            world.start + Duration::from_millis(1300),
        );
        for ms in [1300, 1500] {
            world.frame(on, ms);
        }
        let thanks = world.consent().unwrap();
        assert!(autoreleasepool(|_| buttons(&thanks.contentView().unwrap()).is_empty()));
        assert!(through(&world) && world.windows_of(LIST).len() == 1);
        drop(thanks);
        world.touched(&Touch::Over(None), 1600);
        for ms in [1600, 7300, 7600, 9000] {
            world.frame(AWAY, ms);
        }
        assert!(world.consent().is_none(), "they go by themselves");
    }

    fn what_it_asks_about_their_data_makes_room_for_all_else(marker: MainThreadMarker) {
        let mut world = World::new(marker);
        world.asks_consent(Some(ARROW), 0);
        world.frame(AWAY, 0);
        world.frame(AWAY, 1000);
        world.touched(&Touch::Tick(true), 1000);
        world.stage.ask(
            "Press Send",
            Duration::from_secs(5),
            world.start + Duration::from_millis(2000),
        );
        for ms in [2000, 2400] {
            world.frame(AWAY, ms);
        }
        assert!(world.consent().is_none(), "at once, for a question");
        assert_eq!(world.own.drawings(), BTreeSet::new(), "the agent has not drawn it");
        world.stage.answered(true, world.start + Duration::from_millis(3000));
        for ms in [3000, 3400] {
            world.frame(AWAY, ms);
        }
        assert!(world.check().2, "it is there again, as they left it");
    }
}
