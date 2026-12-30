use std::sync::Arc;
use std::sync::mpsc::{Receiver, channel};
use std::thread;
use std::time::Duration;

use dardo_ends::file::At;
use dardo_ends::follow::Exit;
use dardo_protocol::ends::Sign;
use dardo_system::testing::{FakeDesk, FakeElement, FakeRuns};
use dardo_system::{Attribute, Point, Rect};

use super::follower::Follower;
use super::*;

const CHROME: i32 = 100;
const GHOSTTY: i32 = 200;
const SAFARI: i32 = 300;
const LEFT: Rect = Rect {
    x: 0.0,
    y: 0.0,
    w: 700.0,
    h: 800.0,
};
const RIGHT: Rect = Rect { x: 700.0, ..LEFT };
const TESTS: &str = "\u{2810} Fix the tests";
const RESTS: &str = "\u{2733} Fix the tests";

/// A Mac with a browser on the left, and a terminal in front on its right.
struct Mac {
    desk: Arc<FakeDesk>,
    runs: FakeRuns,
}

fn mac() -> Mac {
    let (desk, runs) = (Arc::new(FakeDesk::new()), FakeRuns::default());
    runs.begin(1, 0, &["/sbin/launchd"]);
    for (pid, name, bundle) in [
        (SAFARI, "Safari", "com.apple.Safari"),
        (CHROME, "Google Chrome", "com.google.Chrome"),
        (GHOSTTY, "Ghostty", "com.mitchellh.ghostty"),
    ] {
        desk.open_app(pid, name, bundle);
        runs.begin(pid, 1, &[&format!("/Applications/{name}.app/Contents/MacOS/{name}")]);
    }
    let mac = Mac { desk, runs };
    mac.shows(CHROME, LEFT, &[("Films", true)]);
    mac.shows(GHOSTTY, RIGHT, &[("dardo", true)]);
    mac.desk.point(Point::new(1_430.0, 890.0));
    mac
}

impl Mac {
    /// The only window of that app has these tabs now. The bar with their names
    /// is at its top, and each is a hundred points wide.
    fn shows(&self, app: i32, area: Rect, tabs: &[(&str, bool)]) {
        self.shows_slowly(Duration::ZERO, app, area, tabs);
    }

    /// The same of an app that thinks so long about each of the two answers of
    /// its bar.
    fn shows_slowly(&self, thinks: Duration, app: i32, area: Rect, tabs: &[(&str, bool)]) {
        let tab = |(n, (title, is_on)): (usize, &(&str, bool))| {
            let tab = FakeElement::new("AXRadioButton").titled(title);
            let tab = tab.with("AXSubrole", Attribute::Text("AXTabButton".into()));
            let tab = tab.with("AXValue", Attribute::Flag(*is_on));
            let x = area.x + 100.0 * n as f64;
            tab.placed(Rect::new(x, area.y, 100.0, 30.0))
        };
        let tabs: Vec<_> = tabs.iter().enumerate().map(tab).collect();
        let bar = FakeElement::new("AXTabGroup").around(&tabs);
        let bar = bar.meanwhile(move || thread::sleep(thinks));
        let window = FakeElement::new("AXWindow").placed(area).around(&[bar]);
        let app_itself = FakeElement::new("AXApplication").of(app).around(&[window]);
        self.desk.describe(app, app_itself);
        self.desk.close_window(app as u32);
        self.desk.open_window(app as u32, app, area);
    }

    /// Somebody typed that in a terminal of Ghostty, whose number that is.
    fn types(&self, terminal: i32, folder: &str, words: &[&str]) -> [Born; 2] {
        let shell = GHOSTTY + 10 * terminal;
        let program = shell + 1;
        let place = Some([terminal, program]);
        let shell = self.runs.begin_in(shell, GHOSTTY, shell, place, &["-zsh"]);
        let program = self.runs.begin_in(program, shell.pid, program, place, words);
        self.runs.works_in(program.pid, &format!("/code/{folder}"));
        [shell, program]
    }

    fn all(&self) -> Vec<AtWork> {
        self.called("")
    }

    fn called(&self, name: &str) -> Vec<AtWork> {
        at_work(&*self.desk, &self.runs, name).all
    }

