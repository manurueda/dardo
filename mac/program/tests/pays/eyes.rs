//! What the browsers of this Mac say of a place, from the moment on that a page shows. Nothing is pressed.
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};
use std::{env, fs, thread};

use dardo_eyes::{Scope, under};
use dardo_system::{Attribute, Desk, Facts, Handle, Mapping, Point, Rect, raw_at, raw_names};

use crate::page::{Browser, Server, Who};

pub fn look() {
    let desk: Arc<dyn Desk> = Arc::new(dardo_system::Mac);
    let home = env::home_dir().unwrap();
    let folder = tempfile::tempdir().unwrap();
    let server = Server::open();
    let whos = env::var("PAYS_WHO").unwrap_or_else(|_| "chrome,safari,firefox,edge".into());
    let mut page = 0;
    for who in whos.split(',').filter_map(Who::named).filter(|who| who.is_here()) {
        let pages = [
            ("light", "shop", 0, 0),
            ("10000 rows", "shop", 10_000, 0),
            ("busy for 2 s", "shop", 0, 2000),
            ("in a frame", "frame", 0, 0),
            ("10000 rows in a frame", "frame", 10_000, 0),
        ];
        for (name, path, rows, busy) in pages {
            page += 2;
            first(
                who,
                name,
                [path, &format!("rows={rows}&busy={busy}")],
                page,
                &*desk,
                &server,
                &home,
                folder.path(),
            );
        }
    }
    let _ = fs::remove_dir_all(folder.path());
}

/// A browser that nobody has asked anything, and then the same one on a page that it goes to.
#[expect(clippy::too_many_arguments, reason = "for measuring")]
fn first(who: Who, name: &str, [path, query]: [&str; 2], page: u32, desk: &dyn Desk, server: &Server, home: &Path, folder: &Path) {
    let url = server.url(&format!("/{path}?n={page}&b=pay&{query}"));
    let Some(browser) = Browser::open(who, &url, home, &folder.join(format!("eyes-{page}")), desk) else {
        return println!("EYES | {who:?} does not open");
    };
    if let Some(shown) = waits_for(server, page) {
        says(
            &format!("EYES | {who:?} | {name} | first"),
            desk,
            browser.pid,
            server.place(page).unwrap(),
            shown,
        );
        let next = page + 1;
        server.sends(page, &format!("/{path}?n={next}&b=open&{query}"));
        let place = server.place(page).unwrap();
        // What it says of the page before is the beginning.
        let start = Instant::now();
        let all = asks(
            desk,
            browser.pid,
            place,
            start,
            Duration::from_secs(if query.contains("rows=1") { 12 } else { 7 }),
        );
        let shown = server.told(&format!("shown/{next}")).map(|(at, _)| at);
        let at = shown.map_or(-1, |shown| (shown - start).as_millis() as i64);
        println!("EYES | {who:?} | {name} | goes to another, which shows after {at} ms");
        tell(&all);
    } else {
        println!("EYES | {who:?} | {name} | NO PAGE");
    }
    browser.end(desk);
    thread::sleep(Duration::from_millis(500));
}

fn waits_for(server: &Server, page: u32) -> Option<Instant> {
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(45) {
        if let Some((at, _)) = server.told(&format!("shown/{page}")) {
            return Some(at);
        }
        thread::sleep(Duration::from_millis(3));
    }
    None
}

fn says(head: &str, desk: &dyn Desk, pid: i32, place: Point, shown: Instant) {
    // As the eyes do before they look at an app.
    let role = desk.elements(pid).text("AXRole");
    println!(
        "{head}, it is {role:?}, asked {} ms after it showed, at {place:?}",
        shown.elapsed().as_millis()
    );
    tell(&asks(desk, pid, place, shown, Duration::from_secs(6)));
}

struct Said {
    at: u128,
    took: u128,
    what: String,
}

fn asks(desk: &dyn Desk, pid: i32, place: Point, since: Instant, lasts: Duration) -> Vec<Said> {
    let mut all = vec![];
    let end = Instant::now() + lasts;
    let picture = Mapping {
        width: 1000,
        height: 750,
        display: 1,
        area: Rect::new(0.0, 0.0, 1000.0, 750.0),
    };
    while Instant::now() < end {
        let (at, start) = (since.elapsed().as_millis(), Instant::now());
        let what = match raw_at(pid, place) {
            Ok(found) => chain(&found, place),
            Err(error) => format!("error {error}"),
        };
        all.push(Said {
            at,
            took: start.elapsed().as_millis(),
            what,
        });
        let (at, start) = (since.elapsed().as_millis(), Instant::now());
        let top = desk.elements(pid).under(place);
        let what = top.map_or("nothing".into(), |top| format!("{}{}", itself(&top), chain(&top, place)));
        all.push(Said {
            at,
            took: start.elapsed().as_millis(),
            what: format!("TOP {what}"),
        });
        let (at, start) = (since.elapsed().as_millis(), Instant::now());
        let found = under(desk, Scope::Screen { front: Some(pid) }, place, picture);
        let found = match found {
            Ok(Some(on)) => format!("{} {:?} {:?}", on.role, on.title, on.label),
            Ok(None) => "-".into(),
            Err(why) => format!("{why:?}"),
        };
        all.push(Said {
            at,
            took: start.elapsed().as_millis(),
            what: format!("DARDO {found}"),
        });
        thread::sleep(Duration::from_millis(15));
    }
    all
}

