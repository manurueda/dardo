//! In a terminal a Return goes once the program there has read what was typed.
//!
//! It reads all that has come as one piece. When it was busy, that is the text and the Return, and Claude Code and
//! Codex take both for something pasted: the Return is a new line in it, and nothing was sent.
//!
//! A long text goes no faster than the terminal takes it.

use std::borrow::Cow;
use std::time::{Duration, Instant};

use dardo_lines::apps::is_terminal;
use dardo_protocol::NotDone;
use dardo_system::{Desk, Handle};

use crate::brake::Ticket;
use crate::order::Refusal;
use crate::plan::{Event, Input, To};
use crate::unread::{boxed, shown};

/// How long the keys rest before each part of a text. Of those that come faster some are lost on their way, with what
/// is in them. Measured with Claude Code in iTerm2 on an M2: 1 ms loses most of a long text, 2 ms some of it, 5 ms
/// nothing. Twice that, for a slower Mac. An M3 Max lost nothing at any speed.
const PACE: Duration = Duration::from_millis(10);
/// It takes them as fast as they come.
const APPLES: &str = "com.apple.Terminal";
/// It tells late: it keeps what it told of its screen for 500 ms (`cachedScreenContents` in its source), and tells the
/// same again to whoever asks meanwhile. The question that fetched it starts that time, and no later one moves it.
const GHOSTTY: &str = "com.mitchellh.ghostty";

const LOOK: Duration = Duration::from_millis(10);
/// Sooner a program has often not shown the last letters yet. Where a terminal tells late, a look that comes too early
/// costs those 500 ms.
const SHOWN_AFTER: Duration = Duration::from_millis(60);
/// A Return that comes sooner than anybody types is still a part of the text.
const AFTER: Duration = Duration::from_millis(130);
/// The same where nobody can see whether the text is there.
const BLIND: Duration = Duration::from_millis(300);
const PATIENCE: Duration = Duration::from_millis(1_500);
/// Later it was read long ago, and they may have changed it by hand.
const RECENT: Duration = Duration::from_secs(5);

/// So many letters tell a text by its end.
const END: usize = 24;
/// Fewer in one piece with their Return are sent as if somebody had typed them (measured with Claude Code).
const AS_PASTED: usize = 60;
/// What some show in place of a text that is longer than this: "[Pasted text #1]", "[Pasted Content 1024 chars]".
const PASTED: &str = "[Pasted";
const LONG: usize = 500;

const NOT_THERE: &str = "the terminal does not show this text, so Return was not pressed. Something else may \
                         have the keys: look, and click into the terminal first. If it never shows what is typed \
                         there, press return again";

/// One that has the keys.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Terminal {
    pub app: i32,
    /// It loses what comes too fast.
    is_slow: bool,
    /// What it tells of its screen can be half a second old.
    tells_late: bool,
}

/// The app that gets these keys.
pub fn app_of(desk: &dyn Desk, keys: To) -> Option<i32> {
    match keys {
        // A panel over the one in front can have them, such as Spotlight.
        To::System => desk.typing().ok().flatten().or_else(|| Some(desk.active()?.pid)),
        To::Process(app) => Some(app),
        To::Nowhere => None,
    }
}

/// The same, when that is a terminal.
pub fn terminal(desk: &dyn Desk, keys: To) -> Option<Terminal> {
    let app = app_of(desk, keys)?;
    let app = desk.running(app)?;
    let bundle = app.bundle.filter(|bundle| is_terminal(bundle))?;
    Some(Terminal {
        app: app.pid,
        is_slow: bundle != APPLES,
        tells_late: bundle.eq_ignore_ascii_case(GHOSTTY),
    })
}

impl Terminal {
    /// These, so that all of them arrive there and the last Return is one.
    pub fn takes(self, events: &[Event]) -> Cow<'_, [Event]> {
        let events = apart(events);
        if !self.is_slow {
            return events;
        }
        // Before the first part too: another line may have typed just now.
        let rests = |event: &Event| {
            matches!(event.input, Input::Text(_)).then(|| Event {
                input: Input::Rest(PACE),
                ..event.clone()
            })
        };
        let paced = events
            .iter()
            .flat_map(|event| rests(event).into_iter().chain([event.clone()]));
        paced.collect::<Vec<_>>().into()
    }
}

