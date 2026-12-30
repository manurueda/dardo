//! What it shows for one order, as a picture for a page that says what one can ask for: painted by
//! what paints it over the screen, so that the two look the same.

use std::rc::Rc;
use std::time::{Duration, Instant};

use dardo_language::{Texts, Written, texts};
use dardo_protocol::brain::PlanUpdated;
use dardo_protocol::{Label, Payment};
use dardo_system::{Point, Rect};
use objc2::MainThreadMarker;
use objc2::rc::{Retained, autoreleasepool};
use objc2_core_foundation::CFRetained;
use objc2_core_graphics::{
    CGBitmapContextCreateImage, CGBitmapContextGetBytesPerRow, CGBitmapContextGetData, CGContext, CGImage,
};
use objc2_quartz_core::CALayer;

use crate::choices::Choices;
use crate::geometry::Size;
use crate::list::List;
use crate::motion::{Body, Motion};
use crate::notice::Stops;
use crate::overlay::Checklist;
use crate::paint::{Canvas, Companion, Sheet, at_once, point, rect};
use crate::payment::PayWords;
use crate::question::Asks;
use crate::stage::Stage;
use crate::theme::Look;
use crate::to_try::WhatsNew;

/// What there is to see of an order.
#[derive(Debug, Clone, PartialEq)]
pub enum Act {
    /// The words, while somebody says them.
    Hears(String),
    /// What it answers.
    Says(String),
    /// What it writes where they are.
    Types(String),
    /// It waits for a yes.
    Asks(Asks),
    /// It will do this in a moment, unless they say no.
    Announces(String, Stops),
    /// It waits for the yes to a payment.
    Pays(Payment, PayWords),
    /// The parts of a long job, and how many of them are done.
    Lists(Vec<String>, usize),
    /// What they have to do. The last one is new.
    HasToDo(Vec<String>),
    /// What newer versions brought.
    Brings(WhatsNew),
    /// It is done, and there is nothing to say.
    Done,
}

/// A picture of that.
#[derive(Debug, Clone, PartialEq)]
pub struct Still {
    pub act: Act,
    pub shown_in: Option<Written>,
}

/// Where the picture goes: how much room there is, and how the window looks.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Shown {
    pub width: f64,
    pub height: f64,
    /// So much more of the wallpaper there is at both sides, for who shows it smaller or moves it.
    pub beyond: f64,
    pub is_dark: bool,
    /// Increase Contrast.
    pub is_strong: bool,
    /// Pixels to a point.
    pub scale: f64,
}

/// It is as it is after its letters and its glass have come, and what goes on by itself as it is
/// that long after it began.
const LATER: Duration = Duration::from_millis(1300);
const GOES_ON: Duration = Duration::from_millis(400);
/// The screen that it is on, large enough for all that it shows, and where they point. The card of a
/// payment leans to a pointer that is near.
const SCREEN: Size = Size::new(1200.0, 800.0);
const POINTER: Point = Point::new(400.0, 300.0);
const FAR: Point = Point::new(9000.0, 9000.0);
/// So much is free at least at its sides, and over and under it.
const FREE: Size = Size::new(16.0, 9.0);

impl Still {
    /// All of it in the middle, on a wallpaper, and smaller than on the screen when there is no room
    /// for it. Not while a view draws. `None`: this Mac cannot paint it.
    pub fn paint(&self, on: Shown) -> Option<CFRetained<CGImage>> {
        // What it takes of the graphics card goes back with each picture. There is only so much for one program.
        autoreleasepool(|_| self.painted(on))
    }

    fn painted(&self, on: Shown) -> Option<CFRetained<CGImage>> {
        let canvas = |scale| Canvas {
            look: Look {
                is_dark: on.is_dark,
                is_strong: on.is_strong,
                ..Look::default()
            },
            scale,
            still_at: Some(GOES_ON),
        };
        let all = at_once(|| Sheet::new(&self.layers(canvas(1.0)), SCREEN, 1.0))?;
        let there = inked(&all.painted())?;
        let less = [(there.w, FREE.w, on.width), (there.h, FREE.h, on.height)];
        let less = less.map(|(there, free, room)| (there + 2.0 * free) / room);
        let less = less.into_iter().fold(1.0, f64::max);

        let part = Size::new(on.width + 2.0 * on.beyond, on.height).times(less);
        let canvas = canvas(on.scale / less);
        let sheet = at_once(|| {
            let desk = canvas.desk(part.at(0.0, 0.0), true);
            let all = self.layers(canvas);
            let Rect { x, y, h, .. } = part.around(there.center());
            // A picture counts from its bottom.
            all.setFrame(rect(SCREEN.at(-x, y + h - SCREEN.h)));
            desk.addSublayer(&all);
            Sheet::new(&desk, part, canvas.scale)
        })?;
        CGBitmapContextCreateImage(Some(&sheet.painted()))
    }

