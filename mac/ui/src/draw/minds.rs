//! Who could think, each on a key: the light of the dart is around the one that does, and turns around the one that is
//! asked for a word. The others of the table are the same in small, in rows.

use std::cell::{Cell, RefCell};
use std::ptr::NonNull;

use block2::RcBlock;
use dardo_stage::lettering::{self, Letters, Weight};
use objc2::rc::{Retained, Weak};
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, Message, define_class, msg_send};
use objc2_app_kit::{
    NSAccessibility, NSAccessibilityGroupRole, NSAccessibilityRadioGroupRole, NSBezierPath, NSEvent, NSView,
    NSWorkspace,
};
use objc2_foundation::{NSEdgeInsets, NSPoint, NSRect, NSSize, NSString, NSTimer};

use super::arrows::{Arrow, arrow};
use super::button::{Button, has_keyboard};
use super::drawn::around;
use super::faces::{Face, On, State};
use super::look::{self, INK, KEY, KEY_EDGE, KEY_SHADE, PALE, PRESSED, Shade, Theme, lit, lit_at};
use super::mirror::{draw_as_read, right, seen};
use super::plates::edged;
use super::shapes::{area, blend, blurred, cast, clipped, fill, plate, rim, within};
use super::target::Target;
use super::words::Setting;
use super::{services, signs};
use crate::page::{Badge, How, Mind, Style};

/// How large they are.
struct Size {
    side: f64,
    round: f64,
    /// Of a sign of theirs, of one of ours, and of a letter in its place.
    sign: f64,
    ours: f64,
    letter: f64,
    /// From the top of the key to its name.
    name: f64,
    /// Over all of them, from one row to the next, and under the last one.
    over: f64,
    between: f64,
    under: f64,
}

const KEYS: Size = Size {
    side: 60.0,
    round: 17.0,
    sign: 30.0,
    ours: 28.0,
    letter: 26.0,
    name: 74.0,
    over: 12.0,
    between: 0.0,
    under: 7.0,
};
const TILES: Size = Size {
    side: 42.0,
    round: 13.0,
    sign: 22.0,
    ours: 22.0,
    letter: 18.0,
    name: 48.0,
    over: 10.0,
    // A name belongs to the key over it, and not to the one under it.
    between: 10.0,
    under: 6.0,
};

/// So many stand in a row, the first and the last one this far from its ends.
const IN_A_ROW: usize = 6;
const FROM_THE_END: f64 = 30.0;
/// A name that is wider goes on in a second line, though the next one is far: the card ends 16 behind
/// the row, and the last name would run over its edge.
const NAME: f64 = 2.0 * (FROM_THE_END + 8.0);
/// The room around all of them, for the light.
const GLOW: f64 = 28.0;
/// So far a key goes down.
const DOWN: f64 = 2.0;

/// Around the one that thinks: how wide the edge is, how far out its light begins, and how soft that is.
const EDGE: f64 = 2.5;
const LIGHT: [f64; 2] = [5.0, 22.0];
/// The light has so many pieces, each in a colour of its own.
const PIECES: usize = 12;
/// The same of the light that turns.
const WEDGES: usize = 90;
/// Around the one that waits for something: how far out, and how wide.
const RING: [f64; 2] = [2.0, 1.5];
/// In seconds: between two pictures of the light that turns, and once around, also for who wants less to move.
const PICTURE: f64 = 1.0 / 60.0;
const AROUND: [f64; 2] = [1.1, 2.4];
/// And from the key of whoever thought before to that of whoever does now.
const WAY: f64 = 0.46;

pub struct Ivars {
    is_small: bool,
    width: f64,
    minds: RefCell<Vec<Mind>>,
    /// How far around the light is, from 0 to 1, and what moves it.
    turn: Cell<f64>,
    /// The light comes from this key, and is so far, from 0 to 1.
    comes: Cell<Option<(usize, f64)>>,
    timer: RefCell<Option<Retained<NSTimer>>>,
}

