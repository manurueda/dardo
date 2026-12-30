//! What can run a script that Dardo has written: a button, a menu, a key, the Finder. There is always one more way than
//! anybody thought of. So it is every line but those that are known to run nothing.

use std::collections::BTreeSet;

use dardo_kernel::Platform;
use dardo_lines::keys::has_line_break;
use dardo_lines::{Command, Deed, Element, Hold, Verb};

use crate::combos::Combos;
use crate::fields::{is_terminal, takes_text};
use crate::keys::{Held, MODIFIER_KEYS, is_safe};
use crate::rules::is_for_vim;

/// Beside the letters.
const WRITES: &[&str] = &["shift", "space", "delete", "forwarddelete"];

/// Where a line goes, and with what.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Place<'a> {
    /// `None`: nobody knows.
    pub on: Option<&'a Element>,
    /// That is a text that they keep, where nothing runs.
    pub is_kept: bool,
    /// What is down while it runs.
    pub held: &'a Held,
    pub platform: Platform,
}

pub(crate) fn may_run_it(cmd: &Command, place: Place) -> bool {
    let by_keys = || place.held.chords(cmd).any(|keys| !run_nothing(&keys, place));
    match &cmd.verb {
        // It looks, says or draws something, or goes to where something is.
        Verb::Move(_) | Verb::Scroll { .. } | Verb::Use(_, Deed::Focus) | Verb::Tab(_) | Verb::Copy(_) => false,
        Verb::Wait(_) | Verb::Inspect(_) | Verb::Say(_) | Verb::Done(_) | Verb::Note(_) | Verb::Report(_) => false,
        Verb::Point(..) | Verb::Draw(_) | Verb::Erase(_) | Verb::Clear | Verb::Cancel { .. } => false,
        // What comes of these is judged line by line.
        Verb::Task(_) | Verb::Repeat(_) => false,
        Verb::Release(Some(Hold::Key(_))) => false,
        Verb::Release(None) => place.held.mouse(),
        Verb::Type(text) | Verb::Use(_, Deed::Type(text)) => !only_writes(text, place) || by_keys(),
        Verb::Press(_) | Verb::Hold(Hold::Key(_)) => by_keys(),
        _ => true,
    }
}

/// It goes into a field and stays there. In a terminal one letter can be an order.
fn only_writes(text: &str, place: Place) -> bool {
    let returns = has_line_break(text);
    let is_field = |on: &Element| takes_text(on) && !is_terminal(on);
    match place.is_kept {
        true => !(is_for_vim(text) || returns && place.held.has("shift")),
        false => !returns && place.on.is_some_and(is_field),
    }
}

/// They move about, select, copy, save or close, and in a text that they keep they also write.
fn run_nothing(keys: &BTreeSet<String>, place: Place) -> bool {
    let combos = Combos::of(place.platform);
    let names: BTreeSet<&str> = keys.iter().map(String::as_str).collect();
    let main = if place.platform == Platform::Macos {
        "cmd"
    } else {
        "control"
    };
    let is = |letter: &str| names == [main, letter].into();
    let only = |others: &[&str]| names.iter().all(|key| is_safe(key) || others.contains(key));
    // Cmd+R loads a page again, and in Xcode and in the Script Editor it runs what is open.
    let is_known = combos.closes(keys).is_some() || combos.is_safe(&names) && !is("r") || is("s") || only(&["shift"]);
    // With Shift it runs the line in VS Code, and the cell in a notebook.
    let returns = names == ["return"].into();
    let writes = || returns || names.iter().all(|key| key.chars().count() == 1 || WRITES.contains(key));
    is_known || place.is_kept && (writes() || only(MODIFIER_KEYS) || is("v") || is("x"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::line;

    /// What is asked about them outside of a text that they keep, and in one.
    #[test]
    fn control_is_elsewhere_what_cmd_is_on_a_mac() {
        for (platform, main) in [
            (Platform::Macos, "cmd"),
            (Platform::Windows, "ctrl"),
            (Platform::Linux, "ctrl"),
        ] {
            for (key, asks) in [
                ("s", [false, false]),
                ("c", [false, false]),
                ("a", [false, false]),
                ("v", [true, false]),
                ("x", [true, false]),
                ("r", [true, true]),
                ("return", [true, true]),
                ("b", [true, true]),
            ] {
                let cmd = line(&format!("press {main}+{key}"));
                let held = Held::default();
                let may_run = |is_kept| {
                    let place = Place {
                        on: None,
                        is_kept,
                        held: &held,
                        platform,
                    };
                    may_run_it(&cmd, place)
                };
                assert_eq!([false, true].map(may_run), asks, "{platform:?}: {main}+{key}");
            }
        }
    }
}
