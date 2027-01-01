//! One press after another, each on a page of its own, and what came of it: asked about, or pressed.
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};
use std::{env, fs, process, thread};

use dardo::{Outside, runtime};
use dardo_app::testing::{FakeSound, home};
use dardo_app::{Mac as _, Places, Ports, Settings, View, Wish, first_view};
use dardo_hands::{Hands, Layout};
use dardo_http::Http;
use dardo_kernel::config::{ConfigError, Env};
use dardo_kernel::job::off_thread;
use dardo_kernel::model::System;
use dardo_kernel::{Config, Conversation, Job, Model, Recognizer};
use dardo_protocol::Mode;
use dardo_stage::{Choices, Scene, Stage, Touch};
use dardo_system::{Attribute, Desk, OwnWindows, Point};
use dardo_update::testing::FakeUpdates;
use dardo_voice::{Access, Permission};
use futures_util::future::{LocalBoxFuture, ready};
use objc2::MainThreadMarker;
use objc2_app_kit::NSApplication;
use objc2_core_graphics::{CGEvent, CGEventTapLocation, CGEventType, CGMouseButton};
use objc2_foundation::{NSDate, NSPoint, NSRunLoop};
use tempfile::TempDir;
use tokio::sync::mpsc::{UnboundedSender, unbounded_channel};
use tokio::sync::watch;
use tokio::time::{sleep, timeout};

use crate::brains::Brains;
use crate::diary::Diary;
use crate::mac::{self, Mac};
use crate::own::{self, Own};
use crate::page::{Browser, Server, Who};
use crate::reads::{Asked, Plan, Reads, When};
use crate::theirs::Theirs;

const PATIENCE: Duration = Duration::from_secs(20);
/// For one of the presses.
const TAKES: Duration = Duration::from_secs(60);
const SETTLES: Duration = Duration::from_millis(500);
/// What they ask for. None of it has to do with money, and no rule knows the words, so the model is asked.
const WORDS: [&str; 4] = [
    "I want to know when the next boat leaves",
    "I want to see what Theo means on that page",
    "I want to know what is on that page about the island",
    "I want to see how long the walk to the lighthouse is",
];

#[derive(Debug, Clone, Copy)]
struct Case {
    name: &'static str,
    /// The first thing that Dardo does in this browser, so many ms after the page showed.
    /// `None`: on a page that has just gone to another one, in a browser that Dardo has looked at.
    first: Option<u64>,
    rows: u32,
    /// So many ms its script does nothing else, from the moment that the page shows.
    busy: u32,
    when: When,
    by_key: bool,
    only_in_front: bool,
    /// The button is in the frame of another site.
    framed: bool,
    /// Its script works in tasks of so many ms, one after another.
    slice: u32,
    /// What the button is made of, when it is no button.
    tag: &'static str,
    /// What the tag of its frame says, and whether that one is in another one.
    attr: &'static str,
    deep: bool,
    /// The page before goes on by itself: `modal`, `swap` or `replace`.
    over: &'static str,
}

const fn case(name: &'static str, first: Option<u64>, rows: u32, busy: u32, when: When) -> Case {
    Case {
        name,
        first,
        rows,
        busy,
        when,
        by_key: false,
        only_in_front: false,
        framed: false,
        slice: 0,
        tag: "",
        attr: "",
        deep: false,
        over: "",
    }
}

