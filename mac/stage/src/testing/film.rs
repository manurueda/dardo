//! A film of what is shown: one scene after another, each as it is on the screen at
//! that moment, over pictures of a desk.

use std::io::{self, Write};
use std::iter::once;
use std::rc::Rc;
use std::time::Instant;

use dardo_language::texts;
use dardo_system::{Point, Rect};
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{AnyThread, MainThreadMarker};
use objc2_app_kit::{NSBitmapImageRep, NSWindow};
use objc2_core_foundation::CFRetained;
use objc2_core_graphics::{
    CGBitmapContextCreateImage, CGBitmapContextGetBytesPerRow, CGBitmapContextGetData, CGBitmapContextGetHeight,
    CGBitmapContextGetWidth, CGBlendMode, CGContext, CGImage,
};
use objc2_foundation::NSData;
use objc2_quartz_core::{CACurrentMediaTime, CALayer};

use crate::choices::TextSize;
use crate::geometry::Size;
use crate::layout;
use crate::list::List;
use crate::motion::{Body, Motion};
use crate::overlay::{Card, Checklist};
use crate::paint::{
    Around, Canvas, Companion, Dress, Outline, Pane, Played, STRIP, Strip, at_once, bitmap, png, rect, scale_shadows,
};
use crate::scene::Scene;
use crate::taken::Taken;
use crate::theme::Look;
use crate::underline::grown;

/// How the strip looks and where it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Way {
    pub dress: Dress,
    /// Where the list has been so far: at the right, under the menus.
    pub is_aside: bool,
}

pub struct Film {
    main: MainThreadMarker,
    canvas: Canvas,
    area: Rect,
    way: Way,
    motion: Motion,
    companion: Companion,
    strip: Option<Stripped>,
    list: Option<Listed>,
    answer: Option<Answered>,
    played: Played,
    sheet: CFRetained<CGContext>,
    /// What is behind it, and the same as one sees it through glass.
    desk: Option<CFRetained<CGImage>>,
    blurred: Option<CFRetained<CGImage>>,
    /// The pointer of the system, and how large that picture is.
    pointer: Option<(CFRetained<CGImage>, Size)>,
}

struct Stripped {
    strip: Strip,
    since: Instant,
    around: Still,
}

/// The card of a list in a window that nobody sees.
struct Listed {
    card: Checklist,
    around: Around,
    still: Option<Still>,
    says: Vec<(String, String)>,
    _window: Retained<NSWindow>,
}

struct Answered {
    number: u64,
    card: Card,
    around: Still,
    area: Rect,
    /// What it looks like, and how much of its lines was there then.
    picture: Option<(f64, Retained<CALayer>)>,
}

/// A picture of what is around something and stays as it is: soft shadows take long to
/// paint.
struct Still {
    layer: Retained<CALayer>,
    size: Size,
}

/// So far a shadow reaches at most.
const FAR: f64 = 90.0;

impl Still {
    /// Its places are from the top left corner of something that is so large.
    fn of(canvas: Canvas, around: &CALayer, size: Size) -> Still {
        let area = size.at(0.0, 0.0).grown(FAR);
        let (whole, over) = (canvas.group(), canvas.over(area));
        whole.setFrame(rect(Rect::new(0.0, 0.0, area.w, area.h)));
        whole.addSublayer(&over);
        over.addSublayer(around);
        scale_shadows(&whole, canvas.scale);
        let sheet = bitmap(Size::new(area.w, area.h), canvas.scale);
        whole.renderInContext(&sheet);
        scale_shadows(&whole, 1.0 / canvas.scale);
        around.removeFromSuperlayer();
        let layer = canvas.group();
        let image = CGBitmapContextCreateImage(Some(&sheet)).expect("no memory for a picture");
        let image: &AnyObject = (*image).as_ref();
        // SAFETY: an image can be the contents of a layer.
        unsafe { layer.setContents(Some(image)) };
        Still { layer, size }
    }
}

