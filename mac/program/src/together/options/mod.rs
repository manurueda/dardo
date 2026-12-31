//! Every control of the windows, pressed while all of the program runs behind
//! them: what it promises happens, the next Dardo with the same files holds to
//! it, and pressed back it is as it was.
//!
//! Which controls there are nobody writes down here: the pages themselves say
//! it (`dardo_ui::testing::options`), and one without a proof fails a test.

mod before_it_acts;
mod beside;
mod first_window;
mod general;
mod history;
mod knows;
mod learn;
mod menu;
mod privacy;
mod quickly;
mod repeats;
mod voice;

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::ops::Deref;
use std::panic::catch_unwind;
use std::sync::LazyLock;
use std::time::{SystemTime, UNIX_EPOCH};

use dardo_app::{Settings, View, Wish};
use dardo_kernel::testing::Reply;
use dardo_language::ENGLISH;
use dardo_stage::testing::Read;
use dardo_ui::testing::options::{self, At, BESIDE, Found, Is, One, Use};
use dardo_ui::testing::page::Page;
use dardo_ui::testing::{Own, Shown, Todo, Window, samples};
use futures_util::future::LocalBoxFuture;
use tokio::runtime::{Builder, LocalOptions};

use super::marked::kept;
use super::now;
use super::world::World;

/// Some controls, by what they are and what they are called, with what each of
/// them promises. Then what shows that it is so.
pub(super) type Proof = (
    &'static [(Is, &'static str, &'static str)],
    fn() -> LocalBoxFuture<'static, ()>,
);

/// In a name, for what is theirs or can change: "Delete {}?". Alone it is whatever
/// they call something, and then only one line of the pages may make it.
pub(super) const THEIRS: &str = "{}";

const PAGES: [(&str, &[Proof]); 12] = [
    ("Menu", menu::PROOFS),
    ("Goes on by itself", repeats::PROOFS),
    ("First window", first_window::PROOFS),
    (BESIDE, beside::PROOFS),
    ("General", general::PROOFS),
    ("Voice", voice::PROOFS),
    ("Before it acts", before_it_acts::PROOFS),
    ("Privacy", privacy::PROOFS),
    ("What it knows", knows::PROOFS),
    ("History", history::PROOFS),
    ("What you can say", learn::SAY),
    ("What’s new", learn::NEWS),
];

/// What is asked of whoever is to think, under the six keys. Tests of their own press all
/// of it: `mac/ui/src/pages/minds.rs`, `mac/app/src/app/tests`. There each of those who can
/// think is a button, too.
const UNDER_THE_KEYS: [(Is, &str); 11] = [
    (Is::Button, ENGLISH.first_steps.install_claude),
    (Is::Button, ENGLISH.first_steps.sign_in),
    (Is::Button, ENGLISH.who_thinks.get_it),
    (Is::Button, ENGLISH.who_thinks.make_key),
    (Is::Button, ENGLISH.menu_box.try_again),
    (Is::Field, "Paste your {} key"),
    (Is::Return, "Paste your {} key"),
    (Is::Field, ENGLISH.who_thinks.address),
    (Is::Return, ENGLISH.who_thinks.address),
    (Is::Field, ENGLISH.who_thinks.find_another),
    (Is::Return, ENGLISH.who_thinks.find_another),
];
const OF_WHO_THINKS: &str = "pages/minds.rs";
const SIX_KEYS: [&str; 6] = ["Claude Code", "ChatGPT", "Gemini", "This Mac", "Your server", "Others"];

/// Nobody has to be told how it goes, and nothing is new to them.
fn at_home() -> Settings {
    Settings {
        welcomed: true,
        known_news: usize::MAX,
        ..Settings::default()
    }
}

/// All that there is, found once for all of these tests.
static ALL: LazyLock<BTreeSet<Found>> = LazyLock::new(options::all);

/// Controls, each with one of its options. Without one, where it has none.
type Options = BTreeSet<(Found, String)>;

thread_local! {
    /// What the proof that runs has used, and what it chose there.
    static USED: RefCell<Options> = RefCell::default();
    /// All that it could have chosen on the way.
    static OFFERED: RefCell<Options> = RefCell::default();
}

/// Somebody at the windows of a Dardo that runs.
pub(super) struct Windows {
    world: World,
    /// The one in the editor that is in front.
    button: &'static str,
    pub own: Own,
    pub shown: Shown,
    /// What only a Mac does: to open a page of the web, to copy, to quit.
    pub asked: Vec<Todo>,
}