pub fn chain(found: &Handle, place: Point) -> String {
    let all: Vec<(Handle, Facts)> = found.clone().outwards().take(9).collect();
    if all.is_empty() {
        return "an element that says nothing of itself".into();
    }
    let inside = found.ask(&["AXChildren"]).remove(0);
    let inside = match inside {
        Ok(Some(Attribute::Elements(all))) if all.len() == 1 => match all[0].facts() {
            Some(facts) => format!("1: {} {:?}", facts.role, facts.area),
            None => "1 that is gone".into(),
        },
        Ok(Some(Attribute::Elements(all))) => all.len().to_string(),
        other => format!("{other:?}"),
    };
    let one = |(element, facts): &(Handle, Facts)| {
        let name: String = format!("{}{}", facts.title, facts.label).chars().take(16).collect();
        let is_there = facts.area.is_some_and(|area| area.contains(place));
        let mut says = format!(
            "{}{}{}",
            facts.role.trim_start_matches("AX"),
            if is_there { "" } else { "!" },
            name
        );
        if facts.role == "AXWebArea" {
            let more = element.ask(&["AXURL", "AXLoaded", "AXLoadingProgress", "AXElementBusy"]);
            let url = more[0]
                .clone()
                .ok()
                .flatten()
                .and_then(Attribute::text)
                .unwrap_or_default();
            let page = url
                .split("n=")
                .nth(1)
                .and_then(|rest| rest.split('&').next())
                .unwrap_or("?")
                .to_owned();
            says += &format!("[page {page} {:?} {:?} {:?}]", more[1], more[2], more[3]);
        }
        says
    };
    format!(
        "({inside} in it) {}",
        all.iter().map(one).collect::<Vec<_>>().join(" < ")
    )
}

/// All that a box with nothing in it says of itself: a frame has to be told from another.
pub fn itself(top: &Handle) -> String {
    let told = top.ask(&["AXRole", "AXChildren", "AXRoleDescription", "AXSubrole", "AXDOMClassList"]);
    let is_empty = match &told[1] {
        Ok(Some(Attribute::Elements(all))) => all.is_empty(),
        other => !matches!(other, Ok(Some(_))),
    };
    let role = top.text("AXRole").unwrap_or_default();
    if !is_empty || !matches!(&*role, "AXGroup" | "AXScrollArea" | "AXUnknown" | "AXWebArea") {
        return String::new();
    }
    let usual = [
        "AXRole", "AXSubrole", "AXRoleDescription", "AXPosition", "AXSize", "AXParent", "AXChildren", "AXWindow",
        "AXTopLevelUIElement", "AXFrame", "AXEnabled", "AXFocused", "AXTitle", "AXHelp", "AXDescription",
    ];
    let names = raw_names(&**top);
    let names: Vec<&str> = names.iter().map(String::as_str).filter(|name| !usual.contains(name)).collect();
    let described = top.text("AXRoleDescription");
    let keys = top.can_set("AXFocused");
    format!("[{described:?} {:?} keys {keys} does {:?} tells {}] ", top.text("AXSubrole"), top.actions(), names.join(" "))
}

/// The same one after another is one line.
fn tell(all: &[Said]) {
    for name in ["app", "TOP", "DARDO"] {
        let is_of = |said: &&Said| {
            let of = ["TOP", "DARDO"].into_iter().find(|of| said.what.starts_with(of));
            of.unwrap_or("app") == name
        };
        let of: Vec<&Said> = all.iter().filter(is_of).collect();
        let mut first = 0;
        for at in 0..of.len() {
            let is_last = at + 1 == of.len() || of[at + 1].what != of[at].what;
            if is_last {
                let longest = of[first..=at].iter().map(|said| said.took).max().unwrap_or_default();
                let times = at + 1 - first;
                println!(
                    "   {name} {} to {} ms, {times} times, {longest} ms at most: {}",
                    of[first].at, of[at].at, of[at].what
                );
                first = at + 1;
            }
        }
    }
}