impl Film {
    /// `area`: the display, whose top left corner is at 0, 0.
    pub fn new(area: Rect, is_dark: bool, text_size: TextSize, scale: f64, way: Way) -> Film {
        let canvas = Canvas {
            look: Look {
                is_dark,
                text_size,
                ..Look::default()
            },
            scale,
            still_at: None,
        };
        Film {
            main: MainThreadMarker::new().expect("AppKit makes a card only on the main thread"),
            canvas,
            area,
            way,
            motion: Motion::default(),
            companion: at_once(|| Companion::new(canvas, area)),
            strip: None,
            list: None,
            answer: None,
            played: Played::default(),
            sheet: bitmap(Size::new(area.w, area.h), scale),
            desk: None,
            blurred: None,
            pointer: None,
        }
    }

    /// From now on that is behind it: a picture as a file.
    pub fn behind(&mut self, picture: &[u8]) {
        self.desk = Some(opened(picture));
    }

    /// The same as one sees it through glass.
    pub fn through_glass(&mut self, picture: &[u8]) {
        self.blurred = Some(opened(picture));
    }

    /// The pointer of the system: a picture as a file, and how large it is. Its tip is
    /// at the top left corner.
    pub fn pointer(&mut self, picture: &[u8], wide: f64, high: f64) {
        self.pointer = Some((opened(picture), Size::new(wide, high)));
    }

    /// The next moment. `is_seen`: somebody looks at this one.
    pub fn step(&mut self, scene: &Scene, pointer: Point, now: Instant, is_seen: bool) {
        let body = self.motion.step(scene, pointer, false, now);
        // Else the memory of thousands of pictures would go only at the end.
        objc2::rc::autoreleasepool(|_| at_once(|| self.show(scene, &body, pointer, now, is_seen)));
    }

    fn show(&mut self, scene: &Scene, body: &Body, pointer: Point, now: Instant, is_seen: bool) {
        let (canvas, clock) = (self.canvas, CACurrentMediaTime());
        let all = canvas.group();
        all.setFrame(rect(Rect::new(0.0, 0.0, self.area.w, self.area.h)));
        let mut panes: Vec<Pane> = Vec::new();

        let place = self.strip(scene, now);
        let list = place.and_then(|place| self.list(scene, place, &all, now, is_seen, clock));
        panes.extend(&list);
        if let Some(Stripped { strip, around, .. }) = &self.strip {
            let over = canvas.over(self.area);
            over.addSublayer(&strip.layer);
            around.layer.setFrame(self.on_sheet(strip.area().grown(FAR)));
            around.layer.setOpacity(strip.layer.opacity());
            all.addSublayer(&around.layer);
            all.addSublayer(&over);
            panes.extend(strip.pane());
        }
        // What comes at the right stands under what is there of the list.
        let aside = place.filter(|_| self.way.is_aside);
        panes.extend(self.answer(scene, list.map(|pane| pane.area).or(aside), &all, now));
        self.companion.show(scene, body, now);
        let its: Vec<Pane> = self.companion.panes().into_iter().collect();
        // All that one sees of it: its light and its shadows reach so far.
        let near = its.iter().map(|pane| pane.area.grown(FAR));
        let near = near.chain(
            once(body.pose.tip)
                .chain(body.trail.iter().copied())
                .map(|place| Rect::new(place.x, place.y, 0.0, 0.0).grown(FAR)),
        );
        let ripple = body
            .ripple
            .map(|(place, _)| Rect::new(place.x, place.y, 0.0, 0.0).grown(FAR));
        let near = near.chain(ripple).reduce(union).unwrap_or(self.area);
        panes.extend(its);
        for layer in [&all, &self.companion.layer] {
            self.played.show(layer, clock, now);
        }
        if is_seen {
            self.paint(&all, near, &panes, pointer);
        }
    }

    /// Where it is once it has come.
    fn strip(&mut self, scene: &Scene, now: Instant) -> Option<Rect> {
        let Some(says) = scene.strip(now) else {
            self.strip = None;
            return None;
        };
        let (canvas, way) = (self.canvas, self.way);
        let size = STRIP.times(canvas.zoom());
        let Stripped { strip, since, .. } = self.strip.get_or_insert_with(|| {
            let strip = Strip::new(canvas, way.dress);
            let around = Still::of(canvas, &strip.around, size);
            Stripped {
                strip,
                since: now,
                around,
            }
        });
        let place = layout::strip(size, self.area, way.is_aside);
        let (seen, up) = layout::arrives(*since, says.life, size, now);
        let area = Rect {
            y: place.y - up,
            ..place
        };
        strip.show(&says, area, seen, now);
        Some(place)
    }