impl Deref for Windows {
    type Target = World;

    fn deref(&self) -> &World {
        &self.world
    }
}

impl Windows {
    /// An editor with the button "New note" is in front.
    pub async fn new(settings: Settings, replies: impl IntoIterator<Item = Reply>) -> Windows {
        Windows::with("New note", settings, replies).await
    }

    pub async fn with(button: &'static str, settings: Settings, replies: impl IntoIterator<Item = Reply>) -> Windows {
        let world = World::new(settings, button, replies).await;
        Windows {
            button,
            ..Windows::of(world)
        }
    }

    /// They have the box in front of them.
    pub fn of(world: World) -> Windows {
        Windows {
            world,
            button: "New note",
            own: samples::own(),
            shown: Shown::Box,
            asked: vec![],
        }
    }

    /// They quit it, start it once more and go to the same page.
    pub async fn again(self, replies: impl IntoIterator<Item = Reply>) -> Windows {
        let world = self.world.again(self.button, replies).await;
        Windows {
            button: self.button,
            shown: self.shown,
            ..Windows::of(world)
        }
    }

    /// What they look at now.
    pub fn at(&self) -> At {
        let view = self.view.borrow().clone();
        let mut own = self.own.again();
        own.clock.now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs_f64();
        own.clock.language = view.shown_in;
        At {
            shown: self.shown,
            view,
            own,
        }
    }

    /// All there is to read and to use.
    pub fn whole(&self) -> String {
        let at = self.at();
        let all: Vec<_> = at.all().into_iter().map(|one| one.found.name).collect();
        format!("{}\n{}", at.rows().words().join("\n"), all.join("\n"))
    }

    pub fn page(&self) -> Page {
        self.at().rows()
    }

    /// The names on the tiles.
    pub fn tiles(&self) -> Vec<String> {
        let all = self.at().all().into_iter();
        all.filter(|one| one.found.is == Is::Tile)
            .map(|one| one.found.name)
            .collect()
    }

    /// The files of theirs with these words in them.
    pub fn files_with(&self, words: &str) -> Vec<String> {
        let files = kept(self.home.path()).into_iter();
        let have_them = files.filter(|(_, bytes)| String::from_utf8_lossy(bytes).contains(words));
        have_them.map(|(name, _)| name).collect()
    }

    /// How many files there are with their voice.
    pub fn recordings(&self) -> usize {
        let files = kept(self.home.path()).into_iter();
        files.filter(|(name, _)| name.ends_with(".wav")).count()
    }

    pub fn read(&self) -> Read {
        self.scene.borrow().read(now())
    }

    pub fn view(&self) -> View {
        self.view.borrow().clone()
    }

    /// From the box to this page of the settings.
    pub async fn opens(&mut self, window: Window) {
        self.own.open(window);
        self.comes_of_it().await;
        assert_eq!(self.shown, Shown::Window(window));
    }

    /// A button, words that one can click, a tile, a page of the list or Esc.
    pub async fn press(&mut self, name: &str) {
        let kinds = [Is::Button, Is::Row, Is::Tile, Is::Page, Is::Esc];
        self.uses(name, |one| kinds.contains(&one.found.is).then(|| one.uses[0].clone()))
            .await;
    }

    pub async fn turn(&mut self, name: &str, on: bool) {
        self.uses(name, |one| match &one.uses[0] {
            Use::Turn(turn, _) => Some(Use::Turn(turn.clone(), on)),
            _ => None,
        })
        .await;
    }

    pub async fn choose(&mut self, name: &str, option: &str) {
        self.uses(name, |one| {
            let place = one.options.iter().position(|words| words == option);
            place.map(|place| one.uses[place].clone())
        })
        .await;
    }

    pub async fn set(&mut self, name: &str, seconds: u32) {
        self.uses(name, |one| match &one.uses[0] {
            Use::Set(set, _) => Some(Use::Set(set.clone(), seconds)),
            _ => None,
        })
        .await;
    }

    pub async fn write(&mut self, name: &str, text: &str) {
        self.uses(name, |one| match &one.uses[0] {
            Use::Write(write, _) => Some(Use::Write(write.clone(), text.into())),
            _ => None,
        })
        .await;
    }

