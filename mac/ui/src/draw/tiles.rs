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
use super::faces::{Face, On};
use super::glass::plate_of;
use super::mirror::{right, seen};
use super::plates::ROUND;
use super::shapes::area;
use super::sheet::{Floor, Sheet};
use super::still::{EDGE, StillView, TILE};
use super::target::{Act, Target};
use super::tile::{NAME, SIZE, is_whole};
use crate::page::{Do, Kind, Look, Tile, Tiles, Under};

/// Between two tiles, and between two of the list.
const BETWEEN: f64 = 12.0;
const LISTED: f64 = 4.0;
/// So many are in a row.
const ACROSS: usize = 3;
/// The first one, when there would be one alone in the last row.
const WIDE: NSSize = NSSize::new(ACROSS as f64 * (SIZE.width + BETWEEN) - BETWEEN, SIZE.height);
/// The sheet, beside the list. What is on it keeps this distance to its edges.
const SHEET: Floor = Floor {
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

    pub fn show(&self, tiles: Tiles, is_news: bool) {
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
            self.goes_along(was, at);
        }
        self.grid.hide(at.is_some());
        self.list.hide(at.is_none());
        self.plate.setHidden(at.is_none());
        self.sheet.view().setHidden(at.is_none());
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

    /// The keyboard does: to the one that is open, in the list, and back to its tile. With the
    /// pointer nobody wants a ring around that.
    fn goes_along(&self, was: Option<usize>, at: Option<usize>) {
        let Some(window) = self.all.window() else { return };
        let writer = window.firstResponder();
        if writer.is_some_and(|writer| writer.downcast_ref::<NSTextView>().is_some()) {
            return;
        }
        let event = NSApplication::sharedApplication(self.all.mtm()).currentEvent();
        let by_key = event.is_some_and(|event| event.r#type() == NSEventType::KeyDown);
        let next = match (was, at) {
            (_, Some(at)) => self.list.at(at),
            (Some(was), None) if by_key => self.grid.at(was),
            _ => None,
        };
        window.makeFirstResponder(next.as_deref().map(|next| next as &NSResponder));
        if let Some(next) = next {
            next.scrollRectToVisible(next.bounds());
        }
    }

    /// The keyboard goes from tile to tile, and in the list to the next one, which opens.
    /// `false`: none of them has it.
    pub fn step(&self, arrow: Arrow) -> bool {
        match (self.open.get(), arrow) {
            (Some(at), Arrow::Down(by)) => {
                if let Some(next) = at.checked_add_signed(by.into()).and_then(|next| self.list.at(next)) {
                    // SAFETY: both were set together.
                    unsafe { next.sendAction_to(next.action(), next.target().as_deref()) };
                }
                true
            }
            (Some(_), Arrow::Across(_)) => false,
            (None, arrow) => self.grid.step(arrow),
        }
    }
}

/// All the tiles, or all of the list. One scrolls them when there are many.
struct Buttons {
    scroll: Retained<Scroll>,
    on: Retained<Ground>,
    width: f64,
    free: Free,
    face: Face,
    all: RefCell<Vec<(Retained<Button>, Retained<Target>)>>,
    /// On the first tile, while that is as wide as three.
    still: OnceCell<Retained<StillView>>,
    is_wide: Cell<bool>,
    act: Act,
}

impl Buttons {
    fn new(face: Face, width: f64, free: Free, act: &Act, mtm: MainThreadMarker) -> Buttons {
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
        Buttons {
            scroll: Scroll::new(&on, mtm),
            on,
            width,
            free,
            face,
            all: RefCell::default(),
            still: OnceCell::new(),
            is_wide: Cell::new(false),
            act: act.clone(),
        }
    }

    fn show(&self, name: &str, tiles: &[Tile], open: Option<usize>, press: &Do<usize>) {
        self.on.setAccessibilityLabel(Some(&NSString::from_str(name)));
        let still = match tiles.first().map(|tile| &tile.under) {
            Some(Under::Seen(_, still)) if self.face == Face::Tile && tiles.len() % ACROSS == 1 => Some(still),
            _ => None,
        };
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
            let there = self.place(place);
            end = there.max().y;
            button.setFrame(seen(&self.on, self.width, there));
        }
        self.on.setFrameSize(NSSize::new(self.width, end + self.free.bottom));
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
        let (row, column, size, between) = match self.face {
            Face::Tile if self.is_wide.get() && place == 0 => (0, 0, WIDE, BETWEEN),
            Face::Tile => {
                let place = if self.is_wide.get() { place + ACROSS - 1 } else { place };
                (place / ACROSS, place % ACROSS, SIZE, BETWEEN)
            }
            _ => (place, 0, NAME, LISTED),
        };
        let left = self.free.edge + column as f64 * (size.width + between);
        let top = self.free.top + row as f64 * (size.height + between);
        area(left, top, size.width, size.height)
    }

    fn at(&self, place: usize) -> Option<Retained<Button>> {
        self.all.borrow().get(place).map(|(button, _)| button.clone())
    }

    fn hide(&self, is_hidden: bool) {
        if is_hidden {
            self.all.borrow().iter().for_each(|(button, _)| button.is_gone());
        }
        self.scroll.setHidden(is_hidden);
    }

    fn begin(&self) {
        let clip = self.scroll.contentView();
        clip.scrollToPoint(NSRect::ZERO.origin);
        self.scroll.reflectScrolledClipView(&clip);
    }

    fn step(&self, arrow: Arrow) -> bool {
        let all = self.all.borrow();
        let Some(now) = all.iter().position(|(button, _)| has_keyboard(button)) else {
            return false;
        };
        let next = match arrow {
            Arrow::Across(by) => now.checked_add_signed((by * right(&self.on)).into()),
            // The nearest one of the next row.
            Arrow::Down(by) => {
                let here = self.place(now).min();
                let row = here.y + f64::from(by) * (SIZE.height + BETWEEN);
                let far = |place: &usize| (self.place(*place).min().x - here.x).abs();
                let next = (0..all.len()).filter(|place| self.place(*place).min().y == row);
                next.min_by(|one, other| far(one).total_cmp(&far(other)))
            }
        };
        if let (Some((next, _)), Some(window)) = (next.and_then(|next| all.get(next)), self.on.window()) {
            window.makeFirstResponder(Some(next));
            next.scrollRectToVisible(next.bounds());
        }
        true
    }
}

pub fn ground(mtm: MainThreadMarker) -> Retained<Ground> {
    // SAFETY: `init` of an NSView.
    unsafe { msg_send![Ground::alloc(mtm), init] }
}
