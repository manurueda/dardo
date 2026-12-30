//! Follows one thing until it is over, on a thread of its own: once a second, and
//! at once when a program ends.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use dardo_ends::command::Command;
use dardo_ends::file::{Download, part};
use dardo_ends::follow::{Exit, Follow, Lasts, Seen, ended};
use dardo_ends::named::{Kind, kind_of};
use dardo_ends::thing::{Born, Thing};
use dardo_ends::title::{Followed, Tab};
use dardo_protocol::ends::Sign;
use dardo_system::{Desk, Exits, Runs, tidy_after};

use crate::tabs::{SAYS_ALL_WITHIN, all_windows_of};

const NAP: Duration = Duration::from_secs(1);
/// While it seems to be over and that is not certain yet.
const SHORT_NAP: Duration = Duration::from_millis(200);

/// Somebody follows a thing for as long as this is held.
pub struct Follows(Arc<AtomicBool>);

impl Drop for Follows {
    fn drop(&mut self) {
        self.0.store(true, Ordering::Relaxed);
    }
}

/// `tell` hears what happens there, whether another tab hides it by then, and
/// of a download that is whole what its file is called now.
pub fn follow(
    desk: Arc<dyn Desk>,
    runs: Arc<dyn Runs>,
    thing: &str,
    tell: impl Fn(Sign, bool, Option<String>) + Send + Sync + 'static,
) -> Follows {
    let is_dropped = Arc::new(AtomicBool::new(false));
    let follows = Follows(is_dropped.clone());
    let tell = Arc::new(tell);
    // Another version of Dardo may have written that down.
    let Ok(thing) = thing.parse::<Thing>() else {
        tell(Sign::Lost, false, None);
        return follows;
    };
    let told = tell.clone();
    let work = move || {
        #[cfg(target_os = "macos")]
        // SAFETY: it changes this thread only.
        unsafe {
            libc::pthread_set_qos_class_self_np(libc::qos_class_t::QOS_CLASS_UTILITY, 0);
        }
        let mut follower = Follower::new(&*desk, &*runs, thing);
        let began = Instant::now();
        while !is_dropped.load(Ordering::Relaxed) {
            // The clock of `Instant` stands still while the Mac sleeps.
            if let Some((sign, is_behind)) = tidy_after(|| follower.looks(began.elapsed().as_secs_f64())) {
                told(sign, is_behind, follower.name());
            }
            if follower.follow.is_through() {
                return;
            }
            follower.rests();
        }
    };
    if thread::Builder::new().name("ends".into()).spawn(work).is_err() {
        tell(Sign::Lost, false, None);
    }
    follows
}

pub(super) struct Follower<'a> {
    desk: &'a dyn Desk,
    runs: &'a dyn Runs,
    what: What,
    pub(super) follow: Follow,
}

enum What {
    File {
        by: Born,
        file: Download,
    },
    Line(Command, Box<dyn Exits>),
    Program {
        one: Born,
        exit: Option<Exit>,
        exits: Box<dyn Exits>,
    },
    Tab {
        app: Born,
        tab: Followed,
    },
}

