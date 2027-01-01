//! Fields that hide something, a password above all: where they are in a picture, and when nobody can tell.
//!
//! The field with the keys is asked for with every picture, and any doubt
//! about it holds the picture. An answer that comes late is about another
//! moment than the picture, so it needs one from before that says the same.
//! The other fields are looked for now and then: they show only dots, and an
//! app can have too many elements to be sure. Of the few that show what is in
//! them, as the number of a card, it is asked with every picture where they are,
//! and [`tabs`] knows whether their page is in front.
//! All that is about the app in front. [`behind`] has those of the others.

mod ask;
mod behind;
mod busy;
mod focus;
mod front;
#[cfg(target_os = "macos")]
mod mac;
mod names;
mod page;
#[cfg(any(feature = "testing", not(target_os = "macos")))]
pub(crate) mod played;
mod probe;
mod scan;
mod shown;
mod tabs;
mod trees;

use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::time::{Duration, Instant};

use dardo_system::{Handle, Rect, Window};

pub(crate) use ask::WEB_AREA;
pub(crate) use focus::Focus;
pub use focus::Scope;
#[cfg(target_os = "macos")]
pub use mac::typing;
#[cfg(target_os = "macos")]
pub(crate) use mac::{Accessibility, undo_a_crash};
pub(crate) use page::Page;
#[cfg(not(target_os = "macos"))]
pub use played::typing;
pub(crate) use shown::{as_it_was, is_on_a_closed_page};

use crate::budget::Budget;
use crate::hold::Hold;
use behind::{Behind, Placed};
use shown::Shown;

/// How old the fields of an app and the check of a page may get before they
/// are looked at again.
const AGAIN: Duration = Duration::from_millis(500);
/// How long the check of a page holds.
const GOOD: Duration = Duration::from_secs(1);
/// How long a picture waits for that check. In a test nobody works meanwhile.
const WAIT: Duration = Duration::from_millis(if cfg!(test) { 0 } else { 500 });
const FORGET: Duration = Duration::from_secs(10);
/// How old a picture may be when the answer about the keys comes, for that
/// answer alone to let it go.
const FRESH: Duration = Duration::from_millis(150);
/// How far apart two answers may be to speak for the time between them. A still
/// screen is looked at once a second, and what gets other keys changes it.
const APART: Duration = Duration::from_secs(2);
/// Faster than anybody scrolls a page, in points in a second.
const SCROLLS: f64 = 8000.0;

/// Who has the keys, and who looks for what takes longer than a picture can
/// wait.
pub(crate) trait Looker {
    /// For a picture that is looked at since then.
    fn look(&mut self, scope: Scope, since: Instant) -> Look;
    /// What it finds comes back later, to [`Secrets::learn`].
    fn send(&mut self, errand: Errand);
}

/// What is asked for one picture.
pub(crate) struct Look {
    /// [`Hold::FocusUnknown`] or [`Hold::AppIsBusy`] when an app does not say so in time.
    pub focus: Focus,
    /// Where the fields are now that hide something and can be read, in the
    /// same order as long as they are the same.
    pub open: Vec<Rect>,
    /// How long it took since then. To list the windows alone takes a busy
    /// Mac most of a second.
    pub took: Duration,
}

#[derive(Clone)]
pub(crate) enum Errand {
    /// Look for all fields that hide something, in the app in front and then in some behind it.
    Scan { front: Option<i32>, behind: Vec<i32> },
    /// Look for one in this page. What that says, and when, goes there.
    Check(Handle, Sender<(Page, Instant)>),
}

/// What came of an [`Errand`].
#[derive(Clone)]
pub(crate) enum Found {
    Fields {
        app: i32,
        with_dots: Vec<Rect>,
        /// Another one can be read, and no picture knew of it.
        is_new: bool,
    },
    /// `None`: that app did not say.
    Behind(i32, Option<Vec<Placed>>),
    /// A page was checked, and nothing in it is in the way of a picture.
    InPage,
}

/// What it says of the pictures.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Learned {
    Nothing,
    /// Those that a page held can leave now.
    CanLeave,
    /// The last one may show something that is to be hidden.
    HidesMore,
}

/// Every field of an app that hides something, for whoever draws over it.
pub(crate) fn fields_of(app: &Handle, is_late: &dyn Fn() -> bool) -> Vec<Rect> {
    let shown = Shown::new();
    let (with_dots, _) = scan::scan(app, Budget::new(2 * scan::ELEMENTS, is_late), &shown);
    let open = shown.open(app).unwrap_or_default();
    with_dots.into_iter().chain(open).collect()
}

/// What is in a page, and what the watcher hears of it: one that is in the way
/// of a picture is in the way of the next one, too.
fn check(page: &Handle, budget: Budget) -> (Page, Option<Found>) {
    let mut passwords = vec![];
    let checked = page::check(page, budget, &mut passwords);
    shown::SHOWN.has_dots(page, passwords);
    let news = matches!(checked, Page::Known(_)).then_some(Found::InPage);
    (checked, news)
}

/// Between a picture and the answer a page that scrolls has moved a field: it is hidden as well where it can have been.
fn on_its_way(now: Rect, before: Rect, meanwhile: Duration) -> Rect {
    let farthest = meanwhile.as_secs_f64() * SCROLLS;
    let back = |now: f64, before: f64| (before - now).clamp(-farthest, farthest);
    let (x, y) = (now.x + back(now.x, before.x), now.y + back(now.y, before.y));
    now.with(Rect::new(x, y, now.w, now.h))
}

