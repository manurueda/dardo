//! What is at work on the Mac and ends by itself: files that come in, commands
//! in a terminal, agents in one of its tabs. macOS knows of the files and the
//! commands, and of an agent the title of its tab tells.

use std::cmp::Ordering;
use std::collections::BTreeSet;
use std::time::Duration;

use dardo_ends::file::part;
use dardo_ends::named::{Kind, agent, called, kind_of};
use dardo_ends::table::{Front, Table};
use dardo_ends::thing::{Born, Thing};
use dardo_ends::title::{Mark, read};
use dardo_lines::apps::is_terminal_by_name;
use dardo_lines::called::fit;
use dardo_protocol::ends::{AtWork, Near, WorkKind, Works};
use dardo_system::{App, Desk, Runs, Window};

use crate::open_now::{Open, all_that_is_open};
use crate::tabs::AppWindow;

mod follower;
#[cfg(test)]
mod tests;

pub use follower::{Follows, follow};

/// So many programs that work unseen have a name that fits.
const MOST: usize = 5;

/// So long the apps have to say what is in their windows. They have asked for
/// it and wait, but nobody may tell them that nothing is at work when a busy
/// terminal has only not said it yet.
const SAY_WITHIN: Duration = Duration::from_secs(3);

/// All of it, the nearest to the user first. `of`: what they call it, or
/// nothing. Only by that a program is found that works where nobody sees it.
pub fn at_work(desk: &dyn Desk, runs: &dyn Runs, of: &str) -> Works {
    let now = Now::of(desk, runs);
    let mut all = now.downloads();
    let commands = now.commands();
    all.extend(now.agents(&commands));
    all.extend(commands);
    if !of.is_empty() && !all.iter().any(|one| fit(of, &one.name).is_some()) {
        all.extend(now.unseen(of));
    }
    all.sort_by_key(|one| match one.near {
        Some(Near::Pointed) => 0,
        Some(Near::Front) => 1,
        None => 2,
    });
    let silent = now.silent;
    Works { all, silent }
}

/// All that there is at one moment.
struct Now<'a> {
    runs: &'a dyn Runs,
    table: Table,
    apps: Vec<App>,
    places: Vec<Place>,
    /// Apps of which nobody knows what else they have open.
    silent: Vec<String>,
    front: Option<i32>,
    /// The app whose window is under the pointer.
    under: Option<i32>,
}

/// A tab, or a window without any.
struct Place {
    app: i32,
    title: String,
    near: Option<Near>,
}

