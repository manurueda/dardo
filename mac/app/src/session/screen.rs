//! What the brain sees of the screen: the pictures, and in the only app it
//! works in the elements that are on them.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use dardo_eyes::{Hold, Row, Scope, Shot, search, table, under, under_with_link};
use dardo_hands::Target;
use dardo_kernel::job::off_thread;
use dardo_kernel::wire::Wire;
use dardo_lines::Tables;
use dardo_protocol::brain::{AxElement, Unseen};
use dardo_protocol::ev;
use dardo_system::{Answer, App, Desk, Mapping, Point, Process, Window};
use tokio::sync::watch;
use tokio::time::{Instant, timeout, timeout_at};

use super::frames::Frames;

/// From one list to the next while pictures keep coming: an app that moves
/// has enough to do without being asked for all it shows.
const PAUSE: Duration = Duration::from_millis(250);
/// After this without a newer one, a picture shows how things stay.
const RESTS: Duration = Duration::from_millis(50);
/// Lists that are kept for the lines about them.
const TABLES: usize = 32;
/// In points. Apps keep smaller windows that nobody works in.
const SMALLEST: f64 = 40.0;

pub struct Screen {
    wire: Rc<Wire>,
    desk: Arc<dyn Desk>,
    pub frames: RefCell<Frames>,
    pub tables: RefCell<Tables<Row>>,
    /// The process of the only app, once its windows are in the pictures.
    pub shared: Cell<Option<Process>>,
    pub shows: RefCell<Shows>,
    /// The window that was in front at the last look, or 0. `None`: no line has done anything since they asked.
    front: Cell<Option<u32>>,
    /// `None`: no line has gone to an app behind the others.
    follows: RefCell<Option<Followed>>,
    /// Why no picture leaves.
    pub hides: Cell<Option<Hold>>,
    /// The last picture, as a JPEG.
    pub last: RefCell<Vec<u8>>,
    newest: watch::Sender<Option<Shown>>,
}

/// What the pictures are to be of.
#[derive(Debug, Clone, Default, PartialEq)]
pub enum Shows {
    /// Whatever comes.
    #[default]
    Any,
    /// The screen again. Which display that is, whoever turns the eyes says then.
    Screen,
    Display(u32),
    /// The windows of this process alone: Dardo works in it, and those of the user lie over it. How the hands know it
    /// is there once the eyes have found it.
    Behind(i32, Option<Target>),
}

/// An app that lines have gone to while nothing comes to the front, and what the brain sees of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Followed {
    pub app: Process,
    /// As it was when it still ran.
    pub name: String,
    /// `None`: the newest picture shows it.
    pub unseen: Option<Unseen>,
    /// One that they could work in, on this desktop.
    had_a_window: bool,
    /// The last line that says where it goes had a place in a picture of the screen. What the app has there can be no
    /// such window, as the menu of an icon.
    is_on_screen: bool,
    /// The eyes find no window of it, whatever macOS lists.
    is_lost: bool,
}

impl Followed {
    pub fn new(app: Process) -> Followed {
        Followed {
            app,
            name: String::new(),
            unseen: None,
            had_a_window: false,
            is_on_screen: false,
            is_lost: false,
        }
    }
}

/// How an app lies on the desktop of the user.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lies {
    app: Process,
    name: Option<String>,
    is_front: bool,
    /// Whether they do not have the front one of its windows before them, and on which display that is. `None`: it has none
    /// that they could work in.
    window: Option<(bool, u32)>,
}

#[derive(Clone, Copy)]
struct Shown {
    number: u32,
    picture: Mapping,
    at: Instant,
}

impl Screen {
    pub fn new(wire: Rc<Wire>, desk: Arc<dyn Desk>) -> Screen {
        Screen {
            wire,
            desk,
            frames: RefCell::default(),
            tables: RefCell::new(Tables::new('e', TABLES, |row| &row.info)),
            shared: Cell::default(),
            shows: RefCell::default(),
            front: Cell::default(),
            follows: RefCell::default(),
            hides: Cell::default(),
            last: RefCell::default(),
            newest: watch::Sender::new(None),
        }
    }

