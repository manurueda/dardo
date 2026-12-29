//! They go back to an older version, tell that one something, and come to this one again. What each of those did with
//! their files is here in its own words, as it was published. Nothing that they told any of them is lost.

use std::collections::BTreeSet;
use std::mem;

use dardo_kernel::config::Book;
use dardo_knows::Page;

use super::*;

/// An older version at work.
trait Older {
    fn ask(&mut self, task: &str);
    fn tell(&mut self, what: &str);
    /// All that has this word.
    fn forget(&mut self, word: &str);
    /// What its model hears that they told it.
    fn knows(&self) -> Vec<String>;
}

/// Until 0.4.79. It noted by itself what began with "remember", and had no other memory.
mod v0_4_77 {
    use std::fs;
    use std::io;
    use std::path::{Path, PathBuf};

    use dardo_kernel::private;
    use serde::{Deserialize, Serialize};

    /// Of each kind.
    const KEPT: usize = 12;
    const REMEMBER: [&str; 2] = ["remember that ", "recuerda que "];

    #[derive(Serialize, Deserialize)]
    struct Entry {
        text: String,
    }

    #[derive(Default, Serialize, Deserialize)]
    #[serde(default)]
    struct Memory {
        tasks: Vec<Entry>,
        preferences: Vec<Entry>,
    }

    impl Memory {
        fn load(file: &Path) -> Memory {
            serde_json::from_slice(&fs::read(file).unwrap_or_default()).unwrap_or_default()
        }

        fn save(&self, file: &Path) -> io::Result<()> {
            private::replace(file, &serde_json::to_vec_pretty(self)?)
        }

        fn remember(&mut self, task: &str) {
            keep(&mut self.tasks, task);
            if let Some(preference) = preference(task) {
                keep(&mut self.preferences, preference);
            }
        }
    }

    fn keep(entries: &mut Vec<Entry>, text: &str) {
        entries.retain(|entry| entry.text.to_lowercase() != text.to_lowercase());
        entries.insert(0, Entry { text: text.into() });
        entries.truncate(KEPT);
    }

    fn preference(said: &str) -> Option<&str> {
        let starts = |with: &&str| {
            said.get(..with.len())
                .is_some_and(|start| start.eq_ignore_ascii_case(with))
        };
        REMEMBER
            .iter()
            .find(|with| starts(with))
            .map(|with| &said[with.len()..])
    }

    pub struct App(Memory, PathBuf);

    pub fn start(file: &Path) -> App {
        App(Memory::load(file), file.into())
    }

    impl super::Older for App {
        fn ask(&mut self, task: &str) {
            self.0.remember(task);
            self.0.save(&self.1).unwrap();
        }

        fn tell(&mut self, what: &str) {
            self.ask(&format!("Remember that {what}"));
        }

        fn forget(&mut self, _word: &str) {}

        fn knows(&self) -> Vec<String> {
            self.0.preferences.iter().map(|entry| entry.text.clone()).collect()
        }
    }
}

/// From 0.4.80 to 0.5.7. It kept sentences, and never looked into `knows.md`.
mod v0_4_80 {
    use std::fs;
    use std::io;
    use std::path::{Path, PathBuf};

    use dardo_kernel::private;
    use serde::{Deserialize, Serialize};

    const TASKS: usize = 12;
    /// Its brain took no more.
    const MOST: usize = 40;

    #[derive(Clone, Serialize, Deserialize)]
    struct Entry {
        text: String,
    }

    #[derive(Default, Serialize, Deserialize)]
    #[serde(default)]
    pub struct Memory {
        tasks: Vec<Entry>,
        #[serde(rename = "preferences", skip_serializing_if = "Vec::is_empty")]
        notes: Vec<Entry>,
        #[serde(rename = "remembered")]
        kept: Vec<Entry>,
    }

    impl Memory {
        pub fn load(file: &Path) -> Memory {
            serde_json::from_slice(&fs::read(file).unwrap_or_default()).unwrap_or_default()
        }

        pub fn save(&self, file: &Path) -> io::Result<()> {
            private::replace(file, &serde_json::to_vec_pretty(self)?)
        }

