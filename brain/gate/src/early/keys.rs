//! What a key does where the keys are. That is known of a few keys in a few apps, and this is the list of them: every
//! other key waits, and so does each of these in another app.

use std::sync::Arc;

use dardo_lines::Element;
use dardo_lines::apps::{is_terminal, is_terminal_by_name};
use dardo_lines::keys::{Key, unside};
use dardo_text::text::{lower, strip};

use super::{Seen, Way};
use crate::fields::is_text_input;

/// By their whole ids, in small letters. That of a page which somebody has installed begins like that of its browser
/// ("com.google.chrome.app.…"), and such a page has keys of its own.
#[rustfmt::skip]
pub(super) const BROWSERS: &[&str] = &[
    "com.apple.safari", "com.apple.safaritechnologypreview", "com.google.chrome", "com.google.chrome.beta",
    "com.google.chrome.canary", "org.chromium.chromium", "org.mozilla.firefox", "org.mozilla.firefoxdeveloperedition",
    "com.microsoft.edgemac", "com.brave.browser", "company.thebrowser.browser", "company.thebrowser.dia",
    "com.operasoftware.opera", "com.vivaldi.vivaldi", "com.duckduckgo.macos.browser", "com.kagi.kagimacos",
    "app.zen-browser.zen", "ai.perplexity.comet",
];

/// `app`: its bundle id.
pub(crate) fn is_browser(app: &str) -> bool {
    BROWSERS.contains(&lower(app).as_str())
}

/// Terminals without keys for tabs, by their ids and by their names. Alacritty has no tabs, and the program in it gets
/// such a key.
const WITHOUT_TABS: [&str; 4] = ["org.alacritty", "alacritty", "co.zeit.hyper", "hyper"];

const FINDER: &str = "com.apple.finder";

/// Where Cmd+N opens a window, a note, a table, a mail or a message with nothing in it. In a calendar and in an address
/// book it makes an entry, and others see that at once.
#[rustfmt::skip]
const OPENS_AN_EMPTY_ONE: &[&str] = &[
    FINDER, "com.apple.mail", "com.apple.notes", "com.apple.textedit", "com.apple.iwork.pages", "com.microsoft.word",
    "com.apple.iwork.numbers", "com.microsoft.excel", "com.apple.mobilesms", "com.microsoft.outlook",
    "com.tinyspeck.slackmacgap",
];

/// Of the keys for the computer those after which nobody hears more than before. They still talk, so the microphone would
/// hear a song as well: its words get into what they ask for, and as long as it sings nobody hears that they have finished.
/// Nobody tells this rule whether something plays or whether the sound is off already, so Play and Mute can do the opposite
/// of what they are pressed for.
const MAKES_NO_SOUND: [&str; 3] = ["volumedown", "brightnessup", "brightnessdown"];

/// So many steps of one of these for one order. Sixteen are all the way, and then they hear nothing any more, or see
/// nothing.
const STEPS: usize = 3;

/// Who gets the keys.
#[derive(PartialEq)]
enum App {
    Browser,
    Terminal {
        has_tabs: bool,
    },
    /// By its id, in small letters.
    Other(String),
}

impl App {
    /// `None`: nobody knows, or it can be one of two.
    fn of(seen: &Seen) -> Option<App> {
        let Some(first) = seen.on.first() else {
            return App::by_name(seen.app?);
        };
        let is_one = seen.on.iter().all(|on| on.app() == first.app());
        let id = lower(first.app().filter(|_| is_one)?);
        Some(match () {
            () if BROWSERS.contains(&id.as_str()) => App::Browser,
            () if is_terminal(&id) => App::terminal(&id),
            () => App::Other(id),
        })
    }

    /// Of the one in front, when nobody knows what in it has the keys. A terminal hears its own before anything in it does.
    /// In a browser it can be a text of a page.
    fn by_name(name: &str) -> Option<App> {
        is_terminal_by_name(name).then(|| App::terminal(&lower(strip(name))))
    }