    fn follower(&self, thing: Thing) -> Follower<'_> {
        Follower::new(&*self.desk, &self.runs, thing)
    }

    fn names(&self) -> Vec<String> {
        self.all().into_iter().map(|one| one.name).collect()
    }

    fn nears(&self) -> Vec<(String, Option<Near>)> {
        self.all().into_iter().map(|one| (one.name, one.near)).collect()
    }
}

fn of(text: &str, near: Option<Near>) -> (String, Option<Near>) {
    (text.to_owned(), near)
}

const FILM: &str = "/Downloads/film.mp4.crdownload";

fn film() -> Thing {
    Thing::Download {
        by: FakeRuns::born(CHROME),
        file: 7,
        path: FILM.into(),
    }
}

#[test]
fn a_file_that_a_browser_writes_is_a_download() {
    let mac = mac();
    mac.runs.write(CHROME, 7, FILM, 10);
    mac.runs.write(CHROME, 8, "/Library/Caches/History", 10);
    let film = AtWork {
        thing: film().to_string(),
        kind: WorkKind::Download,
        name: "film.mp4".into(),
        size: None,
        app: Some("Google Chrome".into()),
        near: None,
        endless: false,
    };
    assert_eq!(mac.all(), [film]);
}

/// As Chrome calls it from its first byte to its last.
const UNNAMED: &str = "/Downloads/Unconfirmed 640340.crdownload";

fn unnamed() -> Thing {
    Thing::Download {
        by: FakeRuns::born(CHROME),
        file: 7,
        path: UNNAMED.into(),
    }
}

/// The number that its browser gives it says nothing to them.
#[test]
fn a_download_that_has_no_name_yet_says_how_much_of_it_is_there() {
    let mac = mac();
    mac.runs.write(CHROME, 7, UNNAMED, 45_000_000);
    let film = AtWork {
        thing: unnamed().to_string(),
        kind: WorkKind::Download,
        name: String::new(),
        size: Some(45_000_000),
        app: Some("Google Chrome".into()),
        near: None,
        endless: false,
    };
    assert_eq!(mac.all(), [film]);
}

/// It belongs to no app: the first program of all began it.
#[test]
fn the_files_of_safari_come_with_a_program_of_its_own() {
    let mac = mac();
    let networking = mac.runs.begin(310, 1, &["/System/Library/com.apple.WebKit.Networking"]);
    mac.runs
        .write(networking.pid, 9, "/Downloads/report.pdf.download/report.pdf", 10);
    mac.runs
        .write(networking.pid, 10, "/Downloads/report.pdf.download/Info.plist", 1);
    let all = mac.all();
    assert_eq!(all.len(), 1, "{all:?}");
    assert_eq!(all[0].name, "report.pdf");
    assert_eq!(all[0].app.as_deref(), Some("Safari"));
}

#[test]
fn a_command_is_called_by_its_words_and_its_folder() {
    let mac = mac();
    let [shell, tests] = mac.types(3, "dardo", &["cargo", "test", "--lib"]);
    let tests = AtWork {
        thing: Thing::Command {
            shell,
            programs: vec![tests],
        }
        .to_string(),
        kind: WorkKind::Command,
        name: "cargo test (dardo)".into(),
        size: None,
        app: Some("Ghostty".into()),
        near: Some(Near::Front),
        endless: false,
    };
    assert_eq!(mac.all(), [tests]);
}

/// They wait for the user, and a server for nobody.
#[test]
fn what_waits_for_the_user_is_no_work_and_a_server_never_ends() {
    let mac = mac();
    mac.runs.begin_in(230, GHOSTTY, 230, Some([4, 230]), &["-zsh"]);
    mac.types(5, "notes", &["vim", "todo.txt"]);
    mac.types(6, "dardo", &["claude"]);
    assert_eq!(mac.names(), [""; 0]);
    mac.types(7, "web", &["npm", "run", "dev"]);
    let all = mac.all();
    assert_eq!(all.len(), 1, "{all:?}");
    assert_eq!((&*all[0].name, all[0].endless), ("npm run dev (web)", true));
}

