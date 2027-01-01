//! The pages "What you can say" and "What’s new".

use dardo_app::Settings;
use dardo_hands::Place;
use dardo_kernel::testing::Reply;
use dardo_language::ENGLISH;
use dardo_lines::itself::Part;
use dardo_ui::testing::Window;
use dardo_ui::testing::options::Is;
use futures_util::FutureExt;

use super::{Proof, THEIRS, Windows, at_home};
use crate::together::EDITOR;
use crate::together::world::lines;

const SEARCH: &str = ENGLISH.window.search_say;
const BACK: &str = ENGLISH.window.back;
const OLDER: &str = ENGLISH.news.older;

pub(super) const SAY: &[Proof] = &[
    (
        &[
            (Is::Tile, THEIRS, "All that one can say of that"),
            (Is::Button, BACK, "All of them once more"),
            (Is::Esc, "Esc", "The same, and what they look for goes"),
            (Is::Field, SEARCH, "Only what has these words"),
            (Is::Return, SEARCH, "They stay as they are"),
        ],
        || what_there_is_to_say().boxed_local(),
    ),
    (
        &[
            (Is::Button, "{}“Open Notes”{}", "The app comes to the front"),
            (Is::Button, "{}“Open wikipedia.org”{}", "The page opens"),
            (Is::Button, "{}“Scroll down”{}", "The page in front goes down"),
            (Is::Button, "{}“Louder”{}", "The sound goes up"),
            (Is::Button, "{}“Open the Downloads folder”{}", "The folder opens"),
            (Is::Button, "{}“Take a screenshot”{}", "macOS saves a picture"),
            (Is::Button, "{}“Copy the screen”{}", "A picture can be pasted"),
            (Is::Button, "{}“What’s on my list?”{}", "All of it is on its card"),
            (
                Is::Button,
                "{}“What’s new?”{}",
                "The newest things to try are on their card",
            ),
            (Is::Button, "{}“Open Dardo’s settings”{}", "This window opens"),
            (
                Is::Button,
                "{}“Open Dardo’s history”{}",
                "The page with all that they asked for opens",
            ),
        ],
        || what_the_words_do().boxed_local(),
    ),
    (
        &[
            (
                Is::Button,
                "{}“What’s on my screen?”{}",
                "Whoever thinks looks, and says it",
            ),
            (
                Is::Button,
                "{}“Show me where the clock is”{}",
                "It is pointed at, and nothing is clicked",
            ),
            (Is::Button, "{}“Turn on Night Shift”{}", "Whoever thinks looks for it"),
            (
                Is::Button,
                "{}“Put milk on my list”{}",
                "It is on the list, and there after a new start",
            ),
            (
                Is::Button,
                "{}“What do you remember about me?”{}",
                "All that it knows is said",
            ),
            (Is::Button, "{}“How much have you used today?”{}", "It is said"),
        ],
        || what_somebody_has_to_think_about().boxed_local(),
    ),
];

pub(super) const NEWS: &[Proof] = &[(
    &[
        (Is::Row, OLDER, "The versions before them, too"),
        (Is::Button, "{}“Copy the screen”{}", "A picture can be pasted"),
        (Is::Button, "{}“Open Dardo’s settings”{}", "This window opens"),
        (Is::Button, "{}“Put milk on my list”{}", "It is on the list"),
        (Is::Button, "{}“Scroll down”{}", "The page in front goes down"),
        (
            Is::Button,
            "{}“What’s new?”{}",
            "The newest things to try are on their card",
        ),
    ],
    || what_the_versions_brought().boxed_local(),
)];

impl Windows {
    /// The button beside this sentence, and whether it says that it was done.
    fn button_of(&self, says: &str) -> Option<(String, bool)> {
        let quoted = format!("“{says}”");
        let mut names = self.at().all().into_iter().filter_map(|one| {
            let is_it = one.found.is == Is::Button && one.found.name.contains(&quoted);
            is_it.then_some(one.found.name)
        });
        let name = names.next()?;
        let done = format!("{}, ", ENGLISH.spoken.marked_done);
        let is_done = name.starts_with(&done);
        Some((name, is_done))
    }

