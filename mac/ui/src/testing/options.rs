//! Every control that the pages can show, found by the program itself: all
//! that is on them with each of the samples, and all that comes up when that is
//! pressed. What proves them goes by this list, so nobody adds one and forgets
//! it.

use std::collections::{BTreeSet, VecDeque};
use std::panic::Location;
use std::sync::Arc;

use dardo_app::{Fix, Missing, Problem, Settings, Update, View, Wish};
use dardo_voice::login_item::State;

use super::{another_line, choosing, samples};
use crate::own::{Login, Own, Todo, Trouble};
use crate::page::{Control, Do, Kind, Lines, Page, Phrase, Row};
use crate::shown::{Body, LIST, Looked, Pages, Shown, Window};

/// So many presses after a sample. Behind more than that nothing new comes.
const DEEP: usize = 4;
/// What they write in each field.
const WRITES: &str = "Ana";
/// The page of what is there whatever they look at.
pub const BESIDE: &str = "Every page";

/// Something on a page that somebody can use.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Found {
    /// As the list of the pages has it: "General". What stands beside each of
    /// them, as that list itself, is on [`BESIDE`].
    pub page: &'static str,
    /// What VoiceOver calls it.
    pub name: String,
    pub is: Is,
    /// The line that makes it: "pages/general.rs:29".
    pub made: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Is {
    /// The name of a page, in the list of them.
    Page,
    Switch,
    Choice,
    Seconds,
    Button,
    /// To hear something.
    Play,
    Field,
    /// The same, when they are through with it.
    Return,
    /// Words that one can click.
    Row,
    Tile,
    /// The key, where it does not close the window.
    Esc,
}

/// One of them as it is now, and each thing that can be done with it.
pub struct One {
    pub found: Found,
    pub uses: Vec<Use>,
    /// The words of each, where they choose one of several.
    pub options: Vec<String>,
}

#[derive(Clone)]
pub enum Use {
    Press(Do<()>),
    Turn(Do<bool>, bool),
    Choose(Do<usize>, usize),
    Set(Do<u32>, u32),
    Write(Do<String>, String),
}

impl Use {
    pub fn run(&self, own: &mut Own) {
        match self {
            Use::Press(does) => does.run((), own),
            Use::Turn(does, on) => does.run(*on, own),
            Use::Choose(does, place) => does.run(*place, own),
            Use::Set(does, seconds) => does.run(*seconds, own),
            Use::Write(does, text) => does.run(text.clone(), own),
        }
    }
}

/// What they look at, what the app says, and what only the windows know.
pub struct At {
    pub shown: Shown,
    pub view: View,
    pub own: Own,
}

impl At {
    /// All that they can use there, from the top.
    pub fn all(&self) -> Vec<One> {
        let page = match self.shown {
            Shown::Box => "Menu",
            Shown::Repeats => "Goes on by itself",
            Shown::Window(_) => "First window",
        };
        let mut there = There { page, all: vec![] };
        match self.shown.content(&self.view, &self.own).pages {
            Pages::Box(page) | Pages::Repeats(page) | Pages::FirstSteps(page) => there.page(&page),
            Pages::Looked(looked) => there.looked(&looked),
        }
        there.all
    }