#[test]
fn what_a_command_writes_is_over_when_the_command_is() {
    let mac = mac();
    let [_, curl] = mac.types(3, "films", &["curl", "-O", "https://example.com/film.mp4"]);
    mac.runs.write(curl.pid, 7, "/code/films/film.mp4.part", 10);
    assert_eq!(mac.names(), ["curl (films)"]);
}

/// The agent stays when that is there, so it says nothing of it.
#[test]
fn what_an_agent_fetches_is_a_download() {
    let mac = mac();
    let [_, claude] = mac.types(3, "films", &["claude"]);
    let fetches = mac.runs.begin(900, claude.pid, &["yt-dlp", "https://example.com/film"]);
    mac.runs.write(fetches.pid, 7, "/code/films/film.mp4.part", 10);
    let all = mac.all();
    let told: Vec<_> = all
        .iter()
        .map(|one| (one.kind, &*one.name, one.app.as_deref()))
        .collect();
    assert_eq!(told, [(WorkKind::Download, "film.mp4", Some("Ghostty"))]);
}

#[test]
fn of_an_agent_the_title_of_its_tab_tells() {
    let mac = mac();
    let [_, claude] = mac.types(3, "dardo", &["claude"]);
    mac.shows(GHOSTTY, RIGHT, &[(TESTS, false), ("\u{2733} Write to Ada", true)]);
    let tests = AtWork {
        thing: Thing::Tab {
            app: FakeRuns::born(GHOSTTY),
            words: "Fix the tests".into(),
        }
        .to_string(),
        kind: WorkKind::Command,
        name: "Fix the tests (Claude)".into(),
        size: None,
        app: Some("Ghostty".into()),
        near: None,
        endless: false,
    };
    assert_eq!(mac.all(), [tests]);
    // With two kinds of them nobody knows which is where.
    mac.types(4, "dardo", &["codex"]);
    assert_eq!(mac.names(), ["Fix the tests"]);
    mac.runs.end(claude.pid, Exit::Well, None);
    assert_eq!(mac.names(), ["Fix the tests (Codex)"]);
}

/// With many agents at work the answers of a terminal take their time.
#[test]
fn a_busy_terminal_has_time_to_say_its_tabs() {
    let mac = mac();
    mac.shows_slowly(Duration::from_millis(350), GHOSTTY, RIGHT, &[(TESTS, true)]);
    assert_eq!(mac.names(), ["Fix the tests"]);
}

#[test]
fn who_has_not_said_all_is_named() {
    let mac = mac();
    let within = |ms| all_that_is_open(&*mac.desk, Duration::from_millis(ms)).1;
    assert_eq!(within(60_000), [""; 0]);
    mac.shows_slowly(Duration::from_millis(60), GHOSTTY, RIGHT, &[(TESTS, true)]);
    assert_eq!(within(100), ["Ghostty"]);
}

/// Some put the same turning sign before their own name.
#[test]
fn a_command_that_says_so_in_its_title_is_there_once() {
    let mac = mac();
    mac.types(3, "web", &["turbo", "build"]);
    mac.shows(GHOSTTY, RIGHT, &[("\u{2819} turbo build", true)]);
    assert_eq!(mac.names(), ["turbo build (web)"]);
}

#[test]
fn a_page_that_counts_in_its_title_is_something_else() {
    let mac = mac();
    mac.shows(CHROME, LEFT, &[("62% - film.mp4", true), ("50% off", false)]);
    let all = mac.all();
    assert_eq!(all.len(), 1, "{all:?}");
    assert_eq!((all[0].kind, &*all[0].name), (WorkKind::Other, "film.mp4"));
}

#[test]
fn the_nearest_come_first() {
    let mac = mac();
    mac.runs.write(CHROME, 7, FILM, 10);
    mac.types(3, "dardo", &["cargo", "test"]);
    let (film, tests) = ("film.mp4", "cargo test (dardo)");
    assert_eq!(mac.nears(), [of(tests, Some(Near::Front)), of(film, None)]);
    mac.desk.point(Point::new(300.0, 400.0));
    assert_eq!(
        mac.nears(),
        [of(film, Some(Near::Pointed)), of(tests, Some(Near::Front))]
    );
}