        pub fn remember(&mut self, task: &str) {
            self.tasks.insert(0, Entry { text: task.into() });
            self.tasks.truncate(TASKS);
        }

        pub fn kept(&self) -> Vec<String> {
            self.kept.iter().rev().map(|entry| entry.text.clone()).collect()
        }

        /// 0.5.8 had this for those who kept cards.
        pub fn hand_over(&mut self) {
            self.kept.clear();
        }

        pub fn keep(&mut self, all: Vec<String>) {
            if all.is_empty() {
                self.notes.clear();
            }
            self.kept = all.into_iter().rev().map(|text| Entry { text }).collect();
        }
    }

    pub struct App {
        pub memory: Memory,
        pub file: PathBuf,
    }

    pub fn start(file: &Path) -> App {
        App {
            memory: Memory::load(file),
            file: file.into(),
        }
    }

    impl App {
        pub fn keep(&mut self, change: impl FnOnce(&mut Vec<String>)) {
            let mut all = self.memory.kept();
            change(&mut all);
            self.memory.keep(all);
            self.memory.save(&self.file).unwrap();
        }
    }

    impl super::Older for App {
        fn ask(&mut self, task: &str) {
            self.memory.remember(task);
            self.memory.save(&self.file).unwrap();
        }

        fn tell(&mut self, what: &str) {
            assert!(self.memory.kept().len() < MOST, "it has room for more");
            self.keep(|all| all.push(what.into()));
        }

        fn forget(&mut self, word: &str) {
            self.keep(|all| all.retain(|one| !super::has(one, word)));
        }

        fn knows(&self) -> Vec<String> {
            self.memory.kept()
        }
    }
}

/// 0.5.8 and 0.6.0. The sentences stand in the same place, and it takes them back from `knows.md`. With `cards` in its
/// settings file all of it stands in there.
mod v0_5_8 {
    use std::path::Path;

    use dardo_data::today;
    use dardo_kernel::config::{Book, Card};
    use dardo_kernel::private;
    use dardo_kernel::redact::is_never_kept;
    use dardo_knows::Knows;
    use dardo_language::ENGLISH;

    use super::{Older, has, v0_4_80};

    pub struct App {
        old: v0_4_80::App,
        /// With cards.
        knows: Option<Knows>,
    }

    fn only(sentences: Vec<String>) -> Book {
        Book {
            sentences,
            cards: vec![],
        }
    }

    pub fn start(file: &Path, theirs: &Path, cards: bool) -> App {
        let mut old = v0_4_80::start(file);
        let mut knows = Knows::new(theirs.into());
        if cards {
            knows.look().unwrap();
            let before = old.memory.kept();
            if !before.is_empty() {
                knows.learn(&Book::default(), &only(before), today(), ENGLISH).unwrap();
                old.memory.hand_over();
                old.memory.save(file).unwrap();
            }
            return App {
                old,
                knows: Some(knows),
            };
        }
        if theirs.exists() {
            knows.look().unwrap();
            let mut sentences = knows.book().sentences.clone();
            sentences.retain(|one| !is_never_kept(one));
            if !sentences.is_empty() {
                let kept = old.memory.kept();
                old.keep(|all| all.extend(sentences.iter().filter(|one| !kept.contains(one)).cloned()));
                knows
                    .learn(&only(sentences), &Book::default(), today(), ENGLISH)
                    .unwrap();
            }
        }
        App { old, knows: None }
    }

    impl App {
        /// "Forget all that you know of me".
        pub fn forget_all(&mut self, theirs: &Path) {
            self.old.keep(Vec::clear);
            private::delete(theirs).unwrap();
            private::delete(&theirs.with_extension("json")).unwrap();
        }

        fn change(&mut self, change: impl FnOnce(&mut Book)) -> bool {
            let Some(knows) = &mut self.knows else { return false };
            let before = knows.book().clone();
            let mut after = before.clone();
            change(&mut after);
            knows.learn(&before, &after, today(), ENGLISH).unwrap();
            true
        }
    }

    impl Older for App {
        fn ask(&mut self, task: &str) {
            self.old.ask(task);
        }