    /// What stands over it. The box has nothing there.
    pub fn title(&self) -> &'static str {
        match self.shown.content(&self.view, &self.own).pages {
            Pages::Looked(looked) => looked.title,
            Pages::Box(_) | Pages::Repeats(_) | Pages::FirstSteps(_) => "",
        }
    }

    /// The name of each field, and what is written in it.
    pub fn written(&self) -> Vec<(String, String)> {
        let rows = self.rows().0.into_iter();
        let fields = rows.flat_map(|row| row.controls).filter_map(|one| match one.kind {
            Kind::Field { text, .. } | Kind::Writes { text, .. } => Some((one.name, text)),
            _ => None,
        });
        fields.collect()
    }

    /// The rows of the page, for whoever reads them. The names of tiles are in
    /// none of them.
    pub fn rows(&self) -> Page {
        let looked = match self.shown.content(&self.view, &self.own).pages {
            Pages::Box(page) | Pages::Repeats(page) | Pages::FirstSteps(page) => return page,
            Pages::Looked(looked) => *looked,
        };
        let body = match looked.body {
            Body::Page(page) => page.0,
            Body::Plate(plate) => plate.page.0,
            Body::Tiles(tiles) => tiles.open.map_or_else(Vec::new, |(_, page)| page.0),
            Body::Cards(cards) => cards.open.map_or_else(Vec::new, |(_, page)| page.0),
            Body::Long { rows, under, .. } => [rows.0, under.0].concat(),
        };
        Page([looked.head.0, body, looked.foot.0].concat())
    }

    /// After that, as far as the windows can tell without the app.
    pub fn after(&self, does: &Use) -> At {
        let mut next = At {
            shown: self.shown,
            view: self.view.clone(),
            own: self.own.again(),
        };
        does.run(&mut next.own);
        for todo in next.own.take_todo() {
            match todo {
                Todo::Wish(Wish::Change(change)) => next.set(change),
                Todo::Wish(Wish::Live(on)) => next.set(|settings| settings.live = on),
                Todo::Wish(Wish::Know(change)) => change(&mut Arc::make_mut(&mut next.view.known).book),
                Todo::Open(Window::Settings) => next.shown = Shown::Window(Window::General),
                Todo::Open(window) => next.shown = Shown::Window(window),
                _ => {}
            }
        }
        next
    }

    fn set(&mut self, change: impl FnOnce(&mut Settings)) {
        let settings = Arc::make_mut(&mut self.view.settings);
        change(settings);
        settings.tidy();
    }
}

/// Every control there can be, each once.
pub fn all() -> BTreeSet<Found> {
    let mut all = BTreeSet::new();
    each(|_, there| all.extend(there.iter().map(|one| one.found.clone())));
    all
}

/// Goes through the pages with all that can be on them. `look` sees each once.
pub fn each(mut look: impl FnMut(&At, &[One])) {
    let mut known = BTreeSet::new();
    let mut next: VecDeque<(usize, At)> = begins().into_iter().map(|at| (0, at)).collect();
    while let Some((deep, at)) = next.pop_front() {
        let there = at.all();
        if !known.insert(there.iter().map(|one| one.found.clone()).collect::<Vec<_>>()) {
            continue;
        }
        look(&at, &there);
        if deep < DEEP {
            // Every sample begins on each of the pages.
            let others = there.iter().filter(|one| one.found.is != Is::Page);
            let uses = others.flat_map(|one| &one.uses);
            next.extend(uses.map(|does| (deep + 1, at.after(does))));
        }
    }
}

/// Each sample on each page.
fn begins() -> Vec<At> {
    let listed = LIST.iter().flat_map(|(_, pages)| pages.iter().copied());
    let windows = listed.chain([Window::FirstSteps]).map(Shown::Window);
    let shown: Vec<Shown> = [Shown::Box, Shown::Repeats].into_iter().chain(windows).collect();
    let of = |(view, own): (View, Own)| {
        let at = |shown| At {
            shown,
            view: view.clone(),
            own: own.again(),
        };
        shown.iter().copied().map(at).collect::<Vec<_>>()
    };
    states().into_iter().flat_map(of).collect()
}

