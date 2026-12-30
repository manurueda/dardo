//! Which of all that is at work the user means.

use dardo_lines::apps::is_terminal_by_name;
use dardo_lines::called::fit;
use dardo_protocol::ends::{AtWork, Near, WorkKind};

use crate::named::fetches;

/// What they said of it, as far as they did.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Said<'a> {
    pub kind: Option<WorkKind>,
    /// Some of the words of its name.
    pub name: Option<&'a str>,
    pub app: Option<&'a str>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Meant<'a> {
    One(&'a AtWork),
    /// They have to say which of these.
    Several(Vec<&'a AtWork>),
    /// Nothing that is at work is what they said. Then nothing is taken for
    /// it: they would hear that it is over when something else is.
    None,
}

pub fn meant<'a>(all: &'a [AtWork], said: Said<'_>) -> Meant<'a> {
    let mut left: Vec<&AtWork> = all.iter().collect();
    // Some have their downloads in the terminal: "ollama pull".
    let is_download = |one: &AtWork| said.kind == Some(WorkKind::Download) && fetches(&one.name);
    left.retain(|one| said.kind.is_none_or(|kind| one.kind == kind) || is_download(one));
    if let Some(app) = said.app {
        left.retain(|one| is_in(one, app));
    }
    if let Some(name) = said.name {
        let best = left.iter().filter_map(|one| fit(name, &one.name)).min();
        left.retain(|one| best.is_some() && fit(name, &one.name) == best);
    }
    let near = |near| {
        left.iter()
            .copied()
            .filter(|one| one.near == Some(near))
            .collect::<Vec<_>>()
    };
    for some in [near(Near::Pointed), near(Near::Front)] {
        if let Some(meant) = the_one(&some) {
            return meant;
        }
    }
    // "Tell me when it is over": it is something that they see, and no
    // download of which they do not think.
    if said == Said::default() && left.len() == 1 {
        return Meant::None;
    }
    the_one(&left).unwrap_or(Meant::None)
}

/// `None`: there is none. A server is meant only when nothing else can be.
fn the_one<'a>(some: &[&'a AtWork]) -> Option<Meant<'a>> {
    let ends: Vec<&AtWork> = some.iter().copied().filter(|one| !one.endless).collect();
    match (&*ends, some) {
        ([], []) => None,
        ([one], _) | ([], [one]) => Some(Meant::One(one)),
        ([], several) => Some(Meant::Several(several.to_vec())),
        _ => Some(Meant::Several(ends)),
    }
}

/// The first of the apps that have not said all which can have what they mean:
/// nobody knows whether that is at work. A download its file tells, and no
/// window.
pub fn can_be_in<'a>(silent: &'a [String], said: Said<'_>) -> Option<&'a str> {
    let can = |its: &&String| match (said.kind, said.app) {
        (Some(WorkKind::Download), _) => false,
        (_, Some(app)) => is_named(app, its) || are_terminals(app, its),
        (Some(WorkKind::Command), None) => is_terminal_by_name(its),
        _ => true,
    };
    silent.iter().find(can).map(String::as_str)
}

fn is_in(one: &AtWork, app: &str) -> bool {
    one.app
        .as_deref()
        .is_some_and(|its| is_named(app, its) || are_terminals(app, its) && one.kind == WorkKind::Command)
}

/// "Chrome" is Google Chrome.
fn is_named(app: &str, its: &str) -> bool {
    fit(app, its).is_some() || fit(its, app).is_some()
}