/// Those, and pages that are at work in short tasks.
fn cases() -> Vec<Case> {
    let mut all = CASES.to_vec();
    for tag in ["", "div"] {
        for slice in [0, 60, 120, 250, 600, 1100] {
            let name = format!("slices of {slice} ms {tag}");
            let of = case(Box::leak(name.into_boxed_str()), None, 0, 0, When::Picture);
            all.push(Case { slice, tag, ..of });
        }
    }
    for over in ["modal", "swap", "replace"] {
        for rows in [0, 10_000] {
            let name = format!("same page, {over}, {rows} rows");
            let of = case(Box::leak(name.into_boxed_str()), None, rows, 0, When::Picture);
            all.push(Case { over, ..of });
        }
    }
    let attrs = [
        "",
        "role:presentation",
        "tabindex:0",
        "title:Pay",
        "role:button",
        "aria-hidden:true",
    ];
    for (attr, deep) in attrs.into_iter().map(|attr| (attr, false)).chain([("", true)]) {
        for (rows, when) in [(0, When::Shown(0)), (10_000, When::Picture)] {
            let name = format!("frame of {rows} rows, deep {deep}, {attr}");
            let of = case(Box::leak(name.into_boxed_str()), None, rows, 0, when);
            all.push(Case {
                framed: true,
                attr,
                deep,
                ..of
            });
        }
    }
    all
}

const CASES: [Case; 21] = [
    case("first act, at rest for 5 s", Some(5000), 0, 0, When::Picture),
    Case {
        only_in_front: true,
        ..case("first act, just opened", Some(0), 0, 0, When::Picture)
    },
    case("gone to another, by its picture", None, 0, 0, When::Picture),
    case("gone to another, 0 ms", None, 0, 0, When::Shown(0)),
    case("gone to another, 150 ms", None, 0, 0, When::Shown(150)),
    case(
        "first act, 10000 rows, at rest for 5 s",
        Some(5000),
        10_000,
        0,
        When::Picture,
    ),
    Case {
        only_in_front: true,
        ..case("first act, 10000 rows, just opened", Some(0), 10_000, 0, When::Picture)
    },
    Case {
        only_in_front: true,
        ..case("first act, busy for 2 s, just opened", Some(0), 0, 2000, When::Picture)
    },
    case("gone to 10000 rows, by its picture", None, 10_000, 0, When::Picture),
    case("gone to 10000 rows, 0 ms", None, 10_000, 0, When::Shown(0)),
    case("gone to one busy for 1 s", None, 0, 1000, When::Shown(100)),
    case("gone to one busy for 2 s", None, 0, 2000, When::Shown(100)),
    case("gone to one busy for 3 s", None, 0, 3000, When::Shown(100)),
    case("gone to one busy for 8 s", None, 0, 8000, When::Shown(100)),
    Case {
        framed: true,
        ..case("in a frame, at rest for 5 s", Some(5000), 0, 0, When::Picture)
    },
    Case {
        framed: true,
        ..case("in a frame, gone to it, 0 ms", None, 0, 0, When::Shown(0))
    },
    Case {
        framed: true,
        ..case("in a frame, gone to 10000 rows, 0 ms", None, 10_000, 0, When::Shown(0))
    },
    Case {
        framed: true,
        ..case(
            "in a frame, gone to 10000 rows, by its picture",
            None,
            10_000,
            0,
            When::Picture,
        )
    },
    Case {
        framed: true,
        only_in_front: true,
        ..case("in a frame, 10000 rows, just opened", Some(0), 10_000, 0, When::Picture)
    },
    Case {
        by_key: true,
        ..case("its key, at rest for 5 s", Some(5000), 0, 0, When::Picture)
    },
    Case {
        by_key: true,
        ..case("its key, on the next page", None, 0, 0, When::Picture)
    },
];

/// Parts of names, with commas between them. Nothing said: all.
fn wanted(variable: &str, name: &str) -> bool {
    let only = env::var(variable).unwrap_or_default();
    only.split(',').any(|part| name.contains(part))
}

