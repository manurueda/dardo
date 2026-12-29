//! How Dardo is used, for those who make it: once they have said yes to that, and never before.
//! They are asked once, on a card at its arrow in the menu bar, after something went well. It is
//! in the way of nothing: it waits for a pause, and goes while there is anything else.

use std::time::{Duration, SystemTime};

use dardo_kernel::egress::is_off;
use dardo_protocol::brain::Order;
use dardo_providers::{find, split_spec};
use dardo_stage::Asked;
use dardo_system::{Desk, Point, Window};
use dardo_usage::lists::{Ended, Model};
use dardo_usage::{EVERY, Event, Request};
use tokio::time::Instant;

use super::pause::Pause;
use super::{App, Errand};
use crate::show::now;

const LOOKS: Duration = Duration::from_secs(1);
/// First they look at what went well.
const AFTER: Duration = Duration::from_secs(5);
/// With the pointer so near to where it comes up they are at something there.
const NEAR: f64 = 240.0;

/// Until they have answered.
#[derive(Default)]
pub(super) struct Asking {
    /// When something that they asked for went well, since this start. Before that they do not
    /// know what they would say yes to.
    went_well: Option<Instant>,
    pause: Pause,
    /// There is room for it, so the windows look where the arrow is.
    seeks: bool,
    /// What they said. The inner one is `None` where nobody sees the arrow.
    arrow: Option<Option<Point>>,
}

impl App {
    pub(super) fn follow_usage(&mut self) {
        let consent = self.view.settings.usage;
        self.usage.runs(consent, SystemTime::now());
        let is_on = self.usage.is_on(consent);
        self.view.usage = self.usage.is_allowed().then_some(is_on);
        self.look_while(is_on, Errand::Usage, EVERY, App::send_usage);
        let is_due = self.usage.may_ask(consent) && self.asking.went_well.is_some();
        self.look_while(is_due, Errand::AsksUsage, LOOKS, App::look_at_asking);
        self.view.seeks_icon |= is_due && self.asking.seeks;
        if self.sees_consent() {
            // The arrow may have moved, and they may read another language now.
            self.asks_usage();
        }
    }

    /// Something that they asked for is over.
    pub(super) fn tells_order(&mut self, order: &Order) {
        let [thinks, live] = self.models();
        let model = live.filter(|live| !is_off(live)).or(thinks);
        let provider = model.and_then(|model| find(&split_spec(model).0));
        let Some(request) = Request::of(order, self.tongue, Model::of(provider)) else {
            return;
        };
        if request.ended == Ended::Done {
            self.asking.went_well = Some(Instant::now());
        }
        self.usage.tell(self.view.settings.usage, Event::Request(request));
    }

    /// All that waits, in one go. What does not arrive is gone.
    fn send_usage(&mut self) {
        // One after another: an errand takes the place of the one before it.
        if self.errands.is_under_way(&Errand::Letter) {
            return;
        }
        let mut consent = self.view.settings.usage;
        let batch = self.usage.batch(&mut consent, SystemTime::now());
        // In another month it has another number.
        self.change(|settings| settings.usage = consent);
        if let Some(batch) = batch {
            self.post(Errand::Letter, batch, |_, _| {});
        }
    }

    pub(super) fn sees_consent(&self) -> bool {
        self.show.stage.asks_consent(now()) == Asked::Seen
    }

    fn look_at_asking(&mut self) {
        if self.show.stage.asks_consent(now()) == Asked::Over {
            // Who did nothing with it has said no.
            return self.answers_usage(false, None);
        }
        let desk = self.ports.mac.desk();
        let is_pause = self.asking.pause.look(&*desk);
        let has_room = self.has_room_to_ask(&*desk);
        if self.sees_consent() && has_room {
            return;
        }
        // Not now. It comes back as they left it, at the next pause.
        self.show.stage.rest_consent();
        let has_ended = self.asking.went_well.is_some_and(|at| at.elapsed() >= AFTER);
        self.asking.seeks = has_room && is_pause && has_ended;
        if !self.asking.seeks {
            self.asking.arrow = None;
        }
        if self.asking.arrow.is_some_and(|arrow| is_away(&*desk, arrow)) {
            self.asks_usage();
        }
    }

    fn asks_usage(&mut self) {
        let (texts, arrow) = (&self.shown().usage, self.asking.arrow.flatten());
        self.show.stage.ask_consent(texts.asks, texts.done, arrow, now());
    }

    /// Nothing of Dardo is there, goes on or is still to come, and nobody watches a film.
    fn has_room_to_ask(&self, desk: &dyn Desk) -> bool {
        let knows_it = self.welcome.is_none() && self.news.is_none();
        knows_it
            && self.has_room(desk)
            && self.show.stage.is_free(now())
            && !desk.windows().iter().any(Window::is_our_box)
    }

    /// See [`Wish::Icon`](crate::Wish::Icon).
    pub(super) fn found_arrow(&mut self, arrow: Option<Point>) {
        if self.asking.seeks {
            self.asking.arrow = Some(arrow);
        }
    }

    /// What they said, there or in the settings. It holds at once. `thanks`: for a yes there.
    pub(super) fn answers_usage(&mut self, yes: bool, thanks: Option<&'static str>) {
        // A second number would make two computers of this one.
        if yes && self.usage.is_on(self.view.settings.usage) {
            return;
        }
        // Without random numbers it stays as it is.
        let Ok(consent) = self.usage.answer(yes, SystemTime::now()) else {
            return;
        };
        self.asking = Asking::default();
        self.show.stage.end_consent(thanks, now());
        self.ports.diary.write(match yes {
            true => "How it is used may be told",
            false => "How it is used may not be told",
        });
        self.change(|settings| settings.usage = consent);
    }
}

/// The pointer is not at the place where it comes up. `arrow`: `None` is in the middle, under the
/// menu bar of the display where they are.
fn is_away(desk: &dyn Desk, arrow: Option<Point>) -> bool {
    let pointer = desk.pointer();
    let middle = || {
        let area = desk.display_at(pointer)?.area;
        Some(Point::new(area.center().x, area.y))
    };
    let place = arrow.or_else(middle);
    place.is_some_and(|place| place.distance(pointer) >= NEAR)
}
