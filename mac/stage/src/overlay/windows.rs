//! All that is over the screen now, window by window.

use std::iter::once;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Instant;

use dardo_language::texts;
use dardo_system::{Display, OwnWindows, Point, Rect};
use objc2::MainThreadMarker;

use super::again::OnAgain;
use super::answer::{OnAnswer, home};
use super::card::Card;
use super::catcher::{Catcher, Clicked};
use super::companion::OnCompanion;
use super::consent::OnConsent;
use super::copied::OnCopied;
use super::cover::Cover;
use super::list::{ACTS, OnList, Site};
use super::panel::{Level, Setting, Window};
use super::small::{Around, OnSmall, Place};
use super::strip::OnStrip;
use super::voice_over::{self, announce};
use crate::announcer::Announcer;
use crate::board::Mark;
use crate::choices::Choices;
use crate::geometry::display_of;
use crate::layout::WIDE;
use crate::life::earliest;
use crate::motion::{Body, Motion};
use crate::offer::Offer;
use crate::paint::{Drawings, Rings};
use crate::press::Target;
use crate::scene::{Says, Scene};
use crate::taken::Taken;
use crate::theme::Look;
use crate::touch::{Touch, Waits};
use crate::unfolding::seen_with;

pub(super) struct Windows {
    setting: Setting,
    motion: Motion,
    companion: Option<OnCompanion>,
    rings: Vec<Sheet<Rings>>,
    drawings: Vec<Sheet<Drawings>>,
    /// What the agent is at in a long request, and all the steps of that under it.
    strip: OnStrip,
    steps: OnList,
    /// What the agent goes through when that is short, or what somebody does first: in
    /// the same corner.
    list: OnList,
    /// What the user has to do, below that.
    to_do: OnList,
    /// What goes on by itself, as it begins or has found something, below all of these.
    again: OnAgain,
    /// In the middle.
    news: OnList,
    answer: OnAnswer,
    /// What did not work, one below the other and below that.
    failures: Vec<OnAnswer>,
    copied: Option<OnCopied>,
    /// Whether their data may go to who makes the app. It is there when nothing else is.
    consent: OnConsent,
    /// What is small in the corner while its card is not there.
    small: OnSmall,
    /// Each display, as the Mac has it now.
    around: Vec<Around>,
    catcher: Catcher,
    announcer: Announcer,
    /// What the pointer is on.
    over: Option<Waits>,
    hears: Hears,
    /// Those with drawings that the pictures for the model show.
    seen: Vec<u32>,
}

/// Who hears what the user does.
#[derive(Clone)]
pub(super) struct Hears {
    pub touch: Rc<dyn Fn(Touch)>,
    /// With VoiceOver.
    pub press: voice_over::Press,
    pub click: Clicked,
}

struct Sheet<Painter> {
    cover: Cover,
    painter: Painter,
}

impl Windows {
    /// None is there before the first [`renew`](Windows::renew).
    pub fn new(marker: MainThreadMarker, own: OwnWindows, is_unseen: bool, hears: Hears) -> Windows {
        Windows {
            setting: Setting {
                marker,
                own,
                look: Look::default(),
                shown_in: Choices::default().shown_in,
                displays: Rc::default(),
                is_unseen,
            },
            motion: Motion::default(),
            companion: None,
            rings: Vec::new(),
            drawings: Vec::new(),
            strip: OnStrip::default(),
            steps: OnList::default(),
            list: OnList::default(),
            to_do: OnList::default(),
            again: OnAgain::default(),
            news: OnList::default(),
            answer: OnAnswer::default(),
            failures: Vec::new(),
            copied: None,
            consent: OnConsent::default(),
            small: OnSmall::default(),
            around: Vec::new(),
            catcher: Catcher::new(hears.click.clone()),
            announcer: Announcer::default(),
            over: None,
            hears,
            seen: Vec::new(),
        }
    }

    /// The Mac may look different now. `around`: the main display first.
    pub fn renew(&mut self, look: Look, around: Vec<Around>) {
        let look = Look {
            text_size: self.setting.look.text_size,
            ..look
        };
        let displays: Rc<[Display]> = around.iter().map(|around| around.display).collect();
        self.around = around;
        if self.setting.look != look || self.setting.displays != displays {
            self.setting.displays = displays;
            self.wear(look);
        }
    }

    /// All of them are made again, to look like that.
    fn wear(&mut self, look: Look) {
        self.setting.look = look;
        self.companion = None;
        self.rings.clear();
        self.drawings.clear();
        self.strip.renew();
        self.steps.clear();
        self.list.clear();
        self.to_do.clear();
        self.again.renew();
        self.news.clear();
        self.answer.clear();
        self.failures.clear();
        self.copied = None;
        self.consent.clear();
        self.small.clear();
        self.catcher.lie(&self.setting, None);
    }

