//! The app and a brain of this program, with a Mac, a model and a user that
//! the tests play.

mod aloud;
mod asked;
mod behind;
mod drawn;
mod held;
mod interrupted;
mod marked;
mod options;
mod spoken;
mod theirs;
mod typed;
mod voice;
mod ways;
mod world;

use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use dardo_app::testing::{FakeMac, FakeSound, LEFT, ends};
use dardo_app::{Brains, Places, Ports, Settings, View, Wish, first_view};
use dardo_eyes::{Seen, Shot, Sight};
use dardo_hands::{Input, To};
use dardo_kernel::Job;
use dardo_kernel::config::Env;
use dardo_picture::Picture;
use dardo_protocol::brain::{Order, OrderLine};
use dardo_stage::testing::Read;
use dardo_stage::{Choices, Scene, Stage, Touch};
use dardo_system::testing::FakeElement;
use dardo_system::{Attribute, Desk as _, Mapping, Point, Rect};
use dardo_update::testing::FakeUpdates;
use dardo_usage::Letterbox;
use dardo_usage::testing::Kept;
use tempfile::TempDir;
use tokio::sync::mpsc::{UnboundedSender, unbounded_channel};
use tokio::sync::watch;
use tokio::time::sleep;

use crate::diary::Diary;

const EDITOR: i32 = 10;
const CHAT: i32 = 11;
const TERMINAL: i32 = 12;
const NOTES: i32 = 13;
const SCREEN: Rect = Rect::new(0.0, 0.0, 400.0, 200.0);
/// The other display, to the right.
const BESIDE: Rect = Rect::new(400.0, 0.0, 400.0, 200.0);

/// Dardo as it runs, and what the user sees of it.
struct App {
    mac: Rc<FakeMac>,
    sound: Rc<FakeSound>,
    updates: Rc<FakeUpdates>,
    wishes: UnboundedSender<Wish>,
    touches: UnboundedSender<Touch>,
    view: watch::Receiver<View>,
    scene: watch::Receiver<Scene>,
    /// There is a tick where the model points in these tests.
    is_ticked: Rc<Cell<bool>>,
    runs: Job<()>,
    /// What the screen shows.
    film: RefCell<Job<()>>,
    home: TempDir,
    env: Env,
    letters: Option<Kept>,
}

/// What is theirs, and stays when Dardo ends.
struct Theirs {
    home: TempDir,
    env: Env,
    /// Where those who make it are told something. `None`: from here nobody can.
    letters: Option<Kept>,
}

impl From<(TempDir, Env)> for Theirs {
    fn from((home, env): (TempDir, Env)) -> Theirs {
        let letters = None;
        Theirs { home, env, letters }
    }
}

impl App {
    /// It is ready, and an editor with this button is in front.
    async fn start(settings: Settings, button: &str, brains: Rc<dyn Brains>, theirs: impl Into<Theirs>) -> App {
        let app = App::begin(Some(settings), button, brains, theirs.into());
        app.until(|view| view.asks).await;
        app.wishes.send(Wish::Agree(true)).unwrap();
        app.until(|view| view.doing.is_some()).await;
        app
    }

    /// The same with what one before it has left in its files: they have agreed. Or it says what stops it.
    async fn again(button: &str, brains: Rc<dyn Brains>, theirs: Theirs) -> App {
        let app = App::begin(None, button, brains, theirs);
        app.until(|view| view.doing.is_some() || view.problem.is_some()).await;
        app
    }

    /// They quit it, and this is what it leaves.
    async fn quits(self) -> Theirs {
        let App {
            wishes,
            runs,
            home,
            env,
            letters,
            ..
        } = self;
        drop(wishes);
        ends(runs).await;
        Theirs { home, env, letters }
    }

    /// `settings`: `None`, those of its file.
    fn begin(settings: Option<Settings>, button: &str, brains: Rc<dyn Brains>, theirs: Theirs) -> App {
        let Theirs { home, env, letters } = theirs;
        let mac = Rc::new(FakeMac::with_two_displays());
        mac.desk.open_app(EDITOR, "Editor", "org.example.editor");
        mac.desk.open_window(1, EDITOR, SCREEN);
        mac.desk.describe(EDITOR, editor(button));
        let (sound, updates) = (Rc::<FakeSound>::default(), Rc::<FakeUpdates>::default());
        let ports = Ports {
            brains,
            mac: mac.clone(),
            sound: sound.clone(),
            updates: updates.clone(),
            diary: Rc::new(Diary::new(diary(&home))),
            letterbox: letters.clone().map(|kept| Rc::new(kept) as Rc<dyn Letterbox>),
            places: Places {
                app: PathBuf::from("/Applications/Dardo.app"),
                folder: home.path().join("app"),
            },
            env: env.clone(),
        };
        let mut first = first_view("1.2.3", &ports.places);
        if let Some(settings) = settings {
            first.settings = Arc::new(settings);
        }
        let (wishes, wished) = unbounded_channel();
        let (touches, touched) = unbounded_channel();
        let (seen, view) = watch::channel(first);
        let (stage, scene) = Stage::new(Choices::default(), now());
        let runs = Job::spawn(dardo_app::run(ports, wished, seen, stage, touched));
        let is_ticked = Rc::<Cell<bool>>::default();
        let screen = Job::spawn(film(mac.clone(), is_ticked.clone()));
        App {
            mac,
            sound,
            updates,
            wishes,
            touches,
            view,
            scene,
            is_ticked,
            runs,
            film: screen.into(),
            home,
            env,
            letters,
        }
    }