    /// What is typed now is for nobody to see.
    pub fn hides_typing(&self) -> bool {
        self.hides.get().is_some() || self.desk.types_in_secret()
    }

    /// It was on its way when the eyes went elsewhere, and shows nothing of what is there.
    pub fn is_from_before(&self, shot: &Shot) -> bool {
        let is_of_an_app = shot.windows.is_some();
        match &*self.shows.borrow() {
            Shows::Any => false,
            Shows::Screen => is_of_an_app,
            Shows::Display(display) => is_of_an_app || *display != shot.mapping.display,
            Shows::Behind(_, found) => !is_of_an_app || found.is_none(),
        }
    }

    /// The eyes have found the app, and the pictures from now on show its windows.
    pub fn finds(&self, app: App, process: Process) {
        match &mut *self.shows.borrow_mut() {
            Shows::Any => self.shared.set(Some(process)),
            Shows::Behind(pid, found) if *pid == process.pid => {
                *found = Some(Target {
                    name: app.name,
                    shared: Some(process),
                });
            }
            // They have gone elsewhere since.
            Shows::Behind(..) | Shows::Screen | Shows::Display(_) => {}
        }
    }

    /// The pictures are of an app that the user's windows cover.
    pub fn is_behind(&self) -> bool {
        matches!(*self.shows.borrow(), Shows::Behind(..))
    }

    pub async fn lies(&self, app: Process) -> Lies {
        let desk = self.desk.clone();
        off_thread(move || Lies {
            app,
            name: desk.running(app.pid).map(|app| app.name),
            is_front: desk.front().is_some_and(|front| front.pid == app.pid),
            window: window_of(&*desk, app.pid),
        })
        .await
    }

    /// Lines go to that app while nothing comes to the front, so the pictures go where they show all of it. The answer
    /// is where the eyes have to turn. `None`: they stay.
    pub fn follow(&self, lies: Lies) -> Option<Shows> {
        let mut now = self.followed(lies.app);
        now.name = lies.name.unwrap_or(now.name);
        let (was_behind, was_of_it) = match *self.shows.borrow() {
            Shows::Behind(pid, _) => (true, pid == lies.app.pid),
            _ => (false, false),
        };
        let goes = match lies.window {
            // They stay with it: what covers it comes and goes.
            Some(_) if was_of_it => None,
            Some((true, _)) if now.is_lost => was_behind.then_some(Shows::Screen),
            Some((true, _)) => Some(Shows::Behind(lies.app.pid, None)),
            Some((false, display)) => {
                let is_there = !was_behind && self.display().is_none_or(|shown| shown == display);
                (!is_there).then_some(Shows::Display(display))
            }
            // The eyes say nothing when its last window closes, and no picture comes any more.
            None => was_behind.then_some(Shows::Screen),
        };
        if let Some(goes) = &goes {
            self.shows.replace(goes.clone());
        }
        now.is_on_screen &= !matches!(goes, Some(Shows::Behind(..)));
        now.unseen = match lies.window {
            Some((is_covered, _)) if self.is_there() && !(is_covered && now.is_lost) => None,
            Some(_) => Some(Unseen::NoFrame),
            None if was_of_it || now.unseen == Some(Unseen::Gone) => Some(Unseen::Gone),
            // They see it there, or that it shows nothing.
            None if lies.is_front || now.is_on_screen => None,
            None if now.had_a_window => Some(Unseen::Gone),
            None => Some(Unseen::NoWindow),
        };
        now.had_a_window |= lies.window.is_some();
        self.follows.replace(Some(now));
        goes
    }

    /// Dardo works in no app behind the others any more. Whether the eyes have to turn to the screen again.
    pub fn let_go(&self) -> bool {
        self.follows.take();
        let was_behind = self.is_behind();
        if was_behind {
            self.shows.replace(Shows::Screen);
        }
        was_behind
    }