impl Now<'_> {
    fn of<'a>(desk: &dyn Desk, runs: &'a dyn Runs) -> Now<'a> {
        let under = desk.clicked(desk.pointer()).filter(Window::is_ordinary);
        let front = desk.front().map(|app| app.pid);
        let (open, silent) = all_that_is_open(desk, SAY_WITHIN);
        Now {
            runs,
            table: runs.table(),
            apps: desk.apps(),
            places: open
                .iter()
                .flat_map(|open| places(desk, open, front, under.as_ref()))
                .collect(),
            silent,
            front,
            under: under.map(|window| window.pid),
        }
    }

    fn born(&self, pid: i32) -> Option<Born> {
        let row = self.table.0.iter().find(|row| row.born.pid == pid)?;
        Some(row.born)
    }

    /// Whose program that is: the app itself, or one that has begun it.
    fn app_of(&self, pid: i32) -> Option<&App> {
        let above = self.table.above(pid);
        let app = |pid: i32| self.apps.iter().find(|app| app.pid == pid);
        app(pid)
            .or_else(|| above.iter().copied().find_map(app))
            .or_else(|| self.app_of_tmux(&above))
    }

    /// What runs in tmux was begun by a program that no app has begun. Another
    /// one of that name shows it in a terminal.
    fn app_of_tmux(&self, above: &[i32]) -> Option<&App> {
        let is_tmux =
            |pid: i32| called(&self.runs.words(pid)).is_some_and(|one| one.name.split(' ').next() == Some("tmux"));
        let server = *above.iter().rev().find(|pid| **pid != 1)?;
        if !is_tmux(server) {
            return None;
        }
        let shows = self.table.0.iter().filter(|row| row.terminal.is_some());
        let mut shows = shows.map(|row| row.born.pid).filter(|pid| *pid != server);
        shows.find_map(|pid| {
            let above = self.table.above(pid);
            let app = self.apps.iter().find(|app| above.contains(&app.pid))?;
            is_tmux(pid).then_some(app)
        })
    }

    /// How near an app is, when nobody knows in which of its windows something is.
    fn near(&self, app: Option<i32>) -> Option<Near> {
        let is = |one: Option<i32>| one.is_some() && one == app;
        is(self.under)
            .then_some(Near::Pointed)
            .or(is(self.front).then_some(Near::Front))
    }

    fn downloads(&self) -> Vec<AtWork> {
        // An agent is none of them: it stays when the file is there.
        let fronts = self.table.fronts().into_iter();
        let commands = fronts.filter(|front| self.command(front).is_some());
        let commands: Vec<Born> = commands.flat_map(|front| front.programs).collect();
        // Of a program that belongs to somebody else nobody hears which files it has.
        let own = self.table.0.iter().filter(|row| row.born.at > 0);
        own.flat_map(|row| {
            let above = self.table.above(row.born.pid);
            // What a command writes is over when the command is.
            let is_of = |one: &Born| one.pid == row.born.pid || above.contains(&one.pid);
            let is_told = commands.iter().any(is_of);
            let files = if is_told {
                vec![]
            } else {
                self.runs.writes(row.born.pid)
            };
            files.into_iter().map(|file| (row.born, file))
        })
        .filter_map(|(by, file)| {
            let part = part(&file.path)?;
            // Another program brings the files of Safari.
            let is_safari = file.path.contains(".download/");
            let safari = || self.apps.iter().find(|app| is_safari && app.name == "Safari");
            let app = self.app_of(by.pid).or_else(safari);
            Some(AtWork {
                kind: WorkKind::Download,
                // Chrome gives most of them a number, and nobody knows them by
                // that.
                size: part.name.is_none().then_some(file.size),
                name: part.name.unwrap_or_default(),
                app: app.map(|app| app.name.clone()),
                near: self.near(app.map(|app| app.pid)),
                endless: false,
                thing: Thing::Download {
                    by,
                    file: file.file,
                    path: file.path,
                }
                .to_string(),
            })
        })
        .collect()
    }

    fn commands(&self) -> Vec<AtWork> {
        self.table
            .fronts()
            .iter()
            .filter_map(|front| self.command(front))
            .collect()
    }

    /// `None`: that is a shell, an editor or an agent. They wait for the user.
    fn command(&self, front: &Front) -> Option<AtWork> {
        let first = *front.programs.first()?;
        let group: Vec<Vec<String>> = front.group.iter().map(|one| self.runs.words(one.pid)).collect();
        let kind = kind_of(&group);
        if kind == Kind::Talks {
            return None;
        }
        let name = called(&self.runs.words(first.pid))?.name;
        let app = self.app_of(first.pid)?;
        let folder = self.folder(first.pid);
        let thing = match front.shell {
            Some(shell) => Thing::Command {
                shell,
                programs: front.programs.clone(),
            },
            None => Thing::Program(first),
        };
        Some(AtWork {
            thing: thing.to_string(),
            kind: WorkKind::Command,
            near: self.near_of(app, &name, folder.as_deref()),
            name: with(&name, folder.as_deref()),
            size: None,
            app: Some(app.name.clone()),
            endless: kind == Kind::Serves,
        })
    }

    /// The last name of the folder that it works in. Their own is called as
    /// they are, and says nothing.
    fn folder(&self, pid: i32) -> Option<String> {
        let folder = self.runs.folder(pid)?;
        let is_home = std::env::var("HOME").is_ok_and(|home| home == folder);
        let name = folder.rsplit('/').next().filter(|name| !name.is_empty() && !is_home)?;
        Some(name.to_owned())
    }

    /// No terminal says in which of its tabs a command runs. Most have it in the
    /// title, or its folder.
    fn near_of(&self, app: &App, name: &str, folder: Option<&str>) -> Option<Near> {
        let program = name.split(' ').next();
        for word in [Some(name), program, folder].into_iter().flatten() {
            let word = word.to_lowercase();
            let has = |place: &&Place| place.app == app.pid && place.title.to_lowercase().contains(&word);
            let mut has = self.places.iter().filter(has);
            if let (Some(only), None) = (has.next(), has.next()) {
                return only.near;
            }
        }
        self.near(Some(app.pid))
    }

    /// Tabs whose title says that something works there. That can also be one of
    /// the `commands`, which is told by its program.
    fn agents(&self, commands: &[AtWork]) -> Vec<AtWork> {
        let one = |place: &Place| {
            let title = read(&place.title);
            let app = self.apps.iter().find(|app| app.pid == place.app)?;
            let by = self.born(app.pid)?;
            if title.mark != Some(Mark::Works) {
                return None;
            }
            let is_terminal = is_terminal_by_name(&app.name);
            let agents = if is_terminal {
                self.agents_in(app.pid)
            } else {
                BTreeSet::new()
            };
            let is_its = |one: &AtWork| one.app.as_ref() == Some(&app.name);
            if is_terminal && agents.is_empty() && commands.iter().any(is_its) {
                return None;
            }
            // Of two kinds nobody knows which is where.
            let agent = agents.first().copied().filter(|_| agents.len() == 1);
            let name = match (title.words, agent) {
                ("", agent) => agent.unwrap_or(&app.name).to_owned(),
                (words, agent) => with(words, agent),
            };
            let words = title.words.to_owned();
            Some(AtWork {
                thing: Thing::Tab { app: by, words }.to_string(),
                kind: if is_terminal {
                    WorkKind::Command
                } else {
                    WorkKind::Other
                },
                name,
                size: None,
                app: Some(app.name.clone()),
                near: place.near,
                endless: false,
            })
        };
        self.places.iter().filter_map(one).collect()
    }

    /// Which kinds of them run in that terminal.
    fn agents_in(&self, app: i32) -> BTreeSet<&'static str> {
        let fronts = self.table.fronts().into_iter().flat_map(|front| front.group);
        let own = fronts.filter(|one| self.app_of(one.pid).is_some_and(|its| its.pid == app));
        own.filter_map(|one| agent(&self.runs.words(one.pid))).collect()
    }

    /// Programs of that name in no terminal, such as those that an agent runs.
    fn unseen(&self, of: &str) -> Vec<AtWork> {
        let ours = std::process::id() as i32;
        let is_app = |pid: i32| self.apps.iter().any(|app| app.pid == pid);
        let rows = self
            .table
            .0
            .iter()
            .filter(|row| row.born.at > 0 && row.terminal.is_none());
        let rows = rows.filter(|row| !is_app(row.born.pid) && row.born.pid != ours);
        let named = rows.filter_map(|row| Some((row.born, called(&self.runs.words(row.born.pid))?)));
        let found: Vec<_> = named.filter(|(_, one)| fit(of, &one.name).is_some()).collect();
        // `cargo test` begins others of its name. The first of all is the one.
        let is_first = |one: &Born| {
            let above = self.table.above(one.pid);
            !above.contains(&ours) && !found.iter().any(|(other, _)| above.contains(&other.pid))
        };
        let first = found.iter().filter(|(one, _)| is_first(one));
        let one = |(one, called): &(Born, dardo_ends::named::Called)| AtWork {
            thing: Thing::Program(*one).to_string(),
            kind: WorkKind::Command,
            name: with(&called.name, self.folder(one.pid).as_deref()),
            size: None,
            app: self.app_of(one.pid).map(|app| app.name.clone()),
            near: None,
            endless: called.kind == Kind::Serves,
        };
        first.map(one).take(MOST).collect()
    }
}

