//! What cannot be taken back goes to no other row than the one that the model
//! saw. A list goes on by itself while it answers, and the same button stands
//! in each of its rows.

#[cfg(test)]
mod tests;

use std::cell::RefCell;
use std::convert::Infallible;
use std::future::pending;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use dardo_kernel::job::{off_thread, unless};
use dardo_kernel::{Frame, FrameRing};
use dardo_lines::{Command, Effect, Point, Verb};
use dardo_picture::{Gray, is_another_row};
use tokio::time::sleep;

/// For the model, when nothing was done because of that.
pub(crate) const ANOTHER_ROW: &str = "what stands beside that place is another by now, as when a list goes on, so \
                                      nothing was done. Look first, and take the place from the new picture";
/// So near, in pixels, it is the same place.
const NEAR: i64 = 8;
/// A model that tries it once more does so within this, in seconds.
const TRIES_AGAIN: f64 = 60.0;
/// By then the screen shows all that the line before did.
const SETTLES: Duration = Duration::from_secs(1);
/// A picture that comes sooner after a line can have been on its way before it did
/// anything, in seconds.
const ON_ITS_WAY: f64 = 0.25;

/// The pictures behind the lines of a reply, also where each line has a run of
/// its own.
#[derive(Default)]
pub struct Rows {
    reply: RefCell<Reply>,
    /// The last line that did not go out because of it.
    tried: RefCell<Option<Tried>>,
}

/// What the model saw, and what was there when its line went out.
type Look = (Rc<Frame>, Rc<Frame>);

struct Tried {
    /// Where another row was.
    place: Point,
    looks: Vec<Look>,
}

#[derive(Default)]
struct Reply {
    /// What the model saw. `None`: nobody looked at a picture for these lines.
    seen: Option<Rc<Frame>>,
    /// The last picture before one of them acted: what is another in a later one
    /// may be their own work.
    before: Option<Rc<Frame>>,
    /// With all of that on it, while the user thinks about the next one.
    settled: Option<Rc<Frame>>,
    /// Where they acted.
    places: Vec<Point>,
}

impl Rows {
    /// A model is asked for its next lines, and sees this.
    pub fn begin(&self, seen: Option<&Rc<Frame>>) {
        let seen = seen.filter(|frame| !frame.is_unseen()).cloned();
        self.reply.replace(Reply {
            seen,
            ..Reply::default()
        });
    }

    /// The gate has the next line since `now`, and may ask the user about it.
    pub(crate) async fn while_asked<T>(&self, ring: &FrameRing, now: f64, turn: impl Future<Output = T>) -> T {
        let settles = async {
            sleep(SETTLES).await;
            // None comes while a terminal asks and lies over the screen: the last one
            // can be from before what the line before did.
            let is_of_the_wait = || ring.newest().is_some_and(|frame| frame.t > now + ON_ITS_WAY);
            ring.until(is_of_the_wait, Duration::MAX).await;
            self.reply.borrow_mut().settled = ring.newest();
            pending::<Infallible>().await
        };
        match unless(settles, turn).await {
            Ok(done) => done,
            Err(never) => match never {},
        }
    }

    /// The line goes out now. `for_good`: nobody can take it back.
    pub(crate) fn acts(&self, cmd: &Command, newest: Option<Rc<Frame>>, for_good: bool) {
        if !matches!(cmd.effect(), Effect::Acts | Effect::Prepares) {
            return;
        }
        let mut reply = self.reply.borrow_mut();
        reply.settled = None;
        if for_good {
            // A list closes the gap: the next one is compared with what is there then.
            (reply.before, reply.places) = (None, vec![]);
            self.tried.replace(None);
            return;
        }
        reply.before = reply.before.take().or(newest);
        if !matches!(cmd.verb, Verb::Scroll { .. }) {
            reply.places.extend(places(cmd));
        }
    }

    /// Whether the place of the line, or of one before it in the reply, belongs
    /// to another row by now. A film beside it says so once.
    pub(crate) async fn went_on(&self, cmd: &Command, newest: Option<Rc<Frame>>) -> bool {
        let (looks, places) = {
            let reply = self.reply.borrow();
            let (Some(seen), Some(newest)) = (reply.seen.clone(), newest) else {
                return false;
            };
            let mut looks = vec![(seen, reply.before.clone().unwrap_or(newest.clone()))];
            if reply.before.is_some() {
                looks.extend(reply.settled.clone().map(|settled| (settled, newest)));
            }
            looks.retain(|(then, now)| then.jpeg != now.jpeg);
            let mut all = reply.places.clone();
            all.extend(places(cmd).filter(|place| !reply.places.contains(place)));
            (looks, all)
        };
        if looks.is_empty() || places.is_empty() {
            return false;
        }
        let is_lately = |tried: &Tried| tried.looks[0].0.t > looks[0].0.t - TRIES_AGAIN;
        let compared = Compared {
            looks: jpegs(&looks),
            places,
            tried: self
                .tried
                .take()
                .filter(is_lately)
                .map(|tried| (tried.place, jpegs(&tried.looks))),
        };
        let another = off_thread(move || compared.another()).await;
        self.tried.replace(another.map(|place| Tried { place, looks }));
        another.is_some()
    }
}

/// Those of a [`Look`], for another thread.
type Jpegs = [Arc<[u8]>; 2];

fn jpegs(looks: &[Look]) -> Vec<Jpegs> {
    looks
        .iter()
        .map(|(then, now)| [then.jpeg.clone(), now.jpeg.clone()])
        .collect()
}

/// What another thread needs for it.
struct Compared {
    looks: Vec<Jpegs>,
    places: Vec<Point>,
    tried: Option<(Point, Vec<Jpegs>)>,
}

impl Compared {
    /// The first place that belongs to another row.
    fn another(&self) -> Option<Point> {
        let gray = |jpeg: &Arc<[u8]>| Gray::from_jpeg(jpeg).ok();
        // The same place once more: what was another in those pictures moves by itself.
        let tried = self
            .tried
            .as_ref()
            .filter(|(place, _)| self.places.iter().any(|at| is_near(*at, *place)));
        let tried = tried.map(|(place, looks)| (*place, looks.iter().flatten().filter_map(gray).collect::<Vec<_>>()));
        self.looks.iter().find_map(|[then, now]| {
            let (then, now) = gray(then).zip(gray(now))?;
            let is_another = |at: &Point| {
                let others = tried.as_ref().filter(|(place, _)| is_near(*at, *place));
                is_another_row(&then, &now, *at, others.map_or(&[], |(_, others)| others))
            };
            self.places.iter().copied().find(is_another)
        })
    }
}

/// Where a line acts, in pixels of the picture.
fn places(cmd: &Command) -> impl Iterator<Item = Point> {
    let named = cmd.element().map(|element| element.area.center());
    let start = cmd.point().or(named);
    let end = cmd.end_point().filter(|end| start != Some(*end));
    [start, end].into_iter().flatten()
}

fn is_near((x, y): Point, (u, v): Point) -> bool {
    (x - u).abs().max((y - v).abs()) <= NEAR
}
