//! The bar of a long request, in a window of its own. All of it is one button, for the
//! list of all steps that hangs from it. The clicks of the user end there, and those of
//! the agent are for what lies under it.

use std::cell::Cell;
use std::rc::Rc;
use std::time::Instant;

use dardo_language::{Texts, texts};
use dardo_system::{Display, Point, Rect};
use objc2::rc::Retained;
use objc2_app_kit::NSAccessibility;
use objc2_foundation::NSString;

use super::button::Button;
use super::cover::{Cover, from_above};
use super::list::{Hangs, ROOM, Site};
use super::panel::{Level, Setting};
use super::watching::hear_moves;
use crate::geometry::{Size, display_of, moved};
use crate::layout::{arrives, strip};
use crate::life::{Presence, earliest};
use crate::paint::{STRIP, Strip, rect};
use crate::strip::{Large, Strip as Says};
use crate::touch::Touch;

#[derive(Default)]
pub(super) struct OnStrip {
    shown: Option<Shown>,
    /// It stays there, also when its window is made again.
    came: Option<Came>,
}

#[derive(Clone, Copy)]
struct Came {
    since: Instant,
    home: Display,
    /// Where the pointer was then. It lies there, and nobody looks at the bar with it.
    rests: Point,
}

struct Shown {
    strip: Strip,
    cover: Cover,
    opens: Opens,
    /// Where one sees it once it has come.
    area: Rect,
    /// It makes room for the agent if not.
    is_there: bool,
    presence: Presence,
    /// The user has the pointer on it.
    is_pointed: bool,
}

/// What a press on it does: it opens the list, or folds the one that they have opened.
struct Opens {
    button: Retained<Button>,
    is_kept: Rc<Cell<bool>>,
    /// What the bar said, and its count, when who cannot see it heard of that.
    told: Option<(String, Option<String>)>,
}

impl OnStrip {
    /// `large`: what there is in the scene. Returns when it looks different the next time
    /// by itself.
    pub fn show(&mut self, large: Option<&Large>, site: &Site, now: Instant) -> Option<Instant> {
        let setting = site.setting;
        let Some(large) = large else {
            *self = OnStrip::default();
            return None;
        };
        let near = self.came.map_or(site.near, |came| came.home.area.center());
        let home = display_of(near, &setting.displays)?;
        let (since, rests) = self.came.map_or((now, site.pointer), |came| (came.since, came.rests));
        self.came = Some(Came { since, home, rests });
        let shown = self.shown.get_or_insert_with(|| Shown::new(site, home, now));

        let life = large.strip.life.seen_with(setting.look);
        let (seen, up) = match setting.look.is_still {
            true => (life.opacity(now), 0.0),
            false => {
                let size = Size::new(shown.area.w, shown.area.h);
                arrives(since, 1.0 - life.opacity(now), size, now)
            }
        };
        let moves = shown.strip.show(&large.strip, moved(shown.area, 0.0, -up), seen, now);
        shown.cover.lay([shown.strip.band.pane()]);
        shown.opens.tell(&large.strip, large.is_kept, texts(setting.shown_in));

        shown.is_there = !site.is_needed(shown.area, home, now);
        shown.presence.be_for(setting.look, shown.is_there, now);
        shown.cover.window.fade(shown.presence.opacity(now));
        shown.cover.window.show();
        earliest([
            (moves || up > 0.0).then_some(now),
            shown.presence.changes(now),
            life.changes(now),
            large.strip.changes,
            large.changes,
        ])
    }

    /// To look different its window is made again.
    pub fn renew(&mut self) {
        self.shown = None;
    }

    /// For its list, of which such a share is out. `None`: nothing hangs from it.
    pub fn holds(&self, share: f64) -> Option<Hangs> {
        let (shown, came) = self.shown.as_ref().zip(self.came)?;
        (share > 0.0).then_some(Hangs {
            bar: shown.area,
            home: came.home,
            is_there: shown.is_there,
            share,
        })
    }