/// No terminal says which tab a command is in, but its title often does.
#[test]
fn of_two_commands_the_one_whose_tab_they_see_is_near() {
    let mac = mac();
    mac.types(3, "dardo", &["cargo", "test"]);
    mac.types(4, "web", &["npm", "run", "build"]);
    let (tests, build) = ("cargo test (dardo)", "npm run build (web)");
    // By the command, and by the folder.
    for titles in [["cargo", "npm run build"], ["/code/dardo", "/code/web"]] {
        mac.shows(GHOSTTY, RIGHT, &[(titles[0], false), (titles[1], true)]);
        assert_eq!(
            mac.nears(),
            [of(build, Some(Near::Front)), of(tests, None)],
            "{titles:?}"
        );
    }
    // The pointer is on the name of the other tab.
    mac.desk.point(Point::new(750.0, 10.0));
    assert_eq!(mac.nears()[0], of(tests, Some(Near::Pointed)));
    // Nobody can say which is which.
    mac.shows(GHOSTTY, RIGHT, &[("one", false), ("two", true)]);
    mac.desk.point(Point::new(300.0, 400.0));
    let front = Some(Near::Front);
    assert_eq!(mac.nears(), [of(tests, front), of(build, front)]);
}

/// Such as the tests that an agent runs.
#[test]
fn a_program_in_no_terminal_is_there_when_they_name_it() {
    let mac = mac();
    let [_, claude] = mac.types(3, "dardo", &["claude"]);
    let cargo = mac.runs.begin(500, claude.pid, &["cargo", "test"]);
    mac.runs.begin(501, cargo.pid, &["cargo", "test", "--lib"]);
    mac.runs.works_in(cargo.pid, "/code/dardo");
    assert_eq!(mac.names(), [""; 0]);
    let all = mac.called("cargo test");
    assert_eq!(all.len(), 1, "{all:?}");
    assert_eq!(all[0].name, "cargo test (dardo)");
    assert_eq!(all[0].thing, Thing::Program(cargo).to_string());
    assert_eq!(all[0].app.as_deref(), Some("Ghostty"));
    assert_eq!(mac.called("Safari"), [], "an app is not a program that ends");
}

/// What runs in there was begun by a program that belongs to no app.
#[test]
fn what_runs_in_tmux_is_in_the_app_that_shows_it() {
    let mac = mac();
    mac.runs.begin(400, 1, &["tmux", "new"]);
    mac.runs.begin_in(410, 400, 410, Some([9, 420]), &["-zsh"]);
    mac.runs.begin_in(420, 410, 420, Some([9, 420]), &["cargo", "build"]);
    assert_eq!(mac.names(), [""; 0], "nobody shows it");
    mac.types(3, "dardo", &["tmux", "attach"]);
    let all = mac.all();
    assert_eq!(all.len(), 1, "{all:?}");
    assert_eq!((&*all[0].name, all[0].app.as_deref()), ("cargo build", Some("Ghostty")));
}

#[test]
fn a_download_with_its_own_name_is_whole() {
    let mac = mac();
    mac.runs.write(CHROME, 7, FILM, 10);
    let mut follower = mac.follower(film());
    assert_eq!(follower.looks(0.0), None);
    mac.runs.write(CHROME, 7, FILM, 20);
    assert_eq!(follower.looks(1.0), None);
    mac.runs.close(CHROME, 7);
    mac.runs.put("/Downloads/film.mp4", At::There { file: 7, size: 20 });
    assert_eq!(follower.looks(2.0), Some((Sign::Well, false)));
    assert!(follower.follow.is_through());
}

/// Chrome looks at it for a moment once all of it is there, and then gives it its name.
#[test]
fn a_download_gets_its_name_at_its_end() {
    let mac = mac();
    mac.runs.write(CHROME, 7, UNNAMED, 10);
    let mut follower = mac.follower(unnamed());
    assert_eq!(follower.looks(0.0), None);
    mac.runs.close(CHROME, 7);
    mac.runs.put(UNNAMED, At::There { file: 7, size: 20 });
    // It asks for a while whether that is safe, and so it is not stuck.
    for second in [1.0, 5.0, 9.0] {
        assert_eq!((follower.looks(second), follower.name()), (None, None));
    }
    mac.runs.put(UNNAMED, At::Gone);
    mac.runs.put("/Downloads/film.mp4", At::There { file: 7, size: 20 });
    assert_eq!(follower.looks(9.2), Some((Sign::Well, false)));
    assert_eq!(follower.name().as_deref(), Some("film.mp4"));
}

