//! Places of apps at rest: of how many nobody can say what is there, and for how long.
//! Nothing is pressed.

use std::collections::BTreeMap;
use std::path::Path;
use std::process::Command;
use std::sync::Arc;
use std::time::{Duration, Instant};
use std::{env, fs, thread};

use dardo_eyes::{Scope, under};
use dardo_system::{Attribute, Desk, Mapping, Point, raw_at};

use crate::eyes::{chain, itself};
use crate::page::{Browser, Server, Who};

/// So long the brain asks again about a place that nobody can tell of.
const ASKS_FOR: Duration = Duration::from_secs(5);
const ACROSS: u32 = 24;
const DOWN: u32 = 15;
const PAGES: [&str; 9] = [
    "boxes", "more", "hangs", "text", "blank", "drawn", "framed", "pdf", "shop",
];

pub fn look() {
    let desk: Arc<dyn Desk> = Arc::new(dardo_system::Mac);
    let who = env::var("PAYS_WHO").unwrap_or_default();
    match who.as_str() {
        "apps" => apps(&*desk),
        names => {
            let (home, folder) = (env::home_dir().unwrap(), tempfile::tempdir().unwrap());
            let server = Server::open();
            for who in names.split(',').filter_map(Who::named).filter(|who| who.is_here()) {
                pages(who, &*desk, &server, &home, folder.path());
            }
            let _ = fs::remove_dir_all(folder.path());
        }
    }
}

fn apps(desk: &dyn Desk) {
    let all = "Finder,Mail,Notes,System Settings,Calculator,TextEdit,Calendar,Maps,Preview,Terminal";
    let all = env::var("PAYS_APPS").unwrap_or_else(|_| all.into());
    for name in all.split(',') {
        let _ = Command::new("/usr/bin/open").args(["-a", name]).status();
        thread::sleep(Duration::from_secs(9));
        let Some(app) = desk.app(name) else {
            println!("REST | {name} | does not open");
            continue;
        };
        goes_over(desk, name, app.pid);
        if name != "Finder" {
            let _ = Command::new("/bin/kill").arg(app.pid.to_string()).status();
            thread::sleep(Duration::from_millis(700));
        }
    }
}

fn pages(who: Who, desk: &dyn Desk, server: &Server, home: &Path, folder: &Path) {
    let only = env::var("PAYS_PAGES").unwrap_or_default();
    let wanted = |page: &&&str| only.is_empty() || only.split(',').any(|one| one == **page);
    for (nth, page) in PAGES.iter().filter(wanted).enumerate() {
        let url = match *page {
            "shop" => server.url("/shop?n=9000&b=open&rows=300&busy=0"),
            page => server.url(&format!("/rest/{page}")),
        };
        let folder = folder.join(format!("rest-{}-{nth}", who.app()));
        let Some(browser) = Browser::open(who, &url, home, &folder, desk) else {
            println!("REST | {who:?} | {page} | does not open");
            continue;
        };
        thread::sleep(Duration::from_secs(9));
        goes_over(desk, &format!("{who:?} | {page}"), browser.pid);
        browser.end(desk);
        thread::sleep(Duration::from_millis(500));
    }
}