/// "The terminal" is whichever they have.
fn are_terminals(app: &str, its: &str) -> bool {
    is_terminal_by_name(app) && is_terminal_by_name(its)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn of_the_silent_apps_it_is_the_one_that_can_have_it() {
        let silent = ["Google Chrome", "Ghostty"].map(String::from);
        let of = |kind, app| {
            let said = Said { kind, name: None, app };
            can_be_in(&silent, said)
        };
        let command = Some(WorkKind::Command);
        assert_eq!(of(None, None), Some("Google Chrome"));
        assert_eq!(of(command, None), Some("Ghostty"));
        assert_eq!(of(command, Some("terminal")), Some("Ghostty"));
        assert_eq!(of(None, Some("Chrome")), Some("Google Chrome"));
        assert_eq!(of(None, Some("Safari")), None, "it has said all");
        assert_eq!(of(Some(WorkKind::Download), Some("Chrome")), None, "its file tells");
    }

    fn one(kind: WorkKind, name: &str, app: &str) -> AtWork {
        AtWork {
            thing: name.into(),
            kind,
            name: name.into(),
            size: None,
            app: Some(app.into()),
            near: None,
            endless: false,
        }
    }

    fn download(name: &str, app: &str) -> AtWork {
        one(WorkKind::Download, name, app)
    }

    fn command(name: &str) -> AtWork {
        one(WorkKind::Command, name, "Ghostty")
    }

    fn near(near: Near, one: AtWork) -> AtWork {
        AtWork {
            near: Some(near),
            ..one
        }
    }

    fn server(one: AtWork) -> AtWork {
        AtWork { endless: true, ..one }
    }

    const NOTHING: Said<'static> = Said {
        kind: None,
        name: None,
        app: None,
    };
    const DOWNLOAD: Said<'static> = Said {
        kind: Some(WorkKind::Download),
        ..NOTHING
    };
    const COMMAND: Said<'static> = Said {
        kind: Some(WorkKind::Command),
        ..NOTHING
    };

    /// The names of those that can be meant.
    fn names(all: &[AtWork], said: Said<'_>) -> Vec<String> {
        match meant(all, said) {
            Meant::One(one) => vec![one.name.clone()],
            Meant::Several(several) => several.iter().map(|one| one.name.clone()).collect(),
            Meant::None => vec![],
        }
    }

    #[test]
    fn the_only_one_of_what_they_said_is_the_one() {
        let all = [download("film.mp4", "Google Chrome"), command("cargo test (dardo)")];
        assert_eq!(names(&all, DOWNLOAD), ["film.mp4"]);
        assert_eq!(names(&all, COMMAND), ["cargo test (dardo)"]);
        assert_eq!(names(&all[1..], DOWNLOAD), [""; 0], "the tests are no download");
        assert_eq!(names(&[], DOWNLOAD), [""; 0]);
    }

    #[test]
    fn a_download_can_be_a_command() {
        let all = [command("ollama pull (models)"), command("cargo test (dardo)")];
        assert_eq!(names(&all, DOWNLOAD), ["ollama pull (models)"]);
        let both = [all[0].clone(), download("film.mp4", "Google Chrome")];
        assert_eq!(names(&both, DOWNLOAD), ["ollama pull (models)", "film.mp4"]);
    }

    #[test]
    fn of_several_they_say_which_unless_they_point_at_one() {
        let two = [download("film.mp4", "Google Chrome"), download("report.pdf", "Safari")];
        assert_eq!(names(&two, DOWNLOAD), ["film.mp4", "report.pdf"]);
        for place in [Near::Pointed, Near::Front] {
            let all = [two[0].clone(), near(place, two[1].clone())];
            assert_eq!(names(&all, DOWNLOAD), ["report.pdf"], "{place:?}");
            assert_eq!(names(&all, NOTHING), ["report.pdf"], "{place:?}");
        }
        // The pointer says more than what is in front.
        let both = [near(Near::Front, two[0].clone()), near(Near::Pointed, two[1].clone())];
        assert_eq!(names(&both, NOTHING), ["report.pdf"]);
        let front = two.map(|one| near(Near::Front, one));
        assert_eq!(names(&front, NOTHING), ["film.mp4", "report.pdf"]);
    }

    #[test]
    fn it_can_have_a_name_and_an_app() {
        let all = [
            download("film.mp4", "Google Chrome"),
            download("report.pdf", "Google Chrome"),
            command("cargo test (dardo)"),
            command("Fix the tests (Claude)"),
            command("Write to Ada (Claude)"),
        ];
        let called = |name| Said {
            name: Some(name),
            ..NOTHING
        };
        assert_eq!(names(&all, called("report")), ["report.pdf"]);
        assert_eq!(names(&all, called("cargo test")), ["cargo test (dardo)"]);
        assert_eq!(
            names(&all, called("claude")),
            ["Fix the tests (Claude)", "Write to Ada (Claude)"]
        );
        assert_eq!(names(&all, called("invoice")), [""; 0], "that one is through already");
        let app = |app| Said {
            app: Some(app),
            ..NOTHING
        };
        assert_eq!(names(&all, app("Chrome")), ["film.mp4", "report.pdf"]);
        assert_eq!(names(&all, app("Terminal")).len(), 3, "whichever terminal they have");
        assert_eq!(names(&all, app("Final Cut Pro")), [""; 0]);
    }

    #[test]
    fn with_no_word_of_it_only_what_they_see_is_meant() {
        let far = [download("film.mp4", "Google Chrome")];
        assert_eq!(names(&far, NOTHING), [""; 0]);
        // But of several they are asked.
        let two = [far[0].clone(), command("cargo test (dardo)")];
        assert_eq!(names(&two, NOTHING), ["film.mp4", "cargo test (dardo)"]);
    }

    #[test]
    fn a_server_is_meant_only_when_nothing_else_can_be() {
        let all = [server(command("npm run dev (web)")), command("cargo test (dardo)")];
        assert_eq!(names(&all, COMMAND), ["cargo test (dardo)"]);
        assert_eq!(names(&all[..1], COMMAND), ["npm run dev (web)"]);
        let pointed = [near(Near::Pointed, all[0].clone()), all[1].clone()];
        assert_eq!(names(&pointed, COMMAND), ["npm run dev (web)"]);
    }
}
