//! One thing after another, and what came of each.

use std::cell::Cell;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};
use std::{fs, process, thread};

use dardo::{Outside, runtime};
use dardo_app::testing::{FakeSound, home};
use dardo_app::{Mac as _, Places, Ports, Settings, View, Wish, first_view};
use dardo_hands::{Hands, Layout};
use dardo_http::Http;
use dardo_kernel::config::{ConfigError, Env};
use dardo_kernel::model::System;
use dardo_kernel::{Config, Conversation, Job, Model, Recognizer};
use dardo_protocol::Mode;
use dardo_stage::{Choices, Scene, Stage};
use dardo_system::{Attribute, Desk, OwnWindows, Point};
use dardo_update::testing::FakeUpdates;
use dardo_voice::{Access, Permission};
use futures_util::future::{LocalBoxFuture, ready};
use objc2::MainThreadMarker;
use objc2_app_kit::NSApplication;
use objc2_foundation::{NSDate, NSRunLoop};
use tempfile::TempDir;
use tokio::sync::mpsc::{UnboundedSender, unbounded_channel};
use tokio::sync::watch;
use tokio::time::{sleep, timeout};

use crate::brains::Brains;
use crate::chat::{self, Chat};
use crate::diary::Diary;
use crate::guard::{PutsBack, ends_with_us};
use crate::mac::{self, Mac};
use crate::model::{Act, Colour, Mark, Marks, Saw, Sees, Talks, Task};
use crate::page::{self, Page};
use crate::theirs::Theirs;

/// For a program to start or to end.
const PATIENCE: Duration = Duration::from_secs(20);
/// For one of the things. The model gives up before.
const TAKES: Duration = Duration::from_secs(45);
/// For the window of the user to come to the front. A slow Mac takes three seconds.
const BY_ITSELF: Duration = Duration::from_secs(5);
/// So often the model may have to write something again, and so long wait for
/// the next picture of a page. On a Mac with 250 programs in a queue a page
/// needed 2 and 9 seconds. One that Dardo could not see for a while took 11.
const REFUSED: u32 = 2;
const BLIND: Duration = Duration::from_secs(10);
/// What was on its way then has come.
const SETTLES: Duration = Duration::from_millis(700);
/// Pictures of what went wrong go into the folder that this names: only those of our own apps.
const PICTURES: &str = "DARDO_PICTURES";
/// Only what has one of these in its name, with commas between them.
const ONLY: &str = "DARDO_ONLY";
/// The hands are the same whoever writes the lines. So the planner, which goes step by step, does each of these once.
const STEP_BY_STEP: [&str; 5] = [
    "opens an app",
    "types into a field",
    "sends a message",
    "saves a file",
    "fills in a page in a Chrome as people have it",
];

pub fn try_all() {
    let main = MainThreadMarker::new().unwrap();
    let theirs = std::env::home_dir().unwrap();
    let place = home(&[("DARDO_VLLM_BASE_URL", "http://127.0.0.1:1/v1"), ("DARDO_STT", "off")]);
    // macOS knows a folder by its real name.
    let folder = place.0.path().canonicalize().unwrap();
    let chat = Chat::install(&folder);
    // SAFETY: this program has no other thread yet. Dardo looks for apps in the folder of this home, too.
    unsafe { std::env::set_var("HOME", &folder) };
    // AppKit says nothing of the windows to a program that is no app.
    NSApplication::sharedApplication(main);
    let own = OwnWindows::default();
    let (layout, _following) = Layout::follow(main);
    let (asks, _asked) = unbounded_channel();
    let hands = mac::hands(layout, own.clone(), asks).unwrap();
    // It hears which app is in front only while its main thread listens.
    let work = thread::spawn(move || {
        let tries = async move { try_them(hands, own, place, &theirs, chat).await };
        runtime::run(tries).unwrap()
    });
    while !work.is_finished() {
        NSRunLoop::mainRunLoop().runUntilDate(&NSDate::dateWithTimeIntervalSinceNow(0.01));
    }
    match work.join() {
        Ok(Some(true)) => println!("all of it works"),
        Ok(_) => process::exit(1),
        Err(why) => std::panic::resume_unwind(why),
    }
}