impl<'a> Follower<'a> {
    pub(super) fn new(desk: &'a dyn Desk, runs: &'a dyn Runs, thing: Thing) -> Follower<'a> {
        // A file is closed for a moment before it gets its name, an agent rests
        // between two steps, and a line of the shell between two programs.
        let (well, any) = match thing {
            Thing::Download { .. } => (0.0, 3.0),
            Thing::Command { .. } => (1.0, 1.0),
            Thing::Program(_) => (0.0, 1.0),
            Thing::Tab { .. } => (3.0, 3.0),
        };
        // Before Chrome gives a file its name it asks whether that is safe, for
        // up to 7 s where nobody answers. Those with a name have none to wait for.
        let is_unnamed = |path: &str| part(path).is_some_and(|part| part.name.is_none());
        let still = match &thing {
            Thing::Download { path, .. } if is_unnamed(path) => 15.0,
            _ => any,
        };
        let what = match thing {
            Thing::Download { by, file, path } => What::File {
                by,
                file: Download::new(file, &path),
            },
            Thing::Command { shell, programs } => What::Line(Command::new(shell, &programs), runs.exits()),
            Thing::Program(one) => What::Program {
                one,
                exit: None,
                exits: runs.exits(),
            },
            Thing::Tab { app, words } => What::Tab {
                app,
                tab: Followed::new(&words),
            },
        };
        let mut follower = Follower {
            desk,
            runs,
            what,
            follow: Follow::new(Lasts { well, any, still }),
        };
        follower.listens();
        follower
    }

    /// What is worth a word now, and whether another tab is in front of it.
    pub(super) fn looks(&mut self, now: f64) -> Option<(Sign, bool)> {
        self.hears(Duration::ZERO);
        let (seen, is_behind) = self.sees();
        // The next program of a line can end as well.
        self.listens();
        Some((self.follow.sees(seen, now)?, is_behind))
    }

    /// Of a download that is whole, what it is called.
    pub(super) fn name(&self) -> Option<String> {
        match &self.what {
            What::File { file, .. } => file.name().map(str::to_owned),
            What::Line(..) | What::Program { .. } | What::Tab { .. } => None,
        }
    }

    fn rests(&mut self) {
        let nap = if self.follow.is_unsure() { SHORT_NAP } else { NAP };
        match self.what {
            What::Line(..) | What::Program { .. } => self.hears(nap),
            What::File { .. } | What::Tab { .. } => thread::sleep(nap),
        }
    }

    fn listens(&mut self) {
        match &mut self.what {
            What::Line(command, exits) => command.programs().into_iter().for_each(|one| exits.hear(one)),
            What::Program { one, exits, .. } => exits.hear(*one),
            What::File { .. } | What::Tab { .. } => {}
        }
    }

    fn hears(&mut self, within: Duration) {
        match &mut self.what {
            What::Line(command, exits) => {
                for (one, exit) in exits.next(within) {
                    command.hears(one, exit);
                }
            }
            What::Program { exit, exits, .. } => {
                let heard = exits.next(within).pop();
                *exit = heard.map(|(_, exit)| exit).or(*exit);
            }
            What::File { .. } | What::Tab { .. } => {}
        }
    }

    fn sees(&mut self) -> (Seen, bool) {
        let runs = self.runs;
        let seen = match &mut self.what {
            What::File { by, file } => {
                let open = if runs.lives(*by) { runs.writes(by.pid) } else { vec![] };
                file.sees(&open, |path| runs.at(path), |file, folder| runs.lies(file, folder))
            }
            What::Line(command, _) => {
                let table = runs.table();
                let worked = |all: &[Born]| {
                    let all = table.below(all).into_iter();
                    all.filter_map(|one| runs.worked(one.pid))
                        .reduce(|one, other| one + other)
                };
                let is_work = |one: Born| kind_of(&[runs.words(one.pid)]) == Kind::Ends;
                command.sees(&table, worked, is_work)
            }
            What::Program { one, exit, .. } => match runs.lives(*one) {
                true => Seen::Works(runs.worked(one.pid)),
                false => Seen::Is(ended(&[*exit])),
            },
            What::Tab { app, .. } if !runs.lives(*app) => Seen::Is(Sign::Stopped),
            What::Tab { app, tab } => match tabs_of(self.desk, app.pid) {
                None => Seen::Unsaid,
                Some(tabs) if tabs.is_empty() => Seen::Nothing,
                Some(tabs) => return tab.sees(&tabs),
            },
        };
        (seen, false)
    }
}

/// `None`: the app did not say them all in time. Empty: it has no window.
fn tabs_of(desk: &dyn Desk, app: i32) -> Option<Vec<Tab>> {
    let windows = all_windows_of(&desk.elements(app), Instant::now() + SAYS_ALL_WITHIN)?;
    let tabs = windows.into_iter().flat_map(|window| {
        let own = window.tabs.is_empty().then_some((window.name, None));
        let tabs = window.tabs.into_iter().map(|tab| (tab.name, tab.is_on));
        own.into_iter().chain(tabs)
    });
    Some(tabs.map(|(title, is_on)| Tab { title, is_on }).collect())
}
