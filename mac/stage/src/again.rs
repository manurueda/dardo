//! What goes on by itself, at the two moments when there is something to see of it: it begins, and it has found what it
//! looked for. Each is a capsule, where the bar of a long request stands. What Dardo keeps for the user is said there too.

use std::time::{Duration, Instant};

use dardo_system::{Point, Rect};

use crate::geometry::{Size, between, moved};
use crate::layout::{ARRIVES, arrives};
use crate::life::share;
use crate::stay::Stay;
use crate::theme::Look;
use crate::touch::Touch;

/// They read what begins, and then it goes on in the menu bar.
const BEGINS: Duration = Duration::from_millis(2600);
/// What it finds again and again waits for them so long, and for as long as the pointer is on it.
const FOUND: Duration = Duration::from_secs(20);
/// For so long they see that Dardo keeps something, and then for so long what it is.
pub(crate) const KEEPS: Duration = Duration::from_millis(1300);
const KEPT: Duration = Duration::from_millis(3200);
/// On its way out.
const GOES: Duration = Duration::from_millis(400);
/// So high is its ring in the menu bar, and by then the capsule is no higher.
const RING: f64 = 22.0;
/// One sees all of it for so much of the way there.
const SEEN: f64 = 0.35;

/// Which of those moments it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Moment<'a> {
    Begins,
    /// It has found what it looked for, or says what it was to say, and is over. They may be away for hours.
    Found,
    /// The same, and it goes on: it says so anew the next time.
    FoundAndGoesOn,
    /// Why they do not get what they wait for.
    Trouble,
    /// What they asked for is done, behind their windows. It goes by itself: it was done, and that is all they need to know.
    Done,
    /// This one does not go on: Dardo has kept something for them. That is what they read first, as "Saving".
    Kept(&'a str),
}

