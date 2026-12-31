//! What Dardo.app wrote down about itself.
//!
//! macOS gives a terminal permissions of its own. After an install by somebody
//! else, such as an AI agent, they are often on the terminal while the app has
//! none and "does not take input". So the fixes here are for the app.

use std::path::{Path, PathBuf};
use std::time::Duration;

use dardo_data::{AppCheck, Lack, SOME_APPS_ONLY};
use dardo_providers::{Where, find, split_spec};

/// An agent that installs it must not click there for them.
const FIRST_PAGE: &str = "Only the user can do this: click Allow on the first page of Dardo.app, and say yes each time \
                          macOS asks. If that page is not there, open Dardo.app again.";
/// The permission is there, and it was not enough.
const NO_PICTURE: &str = "macOS lets Dardo see the screen, but no picture came that Dardo can read. What needs none \
                          still works. Quit Dardo and open it again. If that does not help, say “report this”.";

#[derive(Debug)]
pub struct App {
    /// Where it is installed.
    place: Option<PathBuf>,
    /// Its last look at itself, and how long ago that was. It takes one when
    /// it starts and with each request.
    check: Option<(AppCheck, Duration)>,
}

impl App {
    pub fn look(home: &Path) -> App {
        let folders = [PathBuf::from("/Applications"), home.join("Applications")];
        App {
            place: installed(&folders.map(|folder| folder.join("Dardo.app"))),
            check: AppCheck::load(home),
        }
    }

    pub fn is_here(&self) -> bool {
        self.place.is_some() || self.check.is_some()
    }

    /// Something in it does not work, which can be that the speech model did not come.
    pub fn has_a_problem(&self) -> bool {
        self.check.as_ref().is_some_and(|(check, _)| check.problem.is_some())
    }

    /// The model the user picked in it, when it said so.
    pub fn model(&self) -> Option<&str> {
        self.check.as_ref().map(|(check, _)| &check.model[..])
    }

    /// Whether its first page has a button that installs Claude Code, or has them
    /// sign in to it: it thinks with that unless they pick another model.
    pub fn brings_claude(&self) -> bool {
        let is_claude = |model| split_spec(model).0 == "claude-code";
        self.is_here() && self.model().is_none_or(is_claude)
    }

    pub fn lines(&self) -> Vec<String> {
        let Some((check, age)) = &self.check else {
            return vec![match &self.place {
                Some(app) => format!("Dardo.app at {}: no check recorded yet.", app.display()),
                None => "Dardo.app: not found in /Applications or ~/Applications.".into(),
            }];
        };
        let row = |what, state: &str| format!("  {what:<17} {state}");
        let title = format!(
            "Dardo.app's own permissions (recorded by the app {}, {}):",
            ago(*age),
            check.app.display()
        );
        let granted = Lack::ALL.map(|lack| {
            let state = match lack {
                _ if check.lacks.contains(&lack) => "MISSING",
                Lack::Screen if check.no_picture => "NO PICTURE",
                Lack::Accessibility if check.some_apps_only => "ONLY SOME APPS",
                _ => "ok",
            };
            row(lack.name(), state)
        });
        let problem = check.shortcut_problem.as_ref();
        let shortcut = problem.map_or("ok".into(), |problem| format!("NOT WORKING: {problem}"));
        [title]
            .into_iter()
            .chain(granted)
            .chain([row("Talk shortcut", &shortcut)])
            .collect()
    }

    pub fn fixes(&self) -> Vec<String> {
        let Some((check, _)) = &self.check else {
            let open = "Open Dardo.app once (open -a Dardo) so it records its own permissions, then run this \
                        again.";
            return self.place.iter().map(|_| open.into()).collect();
        };
        // That page brings all that macOS has to allow.
        let first_page = check.asks.then(|| FIRST_PAGE.to_owned());
        let lacks = check.lacks.iter().filter(|_| !check.asks);
        let lacks = lacks.map(|lack| lack.fix().to_owned());
        let some_apps = check.some_apps_only.then(|| SOME_APPS_ONLY.to_owned());
        let no_picture = check.no_picture.then(|| NO_PICTURE.to_owned());
        let problem = check.problem.iter().map(|problem| format!("Dardo.app says: {problem}"));
        // One thing can stop both, and it is put right once.
        let is_said = |why: &&String| check.problem.as_ref().is_some_and(|problem| problem.contains(&***why));
        let shortcut = check
            .shortcut_problem
            .iter()
            .filter(|why| !is_said(why))
            .map(|problem| {
                format!(
                    "Dardo.app's talk shortcut does not work. Pick another in the menu of Dardo, or put this right: \
                 {problem}"
                )
            });
        let key = check.missing_key.iter().map(|key| {
            let model = &check.model;
            let needs = match find(&split_spec(model).0) {
                Some(provider) => provider.no_key(Where::default()).to_string(),
                None => format!("It needs {key}."),
            };
            format!("Dardo.app uses {model}. {needs}")
        });
        let access = first_page.into_iter().chain(lacks).chain(some_apps).chain(no_picture);
        access.chain(problem).chain(shortcut).chain(key).collect()
    }
}

fn installed(places: &[PathBuf]) -> Option<PathBuf> {
    places.iter().find(|place| place.is_dir()).cloned()
}

fn ago(age: Duration) -> String {
    let seconds = age.as_secs();
    let in_units_of = |unit: u64| (seconds + unit / 2) / unit;
    match seconds {
        0..90 => "just now".into(),
        90..5_400 => format!("{} min ago", in_units_of(60)),
        5_400..129_600 => format!("{} h ago", in_units_of(3_600)),
        _ => format!("{} days ago", in_units_of(86_400)),
    }
}