define_class!(
    // SAFETY: a view that draws itself under the buttons in it. It calls the original of the other methods it changes.
    #[unsafe(super(NSView))]
    #[thread_kind = MainThreadOnly]
    #[ivars = Ivars]
    pub struct Minds;

    impl Minds {
        #[unsafe(method(isFlipped))]
        fn is_flipped(&self) -> bool {
            true
        }

        #[unsafe(method(drawRect:))]
        fn draw(&self, _: NSRect) {
            draw_as_read(self, || self.draw_lights());
        }

        #[unsafe(method(intrinsicContentSize))]
        fn size(&self) -> NSSize {
            NSSize::new(self.ivars().width, self.height())
        }

        #[unsafe(method(alignmentRectInsets))]
        fn insets(&self) -> NSEdgeInsets {
            around(GLOW)
        }

        /// One of the buttons has the keyboard, and does not know the key. The arrows press none of them: whoever is
        /// pressed begins to think.
        #[unsafe(method(keyDown:))]
        fn key_goes_down(&self, event: &NSEvent) {
            let letters = event.charactersIgnoringModifiers();
            if letters.is_some_and(|letters| letters.to_string() == "\r") {
                return self.press();
            }
            match arrow(event) {
                Some(Arrow::Down(by)) if self.ivars().is_small => self.step(by as isize * IN_A_ROW as isize),
                Some(Arrow::Down(by)) => self.step(by.into()),
                Some(Arrow::Across(by)) => self.step((by * right(self)).into()),
                // SAFETY: with what it was called with.
                None => unsafe { msg_send![super(self), keyDown: event] },
            }
        }

        /// Nobody sees it turn any more.
        #[unsafe(method(viewDidMoveToWindow))]
        fn has_another_window(&self) {
            // SAFETY: as above.
            let () = unsafe { msg_send![super(self), viewDidMoveToWindow] };
            self.turns(self.moves());
        }
    }
);

impl Minds {
    /// `is_small`: the others of the table. `width`: of the row.
    pub fn new(many: usize, is_small: bool, width: f64, target: &Target, mtm: MainThreadMarker) -> Retained<Minds> {
        let minds = Minds::alloc(mtm).set_ivars(Ivars {
            is_small,
            width,
            minds: RefCell::default(),
            turn: Cell::new(0.0),
            comes: Cell::default(),
            timer: RefCell::default(),
        });
        // SAFETY: `init` of an NSView.
        let minds: Retained<Minds> = unsafe { msg_send![super(minds), init] };
        minds.setAccessibilityElement(true);
        // SAFETY: constants of AppKit.
        minds.setAccessibilityRole(Some(unsafe {
            match is_small {
                true => NSAccessibilityGroupRole,
                false => NSAccessibilityRadioGroupRole,
            }
        }));
        for place in 0..many {
            let mind = Button::new(Face::Mind { is_small }, target, mtm);
            mind.setTag(place as isize);
            minds.addSubview(&mind);
        }
        minds
    }

    pub fn show(&self, minds: &[Mind]) {
        // Tab stops at the one that thinks, or else at the one that they want, or at the first.
        let is = |how: How| minds.iter().position(|mind| mind.how == how);
        let stop = is(How::Lit).or(is(How::Pressed)).or(is(How::Tried)).unwrap_or(0);
        for (place, (button, mind)) in self.all().iter().zip(minds).enumerate() {
            button.show(On {
                words: mind.name.clone(),
                row: Some(room(self.pitch())),
                badge: Some(mind.badge),
                how: mind.how,
                stops: self.ivars().is_small || place == stop,
                ..On::default()
            });
            button.setAccessibilityLabel(Some(&NSString::from_str(&mind.name)));
            if !self.ivars().is_small {
                button.is_one_of_a_few(mind.how == How::Lit);
            }
        }
        let before = self.ivars().minds.replace(minds.to_vec());
        let (was, now) = (before.iter().position(|mind| mind.how == How::Lit), is(How::Lit));
        if was != now {
            let is_seen = now.is_some() && self.window().is_some() && !is_still();
            self.ivars().comes.set(was.filter(|_| is_seen).map(|from| (from, 0.0)));
        }
        self.place();
        self.invalidateIntrinsicContentSize();
        self.setNeedsDisplay(true);
        self.turns(self.moves());
    }

    /// The first one stands where one begins to read.
    pub fn place(&self) {
        let (pitch, wide) = (self.pitch(), self.ivars().width + 2.0 * GLOW);
        let rows = self.rows();
        for (place, button) in self.all().iter().enumerate() {
            let [top, high] = rows[place / IN_A_ROW];
            let middle = GLOW + FROM_THE_END + (place % IN_A_ROW) as f64 * pitch;
            let there = area(middle - pitch / 2.0, GLOW + top, pitch, high);
            button.setFrame(seen(self, wide, there));
        }
    }