/// The break at the end of a text becomes a key of its own.
fn apart(events: &[Event]) -> Cow<'_, [Event]> {
    let Some((last, before)) = events.split_last() else {
        return events.into();
    };
    let line = match &last.input {
        Input::Text(text) => text.strip_suffix('\n'),
        _ => None,
    };
    let Some(line) = line else {
        return events.into();
    };
    let line = [
        Input::Text(line.into()),
        Input::KeyDown("return"),
        Input::KeyUp("return"),
    ];
    let line = line.map(|input| Event { input, ..last.clone() });
    [before, &line].concat().into()
}

/// What was typed in a terminal since the last key.
#[derive(Default)]
pub struct Echo {
    end: String,
    letters: usize,
    at: Option<Instant>,
    before: Before,
    late: Late,
}

/// What tells a text that would count as pasted from the same one of an earlier time, which can stand there too.
enum Before {
    /// This was shown before it. Once it is there, there is one copy more.
    Counted(String),
    /// Nobody looked before it. Once it is there, the box of the program ends with it.
    InTheBox,
}

impl Default for Before {
    /// Any copy of a short text will do.
    fn default() -> Before {
        Before::Counted(String::new())
    }
}

/// What is known of a terminal that tells late. No key wipes it away.
#[derive(Default)]
struct Late {
    /// It gets what is typed now.
    has_keys: bool,
    /// It shows the box of a program, and a text was seen in one. Before that nobody knows whether this box is the one
    /// that gets the keys: two programs can share a window.
    has_box: bool,
    /// How the last text ended. It may still stand in that box, because it was not sent.
    end: String,
}

impl Echo {
    /// Before these go to a terminal.
    pub fn begins(&mut self, events: &[Event], desk: &dyn Desk, terminal: Terminal) {
        self.late.has_keys = terminal.tells_late;
        if !terminal.tells_late && matches!(self.before, Before::InTheBox) {
            // That box is in another terminal.
            self.before = Before::default();
        }
        let texts = events.iter().filter_map(|event| match &event.input {
            Input::Text(text) => Some(text.as_str()),
            _ => None,
        });
        let text: String = texts.collect();
        if text.chars().count() < AS_PASTED {
            return;
        }
        if terminal.tells_late && self.box_will_tell(&text) {
            self.before = Before::InTheBox;
            return;
        }
        let field = desk.elements(terminal.app).focused();
        let shown = field.and_then(|field| look(&field, terminal));
        self.before = Before::Counted(shown.as_deref().map(bare).unwrap_or_default());
    }

    /// Whether the end of the box will tell that this text is there. Then nobody looks before it: that picture would
    /// hide the text for as long as the terminal tells it again.
    fn box_will_tell(&self, text: &str) -> bool {
        let Late { has_box, end: last, .. } = &self.late;
        let end = end_of(self.end.chars().chain(letters(text)));
        let may_stand_there = last.ends_with(&end) || end.ends_with(last);
        // So much can be shown as "[Pasted text #1]", and only a count tells that from an older one.
        let is_long = self.letters + letters(text).count() >= LONG;
        *has_box && !may_stand_there && !is_long
    }

    /// It went out, to a terminal or elsewhere.
    pub fn note(&mut self, input: &Input, is_terminal: bool) {
        match input {
            Input::Text(text) if is_terminal => {
                self.end = end_of(self.end.chars().chain(letters(text)));
                self.letters += letters(text).count();
                self.at = Some(Instant::now());
                if self.late.has_keys {
                    self.late.end.clone_from(&self.end);
                }
            }
            Input::KeyUp(_) | Input::Rest(_) | Input::Taken => {}
            _ => self.forget(),
        }
    }

    /// What was typed may be another text by now.
    fn forget(&mut self) {
        let late = std::mem::take(&mut self.late);
        *self = Echo {
            late,
            ..Echo::default()
        };
    }

