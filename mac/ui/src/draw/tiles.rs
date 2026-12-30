//! Several things, each on a tile. The one that they open has a sheet for
//! itself, and the others are a list beside that.

use std::cell::{Cell, OnceCell, RefCell};

use dardo_lines::itself::ONLY_SHOWS;
use dardo_stage::{Scroll, Still};
use objc2::rc::Retained;
use objc2::{MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_app_kit::{
    NSAccessibility, NSAccessibilityGroupRole, NSAccessibilityRadioGroupRole, NSApplication, NSAutoresizingMaskOptions,
    NSEventType, NSResponder, NSTextView, NSView,
};
use objc2_foundation::{NSRect, NSSize, NSString};

use super::arrows::Arrow;
use super::button::{Button, has_keyboard};
use super::drawn::Drawn;
use super::faces::{Face, On};
use super::glass::plate_of;
use super::look::Theme;
use super::mirror::{right, seen};
use super::moving;
use super::passage::{Passage, Ways, rise};
use super::plates::ROUND;
use super::shapes::area;
use super::sheet::{Floor, Sheet};
use super::still::{self, EDGE, StillView, TILE};
use super::target::{Act, Target};
use super::tile::{self, NAME, SIZE, is_whole};
use super::words::{Label, Setting};
use crate::page::{Do, Kind, Look, Style, Tile, Tiles, Under};

/// Between two tiles, and between two of the list.
pub const BETWEEN: f64 = 12.0;
const LISTED: f64 = 4.0;
/// The heading of the later ones: how high its line is, how far in it begins, and how much farther down they lie by it.
const SMALL: f64 = 16.0;
const PAD: f64 = 16.0;
const HEADING: f64 = 10.0 + SMALL + BETWEEN;
/// So much of those is left.
const ASLEEP: f64 = 0.62;
/// So many are in a row.
const ACROSS: usize = 3;
/// The first one, when there would be one alone in the last row.
const WIDE: NSSize = NSSize::new(ACROSS as f64 * (SIZE.width + BETWEEN) - BETWEEN, SIZE.height);
/// The sheet, beside the list. What is on it keeps this distance to its edges.
pub const SHEET: Floor = Floor {
    width: WIDE.width - NAME.width - BETWEEN,
    top: 12.0,
    bottom: 26.0,
    edge: 0.0,
    pad: 16.0,
    between: 14.0,
};

define_class!(
    /// Its places are counted from its top.
    // SAFETY: nothing else of what NSView does is changed.
    #[unsafe(super(NSView))]
    #[thread_kind = MainThreadOnly]
    pub struct Ground;

    impl Ground {
        #[unsafe(method(isFlipped))]
        fn is_flipped(&self) -> bool {
            true
        }
    }
);

/// How far all of it is from the sides, from the top and from the bottom.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Free {
    pub edge: f64,
    pub top: f64,
    pub bottom: f64,
}

pub struct Tiled {
    all: Retained<Ground>,
    free: Free,
    grid: Buttons,
    list: Buttons,
    /// What is open lies on it.
    plate: Retained<NSView>,
    sheet: Sheet,
    open: Cell<Option<usize>>,
    /// The last one from the tiles to a sheet, or back.
    passage: RefCell<Option<Passage>>,
}

impl Tiled {
    pub fn new(free: Free, act: &Act, mtm: MainThreadMarker) -> Tiled {
        let all = ground(mtm);
        let width = 2.0 * free.edge + NAME.width + BETWEEN + SHEET.width;
        // As high as anything, until it has its place.
        all.setFrameSize(NSSize::new(width, 2.0 * SIZE.height));
        let made = Tiled {
            grid: Buttons::new(Face::Tile, width, free, act, mtm),
            list: Buttons::new(Face::Listed, 2.0 * free.edge + NAME.width, free, act, mtm),
            plate: plate_of(0.0, ROUND, mtm),
            sheet: Sheet::new(SHEET, act, mtm),
            open: Cell::new(None),
            passage: RefCell::default(),
            all,
            free,
        };
        for view in [&*made.grid.scroll, &*made.list.scroll, &*made.plate, made.sheet.view()] {
            view.setAutoresizingMask(NSAutoresizingMaskOptions::ViewHeightSizable);
            made.all.addSubview(view);
        }
        made
    }