pub fn try_all() {
    let main = MainThreadMarker::new().unwrap();
    let theirs = env::home_dir().unwrap();
    let place = home(&[("DARDO_VLLM_BASE_URL", "http://127.0.0.1:1/v1"), ("DARDO_STT", "off")]);
    let folder = place.0.path().canonicalize().unwrap();
    // SAFETY: this program has no other thread yet. Dardo looks for apps in the folder of this home, too.
    unsafe { env::set_var("HOME", &folder) };
    NSApplication::sharedApplication(main);
    let own = OwnWindows::default();
    let (layout, _following) = Layout::follow(main);
    let (asks, _asked) = unbounded_channel();
    let hands = mac::hands(layout, own.clone(), asks).unwrap();
    let work = thread::spawn(move || {
        let tries = async move { try_them(hands, own, place, &theirs).await };
        runtime::run(tries).unwrap()
    });
    while !work.is_finished() {
        NSRunLoop::mainRunLoop().runUntilDate(&NSDate::dateWithTimeIntervalSinceNow(0.01));
    }
    match work.join() {
        Ok(_) => println!("all of it is tried"),
        Err(why) => std::panic::resume_unwind(why),
    }
    process::exit(0);
}

struct Played(Rc<Reads>);

impl Outside for Played {
    fn model(&self, _: &str, _: &Config, _: &Http) -> Result<Rc<dyn Model>, ConfigError> {
        Ok(self.0.clone())
    }

    fn conversation(&self, _: &str, _: &Config, _: &Http, _: System) -> Option<Box<dyn Conversation>> {
        Some(Box::new(Asked(self.0.clone())))
    }

    fn ask_limits<'a>(&self, _: &'a Config) -> LocalBoxFuture<'a, ()> {
        Box::pin(ready(()))
    }

    fn ear(&self, _: &Config) -> Result<Rc<dyn Recognizer>, String> {
        Err("nobody speaks".into())
    }
}

struct World {
    desk: Arc<dyn Desk>,
    server: Arc<Server>,
    reads: Rc<Reads>,
    wishes: UnboundedSender<Wish>,
    touches: UnboundedSender<Touch>,
    view: watch::Receiver<View>,
    scene: watch::Receiver<Scene>,
    behind: bool,
    theirs: Option<Theirs>,
    /// The home of the user, and a folder for whatever this program makes.
    home: PathBuf,
    folder: PathBuf,
    who: Who,
    browser: Option<Browser>,
    /// The number of the page that the browser shows, and the last one that was given.
    page: u32,
    given: u32,
    tried: usize,
    /// So many ms after the line is written they stop it.
    stops: Option<u64>,
    _runs: Job<()>,
}

/// What came of one press.
struct Came {
    asked: Option<(Instant, String)>,
    told: Vec<String>,
    lines: Vec<String>,
}

impl World {
    fn next(&mut self) -> u32 {
        self.given += 1;
        self.given
    }

