//! A page: its rows below each other, and the plates that they lie on.

use std::cell::RefCell;

use dardo_stage::Scroll;
use objc2::rc::Retained;
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, Message, define_class, msg_send};
use objc2_app_kit::{NSButton, NSLayoutAttribute, NSStackView, NSTextField, NSUserInterfaceLayoutOrientation, NSView};
use objc2_foundation::{NSEdgeInsets, NSPoint, NSRect};

use super::button::{Button, has_keyboard};
use super::ground::{EDGE, Laid, lay};
use super::invite;
use super::lesson::LessonView;
use super::look::Theme;
use super::mirror::draw_as_read;
use super::plates::{ROUND, draw_line, draw_plate};
use super::row::{IN, Room, RowView};
use super::shapes::area;
use super::still::StillView;
use super::target::Act;
use crate::page::{Page, Row};

/// The room that a page has.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Floor {
    pub width: f64,
    /// So much stays free over its first row and under its last one.
    pub top: f64,
    pub bottom: f64,
    /// From its sides to the plates, and from there to the words.
    pub edge: f64,
    pub pad: f64,
    /// From one plate to the next.
    pub between: f64,
}

struct Ivars {
    floor: Floor,
    laid: RefCell<Laid>,
}

define_class!(
    /// It begins at the top, so a long page is scrolled to its beginning.
    // SAFETY: it only draws under what NSStackView has placed.
    #[unsafe(super(NSStackView))]
    #[thread_kind = MainThreadOnly]
    #[ivars = Ivars]
    struct Column;

    impl Column {
        #[unsafe(method(isFlipped))]
        fn is_flipped(&self) -> bool {
            true
        }

        #[unsafe(method(drawRect:))]
        fn draw(&self, _: NSRect) {
            let Ivars { floor, laid } = self.ivars();
            let (laid, rows) = (laid.borrow(), self.arrangedSubviews());
            let frame = |place: usize| rows.objectAtIndex(place).frame();
            let is_strong = Theme::of(self).is_strong;
            for plate in &laid.plates {
                let (first, last) = (frame(plate.start), frame(plate.end - 1));
                let height = last.max().y - first.min().y + 2.0 * EDGE;
                let plate = area(first.min().x, first.min().y - EDGE, first.size.width, height);
                draw_plate(plate, ROUND, is_strong);
            }
            if let Some(place) = laid.lit {
                invite::glow(frame(place));
            }
            draw_as_read(self, || {
                for (place, is_in) in &laid.lined {
                    let (above, below) = (frame(*place), frame(place + 1));
                    let pad = floor.pad + if *is_in { IN } else { 0.0 };
                    let [from, to] = [above.min().x + pad, above.max().x];
                    let at = (above.max().y + below.min().y) / 2.0;
                    let is_counted = laid.counted == Some(*place);
                    let line = if is_counted { [at, 1.0] } else { [at - 0.25, 0.5] };
                    draw_line(from, to, line, is_strong);
                }
            });
        }
    }
);

/// A page on the screen.
pub struct Sheet {
    scroll: Retained<Scroll>,
    column: Retained<Column>,
    rows: RefCell<Vec<RowView>>,
    act: Act,
    mtm: MainThreadMarker,
}

impl Sheet {
    pub fn new(floor: Floor, act: &Act, mtm: MainThreadMarker) -> Sheet {
        let column = Column::alloc(mtm).set_ivars(Ivars {
            floor,
            laid: RefCell::default(),
        });
        // SAFETY: `init` of an NSStackView.
        let column: Retained<Column> = unsafe { msg_send![super(column), init] };
        column.setOrientation(NSUserInterfaceLayoutOrientation::Vertical);
        // All rows are as wide. With any other, AppKit forgets what is free beside them where
        // one reads from the right.
        column.setAlignment(NSLayoutAttribute::CenterX);
        column.setSpacing(0.0);
        column.setTranslatesAutoresizingMaskIntoConstraints(false);
        let width = column.widthAnchor().constraintEqualToConstant(floor.width);
        width.setActive(true);
        let scroll = Scroll::new(&column, mtm);
        let clip = scroll.contentView();
        column
            .topAnchor()
            .constraintEqualToAnchor(&clip.topAnchor())
            .setActive(true);
        column
            .leadingAnchor()
            .constraintEqualToAnchor(&clip.leadingAnchor())
            .setActive(true);
        Sheet {
            scroll,
            column,
            rows: RefCell::default(),
            act: act.clone(),
            mtm,
        }
    }