    /// Returns when it looks different the next time by itself.
    pub fn show(&mut self, scene: &Scene, pointer: Point, now: Instant) -> Option<Instant> {
        let Choices {
            text_size,
            in_screenshots,
            shown_in,
            ..
        } = scene.choices;
        let look = Look {
            text_size,
            ..self.setting.look
        };
        let there = &mut self.setting;
        let is_for_others = there.own.are_for_others();
        if (there.look, is_for_others, there.shown_in) != (look, in_screenshots, shown_in) {
            there.own.show_to_others(in_screenshots);
            there.shown_in = shown_in;
            self.wear(look);
        }
        let body = self.motion.step(scene, pointer, self.setting.look.is_still, now);
        let companion = self.show_companion(scene, &body, now);
        let rings = self.show_rings(scene, now);
        // Words make room for the answer that is there, and a new answer for
        // the words. Then those know what is around it.
        self.arrange_drawings(scene, now);
        let taken = |display| taken(&self.drawings, display);
        let (setting, touch) = (&self.setting, &self.hears.touch);
        let site = Site {
            setting,
            scene,
            touch,
            near: body.pose.tip,
            pointer,
            taken: &taken,
            hangs: None,
        };
        let news = self.news.show(scene.news(now), &site, now);
        let large = scene.large(now);
        let strip = self.strip.show(large.as_ref(), &site, now);
        // As much of all its steps as is out.
        let out = large.as_ref().map(|large| seen_with(setting.look, large.unfolded));
        let hangs = out.and_then(|share| self.strip.holds(share));
        let steps = large.filter(|_| hangs.is_some()).map(|large| large.list);
        let before = self.steps.number();
        let steps = self.steps.show(steps, &Site { hangs, ..site }, now);
        if self.steps.number() != before {
            self.strip.raise();
        }
        let list = self.list.show(scene.list(now), &site, now);
        // One goes below the other: what the user has to do, what goes on by itself, and then
        // the answer.
        let mut above = vec![self.strip.area(), self.steps.area(), self.list.area()];
        let below = |display| under(&above, taken(display), display);
        let to_do = self.to_do.show(scene.to_do(now), &Site { taken: &below, ..site }, now);
        above.push(self.to_do.area());
        let below = |display| under(&above, Taken::default(), display);
        let again = self.again.show(scene.again(now).as_ref(), &site, below, now);
        above.push(self.again.area());
        let below = |display| under(&above, taken(display), display);
        let wide = |mark: &Arc<Mark>| self.wide(mark, scene, now);
        let card = scene.card(now).map(|mark| (mark, wide(mark)));
        let failures: Vec<_> = scene.failures(now).map(|mark| (mark, wide(mark))).collect();
        let answer = self.answer.show(card, scene, setting, touch, below, now);
        above.push(self.answer.area().map(|(_, area)| area));
        let mut failed = None;
        let mut before = std::mem::take(&mut self.failures);
        for (mark, wide) in failures {
            let same = |card: &OnAnswer| card.wide(mark.number).is_some();
            let there = before.iter().position(same).map(|place| before.swap_remove(place));
            let mut card = there.unwrap_or_default();
            let below = |display| under(&above, taken(display), display);
            failed = earliest([failed, card.show(Some((mark, wide)), scene, setting, touch, below, now)]);
            above.push(card.area().map(|(_, area)| area));
            self.failures.push(card);
        }
        let lists = earliest([news, strip, steps, list, to_do, again]);
        let copied = self.show_copied(scene, body.pose.tip, now);
        let near = (body.pose.tip, &*self.around);
        let consent = self
            .consent
            .show(scene.consent(now), &self.setting, near, &self.hears.press, now);
        let drawings = self.show_drawings(scene, now);
        if let Some(new) = self.announcer.read(scene, now) {
            announce(self.setting.marker, &new);
        }
        let says = self.announcer.changes(scene, now);
        let changes = [
            body.changes,
            companion,
            lists,
            answer,
            failed,
            copied,
            consent,
            rings,
            drawings,
            says,
        ];
        earliest(changes)
    }