#[derive(Default)]
pub(crate) struct Secrets {
    keys: Option<Keys>,
    scan: Option<LastScan>,
    behind: Behind,
    /// So many apps are still being looked through: never two at once.
    awaited: usize,
    /// Since then.
    begun: Option<Instant>,
    pages: Vec<KnownPage>,
}

/// What the last answers about the keys agree on.
struct Keys {
    password: Option<Rect>,
    open: Vec<Rect>,
    since: Instant,
    last: Instant,
}

struct LastScan {
    app: i32,
    fields: Vec<Rect>,
    begun: Instant,
    at: Instant,
}

struct KnownPage {
    page: Handle,
    /// A picture had it for the first time.
    came: Instant,
    /// What comes of the check that somebody is doing.
    check: Option<Receiver<(Page, Instant)>>,
    last: Option<(Page, Instant)>,
    /// The one before the last.
    before: Option<(Page, Instant)>,
}

impl KnownPage {
    fn has_passwords(&self) -> bool {
        matches!(&self.last, Some((Page::Known(fields), _)) if !fields.is_empty())
    }

    /// The password fields in a picture that was `taken` then. `None`: nobody
    /// knows yet. A check holds for a while, and two of them speak for the
    /// time between them: what went away by then is still in the picture.
    /// One that macOS was asked for can be younger than the last check, so
    /// that has to hold still when the look `began`.
    fn says(&self, taken: Instant, began: Instant, now: Instant) -> Option<Result<Vec<Rect>, Hold>> {
        let (last, at) = self.last.as_ref()?;
        if let Page::Known(fields) = last
            && taken < *at
        {
            let is_new = began.duration_since(*at) < GOOD;
            let speaks = |since: &Instant| is_new && *since <= taken && at.duration_since(*since) < APART;
            return match &self.before {
                Some((Page::Known(before), since)) if speaks(since) => Some(Ok([&fields[..], before].concat())),
                _ => None,
            };
        }
        let said = || match last {
            Page::Known(fields) => Ok(fields.clone()),
            Page::TooLarge => Err(Hold::PageTooLarge),
            Page::Unknown => Err(Hold::PageUnknown),
        };
        (now.duration_since(*at) < GOOD).then(said)
    }

    /// Its password fields, when a check has just said where they are.
    fn fields(&self, now: Instant) -> Option<&Vec<Rect>> {
        match &self.last {
            Some((Page::Known(fields), at)) => (now.duration_since(*at) < GOOD).then_some(fields),
            _ => None,
        }
    }

    /// What its check says by then.
    fn hear(&mut self, wait: Duration) {
        let heard = self.check.as_ref().map(|check| check.recv_timeout(wait));
        match heard {
            Some(Ok(found)) => {
                self.before = self.last.replace(found);
                self.check = None;
            }
            // Whoever did it has crashed.
            Some(Err(RecvTimeoutError::Disconnected)) => self.check = None,
            Some(Err(RecvTimeoutError::Timeout)) | None => {}
        }
    }
}

impl Secrets {
    /// The fields to hide in a picture of `scope` that was `taken` then. `windows`: those in a picture of the screen,
    /// the front one first.
    pub fn verdict(
        &mut self,
        scope: Scope,
        windows: &[Window],
        taken: Instant,
        now: Instant,
        looker: &mut impl Looker,
    ) -> Result<Vec<Rect>, Hold> {
        let Look { focus, open, took } = looker.look(scope, now);
        let came = now + took;
        let (focused, in_page) = match focus {
            Focus::Harmless => (None, Ok(Some(vec![]))),
            Focus::Password(field) => (Some(field), Ok(Some(vec![]))),
            Focus::Page(page) => (None, self.passwords_in(page, scope.app(), [taken, now, came], looker)),
            // It says nothing about any moment.
            Focus::Unsure(hold @ (Hold::FocusUnknown | Hold::AppIsBusy)) => return Err(hold),
            Focus::Unsure(hold) => return self.doubt(hold),
            Focus::HiddenPage(_) => return self.doubt(Hold::PageHidden),
        };
        let front = scope.app();
        self.look_through(front, windows, came, looker);
        let in_page = match in_page {
            Ok(fields) => fields,
            Err(hold) => return self.doubt(hold),
        };
        let before = self.keys.as_ref().map(|keys| keys.open.clone());
        let before = before
            .filter(|before| before.len() == open.len())
            .unwrap_or_else(|| open.clone());
        let since = self.agree(focused, &open, came);
        // Nothing is wrong with the keys, so the next picture can leave.
        let Some(in_page) = in_page else {
            return Err(Hold::PageUnknown);
        };
        if since > taken && came.duration_since(taken) > FRESH {
            return Err(Hold::FocusUnknown);
        }
        let open = open
            .into_iter()
            .zip(before)
            .map(|(now, before)| on_its_way(now, before, came.duration_since(taken)));
        let others = front.map(|app| self.fields_of(app)).unwrap_or_default();
        let mut fields: Vec<Rect> = focused.into_iter().chain(in_page).chain(open).chain(others).collect();
        if !windows.is_empty() {
            if let Some(app) = front {
                let is_whole = self.last_scan(app).is_some();
                self.behind.saw_in_front(app, is_whole, &fields, windows);
            }
            fields.extend(self.behind.seen(front, windows));
        }
        Ok(fields)
    }