    fn measures(&self) -> &'static Size {
        Size::of(self.ivars().is_small)
    }

    /// From the middle of one to that of the next.
    fn pitch(&self) -> f64 {
        (self.ivars().width - 2.0 * FROM_THE_END) / (IN_A_ROW - 1) as f64
    }

    /// Where each row begins, and how high it is: one of the names in it may have a second line.
    fn rows(&self) -> Vec<[f64; 2]> {
        let (size, room) = (self.measures(), room(self.pitch()));
        let minds = self.ivars().minds.borrow();
        let mut top = size.over;
        let row = |row: &[Mind]| {
            let lines = row.iter().map(|mind| lines(&mind.name, room).len()).max();
            let high = size.name + lines.unwrap_or(1) as f64 * setting().pitch();
            let begins = top;
            top += high + size.between;
            [begins, high]
        };
        minds.chunks(IN_A_ROW).map(row).collect()
    }

    fn height(&self) -> f64 {
        let size = self.measures();
        let end = self.rows().last().map_or(size.over, |[top, high]| top + high);
        end + size.under
    }

    /// The one that is asked for a word.
    fn tried(&self) -> Option<usize> {
        self.ivars()
            .minds
            .borrow()
            .iter()
            .position(|mind| mind.how == How::Tried)
    }

    /// Something of it moves, and they see it.
    fn moves(&self) -> bool {
        self.window().is_some() && (self.tried().is_some() || self.ivars().comes.get().is_some())
    }

    fn draw_lights(&self) {
        let (size, rows) = (self.measures(), self.rows());
        for (place, mind) in self.ivars().minds.borrow().iter().enumerate() {
            let comes = self.ivars().comes.get().filter(|_| mind.how == How::Lit);
            let apart = comes.map_or(0.0, |(from, far)| (from as f64 - place as f64) * left_of(far));
            let middle = GLOW + FROM_THE_END + ((place % IN_A_ROW) as f64 + apart) * self.pitch();
            let top = GLOW + rows[place / IN_A_ROW][0];
            let key = area(middle - size.side / 2.0, top, size.side, size.side);
            // Only what changes is drawn again: the light that turns does so many times a second.
            if !self.needsToDrawRect(seen(self, self.bounds().size.width, within(key, -GLOW))) {
                continue;
            }
            match mind.how {
                How::Rests => {}
                How::Lit => light(key, size.round),
                How::Pressed => ring(pushed(key), size.round),
                How::Tried => turning(pushed(key), size.round, self.ivars().turn.get()),
            }
        }
    }

    fn all(&self) -> Vec<Retained<Button>> {
        let inside = self.subviews();
        inside.iter().filter_map(|view| view.downcast().ok()).collect()
    }

    fn step(&self, by: isize) {
        let all = self.all();
        let now = all.iter().position(|mind| has_keyboard(mind));
        let next = now.and_then(|now| now.checked_add_signed(by));
        if let (Some(next), Some(window)) = (next.and_then(|next| all.get(next)), self.window()) {
            window.makeFirstResponder(Some(next));
        }
    }

    /// The one that has the keyboard.
    fn press(&self) {
        if let Some(mind) = self.all().iter().find(|mind| has_keyboard(mind)) {
            // SAFETY: a button asks nothing of who presses it.
            unsafe { mind.performClick(None) };
        }
    }

    fn turns(&self, does: bool) {
        let timer = &self.ivars().timer;
        if does == timer.borrow().is_some() {
            return;
        }
        if let Some(over) = timer.take() {
            return over.invalidate();
        }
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
        let turn = &self.ivars().turn;
        turn.set((turn.get() + PICTURE / AROUND[usize::from(is_still())]).fract());
        if let Some(button) = self.tried().and_then(|place| self.all().into_iter().nth(place)) {
            self.setNeedsDisplayInRect(within(button.frame(), -RING[0] - EDGE));
        }
        if let Some((from, far)) = self.ivars().comes.get() {
            let far = far + PICTURE / WAY;
            self.ivars().comes.set((far < 1.0).then_some((from, far)));
            self.setNeedsDisplay(true);
            self.turns(self.moves());
        }
    }
}

/// They want less to move.
fn is_still() -> bool {
    NSWorkspace::sharedWorkspace().accessibilityDisplayShouldReduceMotion()
}

/// Of the way that the light goes. It leaves at once and arrives slowly.
fn left_of(far: f64) -> f64 {
    (1.0 - far).powi(4)
}

impl Size {
    fn of(is_small: bool) -> &'static Size {
        if is_small { &TILES } else { &KEYS }
    }

    /// At the top of its room, in the middle.
    fn key(&self, room: NSRect) -> NSRect {
        area(room.mid().x - self.side / 2.0, room.min().y, self.side, self.side)
    }
}