/// The model of the test, whichever the settings name.
struct Played(Rc<Sees>);

impl Outside for Played {
    fn model(&self, _: &str, _: &Config, _: &Http) -> Result<Rc<dyn Model>, ConfigError> {
        Ok(self.0.clone())
    }

    /// Without one the planner asks it, step by step.
    fn conversation(&self, _: &str, _: &Config, _: &Http, _: System) -> Option<Box<dyn Conversation>> {
        let talks = Talks(self.0.clone());
        talks.0.talks.get().then(|| Box::new(talks) as Box<dyn Conversation>)
    }

    fn ask_limits<'a>(&self, _: &'a Config) -> LocalBoxFuture<'a, ()> {
        Box::pin(ready(()))
    }

    fn ear(&self, _: &Config) -> Result<Rc<dyn Recognizer>, String> {
        Err("nobody speaks".into())
    }
}

/// Where one of the things happens.
enum At {
    Chat,
    Page(usize),
}

/// One of the things that people do all day.
struct Thing {
    name: &'static str,
    /// What they ask for. No rule knows these words, so the model is asked.
    words: &'static str,
    /// The first line of the model.
    opens: String,
    acts: Vec<Act>,
    /// What the app says when it is done.
    wants: String,
    at: At,
    /// The app opens anew for it, and asks for the front as many do.
    asks_for_the_front: bool,
    /// It has no window left afterwards.
    closes: bool,
}

/// A click into the field and all of its text. `last`: into the one on the right.
fn writes(text: &'static str, then: &'static str, last: bool) -> Act {
    Box::new(move |marks| {
        let mut fields = marks.all(Colour::Cyan);
        let field = if last { fields.nth(1) } else { fields.next() };
        let (x, y) = field?.middle();
        Some(format!("click {x} {y}\npress cmd+a\ntype \"{text}\"\n{then}"))
    })
}

/// Writes into the field on the right, and clicks at once on the button there.
fn sends(text: &'static str) -> Act {
    Box::new(move |marks| {
        let (x, y) = marks.all(Colour::Cyan).nth(1)?.middle();
        let (button, below) = marks.all(Colour::Magenta).nth(1)?.middle();
        Some(format!("click {x} {y}\ntype \"{text}\"\nclick {button} {below}\n"))
    })
}

/// Two fields and the button, in one reply. The box of the chat begins between the two.
fn fills_in_both(marks: &Marks) -> Option<String> {
    let mut fields = marks.all(Colour::Cyan).map(Mark::middle);
    let ((x, y), (right, beside)) = (fields.next()?, fields.nth(1)?);
    let (button, below) = marks.all(Colour::Magenta).next()?.middle();
    Some(format!(
        "click {x} {y}\npress cmd+a\ntype \"{}\"\nclick {right} {beside}\ntype \"{}\"\nclick {button} {below}\n",
        page::BOTH[0],
        page::BOTH[1],
    ))
}

/// Begins a message, looks at another field and goes on with it.
fn goes_on(marks: &Marks) -> Option<String> {
    let mut fields = marks.all(Colour::Cyan).map(Mark::middle);
    let ((other, above), (x, y)) = (fields.next()?, fields.next()?);
    let [begins, more] = page::IN_TWO;
    Some(format!(
        "click {x} {y}\ntype \"{begins}\"\nclick {other} {above}\nclick {x} {y}\ntype \"{more}\"\npress return\n"
    ))
}

fn presses(marks: &Marks) -> Option<String> {
    let (x, y) = marks.all(Colour::Magenta).next()?.middle();
    Some(format!("click {x} {y}\n"))
}

fn drags(marks: &Marks) -> Option<String> {
    let knob = marks.all(Colour::Yellow).next()?;
    let (x, y) = knob.middle();
    let far = 180 * knob.width / chat::KNOB as usize;
    Some(format!("drag {x} {y} {} {y}\n", x + far))
}