/// "cargo test (dardo)", "Fix the tests (Claude)".
fn with(name: &str, more: Option<&str>) -> String {
    more.map_or(name.to_owned(), |more| format!("{name} ({more})"))
}

/// The tabs and windows of one app, and which of them the user points at or has
/// in front.
fn places(desk: &dyn Desk, open: &Open, front: Option<i32>, under: Option<&Window>) -> Vec<Place> {
    let app = open.app.pid;
    let under = under.filter(|under| under.pid == app);
    let is_only = open.windows.len() == 1;
    let is_under = |window: &AppWindow| under.is_some_and(|under| is_only || is_that(window, under));
    let numbered = open.windows.iter().enumerate();
    numbered
        .flat_map(|(n, window)| places_in(desk, app, window, front == Some(app) && n == 0, is_under(window)))
        .collect()
}

fn places_in(desk: &dyn Desk, app: i32, window: &AppWindow, is_front: bool, is_under: bool) -> Vec<Place> {
    let near = |is_pointed: bool, is_seen: bool| match () {
        () if is_pointed => Some(Near::Pointed),
        () if is_front && is_seen => Some(Near::Front),
        () => None,
    };
    if window.tabs.is_empty() {
        return vec![Place {
            app,
            title: window.name.clone(),
            near: near(is_under, true),
        }];
    }
    let at = desk.pointer();
    let is_at = |tab: &crate::tabs::Tab| {
        let area = tab.button.facts().and_then(|facts| facts.area);
        area.is_some_and(|area| area.contains(at))
    };
    // The pointer is on the name of a tab, and else on what the one shows that is on.
    let pointed = if is_under {
        window.tabs.iter().position(is_at)
    } else {
        None
    };
    let tabs = window.tabs.iter().enumerate();
    let place = |(n, tab): (usize, &crate::tabs::Tab)| {
        let is_seen = tab.is_on != Some(false);
        let is_pointed = is_under && pointed.map_or(is_seen, |pointed| pointed == n);
        Place {
            app,
            title: tab.name.clone(),
            near: near(is_pointed, is_seen),
        }
    };
    tabs.map(place).collect()
}

/// Accessibility and the window server do not say of each other which window is which: it lies in the same place.
fn is_that(window: &AppWindow, other: &Window) -> bool {
    let area = window.window.facts().and_then(|facts| facts.area);
    let is_close = |one: f64, other: f64| (one - other).abs().total_cmp(&2.0) == Ordering::Less;
    area.is_some_and(|area| {
        let sides = [
            (area.x, other.area.x),
            (area.y, other.area.y),
            (area.w, other.area.w),
            (area.h, other.area.h),
        ];
        sides.into_iter().all(|(one, other)| is_close(one, other))
    })
}