/// It broke off, or Chrome asks them whether they want such a file.
#[test]
fn a_download_that_stays_without_a_name_is_stuck() {
    let mac = mac();
    mac.runs.put(UNNAMED, At::There { file: 7, size: 20 });
    let mut follower = mac.follower(unnamed());
    assert_eq!((follower.looks(0.0), follower.looks(14.0)), (None, None));
    assert_eq!(follower.looks(15.0), Some((Sign::Still, false)));
}

/// Chrome deletes what they call off.
#[test]
fn a_download_that_is_deleted_without_a_name_was_called_off() {
    let mac = mac();
    mac.runs.write(CHROME, 7, UNNAMED, 10);
    let mut follower = mac.follower(unnamed());
    assert_eq!(follower.looks(0.0), None);
    mac.runs.close(CHROME, 7);
    assert_eq!(follower.looks(1.0), None);
    assert_eq!(follower.looks(4.0), Some((Sign::Stopped, false)));
    assert_eq!(follower.name(), None);
}

#[test]
fn a_download_ends_with_its_browser() {
    let mac = mac();
    mac.runs.write(CHROME, 7, FILM, 10);
    mac.runs.put(FILM, At::There { file: 7, size: 10 });
    let mut follower = mac.follower(film());
    assert_eq!(follower.looks(0.0), None);
    mac.runs.end(CHROME, Exit::Well, None);
    mac.runs.write(CHROME, 7, FILM, 10);
    assert_eq!(follower.looks(1.0), None, "a file is closed for a moment");
    assert_eq!(follower.looks(4.0), Some((Sign::Still, false)));
}

#[test]
fn a_command_is_told_as_it_ended() {
    for (exit, sign) in [
        (Exit::Well, Sign::Well),
        (Exit::Badly, Sign::Badly),
        (Exit::Stopped, Sign::Stopped),
    ] {
        let mac = mac();
        let [shell, tests] = mac.types(3, "dardo", &["cargo", "test"]);
        let mut follower = mac.follower(Thing::Command {
            shell,
            programs: vec![tests],
        });
        assert_eq!(follower.looks(0.0), None);
        mac.runs.end(tests.pid, exit, Some(shell.pid));
        assert_eq!(follower.looks(1.0), None, "the next one of its line may begin");
        assert_eq!(follower.looks(2.0), Some((sign, false)));
    }
}

/// `cargo build && cargo test`: the second has to be heard as well.
#[test]
fn each_program_of_a_line_is_heard() {
    let mac = mac();
    let [shell, build] = mac.types(3, "dardo", &["cargo", "build"]);
    let mut follower = mac.follower(Thing::Command {
        shell,
        programs: vec![build],
    });
    assert_eq!(follower.looks(0.0), None);
    mac.runs.end(build.pid, Exit::Well, None);
    let tests = mac
        .runs
        .begin_in(900, shell.pid, 900, Some([3, 900]), &["cargo", "test"]);
    for second in 1..5 {
        assert_eq!(follower.looks(f64::from(second)), None);
    }
    mac.runs.end(tests.pid, Exit::Badly, Some(shell.pid));
    assert_eq!(follower.looks(5.0), None);
    assert_eq!(follower.looks(6.0), Some((Sign::Badly, false)));
}

#[test]
fn a_program_says_itself_how_it_ended() {
    let mac = mac();
    let one = mac.runs.begin(500, 1, &["cargo", "test"]);
    mac.runs.works(500, 1);
    let mut follower = mac.follower(Thing::Program(one));
    assert_eq!(follower.looks(0.0), None);
    // It does nothing any more, for ten minutes.
    assert_eq!(follower.looks(600.0), Some((Sign::Still, false)));
    mac.runs.works(500, 2);
    assert_eq!(follower.looks(601.0), Some((Sign::Moves, false)));
    mac.runs.end(500, Exit::Well, None);
    assert_eq!(follower.looks(602.0), Some((Sign::Well, false)));
}