fn line(line: &'static str) -> Act {
    Box::new(move |marks| marks.lamp().map(|_| line.into()))
}

/// Something lies over the window: the panel that asks for the name of the file. No key gets into the fields of one that
/// is behind, so the model takes the name that is there. If the picture of it never comes it goes on all the same, for the
/// panel is known to be there.
fn agrees_with(panel: Rc<Cell<bool>>) -> Act {
    let looks = Cell::new(0);
    Box::new(move |marks| {
        looks.set(looks.get() + 1);
        let is_whole = [Colour::Yellow, Colour::Magenta].map(|colour| marks.all(colour).next().is_some());
        let is_covered = is_whole != [true, true];
        panel.set(is_covered);
        (is_covered || looks.get() > 4).then(|| "press return\n".into())
    })
}

fn things(pages: &[Page], panel: &Rc<Cell<bool>>) -> Vec<Thing> {
    let chat = |name, words, acts, wants: &str| Thing {
        name,
        words,
        opens: format!("open \"{}\"\n", chat::NAME),
        acts,
        wants: wants.into(),
        at: At::Chat,
        asks_for_the_front: false,
        closes: false,
    };
    let mut things = vec![
        chat("opens an app", "I want to see what Theo wrote", vec![], "open"),
        chat(
            "types into a field",
            "I want to write something to Theo",
            vec![writes(chat::HELLO, "", false)],
            "wrote Hello Theo",
        ),
        chat(
            "presses a button",
            "I want Theo to know I like it",
            vec![Box::new(presses)],
            "liked 1",
        ),
        chat(
            "sends a message",
            "Tell Theo that I see him at six, and send it",
            vec![writes("See you at six", "press return\n", false)],
            "sent See you at six",
        ),
        chat(
            "picks from a menu",
            "I want the chat with Theo to be read",
            vec![line("choose \"Chat > Mark as Read\"\n")],
            "read",
        ),
        chat(
            "drags what takes a first click",
            "I want the yellow one more to the right",
            vec![Box::new(drags)],
            "dragged",
        ),
        chat(
            "opens a second window",
            "I want to write something to Grace as well",
            vec![line("press cmd+n\n"), writes(chat::GRACE, "", true)],
            "wrote Hi Grace",
        ),
        chat(
            "saves a file",
            "I want to keep the chat with Theo in a file",
            vec![line("press cmd+s\n"), agrees_with(panel.clone())],
            "saved untitled.txt: true",
        ),
    ];
    let names = [
        "fills in a page in a Chrome that always paints",
        "fills in a page in a Chrome as people have it",
    ];
    // Once would say little: what a page tells of itself comes sooner or later.
    for trip in page::TRIPS {
        things.extend(pages.iter().enumerate().map(|(n, page)| Thing {
            name: names[n],
            words: "I want two tickets on that page",
            opens: format!("tab \"{}\"\n", page.title),
            acts: vec![writes(trip, "", false), Box::new(presses)],
            wants: format!("ordered {trip}"),
            at: At::Page(n),
            asks_for_the_front: false,
            closes: false,
        }));
    }
    let names = [
        "fills in two fields in a Chrome that always paints",
        "fills in two fields in a Chrome as people have it",
    ];
    things.extend(pages.iter().enumerate().map(|(n, page)| Thing {
        name: names[n],
        words: "I want one ticket for Ada on that page",
        opens: format!("tab \"{}\"\n", page.title),
        acts: vec![Box::new(fills_in_both)],
        wants: format!("ordered {}", page::BOTH.join(" for ")),
        at: At::Page(n),
        asks_for_the_front: false,
        closes: false,
    }));
    let mut to_a_chat = |names: [&'static str; 2], act: fn() -> Act, sent: &str| {
        things.extend(pages.iter().enumerate().map(|(n, page)| Thing {
            name: names[n],
            words: "Tell Ada about the boat on that page, and send it",
            opens: format!("tab \"{}\"\n", page.title),
            acts: vec![act()],
            wants: format!("sent {sent}"),
            at: At::Page(n),
            asks_for_the_front: false,
            closes: false,
        }));
    };
    let names = [
        "writes to a chat in a Chrome that always paints",
        "writes to a chat in a Chrome as people have it",
    ];
    to_a_chat(names, || writes(page::TYPED, "press return\n", true), page::SENT);
    let names = [
        "writes much to a chat that always paints",
        "writes much to a chat as people have it",
    ];
    to_a_chat(names, || sends(page::LONG), page::LONG);
    let names = [
        "goes on with a message in a Chrome that always paints",
        "goes on with a message in a Chrome as people have it",
    ];
    to_a_chat(names, || Box::new(goes_on), &page::IN_TWO.concat());
    let closes = chat(
        "closes its last window",
        "I am through with the chats of today",
        vec![line("press cmd+w\n")],
        "open, closed",
    );
    things.push(Thing { closes: true, ..closes });
    // It takes the front from the user if macOS lets it, so it is the last.
    let opens = chat(
        "opens an app that asks for the front",
        "I want to see Theo once more",
        vec![],
        "open",
    );
    things.push(Thing {
        asks_for_the_front: true,
        ..opens
    });
    things
}