    pub fn view(&self) -> &NSView {
        &self.all
    }

    /// What takes a while, before anything has changed.
    pub fn prepare(&self, tiles: &Tiles) {
        let rows = tiles.open.iter().flat_map(|(_, page)| &page.0);
        let open = rows
            .flat_map(|row| &row.controls)
            .filter_map(|control| match &control.kind {
                Kind::Still(still) => Some(still),
                _ => None,
            });
        for still in on_a_tile(&tiles.tiles).into_iter().chain(open) {
            still::painted(still, Theme::of(&self.all));
        }
    }

    /// `begins`: they have just come to the page.
    pub fn show(&self, tiles: Tiles, is_news: bool, begins: bool) {
        let Tiles {
            name,
            tiles,
            open,
            press,
        } = tiles;
        let at = open.as_ref().map(|(at, _)| *at);
        let was = self.open.replace(at);
        self.place();
        self.grid.show(name, &tiles, None, &press);
        self.list.show(name, &tiles, at, &press);
        if let Some((_, page)) = open {
            self.sheet.show(page, is_news);
        }
        if was != at {
            self.sheet.begin();
            // Shown first: on macOS 26 what is hidden gets no keyboard.
            match at {
                Some(_) => self.list.hide(false),
                None => self.grid.hide(false),
            }
            goes_along(&self.all, [&self.list, &self.grid], was, at);
        }
        self.grid.hide(at.is_some());
        self.list.hide(at.is_none());
        self.plate.setHidden(at.is_none());
        self.sheet.view().setHidden(at.is_none());
        let is_seen = self.all.window().is_some_and(|window| window.isVisible());
        if was != at && is_seen && !begins {
            self.pass(&tiles, was, at);
        }
    }

    /// What one sees of that.
    fn pass(&self, tiles: &[Tile], was: Option<usize>, at: Option<usize>) {
        let (at, opens) = match (was, at) {
            (None, Some(at)) if !moving::is_still() => (at, true),
            (Some(was), None) if !moving::is_still() => (was, false),
            (Some(_), Some(_)) => {
                if let Some(before) = self.passage.take() {
                    before.end();
                }
                self.sheet.words().iter().for_each(|words| moving::follow(words));
                return self.sheet.still().iter().for_each(|still| moving::change(still));
            }
            _ => return moving::change(&self.all),
        };
        if at >= tiles.len() {
            return;
        }
        let wide = self.all.bounds().size.width;
        let small = self.grid.still.get().filter(|view| !view.isHidden());
        let large = self.sheet.still();
        let pictures = small
            .and_then(|view| view.picture())
            .zip(large.as_ref().and_then(|view| view.picture()));
        let ways = Ways {
            tiles,
            on_the_grid: self.grid.seen(tiles.len()),
            in_the_list: self.list.seen(tiles.len()),
            sheet: seen(&self.all, wide, self.plate.frame()),
            at,
            opens,
            pictures: pictures.map(<[_; 2]>::from),
        };
        let picture = large.filter(|_| small.is_some()).map(Retained::into_super);
        let waits: Vec<Retained<NSView>> = match opens {
            true => {
                let list = [
                    Retained::into_super(self.list.scroll.clone().into_super()),
                    self.plate.clone(),
                ];
                list.into_iter().chain(picture).collect()
            }
            false => vec![Retained::into_super(self.grid.scroll.clone().into_super())],
        };
        let before = self.passage.take();
        let passage = Passage::new(ways, &self.all, waits, before, self.all.mtm());
        self.passage.replace(Some(passage));
        if opens {
            rise(self.sheet.view());
        }
    }

    /// They have just opened the page.
    pub fn begin(&self) {
        self.grid.begin();
        self.list.begin();
    }