        fn tell(&mut self, what: &str) {
            if !self.change(|book| book.sentences.push(what.into())) {
                self.old.tell(what);
            }
        }

        fn forget(&mut self, word: &str) {
            let is_done = self.change(|book| {
                book.sentences.retain(|one| !has(one, word));
                book.cards.retain(|card| !has(&card.told(), word));
            });
            if !is_done {
                self.old.forget(word);
            }
        }

        fn knows(&self) -> Vec<String> {
            let Some(knows) = &self.knows else {
                return self.old.knows();
            };
            let book = knows.book();
            let cards = book.cards.iter().map(Card::told);
            book.sentences.iter().cloned().chain(cards).collect()
        }
    }
}

fn has(line: &str, word: &str) -> bool {
    line.split(|c: char| !c.is_alphanumeric()).any(|one| one == word)
}

impl World {
    async fn runs(&mut self) {
        self.start();
        self.until(|view| view.doing.is_some()).await;
        settle().await;
    }

    /// They quit it, and what they had just told it is not lost by that.
    async fn quit(&mut self) {
        let Running {
            wishes,
            app,
            touches: _touches,
            view: _view,
            scene: _scene,
        } = self.running.take().unwrap();
        drop(wishes);
        app.await;
    }

    fn own(&self) -> dardo_kernel::config::Remembered {
        self.brains.started().last().unwrap().remembered.clone()
    }

    fn older(&self) -> v0_4_80::App {
        v0_4_80::start(&memory_file(&self.places()))
    }

    fn beside(&self, name: &str) -> PathBuf {
        self.places().folder.join(name)
    }

    /// What one before 0.4.80 noted by itself.
    fn notes(&self) -> Value {
        let text = fs::read(memory_file(&self.places())).unwrap_or_default();
        let file: Value = serde_json::from_slice(&text).unwrap_or_default();
        file.get("preferences").cloned().unwrap_or_else(|| json!([]))
    }
}

#[tokio::test(flavor = "local")]
async fn what_they_told_an_older_version_is_there_and_that_one_still_knows_it() {
    let mut world = World::new();
    fs::write(memory_file(&world.places()), TWO_SENTENCES).unwrap();
    world.runs().await;
    assert_eq!(world.known(), "# What Dardo knows of you\n\n- I walk\n- I use Zed\n");
    world.own().change_book(|book| book.cards.push(marta()));
    world.quit().await;
    let mut old = world.older();
    assert_eq!(old.knows(), ["-", "I walk", "I use Zed", "Marta: My partner"]);
    let left = Memory::load(&memory_file(&world.places()));
    assert_eq!(left.context(), "Recent tasks (newest first): open Notes");
    // First of all there was a copy of it. What they ask for is no part of that.
    let copy = fs::read_to_string(world.beside("memory.old.json")).unwrap();
    assert!(copy.contains("I use Zed") && copy.contains("I walk"), "{copy}");
    assert!(!copy.contains("open Notes") && !copy.contains("Marta"), "{copy}");
    // There they have one forgotten and tell it another.
    old.forget("Zed");
    old.tell("I run");
    world.runs().await;
    assert_eq!(world.knows(), ["I walk", "I run", "Marta: My partner"]);
    let copy = fs::read_to_string(world.beside("memory.old.json")).unwrap();
    assert!(copy.contains("I walk") && !copy.contains("Zed"), "{copy}");
    // And all of it, here: no copy is left.
    world.wish(Wish::Forget).await;
    world.quit().await;
    let left = fs::read_dir(world.places().folder).unwrap();
    let left: BTreeSet<_> = left
        .map(|file| file.unwrap().file_name().into_string().unwrap())
        .collect();
    for name in left
        .iter()
        .filter(|name| name.contains("memory") || name.contains("knows"))
    {
        let text = fs::read_to_string(world.beside(name)).unwrap();
        assert!(!text.contains("walk") && !text.contains("Marta"), "{name}: {text}");
    }
    assert!(
        !left.contains("knows.older.md") && !left.contains("memory.old.json"),
        "{left:?}"
    );
}