    /// The eyes find no window of the app behind the others. The answer is that of [`Self::let_go`].
    pub fn loses_it(&self) -> bool {
        let was_behind = self.is_behind();
        if was_behind {
            self.shows.replace(Shows::Screen);
            if let Some(it) = &mut *self.follows.borrow_mut() {
                it.is_lost = true;
            }
        }
        was_behind
    }

    /// A line has said that it goes to this app: by its name, or `on_screen` by a place in a picture of that.
    pub fn went_to(&self, app: Process, on_screen: bool) {
        self.follows.replace(Some(Followed {
            is_on_screen: on_screen,
            is_lost: false,
            ..self.followed(app)
        }));
    }

    /// The app that the last line went to, if nothing comes to the front.
    pub fn follows(&self) -> Option<Followed> {
        self.follows.borrow().clone()
    }

    fn followed(&self, app: Process) -> Followed {
        let known = self.follows().filter(|it| it.app == app);
        known.unwrap_or_else(|| Followed::new(app))
    }

    /// Nothing is pressed in a picture of the user's own windows while there is none of the app that it works in.
    pub fn is_blind(&self) -> bool {
        self.follows.borrow().as_ref().is_some_and(|it| it.unseen.is_some())
    }

    /// What is there is of the app that it works in, though that shows no window: its icon in the menu bar, or a panel
    /// that floats over all others.
    pub async fn is_its_own(&self, place: Option<Point>) -> bool {
        let Some((it, place)) = self.follows().zip(place) else {
            return false;
        };
        let desk = self.desk.clone();
        off_thread(move || desk.app_at(place) == Some(it.app.pid)).await
    }

    /// A picture comes that is not from before. Whether it is the first one of where they went.
    pub fn has_come(&self) -> bool {
        let mut follows = self.follows.borrow_mut();
        let waits = follows
            .as_mut()
            .filter(|it| it.unseen == Some(Unseen::NoFrame) && !it.is_lost);
        waits.and_then(|it| it.unseen.take()).is_some()
    }

    /// The picture of that number, or the last one, is of an app that the user's windows cover.
    pub fn was_behind(&self, picture: Option<u32>) -> bool {
        self.frames.borrow().behind(picture).is_some()
    }

    /// The display that the pictures are to be of, or that they were of last.
    fn display(&self) -> Option<u32> {
        match *self.shows.borrow() {
            Shows::Display(display) => Some(display),
            _ => self.frames.borrow().mapping(None).map(|picture| picture.display),
        }
    }

    /// The brain has a picture of where they went, or it takes longer than this. None comes while nothing may leave.
    pub async fn comes(&self, within: Duration) {
        let is_there = |_: &_| self.hides.get().is_some() || self.is_there();
        let _ = timeout(within, self.newest.subscribe().wait_for(is_there)).await;
    }

    /// The last picture is of what they are to show now, and not of what they showed before.
    fn is_there(&self) -> bool {
        let frames = self.frames.borrow();
        let Some(last) = frames.mapping(None) else { return true };
        let app = frames.behind(None).and_then(|app| app.shared).map(|app| app.pid);
        match *self.shows.borrow() {
            Shows::Any => true,
            Shows::Screen => app.is_none(),
            Shows::Display(display) => app.is_none() && last.display == display,
            Shows::Behind(pid, _) => app == Some(pid),
        }
    }

    /// They ask for something. The pictures stay with what they look at until a line brings something else up.
    pub fn they_ask(&self) {
        self.front.set(None);
    }

    /// A line is about to do something. Only what comes up from now on was brought up by it.
    pub async fn remembers_front(&self) {
        if self.front.get().is_some() {
            return;
        }
        let desk = self.desk.clone();
        let front = off_thread(move || {
            // With one display nobody has to look.
            let has_others = desk.displays().len() > 1;
            has_others.then(|| desk.window_in_front().map_or(0, |window| window.id))
        });
        self.front.set(front.await);
    }

