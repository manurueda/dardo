//! What is over the screen as a picture, without a window: for tests.

use std::rc::Rc;
use std::time::{Duration, Instant};

use dardo_language::{Texts, texts};
use dardo_system::{Display, Point, Rect};
use objc2::MainThreadMarker;
use objc2::rc::Retained;
use objc2_core_foundation::CGRect;
use objc2_quartz_core::CALayer;

use crate::board::Mark;
use crate::geometry::Size;
use crate::layout::{corner, is_free, middle, places};
use crate::list::List;
use crate::motion::Motion;
use crate::overlay::{Card, Checklist, Single};
use crate::paint::{self, Around, Canvas, Companion, Drawings, Rings, at_once, picture, point, rect};
use crate::scene::Scene;
use crate::small::Sight;
use crate::taken::Taken;
use crate::theme::Look;
use crate::underline::grown;

/// A picture of what is over a wallpaper, made without a window.
#[derive(Debug, Clone, Copy)]
pub struct Shot {
    /// The part of the screens in it, as if that was a display.
    pub area: Rect,
    pub pointer: Point,
    pub is_dark: bool,
    /// Increase Contrast.
    pub is_strong: bool,
    /// Pixels to a point.
    pub scale: f64,
    /// So many points of a long answer are above what shows of it.
    pub scrolled: f64,
    /// What goes on by itself is as it is that long after it began.
    pub goes_on: Duration,
    /// Else it is clear, to lay it on another one.
    pub has_desk: bool,
    /// Without the companion one sees the rest better.
    pub has_companion: bool,
}

impl Shot {
    /// The bytes of a PNG.
    pub fn paint(&self, scene: &Scene, now: Instant) -> Vec<u8> {
        let canvas = Canvas {
            look: Look {
                is_dark: self.is_dark,
                is_strong: self.is_strong,
                text_size: scene.choices.text_size,
                ..Look::default()
            },
            scale: self.scale,
            still_at: Some(self.goes_on),
        };
        at_once(|| {
            let desk = canvas.desk(self.area, self.has_desk);
            let body = Motion::default().step(scene, self.pointer, false, now);
            let display = Display {
                id: 1,
                area: self.area,
                scale: canvas.scale,
            };
            let mut rings = Rings::new(canvas, display);
            rings.show(scene, now);
            desk.addSublayer(&rings.layer);
            let mut drawings = Drawings::new(canvas, display);
            drawings.arrange(scene, None, now);
            let mut taken = drawings.taken();
            let words = texts(scene.choices.shown_in);
            let place = |size: Size| taken.best(places(size, self.area, None));
            let list = self.list(canvas, scene.list(now), words, place, now);
            let news = |size: Size| Some(middle(size, self.area));
            let news = self.list(canvas, scene.news(now), words, news, now);
            taken.list = list.as_ref().map(|(area, _)| *area);
            let place = |size: Size| taken.best(places(size, self.area, taken.list));
            let to_do = self.list(canvas, scene.to_do(now), words, place, now);
            if let Some((area, _)) = &to_do {
                let above = taken.list.replace(*area);
                taken.words.extend(above);
            }
            let card = self.card(canvas, scene, &taken, now);
            drawings.show(scene, card.as_ref().map(|(number, area, _)| (*number, *area)), now);
            let hovered = drawings.at(self.pointer, now);
            drawings.hover(hovered.map(|(number, _)| number));
            desk.addSublayer(&drawings.layer);
            let cards = [&list, &to_do, &news].map(|list| list.as_ref().map(|(area, _)| *area));
            let cards = cards.into_iter().chain([card.as_ref().map(|(_, area, _)| *area)]);
            let cards: Vec<Rect> = cards.flatten().collect();
            let copied = scene.copied.as_ref();
            let copied = copied.and_then(|new| paint::copied(canvas, &new.picture, self.area, &cards));
            let small = self.small(canvas, scene, words, &cards, now);
            let small = small.filter(|_| copied.is_none()).into_iter().flatten();
            let lists = list.into_iter().chain(to_do).chain(news).flat_map(|(_, list)| list);
            let cards = small.chain(lists).chain(card.map(|(_, _, card)| card));
            for card in cards.chain(copied) {
                desk.addSublayer(&card);
            }
            if self.has_companion {
                let mut companion = Companion::new(canvas, self.area);
                companion.show(scene, &body, now);
                desk.addSublayer(&companion.layer);
            }
            picture(&desk, canvas.scale)
        })
    }