    /// What is small in the corner, on the display where the user is. `pointer`: where
    /// they have it. `None`: Dardo took it there. Returns when it looks different the
    /// next time by itself.
    pub fn show_small(&mut self, scene: &Scene, pointer: Option<Point>, now: Instant) -> Option<Instant> {
        let displays = &self.setting.displays;
        let home = pointer.and_then(|place| display_of(place, displays));
        let home = home.or_else(|| self.small.home());
        let mut around = self.around.iter();
        let around = around.find(|around| home.is_none_or(|home| home == around.display));
        let around = *around?;
        let small = scene.small(around.sight, now);
        if small.is_none() && self.small.home().is_none() {
            return None;
        }
        let words = self.companion.iter().flat_map(OnCompanion::areas);
        // That lies in the same corner for a moment, unless a card is there.
        let copied = self.copied.as_ref().map(|_| around.display.area);
        let drawn = taken(&self.drawings, around.display);
        let acts = scene.trip.as_ref().and_then(|trip| trip.to);
        let acts = acts.map(|at| Rect::at(at).grown(ACTS));
        let there = self.cards().chain(words).chain(copied).chain(acts);
        let taken: Vec<Rect> = there.chain(drawn.words).chain(drawn.shapes).collect();
        let place = Place {
            setting: &self.setting,
            touch: &self.hears.touch,
            around,
            pointer,
            taken: &taken,
        };
        self.small.show(small.as_ref(), &place, now)
    }

    /// `near`: where the companion is. It comes up on that display.
    fn show_copied(&mut self, scene: &Scene, near: Point, now: Instant) -> Option<Instant> {
        let Some(new) = scene.copied.as_ref().filter(|copied| !copied.life.is_gone(now)) else {
            self.copied = None;
            return None;
        };
        if !self.copied.as_ref().is_some_and(|shown| shown.is_of(new)) {
            let home = display_of(near, &self.setting.displays)?;
            let cards: Vec<Rect> = self.cards().collect();
            self.copied = OnCopied::new(&self.setting, new, home, &cards);
        }
        self.copied.as_mut()?.show(new.life, self.setting.look, now)
    }

    /// How wide the card of this one is, with letters of the usual size.
    fn wide(&self, mark: &Mark, scene: &Scene, now: Instant) -> f64 {
        let at = |mark: &Mark| home(mark, &self.setting.displays);
        let Some(display) = at(mark) else { return WIDE };
        let is_there = |other: &&Arc<Mark>| at(other).is_some_and(|other| other.id == display.id);
        let all = scene.read_on_cards(now).filter(is_there);
        let there = |number: u64| {
            once(&self.answer)
                .chain(&self.failures)
                .find_map(|card| card.wide(number))
        };
        let words = texts(self.setting.shown_in);
        Card::wide(self.setting.canvas(display), words, all, there, display.area)
    }

    /// Where each of them is, and the bar.
    fn cards(&self) -> impl Iterator<Item = Rect> {
        let lines = [self.strip.area(), self.again.area()];
        lines.into_iter().flatten().chain(self.under_the_pointer())
    }

    /// Those that look different with each step of the pointer: the bar only has to know
    /// when that comes to it, or leaves it, and so has what goes on by itself.
    fn under_the_pointer(&self) -> impl Iterator<Item = Rect> {
        let lists = [&self.steps, &self.list, &self.to_do, &self.news].map(OnList::area);
        lists.into_iter().flatten().chain(self.read().map(|(_, area)| area))
    }

    /// The answer and what did not work: the number of each, and where its card is.
    fn read(&self) -> impl Iterator<Item = (u64, Rect)> {
        once(&self.answer).chain(&self.failures).filter_map(OnAnswer::area)
    }

    /// Whether one of them is there, and takes the clicks.
    fn is_on_card(&self, place: Point) -> bool {
        let lists = [&self.steps, &self.list, &self.to_do, &self.news];
        self.strip.is_at(place)
            || self.again.is_at(place)
            || self.consent.is_at(place)
            || lists.iter().any(|list| list.is_at(place))
            || self.read().any(|(_, area)| area.contains(place))
    }

    fn show_companion(&mut self, scene: &Scene, body: &Body, now: Instant) -> Option<Instant> {
        let display = display_of(body.pose.tip, &self.setting.displays);
        if body.is_shown && self.companion.as_ref().map(|shown| shown.cover.display) != display {
            self.companion = display.map(|display| OnCompanion::new(&self.setting, display));
        }
        let shown = self.companion.as_mut()?;
        let next = shown.show(scene, body, &self.setting, &self.hears.press, now);
        if !body.is_shown && next.is_none() {
            // By now it has faded.
            self.companion = None;
        }
        next
    }

