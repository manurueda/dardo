//! What the title of a tab or a window says of the work in it: agents in a
//! terminal put a sign before it, and pages how far they are.

use dardo_protocol::ends::Sign;

use crate::follow::Seen;

/// What a sign before a title says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mark {
    Works,
    Rests,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Title<'a> {
    pub mark: Option<Mark>,
    /// Without the sign and the number.
    pub words: &'a str,
}

/// Terminal shows all that it knows of a window: "dardo — ✳ Fix the tests —
/// claude — 80×24".
const BETWEEN: &str = " — ";

/// What comes after how far something is, and no "50% off".
const AFTER: [&str; 6] = ["- ", "| ", "– ", "— ", "· ", ": "];

pub fn read(title: &str) -> Title<'_> {
    let title = title.trim();
    let of_a_part = || {
        title
            .split(BETWEEN)
            .find_map(|part| signed(part).or_else(|| counted(part)))
    };
    // "62% — film.mp4": the number is of what comes after it.
    let of_all = counted(title).filter(|(_, words)| !words.is_empty());
    match of_all.or_else(of_a_part) {
        Some((mark, words)) => Title {
            mark: Some(mark),
            words,
        },
        None => Title {
            mark: None,
            words: title,
        },
    }
}

/// Claude Code has ✳ while it rests and a wheel that turns while it works, of
/// dots or of a half circle. Codex has the dots and at rest nothing, and Gemini
/// one sign for each of three.
fn signed(part: &str) -> Option<(Mark, &str)> {
    let part = part.trim_start();
    let first = part.chars().next()?;
    let mark = match first {
        '\u{2801}'..='\u{28ff}' | '◐' | '◓' | '◑' | '◒' | '✦' => Mark::Works,
        '✳' | '◇' | '✋' => Mark::Rests,
        _ => return None,
    };
    let rest = part[first.len_utf8()..].trim_start_matches('\u{fe0f}');
    (rest.is_empty() || rest.starts_with(' ')).then(|| (mark, rest.trim()))
}

/// "62%", "(62 %) film.mp4", "62% - film.mp4".
fn counted(part: &str) -> Option<(Mark, &str)> {
    let part = part.trim_start();
    let (inside, closes) = match part.as_bytes().first()? {
        b'(' => (&part[1..], Some(')')),
        b'[' => (&part[1..], Some(']')),
        _ => (part, None),
    };
    let digits = inside.bytes().take_while(u8::is_ascii_digit).count();
    let far: u8 = inside.get(..digits)?.parse().ok().filter(|far| *far <= 100)?;
    let rest = inside[digits..].trim_start().strip_prefix('%')?;
    let words = match closes {
        Some(closes) => rest.strip_prefix(closes)?,
        None => {
            let rest = rest.trim_start();
            let words = AFTER.iter().find_map(|after| rest.strip_prefix(after));
            words.or(rest.is_empty().then_some(rest))?
        }
    };
    let mark = if far < 100 { Mark::Works } else { Mark::Rests };
    Some((mark, words.trim()))
}

/// A tab, or a window without any, as its app lists them at one moment.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tab {
    pub title: String,
    /// `None`: its app does not say.
    pub is_on: Option<bool>,
}

/// One that somebody waits for, also when it is called otherwise on the way.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Followed {
    words: String,
    /// All that there were the last time.
    before: Vec<String>,
    /// Its title, and how often that has changed.
    title: String,
    turns: u64,
    /// The sign itself turns, so one that stands still means something.
    is_wheel: bool,
}

impl Followed {
    pub fn new(words: &str) -> Followed {
        Followed {
            words: words.to_owned(),
            before: vec![],
            title: String::new(),
            turns: 0,
            is_wheel: false,
        }
    }

