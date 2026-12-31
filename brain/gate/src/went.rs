//! How far the lines of a request went from the place that the user had in front of them when they asked for it. "Ask it
//! …" is for the chat that was there, and a chat that Dardo has done something to is not the one that a page tells of.

use std::cell::RefCell;

use dardo_lines::{Command, Deed, Element, Verb};

use crate::asked_for::AskedFor;
use crate::fields::takes_text;
use crate::keys::Held;

/// Requests whose way is known: so many can be at work at the same time.
const KEPT: usize = 8;

/// The keys that only lead to another page of a browser.
const LEAD: [&[&str]; 5] = [
    &["cmd", "t"],
    &["cmd", "n"],
    &["cmd", "l"],
    &["cmd", "r"],
    &["control", "tab"],
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Went {
    /// They wrote there, if anything.
    Nowhere,
    /// To another page or another app.
    ToAPage,
    /// They pressed a button, chose something or brought something in.
    Further,
}

impl Went {
    /// `on`: what the line acts on, if anybody knows. `held`: what is down with it.
    pub fn by(cmd: &Command, on: Option<&Element>, held: &Held) -> Went {
        let is_text = on.is_some_and(takes_text);
        let is_link = on.is_some_and(|on| on.role == "AXLink");
        let presses = match (is_text, is_link) {
            (true, _) => Went::Nowhere,
            (_, true) => Went::ToAPage,
            _ => Went::Further,
        };
        // It sends or breaks a line in a field of many lines. Another one leads somewhere.
        let returns = match on.is_some_and(|on| on.role == "AXTextArea") {
            true => Went::Nowhere,
            false => presses.max(Went::ToAPage),
        };
        match &cmd.verb {
            Verb::Open { .. } | Verb::Tab(_) => Went::ToAPage,
            Verb::Hold(_) | Verb::Drag { .. } | Verb::Trace(_) | Verb::Choose(_) => Went::Further,
            Verb::Type(_) | Verb::Press(_) | Verb::Use(..) | Verb::Click { .. } | Verb::Double(_)
                if !held.is_empty() =>
            {
                Went::Further
            }
            Verb::Press(keys) if LEAD.contains(&&keys[..]) => Went::ToAPage,
            _ if cmd.presses_return() => returns,
            Verb::Click { .. } | Verb::Double(_) | Verb::Use(_, Deed::Press) => presses,
            Verb::Press(_) => Went::Further,
            _ => Went::Nowhere,
        }
    }
}

/// The way of each request.
#[derive(Debug, Default)]
pub(crate) struct Ways(RefCell<Vec<(AskedFor, Went)>>);

impl Ways {
    pub fn of(&self, asked: &AskedFor) -> Went {
        let ways = self.0.borrow();
        let of_this = ways.iter().filter(|(then, _)| asked.is_still(then));
        of_this.map(|(_, went)| *went).max().unwrap_or(Went::Nowhere)
    }

    pub fn follow(&self, asked: &AskedFor, went: Went) {
        let went = went.max(self.of(asked));
        let mut ways = self.0.borrow_mut();
        ways.retain(|(then, _)| !asked.is_still(then));
        if ways.len() == KEPT {
            ways.remove(0);
        }
        ways.push((asked.clone(), went));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{element, line};

    #[test]
    fn only_what_writes_there_goes_nowhere() {
        let (chat, search) = (element("AXTextArea", "Message"), element("AXTextField", "Search"));
        let (link, button) = (element("AXLink", "New chat"), element("AXButton", "Share"));
        let nothing_held = Held::default();
        for (text, on, went) in [
            ("type \"hello\"", Some(&chat), Went::Nowhere),
            ("type \"hello\\n\"", Some(&chat), Went::Nowhere),
            ("press return", Some(&chat), Went::Nowhere),
            ("click 4 4", Some(&chat), Went::Nowhere),
            ("wait 300", None, Went::Nowhere),
            ("scroll 4 4 down", None, Went::Nowhere),
            ("type \"chat.example\\n\"", Some(&search), Went::ToAPage),
            ("press return", Some(&link), Went::ToAPage),
            ("click 4 4", Some(&link), Went::ToAPage),
            ("open \"https://chat.example\"", None, Went::ToAPage),
            ("tab \"Chat\"", None, Went::ToAPage),
            ("press cmd+t", Some(&chat), Went::ToAPage),
            ("press control+tab", None, Went::ToAPage),
            ("click 4 4", Some(&button), Went::Further),
            ("click 4 4", None, Went::Further),
            ("press return", Some(&button), Went::Further),
            ("press return", None, Went::Further),
            ("press space", Some(&button), Went::Further),
            ("press cmd+v", Some(&chat), Went::Further),
            ("hold cmd", Some(&chat), Went::Further),
            ("drag 4 4 9 9", None, Went::Further),
            ("choose \"File > Share\"", None, Went::Further),
        ] {
            assert_eq!(Went::by(&line(text), on, &nothing_held), went, "{text} on {on:?}");
        }
        // With a key held it is a shortcut, and to open a page none.
        let held: Held = ["cmd"].into_iter().collect();
        assert_eq!(Went::by(&line("type \"v\""), Some(&chat), &held), Went::Further);
        assert_eq!(
            Went::by(&line("open \"https://chat.example\""), None, &held),
            Went::ToAPage
        );
    }

    #[test]
    fn each_request_has_its_way() {
        let ways = Ways::default();
        let (one, another) = (AskedFor::in_words("open Notes"), AskedFor::in_words("ask it"));
        assert_eq!(ways.of(&one), Went::Nowhere);
        ways.follow(&one, Went::ToAPage);
        ways.follow(&another, Went::Nowhere);
        ways.follow(&one, Went::Nowhere);
        let and_more = AskedFor::in_words("open Notes\nand write to Ana");
        assert_eq!(
            [&one, &and_more, &another].map(|asked| ways.of(asked)),
            [Went::ToAPage, Went::ToAPage, Went::Nowhere]
        );
        ways.follow(&and_more, Went::Further);
        assert_eq!(ways.of(&and_more), Went::Further);
        for number in 0..KEPT {
            ways.follow(&AskedFor::in_words(&format!("note {number}")), Went::Nowhere);
        }
        assert_eq!(ways.0.borrow().len(), KEPT);
    }
}
