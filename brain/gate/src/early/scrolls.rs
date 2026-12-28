//! What the wheel moves while they still talk: a page or a list, or what lies on one. It is a list of what may. Over
//! anything else a wheel can turn a number, a fader or the sound, choose something, or bring the next film.

use std::sync::Arc;

use dardo_lines::{Element, Reach, apps};
use dardo_text::text::lower;

use super::keys::BROWSERS;
use crate::fields::is_terminal;

/// Never a window itself: a film, a mixer and a talk that runs say no more than that of themselves.
const MOVES: [&str; 12] = [
    "AXWebArea",
    "AXScrollArea",
    "AXTable",
    "AXOutline",
    "AXList",
    "AXRow",
    "AXCell",
    "AXStaticText",
    "AXHeading",
    "AXImage",
    "AXLink",
    "AXTextArea",
];

/// Programs for slides, where it shows the next one to everybody who watches, and those that show another computer or a
/// phone, where nobody knows what gets it. By their ids, in small letters.
#[rustfmt::skip]
const ELSEWHERE: &[&str] = &[
    "com.apple.iwork.keynote", "com.microsoft.powerpoint",
    "com.microsoft.rdc.macos", "com.apple.screensharing", "com.apple.screencontinuity", "com.teamviewer.teamviewer",
    "com.philandro.anydesk", "com.realvnc.vncviewer", "com.parallels.desktop.console", "com.vmware.fusion",
    "com.utmapp.utm",
];

/// It goes up or down, and all that it goes over moves with it.
pub(super) fn moves(by: &Reach, on: &[Arc<Element>]) -> bool {
    let is_upright = match by {
        // Sideways it archives a mail in a list of them.
        Reach::Pixels(right, _) => *right == 0,
        Reach::Pages(_) | Reach::Top | Reach::Bottom => true,
        Reach::NextSection | Reach::PreviousSection | Reach::Words(_) => true,
    };
    is_upright && !on.is_empty() && on.iter().all(|on| is_moved(on))
}

fn is_moved(on: &Element) -> bool {
    // Of an app that nobody knows it may be one of those where it does something else.
    let Some(app) = on.app().map(lower) else {
        return false;
    };
    // A program that fills a terminal gets arrow keys for it. A page can speak of a terminal, and is none.
    let in_a_terminal = apps::is_terminal(&app) || on.role == "AXTextArea" && is_terminal(on);
    // On a page nearly everything is a group. One with a name of its own is more than that: a player, a map.
    let is_a_part_of_a_page = on.role == "AXGroup" && on.name().is_empty() && BROWSERS.contains(&app.as_str());
    let is_one = MOVES.contains(&on.role.as_str()) || is_a_part_of_a_page;
    is_one && !in_a_terminal && !ELSEWHERE.contains(&app.as_str())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::element;

    const SAFARI: &str = "com.apple.Safari";
    const DOWN: Reach = Reach::Bottom;

    fn of(app: &str, role: &str, title: &str) -> Element {
        Element {
            app: app.into(),
            ..element(role, title)
        }
    }

    fn all(on: &[&Element]) -> Vec<Arc<Element>> {
        on.iter().map(|on| Arc::new((*on).clone())).collect()
    }

    #[test]
    fn a_page_and_what_lies_on_it_moves() {
        for role in MOVES {
            for app in [SAFARI, "com.apple.mail", "com.example.trains"] {
                let on = of(app, role, "Departures");
                assert!(moves(&DOWN, &all(&[&on])), "{on:?}");
            }
        }
        // A page that speaks of a terminal is none.
        for on in [of(SAFARI, "AXWebArea", "Terminal 2"), of(SAFARI, "AXGroup", "")] {
            assert!(moves(&DOWN, &all(&[&on])), "{on:?}");
        }
    }

    #[test]
    fn whatever_else_a_wheel_can_turn_waits() {
        let page = of(SAFARI, "AXWebArea", "Timetable");
        for role in [
            "AXWindow",
            "AXTextField",
            "AXSearchField",
            "AXComboBox",
            "AXSlider",
            "AXIncrementor",
            "AXPopUpButton",
            "AXDateField",
            "AXMenuItem",
            "AXButton",
            "AXLayoutItem",
            "slider",
            "",
        ] {
            let on = of(SAFARI, role, "Platform");
            assert!(!moves(&DOWN, &all(&[&on])), "{on:?}");
            assert!(!moves(&DOWN, &all(&[&page, &on])), "one of two: {on:?}");
        }
        for on in [
            // It brings the next film, or it is no page.
            of(SAFARI, "AXGroup", "Video player"),
            of("com.example.trains", "AXGroup", ""),
            of("com.apple.Terminal", "AXTextArea", ""),
            of("com.microsoft.VSCode", "AXTextArea", "Terminal 1, zsh"),
            of("com.apple.iWork.Keynote", "AXScrollArea", ""),
            of("com.microsoft.Powerpoint", "AXScrollArea", ""),
            of("com.apple.ScreenSharing", "AXScrollArea", ""),
            of("com.parallels.desktop.console", "AXImage", ""),
            of("", "AXWebArea", "Timetable"),
        ] {
            assert!(!moves(&DOWN, &all(&[&on])), "{on:?}");
        }
        assert!(!moves(&DOWN, &[]), "nobody knows what is there");
    }
}