    /// A picture is not as the one before it in that place.
    pub fn changed(&mut self, place: Rect) {
        self.behind.changed(place);
    }

    /// Since when every answer was this one.
    fn agree(&mut self, password: Option<Rect>, open: &[Rect], came: Instant) -> Instant {
        let same =
            |keys: &Keys| keys.password == password && keys.open == open && came.duration_since(keys.last) < APART;
        let since = self.keys.take().filter(same).map_or(came, |keys| keys.since);
        self.keys = Some(Keys {
            password,
            open: open.to_vec(),
            since,
            last: came,
        });
        since
    }

    /// A password may have the keys now, so no answer from before counts.
    fn doubt<T>(&mut self, hold: Hold) -> Result<T, Hold> {
        self.keys = None;
        Err(hold)
    }

    pub fn learn(&mut self, found: Found, now: Instant) -> Learned {
        match found {
            Found::Fields { app, with_dots, is_new } => {
                self.awaited = self.awaited.saturating_sub(1);
                let waited = self.waits_for_a_look();
                self.scan = Some(LastScan {
                    app,
                    fields: with_dots,
                    begun: self.begun.unwrap_or(now),
                    at: now,
                });
                match is_new {
                    true => Learned::HidesMore,
                    false if waited && !self.waits_for_a_look() => Learned::CanLeave,
                    false => Learned::Nothing,
                }
            }
            Found::Behind(app, fields) => {
                self.awaited = self.awaited.saturating_sub(1);
                self.behind.saw(app, fields);
                Learned::Nothing
            }
            Found::InPage => Learned::CanLeave,
        }
    }

    /// A page with a password in it came after the last look at its app had begun.
    fn waits_for_a_look(&self) -> bool {
        let is_seen = |known: &KnownPage| self.scan.as_ref().is_some_and(|scan| scan.begun >= known.came);
        self.pages.iter().any(|known| known.has_passwords() && !is_seen(known))
    }

    fn last_scan(&self, app: i32) -> Option<&LastScan> {
        self.scan.as_ref().filter(|scan| scan.app == app)
    }

    /// As of the last scan.
    fn fields_of(&self, app: i32) -> Vec<Rect> {
        self.last_scan(app).map(|scan| scan.fields.clone()).unwrap_or_default()
    }

    /// Another scan, which never holds up a picture.
    pub fn look_through(&mut self, front: Option<i32>, windows: &[Window], now: Instant, looker: &mut impl Looker) {
        if self.awaited > 0 {
            return;
        }
        let behind = self.behind.next(front, windows, now);
        let is_waited_for = self.waits_for_a_look();
        let is_old = |scan: &LastScan| is_waited_for || now.duration_since(scan.at) >= AGAIN;
        let front = front.filter(|app| self.last_scan(*app).is_none_or(is_old));
        self.awaited = behind.len() + usize::from(front.is_some());
        if self.awaited > 0 {
            self.begun = Some(now);
            looker.send(Errand::Scan { front, behind });
        }
    }

    /// The keys go somewhere in this page: to any of its password fields, for all that is known. It does no harm while
    /// a check says where all of them are, and each is hidden. A page to sign in where nobody has clicked yet is such a
    /// page, and held every picture for as long as it was in front. Whoever has a password there may have the number of
    /// a card, too, so its app is looked through first. Nobody can do that while it is not known which app is in front.
    /// `None`: nobody knows what was there when the picture was `taken`.
    /// `began`: the look at it.
    fn passwords_in(
        &mut self,
        page: Handle,
        front: Option<i32>,
        [taken, began, now]: [Instant; 3],
        looker: &mut impl Looker,
    ) -> Result<Option<Vec<Rect>>, Hold> {
        let age = |last: &Option<(Page, Instant)>| last.as_ref().map(|(_, at)| now.duration_since(*at));
        self.pages.iter_mut().for_each(|known| known.hear(Duration::ZERO));
        self.pages
            .retain(|known| known.check.is_some() || age(&known.last).is_some_and(|age| age < FORGET));
        let known = self.pages.iter().position(|known| known.page.is(&*page));
        let at = known.unwrap_or_else(|| {
            self.pages.push(KnownPage {
                page: page.clone(),
                came: now,
                check: None,
                last: None,
                before: None,
            });
            self.pages.len() - 1
        });
        let known = &mut self.pages[at];
        if known.check.is_none() && age(&known.last).is_none_or(|age| age >= AGAIN) {
            let (tells, told) = channel();
            known.check = Some(told);
            looker.send(Errand::Check(page, tells));
        }
        // No picture of this page leaves without it, and for the next one on a
        // busy Mac it may be too old.
        if known.says(taken, began, now).is_none() {
            known.hear(WAIT);
        }
        let came = known.came;
        let looked = |app| {
            self.scan
                .as_ref()
                .is_some_and(|scan| scan.app == app && scan.begun >= came)
        };
        let are_hidden = |fields: &Vec<Rect>| fields.is_empty() || front.is_some_and(looked);
        match known.says(taken, began, now) {
            Some(Ok(fields)) if are_hidden(&fields) => Ok(Some(fields)),
            Some(Err(hold)) => Err(hold),
            // Nobody knows what was there then, but what is there now.
            None if known.fields(now).is_some_and(are_hidden) => Ok(None),
            _ => Err(Hold::PageUnknown),
        }
    }
}