impl Moment<'_> {
    fn stay(self, now: Instant) -> Stay {
        match self {
            Moment::Begins => Stay::of(BEGINS, now),
            Moment::Found | Moment::Trouble => Stay::for_good(),
            Moment::FoundAndGoesOn | Moment::Done => Stay::of(FOUND, now),
            Moment::Kept(_) => Stay::of(KEEPS + KEPT, now),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Again {
    /// Which of all that goes on by itself says it.
    pub of: String,
    /// "Every 10 min: See whether Ada has written", or "Ada has written". One line.
    pub words: String,
    /// The app that it is about, by its name. Or where they see what it has kept: a window of
    /// Dardo, as `open` calls it.
    pub app: Option<String>,
    /// It has found what it looked for, or says what it was to say, or why it cannot. Else it begins.
    pub is_found: bool,
    is_trouble: bool,
    /// It was done behind their windows.
    pub is_done: bool,
    /// Dardo has kept that for them. They read this before it.
    pub keeps: Option<String>,
    /// Since when it says that. No two of them say it since the same moment.
    pub since: Instant,
    /// Since when the capsule is there. The next one takes its place, and nothing comes down again.
    came: Instant,
    stay: Stay,
    /// They have put it away.
    put_away: Option<Instant>,
    /// Where its ring is in the menu bar. `None`: nobody knows.
    pub ring: Option<Point>,
}

impl Again {
    /// `before`: the last one, which may be there still.
    pub fn new(words: String, app: Option<&str>, moment: Moment<'_>, before: Option<&Again>, now: Instant) -> Again {
        let there = before.filter(|before| before.goes(now) == 0.0);
        Again {
            of: String::new(),
            words,
            app: app.map(Into::into),
            is_found: !matches!(moment, Moment::Begins | Moment::Kept(_)),
            is_trouble: moment == Moment::Trouble,
            is_done: moment == Moment::Done,
            keeps: match moment {
                Moment::Kept(first) => Some(first.into()),
                _ => None,
            },
            since: now,
            came: there.map_or(now, |there| there.came),
            stay: moment.stay(now),
            put_away: None,
            ring: None,
        }
    }

    /// What brings before them what it is about, and what that is called. `None`: nobody knows where that is.
    pub fn see(&self) -> Option<(Touch, &str)> {
        let app = self.app.as_deref().filter(|_| self.is_found)?;
        let touch = if self.is_done {
            Touch::SeeDone
        } else {
            Touch::See(app.into())
        };
        Some((touch, app))
    }

    /// They read `next` instead of this from now on. They close the same words once. What the same one says next takes
    /// the place of what it said before, but for this: whatever has gone wrong since, it has found something.
    pub fn is_replaced_by(&self, next: &Again) -> bool {
        let is_news = self.is_found && !self.is_trouble;
        self.words == next.words || self.of == next.of && !(is_news && next.is_trouble)
    }

    /// Whether it goes up again, and can be pressed. What begins has somewhere to go.
    pub fn goes_up(&self) -> bool {
        self.is_found || self.keeps.is_some()
    }

    /// Whether the clicks on it are its own. Who reads "Saving" has nothing to open yet.
    pub fn takes_clicks(&self, look: Look, now: Instant) -> bool {
        let is_kept = look.is_still || now >= self.since + KEEPS;
        self.is_found || self.keeps.is_some() && is_kept
    }

    /// Whether the user has the pointer on it. What begins does not wait for that.
    pub fn point(&mut self, is_on: bool, now: Instant) {
        if self.goes_up() {
            self.stay.point(is_on, now);
        }
    }

    pub fn put_away(&mut self, now: Instant) {
        if self.goes(now) == 0.0 {
            self.put_away = Some(now);
        }
    }

    pub fn is_gone(&self, now: Instant) -> bool {
        self.goes(now) >= 1.0
    }

    /// Since when nobody sees it, if that is known by now.
    pub fn gone(&self) -> Option<Instant> {
        self.leaves().map(|since| since + GOES)
    }

    /// The same one, which another one had covered until then: it comes down once more.
    #[must_use]
    pub fn uncovered(&self, since: Option<Instant>) -> Again {
        let came = since.map_or(self.came, |since| self.came.max(since));
        Again { came, ..self.clone() }
    }

    /// Where one sees it, as large as it is on its way, and how much of it there is. `place`: where it stands on that
    /// display.
    pub fn seen(&self, place: Rect, display: Rect, look: Look, now: Instant) -> (Rect, f64) {
        let (goes, size) = (self.goes(now), Size::new(place.w, place.h));
        if look.is_still {
            return (place, 1.0 - goes);
        }
        // What begins has somewhere to go. The others leave as the bar does.
        let goes_up = self.goes_up();
        let leaves = if goes_up { goes } else { 0.0 };
        let (seen, up) = arrives(self.came, leaves, size, now);
        let there = moved(place, 0.0, -up);
        if goes_up {
            return (there, seen);
        }
        let Some(ring) = self.ring.filter(|ring| goes > 0.0 && display.contains(*ring)) else {
            return (there, seen * (1.0 - goes));
        };
        // It sets off slowly.
        let way = goes.powf(2.5);
        let size = between(size, size.times(RING / size.h), way);
        let fades = ((goes - SEEN) / (1.0 - SEEN)).max(0.0);
        (size.around(there.center().toward(ring, way)), seen * (1.0 - fades))
    }

    /// When it looks different the next time: `now` while it moves, and `None` when nobody knows.
    pub fn changes(&self, look: Look, now: Instant) -> Option<Instant> {
        if self.is_gone(now) {
            return None;
        }
        if !look.is_still && now < self.came + ARRIVES {
            return Some(now);
        }
        self.leaves().map(|since| since.max(now))
    }

    /// Since when it is on its way out. `None`: the pointer is on it.
    fn leaves(&self) -> Option<Instant> {
        self.put_away.or(self.stay.until())
    }

    /// So much of that way is behind it, from 0 to 1.
    fn goes(&self, now: Instant) -> f64 {
        self.leaves().map_or(0.0, |since| share(since, GOES, now))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DISPLAY: Rect = Rect::new(0.0, 0.0, 1512.0, 982.0);
    const PLACE: Rect = Rect::new(1176.0, 40.0, 320.0, 44.0);
    const IN_THE_MENU_BAR: Point = Point::new(1000.0, 12.0);

    const fn ms(n: u64) -> Duration {
        Duration::from_millis(n)
    }

    fn begins(start: Instant) -> Again {
        let words = "Every 10 min: See whether Ada has written".into();
        Again {
            ring: Some(IN_THE_MENU_BAR),
            ..Again::new(words, Some("Messages"), Moment::Begins, None, start)
        }
    }

    fn found(start: Instant) -> Again {
        let words = "Ada has written".into();
        Again::new(words, Some("Messages"), Moment::FoundAndGoesOn, None, start)
    }

    fn kept(start: Instant) -> Again {
        let (words, opens) = ("Saved: Ada".into(), Some("Dardo knows about Ada"));
        Again {
            ring: Some(IN_THE_MENU_BAR),
            ..Again::new(words, opens, Moment::Kept("Saving"), None, start)
        }
    }

    fn seen(again: &Again, now: Instant) -> (Rect, f64) {
        again.seen(PLACE, DISPLAY, Look::default(), now)
    }

    #[test]
    fn what_begins_comes_down_and_goes_to_its_ring() {
        let start = Instant::now();
        let begins = begins(start);
        let (at, opacity) = seen(&begins, start);
        assert!(at.y < DISPLAY.y && opacity == 0.0, "from above: {at:?}");
        for there in [260, 1000, 2600] {
            assert_eq!(seen(&begins, start + ms(there)), (PLACE, 1.0), "at {there} ms");
        }
        let (half, _) = seen(&begins, start + ms(2800));
        assert!(half.w < PLACE.w && half.x < PLACE.x && half.y < PLACE.y, "{half:?}");
        let (nearly, opacity) = seen(&begins, start + ms(2999));
        assert!(nearly.center().distance(IN_THE_MENU_BAR) < 4.0, "{nearly:?}");
        assert!((nearly.h - 22.0).abs() < 0.5 && opacity < 0.01, "{nearly:?} {opacity}");
        assert!(!begins.is_gone(start + ms(2999)) && begins.is_gone(start + ms(3000)));
    }

    #[test]
    fn what_dardo_has_kept_goes_up_by_itself() {
        let start = Instant::now();
        let kept = kept(start);
        assert_eq!((kept.keeps.as_deref(), kept.is_found), (Some("Saving"), false));
        assert_eq!(seen(&kept, start + ms(4500)), (PLACE, 1.0));
        let (at, opacity) = seen(&kept, start + ms(4800));
        assert!(
            at.y < PLACE.y && (at.x, at.w, at.h) == (PLACE.x, PLACE.w, PLACE.h),
            "{at:?}"
        );
        assert!(opacity < 1.0 && !kept.is_gone(start + ms(4899)));
        assert!(kept.is_gone(start + ms(4900)));
    }

    #[test]
    fn what_dardo_has_kept_waits_for_the_pointer() {
        let start = Instant::now();
        let mut kept = kept(start);
        kept.point(true, start + ms(4000));
        let late = start + ms(600_000);
        assert_eq!((seen(&kept, late), kept.is_gone(late)), ((PLACE, 1.0), false));
        kept.point(false, late);
        assert!(!kept.is_gone(late + ms(3000)), "it stays for a moment more");
        assert!(kept.is_gone(late + ms(3400)));
    }

    #[test]
    fn it_takes_clicks_once_it_says_what_it_has_kept() {
        let start = Instant::now();
        let still = Look {
            is_still: true,
            ..Look::default()
        };
        let takes = |again: &Again, at| {
            let at = start + ms(at);
            [Look::default(), still].map(|look| again.takes_clicks(look, at))
        };
        let kept = kept(start);
        assert_eq!(takes(&kept, 1299), [false, true], "without motion they read it at once");
        assert_eq!(takes(&kept, 1300), [true; 2]);
        assert_eq!(takes(&found(start), 0), [true; 2]);
        assert_eq!(takes(&begins(start), 2000), [false; 2]);
    }

    #[test]
    fn it_only_fades_where_it_has_no_way_to_go() {
        let start = Instant::now();
        let now = start + ms(2800);
        let nobody_knows = Again {
            ring: None,
            ..begins(start)
        };
        let is_elsewhere = Again {
            ring: Some(Point::new(-300.0, 12.0)),
            ..begins(start)
        };
        for again in [nobody_knows, is_elsewhere] {
            assert_eq!(seen(&again, now), (PLACE, 0.5));
        }
        let still = Look {
            is_still: true,
            ..Look::default()
        };
        for again in [begins(start), found(start)] {
            assert_eq!(again.seen(PLACE, DISPLAY, still, start), (PLACE, 1.0), "there at once");
        }
        assert_eq!(begins(start).seen(PLACE, DISPLAY, still, now), (PLACE, 0.5));
    }

    #[test]
    fn what_it_has_found_waits_for_the_pointer() {
        let start = Instant::now();
        let mut found = found(start);
        assert_eq!(seen(&found, start + ms(20_000)), (PLACE, 1.0));
        assert!(found.is_gone(start + ms(20_400)));
        // They come when it has begun to leave.
        found.point(true, start + ms(20_100));
        let late = start + ms(600_000);
        assert_eq!((seen(&found, late), found.is_gone(late)), ((PLACE, 1.0), false));
        found.point(false, late);
        assert!(!found.is_gone(late + ms(3000)), "it stays for a moment more");
        assert!(found.is_gone(late + ms(3400)));

        let mut begins = begins(start);
        begins.point(true, start + ms(1000));
        assert!(begins.is_gone(start + ms(3000)), "nobody presses anything there");
    }

    #[test]
    fn what_is_over_waits_until_they_put_it_away() {
        let start = Instant::now();
        let mut found = Again::new("Ada has written".into(), None, Moment::Found, None, start);
        let late = start + Duration::from_secs(12 * 60 * 60);
        assert_eq!(seen(&found, late), (PLACE, 1.0));
        assert_eq!(
            found.changes(Look::default(), start + ms(300)),
            None,
            "it costs nothing"
        );
        found.point(true, late);
        found.point(false, late + ms(1000));
        assert_eq!((found.is_gone(late + ms(60_000)), found.gone()), (false, None));
        found.put_away(late + ms(60_000));
        assert_eq!(found.gone(), Some(late + ms(60_400)));
    }

    #[test]
    fn what_another_one_had_covered_comes_down_once_more() {
        let start = Instant::now();
        let found = Again::new("Ada has written".into(), None, Moment::Found, None, start);
        let back = start + ms(23_000);
        let uncovered = found.uncovered(Some(back));
        assert_eq!((uncovered.since, seen(&uncovered, back).1), (start, 0.0));
        assert_eq!(seen(&uncovered, back + ARRIVES), (PLACE, 1.0));
        assert_eq!(found.uncovered(None), found, "nothing was over it");
    }

    #[test]
    fn what_they_put_away_goes_at_once_and_does_not_come_back() {
        let start = Instant::now();
        let mut found = found(start);
        found.point(true, start + ms(5000));
        found.put_away(start + ms(6000));
        found.put_away(start + ms(6200));
        let (at, opacity) = seen(&found, start + ms(6300));
        assert!(
            at.y < PLACE.y && at.x == PLACE.x && opacity < 1.0,
            "up, as it came: {at:?}"
        );
        found.point(false, start + ms(6300));
        found.point(true, start + ms(6350));
        assert!(found.is_gone(start + ms(6400)));
    }

    #[test]
    fn the_next_one_takes_its_place() {
        let start = Instant::now();
        let first = begins(start);
        let next = |ms: Duration| Again::new("Ada has written".into(), None, Moment::Found, Some(&first), start + ms);
        assert_eq!(seen(&next(ms(1000)), start + ms(1000)), (PLACE, 1.0), "it is there");
        for late in [2700, 3000, 60_000] {
            let (at, opacity) = seen(&next(ms(late)), start + ms(late));
            assert!(at.y < DISPLAY.y && opacity == 0.0, "it comes down at {late} ms");
        }
    }

    #[test]
    fn it_tells_when_it_changes_next() {
        let start = Instant::now();
        let mut found = found(start);
        let next = |found: &Again, at: u64| found.changes(Look::default(), start + ms(at));
        for (at, then) in [
            (0, Some(0)),
            (259, Some(259)),
            (260, Some(20_000)),
            (20_100, Some(20_100)),
            (20_400, None),
        ] {
            assert_eq!(next(&found, at), then.map(|then| start + ms(then)), "at {at} ms");
        }
        let still = Look {
            is_still: true,
            ..Look::default()
        };
        assert_eq!(found.changes(still, start), Some(start + ms(20_000)), "nothing moves");
        found.point(true, start + ms(1000));
        assert_eq!(next(&found, 1000), None, "as long as they want");
    }
}