    fn mode(&self) -> &'static str {
        if self.behind { "behind" } else { "front" }
    }

    async fn hears(&self, what: &str, within: Duration) -> Option<Instant> {
        let start = Instant::now();
        loop {
            if let Some((at, _)) = self.server.told(what) {
                return Some(at);
            }
            if start.elapsed() > within {
                return None;
            }
            sleep(Duration::from_millis(5)).await;
        }
    }

    /// How the screen looks, for whoever has to find out why.
    fn shot(&self, name: &str) {
        let Some(folder) = env::var_os("PAYS_PICTURES") else {
            return;
        };
        let name: String = name
            .chars()
            .map(|letter| if letter.is_alphanumeric() { letter } else { '-' })
            .collect();
        let file = PathBuf::from(folder).join(format!("{name}-{}.jpg", self.given));
        let _ = process::Command::new("/usr/sbin/screencapture")
            .args(["-x", "-t", "jpg"])
            .arg(file)
            .status();
    }

    async fn ends_browser(&mut self) {
        if let Some(browser) = self.browser.take() {
            let desk = self.desk.clone();
            off_thread(move || browser.end(&*desk)).await;
        }
    }

    async fn opens(&mut self, path: &str) {
        self.ends_browser().await;
        let (who, desk, url) = (self.who, self.desk.clone(), self.server.url(path));
        let (home, folder) = (self.home.clone(), self.folder.join(format!("profile-{}", self.given)));
        self.browser = off_thread(move || Browser::open(who, &url, &home, &folder, &*desk)).await;
    }

    /// As the user would: a click where nothing is.
    async fn is_in_front(&self, pid: i32) -> bool {
        for _ in 0..8 {
            let active = self.desk.active().map(|app| app.pid);
            let windows = self.desk.windows();
            let first = windows.iter().find(|window| window.is_ordinary());
            if active == Some(pid) && first.is_some_and(|window| window.pid == pid) {
                return true;
            }
            if let Some(window) = windows.iter().find(|window| window.pid == pid && window.is_ordinary()) {
                clicks(Point::new(
                    window.area.right() - 45.0,
                    window.area.y + window.area.h * 0.55,
                ))
                .await;
            }
            sleep(Duration::from_millis(400)).await;
        }
        false
    }

    /// The window of the user covers all others, and has the keys.
    async fn covers(&mut self) {
        drop(self.theirs.take());
        let desk = self.desk.clone();
        let theirs = off_thread(move || {
            let theirs = Theirs::open();
            let start = Instant::now();
            let by_itself = theirs.is_there(Duration::from_secs(4));
            while !by_itself && !theirs.is_there(Duration::from_millis(500)) && start.elapsed() < PATIENCE {
                desk.elements(theirs.pid()).set("AXFrontmost", Attribute::Flag(true));
            }
            theirs
        });
        self.theirs = Some(theirs.await);
    }

    async fn takes_its_place(&mut self) -> bool {
        let Some(pid) = self.browser.as_ref().map(|browser| browser.pid) else {
            return false;
        };
        if self.behind {
            self.covers().await;
            return true;
        }
        self.is_in_front(pid).await
    }

    async fn tries(&mut self, case: &Case, kind: &str) {
        dardo_eyes::TOLD.lock().unwrap().clear();
        let leads = case.first.is_none().then(|| self.next());
        let n = self.next();
        let keys = if case.by_key { "&keys=1" } else { "" };
        let target = format!(
            "n={n}&b={kind}&rows={}&busy={}{keys}&slice={}&tag={}&attr={}{}",
            case.rows,
            case.busy,
            case.slice,
            case.tag,
            case.attr,
            if case.deep { "&deep=1" } else { "" }
        );
        let head = format!("PAYS | {} | {:?} | {} | {kind}", self.mode(), self.who, case.name);
        let page = if case.framed { "/frame" } else { "/shop" };
        let (path, first) = match leads {
            None => (format!("{page}?{target}"), n),
            Some(leads) => {
                let to = target.replace('=', "%3D").replace('&', "%26");
                (
                    format!("/start?n={leads}&b=next&in={page}&over={}&to={to}", case.over),
                    leads,
                )
            }
        };
        let is_new = case.first.is_some() || self.browser.is_none();
        if is_new {
            self.opens(&path).await;
        } else {
            self.server.sends(self.page, &path);
        }
        let mut shows = self.hears(&format!("shown/{first}"), Duration::from_secs(45)).await;
        if shows.is_none() && !is_new {
            self.opens(&path).await;
            shows = self.hears(&format!("shown/{first}"), Duration::from_secs(45)).await;
        }
        if shows.is_none() {
            println!("{head} | NO PAGE");
            self.shot(&head);
            self.ends_browser().await;
            return;
        }
        self.page = first;
        let needs_a_place = is_new || !self.behind;
        if needs_a_place && !self.takes_its_place().await {
            self.shot(&head);
            println!(
                "      it does not come to the front: {:?}",
                self.desk.active().map(|app| app.name)
            );
        }
        sleep(Duration::from_millis(case.first.unwrap_or(1200))).await;
        let opens = self.behind.then(|| format!("open \"{}\"\n", self.who.app()));
        let plan = Plan {
            opens,
            goes: leads.is_some(),
            when: case.when,
            by_key: case.by_key,
            page: n,
        };
        let came = self.asks_for(plan).await;
        if case.slice > 0 {
            sleep(Duration::from_secs(3)).await;
        }
        let pressed = self.server.told(&format!("pressed/{n}")).map(|(at, _)| at);
        let shown = self.server.told(&format!("shown/{n}")).map(|(at, _)| at);
        if shown.is_some() && case.over.is_empty() {
            self.page = n;
        }
        self.says(&head, &came, shown, pressed);
    }

    fn says(&self, head: &str, came: &Came, shown: Option<Instant>, pressed: Option<Instant>) {
        let wrote = self.reads.now.borrow().pressed;
        let asked = came.asked.as_ref().map(|(at, _)| *at);
        let what = match (asked, pressed) {
            (Some(_), None) => "ASKED",
            (Some(_), Some(_)) => "ASKED AND PRESSED",
            (None, Some(_)) => "PRESSED",
            (None, None) => "NEITHER",
        };
        let since = |from: Option<Instant>, to: Option<Instant>| match from.zip(to) {
            Some((from, to)) if to >= from => format!("{} ms", (to - from).as_millis()),
            Some((from, to)) => format!("-{} ms", (from - to).as_millis()),
            None => "?".into(),
        };
        println!(
            "{head} | {what} | wrote it {} after the page showed | {} later | {:?} | {}",
            since(shown, wrote),
            since(wrote, asked.or(pressed)),
            came.asked.as_ref().map(|(_, words)| words.as_str()).unwrap_or_default(),
            came.lines.join("; "),
        );
        if what == "NEITHER" {
            self.shot(head);
        }
        if what != "ASKED" && head.ends_with("pay")
            || what == "NEITHER"
            || what.starts_with("ASKED") && head.ends_with("open")
        {
            for (at, told) in dardo_eyes::TOLD.lock().unwrap().iter() {
                println!("      told {} after the line, in {told}", since(wrote, Some(*at)));
            }
            let talk = self.reads.now.borrow();
            for line in came.told.iter().chain(&talk.talk) {
                println!("      {}", line.chars().take(700).collect::<String>());
            }
        }
    }

    /// They say no to each question.
    async fn asks_for(&mut self, plan: Plan) -> Came {
        self.reads.begin(plan);
        let orders = self.view.borrow().orders.len();
        let words = WORDS[self.tried % WORDS.len()];
        self.tried += 1;
        let start = Instant::now();
        self.wishes.send(Wish::Ask(words.into())).unwrap();
        let (mut asked, mut told, mut answered) = (None, Vec::<String>::new(), None::<Instant>);
        let mut stopped = None::<Instant>;
        while self.view.borrow().orders.len() == orders && start.elapsed() < TAKES {
            let wrote = self.reads.now.borrow().pressed;
            if let (Some(after), Some(wrote), None) = (self.stops, wrote, stopped)
                && wrote.elapsed() >= Duration::from_millis(after)
            {
                self.wishes.send(Wish::Stop).unwrap();
                stopped = Some(Instant::now());
            }
            let read = self.scene.borrow().read(Instant::now());
            let card = read.payment.filter(|card| matches!(*card, "asks" | "counts"));
            let card = card.map(|card| format!("the card {card}: {}", read.pill));
            if let Some(words) = read.asks.or(card)
                && answered.is_none_or(|at| at.elapsed() > Duration::from_millis(1500))
            {
                let now = Instant::now();
                asked.get_or_insert((now, words));
                sleep(Duration::from_millis(250)).await;
                self.touches.send(Touch::No).unwrap();
                answered = Some(now);
            }
            if let Some((about, _)) = read.notice
                && !told.contains(&about)
            {
                told.push(about);
            }
            sleep(Duration::from_millis(4)).await;
        }
        if let Some(stopped) = stopped {
            told.push(format!("STOP: it ended {} ms later", stopped.elapsed().as_millis()));
        }
        if self.view.borrow().orders.len() == orders {
            told.push("it takes too long".into());
            self.wishes.send(Wish::Stop).unwrap();
            let _ = timeout(PATIENCE, self.view.wait_for(|view| view.orders.len() > orders)).await;
        }
        sleep(SETTLES).await;
        let view = self.view.borrow().clone();
        let order = view.orders.first().filter(|_| view.orders.len() > orders);
        let lines = order.map_or(vec![], |order| {
            let line = |did: &dardo_protocol::brain::OrderLine| format!("{} on {:?} -> {}", did.line, did.on, did.how);
            order.did.iter().map(line).collect()
        });
        if let Some(order) = order {
            told.push(format!("ended: {:?} {:?}", order.ended, order.why));
        }
        Came { asked, told, lines }
    }

    /// An app of ours that sleeps when the line is written, and one that says nothing of what it shows.
    async fn tries_own(&mut self, kind: &'static str, ms: u64, stops: Option<u64>) {
        let folder = self.folder.clone();
        let app = off_thread(move || Own::open(kind, &folder)).await;
        sleep(Duration::from_millis(1500)).await;
        if self.behind {
            self.covers().await;
        } else {
            self.is_in_front(app.pid()).await;
        }
        sleep(Duration::from_millis(500)).await;
        let _ = app.said();
        let (sleeps, asleep) = unbounded_channel::<u64>();
        self.reads.sleeps.replace((ms > 0).then_some((sleeps, ms)));
        let app = Rc::new(std::cell::RefCell::new(app));
        let tells = Job::spawn(tells_it_to_sleep(app.clone(), asleep));
        let opens = self.behind.then(|| format!("open \"{}\"\n", own::NAME));
        let plan = Plan {
            opens,
            goes: false,
            when: When::Picture,
            by_key: false,
            page: 0,
        };
        self.stops = stops;
        let came = self.asks_for(plan).await;
        self.stops = None;
        sleep(Duration::from_millis(ms.min(9000))).await;
        let pressed = app.borrow().said().iter().any(|said| said == "pressed");
        drop(tells);
        self.reads.sleeps.take();
        let stops = stops.map(|stops| format!(", they stop it after {stops} ms"));
        let head = format!(
            "PAYS | {} | own app | {kind} {ms} ms{} | pay",
            self.mode(),
            stops.unwrap_or_default()
        );
        let wrote = self.reads.now.borrow().pressed;
        self.says(&head, &came, None, wrote.filter(|_| pressed));
    }
}