    fn show_rings(&mut self, scene: &Scene, now: Instant) -> Option<Instant> {
        let make = |display| {
            let painter = Rings::new(self.setting.canvas(display), display);
            let cover = Cover::new(&self.setting, Level::Drawings, display, &painter.layer);
            Sheet { cover, painter }
        };
        let is_on = |display| Rings::are_on(scene, display, now);
        keep(&mut self.rings, &self.setting.displays, is_on, make);
        let mut next = None;
        for Sheet { cover, painter } in &mut self.rings {
            next = earliest([next, painter.show(scene, now)]);
            cover.window.show();
        }
        next
    }

    fn arrange_drawings(&mut self, scene: &Scene, now: Instant) {
        let make = |display| {
            let painter = Drawings::new(self.setting.canvas(display), display);
            let cover = Cover::new(&self.setting, Level::Drawings, display, &painter.layer);
            Sheet { cover, painter }
        };
        let is_on = |display| Drawings::are_on(scene, display, now);
        keep(&mut self.drawings, &self.setting.displays, is_on, make);
        let cards: Vec<_> = self.read().collect();
        for Sheet { painter, .. } in &mut self.drawings {
            painter.arrange(scene, &cards, now);
        }
    }

    fn show_drawings(&mut self, scene: &Scene, now: Instant) -> Option<Instant> {
        let mut next = None;
        let cards: Vec<_> = self.read().collect();
        for Sheet { cover, painter } in &mut self.drawings {
            next = earliest([next, painter.show(scene, &cards, now)]);
            cover.tell_notes(painter.notes(), &self.setting);
            cover.window.show();
        }
        next
    }

    /// `pointer`: where the user has it. `None`: Dardo took it there, and
    /// its clicks are for the apps. Returns when it looks different the next
    /// time by itself.
    pub fn hover(&mut self, scene: &Scene, pointer: Option<Point>, now: Instant) -> Option<Instant> {
        let on = pointer.and_then(|place| self.at(place, now));
        let drawing = match on {
            Some((Target::Drawing(number), _)) => Some(number),
            _ => None,
        };
        for sheet in &mut self.drawings {
            sheet.painter.hover(drawing);
        }
        let button = match on {
            Some((Target::Pill(button), _)) => button,
            _ => None,
        };
        if let Some(companion) = &self.companion {
            companion.hover(button);
        }
        self.catcher.lie(&self.setting, on.map(|(_, area)| area));
        self.strip.catch(pointer);
        self.steps.catch(pointer);
        self.list.catch(pointer);
        self.to_do.catch(pointer);
        self.again.catch(pointer);
        self.news.catch(pointer);
        self.consent.catch(pointer);
        let is_on_pill = matches!(on, Some((Target::Pill(_), _)));
        let over = pointer.and_then(|place| self.waits(scene, place, is_on_pill, now));
        if self.over != over {
            self.over = over;
            (self.hears.touch)(Touch::Over(over));
        }
        self.tell_seen(scene);
        let look = self.setting.look;
        let is_on_answer = self
            .answer
            .area()
            .is_some_and(|(number, _)| over == Some(Waits::Answer(number)));
        let answer = self.answer.hover(is_on_answer, look, now);
        let is_on_steps = pointer.is_some_and(|place| self.steps.is_held(place));
        let steps = self.steps.hover(is_on_steps, look, now);
        let list = self.list.hover(over == Some(Waits::List), look, now);
        let to_do = self.to_do.hover(over == Some(Waits::ToDo), look, now);
        let news = self.news.hover(over == Some(Waits::News), look, now);
        let small = self.small.hover(pointer, &self.setting, now);
        earliest([answer, steps, list, to_do, news, small])
    }

    /// What the pointer is on there, and does not go meanwhile.
    fn waits(&self, scene: &Scene, place: Point, is_on_pill: bool, now: Instant) -> Option<Waits> {
        // Of what goes by itself only a payment waits for the pointer.
        let is_asked = scene.question.is_some() || scene.asks_to_pay();
        if let Some(wait) = scene.wait().filter(|_| is_on_pill && is_asked) {
            return Some(Waits::Question(wait.since));
        }
        if let Some(Says::Letter(letter)) = scene.says(now).filter(|_| is_on_pill) {
            return Some(Waits::Question(letter.wait.since));
        }
        let offered = scene.offered(now).filter(|_| is_on_pill);
        if let Some(since) = offered.and_then(Offer::since) {
            return Some(Waits::Offer(since));
        }
        if let Some((number, _)) = self.read().find(|(_, area)| area.contains(place)) {
            return Some(Waits::Answer(number));
        }
        if self.strip.is_held(place) || self.steps.is_held(place) {
            return Some(Waits::Steps);
        }
        if self.list.is_held(place) {
            return Some(Waits::List);
        }
        if self.to_do.is_held(place) {
            return Some(Waits::ToDo);
        }
        if let Some(since) = self.again.held(place) {
            return Some(Waits::Found(since));
        }
        if self.news.is_held(place) {
            return Some(Waits::News);
        }
        if self.consent.is_at(place) {
            return Some(Waits::Consent);
        }
        self.companion.as_ref().filter(|shown| shown.says_at(place))?;
        to_read(scene, now).map(Waits::Words)
    }