    /// Before the next event goes there. A stop ends it, too.
    pub fn wait(&mut self, next: &Input, desk: &dyn Desk, terminal: Terminal, ticket: &Ticket) -> Result<(), Refusal> {
        let is_recent = self.at.is_some_and(|at| at.elapsed() < RECENT);
        if !is_recent || !matches!(next, Input::KeyDown("return" | "enter")) {
            return Ok(());
        }
        if let (Before::InTheBox, Some(at)) = (&self.before, self.at)
            && !ticket.rest(SHOWN_AFTER.saturating_sub(at.elapsed()))
        {
            return Ok(());
        }
        let field = desk.elements(terminal.app).focused();
        let until = Instant::now() + PATIENCE;
        let is_there = loop {
            let is_there = field.as_ref().and_then(|field| self.is_in(field, terminal));
            if is_there != Some(false) || Instant::now() >= until || !ticket.rest(LOOK) {
                break is_there;
            }
        };
        if is_there == Some(false) && ticket.holds() {
            // Only once: who asks again knows better.
            self.forget();
            self.late.has_box = false;
            return Err(Refusal::saying(NotDone::NoEcho, NOT_THERE));
        }
        ticket.rest(if is_there.is_some() { AFTER } else { BLIND });
        Ok(())
    }

    /// `None`: it does not say what it shows, or nobody can tell whether that is this text.
    fn is_in(&mut self, field: &Handle, terminal: Terminal) -> Option<bool> {
        let shown = look(field, terminal);
        let written = shown
            .as_deref()
            .filter(|_| terminal.tells_late)
            .and_then(boxed)
            .map(bare);
        let ends_there = written.as_ref().is_some_and(|written| written.ends_with(&self.end));
        if terminal.tells_late {
            self.late.has_box = ends_there || self.late.has_box && written.is_some();
        }
        let shown = shown?;
        match &self.before {
            Before::Counted(before) => {
                let shown = bare(&shown);
                let is_new = |text: &str| shown.matches(text).count() > before.matches(text).count();
                Some(self.letters >= LONG && is_new(PASTED) || is_new(&self.end))
            }
            Before::InTheBox => match written {
                // Read as one piece with the text before it, it shows as pasted, and an older one can look the same.
                Some(written) if self.letters >= LONG && written.contains(PASTED) => None,
                Some(_) => Some(ends_there),
                // They are in another tab now. What stands there can be from an earlier time.
                None => (!bare(&shown).contains(&self.end)).then_some(false),
            },
        }
    }
}

/// What it shows now, of one that tells late without white space, as `boxed` takes it. `None`: it does not say.
fn look(field: &Handle, terminal: Terminal) -> Option<String> {
    if terminal.tells_late {
        shown(field)
    } else {
        field.value()
    }
}

/// So much of it tells a text.
fn end_of(letters: impl Iterator<Item = char>) -> String {
    let letters: Vec<char> = letters.collect();
    letters[letters.len().saturating_sub(END)..].iter().collect()
}

fn bare(text: &str) -> String {
    letters(text).collect()
}

