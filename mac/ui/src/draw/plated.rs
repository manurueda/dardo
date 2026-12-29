//! A page that lies on one plate. The plate stays, and one scrolls what is on it.

use std::cell::RefCell;

use objc2::MainThreadMarker;
use objc2::rc::Retained;
use objc2_app_kit::{NSAutoresizingMaskOptions, NSView};
use objc2_foundation::NSSize;

use super::glass::plate_of;
use super::plates::ROUND;
use super::shapes::area;
use super::sheet::{Floor, Sheet};
use super::target::Act;
use super::tiles::{Free, Ground, ground};
use crate::page::Plate;

/// Until it has its place: it grows with that.
const HIGH: f64 = 400.0;

pub struct Plated {
    all: Retained<Ground>,
    sheet: Sheet,
    /// What they looked for the last time.
    of: RefCell<String>,
}

impl Plated {
    pub fn new(free: Free, floor: Floor, act: &Act, mtm: MainThreadMarker) -> Plated {
        let (all, sheet) = (ground(mtm), Sheet::new(floor, act, mtm));
        all.setFrameSize(NSSize::new(floor.width + 2.0 * free.edge, HIGH));
        let plate = plate_of(0.0, ROUND, mtm);
        for view in [&*plate, sheet.view()] {
            view.setFrame(area(free.edge, free.top, floor.width, HIGH - free.top - free.bottom));
            view.setAutoresizingMask(NSAutoresizingMaskOptions::ViewHeightSizable);
            all.addSubview(view);
        }
        Plated {
            all,
            sheet,
            of: RefCell::default(),
        }
    }

    pub fn view(&self) -> &NSView {
        &self.all
    }

    /// `begins`: they have just opened it.
    pub fn show(&self, plate: Plate, is_news: bool, begins: bool) {
        let Plate { page, of } = plate;
        self.sheet.show(page, is_news);
        if self.of.replace(of.clone()) != of || begins {
            self.sheet.begin();
        }
    }
}