/// So wide is the name, and so high all of it. `on.row`: from one key to the next.
pub fn size(on: &On, is_small: bool) -> NSSize {
    let lines = lines(&on.words, on.row.unwrap_or(f64::MAX));
    let wide = lines.iter().map(|line| setting().width(line)).fold(0.0, f64::max);
    NSSize::new(wide, Size::of(is_small).name + lines.len() as f64 * setting().pitch())
}

/// What the keyboard rings.
pub fn outline(whole: NSRect, is_small: bool) -> Retained<NSBezierPath> {
    let size = Size::of(is_small);
    plate(size.key(whole), size.round)
}

/// The key, what is on it and its name. What is around it is drawn under it.
pub fn draw(on: &On, whole: NSRect, is_small: bool, state: State) {
    let size = Size::of(is_small);
    let (is_lit, theme) = (on.how == How::Lit, state.theme);
    let is_down = !is_lit && (state.is_down || matches!(on.how, How::Pressed | How::Tried));
    let place = size.key(whole);
    let key = if is_down { pushed(place) } else { place };
    match is_small {
        true => fill(&plate(place, size.round), state.ground().unwrap_or(PRESSED[0])),
        false => draw_key(key, size.round, is_lit, is_down, state),
    }
    if theme.is_strong && !is_lit {
        edged(if is_small { place } else { key }, |area| plate(area, size.round));
    }
    let on_it = if is_small { place } else { key };
    // What is lit is white, in the dark too.
    let ink = if is_lit { look::BLACK } else { INK };
    match on.badge {
        Some(Badge::Service(service)) => {
            services::draw(service, within(on_it, (size.side - size.sign) / 2.0), ink);
        }
        Some(Badge::Logo(logo)) => services::draw_logo(logo, within(on_it, (size.side - size.sign) / 2.0), ink),
        Some(Badge::Sign(sign)) => signs::draw_thin(sign, on_it, size.ours, ink),
        Some(Badge::Letters(letters)) => draw_letters(letters, on_it, size.letter, ink, theme),
        None => {}
    }
    let is_clear = on.how != How::Rests;
    let weight = if is_lit { Weight::Medium } else { Weight::Regular };
    let setting = setting().weighing(weight).inked(if is_clear { INK } else { PALE });
    let mut top = whole.min().y + size.name;
    for line in lines(&on.words, on.row.unwrap_or(whole.size.width)) {
        let wide = setting.width(&line);
        setting.write(
            &line,
            area(whole.mid().x - wide / 2.0, top, wide, setting.pitch()),
            theme,
        );
        top += setting.pitch();
    }
}

fn draw_key(key: NSRect, round: f64, is_lit: bool, is_down: bool, state: State) {
    let shape = |area: NSRect| plate(area, round);
    if is_lit {
        return fill(&shape(key), look::WHITE);
    }
    let [side, shadow] = KEY_SHADE.map(look::tint);
    let (high, soft, under) = if is_down { (1.0, 4.0, 2.0) } else { (3.0, 9.0, 6.0) };
    cast(key, shape, shadow, soft, under);
    cast(key, shape, side, 0.0, high);
    blend(&shape(key), &KEY.map(look::tint), 90.0);
    if state.is_near {
        fill(&shape(key), PRESSED[0]);
    }
    rim(key, shape, &KEY_EDGE.map(look::tint), 90.0, 1.0);
}

fn draw_letters(words: &str, key: NSRect, points: f64, ink: Shade, theme: Theme) {
    // One stands there like a sign, and several have to share the room.
    let points = if words.chars().nth(1).is_some() {
        0.7 * points
    } else {
        points
    };
    let letters = Letters {
        points,
        pitch: points.ceil(),
        tracking: 0.0,
    };
    let how = dardo_stage::Setting {
        letters,
        font: &lettering::font(letters, Weight::Medium, false),
        ink: &ink.on(theme.is_dark),
        wraps: false,
        is_dark: theme.is_dark,
        is_strong: theme.is_strong,
    };
    let text = dardo_stage::Text::new(words, &how, key.size.width);
    let wide = text.size().width;
    text.paint_in(area(key.mid().x - wide / 2.0, key.min().y, wide, key.size.height));
}

/// The light around the one that thinks. It goes through its colours from one side to the other.
fn light(key: NSRect, round: f64) {
    let [out, soft] = LIGHT;
    let whole = within(key, -out);
    let wide = whole.size.width / PIECES as f64;
    for piece in 0..PIECES {
        let part = area(
            whole.min().x + piece as f64 * wide,
            whole.min().y,
            wide,
            whole.size.height,
        );
        let ink = lit_at((piece as f64 + 0.5) / PIECES as f64);
        blurred(part, NSBezierPath::bezierPathWithRect, ink, soft);
    }
    blend(&plate(within(key, -EDGE), round + EDGE), &lit(), 0.0);
}