/// Without what a program puts between them so that they fit into its window,
/// and what stands for nothing: in an empty line of a page, and in an empty cell
/// of iTerm2.
pub fn letters(text: &str) -> impl Iterator<Item = char> {
    let is_frame = |letter: &char| ('\u{2500}'..='\u{257f}').contains(letter);
    let is_nothing = |letter: &char| matches!(letter, '\0' | '\u{200b}' | '\u{2060}' | '\u{feff}');
    text.chars()
        .filter(move |letter| !letter.is_whitespace() && !is_frame(letter) && !is_nothing(letter))
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use dardo_system::testing::{FakeDesk, FakeElement};
    use dardo_system::{Attribute, Element};

    use super::*;
    use crate::brake::Brake;

    const TERMINAL: i32 = 700;
    const SPOTLIGHT: i32 = 701;
    const ITERM: i32 = 702;
    const APPLES_OWN: Terminal = Terminal {
        app: TERMINAL,
        is_slow: false,
        tells_late: false,
    };
    const ANOTHER: Terminal = Terminal {
        app: ITERM,
        is_slow: true,
        tells_late: false,
    };
    const LATE: Terminal = Terminal {
        app: TERMINAL,
        is_slow: true,
        tells_late: true,
    };
    /// For so long it tells again what it told once.
    const AGAIN: Duration = Duration::from_millis(500);
    const RETURN: Input = Input::KeyDown("return");
    // In one piece with their Return both would count as pasted.
    const TRAIN: &str = "Write a note that the night train to Lisbon leaves from platform nine at ten";
    const MAIL: &str = "Then answer the mail from Nora and ask her whether the tickets for two are paid";

    /// A terminal in front. It shows this once it was asked so many times.
    fn desk(shows: &str, late: usize) -> (FakeDesk, Arc<FakeElement>) {
        desk_after("$ ", shows, late)
    }

    fn desk_after(before: &str, shows: &str, late: usize) -> (FakeDesk, Arc<FakeElement>) {
        let desk = FakeDesk::new();
        desk.open_app(SPOTLIGHT, "Spotlight", "com.apple.Spotlight");
        desk.open_app(TERMINAL, "Terminal", "com.apple.Terminal");
        let field = FakeElement::new("AXTextArea").with("AXValue", Attribute::Text(before.into()));
        let field = field.writing().late(late);
        field.set("AXValue", Attribute::Text(shows.into()));
        let root = FakeElement::new("AXApplication").of(TERMINAL);
        desk.describe(
            TERMINAL,
            root.with("AXFocusedUIElement", Attribute::Element(field.clone())),
        );
        (desk, field)
    }

    /// The same, and it tells late.
    fn late_desk(before: &str, shows: &str, late: usize) -> (FakeDesk, Arc<FakeElement>) {
        let (desk, field) = desk_after(before, shows, late);
        (desk, field.tells_again_for(AGAIN))
    }

    /// Claude Code, with this over its box and in it.
    fn claude(over: &str, boxed: &str) -> String {
        let line = "─".repeat(40);
        format!("{over}\n{line}\n❯\u{a0}{boxed}\n{line}\n  ⏸ manual mode on")
    }

    /// All of the text goes out there, part by part.
    fn types(echo: &mut Echo, text: &str, desk: &FakeDesk, terminal: Terminal) {
        let event = |part: &[char]| Event {
            input: Input::Text(part.iter().collect()),
            flags: 0,
        };
        let all: Vec<char> = text.chars().collect();
        let events: Vec<_> = all.chunks(20).map(event).collect();
        echo.begins(&events, desk, terminal);
        for event in &events {
            echo.note(&event.input, true);
        }
    }

    /// And its Return is next.
    fn sends(echo: &mut Echo, desk: &FakeDesk, terminal: Terminal) -> Result<(), Refusal> {
        echo.wait(&RETURN, desk, terminal, &Brake::default().ticket())
    }

    /// The last text went to a terminal that tells late, and was seen in the box of a program there.
    fn after_a_box() -> Echo {
        let (mut echo, (desk, _)) = (Echo::default(), desk_after(&claude("", ""), &claude("", MAIL), 1));
        types(&mut echo, MAIL, &desk, LATE);
        sends(&mut echo, &desk, LATE).unwrap();
        echo.note(&RETURN, true);
        echo
    }

    fn typed(texts: &[&str]) -> Echo {
        let mut echo = Echo::default();
        for text in texts {
            echo.note(&Input::Text(text.to_string()), true);
        }
        echo
    }

    /// Whether the Return may go, how often it looked, and whether it took its time.
    fn returns(echo: &mut Echo, shows: &str, late: usize) -> (bool, usize, bool) {
        let ((desk, field), since) = (desk(shows, late), Instant::now());
        let goes = echo.wait(&RETURN, &desk, APPLES_OWN, &Brake::default().ticket());
        (goes.is_ok(), field.reads(), since.elapsed() >= AFTER)
    }

    #[test]
    fn a_return_waits_until_the_text_is_there() {
        let mut echo = typed(&["git status ", "--short"]);
        assert_eq!(returns(&mut echo, "$ git status --short", 4), (true, 5, true));
        // It breaks a line where its window ends, and draws a frame around it.
        let text = "Tell me why the build of yesterday took so long";
        let shown = "│ > Tell me why the build of    │\n│   yesterday took so long      │\n╰──────╯";
        assert_eq!(returns(&mut typed(&[text]), shown, 1), (true, 2, true));
        // iTerm2 says which of its cells are empty.
        let shown = "❯ Tell me why the build of\0\0\n\0\0yesterday took so long\0\0";
        assert_eq!(returns(&mut typed(&[text]), shown, 1), (true, 2, true));
        let long = "word ".repeat(200);
        assert!(returns(&mut typed(&[&long]), "> [Pasted text #1 +3 lines]", 2).0);
    }

    /// The program there read none of it yet, and would take text and Return for something pasted.
    #[test]
    fn what_is_there_from_before_is_not_this_text() {
        let goes = |before: &str, text: &str, shows: &str, late: usize| {
            let (desk, field) = desk_after(before, shows, late);
            let mut echo = Echo::default();
            let event = Event {
                input: Input::Text(text.into()),
                flags: 0,
            };
            echo.begins(std::slice::from_ref(&event), &desk, APPLES_OWN);
            echo.note(&event.input, true);
            let goes = echo.wait(&RETURN, &desk, APPLES_OWN, &Brake::default().ticket());
            (goes.is_ok(), field.reads())
        };
        let text = "Look at the tests that failed tonight and tell me which of them are new";
        let before = format!("❯ {text}\n⏺ None of them.\n❯ ");
        let after = format!("{before}{text}");
        assert_eq!(goes(&before, text, &after, 5), (true, 6));
        assert!(!goes(&before, text, &before, 0).0, "it never came");
        let long = "word ".repeat(200);
        let (before, after) = ("❯ [Pasted text #1]\n❯ ", "❯ [Pasted text #1]\n❯ [Pasted text #2]");
        assert_eq!(goes(before, &long, after, 5), (true, 6));
        // Of a short one and its Return nobody thinks that they are pasted.
        assert_eq!(goes("❯ go on\n❯ ", "go on", "❯ go on\n❯ go on", 5), (true, 1));
    }

    #[test]
    fn it_does_not_go_when_the_text_went_elsewhere() {
        let mut echo = typed(&["git status"]);
        assert!(!returns(&mut echo, "$ [Pasted text #1]", 0).0);
        // They ask for it once more: it is a password, which never shows.
        assert_eq!(returns(&mut echo, "$ Password:", 0), (true, 0, false));
    }

    #[test]
    fn only_a_return_after_a_text_waits() {
        let waits = |echo: &mut Echo, next: Input| {
            let (desk, field) = desk("$ ls", 0);
            echo.wait(&next, &desk, APPLES_OWN, &Brake::default().ticket()).unwrap();
            field.reads() > 0
        };
        assert!(waits(&mut typed(&["ls"]), Input::KeyDown("enter")));
        assert!(!waits(&mut typed(&["ls"]), Input::KeyDown("tab")));
        assert!(!waits(&mut Echo::default(), RETURN));
        let mut echo = typed(&["ls"]);
        echo.at = Instant::now().checked_sub(RECENT);
        assert!(!waits(&mut echo, RETURN), "it was read long ago");
        let mut echo = typed(&["ls"]);
        echo.note(&Input::KeyDown("tab"), true);
        assert!(!waits(&mut echo, RETURN), "the tab may have changed it");
        echo.note(&Input::Text("ls".into()), false);
        assert!(!waits(&mut echo, RETURN), "it went to another app");
    }

    #[test]
    fn a_stop_ends_the_wait() {
        let ((desk, _), brake) = (desk("$ ", 0), Brake::default());
        let ticket = brake.ticket();
        brake.pull();
        let since = Instant::now();
        assert_eq!(typed(&["ls"]).wait(&RETURN, &desk, APPLES_OWN, &ticket), Ok(()));
        assert!(since.elapsed() < PATIENCE);
    }

    #[test]
    fn only_ghostty_tells_late() {
        let (desk, _) = desk("$ ", 0);
        for (app, bundle, tells_late) in [
            (703, "com.mitchellh.ghostty", true),
            (704, "com.mitchellh.Ghostty", true),
            (705, "dev.warp.Warp-Stable", false),
        ] {
            desk.open_app(app, "A terminal", bundle);
            let terminal = terminal(&desk, To::Process(app)).unwrap();
            assert_eq!((terminal.app, terminal.tells_late), (app, tells_late), "{bundle}");
        }
    }

    /// What it told before the text it would tell for half a second more. It is asked then only when the end of the
    /// box would not say enough.
    #[test]
    fn a_terminal_that_tells_late_is_not_asked_before_a_text() {
        let over = format!("❯ {TRAIN}\n⏺ It is written.");
        let wrapped = TRAIN.replace(" leaves", "\n  leaves");
        // The look for a short text finds the box, too.
        let (mut short, (screen, _)) = (Echo::default(), desk(&claude("", "go on"), 0));
        types(&mut short, "go on", &screen, LATE);
        sends(&mut short, &screen, LATE).unwrap();
        short.note(&RETURN, true);
        for (mut echo, asked) in [(after_a_box(), 0), (short, 0), (Echo::default(), 1)] {
            // The text is there for whoever asks after that.
            let (desk, field) = late_desk(&claude(&over, ""), &claude(&over, &wrapped), asked);
            let since = Instant::now();
            types(&mut echo, TRAIN, &desk, LATE);
            assert_eq!(field.reads(), asked);
            assert_eq!(sends(&mut echo, &desk, LATE), Ok(()));
            let took = since.elapsed();
            match asked {
                0 => assert!(
                    took >= SHOWN_AFTER + AFTER && took < Duration::from_millis(300),
                    "{took:?}"
                ),
                _ => assert!(took >= AGAIN + AFTER, "{took:?}: that one is from before"),
            }
        }
    }

    #[test]
    fn a_return_waits_until_the_text_is_in_the_box() {
        // The first look came too early.
        let (mut echo, (desk, _)) = (after_a_box(), late_desk(&claude("", ""), &claude("", TRAIN), 1));
        let since = Instant::now();
        types(&mut echo, TRAIN, &desk, LATE);
        assert_eq!(sends(&mut echo, &desk, LATE), Ok(()));
        assert!(since.elapsed() >= SHOWN_AFTER + AGAIN + AFTER);
        // The program is too busy to read any of it. The same words over the box are an older text.
        let still = claude(&format!("❯ {TRAIN}"), "");
        let (mut echo, (desk, _)) = (after_a_box(), late_desk(&still, &still, 0));
        let since = Instant::now();
        types(&mut echo, TRAIN, &desk, LATE);
        let refused = Err(Refusal::saying(NotDone::NoEcho, NOT_THERE));
        assert_eq!(sends(&mut echo, &desk, LATE), refused);
        assert!(since.elapsed() >= PATIENCE);
    }

    /// It was not sent, and the box ends with it before it is typed once more.
    #[test]
    fn a_text_that_may_still_stand_in_the_box_is_counted() {
        let again = |between: fn(&mut Echo), shows: &str| {
            let (mut echo, (empty, _)) = (after_a_box(), desk(&claude("", ""), 0));
            types(&mut echo, TRAIN, &empty, LATE);
            between(&mut echo);
            let (desk, field) = desk_after(&claude("", TRAIN), &claude("", shows), 5);
            types(&mut echo, TRAIN, &desk, LATE);
            assert_eq!(field.reads(), 1);
            (sends(&mut echo, &desk, LATE).is_ok(), field.reads())
        };
        let twice = format!("{TRAIN} {TRAIN}");
        let ways: [fn(&mut Echo); 2] = [|_| {}, |echo| echo.note(&Input::KeyDown("left"), true)];
        for between in ways {
            assert_eq!(again(between, &twice), (true, 6));
            assert!(!again(between, TRAIN).0, "it never came");
        }
        // What goes to another terminal meanwhile takes nothing out of that box.
        let elsewhere = again(|echo| types(echo, MAIL, &desk("$ ", 0).0, APPLES_OWN), &twice);
        assert_eq!(elsewhere, (true, 6));
    }

    /// They are in another tab now. Nobody can say there whether it is this text or an older one.
    #[test]
    fn without_the_box_a_text_that_stands_there_may_be_an_older_one() {
        let refused = Err(Refusal::saying(NotDone::NoEcho, NOT_THERE));
        for (shows, goes) in [(&*format!("$ {TRAIN}"), Ok(())), ("$ ", refused)] {
            let (mut echo, (desk, field)) = (after_a_box(), late_desk(shows, shows, 0));
            let since = Instant::now();
            types(&mut echo, TRAIN, &desk, LATE);
            assert_eq!(field.reads(), 0);
            assert_eq!(sends(&mut echo, &desk, LATE), goes);
            assert!(since.elapsed() >= SHOWN_AFTER + BLIND);
            let looks = field.reads();
            echo.note(&RETURN, true);
            types(&mut echo, MAIL, &desk, LATE);
            assert_eq!(field.reads(), looks + 1, "there was no box the last time");
        }
    }

    /// Two programs share a window. The last box in it is not the one that gets the keys.
    #[test]
    fn a_box_that_no_text_was_seen_in_tells_nothing() {
        let both = |written: &str| format!("{}\n{}", claude("", written), claude("", ""));
        let mut echo = Echo::default();
        for text in [MAIL, TRAIN] {
            let (desk, field) = desk_after(&both(""), &both(text), 1);
            types(&mut echo, text, &desk, LATE);
            assert_eq!(field.reads(), 1, "it is counted");
            assert_eq!(sends(&mut echo, &desk, LATE), Ok(()));
            echo.note(&RETURN, true);
        }
        // They came there from another window. It costs one text, not every one.
        let (mut echo, (desk, field)) = (after_a_box(), desk(&both(TRAIN), 0));
        types(&mut echo, TRAIN, &desk, LATE);
        assert_eq!(field.reads(), 0);
        assert!(sends(&mut echo, &desk, LATE).is_err());
        let looks = field.reads();
        types(&mut echo, MAIL, &desk, LATE);
        assert_eq!(field.reads(), looks + 1);
    }

    #[test]
    fn a_text_that_may_show_as_pasted_is_counted_there_too() {
        let over = "❯ [Pasted text #1]";
        let shows = [claude(over, ""), claude(over, "[Pasted text #2]")];
        for (words, asked) in [(LONG / 4 - 1, 0), (LONG / 4, 1)] {
            let (mut echo, (desk, field)) = (after_a_box(), desk_after(&shows[0], &shows[1], 5));
            types(&mut echo, &"word ".repeat(words), &desk, LATE);
            assert_eq!(field.reads(), asked, "{words}");
            if asked > 0 {
                assert_eq!(sends(&mut echo, &desk, LATE), Ok(()));
                assert_eq!(field.reads(), 6);
            }
        }
        // Two of 400 letters that are read as one piece show as one.
        let (mut echo, (desk, field)) = (after_a_box(), desk(&shows[0], 0));
        for (word, asked) in [("mail ", 0), ("note ", 1)] {
            types(&mut echo, &word.repeat(100), &desk, LATE);
            assert_eq!(field.reads(), asked, "{word}");
        }
    }

    /// Read as one piece they show as one that is pasted. Nobody counted before them, so nobody can tell.
    #[test]
    fn a_short_text_behind_a_long_one_may_show_as_pasted() {
        let (mut echo, (desk, field)) = (after_a_box(), desk(&claude("", "[Pasted text #1]"), 0));
        types(&mut echo, &"mail ".repeat(120), &desk, LATE);
        types(&mut echo, "and tell her about the two tickets", &desk, LATE);
        let since = Instant::now();
        assert_eq!(sends(&mut echo, &desk, LATE), Ok(()));
        assert!(since.elapsed() >= BLIND);
        assert_eq!(field.reads(), 1);
    }

    #[test]
    fn every_other_terminal_is_asked_before_a_long_text() {
        let over = format!("❯ {TRAIN}");
        for terminal in [
            APPLES_OWN,
            Terminal {
                app: TERMINAL,
                ..ANOTHER
            },
        ] {
            let (before, after) = (claude(&over, ""), claude(&over, TRAIN));
            let (mut echo, (desk, field)) = (after_a_box(), desk_after(&before, &after, 5));
            types(&mut echo, TRAIN, &desk, terminal);
            assert_eq!(field.reads(), 1);
            assert_eq!(sends(&mut echo, &desk, terminal), Ok(()));
            assert_eq!(field.reads(), 6, "one copy is from before");
        }
    }

    #[test]
    fn a_short_text_is_looked_for_everywhere_as_ever() {
        for (shows, late, looks) in [(claude("", "go on"), 4, 5), (claude("❯ go on", ""), 0, 1)] {
            for terminal in [APPLES_OWN, LATE] {
                let (mut echo, (desk, field)) = (after_a_box(), desk_after("❯ ", &shows, late));
                types(&mut echo, "go on", &desk, terminal);
                assert_eq!(field.reads(), 0);
                assert_eq!(sends(&mut echo, &desk, terminal), Ok(()));
                assert_eq!(field.reads(), looks, "{terminal:?} {shows}");
            }
        }
    }

    /// Another app came to the front after a long text, and no key was pressed since.
    #[test]
    fn a_short_text_waits_for_no_box_of_another_terminal() {
        let text = "git log --oneline --graph --all";
        let (mut echo, (other, _)) = (after_a_box(), desk(&claude("", ""), 0));
        types(&mut echo, TRAIN, &other, LATE);
        let (desk, field) = desk(&format!("$ {text}"), 0);
        types(&mut echo, text, &desk, APPLES_OWN);
        let since = Instant::now();
        assert_eq!(sends(&mut echo, &desk, APPLES_OWN), Ok(()));
        assert!(since.elapsed() < BLIND);
        assert_eq!(field.reads(), 1);
    }

    /// Nobody looks any more then. For a short text there is no such rest, so there is one look.
    #[test]
    fn a_stop_ends_the_rest_before_the_first_look() {
        for (text, looks) in [(TRAIN, 0), ("go on", 1)] {
            let (mut echo, (desk, field)) = (after_a_box(), desk(&claude("", text), 0));
            let brake = Brake::default();
            let ticket = brake.ticket();
            types(&mut echo, text, &desk, LATE);
            brake.pull();
            assert_eq!(echo.wait(&RETURN, &desk, LATE, &ticket), Ok(()));
            assert_eq!(field.reads(), looks, "{text}");
        }
    }

    #[test]
    fn it_is_told_by_the_app_that_has_the_keys() {
        let (desk, _) = desk("$ ", 0);
        assert_eq!(terminal(&desk, To::System), Some(APPLES_OWN));
        assert_eq!(terminal(&desk, To::Process(TERMINAL)), Some(APPLES_OWN));
        assert_eq!(terminal(&desk, To::Process(SPOTLIGHT)), None);
        assert_eq!(terminal(&desk, To::Nowhere), None);
        desk.say_who_types(Ok(Some(SPOTLIGHT)));
        assert_eq!(terminal(&desk, To::System), None, "it opened over the terminal");
        desk.open_app(ITERM, "iTerm2", "com.googlecode.iterm2");
        assert_eq!(terminal(&desk, To::Process(ITERM)), Some(ANOTHER));
    }

    fn takes(terminal: Terminal, texts: &[&str]) -> Vec<Input> {
        let event = |text: &&str| Event {
            input: Input::Text(text.to_string()),
            flags: 0,
        };
        let events: Vec<_> = texts.iter().map(event).collect();
        let taken = terminal.takes(&events);
        taken.iter().map(|event| event.input.clone()).collect()
    }

    #[test]
    fn a_break_at_the_end_is_a_key_of_its_own() {
        let text = |text: &str| Input::Text(text.into());
        let inputs = |texts: &[&str]| takes(APPLES_OWN, texts);
        assert_eq!(inputs(&["one\ntwo", " three"]), [text("one\ntwo"), text(" three")]);
        let ends = [text("one\n"), text("two"), RETURN, Input::KeyUp("return")];
        assert_eq!(inputs(&["one\n", "two\n"]), ends);
    }

    /// A prompt in iTerm2 lost whole parts of a text that came at once.
    #[test]
    fn a_long_text_goes_no_faster_than_the_terminal_takes_it() {
        let text = |text: &str| Input::Text(text.into());
        let (one, two, rest) = (text("one"), text("two"), Input::Rest(PACE));
        let ends = [RETURN, Input::KeyUp("return")];
        let paced = [rest.clone(), one.clone(), rest, two.clone()];
        assert_eq!(takes(ANOTHER, &["one", "two\n"]), [&paced[..], &ends].concat());
        assert_eq!(takes(APPLES_OWN, &["one", "two\n"]), [&[one, two][..], &ends].concat());
        assert_eq!(takes(ANOTHER, &[]), []);
    }
}