    fn place(&self) {
        let NSSize { width, height } = self.all.bounds().size;
        let Free { edge, top, bottom } = self.free;
        let sheet = area(width - edge - SHEET.width, top, SHEET.width, height - top - bottom);
        let list = area(0.0, 0.0, 2.0 * edge + NAME.width, height);
        for (view, place) in [
            (&*self.grid.scroll as &NSView, self.all.bounds()),
            (&*self.list.scroll, list),
            (&*self.plate, sheet),
            (self.sheet.view(), sheet),
        ] {
            view.setFrame(seen(&self.all, width, place));
        }
    }

    /// The keyboard goes from tile to tile, and in the list to the next one, which opens.
    /// `false`: none of them has it.
    pub fn step(&self, arrow: Arrow) -> bool {
        match (self.open.get(), arrow) {
            (Some(at), Arrow::Down(by)) => self.list.press_beside(at, by),
            (Some(_), Arrow::Across(_)) => false,
            (None, arrow) => self.grid.step(arrow),
        }
    }
}

/// The picture of the first one, which is as wide as three when it would be alone in the last row.
fn on_a_tile(tiles: &[Tile]) -> Option<&Still> {
    match &tiles.first()?.under {
        Under::Seen(_, still) if tiles.len() % ACROSS == 1 => Some(still),
        _ => None,
    }
}

/// All the tiles, or all of the list. One scrolls them when there are many.
pub struct Buttons {
    /// Under the one of the list that is open.
    mark: Option<Retained<Drawn>>,
    scroll: Retained<Scroll>,
    on: Retained<Ground>,
    width: f64,
    free: Free,
    face: Face,
    all: RefCell<Vec<(Retained<Button>, Retained<Target>)>>,
    /// On the first tile, while that is as wide as three.
    still: OnceCell<Retained<StillView>>,
    is_wide: Cell<bool>,
    /// The first one that nobody has needed for long, and what stands over it.
    late: Cell<Option<usize>>,
    heading: Retained<Label>,
    act: Act,
}

impl Buttons {
    pub fn new(face: Face, width: f64, free: Free, act: &Act, mtm: MainThreadMarker) -> Buttons {
        let on = ground(mtm);
        on.setFrameSize(NSSize::new(width, SIZE.height));
        on.setAccessibilityElement(true);
        // SAFETY: constants of AppKit.
        on.setAccessibilityRole(Some(unsafe {
            match face.is_one_of_several() {
                true => NSAccessibilityRadioGroupRole,
                false => NSAccessibilityGroupRole,
            }
        }));
        let heading = Label::new(Setting::of(Style::Label), 0.0, width, mtm);
        heading.setHidden(true);
        on.addSubview(&heading);
        let mark = (face == Face::Listed).then(|| {
            let mark = Drawn::new(NAME, 0.0, mtm);
            mark.show(Box::new(|whole| tile::draw_mark(whole, Theme::now())));
            mark.setAccessibilityElement(false);
            mark.setHidden(true);
            on.addSubview(&mark);
            mark
        });
        Buttons {
            mark,
            scroll: Scroll::new(&on, mtm),
            on,
            width,
            free,
            face,
            all: RefCell::default(),
            still: OnceCell::new(),
            is_wide: Cell::new(false),
            late: Cell::default(),
            heading,
            act: act.clone(),
        }
    }

    pub fn view(&self) -> &NSView {
        &self.scroll
    }

    /// Those from this place on are pale, and on tiles they lie under this heading. It holds from the next
    /// [`Buttons::show`] on.
    pub fn part(&self, late: Option<(usize, &str)>) {
        self.late.set(late.map(|(at, _)| at));
        let heading = late.filter(|_| self.face == Face::Tile);
        self.heading.setHidden(heading.is_none());
        self.heading.say(heading.map_or("", |(_, heading)| heading));
    }

    /// How far down the last of them ends.
    pub fn end(&self) -> f64 {
        let last = self.all.borrow().len().checked_sub(1);
        last.map_or(self.free.top, |last| self.place(last).max().y)
    }