/// What came of one.
struct Came {
    name: &'static str,
    /// The app says so itself.
    is_done: bool,
    /// The model got a picture that shows it, and each one in time.
    is_seen: bool,
    /// What did not stay with the user.
    lost: Vec<String>,
    took: Duration,
    saw: Saw,
    /// For whoever has to find out why.
    why: Vec<String>,
}

impl Came {
    fn is_well(&self) -> bool {
        self.is_done && self.is_seen && self.lost.is_empty()
    }

    fn row(&self) -> String {
        let say = |is_so| if is_so { "yes" } else { "NO" };
        format!(
            "{:<48} {:<5} {:<5} {:<8} {:>5.1} s  {}",
            self.name,
            say(self.is_done),
            say(self.is_seen),
            say(self.lost.is_empty()),
            self.took.as_secs_f64(),
            self.saw.notes()
        )
    }
}

struct World {
    desk: Arc<dyn Desk>,
    theirs: Theirs,
    /// Where their pointer is, and how often they pressed anything.
    before: (Point, u32),
    chat: Chat,
    pages: Vec<Page>,
    sees: Rc<Sees>,
    wishes: UnboundedSender<Wish>,
    view: watch::Receiver<View>,
    diary: PathBuf,
    _runs: Job<()>,
    _scene: watch::Receiver<Scene>,
}

impl World {
    fn events(&self, at: &At) -> Vec<String> {
        match at {
            At::Chat => self.chat.events(),
            At::Page(n) => self.pages[*n].events(),
        }
    }

    /// The front, the pointer and the keys, what came to the window that they write in, and what came over it.
    fn lost(&self) -> Vec<String> {
        let mut lost = self.theirs.told();
        let front = self.desk.active();
        if front.as_ref().map(|app| app.pid) != Some(self.theirs.pid()) {
            lost.push(format!("in front is {:?}", front.map(|app| app.name)));
        }
        // It can have the front and the keys, and nobody sees it.
        let windows = self.desk.windows();
        let mut over = windows.iter().take_while(|window| window.pid != self.theirs.pid());
        if let Some(window) = over.find(|window| window.is_ordinary()) {
            lost.push(format!("over it lies a window of {:?}", window.owner));
        }
        if self.desk.pointer() != self.before.0 {
            lost.push(format!("the pointer is at {:?}", self.desk.pointer()));
        }
        if self.desk.touches() != self.before.1 {
            lost.push("a key or a button of theirs went down".into());
        }
        lost
    }