    /// `called`: its id or its name, in small letters.
    fn terminal(called: &str) -> App {
        App::Terminal {
            has_tabs: !WITHOUT_TABS.contains(&called),
        }
    }

    fn has_tabs(&self) -> bool {
        matches!(self, App::Browser | App::Terminal { has_tabs: true })
    }

    fn is_one_of(&self, ids: &[&str]) -> bool {
        matches!(self, App::Other(id) if ids.contains(&id.as_str()))
    }
}

/// `None`: it waits. Many keys are not here for a reason: Return sends, Space presses what has the keys, Escape throws a
/// draft away, an arrow turns up a number, Cmd+K clears a terminal. Cmd+L, the keys for the next tab and those for a page up
/// or down go to the page or the program in a terminal first, and some do something else with them. `open`, `tab` and
/// `scroll` do the same.
pub(super) fn way(pressed: &[Key], seen: &Seen) -> Option<Way> {
    // It goes to the computer, whatever has the keys. "volumedown+volumedown" is two steps.
    if let [key, more @ ..] = pressed
        && MAKES_NO_SOUND.contains(key)
        && more.iter().all(|other| other == key)
    {
        let steps = |keys: &[Key]| keys.iter().filter(|other| *other == key).count();
        let before: usize = seen.before.iter().map(|ran| steps(ran.cmd.keys())).sum();
        return (before + pressed.len() <= STEPS).then_some(Way::Plays);
    }
    // A question and a menu take the keys for themselves.
    let takes_them = |on: &Arc<Element>| {
        !on.dialog.is_empty() || !on.layer.is_empty() || matches!(on.role.as_str(), "AXMenu" | "AXMenuItem")
    };
    if seen.on.iter().any(takes_them) {
        return None;
    }
    let app = App::of(seen)?;
    // A field of a page can keep what is in it as soon as it is left, half a word as well.
    let is_a_text = |on: &Arc<Element>| is_text_input(on) || on.takes_text == Some(true);
    if app == App::Browser && seen.on.iter().any(is_a_text) {
        return None;
    }
    let mut down: Vec<&str> = pressed.iter().map(|key| unside(key)).collect();
    down.sort_unstable();
    match down[..] {
        ["1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9", "cmd"] if app.has_tabs() => Some(Way::GoesTo),
        ["cmd", "t"] if app.has_tabs() || app.is_one_of(&[FINDER]) => Some(Way::Opens),
        ["cmd", "n"] if app.is_one_of(OPENS_AN_EMPTY_ONE) || !matches!(app, App::Other(_)) => Some(Way::Opens),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use dardo_lines::keys::combo;

    use super::*;
    use crate::early::Ran;
    use crate::keys::Held;
    use crate::testing::{element, line, seen};

    const CHROME: &str = "com.google.Chrome";
    const TERMINAL: &str = "com.apple.Terminal";
    /// Of a page that was installed as an app.
    const INSTALLED: &str = "com.google.Chrome.app.board";
    /// Every row of the table but the one for the computer itself, in a browser.
    const KNOWN: [&str; 3] = ["cmd+1", "cmd+t", "cmd+n"];

    fn page(app: &str) -> Element {
        Element {
            app: app.into(),
            ..element("AXWebArea", "Timetable")
        }
    }

    /// What the keys do when all of these may have them.
    fn on(keys: &str, on: &[Element]) -> Option<Way> {
        let on: Vec<Arc<Element>> = on.iter().cloned().map(Arc::new).collect();
        way(&combo(keys, false).unwrap(), &seen(&on, &Held::default()))
    }

    /// What they do when nobody knows what has them.
    fn in_front(keys: &str, app: Option<&str>) -> Option<Way> {
        let held = Held::default();
        way(
            &combo(keys, false).unwrap(),
            &Seen {
                app,
                ..seen(&[], &held)
            },
        )
    }

    #[test]
    fn a_key_for_the_computer_works_everywhere_when_nobody_hears_more_after_it() {
        let question = Element {
            dialog: "Delete the note?".into(),
            ..page("com.apple.Notes")
        };
        for keys in ["volumedown", "brightnessup", "brightnessdown", "volumedown+volumedown"] {
            assert_eq!(on(keys, std::slice::from_ref(&question)), Some(Way::Plays), "{keys}");
            assert_eq!(in_front(keys, None), Some(Way::Plays), "{keys}");
        }
        for keys in [
            "volumeup",
            "mute",
            "playpause",
            "nexttrack",
            "previoustrack",
            "volumeup+volumeup",
            "volumedown+volumeup",
            "cmd+volumedown",
            "shift+option+volumedown",
            "brightnessup+brightnessdown",
            "volumedown+a",
        ] {
            assert_eq!(on(keys, &[page(CHROME)]), None, "{keys}");
            assert_eq!(in_front(keys, None), None, "{keys}");
        }
    }

    #[test]
    fn it_goes_three_steps_for_one_order_and_no_more() {
        let held = Held::default();
        let after = |before: &[&str], keys: &str| {
            let ran = |text: &&str| Ran {
                cmd: line(text),
                on: vec![],
            };
            let before: Vec<Ran> = before.iter().map(ran).collect();
            let seen = Seen {
                before: &before,
                ..seen(&[], &held)
            };
            way(&combo(keys, false).unwrap(), &seen).is_some()
        };
        let (one, two) = ("press volumedown", "press volumedown+volumedown");
        assert!(after(&[one, one], "volumedown") && after(&[two], "volumedown"));
        assert!(!after(&[one, one, one], "volumedown") && !after(&[one, one], "volumedown+volumedown"));
        assert!(!after(&[], "volumedown+volumedown+volumedown+volumedown"));
        // Each key has its own.
        assert!(after(&[one, "open \"Notes\"", two], "brightnessdown"));
    }

    #[test]
    fn a_key_is_known_in_the_apps_of_its_row_and_in_no_other() {
        let empty = [
            CHROME,
            TERMINAL,
            "org.alacritty",
            "co.zeit.hyper",
            "com.apple.finder",
            "com.apple.mail",
            "com.apple.Notes",
            "com.apple.TextEdit",
            "com.apple.iWork.Pages",
            "com.apple.iWork.Numbers",
            "com.microsoft.Word",
            "com.microsoft.Excel",
            "com.apple.MobileSMS",
            "com.microsoft.Outlook",
            "com.tinyspeck.slackmacgap",
        ];
        type Row<'a> = (&'a [&'a str], Way, &'a [&'a str], &'a [&'a str]);
        let rows: [Row; 3] = [
            (
                &["cmd+1", "9+cmd", "rightcmd+5"],
                Way::GoesTo,
                &[CHROME, "com.apple.Safari", TERMINAL, "com.mitchellh.ghostty"],
                &["org.alacritty", "co.zeit.hyper", "com.apple.finder", INSTALLED, ""],
            ),
            (
                &["cmd+t"],
                Way::Opens,
                &[CHROME, TERMINAL, "com.apple.finder"],
                &["org.alacritty", "co.zeit.hyper", "com.apple.TextEdit", INSTALLED, ""],
            ),
            (
                &["cmd+n"],
                Way::Opens,
                &empty,
                &[
                    "com.apple.iCal",
                    "com.apple.AddressBook",
                    "com.apple.reminders",
                    INSTALLED,
                    "",
                ],
            ),
        ];
        for (keys, way, there, elsewhere) in rows {
            for keys in keys {
                for app in there {
                    assert_eq!(on(keys, &[page(app)]), Some(way), "{keys} in {app}");
                }
                for app in elsewhere {
                    assert_eq!(on(keys, &[page(app)]), None, "{keys} in {app}");
                }
            }
        }
        for browser in BROWSERS {
            assert_eq!(on("cmd+2", &[page(browser)]), Some(Way::GoesTo), "{browser}");
        }
    }

    #[test]
    fn any_other_key_waits() {
        #[rustfmt::skip]
        const OTHERS: &[&str] = &[
            "return", "space", "escape", "tab", "up", "down", "home", "end", "pageup", "pagedown", "delete", "a", "1",
            "cmd", "cmd+0", "cmd+shift+1", "cmd+option+1", "control+1", "cmd+tab", "control+tab", "control+shift+tab",
            "cmd+[", "cmd+shift+[", "cmd+shift+]", "cmd+shift+t", "cmd+shift+n", "cmd+l", "cmd+option+l", "cmd+k",
            "cmd+r", "cmd+a", "cmd+z", "cmd+w", "cmd+pagedown", "shift+pagedown", "cmd+rightcmd+1",
        ];
        for keys in OTHERS {
            for app in [CHROME, TERMINAL, "com.apple.finder", "com.apple.Notes"] {
                assert_eq!(on(keys, &[page(app)]), None, "{keys} in {app}");
            }
        }
        assert_eq!(way(&[], &seen(&[Arc::new(page(CHROME))], &Held::default())), None);
    }

    #[test]
    fn nobody_goes_from_a_text_of_a_page() {
        let of = |app: &str, role: &str, takes_text: Option<bool>| Element {
            role: role.into(),
            takes_text,
            ..page(app)
        };
        for keys in KNOWN {
            for text in [
                of(CHROME, "AXTextArea", None),
                of(CHROME, "AXTextField", Some(true)),
                of(CHROME, "AXWebArea", Some(true)),
                of(CHROME, "AXGroup", Some(true)),
            ] {
                assert_eq!(on(keys, std::slice::from_ref(&text)), None, "{keys} on {text:?}");
                assert_eq!(on(keys, &[page(CHROME), text]), None, "{keys}");
            }
            assert!(on(keys, &[of(CHROME, "AXWebArea", Some(false))]).is_some(), "{keys}");
            // What stands in a terminal stays there.
            assert!(on(keys, &[of(TERMINAL, "AXTextArea", Some(true))]).is_some(), "{keys}");
        }
    }

    #[test]
    fn all_that_may_have_the_keys_is_of_one_app() {
        for keys in KNOWN {
            assert!(on(keys, &[page(CHROME), page(CHROME)]).is_some(), "{keys}");
            assert_eq!(on(keys, &[page(CHROME), page("com.apple.Safari")]), None, "{keys}");
            assert_eq!(on(keys, &[page(CHROME), page("")]), None, "{keys}");
        }
    }

    #[test]
    fn a_question_and_a_menu_take_the_keys() {
        let with = |change: fn(&mut Element)| {
            let mut on = page(CHROME);
            change(&mut on);
            on
        };
        for keys in KNOWN {
            assert!(on(keys, &[page(CHROME)]).is_some(), "{keys}");
            for in_the_way in [
                with(|on| on.dialog = "Leave this page?".into()),
                with(|on| on.layer = "popover".into()),
                with(|on| on.role = "AXMenu".into()),
                with(|on| on.role = "AXMenuItem".into()),
            ] {
                assert_eq!(on(keys, &[page(CHROME), in_the_way]), None, "{keys}");
            }
        }
    }

    #[test]
    fn by_its_name_only_a_terminal_counts() {
        for (app, keys, way) in [
            ("Terminal", "cmd+2", Some(Way::GoesTo)),
            ("Terminal", "cmd+t", Some(Way::Opens)),
            (" iTerm2 ", "cmd+n", Some(Way::Opens)),
            ("Alacritty", "cmd+n", Some(Way::Opens)),
            ("Alacritty", "cmd+2", None),
            ("Hyper", "cmd+t", None),
            // A text of its page may have the keys.
            ("Safari", "cmd+2", None),
            ("Google Chrome", "cmd+t", None),
            ("Finder", "cmd+t", None),
            ("Mail", "cmd+n", None),
            ("Figma", "cmd+2", None),
        ] {
            assert_eq!(in_front(keys, Some(app)), way, "{keys} in {app}");
        }
        assert_eq!(in_front("cmd+2", None), None);
    }
}