    /// Only what is different changes. `is_news`: the app says so, and what a
    /// control shows after the user touched it counts no more.
    pub fn show(&self, page: Page, is_news: bool) {
        let mut old = self.rows.take();
        let fields: Vec<Retained<NSTextField>> = old.iter().filter_map(RowView::field).collect();
        let rows: Vec<RowView> = page
            .0
            .into_iter()
            .map(|row| match old.iter().position(|view| view.is_like(&row)) {
                Some(place) => {
                    let mut view = old.remove(place);
                    view.update(row, is_news);
                    view
                }
                None => self.make(row),
            })
            .collect();
        for gone in old {
            gone.view().removeFromSuperview();
        }
        for (place, row) in rows.iter().enumerate() {
            self.put(row, place);
        }
        let places: Vec<_> = rows.iter().map(RowView::place).collect();
        let floor = self.floor();
        let laid = lay(&places, floor.between);
        self.column.setEdgeInsets(NSEdgeInsets {
            top: floor.top + laid.ends[0],
            left: floor.edge,
            bottom: floor.bottom + laid.ends[1],
            right: floor.edge,
        });
        for (row, gap) in rows.iter().zip(&laid.gaps) {
            self.column.setCustomSpacing_afterView(*gap, row.view());
        }
        self.column.ivars().laid.replace(laid);
        self.column.setNeedsDisplay(true);
        // Of what they are asked now they can write at once.
        let asked = rows.iter().filter(|row| row.is_asked()).find_map(RowView::field);
        let new = asked.filter(|field| !fields.contains(field));
        *self.rows.borrow_mut() = rows;
        if let (Some(field), Some(window)) = (new, self.scroll.window()) {
            window.makeFirstResponder(Some(&field));
        }
    }

    fn floor(&self) -> Floor {
        self.column.ivars().floor
    }

    fn make(&self, row: Row) -> RowView {
        let floor = self.floor();
        let room = Room {
            width: floor.width - 2.0 * floor.edge,
            pad: floor.pad,
        };
        let width = room.width;
        let made = RowView::new(row, room, &self.act, self.mtm);
        let anchor = made.view().widthAnchor();
        anchor.constraintEqualToConstant(width).setActive(true);
        made
    }

    /// One that is there already is not touched.
    fn put(&self, row: &RowView, place: usize) {
        let there = self.column.arrangedSubviews();
        if there.len() <= place || &*there.objectAtIndex(place) != row.view() {
            self.column.insertArrangedSubview_atIndex(row.view(), place as isize);
        }
    }

    pub fn view(&self) -> &NSView {
        &self.scroll
    }

    /// Of all of the page.
    pub fn height(&self) -> f64 {
        self.column.fittingSize().height
    }

    /// The keyboard goes to the button so many below the one that has it, or
    /// above it. The first time to the first one, or to the last.
    pub fn step(&self, by: isize) {
        let Some(window) = self.scroll.window() else { return };
        let buttons: Vec<Retained<NSButton>> = self.rows.borrow().iter().flat_map(RowView::buttons).collect();
        let last = buttons.len() as isize - 1;
        let place = match buttons.iter().position(|button| has_keyboard(button)) {
            Some(place) => (place as isize + by).clamp(0, last),
            None if by > 0 => 0,
            None => last,
        };
        if let Some(next) = usize::try_from(place).ok().and_then(|place| buttons.get(place)) {
            window.makeFirstResponder(Some(next));
        }
    }

    /// The key that invites is no row, so it has no keyboard with the pointer over
    /// it. `false`: the pointer is elsewhere.
    pub fn press_what_invites(&self) -> bool {
        let buttons: Vec<Retained<NSButton>> = self.rows.borrow().iter().flat_map(RowView::buttons).collect();
        let invites = |button: &&Retained<NSButton>| button.downcast_ref::<Button>().is_some_and(Button::invites);
        let key = buttons.iter().find(invites);
        if let Some(key) = key {
            // SAFETY: a button asks nothing of who presses it.
            unsafe { key.performClick(None) };
        }
        key.is_some()
    }

    /// The first place to write in.
    pub fn field(&self) -> Option<Retained<NSTextField>> {
        self.rows.borrow().iter().find_map(RowView::field)
    }

    /// The first picture of something that one can say.
    pub fn still(&self) -> Option<Retained<StillView>> {
        self.rows.borrow().iter().find_map(RowView::still)
    }

    /// The drawing of how the key to talk goes.
    pub fn lesson(&self) -> Option<Retained<LessonView>> {
        self.rows.borrow().iter().find_map(RowView::lesson)
    }

    /// All of its rows but those with a picture.
    pub fn words(&self) -> Vec<Retained<NSView>> {
        let rows = self.rows.borrow();
        let words = rows.iter().filter(|row| row.still().is_none());
        words.map(|row| row.view().retain()).collect()
    }

    /// What is above everything else is seen again.
    pub fn begin(&self) {
        let clip = self.scroll.contentView();
        clip.scrollToPoint(NSPoint::ZERO);
        self.scroll.reflectScrolledClipView(&clip);
    }
}