    /// What there is to see of it among all tabs of its app, and whether
    /// another tab is in front of it.
    pub fn sees(&mut self, tabs: &[Tab]) -> (Seen, bool) {
        let Some(tab) = self.find(tabs) else {
            return (Seen::Is(Sign::Stopped), false);
        };
        let title = read(&tab.title);
        if tab.title != self.title {
            self.is_wheel |= self.turns > 0 && title.mark == Some(Mark::Works) && title.words == self.words;
            self.turns += 1;
            tab.title.clone_into(&mut self.title);
        }
        // Without its sign the words of Codex stand among others.
        if !has(&tab.title, &self.words) {
            title.words.clone_into(&mut self.words);
        }
        self.before = tabs.iter().map(bare).collect();
        let is_behind = tab.is_on == Some(false);
        match title.mark {
            Some(Mark::Works) => (Seen::Works(self.is_wheel.then_some(self.turns)), is_behind),
            Some(Mark::Rests) | None => (Seen::Is(Sign::Rests), is_behind),
        }
    }

    fn find<'a>(&self, tabs: &'a [Tab]) -> Option<&'a Tab> {
        let is_it = |tab: &&Tab| has(&tab.title, &self.words);
        let same: Vec<&Tab> = tabs.iter().filter(is_it).collect();
        // Two with the same words: it is the one that is at work.
        let works = same.iter().find(|tab| read(&tab.title).mark == Some(Mark::Works));
        works.or(same.first()).copied().or_else(|| self.renamed(tabs))
    }

    /// Its words are gone, there is one tab with new ones, and as many as
    /// before.
    fn renamed<'a>(&self, tabs: &'a [Tab]) -> Option<&'a Tab> {
        let mut before = self.before.clone();
        let mut new = tabs.iter().filter(|tab| {
            let known = before.iter().position(|words| *words == bare(tab));
            known.map(|at| before.swap_remove(at)).is_none()
        });
        let (one, more) = (new.next(), new.next());
        one.filter(|_| more.is_none() && tabs.len() == self.before.len())
    }
}

fn bare(tab: &Tab) -> String {
    read(&tab.title).words.to_owned()
}