#[cfg(test)]
pub(crate) mod testing {
    use std::mem;

    use super::*;

    /// What a look through the app in front tells, when the pictures know all that can be read.
    pub(crate) fn found_in_front(app: i32, with_dots: &[Rect]) -> Found {
        Found::Fields {
            app,
            with_dots: with_dots.to_vec(),
            is_new: false,
        }
    }

    /// What a look through an app behind tells of one field.
    pub(crate) fn found_behind(app: i32, field: Rect, windows: &[Window]) -> Found {
        Found::Behind(app, Some(Placed::of(field, app, windows)))
    }

    /// Knows what a test told it, and keeps the errands it was given.
    pub(crate) struct FakeLooker {
        pub focus: Focus,
        pub open: Vec<Rect>,
        pub took: Duration,
        pub scopes: Vec<Scope>,
        /// What happens while it looks.
        pub meanwhile: Box<dyn Fn()>,
        /// What the next check finds, and when. Otherwise it takes longer than
        /// a picture waits.
        pub finds: Option<(Page, Instant)>,
        errands: Vec<Errand>,
        checks: Vec<(Handle, Sender<(Page, Instant)>)>,
    }

    impl Default for FakeLooker {
        fn default() -> FakeLooker {
            FakeLooker {
                focus: Focus::Harmless,
                open: Vec::new(),
                took: Duration::ZERO,
                scopes: Vec::new(),
                meanwhile: Box::new(|| {}),
                finds: None,
                errands: Vec::new(),
                checks: Vec::new(),
            }
        }
    }

    impl FakeLooker {
        /// Since the last time.
        pub fn given_out(&mut self) -> Vec<String> {
            let names = |errand| match errand {
                Errand::Scan { front, behind } => {
                    let front = front.map(|app| format!("scan {app}")).into_iter();
                    front
                        .chain(behind.iter().map(|app| format!("scan {app} behind")))
                        .collect()
                }
                Errand::Check(page, _) => vec![format!("check {}", page.text("AXTitle").unwrap())],
            };
            mem::take(&mut self.errands).into_iter().flat_map(names).collect()
        }

        /// The check of that page comes back, if there is one.
        pub fn checked(&mut self, page: &Handle, found: Page, at: Instant) {
            let asked = self.checks.iter().position(|(asked, _)| asked.is(&**page));
            if let Some(asked) = asked {
                let _ = self.checks.remove(asked).1.send((found, at));
            }
        }
    }

    impl Looker for FakeLooker {
        fn look(&mut self, scope: Scope, _: Instant) -> Look {
            self.scopes.push(scope);
            (self.meanwhile)();
            Look {
                focus: self.focus.clone(),
                open: self.open.clone(),
                took: self.took,
            }
        }