#[cfg(test)]
pub mod testing {
    use super::*;

    /// The app, which wrote this 3 minutes ago.
    pub fn app(change: impl FnOnce(&mut AppCheck)) -> App {
        let mut check = AppCheck {
            app: "/Applications/Dardo.app".into(),
            asks: false,
            lacks: [].into(),
            some_apps_only: false,
            no_picture: false,
            problem: None,
            shortcut_problem: None,
            model: "openai:gpt-6-luna".into(),
            missing_key: None,
        };
        change(&mut check);
        App {
            place: None,
            check: Some((check, Duration::from_secs(180))),
        }
    }

    pub fn nowhere() -> App {
        App {
            place: None,
            check: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::testing::{app, nowhere};
    use super::*;

    #[test]
    fn an_app_that_may_do_all_needs_no_fix() {
        let app = app(|_| {});
        assert_eq!(
            app.lines(),
            [
                "Dardo.app's own permissions (recorded by the app 3 min ago, /Applications/Dardo.app):",
                "  Screen Recording  ok",
                "  Accessibility     ok",
                "  Microphone        ok",
                "  Talk shortcut     ok",
            ]
        );
        assert_eq!(app.fixes(), [""; 0]);
        assert!(app.is_here());
        assert_eq!(app.model(), Some("openai:gpt-6-luna"));
        assert!(!app.brings_claude());
    }

    #[test]
    fn what_is_missing_has_a_fix() {
        let app = app(|check| {
            check.lacks = [Lack::Microphone, Lack::Screen].into();
            check.shortcut_problem = Some("⌥Space is already used by another app.".into());
            check.missing_key = Some("OPENAI_API_KEY".into());
        });
        assert_eq!(
            app.lines()[1..],
            [
                "  Screen Recording  MISSING",
                "  Accessibility     ok",
                "  Microphone        MISSING",
                "  Talk shortcut     NOT WORKING: ⌥Space is already used by another app.",
            ]
        );
        assert_eq!(
            app.fixes(),
            [
                Lack::Screen.fix(),
                Lack::Microphone.fix(),
                "Dardo.app's talk shortcut does not work. Pick another in the menu of Dardo, or put this right: \
                 ⌥Space is already used by another app.",
                "Dardo.app uses openai:gpt-6-luna. OpenAI needs a key. Type “dardo key openai” in a terminal, then \
                 start Dardo again.",
            ]
        );
    }

    #[test]
    fn an_app_that_may_use_only_some_apps_is_not_ok() {
        let app = app(|check| check.some_apps_only = true);
        assert_eq!(app.lines()[2], "  Accessibility     ONLY SOME APPS");
        assert_eq!(app.fixes(), [SOME_APPS_ONLY]);
    }

    #[test]
    fn an_app_that_gets_no_picture_is_not_ok() {
        let app = app(|check| check.no_picture = true);
        assert_eq!(app.lines()[1], "  Screen Recording  NO PICTURE");
        assert_eq!(app.fixes(), [NO_PICTURE]);
    }

    /// Nobody can click there for them, and nothing is to be changed by hand in
    /// the settings of macOS.
    #[test]
    fn before_they_agree_there_is_one_page_for_it_all() {
        let app = app(|check| (check.asks, check.lacks) = (true, Lack::ALL.into()));
        assert_eq!(app.lines()[2], "  Accessibility     MISSING");
        assert_eq!(app.fixes(), [FIRST_PAGE]);
    }

    #[test]
    fn what_stops_an_app_that_may_do_all_is_in_its_own_words() {
        let app = app(|check| check.problem = Some("The brain does not start.".into()));
        assert_eq!(app.fixes(), ["Dardo.app says: The brain does not start."]);
    }

    #[test]
    fn what_stops_it_and_its_shortcut_is_said_once() {
        let app = app(|check| {
            check.problem = Some("Dardo could not stop for you: It hears no key.".into());
            check.shortcut_problem = Some("It hears no key.".into());
        });
        assert_eq!(
            app.fixes(),
            ["Dardo.app says: Dardo could not stop for you: It hears no key."]
        );
    }

    #[test]
    fn an_app_that_never_looked_at_itself_has_to_be_opened_once() {
        let home = tempfile::tempdir().unwrap();
        let place = home.path().join("Applications/Dardo.app");
        let places = [home.path().join("nowhere"), place.clone()];
        assert_eq!(installed(&places), None);
        fs::create_dir_all(&place).unwrap();
        assert_eq!(installed(&places), Some(place.clone()));

        let app = App {
            place: Some(place.clone()),
            check: None,
        };
        assert_eq!(
            app.lines(),
            [format!("Dardo.app at {}: no check recorded yet.", place.display())]
        );
        assert_eq!(
            app.fixes(),
            ["Open Dardo.app once (open -a Dardo) so it records its own permissions, then run this again."]
        );
        assert_eq!(
            nowhere().lines(),
            ["Dardo.app: not found in /Applications or ~/Applications."]
        );
        assert_eq!(nowhere().fixes(), [""; 0]);
        assert!(app.brings_claude() && !nowhere().brings_claude());
        assert!(!nowhere().is_here());
    }

    #[test]
    fn an_age_is_in_the_unit_that_fits() {
        for (seconds, words) in [
            (89, "just now"),
            (90, "2 min ago"),
            (5_399, "90 min ago"),
            (5_400, "2 h ago"),
            (129_600, "2 days ago"),
        ] {
            assert_eq!(ago(Duration::from_secs(seconds)), words);
        }
    }
}