fn states() -> Vec<(View, Own)> {
    let (program, sign_in) = (Some(Missing::Program), Some(Missing::SignIn));
    let cards = [["Marta", "", "", "My partner"], ["Invoices", "bills", "~/Invoices", ""]];
    let mut until = samples::with_cards(&[["Marta", "", "", "At the shop"]], 0);
    let known = Arc::make_mut(&mut until.known);
    known.book.cards[0].until = "2999-02-28".parse().ok();
    let fixed = |fix| View {
        problem: samples::broken().problem.map(|problem| Problem { fix, ..problem }),
        ..samples::ready()
    };
    let views = [
        samples::new_here(),
        samples::installed(),
        samples::without_claude(program, false),
        samples::without_claude(program, true),
        samples::without_claude(sign_in, false),
        samples::offline(),
        samples::allowing(),
        samples::refused(),
        samples::stale(),
        samples::new(),
        samples::ready(),
        samples::busy(9),
        samples::without_internet(),
        samples::aloud("en-US"),
        samples::aloud("sv-SE"),
        samples::aloud("fi-FI"),
        samples::with_keys("option+cmd+k"),
        samples::with_words(&["Nora"]),
        samples::with_shortcuts(&[("mail", "open Gmail")]),
        samples::with_cards(&cards, 1),
        until,
        samples::with_usage(false),
        samples::told(),
        samples::recorded(),
        samples::paid_by("ana@example.com", samples::used_up(17)),
        samples::repeating(1),
        samples::repeating(3),
        samples::waiting(),
        samples::muted(),
        samples::holds(),
        samples::on_a_call(),
        samples::shut(),
        samples::loading(),
        samples::without_model(),
        samples::working(),
        samples::behind(),
        samples::blind(),
        fixed(Fix::Models),
        fixed(Fix::OpenSettings),
        fixed(Fix::Again),
        samples::with_news(Update::UpToDate),
        samples::with_news(Update::Out(samples::release())),
        View {
            added_to_claude: true,
            ..samples::with(samples::ready(), |settings| settings.programs_ask = true)
        },
    ];
    let choosing = choosing::states().into_iter().map(|(_, view, own)| (view, own));
    let views = views.into_iter().map(|view| (view, samples::own()));
    let owns = owns().into_iter().map(|own| (samples::aloud("sv-SE"), own));
    choosing.chain(views).chain(owns).collect()
}

/// What the app knows nothing of.
fn owns() -> Vec<Own> {
    let login = |state, trouble| Own {
        login: Login { state, trouble },
        ..samples::own()
    };
    let refused = Trouble {
        wanted: true,
        why: "macOS says no".into(),
    };
    let mut dictates = samples::own();
    dictates.keyboard.dictates = true;
    let mut small = samples::own();
    small.not_come = small.voices.iter().flatten().last().map(|voice| voice.id.clone());
    vec![
        login(State::Off, None),
        login(State::Off, Some(refused)),
        login(State::NeedsApproval, None),
        login(State::Unavailable, None),
        dictates,
        small,
        Own {
            voices: None,
            microphones: vec![],
            ..samples::own()
        },
    ]
}

impl Own {
    /// The same once more, with nothing that waits to be done.
    pub fn again(&self) -> Own {
        Own {
            clock: self.clock,
            keyboard: self.keyboard.clone(),
            login: self.login.clone(),
            microphones: self.microphones.clone(),
            voices: self.voices.clone(),
            fetches: self.fetches.clone(),
            not_come: self.not_come.clone(),
            search: self.search.clone(),
            say: self.say.clone(),
            topic: self.topic,
            tried: self.tried.clone(),
            older: self.older,
            order: self.order,
            forgets: self.forgets,
            sees_sent: self.sees_sent,
            repeat: self.repeat.clone(),
            knows: self.knows.clone(),
            is_told_of_draft: self.is_told_of_draft,
            is_recording: self.is_recording,
            refusal: self.refusal.clone(),
            held: self.held.clone(),
            at: self.at,
            was_needed: self.was_needed,
            was_waiting: self.was_waiting,
            was_sought: self.was_sought,
            talk_keys: self.talk_keys.clone(),
            choosing: self.choosing.clone(),
            unopened: self.unopened.clone(),
            todo: vec![],
        }
    }
}

struct There {
    page: &'static str,
    all: Vec<One>,
}

impl There {
    fn add(&mut self, name: &str, is: Is, made: &Location, uses: Vec<Use>) {
        let file = made.file().rsplit("src/").next().unwrap_or_default();
        let found = Found {
            page: self.page,
            name: name.into(),
            is,
            made: format!("{file}:{}", made.line()),
        };
        let options = vec![];
        self.all.push(One { found, uses, options });
    }

    fn press(&mut self, name: &str, is: Is, press: &Do<()>) {
        self.add(name, is, press.made, vec![Use::Press(press.clone())]);
    }

