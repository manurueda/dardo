//! What they told Dardo to remember: a tile for each. The one that they open is a card that they write on, and the others are a
//! list beside that.

use std::cell::Cell;

use dardo_stage::lettering::Weight;
use objc2::MainThreadMarker;
use objc2::rc::Retained;
use objc2_app_kit::{NSAccessibility, NSAccessibilityStaticTextRole, NSAutoresizingMaskOptions, NSResponder, NSView};
use objc2_foundation::{NSRect, NSSize, NSString};

use super::arrows::Arrow;
use super::drawn::Drawn;
use super::faces::Face;
use super::look::Theme;
use super::mirror::{is_from_right, seen, turn};
use super::private::for_all_eyes;
use super::shapes::{area, within};
use super::sheet::{Floor, Sheet};
use super::target::Act;
use super::tile::{NAME, SIZE};
use super::tiles::{BETWEEN, Buttons, Free, Ground, SHEET, goes_along, ground};
use super::words::Setting;
use crate::page::{Cards, Style};

/// The room of a card. It lies on a plate that is as high as what is on it, and more can stand under that.
const CARD: Floor = Floor {
    top: 0.0,
    pad: 20.0,
    ..SHEET
};
/// Of a line that stands where more of them would be.
const LINE: f64 = 21.0;

pub struct Carded {
    all: Retained<Ground>,
    free: Free,
    grid: Buttons,
    list: Buttons,
    card: Sheet,
    /// Where more of them would be.
    none: Retained<Drawn>,
    /// The one that is open, by its place. A new one has none.
    open: Cell<Option<Option<usize>>>,
    /// They have written on it.
    is_written: Cell<bool>,
}

impl Carded {
    pub fn new(free: Free, act: &Act, mtm: MainThreadMarker) -> Carded {
        let all = ground(mtm);
        let width = 2.0 * free.edge + NAME.width + BETWEEN + CARD.width;
        // As high as anything, until it has its place.
        all.setFrameSize(NSSize::new(width, 2.0 * SIZE.height));
        let none = Drawn::new(NSSize::new(width - 2.0 * free.edge, 2.0 * LINE), 0.0, mtm);
        // SAFETY: a constant of AppKit.
        none.setAccessibilityRole(Some(unsafe { NSAccessibilityStaticTextRole }));
        let made = Carded {
            grid: Buttons::new(Face::Tile, width, free, act, mtm),
            list: Buttons::new(Face::Listed, 2.0 * free.edge + NAME.width, free, act, mtm),
            card: Sheet::new(CARD, act, mtm),
            none,
            open: Cell::new(None),
            is_written: Cell::new(false),
            all,
            free,
        };
        for view in [made.grid.view(), made.list.view(), made.card.view()] {
            view.setAutoresizingMask(NSAutoresizingMaskOptions::ViewHeightSizable);
            made.all.addSubview(view);
        }
        let around = NSAutoresizingMaskOptions::ViewMinYMargin | NSAutoresizingMaskOptions::ViewMaxYMargin;
        made.none.setAutoresizingMask(around);
        made.all.addSubview(&made.none);
        made
    }

    pub fn view(&self) -> &NSView {
        &self.all
    }

    pub fn show(&self, cards: Cards, is_news: bool) {
        let Cards {
            name,
            tiles,
            late,
            press,
            open,
            is_written,
            is_private,
            none,
        } = cards;
        for_all_eyes(self.card.view(), !is_private);
        let now = open.as_ref().map(|(at, _)| *at);
        let was = self.open.replace(now);
        let was_written = self.is_written.replace(is_written);
        self.grid.part(late);
        self.list.part(late);
        self.place();
        self.grid.show(name, &tiles, None, &press);
        self.list.show(name, &tiles, now.flatten(), &press);
        if let Some((_, page)) = open {
            self.card.show(page, is_news);
        }
        self.says(none.filter(|_| now.is_none()));
        self.grid.hide(now.is_some());
        self.list.hide(now.is_none());
        self.card.view().setHidden(now.is_none());
        if was != now {
            self.card.begin();
        }
        match now {
            Some(None) if was != now => self.writes_the_first(),
            // What they wrote is of the other one, or they are through with it: the next key is for the list.
            Some(Some(at)) if was != now || was_written && !is_written => self.listens_at(at),
            None if was != now => goes_along(&self.all, [&self.list, &self.grid], was.flatten(), None),
            _ => {}
        }
    }