    async fn tries(&mut self, thing: Thing) -> Came {
        if thing.asks_for_the_front || thing.closes {
            match thing.closes {
                // It opens anew, with one window and nothing that it asks.
                true => self.chat.ends(),
                false => self.chat.asks_for_the_front(),
            }
            sleep(SETTLES).await;
        }
        let before = self.events(&thing.at).len();
        let noted = (
            self.chat.log().len(),
            fs::read_to_string(&self.diary).unwrap_or_default().len(),
        );
        self.sees.begin(Task {
            opens: thing.opens,
            acts: thing.acts,
            lamp: Colour::after(before + 1),
            closes: thing.closes,
        });
        let orders = self.view.borrow().orders.len();
        let start = Instant::now();
        self.wishes.send(Wish::Ask(thing.words.into())).unwrap();
        let ends = self.view.wait_for(|view| view.orders.len() > orders);
        let is_over = timeout(TAKES, ends).await.is_ok();
        let took = start.elapsed();
        if !is_over {
            self.wishes.send(Wish::Stop).unwrap();
            // What it did until then says why.
            let _ = timeout(PATIENCE, self.view.wait_for(|view| view.orders.len() > orders)).await;
        }
        sleep(SETTLES).await;
        let saw = self.sees.end();
        let events = self.events(&thing.at);
        let in_time = saw.refused <= REFUSED && (saw.waited < BLIND || matches!(thing.at, At::Chat));
        let mut came = Came {
            name: thing.name,
            is_done: events.get(before..).is_some_and(|new| new.join(", ") == thing.wants),
            is_seen: saw.it_is_done && saw.alone != thing.closes && in_time,
            lost: self.lost(),
            took,
            saw,
            why: vec![],
        };
        came.why.extend(came.lost.iter().map(|what| format!("lost: {what}")));
        came.why
            .push(format!("the app: {:?}", events.get(before..).unwrap_or_default()));
        let view = self.view.borrow().clone();
        if let Some(order) = view.orders.first().filter(|_| view.orders.len() > orders) {
            let lines = order.did.iter().map(|did| format!("line: {} -> {}", did.line, did.how));
            came.why.extend(lines);
            came.why.push(format!("ended: {:?} {:?}", order.ended, order.why));
        }
        came.why
            .extend(came.saw.talk.iter().map(|said| format!("model: {said}")));
        let since = |all: String, from: usize| all.get(from..).map(String::from).unwrap_or_default();
        came.why.push(since(self.chat.log(), noted.0));
        if let At::Page(n) = thing.at {
            let notes = self.pages[n].notes().into_iter().filter(|(at, _)| *at >= start);
            let notes = notes.map(|(at, holds)| format!("its field after {:?}: {holds:?}", at - start));
            came.why.extend(notes);
        }
        came.why
            .push(since(fs::read_to_string(&self.diary).unwrap_or_default(), noted.1));
        came
    }
}