    /// The whole list under it, as much as is out.
    fn list(
        &mut self,
        scene: &Scene,
        strip: Rect,
        on: &CALayer,
        now: Instant,
        is_seen: bool,
        clock: f64,
    ) -> Option<Pane> {
        let share = scene.unfolded(now);
        let list = scene.list(now).filter(|_| share > 0.0);
        let Some(list) = list else {
            self.list = None;
            return None;
        };
        let high = layout::below(strip, self.area);
        let list = Checklist::fitting(list, self.canvas, high);
        let says = |list: &List| -> Vec<(String, String)> {
            list.steps
                .iter()
                .map(|step| (step.says.to_owned(), step.why.to_owned()))
                .collect()
        };
        if self.list.as_ref().is_none_or(|there| there.says != says(&list)) {
            let words = &texts(scene.choices.shown_in).list;
            let card = Checklist::new(self.main, self.canvas, &list, words, high, Rc::new(|_| {}));
            self.list = Some(Listed {
                around: card.plate.around(self.canvas),
                still: None,
                _window: card.in_window(self.main),
                says: says(&list),
                card,
            });
        }
        let there = self.list.as_mut().expect("it was put there");
        there.card.show(&list, now);
        let whole = there.card.plate.size;
        let round = there.card.plate.round();
        let size = Size::new(whole.w, (2.0 * round + (whole.h - 2.0 * round) * share).round());
        there.card.plate.fit(size, &there.around);
        let area = layout::under(size, strip);
        let opacity = (2.0 * share).min(1.0);
        if let Some(layer) = there.card.plate.view.layer() {
            self.played.show(&layer, clock, now);
        }
        if is_seen {
            if there.still.as_ref().is_none_or(|still| still.size != size) {
                there.still = Some(Still::of(self.canvas, &there.around.layer, size));
            }
            let there = self.list.as_ref().expect("it was put there");
            let around = &there.still.as_ref().expect("it was put there").layer;
            around.setFrame(self.on_sheet(area.grown(FAR)));
            let card = there.card.as_layer(self.canvas);
            card.setFrame(self.on_sheet(area));
            for layer in [around, &card] {
                layer.setOpacity(opacity as f32);
                on.addSublayer(layer);
            }
        }
        Some(Pane { area, round, opacity })
    }

    fn answer(&mut self, scene: &Scene, list: Option<Rect>, on: &CALayer, now: Instant) -> Option<Pane> {
        let Some(mark) = scene.card(now) else {
            self.answer = None;
            return None;
        };
        if self.answer.as_ref().is_none_or(|there| there.number != mark.number) {
            let words = texts(scene.choices.shown_in);
            let (main, canvas) = (self.main, self.canvas);
            let card = Card::new(
                main,
                canvas,
                words,
                mark.number,
                &mark.drawing,
                self.area,
                Rc::new(|_| {}),
            );
            let taken = Taken {
                list,
                ..Taken::default()
            };
            let area = card.place(mark.drawing.shape.bounds(), self.area, &taken);
            let around = card.plate.around(canvas).layer;
            self.answer = Some(Answered {
                around: Still::of(canvas, &around, Size::new(area.w, area.h)),
                number: mark.number,
                card,
                area,
                picture: None,
            });
        }
        let there = self.answer.as_mut().expect("it was put there");
        let share = grown(mark.life.seen_with(self.canvas.look).arrived(), now);
        if there.picture.as_ref().is_none_or(|(then, _)| *then != share) {
            there.card.underline(share);
            there.picture = Some((share, there.card.picture(self.main, self.canvas, 0.0)));
        }
        let there = self.answer.as_ref().expect("it was put there");
        let (_, card) = there.picture.as_ref().expect("it was put there");
        let opacity = mark.life.opacity(now);
        card.setFrame(self.on_sheet(there.area));
        there.around.layer.setFrame(self.on_sheet(there.area.grown(FAR)));
        for layer in [&there.around.layer, card] {
            layer.setOpacity(opacity as f32);
            on.addSublayer(layer);
        }
        Some(Pane {
            area: there.area,
            round: layout::CARD * self.canvas.zoom(),
            opacity,
        })
    }