    /// Return in that field.
    pub async fn enter(&mut self, name: &str) {
        self.uses(name, |one| (one.found.is == Is::Return).then(|| one.uses[0].clone()))
            .await;
    }

    /// The first one of that name that can be used so.
    async fn uses(&mut self, name: &str, how: impl Fn(&One) -> Option<Use>) {
        let all = self.at().all();
        let named = all.iter().filter(|one| one.found.name == name);
        let Some((one, does)) = named.map(|one| (one, how(one))).find(|(_, does)| does.is_some()) else {
            let names: Vec<_> = all.iter().map(|one| (one.found.is, &*one.found.name)).collect();
            panic!("no {name:?} for that in {names:?}");
        };
        let chosen = match does {
            Some(Use::Choose(_, place)) => one.options.get(place).cloned().unwrap_or_default(),
            _ => String::new(),
        };
        USED.with_borrow_mut(|used| used.insert((one.found.clone(), chosen)));
        let options = |one: &One| {
            one.options
                .iter()
                .map(|option| (one.found.clone(), option.clone()))
                .collect::<Vec<_>>()
        };
        OFFERED.with_borrow_mut(|offered| offered.extend(all.iter().flat_map(options)));
        does.expect("it was found").run(&mut self.own);
        self.comes_of_it().await;
    }

    /// What the windows ask for goes where it goes in the program, and nothing is
    /// left to do when this is over.
    pub async fn comes_of_it(&mut self) {
        for todo in self.own.take_todo() {
            match todo {
                Todo::Wish(wish) => self.wishes.send(wish).unwrap(),
                Todo::Open(Window::Settings) => self.looks_at(Window::General),
                Todo::Open(window) => self.looks_at(window),
                other => self.asked.push(other),
            }
        }
        self.pass(0.1).await;
        let view = self.view();
        self.own.hear(&view);
    }

    /// Another page forgets what the one before it asked, and finds out what it
    /// needs.
    fn looks_at(&mut self, window: Window) {
        self.shown = Shown::Window(window);
        self.own.turn_away();
        if matches!(window, Window::General | Window::FirstSteps) {
            self.wishes.send(Wish::SeeOffers).unwrap();
        }
    }
}

/// Whether something can be called so, by the name in a proof.
fn fits(name: &str, called: &str) -> bool {
    let Some((before, after)) = name.split_once(THEIRS) else {
        return name == called;
    };
    called.strip_prefix(before).is_some_and(|rest| {
        let mut ends = (0..=rest.len()).filter(|at| rest.is_char_boundary(*at));
        ends.any(|at| fits(after, &rest[at..]))
    })
}

/// Runs the proofs of a page, each in a program of its own.
fn holds(page: &str) {
    let (_, proofs) = PAGES.iter().find(|(name, _)| *name == page).unwrap();
    let (mut wrong, mut used) = (vec![], Options::new());
    for (controls, shows) in *proofs {
        eprintln!("{page}: {controls:#?}");
        match catch_unwind(|| holds_there(page, controls, *shows)) {
            Ok(these) => used.extend(these),
            Err(_) => wrong.push(controls),
        }
    }
    assert!(wrong.is_empty(), "{page}: these do not do what they say: {wrong:#?}");
    // Two of one name are two, and each does something of its own.
    let is_used = |one: &Found| used.iter().any(|(of, _)| (of.is, &of.made) == (one.is, &one.made));
    let here = ALL.iter().filter(|one| one.page == page && !is_elsewhere(one));
    let unused: Vec<_> = here.filter(|one| !is_used(one)).collect();
    assert!(unused.is_empty(), "{page}: no proof uses these: {unused:#?}");
}

/// What the proof has used.
fn holds_there(page: &str, controls: &[(Is, &str, &str)], shows: fn() -> LocalBoxFuture<'static, ()>) -> Options {
    USED.take();
    OFFERED.take();
    let mut runtime = Builder::new_current_thread();
    let runtime = runtime.enable_all().start_paused(true);
    let runtime = runtime.build_local(LocalOptions::default()).unwrap();
    runtime.block_on(shows());
    let (used, offered) = (USED.take(), OFFERED.take());
    for (is, name, _) in controls {
        let is_it = |one: &Found| (one.page, one.is) == (page, *is) && fits(name, &one.name);
        // In another language it has another name, and the same line makes it.
        let made: BTreeSet<_> = used
            .iter()
            .filter(|(one, _)| is_it(one))
            .map(|(one, _)| &one.made)
            .collect();
        assert!(!made.is_empty(), "nobody uses {is:?} {name:?} here: {used:?}");
        let of_it = |all: &Options| -> BTreeSet<String> {
            let these = all.iter().filter(|(one, _)| one.is == *is && made.contains(&one.made));
            these.map(|(_, option)| option.clone()).collect()
        };
        let (offered, chosen) = (of_it(&offered), of_it(&used));
        let never: Vec<_> = offered.difference(&chosen).collect();
        assert!(never.is_empty(), "nobody chooses {never:?} of {name:?}");
    }
    used
}

