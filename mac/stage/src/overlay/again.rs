//! What goes on by itself, in a window of its own. What begins goes up to its ring in the menu bar, and clicks fall
//! through it. What it has found has two buttons, and what Dardo has kept is one: the clicks of the user end there, and
//! those of the agent are for what lies under it.

use std::rc::Rc;
use std::time::{Duration, Instant};

use dardo_language::texts;
use dardo_system::{Display, Point, Rect};
use objc2::rc::Retained;
use objc2_app_kit::{NSAccessibility, NSAccessibilityGroupRole};
use objc2_foundation::NSString;
use objc2_quartz_core::CALayer;

use super::button::Button;
use super::cover::{Cover, from_above};
use super::list::{ROOM, Site};
use super::panel::{Level, Setting};
use super::watching::hear_moves;
use crate::again::Again as Says;
use crate::geometry::{Size, display_of, moved};
use crate::layout::places;
use crate::life::{Presence, earliest, ease_out, share};
use crate::paint::{Again, cover, rect};
use crate::sheet::Sheet;
use crate::standing::Standing;
use crate::taken::Taken;
use crate::touch::Touch;

/// How long it takes to make room for a list that comes over it.
const GLIDES: Duration = Duration::from_millis(200);

#[derive(Default)]
pub(super) struct OnAgain {
    shown: Option<Shown>,
    /// The display that it has come to. It stays there, also when its window is made again.
    home: Option<Display>,
}

struct Shown {
    /// Which one it is.
    since: Instant,
    /// Its window is no larger than what it says, and comes and goes with it.
    goes_up: bool,
    takes_clicks: bool,
    painted: Again,
    /// What is painted on it says its places as on the display.
    over: Retained<CALayer>,
    cover: Cover,
    /// By its display.
    standing: Standing<Rect>,
    /// How high it was before that, and until when.
    before: Option<(f64, Instant)>,
    /// It makes room for the agent if not.
    is_there: bool,
    presence: Presence,
    /// Where the pointer was when it came up. It lies there, and nobody has it on this one.
    rests: Point,
    feels: Feels,
}

/// What it knows of the pointer of the user.
#[derive(Clone, Copy, PartialEq, Default)]
struct Feels {
    /// That is on it, and gets the clicks there.
    is_at: bool,
    /// They have taken it there, and did not leave it there before.
    is_held: bool,
}

impl OnAgain {
    /// `again`: the one there is in the scene. `lists`: those that are on a display, of which it goes below the lowest.
    /// Returns when it looks different the next time by itself.
    pub fn show(
        &mut self,
        again: Option<&Says>,
        site: &Site,
        lists: impl Fn(Display) -> Taken,
        now: Instant,
    ) -> Option<Instant> {
        let setting = site.setting;
        let near = self.home.map_or(site.near, |home| home.area.center());
        let Some((says, home)) = again.zip(display_of(near, &setting.displays)) else {
            *self = OnAgain::default();
            return None;
        };
        self.home = Some(home);
        let lists = lists(home);
        let (shown, _before) = match self.shown.take() {
            Some(shown) if shown.since == says.since && shown.cover.display == home => (shown, None),
            // That one goes when this one is there.
            before => (Shown::new(site, home, says, &lists, before.as_ref(), now), before),
        };
        let shown = self.shown.insert(shown);
        let (area, glides) = shown.stand(&lists, setting.look.is_still, now);
        let (at, seen) = says.seen(area, home.area, setting.look, now);
        let grows = shown.painted.show(at, seen, now);
        shown.cover.lay([shown.painted.band.pane()]);

        shown.is_there = !site.is_needed(shown.standing.area(), home, now);
        shown.takes_clicks = says.takes_clicks(setting.look, now);
        shown.presence.be_for(setting.look, shown.is_there, now);
        shown.cover.window.fade(shown.presence.opacity(now));
        shown.cover.window.show();
        earliest([
            glides.then_some(now),
            grows.then_some(now),
            says.changes(setting.look, now),
            shown.presence.changes(now),
        ])
    }

    /// To look different its window is made again.
    pub fn renew(&mut self) {
        self.shown = None;
    }

    /// The place that it has, also while it makes room for the agent.
    pub fn area(&self) -> Option<Rect> {
        self.shown.as_ref().map(|shown| shown.standing.area())
    }

    /// Whether it is there, and takes the clicks.
    pub fn is_at(&self, place: Point) -> bool {
        self.shown.as_ref().is_some_and(|shown| shown.feels_at(place).is_at)
    }

    /// By when it came up, if the user has the pointer on it, and did not leave it there before.
    pub fn held(&self, pointer: Point) -> Option<Instant> {
        let shown = self.shown.as_ref()?;
        shown.feels_at(pointer).is_held.then_some(shown.since)
    }

    /// Whether it matters to it where the pointer is.
    pub fn minds_pointer(&self) -> bool {
        self.shown.as_ref().is_some_and(|shown| shown.goes_up)
    }

    /// Whether the pointer has come to it now, or left it.
    pub fn feels(&self, pointer: Point) -> bool {
        self.shown
            .as_ref()
            .is_some_and(|shown| shown.feels_at(pointer) != shown.feels)
    }

    /// `pointer`: where the user has it. `None`: Dardo took it there, and its clicks are for the apps.
    pub fn catch(&mut self, pointer: Option<Point>) {
        if let Some(shown) = &mut self.shown {
            shown.feels = pointer.map(|place| shown.feels_at(place)).unwrap_or_default();
            shown.cover.window.take_clicks(shown.feels.is_at);
        }
    }
}