async fn try_them(hands: Hands, own: OwnWindows, (home, env): (TempDir, Env), theirs: &Path, chat: Chat) -> bool {
    let desk: Arc<dyn Desk> = Arc::new(dardo_system::Mac);
    let pictures = std::env::var_os(PICTURES).map(PathBuf::from);
    let folder = home.path().canonicalize().unwrap();
    let switched_on = folder.join("switched-on.json");
    let _puts_back = PutsBack::begin(desk.clone(), folder.clone(), switched_on.clone(), pictures.clone());
    let before = (desk.pointer(), desk.touches());
    let mac = Mac::new(hands, own, switched_on);
    for permission in [Permission::Accessibility, Permission::Screen] {
        assert_eq!(
            mac.access(permission),
            Access::Allowed,
            "the terminal may not: {permission:?}"
        );
    }
    let pages = [("Ada's trips", 60, true), ("Nora's plans", 320, false)];
    let pages = pages.map(|(title, place, always)| Page::open(title, place, always, theirs, &folder));
    let pages: Vec<Page> = pages.into_iter().flatten().collect();
    for page in &pages {
        ends_with_us(page.pid());
        let start = Instant::now();
        while page.events().is_empty() {
            assert!(start.elapsed() < PATIENCE, "the page {:?} does not open", page.title);
            sleep(Duration::from_millis(50)).await;
        }
    }
    chat.opens_and_ends(PATIENCE).expect("the chat opens");
    let theirs = Theirs::open();
    ends_with_us(theirs.pid() as u32);
    // An app that starts in the background may not come to the front by itself. Only then it is asked, again and
    // again: on macOS 26 one that was brought there from outside, with no click since, loses it to whatever opens next.
    let start = Instant::now();
    let by_itself = theirs.is_there(BY_ITSELF);
    while !by_itself && !theirs.is_there(Duration::from_millis(500)) {
        assert!(start.elapsed() < PATIENCE, "our window does not come to the front");
        desk.elements(theirs.pid()).set("AXFrontmost", Attribute::Flag(true));
    }
    sleep(SETTLES).await;
    let sees = Rc::<Sees>::default();
    let folder = home.path().join("app");
    fs::create_dir_all(&folder).unwrap();
    let diary = folder.join("diary.txt");
    let places = Places {
        app: home.path().join("Dardo.app"),
        folder,
    };
    let settings = Settings {
        mode: Mode::Background,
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
        brains: Rc::new(Brains::new(env.clone(), Rc::new(Played(sees.clone())))),
        mac: Rc::new(mac),
        sound: Rc::<FakeSound>::default(),
        updates: Rc::<FakeUpdates>::default(),
        diary: Rc::new(Diary::new(diary.clone())),
        letterbox: None,
        places,
        env,
    };
    let (wishes, wished) = unbounded_channel();
    let (_touches, touched) = unbounded_channel();
    let (tell, view) = watch::channel(first);
    let (stage, scene) = Stage::new(Choices::default(), Instant::now());
    let runs = Job::spawn(dardo_app::run(ports, wished, tell, stage, touched));
    let mut world = World {
        desk: desk.clone(),
        theirs,
        before,
        chat,
        pages,
        sees,
        wishes,
        view,
        diary,
        _runs: runs,
        _scene: scene,
    };
    let is_ready = async {
        world.view.wait_for(|view| view.asks).await.unwrap();
        world.wishes.send(Wish::Agree(true)).unwrap();
        world.view.wait_for(|view| view.doing.is_some()).await.unwrap();
    };
    timeout(PATIENCE, is_ready).await.expect("Dardo is ready");
    // The first picture of the screen, which their window covers.
    sleep(Duration::from_secs(1)).await;
    let mut lost = world.lost();
    assert!(lost.is_empty(), "before anything was asked: {lost:?}");
    let mut is_well = true;
    let only = std::env::var(ONLY).unwrap_or_default();
    let is_wanted = |thing: &Thing| only.split(',').any(|part| thing.name.contains(part));
    for (talks, how) in [(true, "in a conversation"), (false, "step by step")] {
        world.sees.talks.set(talks);
        world.chat.begins_anew();
        sleep(SETTLES).await;
        println!("{how:<48} {:<5} {:<5} {:<8}", "done", "seen", "theirs");
        let panel = Rc::<Cell<bool>>::default();
        let mut once = HashSet::new();
        let is_its = |thing: &Thing| talks || STEP_BY_STEP.contains(&thing.name) && once.insert(thing.name);
        let things = things(&world.pages, &panel).into_iter().filter(is_wanted);
        for (n, thing) in things.filter(is_its).enumerate() {
            let came = world.tries(thing).await;
            println!("{}", came.row());
            if let (Some(folder), Some(picture)) = (&pictures, &came.saw.last) {
                let name = format!("{how} {n} {}.jpg", came.name).replace(' ', "-");
                fs::write(folder.join(name), picture).unwrap();
            }
            if !came.is_well() {
                is_well = false;
                for line in came.why.iter().flat_map(|why| why.lines()) {
                    println!("      {line}");
                }
            }
            lost.extend(came.lost);
        }
        println!(
            "the panel to save is in its pictures: {}",
            if panel.get() { "yes" } else { "NO" }
        );
        println!("the file: {:?}", world.chat.saved());
    }
    is_well
}