fn is_about(one: &Found, name: &str, is: Is) -> bool {
    is == one.is && fits(name, &one.name)
}

/// Tests of their own press it.
fn is_elsewhere(one: &Found) -> bool {
    // Whoever they take from the others has a key of its own then, and the six can also be found by their names.
    let is_a_key = ALL.iter().any(|key| key.name == SIX_KEYS[5] && key.made == one.made);
    let is_one_of_the_six = is_a_key && SIX_KEYS.contains(&&*one.name);
    let is_under_the_keys = one.made.starts_with(OF_WHO_THINKS) && !is_one_of_the_six;
    let thinks = || dardo_providers::all().any(|can| can.name == one.name);
    is_under_the_keys && (thinks() || UNDER_THE_KEYS.iter().any(|(is, name)| is_about(one, name, *is)))
}

/// Every control that the pages can show stands in [`PAGES`], and nothing else.
#[test]
fn each_control_has_a_proof() {
    let (elsewhere, all): (Vec<&Found>, Vec<&Found>) = ALL.iter().partition(|one| is_elsewhere(one));
    for (is, name) in UNDER_THE_KEYS {
        let is_there = elsewhere.iter().any(|one| is_about(one, name, is));
        assert!(is_there, "nothing under the keys is a {is:?} {name:?} any more");
    }
    let proofs = |page: &'static str| {
        let of = PAGES.iter().filter(move |(name, _)| *name == page);
        of.flat_map(|(_, proofs)| proofs.iter().flat_map(|(controls, _)| *controls))
    };
    let named = |one: &Found| proofs(one.page).any(|(is, name, _)| *name != THEIRS && is_about(one, name, *is));
    let mut theirs: BTreeMap<_, BTreeSet<&str>> = BTreeMap::new();
    let mut unproven = vec![];
    for one in all.iter().copied() {
        if named(one) {
            continue;
        }
        match proofs(one.page).any(|(is, name, _)| is_about(one, name, *is)) {
            true => _ = theirs.entry((one.page, one.is)).or_default().insert(&one.made),
            false => unproven.push(one),
        }
    }
    assert!(
        unproven.is_empty(),
        "nothing shows that these do what they promise: {unproven:#?}"
    );
    let several: Vec<_> = theirs.iter().filter(|(_, made)| made.len() > 1).collect();
    assert!(
        several.is_empty(),
        "one proof for things that are not the same: {several:#?}"
    );
    for (page, proofs) in PAGES {
        for (is, name, _) in proofs.iter().flat_map(|(controls, _)| *controls) {
            let is_there = all.iter().any(|one| one.page == page && is_about(one, name, *is));
            assert!(is_there, "{page} has no {is:?} {name:?} any more");
        }
    }
}

#[test]
fn what_opens_under_the_icon_does_what_it_says() {
    holds("Menu");
}

#[test]
fn what_opens_under_the_rings_does_what_it_says() {
    holds("Goes on by itself");
}

#[test]
fn the_first_window_does_what_it_says() {
    holds("First window");
}

#[test]
fn the_list_of_the_pages_does_what_it_says() {
    holds(BESIDE);
}

#[test]
fn general_does_what_it_says() {
    holds("General");
}

#[test]
fn voice_does_what_it_says() {
    holds("Voice");
}

#[test]
fn before_it_acts_does_what_it_says() {
    holds("Before it acts");
}

#[test]
fn privacy_does_what_it_says() {
    holds("Privacy");
}

#[test]
fn what_it_knows_does_what_it_says() {
    holds("What it knows");
}

#[test]
fn history_does_what_it_says() {
    holds("History");
}

#[test]
fn what_one_can_say_does_what_it_says() {
    holds("What you can say");
}

#[test]
fn what_is_new_does_what_it_says() {
    holds("What’s new");
}