/// After Dardo was closed for a while: it ended, and nobody heard how.
#[test]
fn what_ended_before_anybody_listened_is_over() {
    let mac = mac();
    let one = mac.runs.begin(500, 1, &["cargo", "test"]);
    mac.runs.end(500, Exit::Badly, None);
    // Another one has its number by now.
    mac.runs.begin(501, 1, &["vim"]);
    let mut follower = mac.follower(Thing::Program(one));
    assert_eq!((follower.looks(0.0), follower.looks(0.5)), (None, None));
    assert_eq!(follower.looks(1.0), Some((Sign::Over, false)));
}

fn tab() -> Thing {
    Thing::Tab {
        app: FakeRuns::born(GHOSTTY),
        words: "Fix the tests".into(),
    }
}

#[test]
fn an_agent_that_rests_for_three_seconds_is_told() {
    let mac = mac();
    mac.shows(GHOSTTY, RIGHT, &[(TESTS, true)]);
    let mut follower = mac.follower(tab());
    assert_eq!(follower.looks(0.0), None);
    // Between two steps.
    mac.shows(GHOSTTY, RIGHT, &[(RESTS, true)]);
    assert_eq!(follower.looks(1.0), None);
    mac.shows(GHOSTTY, RIGHT, &[(TESTS, true)]);
    assert_eq!(follower.looks(2.0), None);
    mac.shows(GHOSTTY, RIGHT, &[(RESTS, false), ("dardo", true)]);
    assert_eq!((follower.looks(3.0), follower.looks(5.0)), (None, None));
    assert_eq!(follower.looks(6.0), Some((Sign::Rests, true)), "behind another tab");
    // Somebody answered it, and it goes on.
    mac.shows(GHOSTTY, RIGHT, &[(TESTS, true)]);
    assert_eq!(follower.looks(7.0), Some((Sign::Moves, false)));
}

#[test]
fn a_tab_whose_app_is_gone_was_stopped() {
    let mac = mac();
    mac.shows(GHOSTTY, RIGHT, &[(TESTS, true)]);
    let mut follower = mac.follower(tab());
    assert_eq!(follower.looks(0.0), None);
    mac.desk.quit(GHOSTTY);
    mac.runs.end(GHOSTTY, Exit::Well, None);
    assert_eq!(follower.looks(1.0), None);
    assert_eq!(follower.looks(4.0), Some((Sign::Stopped, false)));
}

/// An app that hangs has no windows for a while.
#[test]
fn a_tab_that_nobody_can_read_is_given_up_after_a_minute() {
    let mac = mac();
    mac.shows(GHOSTTY, RIGHT, &[(TESTS, true)]);
    let mut follower = mac.follower(tab());
    assert_eq!(follower.looks(0.0), None);
    mac.desk
        .describe(GHOSTTY, FakeElement::new("AXApplication").of(GHOSTTY));
    assert_eq!((follower.looks(1.0), follower.looks(60.0)), (None, None));
    assert_eq!(follower.looks(61.0), Some((Sign::Lost, false)));
}

/// `None`: it said nothing for so long.
/// The tab that is missing in half a list can be the one that they wait for.
#[test]
fn half_a_list_is_no_end() {
    let mac = mac();
    let tabs = [("dardo", true), (TESTS, false)];
    mac.shows(GHOSTTY, RIGHT, &tabs);
    let mut follower = mac.follower(tab());
    assert_eq!(follower.looks(0.0), None);
    mac.shows_slowly(Duration::from_millis(600), GHOSTTY, RIGHT, &tabs);
    assert_eq!((follower.looks(1.0), follower.looks(5.0)), (None, None));
    assert_eq!(follower.looks(62.0), Some((Sign::Silent, false)));
    mac.shows(GHOSTTY, RIGHT, &tabs);
    assert_eq!(follower.looks(63.0), None, "it is there again");
}

type Heard = Receiver<(Sign, bool, Option<String>)>;

fn hears(heard: &Heard, within: Duration) -> Option<(Sign, bool)> {
    let (sign, is_behind, name) = heard.recv_timeout(within).ok()?;
    assert_eq!(name, None);
    Some((sign, is_behind))
}

fn followed(mac: &Mac, thing: &str) -> (Follows, Heard) {
    followed_in(mac, Arc::new(mac.runs.clone()), thing)
}