    async fn tries(&mut self, says: &str) {
        // macOS has the picture once all of its keys were pressed.
        if says == "Copy the screen" {
            let workspace = self.mac.workspace.clone();
            self.mac.sent.after(8, move || workspace.copies());
        }
        let (name, _) = self
            .button_of(says)
            .unwrap_or_else(|| panic!("nobody can try {says:?}"));
        self.press(&name).await;
    }

    /// All that has come of the last thing that they asked for, as far as somebody at this Mac can tell.
    fn came(&self) -> String {
        let order = &self.view().orders[0];
        let lines: Vec<_> = order.did.iter().map(|did| (&did.line, &did.how)).collect();
        let mut read = self.read();
        let is_copied = read.copied.take().is_some();
        format!(
            "{:?} {lines:?}, opened {:?}, did {:?}, copied {is_copied}, {read:?}, to do {:?}",
            order.ended,
            self.mac.workspace.opened(),
            self.did(),
            self.view().settings.to_do,
        )
    }

    /// Presses the button of each on this page, and compares what comes of it. Where all
    /// that one can say is, they look for it first.
    async fn tries_each(&mut self, window: Window, sentences: &[(&str, &[&str])]) {
        let mut wrong = vec![];
        for (says, comes) in sentences {
            let before = self.view().orders.len();
            self.opens(window).await;
            if window == Window::Say {
                self.write(SEARCH, says).await;
            }
            self.tries(says).await;
            self.ends(before + 1).await;
            self.pass(1.0).await;
            let came = self.came();
            if !comes.iter().all(|words| came.contains(words)) {
                wrong.push(format!("{says}: no {comes:?} in {came}"));
            }
            self.pass(10.0).await;
        }
        assert!(wrong.is_empty(), "{wrong:#?}");
    }

    /// Where they stand, each has a tick from then on.
    async fn has_ticked(&mut self, sentences: &[(&str, &[&str])]) {
        self.opens(Window::Say).await;
        self.write(SEARCH, "").await;
        let mut ticked = vec![];
        for tile in self.tiles() {
            self.press(&tile).await;
            let is_done = |says: &&str| self.button_of(says).is_some_and(|(_, is_done)| is_done);
            ticked.extend(sentences.iter().map(|(says, _)| *says).filter(is_done));
            self.press(BACK).await;
        }
        let missing: Vec<_> = sentences.iter().filter(|(says, _)| !ticked.contains(says)).collect();
        assert!(missing.is_empty(), "no tick at {missing:?}");
    }
}

async fn what_there_is_to_say() {
    let mut windows = Windows::new(at_home(), []).await;
    windows.opens(Window::Say).await;
    let tiles = windows.tiles();
    assert!(tiles.len() > 10, "{tiles:?}");
    for (place, tile) in tiles.iter().enumerate() {
        windows.press(tile).await;
        assert!(windows.page().0.len() > 1, "{tile}");
        windows.press(if place % 2 == 0 { BACK } else { "Esc" }).await;
        assert!(!windows.page().has(BACK), "{tile}");
    }
    windows.write(SEARCH, "tab").await;
    windows.enter(SEARCH).await;
    let found = windows.whole().to_lowercase();
    assert!(found.contains("tab") && windows.tiles().is_empty(), "{found}");
    windows.press("Esc").await;
    assert_eq!(windows.tiles(), tiles);
}

/// With all that is on this Mac for them.
async fn with_what_they_name(to_do: &[&str], replies: impl IntoIterator<Item = Reply>) -> Windows {
    let settings = Settings {
        to_do: to_do.iter().map(|what| (*what).into()).collect(),
        ..at_home()
    };
    let windows = Windows::new(settings, replies).await;
    let workspace = &windows.mac.workspace;
    workspace.knows("notes", Place::App("/System/Applications/Notes.app".into()));
    workspace.knows("safari", Place::App("/Applications/Safari.app".into()));
    workspace.knows("downloads folder", Place::Folder("/tmp/Downloads".into()));
    workspace.knows("dardo's settings", Place::Itself(Part::Settings));
    workspace.knows("dardo's history", Place::Itself(Part::History));
    workspace.opens_in(EDITOR, "Editor");
    windows
}