    pub fn show(&self, name: &str, tiles: &[Tile], open: Option<usize>, press: &Do<usize>) {
        self.on.setAccessibilityLabel(Some(&NSString::from_str(name)));
        let still = on_a_tile(tiles).filter(|_| self.face == Face::Tile);
        self.is_wide.set(still.is_some());
        let mut all = self.all.borrow_mut();
        let stay = tiles.len().min(all.len());
        for (gone, _) in all.drain(stay..) {
            gone.removeFromSuperview();
        }
        let mut end = 0.0;
        for (place, tile) in tiles.iter().enumerate() {
            let press = press.clone();
            let kind = Kind::Button {
                title: String::new(),
                sign: None,
                look: Look::Plain,
                press: Do::new(move |(), own| press.run(place, own)),
            };
            if place == all.len() {
                let target = Target::new(kind.clone(), self.act.clone(), self.on.mtm());
                let button = Button::new(self.face, &target, self.on.mtm());
                // The agent goes from one to the next without a question.
                button.setAccessibilityIdentifier(Some(&NSString::from_str(ONLY_SHOWS)));
                self.on.addSubview(&button);
                all.push((button, target));
            }
            let (button, target) = &all[place];
            target.does(kind);
            let is_tile = self.face == Face::Tile;
            let heard = if is_tile { tile.heard() } else { tile.name.clone() };
            let heard = NSString::from_str(&heard);
            button.setAccessibilityLabel(Some(&heard));
            // What is cut can be read whole under the pointer.
            button.setToolTip((!is_whole(tile, is_tile)).then_some(&*heard));
            button.show(On {
                tile: Some(tile.clone()),
                ..On::default()
            });
            button.turn(open == Some(place));
            let is_late = self.late.get().is_some_and(|late| place >= late);
            let is_pale = is_late && !Theme::of(&self.on).is_strong;
            button.setAlphaValue(if is_pale { ASLEEP } else { 1.0 });
            let there = self.place(place);
            end = there.max().y;
            button.setFrame(seen(&self.on, self.width, there));
        }
        if let Some(late) = self.late.get().filter(|_| self.face == Face::Tile) {
            let top = self.place(late).min().y - BETWEEN - SMALL;
            let there = area(
                self.free.edge + PAD,
                top,
                self.width - 2.0 * (self.free.edge + PAD),
                SMALL,
            );
            self.heading.setFrame(seen(&self.on, self.width, there));
        }
        self.on.setFrameSize(NSSize::new(self.width, end + self.free.bottom));
        if let Some(mark) = &self.mark {
            let there = open.map(|open| seen(&self.on, self.width, self.place(open)));
            let was_there = !mark.isHidden() && self.on.window().is_some_and(|window| window.isVisible());
            match there {
                Some(there) if was_there && mark.frame() != there && !moving::is_still() => {
                    moving::glide(mark, there);
                }
                Some(there) => mark.setFrame(there),
                None => {}
            }
            mark.setHidden(there.is_none());
        }
        if let Some(still) = still {
            self.see(still);
        } else if let Some(view) = self.still.get() {
            view.setHidden(true);
        }
    }

    fn see(&self, still: &Still) {
        let view = self.still.get_or_init(|| {
            let view = StillView::new(TILE, TILE.width, self.on.mtm());
            self.on.addSubview(&view);
            view
        });
        view.setHidden(false);
        view.show(still);
        let (tile, NSSize { width, height }) = (self.place(0), TILE);
        let there = area(tile.max().x - EDGE - width, tile.min().y + EDGE, width, height);
        view.setFrame(seen(&self.on, self.width, there));
    }

    fn place(&self, place: usize) -> NSRect {
        let Free { edge, top, .. } = self.free;
        if self.face != Face::Tile {
            let top = top + place as f64 * (NAME.height + LISTED);
            return area(edge, top, NAME.width, NAME.height);
        }
        if self.is_wide.get() && place == 0 {
            return area(edge, top, WIDE.width, WIDE.height);
        }
        // It has the room of three.
        let place = if self.is_wide.get() { place + ACROSS - 1 } else { place };
        let late = self.late.get().unwrap_or(usize::MAX);
        let (row, column, over) = match place.checked_sub(late) {
            None => (place / ACROSS, place % ACROSS, 0.0),
            Some(after) => (late.div_ceil(ACROSS) + after / ACROSS, after % ACROSS, HEADING),
        };
        let left = edge + column as f64 * (SIZE.width + BETWEEN);
        let top = top + row as f64 * (SIZE.height + BETWEEN) + over;
        area(left, top, SIZE.width, SIZE.height)
    }