    /// What there is to press at a place, and how much around it is on that
    /// too.
    pub fn at(&self, place: Point, now: Instant) -> Option<(Target, Rect)> {
        let pill = self.companion.as_ref().and_then(|shown| shown.at(place));
        // A card lies over the drawings, and takes its clicks itself.
        if pill.is_some() || self.is_on_card(place) || self.small.is_at(place) {
            return pill;
        }
        let drawing = self.drawings.iter().find_map(|sheet| sheet.painter.at(place, now));
        drawing.map(|(number, area)| (Target::Drawing(number), area))
    }

    fn tell_seen(&mut self, scene: &Scene) {
        let covers = self.drawings.iter().map(|sheet| &sheet.cover.window);
        let read = once(&self.answer).chain(&self.failures).filter_map(OnAnswer::window);
        let drawn_on = covers.chain(read).map(Window::number);
        let seen: Vec<_> = drawn_on.filter(|_| scene.choices.drawings_seen).collect();
        if seen != self.seen {
            self.setting.own.draw_on(seen.iter().copied());
            self.seen = seen;
        }
    }

    /// Whether it matters when the pointer comes to a place, or leaves it. That is
    /// all that the bar, what goes on by itself and what is small in the corner have to
    /// know.
    pub fn minds_pointer(&self) -> bool {
        let is_near = self.strip.area().is_some() || self.small.home().is_some();
        is_near || self.again.minds_pointer() || self.consent.minds_pointer()
    }

    /// Whether the pointer has come to one of them now, or left it.
    pub fn feels_pointer(&self, pointer: Point) -> bool {
        let is_felt = self.strip.feels(pointer) || self.again.feels(pointer) || self.consent.feels(pointer);
        is_felt || self.small.feels(pointer, &self.setting.displays)
    }

    /// Whether each step of the pointer matters.
    pub fn follows_pointer(&self, scene: &Scene, now: Instant) -> bool {
        let companion = self.companion.as_ref();
        self.motion.is_shown && scene.follows_pointer(scene.moods.at(now).mood, now)
            || companion.is_some_and(OnCompanion::has_pill)
            || companion.is_some() && to_read(scene, now).is_some()
            || self.under_the_pointer().next().is_some()
            || !self.drawings.is_empty()
    }

    /// Where most of it moves. `None`: there is no display at all.
    pub fn display(&self) -> Option<Display> {
        let companion = self.companion.as_ref().map(|shown| shown.cover.display);
        companion
            .or_else(|| self.drawings.first().map(|sheet| sheet.cover.display))
            .or_else(|| self.setting.displays.first().copied())
    }

    /// The main display.
    pub fn main(&self) -> Rect {
        self.setting.main()
    }
}

/// When the words by the companion came up, if they are there to be read.
fn to_read(scene: &Scene, now: Instant) -> Option<Instant> {
    match scene.says(now)? {
        Says::Bubble(bubble) if bubble.is_to_read() => Some(bubble.up),
        _ => None,
    }
}

/// The same with these lists, of which the last one is the lowest: an answer goes
/// below that, and over none of them.
fn under(lists: &[Option<Rect>], mut taken: Taken, display: Display) -> Taken {
    let there = lists
        .iter()
        .flatten()
        .filter(|list| display.area.contains(list.center()));
    for list in there {
        let above = taken.list.replace(*list);
        taken.words.extend(above);
    }
    taken
}

/// What the agent has drawn on a display.
fn taken(drawings: &[Sheet<Drawings>], display: Display) -> Taken {
    let there = drawings.iter().find(|sheet| sheet.cover.display == display);
    there.map(|sheet| sheet.painter.taken()).unwrap_or_default()
}

/// One for each display where there is something to paint.
fn keep<Painter>(
    sheets: &mut Vec<Sheet<Painter>>,
    displays: &[Display],
    is_on: impl Fn(Display) -> bool,
    make: impl Fn(Display) -> Sheet<Painter>,
) {
    sheets.retain(|sheet| is_on(sheet.cover.display));
    for display in displays {
        if is_on(*display) && !sheets.iter().any(|sheet| sheet.cover.display == *display) {
            sheets.push(make(*display));
        }
    }
}