    /// Over the shadow of its list, whose window is newer.
    pub fn raise(&self) {
        if let Some(shown) = &self.shown {
            shown.cover.window.raise();
        }
    }

    /// The place that it has, also while it makes room for the agent.
    pub fn area(&self) -> Option<Rect> {
        self.shown.as_ref().map(|shown| shown.area)
    }

    pub fn is_at(&self, place: Point) -> bool {
        self.shown.as_ref().is_some_and(|shown| shown.is_at(place))
    }

    /// Whether the user has the pointer on it, and did not leave it there before.
    pub fn is_held(&self, pointer: Point) -> bool {
        self.is_at(pointer) && self.came.is_some_and(|came| came.rests != pointer)
    }

    /// Whether the pointer has come to it now, or left it.
    pub fn feels(&self, pointer: Point) -> bool {
        let shown = self.shown.as_ref();
        shown.is_some_and(|shown| shown.is_at(pointer) != shown.is_pointed)
    }

    /// `pointer`: where the user has it. `None`: Dardo took it there, and its clicks are
    /// for the apps.
    pub fn catch(&mut self, pointer: Option<Point>) {
        if let Some(shown) = &mut self.shown {
            shown.is_pointed = pointer.is_some_and(|place| shown.is_at(place));
            shown.cover.window.take_clicks(shown.is_pointed);
        }
    }
}

impl Shown {
    fn new(site: &Site, home: Display, now: Instant) -> Shown {
        let setting = site.setting;
        let canvas = setting.canvas(home);
        let size = STRIP.times(canvas.zoom());
        let area = strip(size, home.area);
        let room = from_above(area);
        let strip = Strip::new(canvas);
        let over = canvas.over(room);
        over.addSublayer(&strip.band.layer);
        let cover = Cover::part(setting, Level::List, home, room, &over);
        let opens = Opens::new(setting, home, size, site.touch.clone());
        // AppKit counts from the bottom.
        opens.button.setFrame(rect(size.at(ROOM, ROOM)));
        hear_moves(&opens.button);
        cover.view.addSubview(&opens.button);
        let is_there = !site.is_needed(area, home, now);
        Shown {
            strip,
            cover,
            opens,
            area,
            is_there,
            presence: Presence::at_once(is_there),
            is_pointed: false,
        }
    }

    fn is_at(&self, place: Point) -> bool {
        self.is_there && self.area.contains(place)
    }
}

impl Opens {
    fn new(setting: &Setting, home: Display, size: Size, tell: Rc<dyn Fn(Touch)>) -> Opens {
        let is_kept = Rc::new(Cell::new(false));
        let does = texts(setting.shown_in).list.open;
        let folds = is_kept.clone();
        let button = Button::unseen(setting.marker, setting.canvas(home), size, does, move |_| {
            tell(if folds.get() {
                Touch::DismissPlan
            } else {
                Touch::OpenPlan
            });
        });
        Opens {
            button,
            is_kept,
            told: None,
        }
    }

    /// `is_kept`: they have opened the list. What the bar says is its name for who cannot
    /// see it.
    fn tell(&mut self, bar: &Says, is_kept: bool, texts: &Texts) {
        if self.is_kept.replace(is_kept) != is_kept {
            let does = if is_kept { texts.list.close } else { texts.list.open };
            self.button.setToolTip(Some(&NSString::from_str(does)));
        }
        let told = self.told.as_ref();
        if told.is_some_and(|(says, count)| *says == bar.says && *count == bar.count) {
            return;
        }
        let says = bar.says.to_string();
        let all: Vec<String> = [Some(says.clone()), bar.count.clone()].into_iter().flatten().collect();
        let name = NSString::from_str(&texts.writing.commas(&all));
        self.button.setAccessibilityLabel(Some(&name));
        self.told = Some((says, bar.count.clone()));
    }
}