/// All of the screen, with the menu bar and the Dock.
fn goes_over(desk: &dyn Desk, name: &str, pid: i32) {
    // As the eyes do before they look at an app.
    let role = desk.elements(pid).text("AXRole");
    if name.starts_with("Electron") {
        let on = Attribute::Flag(true);
        println!("REST    wakes {}", desk.elements(pid).set("AXManualAccessibility", on));
    }
    thread::sleep(Duration::from_secs(2));
    let display = desk.displays()[0];
    let picture = display.picture_of(display.area, 1000);
    let is_in_front = desk.active().map(|app| app.pid) == Some(pid);
    let windows = desk.windows();
    let window = windows.iter().find(|window| window.pid == pid && window.is_ordinary());
    println!(
        "REST | {name} | {role:?}, in front {is_in_front}, {:?}",
        window.map(|window| window.area)
    );
    let (mut named, mut nameless, mut empty, mut late, mut never) = (0, 0, 0, vec![], vec![]);
    let mut times = vec![];
    // What the app says of a place with nothing in it, how often, and one of them.
    let mut kinds: BTreeMap<String, (usize, Point)> = BTreeMap::new();
    for nth in 0..ACROSS * DOWN {
        let x = f64::from(nth % ACROSS) + 0.5;
        let y = f64::from(nth / ACROSS) + 0.3;
        let x = display.area.x + display.area.w * x / f64::from(ACROSS);
        let y = display.area.y + display.area.h * y / f64::from(DOWN);
        let place = Point::new(x.round(), y.round());
        let asks = || under(desk, Scope::Screen { front: Some(pid) }, place, picture);
        let start = Instant::now();
        let mut told = asks();
        times.push(start.elapsed().as_micros());
        if told.is_err() {
            while told.is_err() && start.elapsed() < ASKS_FOR && never.len() < 6 {
                thread::sleep(Duration::from_millis(50));
                told = asks();
            }
            match &told {
                Ok(_) => late.push(start.elapsed().as_millis()),
                Err(_) => never.push(place),
            }
        }
        match told {
            Ok(Some(on)) if on.title.is_some() || on.label.is_some() => named += 1,
            Ok(Some(_)) => nameless += 1,
            Ok(None) => {
                empty += 1;
                kinds.entry(kind(desk, place, pid)).or_insert((0, place)).0 += 1;
            }
            Err(_) => {}
        }
    }
    times.sort_unstable();
    let at = |share: usize| times[(times.len() - 1) * share / 100] as f64 / 1000.0;
    println!(
        "REST | {name} | {} places | {named} named | {nameless} nameless | {empty} empty | {} late {late:?} | {} never | {:.1} ms, {:.1} of 95, {:.1} at most",
        times.len(),
        late.len(),
        never.len(),
        at(50),
        at(95),
        at(100),
    );
    for (kind, (times, place)) in &kinds {
        println!("REST    empty {times} times, as at {} {}: {kind}", place.x, place.y);
    }
    for place in never.iter().take(6) {
        says(desk, *place, pid, picture);
    }
}

/// The roles from there outwards, with how many are in the innermost one.
fn kind(desk: &dyn Desk, place: Point, front: i32) -> String {
    let pid = desk.app_at(place).unwrap_or(front);
    let app = desk.running(pid).map(|app| app.name).unwrap_or_default();
    let found = match raw_at(pid, place) {
        Ok(found) => found,
        Err(error) => return format!("{app}, error {error}"),
    };
    let inside = match found.ask(&["AXChildren"]).remove(0) {
        Ok(Some(Attribute::Elements(all))) => all.len().to_string(),
        Ok(Some(_)) => "?".into(),
        Ok(None) => "none".into(),
        Err(why) => format!("{why:?}"),
    };
    let roles = found.clone().outwards().take(9).map(|(_, facts)| {
        let subrole = facts.subrole.trim_start_matches("AX");
        format!("{} {subrole}", facts.role.trim_start_matches("AX"))
            .trim()
            .to_owned()
    });
    let roles = roles.collect::<Vec<_>>().join(" < ");
    let told = match roles.starts_with("Group <") && roles.contains("WebArea") {
        true => itself(&found),
        false => String::new(),
    };
    format!("{app}, {inside} in {roles} {told}")
}

fn says(desk: &dyn Desk, place: Point, front: i32, picture: Mapping) {
    let pid = desk.app_at(place).unwrap_or(front);
    let app = desk.running(pid).map(|app| app.name);
    let what = match raw_at(pid, place) {
        Ok(found) => format!("{} {}", itself(&found), chain(&found, place)),
        Err(error) => match desk.elements(pid).under(place) {
            Some(top) => format!("error {error}, {} {}", itself(&top), chain(&top, place)),
            None => format!("error {error}"),
        },
    };
    println!(
        "REST    never at {place:?} of {app:?}: {what} ({:?})",
        picture.in_picture(place)
    );
}