    /// Where so many of them are now, however far they are scrolled.
    fn seen(&self, many: usize) -> Vec<NSRect> {
        let down = self.scroll.contentView().bounds().min().y;
        let place = |place| {
            let NSRect { origin, size } = self.place(place);
            area(origin.x, origin.y - down, size.width, size.height)
        };
        (0..many).map(place).collect()
    }

    pub fn at(&self, place: usize) -> Option<Retained<Button>> {
        self.all.borrow().get(place).map(|(button, _)| button.clone())
    }

    /// The one so many places beside this one opens, if there is one.
    pub fn press_beside(&self, at: usize, by: i8) -> bool {
        if let Some(next) = at.checked_add_signed(by.into()).and_then(|next| self.at(next)) {
            // SAFETY: both were set together.
            unsafe { next.sendAction_to(next.action(), next.target().as_deref()) };
        }
        true
    }

    pub fn hide(&self, is_hidden: bool) {
        if is_hidden {
            self.all.borrow().iter().for_each(|(button, _)| button.is_gone());
        }
        self.scroll.setHidden(is_hidden);
    }

    pub fn begin(&self) {
        let clip = self.scroll.contentView();
        clip.scrollToPoint(NSRect::ZERO.origin);
        self.scroll.reflectScrolledClipView(&clip);
    }

    pub fn step(&self, arrow: Arrow) -> bool {
        let all = self.all.borrow();
        let Some(now) = all.iter().position(|(button, _)| has_keyboard(button)) else {
            return false;
        };
        let next = match arrow {
            Arrow::Across(by) => now.checked_add_signed((by * right(&self.on)).into()),
            // The nearest one of the next row.
            Arrow::Down(by) => {
                let here = self.place(now).min();
                let beyond = |place: &usize| (self.place(*place).min().y - here.y) * f64::from(by);
                let aside = |place: &usize| (self.place(*place).min().x - here.x).abs();
                let next = (0..all.len()).filter(|place| beyond(place) > 0.0);
                next.min_by(|one, other| {
                    let nearer = beyond(one).total_cmp(&beyond(other));
                    nearer.then(aside(one).total_cmp(&aside(other)))
                })
            }
        };
        if let (Some((next, _)), Some(window)) = (next.and_then(|next| all.get(next)), self.on.window()) {
            window.makeFirstResponder(Some(next));
            next.scrollRectToVisible(next.bounds());
        }
        true
    }
}

/// The keyboard does: to the one that is open, in the `list`, and back to its tile. With the pointer nobody wants a ring
/// around that.
pub fn goes_along(all: &NSView, [list, grid]: [&Buttons; 2], was: Option<usize>, at: Option<usize>) {
    let Some(window) = all.window() else { return };
    let writer = window.firstResponder();
    if writer.is_some_and(|writer| writer.downcast_ref::<NSTextView>().is_some()) {
        return;
    }
    let event = NSApplication::sharedApplication(all.mtm()).currentEvent();
    let by_key = event.is_some_and(|event| event.r#type() == NSEventType::KeyDown);
    let next = match (was, at) {
        (_, Some(at)) => list.at(at),
        (Some(was), None) if by_key => grid.at(was),
        _ => None,
    };
    window.makeFirstResponder(next.as_deref().map(|next| next as &NSResponder));
    if let Some(next) = next {
        next.scrollRectToVisible(next.bounds());
    }
}

pub fn ground(mtm: MainThreadMarker) -> Retained<Ground> {
    // SAFETY: `init` of an NSView.
    unsafe { msg_send![Ground::alloc(mtm), init] }
}