    fn paint(&self, all: &CALayer, near: Rect, panes: &[Pane], pointer: Point) {
        let sheet = Some(&*self.sheet);
        let whole = rect(Rect::new(0.0, 0.0, self.area.w, self.area.h));
        CGContext::save_g_state(sheet);
        CGContext::set_blend_mode(sheet, CGBlendMode::Copy);
        match &self.desk {
            Some(desk) => CGContext::draw_image(sheet, whole, Some(desk)),
            None => CGContext::clear_rect(sheet, whole),
        }
        CGContext::restore_g_state(sheet);
        for pane in panes.iter().filter(|pane| pane.opacity > 0.0) {
            let Some(blurred) = &self.blurred else { break };
            CGContext::save_g_state(sheet);
            let area = self.on_sheet(pane.area);
            let area = Rect::new(area.origin.x, area.origin.y, area.size.width, area.size.height);
            CGContext::add_path(sheet, Some(Outline::new().rounded(area, pane.round).path()));
            CGContext::clip(sheet);
            CGContext::set_alpha(sheet, pane.opacity);
            CGContext::draw_image(sheet, whole, Some(blurred));
            CGContext::restore_g_state(sheet);
        }
        self.render(all);
        // Soft shadows take as long as what they could fall on is large.
        CGContext::save_g_state(sheet);
        CGContext::clip_to_rect(sheet, self.on_sheet(near));
        let companion = self.canvas.group();
        companion.setFrame(whole);
        companion.addSublayer(&self.companion.layer);
        self.render(&companion);
        CGContext::restore_g_state(sheet);
        if let Some((picture, size)) = &self.pointer {
            let area = self.on_sheet(size.at(pointer.x, pointer.y));
            CGContext::draw_image(sheet, area, Some(picture));
        }
    }

    fn render(&self, layer: &CALayer) {
        let scale = self.canvas.scale;
        scale_shadows(layer, scale);
        layer.renderInContext(&self.sheet);
        scale_shadows(layer, 1.0 / scale);
    }

    /// It counts from its bottom.
    fn on_sheet(&self, area: Rect) -> objc2_core_foundation::CGRect {
        rect(Rect {
            x: area.x - self.area.x,
            y: self.area.bottom() - area.bottom(),
            ..area
        })
    }

    /// How many pixels it has.
    pub fn size(&self) -> (usize, usize) {
        let sheet = Some(&*self.sheet);
        (CGBitmapContextGetWidth(sheet), CGBitmapContextGetHeight(sheet))
    }

    /// What was painted last: row by row, and of each pixel its blue, green, red, and 255.
    pub fn write(&self, to: &mut dyn Write) -> io::Result<()> {
        let sheet = Some(&*self.sheet);
        let ((wide, high), row) = (self.size(), CGBitmapContextGetBytesPerRow(sheet));
        // SAFETY: the memory is that of the sheet, which lives as long as this.
        let bytes = unsafe { std::slice::from_raw_parts(CGBitmapContextGetData(sheet).cast::<u8>(), row * high) };
        if row == 4 * wide {
            return to.write_all(bytes);
        }
        bytes.chunks(row).try_for_each(|row| to.write_all(&row[..4 * wide]))
    }

    /// The same as the bytes of a PNG.
    pub fn png(&self) -> Vec<u8> {
        png(&CGBitmapContextCreateImage(Some(&self.sheet)).expect("no memory for a picture"))
    }
}

/// Both, and what is between them.
fn union(one: Rect, other: Rect) -> Rect {
    let (x, y) = (one.x.min(other.x), one.y.min(other.y));
    let (right, bottom) = (one.right().max(other.right()), one.bottom().max(other.bottom()));
    Rect::new(x, y, right - x, bottom - y)
}

/// Ready to be painted often.
fn opened(picture: &[u8]) -> CFRetained<CGImage> {
    let picture = NSBitmapImageRep::initWithData(NSBitmapImageRep::alloc(), &NSData::with_bytes(picture));
    let picture = picture.expect("a picture that is no picture");
    let image = picture.CGImage().expect("a picture that is no picture");
    let size = Size::new(picture.pixelsWide() as f64, picture.pixelsHigh() as f64);
    let sheet = bitmap(size, 1.0);
    CGContext::draw_image(Some(&sheet), rect(size.at(0.0, 0.0)), Some(&image));
    CGBitmapContextCreateImage(Some(&sheet)).expect("no memory for a picture")
}