    /// However long that takes on a busy Mac. Cargo names a test that waits for
    /// what never comes.
    async fn until(&self, is_so: impl FnMut(&View) -> bool) -> View {
        let mut view = self.view.clone();
        view.wait_for(is_so).await.expect("the app runs").clone()
    }

    async fn is_asked(&self) {
        self.sees(|read| read.asks.is_some()).await;
    }

    /// Something is about to happen by itself.
    async fn is_told(&self) {
        self.sees(|read| read.notice.is_some()).await;
    }

    async fn sees(&self, that: fn(&Read) -> bool) {
        let mut scene = self.scene.clone();
        let that = |scene: &Scene| that(&scene.read(now()));
        // Whoever holds the scene that it finds holds up the stage.
        drop(scene.wait_for(that).await.expect("the app runs"));
    }

    /// An app comes to the front, and what has the keys in it is such an
    /// element.
    fn brings(&self, pid: i32, name: &str, bundle: &str, focused: &str) {
        let desk = &self.mac.desk;
        let focused = Attribute::Element(FakeElement::new(focused).of(pid).titled(name));
        let app = FakeElement::new("AXApplication").of(pid);
        desk.open_app(pid, name, bundle);
        desk.open_window(pid as u32, pid, SCREEN);
        desk.describe(pid, app.with("AXFocusedUIElement", focused));
    }

    /// What it typed, and the keys that it pressed.
    fn keys(&self) -> Vec<String> {
        let sent = self.mac.sent.sent().into_iter();
        let keys = sent.filter_map(|(input, _)| match input {
            Input::Text(text) => Some(text),
            Input::KeyDown(key) => Some(key.into()),
            _ => None,
        });
        keys.collect()
    }

    /// Where it clicked, and what for: `To::Nowhere` in a dry run.
    fn clicks(&self) -> Vec<(Point, To)> {
        let sent = self.mac.sent.sent().into_iter();
        let presses = sent.filter_map(|(input, to)| match input {
            Input::Down { at, .. } => Some((at, to)),
            _ => None,
        });
        presses.collect()
    }
}

/// By the clock of the app, which stands still in some of these tests.
fn now() -> Instant {
    tokio::time::Instant::now().into_std()
}

/// The lines that ran.
fn done(order: &Order) -> Vec<&str> {
    let ran = order.did.iter().filter(|did| did.how == OrderLine::OK);
    ran.map(|did| &*did.line).collect()
}

fn diary(home: &TempDir) -> PathBuf {
    home.path().join("app/diary.txt")
}

/// An editor whose only button says this.
fn editor(button: &str) -> Arc<FakeElement> {
    let element = |role| FakeElement::new(role).of(EDITOR);
    let area = Rect::new(40.0, 30.0, 80.0, 20.0);
    let button = element("AXButton").titled(button).placed(area).doing(&["AXPress"]);
    let window = element("AXWindow").placed(SCREEN).around(&[button]);
    element("AXApplication").with("AXWindows", Attribute::Elements(vec![window]))
}

/// The windows of the editor, half as large, and never the same twice in a row:
/// as with a clock in a corner. Where the model clicks nothing changes, until
/// they tick something there.
async fn film(mac: Rc<FakeMac>, is_ticked: Rc<Cell<bool>>) {
    let pictures = [false, true].map(|is_ticked| {
        [90, 200].map(|clock| {
            let mut picture = Picture {
                width: 200,
                height: 100,
                rgb: vec![90; 200 * 100 * 3],
            };
            picture.rgb[90 * 200 * 3..].fill(clock);
            if is_ticked {
                (16..24).for_each(|y| picture.rgb[(y * 200 + 36) * 3..][..8 * 3].fill(250));
            }
            picture.to_jpeg(80)
        })
    });
    let mut clocks = [0, 1].into_iter().cycle();
    let next = || {
        let clock = clocks.next().expect("it goes on");
        (pictures[usize::from(is_ticked.get())][clock].clone(), None)
    };
    shows(mac, (200, 100), next).await;
}

/// Pictures of this size, one after another, and what is another in each of them.
async fn shows(mac: Rc<FakeMac>, size: (u32, u32), mut next: impl FnMut() -> (Vec<u8>, Option<[i64; 4]>)) {
    let mapping = |display| Mapping {
        width: size.0,
        height: size.1,
        display,
        area: if display == LEFT { SCREEN } else { BESIDE },
    };
    let found = |app: &str| {
        let is_it = |one: &dardo_system::App| one.name == app || one.pid.to_string() == app;
        mac.desk.apps().into_iter().find(is_it).expect("an app that runs")
    };
    let mut watches = 0;
    loop {
        let (jpeg, changed) = next();
        let looks_at = mac.looks_at();
        let (app, display) = match &looks_at {
            Some(Sight::App(app)) => (Some(found(app)), LEFT),
            Some(Sight::Screen(Some(display))) => (None, *display),
            _ => (None, LEFT),
        };
        let windows = app.as_ref().map(|_| 1);
        if mac.looked() > watches {
            watches = mac.looked();
            if let Some(app) = app.clone() {
                let process = mac.desk.process(app.pid).unwrap();
                mac.see(Seen::Bound(app, process));
            }
        }
        // The eyes say nothing when the last window of an app closes.
        let shows = |app: &dardo_system::App| mac.desk.windows().iter().any(|window| window.pid == app.pid);
        if looks_at.is_some() && app.as_ref().is_none_or(shows) {
            mac.see(Seen::Shot(Shot {
                jpeg,
                mapping: mapping(display),
                windows,
                changed,
                captured: now(),
            }));
        }
        sleep(Duration::from_millis(20)).await;
    }
}