        fn send(&mut self, errand: Errand) {
            if let Errand::Check(page, tells) = &errand {
                match self.finds.take() {
                    Some(found) => tells.send(found).unwrap(),
                    None => self.checks.push((page.clone(), tells.clone())),
                }
            }
            self.errands.push(errand);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::slice::from_ref;

    use dardo_system::testing::FakeElement;

    use super::testing::{FakeLooker, found_in_front};
    use super::*;
    use crate::budget::testing::never;

    const APP: i32 = 42;
    const FOCUSED: Rect = Rect::new(10.0, 20.0, 100.0, 22.0);
    const OTHER: Rect = Rect::new(50.0, 90.0, 80.0, 20.0);

    /// Pictures at moments a test chooses.
    struct Pictures {
        secrets: Secrets,
        start: Instant,
        looker: FakeLooker,
    }

    impl Pictures {
        fn new() -> Pictures {
            Pictures {
                secrets: Secrets::default(),
                start: Instant::now(),
                looker: FakeLooker::default(),
            }
        }

        fn at(&self, seconds: f64) -> Instant {
            self.start + Duration::from_secs_f64(seconds)
        }

        fn take(&mut self, seconds: f64, focus: Focus, app: i32) -> Result<Vec<Rect>, Hold> {
            self.take_old(seconds, seconds, focus, app)
        }

        fn take_old(&mut self, taken: f64, now: f64, focus: Focus, app: i32) -> Result<Vec<Rect>, Hold> {
            let (taken, now) = (self.at(taken), self.at(now));
            self.looker.focus = focus;
            self.secrets.verdict(Scope::App(app), &[], taken, now, &mut self.looker)
        }

        fn of_the_screen(&mut self, seconds: f64, front: i32, windows: &[Window]) -> Result<Vec<Rect>, Hold> {
            let (scope, now) = (Scope::Screen { front: Some(front) }, self.at(seconds));
            self.secrets.verdict(scope, windows, now, now, &mut self.looker)
        }

        fn scanned(&mut self, seconds: f64, app: i32, fields: &[Rect]) {
            self.secrets.learn(found_in_front(app, fields), self.at(seconds));
        }

        fn checked(&mut self, seconds: f64, page: &Handle, found: Page) {
            self.looker.checked(page, found, self.at(seconds));
        }

        fn given_out(&mut self) -> Vec<String> {
            self.looker.given_out()
        }
    }

    fn page(title: &str) -> Handle {
        FakeElement::new("AXWebArea").titled(title)
    }

    fn clean() -> Page {
        Page::Known(vec![])
    }

    #[test]
    fn a_field_that_can_be_read_is_hidden_where_it_is_now_and_a_little_on_the_way_there() {
        let mut pictures = Pictures::new();
        let at = |y: f64| Rect::new(50.0, y, 80.0, 20.0);
        let mut take = |seconds: f64, taken: f64, open: &[Rect]| {
            pictures.looker.open = open.to_vec();
            pictures.take_old(taken, seconds, Focus::Harmless, APP)
        };
        assert_eq!(take(0.0, 0.0, &[at(300.0), OTHER]), Ok(vec![at(300.0), OTHER]));
        let from_there = Rect::new(50.0, 290.0, 80.0, 30.0);
        assert_eq!(take(0.125, 0.0625, &[at(290.0), OTHER]), Ok(vec![from_there, OTHER]));
        // Nothing scrolls all that way in no time.
        assert_eq!(take(0.2, 0.2, &[at(100.0), OTHER]), Ok(vec![at(100.0), OTHER]));
        let a_part = Rect::new(50.0, 100.0, 80.0, 520.0);
        assert_eq!(
            take(0.3125, 0.25, &[at(900.0), OTHER]),
            Ok(vec![Rect::new(50.0, 400.0, 80.0, 520.0), OTHER])
        );
        assert_eq!(take(0.375, 0.3125, &[at(100.0), OTHER]), Ok(vec![a_part, OTHER]));
        let still = take(0.4375, 0.375, &[at(100.0), OTHER]);
        assert_eq!(still, Ok(vec![at(100.0), OTHER]));
        // An older picture shows it where it was.
        assert_eq!(take(0.9, 0.6, &[at(40.0), OTHER]), Err(Hold::FocusUnknown));
        assert_eq!(take(1.0, 0.95, &[at(40.0)]), Ok(vec![at(40.0)]));
    }

    #[test]
    fn the_focused_field_is_hidden_at_once_and_the_others_after_a_scan() {
        let mut pictures = Pictures::new();
        assert_eq!(pictures.take(0.0, Focus::Password(FOCUSED), APP), Ok(vec![FOCUSED]));
        assert_eq!(pictures.take(0.1, Focus::Password(FOCUSED), APP), Ok(vec![FOCUSED]));
        assert_eq!(pictures.given_out(), ["scan 42"], "one at a time");
        pictures.scanned(0.2, APP, &[OTHER]);
        assert_eq!(
            pictures.take(0.3, Focus::Password(FOCUSED), APP),
            Ok(vec![FOCUSED, OTHER])
        );
        assert_eq!(pictures.take(0.4, Focus::Harmless, APP), Ok(vec![OTHER]));
        assert!(pictures.given_out().is_empty());
        assert_eq!(
            pictures.take(0.7, Focus::Harmless, APP),
            Ok(vec![OTHER]),
            "the old ones, until the new scan is done"
        );
        assert_eq!(pictures.given_out(), ["scan 42"]);
    }

    #[test]
    fn the_fields_of_one_app_are_never_those_of_another() {
        let mut pictures = Pictures::new();
        pictures.scanned(0.0, APP, &[OTHER]);
        assert_eq!(pictures.take(0.1, Focus::Harmless, 7), Ok(vec![]));
        assert_eq!(pictures.given_out(), ["scan 7"], "however new the other scan is");
    }

    #[test]
    fn a_form_behind_another_app_is_black_and_no_picture_waits_for_it() {
        const NOTES: i32 = 7;
        let window = |id: u32, pid: i32, area: Rect| Window {
            id,
            pid,
            owner: String::new(),
            layer: 0,
            area,
            alpha: 1.0,
        };
        let form = window(1, APP, Rect::new(0.0, 0.0, 400.0, 300.0));
        let mut pictures = Pictures::new();
        pictures.looker.open = vec![OTHER];
        assert_eq!(pictures.of_the_screen(0.0, APP, from_ref(&form)), Ok(vec![OTHER]));
        assert_eq!(pictures.given_out(), ["scan 42"]);
        pictures.looker.open = vec![];
        let windows = [window(2, NOTES, Rect::new(200.0, 0.0, 200.0, 300.0)), form];
        assert_eq!(
            pictures.of_the_screen(0.1, NOTES, &windows),
            Ok(vec![OTHER, OTHER]),
            "now, and just before"
        );
        assert!(pictures.given_out().is_empty(), "never two at once");
        pictures.scanned(0.2, APP, &[]);
        assert_eq!(pictures.of_the_screen(0.3, NOTES, &windows), Ok(vec![OTHER]));
        assert_eq!(pictures.given_out(), ["scan 7", "scan 42 behind"]);
        pictures.scanned(0.4, NOTES, &[]);
        assert_eq!(pictures.of_the_screen(0.9, NOTES, &windows), Ok(vec![OTHER]));
        assert!(pictures.given_out().is_empty(), "it has not answered yet");
        let now = pictures.at(1.0);
        pictures.secrets.learn(Found::Behind(APP, None), now);
        assert_eq!(
            pictures.of_the_screen(1.1, NOTES, &windows),
            Ok(vec![OTHER]),
            "it hangs"
        );
        assert_eq!(pictures.given_out(), ["scan 7"]);
        pictures.scanned(1.2, NOTES, &[]);
        assert_eq!(pictures.of_the_screen(1.4, NOTES, &windows), Ok(vec![OTHER]));
        assert_eq!(pictures.given_out(), ["scan 42 behind"], "once a second");
        let now = pictures.at(1.5);
        pictures.secrets.learn(Found::Behind(APP, Some(vec![])), now);
        assert_eq!(pictures.of_the_screen(1.6, NOTES, &windows), Ok(vec![]), "it is gone");
    }

    #[test]
    fn a_password_prompt_is_hidden_even_when_no_app_is_in_front() {
        let (mut secrets, mut looker) = (Secrets::default(), FakeLooker::default());
        looker.focus = Focus::Password(FOCUSED);
        let (nobody, now) = (Scope::Screen { front: None }, Instant::now());
        assert_eq!(secrets.verdict(nobody, &[], now, now, &mut looker), Ok(vec![FOCUSED]));
        assert!(looker.given_out().is_empty());
    }

    #[test]
    fn a_page_with_a_password_is_not_seen_while_nobody_knows_which_app_is_in_front() {
        let (mut secrets, mut looker, page) = (Secrets::default(), FakeLooker::default(), page("sign in"));
        looker.focus = Focus::Page(page.clone());
        let (nobody, start) = (Scope::Screen { front: None }, Instant::now());
        for (seconds, found, verdict) in [
            (0, Page::Known(vec![FOCUSED]), Err(Hold::PageUnknown)),
            (1, clean(), Ok(vec![])),
        ] {
            let now = start + Duration::from_secs(seconds);
            let _ = secrets.verdict(nobody, &[], now, now, &mut looker);
            looker.checked(&page, found, now);
            assert_eq!(secrets.verdict(nobody, &[], now, now, &mut looker), verdict);
        }
    }

    #[test]
    fn every_doubt_about_the_keys_holds_and_nothing_else_is_asked() {
        let mut pictures = Pictures::new();
        for hold in [Hold::FocusUnknown, Hold::AppIsBusy, Hold::NoBounds, Hold::NoAccess] {
            assert_eq!(pictures.take(0.0, Focus::Unsure(hold), APP), Err(hold));
        }
        assert_eq!(pictures.take(0.0, Focus::HiddenPage(APP), APP), Err(Hold::PageHidden));
        assert!(pictures.given_out().is_empty());
    }

    /// On a busy Mac an app needs half a second to say what has the keys, and
    /// what had them when the picture was taken is not in its answer.
    #[test]
    fn a_late_answer_counts_when_the_one_from_before_was_the_same() {
        const LATE: Result<Vec<Rect>, Hold> = Err(Hold::FocusUnknown);
        let mut pictures = Pictures::new();
        pictures.looker.took = Duration::from_millis(400);
        assert_eq!(
            pictures.take(0.0, Focus::Harmless, APP),
            LATE,
            "nobody knows what had them"
        );
        assert_eq!(
            pictures.take_old(0.3, 0.5, Focus::Harmless, APP),
            LATE,
            "it is from before"
        );
        assert_eq!(pictures.take(1.0, Focus::Harmless, APP), Ok(vec![]));
        // An app that did not answer at all takes nothing back.
        for hold in [Hold::FocusUnknown, Hold::AppIsBusy] {
            assert_eq!(pictures.take(1.5, Focus::Unsure(hold), APP), Err(hold));
            assert_eq!(pictures.take(2.0, Focus::Harmless, APP), Ok(vec![]), "{hold:?}");
        }

        assert_eq!(pictures.take(2.5, Focus::Password(FOCUSED), APP), LATE);
        assert_eq!(pictures.take(3.0, Focus::Password(FOCUSED), APP), Ok(vec![FOCUSED]));
        assert_eq!(pictures.take(3.5, Focus::Password(OTHER), APP), LATE, "it moved");
        assert_eq!(pictures.take(4.0, Focus::Harmless, APP), LATE, "it had them until now");
        assert_eq!(pictures.take(4.5, Focus::Harmless, APP), Ok(vec![]));
        assert_eq!(
            pictures.take(5.0, Focus::Unsure(Hold::NoBounds), APP),
            Err(Hold::NoBounds)
        );
        assert_eq!(pictures.take(5.5, Focus::Harmless, APP), LATE, "a password had them");
        assert_eq!(
            pictures.take(8.0, Focus::Harmless, APP),
            LATE,
            "nobody asked for too long"
        );
    }

    #[test]
    fn a_picture_that_waited_for_long_needs_an_answer_from_before_it() {
        let mut pictures = Pictures::new();
        assert_eq!(pictures.take_old(0.0, 0.1, Focus::Harmless, APP), Ok(vec![]));
        assert_eq!(
            pictures.take_old(0.2, 0.5, Focus::Password(FOCUSED), APP),
            Err(Hold::FocusUnknown)
        );
        assert_eq!(
            pictures.take_old(0.6, 0.9, Focus::Password(FOCUSED), APP),
            Ok(vec![FOCUSED])
        );
    }

    #[test]
    fn a_page_without_a_password_field_is_like_any_other_place() {
        let (mut pictures, page) = (Pictures::new(), page("mail"));
        pictures.looker.took = Duration::from_millis(400);
        let _ = pictures.take(0.0, Focus::Harmless, APP);
        assert_eq!(pictures.take(0.5, Focus::Harmless, APP), Ok(vec![]));
        let keys = || Focus::Page(page.clone());
        assert_eq!(pictures.take(1.0, keys(), APP), Err(Hold::PageUnknown));
        assert_eq!(
            pictures.take(1.5, Focus::Harmless, APP),
            Err(Hold::FocusUnknown),
            "a password field in it may have had them"
        );
        pictures.checked(1.9, &page, clean());
        assert_eq!(pictures.take(2.0, keys(), APP), Ok(vec![]));
        assert_eq!(pictures.take(2.5, Focus::Harmless, APP), Ok(vec![]));
    }

    #[test]
    fn a_page_holds_until_a_check_says_where_its_password_fields_are() {
        let (mut pictures, page) = (Pictures::new(), page("mail"));
        let keys = || Focus::Page(page.clone());
        assert_eq!(pictures.take(0.0, keys(), APP), Err(Hold::PageUnknown));
        assert_eq!(pictures.given_out(), ["check mail", "scan 42"]);
        assert_eq!(pictures.take(0.1, keys(), APP), Err(Hold::PageUnknown));
        assert!(pictures.given_out().is_empty(), "one check at a time");

        pictures.scanned(0.2, APP, &[OTHER]);
        pictures.checked(0.2, &page, clean());
        assert_eq!(pictures.take(0.3, keys(), APP), Ok(vec![OTHER]));
        assert!(pictures.given_out().is_empty());
        assert_eq!(
            pictures.take(0.7, keys(), APP),
            Ok(vec![OTHER]),
            "it is checked again meanwhile"
        );
        assert_eq!(pictures.given_out(), ["check mail", "scan 42"]);
        assert_eq!(pictures.take(1.1, keys(), APP), Ok(vec![OTHER]));
        assert_eq!(
            pictures.take(1.2, keys(), APP),
            Err(Hold::PageUnknown),
            "that check took too long"
        );
        pictures.checked(1.3, &page, Page::Known(vec![FOCUSED]));
        assert_eq!(pictures.take(1.4, keys(), APP), Ok(vec![FOCUSED, OTHER]));
    }

    /// At a page to sign in nothing has the keys until somebody clicks into a field. Nothing could be seen there, for
    /// as long as it was in front.
    #[test]
    fn a_page_to_sign_in_is_seen_without_its_passwords() {
        let (mut pictures, page) = (Pictures::new(), page("sign in"));
        let keys = || Focus::Page(page.clone());
        assert_eq!(pictures.take(0.0, keys(), APP), Err(Hold::PageUnknown));
        pictures.scanned(0.1, APP, &[]);
        pictures.checked(0.1, &page, Page::Known(vec![FOCUSED, OTHER]));
        for (at, checked) in [(0.2, false), (0.6, true), (1.0, false), (1.2, true)] {
            assert_eq!(pictures.take(at, keys(), APP), Ok(vec![FOCUSED, OTHER]), "{at}");
            if checked {
                pictures.checked(at + 0.05, &page, Page::Known(vec![FOCUSED, OTHER]));
            }
        }
        // Somebody clicks into one of them, and it is asked with each picture where that is.
        assert_eq!(pictures.take(1.4, Focus::Password(OTHER), APP), Ok(vec![OTHER]));
        // The page answers nothing any more.
        assert_eq!(pictures.take(1.8, keys(), APP), Ok(vec![FOCUSED, OTHER]));
        pictures.checked(2.0, &page, Page::Unknown);
        assert_eq!(pictures.take(2.1, keys(), APP), Err(Hold::PageUnknown));
    }

    /// The number of a card can stand on the same page, and only a look through all of it finds that.
    #[test]
    fn whoever_has_a_password_there_is_looked_through_first() {
        let (mut pictures, page) = (Pictures::new(), page("sign in"));
        let keys = || Focus::Page(page.clone());
        assert_eq!(pictures.take(0.0, Focus::Harmless, APP), Ok(vec![]));
        assert_eq!(pictures.given_out(), ["scan 42"]);
        assert_eq!(pictures.take(0.1, keys(), APP), Err(Hold::PageUnknown));
        assert_eq!(pictures.given_out(), ["check sign in"]);
        pictures.checked(0.2, &page, Page::Known(vec![FOCUSED]));
        assert_eq!(pictures.take(0.2, keys(), APP), Err(Hold::PageUnknown));
        // That look began before the page came.
        pictures.scanned(0.3, APP, &[]);
        assert_eq!(pictures.take(0.3, keys(), APP), Err(Hold::PageUnknown));
        assert_eq!(pictures.given_out(), ["scan 42"]);
        let learned = pictures.secrets.learn(found_in_front(APP, &[OTHER]), pictures.at(0.4));
        assert_eq!(learned, Learned::CanLeave);
        assert_eq!(pictures.take(0.4, keys(), APP), Ok(vec![FOCUSED, OTHER]));
    }

    #[test]
    fn every_other_result_of_a_check_holds() {
        for (found, hold) in [(Page::Unknown, Hold::PageUnknown), (Page::TooLarge, Hold::PageTooLarge)] {
            let (mut pictures, page) = (Pictures::new(), page("mail"));
            let _ = pictures.take(0.0, Focus::Page(page.clone()), APP);
            pictures.checked(0.0, &page, found);
            assert_eq!(pictures.take(0.1, Focus::Page(page.clone()), APP), Err(hold));
        }
    }

    #[test]
    fn only_a_page_that_could_be_looked_through_calls_for_a_picture() {
        let page = page("mail");
        for (elements, found, calls) in [(1, clean(), true), (0, Page::TooLarge, false)] {
            let (checked, news) = check(&page, Budget::new(elements, &never));
            assert_eq!((checked, news.is_some()), (found, calls));
        }
    }

    /// On a busy Mac a look at a picture took longer than a check holds, and
    /// nothing could be seen for as long as that Mac was busy.
    #[test]
    fn a_page_is_seen_however_long_a_look_takes() {
        for look in [0.2, 0.6, 1.2, 1.8] {
            let (mut pictures, page) = (Pictures::new(), page("mail"));
            pictures.looker.took = Duration::from_secs_f64(look);
            let left = [0.0, 1.0, 2.0, 3.0, 4.0].map(|nth: f64| {
                let now = 2.0 + nth * look;
                pictures.looker.finds = Some((clean(), pictures.at(now + look + 0.005)));
                // It was taken while the one before it was looked at.
                let taken = now - 0.9 * look;
                pictures.take_old(taken, now, Focus::Page(page.clone()), APP).is_ok()
            });
            assert_eq!(left, [false, false, true, true, true], "{look} s for each");
        }
    }

    /// As with the keys: one answer alone says nothing of the time before it.
    #[test]
    fn a_picture_from_before_a_check_needs_one_from_before_it_too() {
        for (before, check, leaves) in [(Some(1.0), 2.9, true), (Some(1.0), 3.1, false), (None, 2.9, false)] {
            let (mut pictures, page) = (Pictures::new(), page("mail"));
            let keys = || Focus::Page(page.clone());
            if let Some(before) = before {
                pictures.looker.finds = Some((clean(), pictures.at(before)));
                assert_eq!(pictures.take(before, keys(), APP), Ok(vec![]));
            }
            pictures.looker.finds = Some((clean(), pictures.at(check)));
            let left = pictures.take_old(2.5, 2.52, keys(), APP);
            let expected = if leaves { Ok(vec![]) } else { Err(Hold::PageUnknown) };
            assert_eq!(left, expected, "checked at {before:?} and {check}");
            // Nothing was wrong with the keys.
            assert_eq!(pictures.take(check + 0.1, keys(), APP), Ok(vec![]));
        }
    }

    /// Somebody signs in, and the form goes away between the picture and the
    /// check.
    #[test]
    fn what_was_there_at_the_last_check_is_still_in_an_older_picture() {
        let (mut pictures, page) = (Pictures::new(), page("sign in"));
        let keys = || Focus::Page(page.clone());
        pictures.looker.finds = Some((Page::Known(vec![FOCUSED]), pictures.at(0.0)));
        let _ = pictures.take(0.0, keys(), APP);
        pictures.scanned(0.1, APP, &[]);
        assert_eq!(pictures.take(0.2, keys(), APP), Ok(vec![FOCUSED]));
        pictures.looker.finds = Some((clean(), pictures.at(1.6)));
        assert_eq!(pictures.take_old(1.45, 1.5, keys(), APP), Ok(vec![FOCUSED]));
        assert_eq!(pictures.take(1.7, keys(), APP), Ok(vec![]));
    }

    /// Whoever checked it crashed.
    #[test]
    fn a_check_that_never_ends_is_begun_again() {
        let (mut pictures, page) = (Pictures::new(), page("mail"));
        let keys = || Focus::Page(page.clone());
        assert_eq!(pictures.take(0.0, keys(), APP), Err(Hold::PageUnknown));
        pictures.looker = FakeLooker::default();
        assert_eq!(pictures.take(0.1, keys(), APP), Err(Hold::PageUnknown));
        assert_eq!(pictures.given_out(), ["check mail"]);
    }

    #[test]
    fn the_check_of_one_page_says_nothing_of_another() {
        let (mut pictures, mail, bank) = (Pictures::new(), page("mail"), page("bank"));
        let _ = pictures.take(0.0, Focus::Page(mail.clone()), APP);
        pictures.checked(0.1, &mail, clean());
        assert_eq!(
            pictures.take(0.2, Focus::Page(bank.clone()), APP),
            Err(Hold::PageUnknown)
        );
        assert_eq!(pictures.given_out(), ["check mail", "scan 42", "check bank"]);
        assert_eq!(pictures.take(0.3, Focus::Page(mail.clone()), APP), Ok(vec![]));
        pictures.checked(0.3, &bank, clean());
        pictures.checked(0.3, &page("closed"), clean());
        assert_eq!(pictures.secrets.pages.len(), 2);
        let _ = pictures.take(11.0, Focus::Page(mail), APP);
        assert_eq!(
            pictures.secrets.pages.len(),
            1,
            "the other one has not been seen for long"
        );
    }
}