    /// All that is on the screen for it, and nothing else.
    fn layers(&self, canvas: Canvas) -> Retained<CALayer> {
        let start = Instant::now();
        let choices = Choices {
            shown_in: self.shown_in,
            ..Choices::default()
        };
        let (mut stage, scene) = Stage::new(choices, start);
        self.act.tell(&mut stage, start);
        let (scene, now) = (scene.borrow().clone(), start + LATER);
        let screen = SCREEN.at(0.0, 0.0);
        let all = canvas.desk(screen, false);
        let steps = scene.large(now).map(|large| large.list);
        let list = steps.or_else(|| scene.to_do(now)).or_else(|| scene.news(now));
        if let Some(list) = list {
            let card = card(&list, canvas, texts(self.shown_in), now);
            card.iter().for_each(|layer| all.addSublayer(layer));
            return all;
        }
        let mut body = Motion::default().step(&scene, POINTER, false, now);
        if let Act::Pays(..) = self.act {
            body = Body {
                is_shown: false,
                pointer: FAR,
                ..body
            };
        }
        let mut companion = Companion::new(canvas, screen);
        companion.show(&scene, &body, now);
        all.addSublayer(&companion.layer);
        all
    }
}

impl Act {
    fn tell(&self, stage: &mut Stage, start: Instant) {
        match self {
            Act::Hears(words) => {
                stage.microphone(true, start);
                stage.level(0.6);
                stage.transcript(words, start);
            }
            Act::Says(words) => stage.say(words, start),
            Act::Types(words) => stage.typing(words, start),
            Act::Asks(asks) => {
                stage.label(Label::Asking, start);
                // It waits without an end.
                stage.ask(asks.clone(), None::<Duration>, start);
            }
            Act::Announces(about, stops) => {
                stage.label(Label::Working, start);
                stage.notice(about, stops.clone(), Duration::from_secs(3), start);
            }
            Act::Pays(payment, words) => {
                stage.label(Label::Asking, start);
                stage.ask_to_pay(payment.clone(), String::new(), *words, start);
            }
            Act::Lists(steps, done) => {
                stage.label(Label::Working, start);
                let plan = PlanUpdated {
                    steps: steps.clone(),
                    done: *done,
                    ..PlanUpdated::default()
                };
                stage.plan(&plan, start);
            }
            Act::HasToDo(all) => {
                stage.to_do(&all[..all.len().saturating_sub(1)], start);
                stage.to_do(all, start + Duration::from_millis(10));
            }
            Act::Brings(new) => stage.whats_new(Some(new), start),
            // Its light goes out from it then.
            Act::Done => stage.done(start + LATER - Duration::from_millis(160)),
        }
    }
}

/// A list on its card, whose window nobody ever sees, and under it what is around it.
fn card(list: &List, canvas: Canvas, words: &Texts, now: Instant) -> [Retained<CALayer>; 2] {
    let main = MainThreadMarker::new().expect("AppKit makes a card only on the main thread");
    let mut card = Checklist::new(main, canvas, list, words, SCREEN.h, Rc::new(|_| {}));
    card.show(list, &words.spoken, now);
    let area = card.plate.size.at(POINTER.x, POINTER.y);
    let (around, _window) = (card.plate.around(canvas), card.in_window(main));
    around.layer.setPosition(point(Point::new(area.x, area.y)));
    let under = canvas.over(SCREEN.at(0.0, 0.0));
    under.addSublayer(&around.layer);
    let card = card.as_layer(canvas);
    // A picture counts from its bottom.
    card.setFrame(rect(Rect {
        y: SCREEN.h - area.bottom(),
        ..area
    }));
    [under, card]
}

/// The part of a sheet with one pixel to a point that something is on. What only glows there does not
/// count. `None`: it is empty.
fn inked(sheet: &CGContext) -> Option<Rect> {
    const GLOWS: u8 = 150;
    let row = CGBitmapContextGetBytesPerRow(Some(sheet));
    // SAFETY: the memory is that of the bitmap as long as that lives, with four bytes for each pixel.
    let bytes = unsafe {
        let data = CGBitmapContextGetData(Some(sheet)).cast::<u8>();
        std::slice::from_raw_parts(data, row * SCREEN.h as usize)
    };
    let is_there = |pixel: &[u8]| pixel[3] > GLOWS;
    let rows: Vec<&[u8]> = bytes.chunks(row).collect();
    let top = rows.iter().position(|row| row.chunks(4).any(is_there))?;
    let bottom = rows.iter().rposition(|row| row.chunks(4).any(is_there))? + 1;
    let left = rows.iter().filter_map(|row| row.chunks(4).position(is_there)).min()?;
    let right = rows.iter().filter_map(|row| row.chunks(4).rposition(is_there)).max()? + 1;
    let [left, top, right, bottom] = [left, top, right, bottom].map(|at| at as f64);
    Some(Rect::new(left, top, right - left, bottom - top))
}