/// There that took their file as well, and here nothing is left of it either.
#[tokio::test(flavor = "local")]
async fn what_they_had_all_forgotten_in_another_version_stays_gone() {
    for has_cards in [false, true] {
        let mut world = World::new();
        fs::write(memory_file(&world.places()), TWO_SENTENCES).unwrap();
        world.runs().await;
        world.own().change_book(|book| book.cards.push(marta()));
        world.quit().await;
        let theirs = knows_file(&world.places());
        let mut old = v0_5_8::start(&memory_file(&world.places()), &theirs, has_cards);
        old.forget_all(&theirs);
        for is_told_more in [false, true] {
            if is_told_more {
                v0_5_8::start(&memory_file(&world.places()), &theirs, has_cards).tell("I run");
            }
            world.runs().await;
            let all = if is_told_more { vec!["I run"] } else { vec![] };
            assert_eq!(world.knows(), all, "{has_cards}");
            world.quit().await;
            for file in fs::read_dir(world.places().folder).unwrap() {
                let file = file.unwrap().path();
                let text = fs::read_to_string(&file).unwrap_or_default();
                assert!(!text.contains("walk") && !text.contains("Marta"), "{file:?}: {text}");
            }
        }
    }
}

/// Then nothing is left there that could say so.
#[tokio::test(flavor = "local")]
async fn the_last_one_that_they_forget_in_another_version_stays_gone() {
    for has_cards in [false, true] {
        let mut world = World::new();
        world.runs().await;
        world.own().change(|all| all.push("I walk".into()));
        world.quit().await;
        v0_5_8::start(&memory_file(&world.places()), &knows_file(&world.places()), has_cards).forget("walk");
        for _ in 0..2 {
            world.runs().await;
            assert_eq!(world.knows(), [""; 0], "{has_cards}");
            world.quit().await;
        }
    }
}

/// It goes by what an older version would, and nobody writes over that file. What they tell it then waits.
#[tokio::test(flavor = "local")]
async fn what_they_tell_it_while_their_file_cannot_be_read_is_not_lost() {
    let mut world = World::new();
    world.runs().await;
    world.own().change_book(|book| {
        book.sentences.push("I walk".into());
        book.cards.push(marta());
    });
    world.quit().await;
    let theirs = world.known();
    let broken = [theirs.as_bytes(), b"\xff"].concat();
    fs::write(knows_file(&world.places()), &broken).unwrap();
    for _ in 0..2 {
        world.runs().await;
        let knows = world.knows();
        assert!(is_in(&knows, "walk") && is_in(&knows, "Marta"), "{knows:?}");
        world.own().change(|all| all.retain(|one| one != "I run"));
        world.own().change(|all| all.push("I run".into()));
        world.quit().await;
        assert!(fs::read(knows_file(&world.places())).unwrap() == broken);
    }
    fs::write(knows_file(&world.places()), theirs).unwrap();
    world.runs().await;
    assert_eq!(world.knows(), ["I walk", "I run", "Marta: My partner"]);
    assert_eq!(
        world.known(),
        "# What Dardo knows of you\n\n- I walk\n- I run\n\n## Marta\nMy partner\n"
    );
}

/// Somebody has written in it by hand, or a disk was full.
#[tokio::test(flavor = "local")]
async fn a_file_of_an_older_version_that_nobody_can_read_is_put_aside() {
    let mut world = World::new();
    let half = &TWO_SENTENCES[..TWO_SENTENCES.len() - 4];
    fs::write(memory_file(&world.places()), half).unwrap();
    world.runs().await;
    world.wish(Wish::Ask("open Notes".into())).await;
    let aside = world.beside("memory.unreadable.json");
    assert_eq!(fs::read_to_string(&aside).unwrap(), half);
    world.wish(Wish::Forget).await;
    assert!(!aside.exists());
}

/// So many orders. Each is another one.
const SEEDS: u64 = 120;

struct Dice(u64);

impl Dice {
    fn roll(&mut self, sides: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as usize % sides
    }

    fn one(&mut self, of: &BTreeSet<String>) -> Option<String> {
        let at = self.roll(of.len().max(1));
        of.iter().nth(at).cloned()
    }
}