fn followed_in(mac: &Mac, runs: Arc<dyn Runs>, thing: &str) -> (Follows, Heard) {
    let (told, heard) = channel();
    let tell = move |sign, is_behind, name| {
        let _ = told.send((sign, is_behind, name));
    };
    (follow(mac.desk.clone(), runs, thing, tell), heard)
}

#[test]
fn whoever_follows_it_hears_it_at_once() {
    let mac = mac();
    let one = mac.runs.begin(500, 1, &["cargo", "test"]);
    let (_follows, heard) = followed(&mac, &Thing::Program(one).to_string());
    assert_eq!(hears(&heard, Duration::from_millis(300)), None);
    mac.runs.end(500, Exit::Badly, None);
    assert_eq!(hears(&heard, Duration::from_secs(3)), Some((Sign::Badly, false)));
    assert!(heard.recv().is_err(), "nobody is there any more");
}

#[test]
fn whoever_waits_for_a_download_hears_its_name() {
    let mac = mac();
    mac.runs.write(CHROME, 7, UNNAMED, 10);
    let (_follows, heard) = followed(&mac, &unnamed().to_string());
    assert_eq!(hears(&heard, Duration::from_millis(300)), None);
    mac.runs.put("/Downloads/film.mp4", At::There { file: 7, size: 20 });
    mac.runs.close(CHROME, 7);
    let film = (Sign::Well, false, Some("film.mp4".into()));
    assert_eq!(heard.recv_timeout(Duration::from_secs(3)), Ok(film));
}

/// Written, closed, looked at and called otherwise, or deleted: so a browser does it, and here a test.
#[cfg(target_os = "macos")]
#[test]
fn on_the_disk_of_this_mac_its_number_tells_how_it_ended() {
    use std::os::unix::fs::MetadataExt;

    use dardo_system::Programs;

    let folder = tempfile::tempdir().unwrap();
    let folder = folder.path().canonicalize().unwrap();
    let is_itself = |one: &&dardo_ends::table::Row| one.born.pid == std::process::id() as i32;
    let by = Programs.table().0.iter().find(is_itself).unwrap().born;
    let began = |number: u32| {
        let part = folder.join(format!("Unconfirmed {number}.crdownload"));
        let file = std::fs::File::create(&part).unwrap();
        let thing = Thing::Download {
            by,
            file: file.metadata().unwrap().ino(),
            path: part.to_str().unwrap().into(),
        };
        let (follows, heard) = followed_in(&mac(), Arc::new(Programs), &thing.to_string());
        assert_eq!(hears(&heard, Duration::from_millis(300)), None);
        (part, file, follows, heard)
    };
    let (part, file, _follows, heard) = began(640_340);
    drop(file);
    assert_eq!(
        hears(&heard, Duration::from_millis(1500)),
        None,
        "it can be looked at for a moment"
    );
    std::fs::rename(part, folder.join("film.mp4")).unwrap();
    let film = (Sign::Well, false, Some("film.mp4".into()));
    assert_eq!(heard.recv_timeout(Duration::from_secs(2)), Ok(film));

    let (part, file, _follows, heard) = began(98_425);
    drop(file);
    std::fs::remove_file(part).unwrap();
    assert_eq!(hears(&heard, Duration::from_secs(8)), Some((Sign::Stopped, false)));
}

#[test]
fn what_another_version_wrote_down_is_lost() {
    let mac = mac();
    let (_follows, heard) = followed(&mac, "a balloon");
    assert_eq!(hears(&heard, Duration::from_secs(3)), Some((Sign::Lost, false)));
}

#[test]
fn nobody_looks_any_more_once_it_is_dropped() {
    let mac = mac();
    mac.runs.write(CHROME, 7, FILM, 10);
    let (follows, heard) = followed(&mac, &film().to_string());
    assert_eq!(hears(&heard, Duration::from_millis(1_500)), None);
    drop(follows);
    assert!(heard.recv_timeout(Duration::from_secs(5)).is_err());
    let looks = mac.runs.looks();
    assert!((1..=3).contains(&looks), "once a second: {looks}");
    thread::sleep(Duration::from_millis(1_200));
    assert_eq!(mac.runs.looks(), looks);
}