/// The words stand there alone or among what else the app shows.
fn has(title: &str, words: &str) -> bool {
    read(title).words == words || title.split(BETWEEN).any(|part| part.trim() == words)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sign_before_the_title_says_whether_it_is_at_work() {
        use Mark::{Rests, Works};
        for (title, mark, words) in [
            ("✳ Fix the tests", Some(Rests), "Fix the tests"),
            ("✳️ Fix the tests", Some(Rests), "Fix the tests"),
            ("⠂ Fix the tests", Some(Works), "Fix the tests"),
            ("◐ Fix the tests", Some(Works), "Fix the tests"),
            ("⠋ dardo", Some(Works), "dardo"),
            ("⠹", Some(Works), ""),
            ("✦ Working…", Some(Works), "Working…"),
            ("◇ Ready", Some(Rests), "Ready"),
            ("dardo — ⠐ Fix the tests — claude — 80×24", Some(Works), "Fix the tests"),
            ("dardo — ✳ Fix the tests — claude — 80×24", Some(Rests), "Fix the tests"),
            ("dardo — Fix the tests", None, "dardo — Fix the tests"),
            ("✳Sale", None, "✳Sale"),
            ("Fix ◐ the tests", None, "Fix ◐ the tests"),
            ("", None, ""),
        ] {
            assert_eq!(read(title), Title { mark, words }, "{title}");
        }
    }

    #[test]
    fn a_page_says_how_far_it_is_and_a_sale_does_not() {
        use Mark::{Rests, Works};
        for (title, mark, words) in [
            ("62%", Some(Works), ""),
            ("62 %", Some(Works), ""),
            ("(62%) film.mp4", Some(Works), "film.mp4"),
            ("[7%] film.mp4", Some(Works), "film.mp4"),
            ("62% - film.mp4 - Drive", Some(Works), "film.mp4 - Drive"),
            ("62% — film.mp4", Some(Works), "film.mp4"),
            ("0%: film.mp4", Some(Works), "film.mp4"),
            ("100% - film.mp4", Some(Rests), "film.mp4"),
            ("50% off everything - Shop", None, "50% off everything - Shop"),
            ("120% - film.mp4", None, "120% - film.mp4"),
            ("How 62% of us sleep", None, "How 62% of us sleep"),
            ("2027 - film.mp4", None, "2027 - film.mp4"),
            ("(2) Inbox", None, "(2) Inbox"),
        ] {
            assert_eq!(read(title), Title { mark, words }, "{title}");
        }
    }

    fn tabs(titles: &[&str]) -> Vec<Tab> {
        let one = |title: &&str| Tab {
            title: (*title).into(),
            is_on: None,
        };
        titles.iter().map(one).collect()
    }

    const WORKS: Seen = Seen::Works(None);
    const RESTS: Seen = Seen::Is(Sign::Rests);

    #[test]
    fn it_is_known_by_its_words_wherever_it_stands() {
        let mut claude = Followed::new("Fix the tests");
        assert_eq!(claude.sees(&tabs(&["zsh", "⠂ Fix the tests"])), (WORKS, false));
        let turned = tabs(&["⠐ Fix the tests", "zsh", "⠂ Write to Ada"]);
        assert_eq!(claude.sees(&turned), (Seen::Works(Some(2)), false), "its wheel turns");
        let rests = tabs(&["⠐ Write to Ada", "✳ Fix the tests"]);
        assert_eq!(claude.sees(&rests), (RESTS, false));
        // Codex takes its sign away.
        let mut codex = Followed::new("dardo");
        assert_eq!(codex.sees(&tabs(&["web — ⠋ dardo — codex"])), (WORKS, false));
        assert_eq!(codex.sees(&tabs(&["web — dardo — codex"])), (RESTS, false));
    }

    #[test]
    fn it_can_be_called_otherwise_on_the_way() {
        let mut claude = Followed::new("Fix the tests");
        claude.sees(&tabs(&["zsh", "⠂ Fix the tests", "⠂ Write to Ada"]));
        assert_eq!(
            claude.sees(&tabs(&["zsh", "⠐ Fix all tests", "⠐ Write to Ada"])).0,
            Seen::Works(None)
        );
        assert_eq!(
            claude.sees(&tabs(&["zsh", "✳ Fix all tests", "⠐ Write to Ada"])).0,
            RESTS
        );
    }

    #[test]
    fn a_tab_that_is_closed_is_no_answer() {
        let gone = (Seen::Is(Sign::Stopped), false);
        let all = ["zsh", "⠂ Fix the tests", "⠂ Write to Ada"];
        for left in [
            &["zsh", "⠐ Write to Ada"][..],
            &["zsh", "⠐ Write to Theo"],
            // Two are new: nobody can say which one it is.
            &["vim", "⠐ Write to Ada", "⠂ Read the mail"],
            &[],
        ] {
            let mut claude = Followed::new("Fix the tests");
            claude.sees(&tabs(&all));
            assert_eq!(claude.sees(&tabs(left)), gone, "{left:?}");
        }
    }

    #[test]
    fn of_two_with_the_same_words_it_is_the_one_at_work() {
        let mut claude = Followed::new("dardo");
        assert_eq!(claude.sees(&tabs(&["✳ dardo", "⠂ dardo"])), (WORKS, false));
        assert_eq!(claude.sees(&tabs(&["✳ dardo", "✳ dardo"])), (RESTS, false));
    }

    #[test]
    fn a_tab_behind_another_cannot_be_looked_at() {
        let mut claude = Followed::new("Fix the tests");
        let one = |title: &str, is_on| Tab {
            title: title.into(),
            is_on: Some(is_on),
        };
        let behind = [one("✳ Fix the tests", false), one("zsh", true)];
        assert_eq!(claude.sees(&behind), (RESTS, true));
        let on = [one("✳ Fix the tests", true), one("zsh", false)];
        assert_eq!(claude.sees(&on), (RESTS, false));
    }
}