impl Shown {
    /// `before`: the one whose place it takes.
    fn new(site: &Site, home: Display, says: &Says, lists: &Taken, before: Option<&Shown>, now: Instant) -> Shown {
        let setting = site.setting;
        let canvas = setting.canvas(home);
        let painted = Again::new(canvas, says, texts(setting.shown_in).repeats.see);
        let mut standing = Standing::nowhere();
        let area = standing.stand(home.area, lists, || best(painted.size(), home.area, lists));
        // What begins goes as far as the menu bar.
        let room = if says.goes_up() { from_above(area) } else { home.area };
        let over = canvas.over(room);
        over.addSublayer(&painted.band.layer);
        // Every list lies over it: it comes out from under that.
        let cover = Cover::part(setting, Level::Drawings, home, room, &over);
        if says.goes_up() {
            let buttons = match says.keeps {
                Some(_) => all_of_it(setting, home, says, &painted, site.touch),
                None => buttons(setting, home, says, &painted, site.touch),
            };
            cover.view.addSubview(&buttons);
            cover.window.tell_more();
        }
        let is_there = !site.is_needed(area, home, now);
        Shown {
            since: says.since,
            goes_up: says.goes_up(),
            takes_clicks: false,
            painted,
            over,
            cover,
            standing,
            before: None,
            is_there,
            presence: Presence::at_once(is_there),
            rests: (before.filter(|before| before.goes_up)).map_or(site.pointer, |before| before.rests),
            feels: Feels::default(),
        }
    }

    /// Where it is by now, and whether that is still on its way to its place.
    fn stand(&mut self, lists: &Taken, is_still: bool, now: Instant) -> (Rect, bool) {
        let (size, display) = (self.painted.size(), self.cover.display.area);
        let was = self.standing.area();
        let area = self.standing.stand(display, lists, || best(size, display, lists));
        // It does not fly from one corner to another.
        if area != was && area.x == was.x && !is_still {
            self.before = Some((was.y, now));
        }
        let (from, way) = self
            .before
            .map_or((area.y, 1.0), |(y, since)| (y, share(since, GLIDES, now)));
        let left = (from - area.y) * (1.0 - ease_out(way));
        // Its window is on whole points.
        let there = moved(area, 0.0, left.round());
        if self.goes_up {
            self.cover.window.place(from_above(there));
            cover(&self.over, self.cover.window.area());
        }
        (there, way < 1.0)
    }

    fn feels_at(&self, pointer: Point) -> Feels {
        let is_at = self.takes_clicks && self.is_there && self.standing.area().contains(pointer);
        Feels {
            is_at,
            is_held: is_at && self.rests != pointer,
        }
    }
}

fn best(size: Size, display: Rect, lists: &Taken) -> Option<Rect> {
    lists.best(places(size, display, lists.list))
}

/// What Dardo has kept is one button, and looks like none. In its window that is where it stands.
fn all_of_it(
    setting: &Setting,
    home: Display,
    says: &Says,
    painted: &Again,
    tell: &Rc<dyn Fn(Touch)>,
) -> Retained<Sheet> {
    let size = painted.size();
    let sheet = Sheet::new(setting.marker, size);
    // AppKit counts from the bottom.
    sheet.setFrame(rect(size.at(ROOM, ROOM)));
    hear_moves(&sheet);
    let (tell, touch) = (tell.clone(), says.app.clone().map(Touch::See));
    let press = move |_: &Button| touch.iter().for_each(|touch| tell(touch.clone()));
    let button = Button::unseen(setting.marker, setting.canvas(home), size, &says.words, press);
    button.setFrame(rect(size.at(0.0, 0.0)));
    if !painted.is_cut {
        // They have read all of it.
        button.setToolTip(None);
    }
    sheet.addSubview(&button);
    sheet
}

/// Over all of what it has found, for the pointer and for who cannot see it. In its window that is where it stands.
fn buttons(
    setting: &Setting,
    home: Display,
    says: &Says,
    painted: &Again,
    tell: &Rc<dyn Fn(Touch)>,
) -> Retained<Sheet> {
    let (canvas, look, size) = (setting.canvas(home), setting.look, painted.size());
    let words = texts(setting.shown_in);
    let sheet = Sheet::new(setting.marker, size);
    // AppKit counts from the bottom.
    sheet.setFrame(rect(size.at(ROOM, ROOM)));
    hear_moves(&sheet);
    let all = NSString::from_str(&says.words);
    sheet.setAccessibilityElement(true);
    // SAFETY: a constant of AppKit.
    sheet.setAccessibilityRole(Some(unsafe { NSAccessibilityGroupRole }));
    sheet.setAccessibilityLabel(Some(&all));
    if painted.is_cut {
        sheet.setToolTip(Some(&all));
    }
    let put = |area: Rect, ink, says: &str, touch: Touch| {
        let tell = tell.clone();
        let press = move |_: &Button| tell(touch.clone());
        let button = Button::over(setting.marker, canvas, Size::new(area.w, area.h), ink, says, press);
        button.setFrame(rect(area));
        sheet.addSubview(&button);
        button
    };
    if let Some(area) = painted.away {
        put(area, look.ink(), words.menu.close, Touch::DismissFound);
    }
    if let Some((area, app)) = painted.see.zip(says.app.as_ref()) {
        let see = put(area, look.surface(), words.repeats.see, Touch::See(app.clone()));
        see.setToolTip(Some(&NSString::from_str(app)));
    }
    sheet
}