/// Each thing that they tell has a word of its own.
struct Journey {
    world: World,
    dice: Dice,
    count: usize,
    /// What they told, and had nobody forget.
    truth: BTreeSet<String>,
    /// What this version knew when they left it.
    left: BTreeSet<String>,
    /// Forgotten here, or there and then they came here.
    gone: BTreeSet<String>,
    /// Forgotten in the older version that is here last.
    gone_there: BTreeSet<String>,
    /// And then another older one came, which reads its own file alone. Nobody can say whether these come back.
    perhaps: BTreeSet<String>,
    steps: Vec<String>,
}

impl Journey {
    fn new(seed: u64) -> Journey {
        Journey {
            world: World::new(),
            dice: Dice(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15)),
            count: 0,
            truth: BTreeSet::new(),
            left: BTreeSet::new(),
            gone: BTreeSet::new(),
            gone_there: BTreeSet::new(),
            perhaps: BTreeSet::new(),
            steps: vec![format!("seed {seed}")],
        }
    }

    fn word(&mut self, does: &str) -> String {
        self.count += 1;
        let word = format!("tea{}", self.count);
        self.steps.push(format!("  {does} {word}"));
        word
    }

    fn tells(&mut self, does: &str) -> String {
        let word = self.word(does);
        self.truth.insert(word.clone());
        word
    }

    fn has_all(&self, all: &BTreeSet<String>, knows: &[String]) {
        let lost: Vec<_> = all.iter().filter(|word| !is_in(knows, word)).collect();
        assert!(lost.is_empty(), "{lost:?} lost: {:#?}\n{knows:#?}", self.steps);
    }

    /// One of all that it knows, with what else goes with that one.
    fn forgets(&mut self, knows: &[String]) -> Option<String> {
        let known: BTreeSet<String> = self.truth.iter().filter(|word| is_in(knows, word)).cloned().collect();
        let word = self.dice.one(&known)?;
        self.steps.push(format!("  forget {word}"));
        let left: Vec<String> = knows.iter().filter(|one| !has(one, &word)).cloned().collect();
        let gone: Vec<String> = known.into_iter().filter(|word| !is_in(&left, word)).collect();
        self.truth.retain(|word| !gone.contains(word));
        self.gone_there.extend(gone);
        Some(word)
    }

    async fn in_this_version(&mut self) {
        self.steps.push("this version".into());
        let notes = self.world.notes();
        self.world.runs().await;
        let knows = self.world.knows();
        let back = self.perhaps.iter().filter(|word| is_in(&knows, word));
        self.truth.extend(back.cloned());
        self.perhaps.clear();
        self.gone.append(&mut self.gone_there);
        self.has_all(&self.truth, &knows);
        let back: Vec<_> = self.gone.iter().filter(|word| is_in(&knows, word)).collect();
        assert!(back.is_empty(), "{back:?} back: {:#?}\n{knows:#?}", self.steps);
        let once = |one: &String| one != "-" && knows.iter().filter(|other| *other == one).count() == 1;
        assert!(knows.iter().all(once), "{:#?}\n{knows:#?}", self.steps);
        for _ in 0..self.dice.roll(5) {
            let own = self.world.own();
            match self.dice.roll(6) {
                0 | 1 => {
                    let word = self.tells("tell");
                    own.change(|all| all.push(format!("I like {word}"))).unwrap();
                }
                2 => {
                    let card = Card {
                        name: format!("Nora {}", self.tells("card")),
                        opens: Some("Slack".into()).filter(|_| self.dice.roll(2) == 0),
                        text: "My sister\nBy mail".into(),
                        ..Card::default()
                    };
                    own.change_book(|book| book.cards.push(card)).unwrap();
                }
                3 => {
                    let word = self.tells("on a card");
                    let write = |book: &mut Book| match book.cards.first_mut() {
                        Some(card) => card.text += &format!("\nShe likes {word}"),
                        None => book.sentences.push(format!("I like {word}")),
                    };
                    own.change_book(write).unwrap();
                }
                4 => {
                    if let Some(word) = self.forgets(&self.world.knows()) {
                        let forget = |book: &mut Book| {
                            book.sentences.retain(|one| !has(one, &word));
                            book.cards.retain(|card| !has(&card.told(), &word));
                        };
                        own.change_book(forget).unwrap();
                        self.gone.append(&mut self.gone_there);
                    }
                }
                _ => self.world.wish(Wish::Ask("open Notes".into())).await,
            }
            if self.dice.roll(3) > 0 {
                self.world.say("say", json!({"text": "Noted."})).await;
            }
        }
        self.world.quit().await;
        assert_eq!(self.world.notes(), notes, "{:#?}", self.steps);
        self.left = self.truth.clone();
        // They write in their file, and start Dardo later.
        if self.dice.roll(4) == 0 {
            let theirs = format!("- I like {}\n{}", self.tells("by hand"), self.world.known());
            fs::write(knows_file(&self.world.places()), theirs).unwrap();
        }
    }

    /// `is_next`: this version was here before it.
    fn in_an_older_one(&mut self, which: usize, is_next: bool) {
        self.steps
            .push(["0.4.77", "0.4.80", "0.5.8", "0.5.8 with cards"][which].into());
        let (file, theirs) = (memory_file(&self.world.places()), knows_file(&self.world.places()));
        let mut old: Box<dyn Older> = match which {
            0 => Box::new(v0_4_77::start(&file)),
            1 => Box::new(v0_4_80::start(&file)),
            2 => Box::new(v0_5_8::start(&file, &theirs, false)),
            _ => Box::new(v0_5_8::start(&file, &theirs, true)),
        };
        self.perhaps.append(&mut self.gone_there);
        if is_next && which > 0 {
            self.has_all(&self.left, &old.knows());
        }
        for _ in 0..self.dice.roll(4) {
            match self.dice.roll(4) {
                0 | 1 if which == 0 => {
                    let word = self.word("note");
                    old.tell(&format!("I like {word}"));
                }
                0 | 1 => {
                    let word = self.tells("tell");
                    old.tell(&format!("I like {word}"));
                }
                2 if which > 0 => {
                    if let Some(word) = self.forgets(&old.knows()) {
                        old.forget(&word);
                    }
                }
                _ => old.ask("open Notes"),
            }
        }
        // What stands nowhere any more, that one has lost by itself.
        let files = [file, theirs.clone(), theirs.with_extension("older.md")];
        let left: Vec<String> = files.map(|file| fs::read_to_string(file).unwrap_or_default()).into();
        let (truth, perhaps): (BTreeSet<_>, BTreeSet<_>) =
            self.truth.iter().cloned().partition(|word| is_in(&left, word));
        self.truth = truth;
        self.steps
            .extend(perhaps.iter().map(|word| format!("  it lost {word}")));
        self.perhaps.extend(perhaps);
        // One before 0.4.80 has dropped the list that this version gave it. Whether what was on that is forgotten or
        // lost since then says no file, and so it comes back.
        let [list, theirs, given] = &left[..] else {
            unreachable!()
        };
        let is_ours = list.contains(r#""-""#) || Page::read(theirs).book.sentences.iter().any(|one| one == "-");
        if !is_ours {
            let gone = mem::take(&mut self.gone_there);
            let (perhaps, gone): (BTreeSet<_>, BTreeSet<_>) = gone.into_iter().partition(|word| has(given, word));
            self.perhaps.extend(perhaps);
            self.gone_there = gone;
        }
    }
}

fn is_in(lines: &[String], word: &str) -> bool {
    lines.iter().any(|one| has(one, word))
}

/// To any version and from any, with what they tell each one, have forgotten and write by hand.
#[tokio::test(flavor = "local")]
async fn nothing_that_they_told_it_is_lost_in_any_order_of_versions() {
    for seed in 1..=SEEDS {
        let mut journey = Journey::new(seed);
        let mut is_next = false;
        for _ in 0..7 {
            let which = journey.dice.roll(8);
            match which {
                0..=3 => journey.in_an_older_one(which, is_next),
                _ => journey.in_this_version().await,
            }
            is_next = which > 3;
        }
        journey.in_this_version().await;
    }
}