    /// They have just opened the page.
    pub fn begin(&self) {
        self.grid.begin();
        self.list.begin();
        if let Some(row) = self.open.get().flatten().and_then(|at| self.list.at(at)) {
            shows(&row);
        }
    }

    fn place(&self) {
        let NSSize { width, height } = self.all.bounds().size;
        let Free { edge, top, bottom } = self.free;
        let card = area(width - edge - CARD.width, top, CARD.width, height - top - bottom);
        let list = area(0.0, 0.0, 2.0 * edge + NAME.width, height);
        for (view, place) in [
            (self.grid.view(), self.all.bounds()),
            (self.list.view(), list),
            (self.card.view(), card),
        ] {
            view.setFrame(seen(&self.all, width, place));
        }
    }

    /// In the middle of what the tiles leave free: what one can say, and what comes of that.
    fn says(&self, lines: Option<[String; 2]>) {
        self.none.setHidden(lines.is_none());
        let Some(lines) = lines else { return };
        let heard = lines.iter().filter(|line| !line.is_empty());
        let heard = heard.map(String::as_str).collect::<Vec<_>>().join(". ");
        // SAFETY: words are what a text has.
        unsafe { self.none.setAccessibilityValue(Some(&NSString::from_str(&heard))) };
        let NSSize { width, height } = self.all.bounds().size;
        let end = self.grid.end();
        let top = end + ((height - end) / 2.0 - LINE).max(0.0);
        let there = area(self.free.edge, top, width - 2.0 * self.free.edge, 2.0 * LINE);
        self.none.setFrame(seen(&self.all, width, there));
        self.none.show(Box::new(move |whole| draw_lines(&lines, whole)));
    }

    fn writes_the_first(&self) {
        if let (Some(field), Some(window)) = (self.card.field(), self.all.window()) {
            // It is new, and AppKit ends the writing when it gets its side after the keyboard.
            if let Some(all) = window.contentView() {
                turn(&field, is_from_right(&all));
            }
            window.makeFirstResponder(Some(&field));
        }
    }

    fn listens_at(&self, at: usize) {
        if let (Some(row), Some(window)) = (self.list.at(at), self.all.window()) {
            window.makeFirstResponder(Some(&row as &NSResponder));
            shows(&row);
        }
    }

    /// The keyboard goes from tile to tile, and in the list to the next one, which opens. `false`: none of them has it.
    pub fn step(&self, arrow: Arrow) -> bool {
        match (self.open.get(), arrow) {
            (Some(Some(at)), Arrow::Down(by)) => self.list.press_beside(at, by),
            (Some(_), _) => false,
            (None, arrow) => self.grid.step(arrow),
        }
    }
}

/// With the one before it and the next one: what is at the edge of a list fades there.
fn shows(row: &NSView) {
    row.scrollRectToVisible(within(row.bounds(), -NAME.height));
}

fn draw_lines([says, then]: &[String; 2], whole: NSRect) {
    let theme = Theme::now();
    let says = (says, Setting::of(Style::Body).weighing(Weight::Medium));
    for (line, (words, setting)) in [says, (then, Setting::of(Style::Pale))].into_iter().enumerate() {
        let wide = setting.width(words).min(whole.size.width);
        let top = whole.origin.y + line as f64 * LINE;
        setting.write(words, area(whole.mid().x - wide / 2.0, top, wide, LINE), theme);
    }
}