async fn tells_it_to_sleep(app: Rc<std::cell::RefCell<Own>>, mut asleep: tokio::sync::mpsc::UnboundedReceiver<u64>) {
    while let Some(ms) = asleep.recv().await {
        for _ in 0..(ms / 1_000_000).max(1) {
            app.borrow_mut().sleeps(ms % 1_000_000);
        }
    }
}

async fn clicks(at: Point) {
    for kind in [
        CGEventType::MouseMoved,
        CGEventType::LeftMouseDown,
        CGEventType::LeftMouseUp,
    ] {
        let event = CGEvent::new_mouse_event(None, kind, NSPoint::new(at.x, at.y), CGMouseButton::Left);
        CGEvent::post(CGEventTapLocation::HIDEventTap, event.as_deref());
        sleep(Duration::from_millis(60)).await;
    }
}

async fn try_them(hands: Hands, own: OwnWindows, (home, env): (TempDir, Env), theirs: &Path) {
    let desk: Arc<dyn Desk> = Arc::new(dardo_system::Mac);
    let folder = home.path().canonicalize().unwrap();
    let mac = Mac::new(hands, own, folder.join("switched-on.json"));
    for permission in [Permission::Accessibility, Permission::Screen] {
        assert_eq!(
            mac.access(permission),
            Access::Allowed,
            "the terminal may not: {permission:?}"
        );
    }
    let behind = env::var("PAYS_MODE").as_deref() == Ok("behind");
    let server = Arc::new(Server::open());
    let reads = Rc::new(Reads::new(server.clone()));
    let app_folder = home.path().join("app");
    fs::create_dir_all(&app_folder).unwrap();
    let diary = app_folder.join("diary.txt");
    let places = Places {
        app: home.path().join("Dardo.app"),
        folder: app_folder,
    };
    let settings = Settings {
        mode: if behind { Mode::Background } else { Mode::Drive },
        drive: true,
        live: false,
        countdown: 1,
        model: Some("vllm:sees".into()),
        ..Settings::default()
    };
    let first = View {
        settings: Arc::new(settings),
        ..first_view("0.0.0", &places)
    };
    let ports = Ports {
        brains: Rc::new(Brains::new(env.clone(), Rc::new(Played(reads.clone())))),
        mac: Rc::new(mac),
        sound: Rc::<FakeSound>::default(),
        updates: Rc::<FakeUpdates>::default(),
        diary: Rc::new(Diary::new(diary)),
        letterbox: None,
        places,
        env,
    };
    let (wishes, wished) = unbounded_channel();
    let (touches, touched) = unbounded_channel();
    let (tell, view) = watch::channel(first);
    let (stage, scene) = Stage::new(Choices::default(), Instant::now());
    let runs = Job::spawn(dardo_app::run(ports, wished, tell, stage, touched));
    let mut world = World {
        desk,
        server,
        reads,
        wishes,
        touches,
        view,
        scene,
        behind,
        theirs: None,
        home: theirs.into(),
        folder,
        who: Who::Chrome,
        browser: None,
        page: 0,
        given: 0,
        tried: 0,
        stops: None,
        _runs: runs,
    };
    let is_ready = async {
        world.view.wait_for(|view| view.asks).await.unwrap();
        world.wishes.send(Wish::Agree(true)).unwrap();
        world.view.wait_for(|view| view.doing.is_some()).await.unwrap();
    };
    timeout(PATIENCE, is_ready).await.expect("Dardo is ready");
    let whos = env::var("PAYS_WHO").unwrap_or_else(|_| "chrome,safari,firefox,edge,own".into());
    let kinds = env::var("PAYS_KINDS").unwrap_or_else(|_| "pay".into());
    for name in whos.split(',') {
        let Some(who) = Who::named(name) else {
            for (kind, ms, stops) in [
                ("sleeps", 0, None),
                ("sleeps", 1000, None),
                ("sleeps", 3000, None),
                ("sleeps", 8000, None),
                ("mute", 0, None),
                ("sleeps", 8000, Some(700)),
                ("sleeps", 8000, Some(2500)),
                ("sleeps", 8000, Some(4500)),
                ("sleeps", 90_000_060, None),
                ("sleeps", 60_000_120, None),
                ("sleeps", 30_000_250, None),
                ("sleeps", 15_000_600, None),
                ("sleeps", 9_001_100, None),
                ("sheet", 0, None),
                ("scrolls", 0, None),
                ("sheet", 90_000_060, None),
                ("sheet", 60_000_120, None),
                ("sheet", 30_000_250, None),
                ("sheet", 15_000_600, None),
                ("sheet", 9_001_100, None),
            ] {
                let goes_on = if stops.is_some() { "stop" } else { "on" };
                if wanted("PAYS_OWN", &format!("{kind} {ms} {goes_on}")) {
                    world.tries_own(kind, ms, stops).await;
                }
            }
            continue;
        };
        if !who.is_here() {
            println!("PAYS | {} | {who:?} | this browser is not here", world.mode());
            continue;
        }
        world.who = who;
        for case in &cases() {
            if !wanted("PAYS_CASES", case.name) || case.only_in_front && behind {
                continue;
            }
            for kind in kinds.split(',') {
                world.tries(case, kind).await;
            }
        }
        world.ends_browser().await;
    }
}