async fn what_the_words_do() {
    let mut windows = with_what_they_name(&["Call Nora"], []).await;
    let sentences: [(&str, &[&str]); 11] = [
        ("Open Notes", &["Done", "Notes.app"]),
        ("Open wikipedia.org", &["Done", "wikipedia.org"]),
        ("Scroll down", &["Done", "\"scroll\""]),
        ("Louder", &["Done", "volume"]),
        ("Open the Downloads folder", &["Done", "Downloads"]),
        ("Take a screenshot", &["Done", "cmd+shift+3"]),
        ("Copy the screen", &["Done", "cmd+control+shift+3", "copied true"]),
        ("What’s on my list?", &["Done", "to_do: Some", "Call Nora"]),
        ("What’s new?", &["Done", "whats_new: Some"]),
        ("Open Dardo’s settings", &["Done", "Itself(Settings)"]),
        ("Open Dardo’s history", &["Done", "Itself(History)"]),
    ];
    windows.tries_each(Window::Say, &sentences).await;
    let asked: Vec<_> = (0..windows.model.turns())
        .map(|turn| windows.model.prompt(turn))
        .collect();
    assert!(asked.is_empty(), "somebody had to think: {asked:#?}");
    windows.has_ticked(&sentences).await;
}

async fn what_somebody_has_to_think_about() {
    let replies = [
        lines(0.6, 0.1, ["DONE An editor with a button."]),
        lines(0.6, 0.1, ["point 40 20 \"The clock\"", "DONE There."]),
        lines(0.6, 0.1, ["click 40 20", "DONE It is on."]),
        lines(0.6, 0.1, ["task \"Buy milk\"", "DONE It is on your list."]),
        lines(0.6, 0.1, ["DONE You like short answers."]),
        lines(0.6, 0.1, ["DONE Little."]),
    ];
    let mut windows = with_what_they_name(&[], replies).await;
    let sentences: [(&str, &[&str]); 6] = [
        ("What’s on my screen?", &["Done", "An editor with a button."]),
        ("Show me where the clock is", &["Done", "did []"]),
        ("Turn on Night Shift", &["Done", "\"click\""]),
        ("Put milk on my list", &["Done", "to do [\"Buy milk\"]"]),
        ("What do you remember about me?", &["Done", "You like short answers."]),
        ("How much have you used today?", &["Done", "Little."]),
    ];
    windows.tries_each(Window::Say, &sentences).await;
    windows.has_ticked(&sentences).await;
    let asked: Vec<String> = (0..6).map(|turn| windows.model.prompt(turn)).collect();
    assert!(asked[0].contains("What’s on my screen?"), "{}", asked[0]);
    let windows = windows.again([]).await;
    assert_eq!(windows.view().settings.to_do, ["Buy milk"]);
}

async fn what_the_versions_brought() {
    let task = lines(0.6, 0.1, ["task \"Buy milk\"", "DONE It is on your list."]);
    let mut windows = with_what_they_name(&[], [task]).await;
    windows.opens(Window::News).await;
    let last = windows.page().0.len();
    windows.press(OLDER).await;
    assert!(windows.page().0.len() > last + 10 && !windows.page().words().contains(&OLDER));
    let sentences: [(&str, &[&str]); 5] = [
        ("Copy the screen", &["Done", "cmd+control+shift+3", "copied true"]),
        ("Open Dardo’s settings", &["Done", "Itself(Settings)"]),
        ("Put milk on my list", &["Done", "to do [\"Buy milk\"]"]),
        ("Scroll down", &["Done", "\"scroll\""]),
        ("What’s new?", &["Done", "whats_new: Some"]),
    ];
    windows.tries_each(Window::News, &sentences).await;
    for (says, _) in sentences {
        assert!(windows.button_of(says).is_some_and(|(_, is_done)| is_done), "{says}");
    }
}