    /// The answer, whose window is never shown: its number, and where it is.
    fn card(
        &self,
        canvas: Canvas,
        scene: &Scene,
        taken: &Taken,
        now: Instant,
    ) -> Option<(u64, Rect, Retained<CALayer>)> {
        let mark = scene.card(now)?;
        let Mark { number, drawing, .. } = &**mark;
        let main = MainThreadMarker::new().expect("AppKit makes a card only on the main thread");
        let words = texts(scene.choices.shown_in);
        let card = Card::new(main, canvas, words, *number, drawing, self.area, Rc::new(|_| {}));
        let area = card.place(drawing.shape.bounds(), self.area, taken);
        // One sees the buttons of a card that the pointer is on.
        if area.contains(self.pointer) {
            card.buttons.show(1.0);
        }
        card.underline(grown(mark.life.seen_with(canvas.look).arrived(), now));
        let layer = card.picture(main, canvas, self.scrolled);
        layer.setFrame(self.on_desk(area));
        Some((*number, area, layer))
    }

    /// A list, whose window is never shown: where it is, what is around it, and
    /// itself.
    fn list(
        &self,
        canvas: Canvas,
        list: Option<List>,
        words: &Texts,
        place: impl FnOnce(Size) -> Option<Rect>,
        now: Instant,
    ) -> Option<(Rect, [Retained<CALayer>; 2])> {
        let list = list?;
        let life = list.life;
        let main = MainThreadMarker::new().expect("AppKit makes a card only on the main thread");
        let mut card = Checklist::new(main, canvas, &list, words, self.area, Rc::new(|_| {}));
        card.show(&list, &words.spoken, now);
        let area = place(card.plate.size)?;
        if area.contains(self.pointer) {
            card.point();
        }
        let layers = self.lay(canvas, &card.plate.around(canvas), card.picture(main, canvas), area);
        for layer in &layers {
            layer.setOpacity(life.opacity(now) as f32);
        }
        Some((area, layers))
    }

    /// What is small in the corner. `cards`: it is never under one.
    fn small(
        &self,
        canvas: Canvas,
        scene: &Scene,
        words: &Texts,
        cards: &[Rect],
        now: Instant,
    ) -> Option<[Retained<CALayer>; 2]> {
        let small = scene.small(Sight::default(), now)?;
        let main = MainThreadMarker::new().expect("AppKit makes a card only on the main thread");
        let mut single = Single::new(main, canvas, &small, words, Rc::new(|_| {}));
        single.show(&small, now);
        let area = corner(single.plate.size, self.area);
        if area.contains(self.pointer) {
            single.point();
        }
        let layers = self.lay(canvas, &single.plate.around(canvas), single.picture(main, canvas), area);
        is_free(area, cards).then_some(layers)
    }

    /// A card there, and under it what is around it.
    fn lay(&self, canvas: Canvas, around: &Around, card: Retained<CALayer>, area: Rect) -> [Retained<CALayer>; 2] {
        card.setFrame(self.on_desk(area));
        around.layer.setPosition(point(Point::new(area.x, area.y)));
        let on = canvas.over(self.area);
        on.addSublayer(&around.layer);
        [on, card]
    }

    /// The desk counts from its bottom.
    fn on_desk(&self, area: Rect) -> CGRect {
        let (x, y) = (area.x - self.area.x, self.area.bottom() - area.bottom());
        rect(Rect::new(x, y, area.w, area.h))
    }
}