fn ring(key: NSRect, round: f64) {
    let [apart, wide] = RING;
    let out = apart + wide;
    rim(
        within(key, -out),
        |area| plate(area, round + out),
        &[INK, INK],
        0.0,
        wide,
    );
}

/// `turn`: from 0 to 1, as a clock goes.
fn turning(key: NSRect, round: f64, turn: f64) {
    let [out, _] = RING;
    let ring = within(key, -out);
    let shape = |area: NSRect| plate(area, round + out);
    for wedge in 0..WEDGES {
        let share = |wedge: usize| wedge as f64 / WEDGES as f64;
        let Some(ink) = tail(share(wedge)) else { continue };
        // One goes a little over the next, or there would be a line between them.
        let piece = slice(ring, turn + share(wedge), turn + share(wedge) + 1.3 / WEDGES as f64);
        clipped(&piece, || rim(ring, shape, &[ink, ink], 0.0, out));
    }
}

/// The light has a head, and a tail that gets weaker. `None`: there is none of it.
fn tail(share: f64) -> Option<Shade> {
    let along = |from: f64, to: f64| (share - from) / (to - from);
    match share {
        ..0.52 => None,
        ..0.66 => Some(lit_at(0.0).faded(along(0.52, 0.66))),
        ..0.97 => Some(lit_at(along(0.66, 0.97))),
        _ => Some(lit_at(1.0).faded(along(1.0, 0.97))),
    }
}

/// What a clock's hand goes over between two times, and farther out than the area.
fn slice(area: NSRect, from: f64, to: f64) -> Retained<NSBezierPath> {
    let (middle, far) = (area.mid(), area.size.width);
    let at = |turn: f64| {
        let (sin, cos) = (turn * std::f64::consts::TAU).sin_cos();
        NSPoint::new(middle.x + far * sin, middle.y - far * cos)
    };
    let path = NSBezierPath::bezierPath();
    path.moveToPoint(middle);
    path.lineToPoint(at(from));
    path.lineToPoint(at(to));
    path.closePath();
    path
}

fn pushed(key: NSRect) -> NSRect {
    area(key.min().x, key.min().y + DOWN, key.size.width, key.size.height)
}

fn setting() -> Setting {
    Setting::of(Style::Label)
}

/// For a name, where the keys are that far from each other.
fn room(pitch: f64) -> f64 {
    pitch.min(NAME)
}

/// One line, or two for a name of several words that has no room in one.
fn lines(name: &str, room: f64) -> Vec<String> {
    // When it is lit it is a little wider, and does not break then.
    let wide = |words: &str| setting().weighing(Weight::Medium).width(words);
    if wide(name) <= room {
        return vec![name.to_owned()];
    }
    let breaks = name.match_indices(' ').map(|(at, _)| [&name[..at], &name[at + 1..]]);
    let widest = |parts: &[&str; 2]| wide(parts[0]).max(wide(parts[1]));
    let best = breaks.min_by(|one, other| widest(one).total_cmp(&widest(other)));
    best.map_or_else(|| vec![name.to_owned()], |parts| parts.map(str::to_owned).into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_name_without_room_has_two_lines() {
        // In the first window, and in the wider one of the settings.
        for pitch in [73.6, 122.8] {
            assert_eq!(lines("Claude Code", room(pitch)), ["Claude Code"]);
            assert_eq!(lines("Vercel AI Gateway", room(pitch)), ["Vercel AI", "Gateway"]);
        }
        assert_eq!(
            lines("Featherlessssssssss", 73.6),
            ["Featherlessssssssss"],
            "one word stays whole"
        );
    }

    #[test]
    fn the_light_goes_all_the_way_and_most_of_it_at_once() {
        assert_eq!([left_of(0.0), left_of(1.0)], [1.0, 0.0]);
        assert!(left_of(0.3) < 0.3);
    }

    #[test]
    fn the_light_that_turns_has_one_head_and_comes_out_of_nothing() {
        assert_eq!([tail(0.0), tail(0.5)], [None, None]);
        assert_eq!(tail(0.66), Some(lit_at(0.0)));
        assert_eq!(tail(0.97), Some(lit_at(1.0)));
        assert_eq!(tail(1.0), Some(lit_at(1.0).faded(0.0)));
    }
}