    /// The display where something has come up since the last look, when the pictures are of another one. `uses_it`: a
    /// line has used what was in front before, so they have to be of that.
    pub async fn elsewhere(&self, uses_it: bool) -> Option<u32> {
        let shown = self.display()?;
        let (desk, before) = (self.desk.clone(), self.front.get());
        let found = off_thread(move || {
            let displays = desk.displays();
            // None come any more of a display that is gone.
            let is_gone = displays.iter().all(|display| display.id != shown);
            if !is_gone && (displays.len() < 2 || !uses_it && before.is_none()) {
                return None;
            }
            let Some(window) = desk.window_in_front() else {
                return Some((before.unwrap_or(0), None));
            };
            let goes = is_gone || uses_it || before != Some(window.id);
            let there = goes.then(|| desk.display_at(window.area.center())).flatten();
            Some((window.id, there.map(|display| display.id)))
        });
        let (window, there) = found.await?;
        // They can have gone on talking while the line ran, so that nobody knew of it any more.
        if uses_it || self.front.get().is_some() {
            self.front.set(Some(window));
        }
        there.filter(|there| *there != shown)
    }

    pub fn show(&self, shot: Shot) {
        let behind = match &*self.shows.borrow() {
            Shows::Behind(_, found) => found.clone(),
            _ => None,
        };
        let (number, details) = self.frames.borrow_mut().add(&shot, behind, self.wire.clock);
        // The brain finds the picture by its number, so that comes first.
        self.wire.show(number, &shot.jpeg);
        self.wire.tell(ev::FRAME_META, &details);
        self.newest.send_replace(Some(Shown {
            number,
            picture: shot.mapping,
            at: Instant::now(),
        }));
        self.last.replace(shot.jpeg);
    }

    /// Lists the elements of the only app for each picture. Those that a newer
    /// one follows soon have no list.
    pub async fn list(&self) {
        let mut newest = self.newest.subscribe();
        // The first one may be there already.
        newest.mark_changed();
        let mut opens = Instant::now();
        while newest.changed().await.is_ok() {
            let shown = rested(&mut newest, opens).await;
            opens = Instant::now() + PAUSE;
            let Some((Shown { number, picture, .. }, app)) = shown.zip(self.shared.get()) else {
                continue;
            };
            let desk = self.desk.clone();
            let table = off_thread(move || table(&*desk, app.pid, picture)).await;
            if self.hides.get().is_none() {
                let size = [picture.width, picture.height];
                let news = self.tables.borrow_mut().add(table.rows, table.cut, number, size);
                self.wire.tell(ev::AX_ELEMENTS, &news);
            }
        }
    }

    /// Everything accessibility lists there now, or `only_front`, if the brain may
    /// see it, and whether there may be more than that.
    pub async fn search(&self, scope: Scope, only_front: bool) -> (Vec<AxElement>, bool) {
        let nothing = (vec![], true);
        let picture = self.frames.borrow().mapping(None);
        let Some(picture) = picture.filter(|_| self.hides.get().is_none()) else {
            return nothing;
        };
        let desk = self.desk.clone();
        let found = off_thread(move || search(&*desk, scope, picture, only_front)).await;
        match self.hides.get() {
            None => found,
            Some(_) => nothing,
        }
    }

    /// What a click there would press, if the brain may see it. `leads`: of a link also
    /// where it leads and which page it is on. An error: its app has not said, and it may
    /// be anything. While something is hidden no line goes by a place.
    pub async fn under(&self, scope: Scope, place: Point, picture: Mapping, leads: bool) -> Answer<AxElement> {
        let desk = self.desk.clone();
        let found = off_thread(move || match leads {
            true => under_with_link(&*desk, scope, place, picture),
            false => under(&*desk, scope, place, picture),
        })
        .await;
        match self.hides.get() {
            None => found,
            Some(_) => Ok(None),
        }
    }
}