    fn choose<'a>(&mut self, name: &str, choose: &Do<usize>, options: impl Iterator<Item = &'a String>) {
        let options: Vec<String> = options.cloned().collect();
        let uses = (0..options.len()).map(|place| Use::Choose(choose.clone(), place));
        self.add(name, Is::Choice, choose.made, uses.collect());
        self.all.last_mut().expect("it was added").options = options;
    }

    /// Each has a name of its own.
    fn tiles<'a>(&mut self, names: impl Iterator<Item = &'a str>, is: Is, press: &Do<usize>) {
        for (place, name) in names.enumerate() {
            self.add(name, is, press.made, vec![Use::Choose(press.clone(), place)]);
        }
    }

    fn looked(&mut self, looked: &Looked) {
        self.page = BESIDE;
        let entries: Vec<_> = looked.list.1.iter().flat_map(|group| &group.pages).collect();
        for entry in &entries {
            self.press(entry.name, Is::Page, &entry.open);
        }
        self.page(&looked.foot);
        let chosen = entries.iter().find(|entry| entry.is_chosen);
        self.page = chosen.map_or("", |entry| entry.name);
        self.page(&looked.head);
        if let Some(back) = &looked.back {
            self.control(back);
        }
        if let Some(leave) = &looked.leave {
            self.press("Esc", Is::Esc, leave);
        }
        match &looked.body {
            Body::Page(page) => self.page(page),
            Body::Plate(plate) => self.page(&plate.page),
            Body::Tiles(tiles) => {
                let names = tiles.tiles.iter().map(|tile| &*tile.name);
                self.tiles(names, Is::Tile, &tiles.press);
                if let Some((_, page)) = &tiles.open {
                    self.page(page);
                }
            }
            Body::Cards(cards) => {
                let names = cards.tiles.iter().map(|tile| &*tile.name);
                self.tiles(names, Is::Tile, &cards.press);
                if let Some((_, page)) = &cards.open {
                    self.page(page);
                }
            }
            Body::Long { rows, under, .. } => {
                self.page(rows);
                self.page(under);
            }
        }
    }

    fn page(&mut self, page: &Page) {
        for row in &page.0 {
            self.row(row);
        }
    }

    fn row(&mut self, row: &Row) {
        if let Some(press) = &row.press {
            self.press(&row.words, Is::Row, press);
        }
        for control in &row.controls {
            self.control(control);
        }
    }

    fn control(&mut self, Control { name, kind }: &Control) {
        match kind {
            Kind::Button { press, .. } => self.press(name, Is::Button, press),
            Kind::Switch { is_on, turn } => {
                self.add(name, Is::Switch, turn.made, vec![Use::Turn(turn.clone(), !is_on)]);
            }
            Kind::Play { is_on, turn } => {
                self.add(name, Is::Play, turn.made, vec![Use::Turn(turn.clone(), !is_on)]);
            }
            Kind::Writes {
                text,
                lines: Lines::Each,
                typed,
                ..
            } => {
                for (is, words) in [(Is::Field, WRITES.into()), (Is::Return, another_line(text))] {
                    self.add(name, is, typed.made, vec![Use::Write(typed.clone(), words)]);
                }
            }
            Kind::Field { typed, entered, .. } | Kind::Writes { typed, entered, .. } => {
                let writes = Use::Write(typed.clone(), WRITES.into());
                self.add(name, Is::Field, typed.made, vec![writes]);
                self.press(name, Is::Return, entered);
            }
            Kind::Choice { options, choose, .. } => {
                self.choose(name, choose, options.iter().map(|option| &option.words));
            }
            Kind::Ways { ways, choose, .. } => self.choose(name, choose, ways.iter().map(|(_, words)| words)),
            Kind::Listens { ways, choose, .. } => self.choose(name, choose, ways.iter().map(|way| &way.heard)),
            Kind::Places { places, press } => self.choose(name, press, places.iter().map(|place| &place.name)),
            Kind::Minds { minds, press, .. } => {
                let names = minds.iter().map(|mind| &*mind.name);
                self.tiles(names, Is::Button, press);
            }
            Kind::Seconds { seconds, set } => {
                let steps = [-1, 1].into_iter().filter_map(|by| seconds.step(by));
                let uses = steps.map(|to| Use::Set(set.clone(), to.now));
                self.add(name, Is::Seconds, set.made, uses.collect());
            }
            Kind::Phrase(Phrase {
                tries: Some((_, press)),
                ..
            }) => self.press(name, Is::Button, press),
            Kind::Phrase(_) | Kind::Dart | Kind::Still(_) | Kind::Lesson(_) | Kind::Tally(_) => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::{Path, PathBuf};

    use super::*;

    /// Not on a page: the dart itself, and "Settings…" with ⌘,.
    const IN_THE_MENU_BAR: [&str; 2] = ["shell/icon.rs", "shell/menu.rs"];

    fn files(folder: &Path) -> Vec<PathBuf> {
        let there = fs::read_dir(folder).unwrap().map(|one| one.unwrap().path());
        let of = |path: PathBuf| if path.is_dir() { files(&path) } else { vec![path] };
        there.flat_map(of).collect()
    }

    /// What is in the program of a file, without its tests.
    fn code(file: &Path) -> String {
        let text = fs::read_to_string(file).unwrap();
        let ends = ["\nmod tests {", "\npub mod tests {"].map(|tests| text.find(tests).unwrap_or(text.len()));
        text[..ends[0].min(ends[1])].to_owned()
    }

    /// The functions that make a control, as somebody calls them. Each says
    /// `#[track_caller]`.
    fn makers(src: &Path) -> Vec<String> {
        let mut all = vec![];
        for file in files(&src.join("page")) {
            for after in code(&file).split("#[track_caller]\n").skip(1) {
                let name = after.split_once("fn ").unwrap().1.split(['(', '<']).next().unwrap();
                let is_of_something = after.starts_with(' ');
                all.push(match name {
                    "new" => "Do::new(".into(),
                    _ if is_of_something => format!(".{name}("),
                    _ => format!("{name}("),
                });
            }
        }
        all
    }

    /// Whether this line calls it, and nothing else of the same name.
    fn calls(line: &str, maker: &str) -> bool {
        let is_call = |at: usize| {
            let before = line[..at].chars().next_back().unwrap_or(' ');
            let is_free = maker.starts_with('.') || !(before.is_alphanumeric() || "_.".contains(before));
            is_free && !line[..at].ends_with("fn ") && !line[at + maker.len()..].starts_with(')')
        };
        !line.trim_start().starts_with("//") && line.match_indices(maker).any(|(at, _)| is_call(at))
    }

    /// Every line of the windows that makes one.
    fn made() -> BTreeSet<String> {
        let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let makers = makers(&src);
        assert!(makers.len() > 15, "{makers:?}");
        let mut all = BTreeSet::new();
        for file in files(&src) {
            let name = file.strip_prefix(&src).unwrap().to_str().unwrap().to_owned();
            let mut others = ["page/", "draw/", "testing/"].iter();
            if others.any(|folder| name.starts_with(folder)) || name.ends_with("tests.rs") {
                continue;
            }
            let code = code(&file);
            // A file may have a function of its own with that name.
            let makers = makers.iter().filter(|maker| !code.contains(&format!("\nfn {maker}")));
            let makers: Vec<_> = makers.collect();
            for (line, text) in (1..).zip(code.lines()) {
                if makers.iter().any(|maker| calls(text, maker)) {
                    all.insert(format!("{name}:{line}"));
                }
            }
        }
        all
    }

    #[test]
    fn each_control_that_the_pages_can_make_is_found() {
        let found: BTreeSet<String> = all().into_iter().map(|one| one.made).collect();
        let made = made();
        let unseen: Vec<_> = made.difference(&found).collect();
        let files = unseen.iter().map(|line| line.split(':').next().unwrap());
        assert_eq!(
            files.collect::<Vec<_>>(),
            IN_THE_MENU_BAR,
            "no sample shows what these lines make: add one to `states`. {unseen:#?}",
        );
        let unknown: Vec<_> = found.difference(&made).collect();
        assert!(
            unknown.is_empty(),
            "over what makes these stands no #[track_caller]: {unknown:#?}"
        );
    }

    #[test]
    fn each_control_has_a_name_for_whoever_hears_it() {
        let nameless: Vec<_> = all().into_iter().filter(|one| one.name.trim().is_empty()).collect();
        assert!(nameless.is_empty(), "{nameless:#?}");
    }
}