/// Whether the user does not have the front window of this app before them, since one of another app lies over it or it is
/// on another display than their pointer, and on which display it is. `None`: it has none that anybody could see.
fn window_of(desk: &dyn Desk, app: i32) -> Option<(bool, u32)> {
    let is_to_see = |window: &Window| window.is_ordinary() && window.area.w.min(window.area.h) >= SMALLEST;
    let windows: Vec<_> = desk.windows().into_iter().filter(is_to_see).collect();
    let at = windows.iter().position(|window| window.pid == app)?;
    let area = windows[at].area;
    let display = desk.display_at(area.center())?.id;
    let is_covered = windows[..at].iter().any(|other| other.area.common(area).is_some());
    let is_elsewhere = desk
        .display_at(desk.pointer())
        .is_some_and(|theirs| theirs.id != display);
    Some((is_covered || is_elsewhere, display))
}

/// The newest picture as soon as no other follows, and at the latest then.
async fn rested(newest: &mut watch::Receiver<Option<Shown>>, latest: Instant) -> Option<Shown> {
    loop {
        let shown = *newest.borrow_and_update();
        let rests = shown.map_or(latest, |shown| latest.min(shown.at + RESTS));
        let Ok(Ok(())) = timeout_at(rests, newest.changed()).await else {
            return shown;
        };
    }
}

#[cfg(test)]
mod tests {
    use dardo_kernel::connection::Message;
    use dardo_protocol::brain::{ClientEvent, Incoming};
    use dardo_system::Rect;
    use dardo_system::testing::{FakeDesk, FakeElement};
    use futures_util::future::join3;
    use tokio::sync::mpsc::unbounded_channel;
    use tokio::time::sleep_until;

    use super::*;

    const EDITOR: i32 = 10;

    /// Pictures come at these times, numbered from 1. When which of them got a
    /// list.
    async fn lists(times: impl IntoIterator<Item = u64>) -> Vec<(u128, u64)> {
        let desk = Arc::new(FakeDesk::new());
        desk.describe(EDITOR, FakeElement::new("AXApplication").of(EDITOR));
        let (told, mut heard) = unbounded_channel();
        let screen = Screen::new(Rc::new(Wire::new(told)), desk);
        screen.shared.set(Some(Process {
            pid: EDITOR,
            started: 1,
        }));
        let shot = || Shot {
            jpeg: vec![],
            mapping: Mapping {
                width: 200,
                height: 100,
                display: 1,
                area: Rect::new(0.0, 0.0, 400.0, 200.0),
            },
            windows: None,
            changed: Some([0, 0, 200, 100]),
            captured: std::time::Instant::now(),
        };
        let start = Instant::now();
        let shows = async {
            for time in times {
                sleep_until(start + Duration::from_millis(time)).await;
                screen.show(shot());
            }
        };
        let mut lists = Vec::new();
        let hears = async {
            while let Some(message) = heard.recv().await {
                let Message::Text(text) = message else { continue };
                if let ClientEvent::AxElements(list) = Incoming::parse(&text).unwrap().event {
                    lists.push((start.elapsed().as_millis(), list.frame_seq));
                }
            }
        };
        let all = join3(shows, screen.list(), hears);
        assert!(timeout(Duration::from_secs(60), all).await.is_err(), "it goes on");
        lists
    }

    #[tokio::test(flavor = "local", start_paused = true)]
    async fn what_moves_is_listed_now_and_then_and_right_away_once_it_rests() {
        let thirty_a_second = (0..24).map(|n| n * 33);
        let expected = [(0, 1), (250, 8), (500, 16), (750, 23), (809, 24)];
        assert_eq!(lists(thirty_a_second).await, expected);
    }

    #[tokio::test(flavor = "local", start_paused = true)]
    async fn a_picture_that_comes_alone_is_listed_at_once() {
        assert_eq!(lists([0, 300, 1300]).await, [(0, 1), (300, 2), (1300, 3)]);
    }
}
