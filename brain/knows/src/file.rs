//! The file where it lies on this computer. They can write in it at any moment, so what stands there is what counts, and
//! nothing is ever written over what could not be read.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::time::SystemTime;
use std::{fs, io, mem};

use dardo_kernel::config::Book;
use dardo_kernel::private;
use dardo_language::{Date, Texts};

use crate::ends::tidy;
use crate::given::given;
use crate::join::joined;
use crate::needed::{Last, Needed};
use crate::offered::OFFERED;
use crate::older::Older;
use crate::page::Page;

/// In bytes. What is longer is another file.
const LONGEST: u64 = 256 * 1024;
/// Beside it, with what an older version was given to read: see [`Older`].
const FOR_OLDER: &str = "older.md";

pub struct Knows {
    path: PathBuf,
    page: Page,
    seen: Seen,
    /// Not all of what is known here could be written.
    is_unsaved: bool,
    /// `None`: nobody has looked yet.
    needed: Option<Needed>,
    /// Cards that are new or another since they were counted last.
    changed: BTreeSet<String>,
}

/// What came of the last look at it.
#[derive(PartialEq)]
enum Seen {
    NotYet,
    /// As it was then. `None`: there was no such file.
    Read(Option<Stamp>),
    /// For this reason nobody could.
    Unread(String),
}

/// When it changed last, and how long it is.
type Stamp = (SystemTime, u64);

impl Knows {
    /// The file is looked at later, or never.
    pub fn new(path: PathBuf) -> Knows {
        Knows {
            path,
            page: Page::default(),
            seen: Seen::NotYet,
            is_unsaved: false,
            needed: None,
            changed: BTreeSet::new(),
        }
    }

    /// What stood there at the last look, with what was learned since.
    pub fn book(&self) -> &Book {
        &self.page.book
    }

    /// They may have written in it since, or have deleted it. That it cannot be read is an error once, and until it can
    /// be again what is known stays.
    pub fn look(&mut self) -> io::Result<()> {
        let is = stamp(&self.path);
        if matches!((&self.seen, &is), (Seen::Read(was), Ok(is)) if was == is) {
            return Ok(());
        }
        match is.and_then(|is| Ok((is, read(&self.path, is)?))) {
            Ok((is, text)) => {
                let before = mem::replace(&mut self.page, Page::read(&text));
                self.is_unsaved = false;
                // At first all of them would be new.
                if self.seen != Seen::NotYet {
                    self.changes(&before.book);
                }
                self.seen = Seen::Read(is);
                Ok(())
            }
            Err(why) => {
                let is_news = !matches!(self.seen, Seen::Unread(_));
                self.seen = Seen::Unread(private::reason(&why));
                if is_news { Err(why) } else { Ok(()) }
            }
        }
    }

    /// A brain was given `before`, and has `after` now. It goes into the file beside what they wrote there meanwhile. It
    /// is known also when it could not be written.
    pub fn learn(&mut self, before: &Book, after: &Book, today: Date, texts: &Texts) -> io::Result<()> {
        // Why it cannot be read is why it cannot be written.
        let _ = self.look();
        let was = self.page.book.clone();
        self.page.book = joined(mem::take(&mut self.page.book), before, after, today);
        self.write(&was, today, texts)
    }

    /// They change it themselves, where all of it stands: what is there now, whatever a brain was given.
    pub fn change(&mut self, change: impl FnOnce(&mut Book), today: Date, texts: &Texts) -> io::Result<()> {
        let _ = self.look();
        let was = self.page.book.clone();
        change(&mut self.page.book);
        match self.page.book == was && !self.is_unsaved {
            true => Ok(()),
            false => self.write(&was, today, texts),
        }
    }

    fn write(&mut self, was: &Book, today: Date, texts: &Texts) -> io::Result<()> {
        tidy(&mut self.page.book, today);
        self.changes(was);
        // There was no file, and there is nothing to write into one.
        if self.seen == Seen::Read(None) && self.page.book == Book::default() {
            return Ok(());
        }
        self.is_unsaved = true;
        if let Seen::Unread(why) = &self.seen {
            return Err(io::Error::other(why.clone()));
        }
        private::replace(&self.path, self.page.write(texts).as_bytes())?;
        self.is_unsaved = false;
        self.seen = Seen::Read(stamp(&self.path)?);
        Ok(())
    }

    /// They named these cards, and `now` is as good as then, in seconds since 1970. The answer: those that nobody needed
    /// for long.
    pub fn asleep(&mut self, used: &BTreeSet<String>, now: u64) -> BTreeSet<String> {
        let path = self.path.with_extension("json");
        let read = || Needed::read(&fs::read_to_string(&path).unwrap_or_default());
        let needed = self.needed.get_or_insert_with(read);
        if needed.count(&self.page.book, used, &mem::take(&mut self.changed), now) {
            // Without it a card sleeps later, and nobody has to hear of that.
            let _ = private::replace(&path, needed.write().as_bytes());
        }
        needed.asleep(now)
    }

    /// When each card was needed last, by its name. Nobody knows it before the first look at who sleeps.
    pub fn last(&self) -> BTreeMap<String, Last> {
        self.needed
            .as_ref()
            .map(|needed| needed.all().clone())
            .unwrap_or_default()
    }

    /// They want all of it forgotten, and so also what no brain was given.
    pub fn clear(&mut self) -> io::Result<()> {
        *self = Knows::new(mem::take(&mut self.path));
        Knows::delete(&self.path)?;
        self.look()
    }

    /// All of it goes from this computer.
    pub fn delete(path: &Path) -> io::Result<()> {
        let beside = ["json", FOR_OLDER, OFFERED].map(|kind| private::delete(&path.with_extension(kind)));
        beside.into_iter().fold(private::delete(path), io::Result::and)
    }

    fn changes(&mut self, before: &Book) {
        let cards = self.page.book.cards.iter().filter(|card| !before.cards.contains(card));
        self.changed.extend(cards.map(|card| card.name.clone()));
    }

    /// `there` stands in the file of an older version, and that one has written it since, or this one could not write
    /// here. What is new or gone by that is so here, too.
    pub fn take_over(&mut self, there: &[String], today: Date, texts: &Texts) -> io::Result<()> {
        let before = self.page.book.clone();
        let mut after = before.clone();
        self.older().back(there, &mut after, self.seen == Seen::Read(None));
        if after == before && !self.is_unsaved {
            return Ok(());
        }
        self.learn(&before, &after, today, texts)
    }

    /// What is to stand there. `had`: what does now, and `asleep`: see [`Knows::asleep`]. `None`: not all of it is in
    /// this file, and nobody may go by what another one has.
    pub fn for_older(&self, had: &[String], asleep: &BTreeSet<String>, today: Date) -> Option<Older> {
        if self.is_unsaved || !matches!(self.seen, Seen::Read(_)) {
            return None;
        }
        let mut book = given(&self.page.book, today);
        // What that one was told itself stays there, whatever it is.
        let stays = |one: &&String| book.sentences.contains(one) || had.contains(one);
        book.sentences = self.page.book.sentences.iter().filter(stays).cloned().collect();
        Some(Older::of(book, asleep))
    }

    /// It stands there now. The answer: all that no longer does.
    pub fn stands_there(&self, older: Older, texts: &Texts) -> io::Result<Vec<String>> {
        let (mut gone, now) = (self.older().lines(), older.lines());
        gone.retain(|one| !now.contains(one));
        let path = self.path.with_extension(FOR_OLDER);
        match now.is_empty() {
            true => private::delete(&path)?,
            false => private::replace(&path, older.write(texts).as_bytes())?,
        }
        Ok(gone)
    }

    /// What stood there when somebody wrote it last. Without that, all of it is new.
    fn older(&self) -> Older {
        Older::read(&fs::read_to_string(self.path.with_extension(FOR_OLDER)).unwrap_or_default())
    }
}

fn stamp(path: &Path) -> io::Result<Option<Stamp>> {
    match fs::metadata(path) {
        Ok(info) => Ok(Some((info.modified()?, info.len()))),
        Err(why) if why.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(why) => Err(why),
    }
}

fn read(path: &Path, is: Option<Stamp>) -> io::Result<String> {
    match is {
        None => Ok(String::new()),
        Some((_, length)) if length > LONGEST => Err(io::ErrorKind::FileTooLarge.into()),
        Some(_) => fs::read_to_string(path),
    }
}

#[cfg(test)]
mod tests {
    use dardo_kernel::config::Card;
    use dardo_language::ENGLISH;

    use super::*;

    struct Folder(tempfile::TempDir);

    impl Folder {
        fn new(text: &str) -> Folder {
            let folder = Folder(tempfile::tempdir().unwrap());
            folder.write(text);
            folder
        }

        fn path(&self) -> PathBuf {
            self.0.path().join("own/knows.md")
        }

        /// As an editor does.
        fn write(&self, text: impl AsRef<[u8]>) {
            fs::create_dir_all(self.0.path().join("own")).unwrap();
            fs::write(self.path(), text).unwrap();
        }

        fn text(&self) -> String {
            fs::read_to_string(self.path()).unwrap()
        }

        /// Looked at once.
        fn knows(&self) -> Knows {
            let mut knows = Knows::new(self.path());
            knows.look().unwrap();
            knows
        }
    }

    fn today() -> Date {
        "2026-12-28".parse().unwrap()
    }

    fn told(book: &Book) -> Vec<String> {
        let cards = book.cards.iter().map(Card::told);
        book.sentences.iter().cloned().chain(cards).collect()
    }

    fn book(text: &str) -> Book {
        Page::read(text).book
    }

    #[test]
    fn what_they_change_by_hand_counts_at_the_next_look() {
        let folder = Folder::new("- I walk\n## Marta\nMy partner");
        let mut knows = folder.knows();
        assert_eq!(told(knows.book()), ["I walk", "Marta: My partner"]);
        folder.write("- I walk\n## Marta\nMy partner, on leave");
        knows.look().unwrap();
        assert_eq!(told(knows.book()), ["I walk", "Marta: My partner, on leave"]);
        fs::remove_file(folder.path()).unwrap();
        knows.look().unwrap();
        assert_eq!(told(knows.book()), [""; 0]);
    }

    /// With their title, and with what they wrote in the same minute.
    #[test]
    fn what_a_brain_learned_goes_into_the_file() {
        let folder = Folder::new("# For Dardo\n- I walk\n## Marta\nMy partner");
        let mut knows = folder.knows();
        let before = knows.book().clone();
        folder.write("# For Dardo\n- I walk\n## Marta\nMy partner\n### Her hours\nMornings\n## Nora\nMy sister");
        let after = book("- I walk\n- I use Zed\n## Marta\nopens: Slack\nMy partner");
        knows.learn(&before, &after, today(), ENGLISH).unwrap();
        let theirs = "# For Dardo\n\n- I walk\n- I use Zed\n\n## Marta\nopens: Slack\nMy partner\n### Her hours\nMornings\n\n\
                      ## Nora\nMy sister\n";
        assert_eq!(folder.text(), theirs);
        // Its own words are no news.
        let known = told(knows.book());
        knows.look().unwrap();
        assert_eq!(told(knows.book()), known);
        assert_eq!(told(folder.knows().book()), known);
    }

    /// And only when there is something to write.
    #[test]
    fn what_ended_long_ago_goes_from_the_file() {
        let theirs = "# Mine\n\n- I walk\n\n## Lisbon\nuntil: 2026-12-28\n\n## Marta\nMy partner\n";
        let folder = Folder::new(theirs);
        let mut knows = folder.knows();
        knows.look().unwrap();
        assert_eq!((folder.text().as_str(), knows.book().cards.len()), (theirs, 2));
        for (today, run, left) in [
            (
                "2027-01-27",
                "I run",
                "- I walk\n- I run\n\n## Lisbon\nuntil: 2026-12-28\n",
            ),
            ("2027-01-28", "I swim", "- I walk\n- I run\n- I swim\n"),
        ] {
            let today = today.parse().unwrap();
            knows.take_over(&[run.into()], today, ENGLISH).unwrap();
            assert_eq!(folder.text(), format!("# Mine\n\n{left}\n## Marta\nMy partner\n"));
        }
    }

    #[test]
    fn a_card_sleeps_until_somebody_needs_it_or_changes_it() {
        let folder = Folder::new("- I walk\n## Marta\nMy partner\n## Nora\nMy sister\n## Theo\nHer son");
        let times = folder.path().with_extension("json");
        let names = |names: &[&str]| -> BTreeSet<String> { names.iter().map(|name| (*name).into()).collect() };
        let none = names(&[]);
        let (now, spring) = (1_798_540_830, 1_798_540_830 + 95 * 86_400);
        assert_eq!(folder.knows().asleep(&none, now), none);
        // The app has started again.
        let mut knows = folder.knows();
        assert_eq!(knows.last(), BTreeMap::new());
        assert_eq!(knows.asleep(&names(&["Marta"]), spring), names(&["Nora", "Theo"]));
        folder.write("- I walk\n## Marta\nMy partner\n## Nora\nMy sister, in May\n## Theo\nHer son");
        knows.look().unwrap();
        assert_eq!(
            knows.asleep(&none, spring),
            names(&["Theo"]),
            "they wrote there by hand"
        );
        let last = |kept, used| Last { kept, used };
        let all = [
            ("Marta".into(), last(now, Some(spring))),
            ("Nora".into(), last(spring, None)),
            ("Theo".into(), last(now, None)),
        ];
        assert_eq!(knows.last(), BTreeMap::from(all));
        // Nothing is written where nothing is new.
        fs::remove_file(&times).unwrap();
        assert_eq!(knows.asleep(&none, spring), names(&["Theo"]));
        assert!(!times.exists());
        // A brain has something new of him, and Nora has gone.
        let before = knows.book().clone();
        let after = book("- I walk\n## Marta\nMy partner\n## Theo\nHer son, at school");
        knows.learn(&before, &after, today(), ENGLISH).unwrap();
        assert_eq!(knows.asleep(&none, spring), none);
        assert!(!fs::read_to_string(&times).unwrap().contains("Nora"));
        Knows::delete(&folder.path()).unwrap();
        assert!(!times.exists() && !folder.path().exists());
        assert!(Knows::delete(&folder.path()).is_ok(), "there is nothing to delete");
    }

    /// On the page where all of it stands. What they wrote into the file a moment ago is there, and what nobody could write
    /// is written with the next change.
    #[test]
    fn what_they_change_on_the_page_is_done_to_what_stands_there_now() {
        let folder = Folder::new("# Mine\n- I walk\n## Marta\nMy partner\n");
        let mut knows = folder.knows();
        folder.write("# Mine\n- I walk\n## Marta\nMy partner\n## Nora\nMy sister\n");
        let forgets = |book: &mut Book| book.cards.retain(|card| card.name != "Marta");
        knows.change(forgets, today(), ENGLISH).unwrap();
        assert_eq!(folder.text(), "# Mine\n\n- I walk\n\n## Nora\nMy sister\n");
        let was = stamp(&folder.path()).unwrap();
        knows.change(|_| {}, today(), ENGLISH).unwrap();
        assert_eq!(stamp(&folder.path()).unwrap(), was, "nothing is another one");
        // They have no file yet.
        let empty = Folder(tempfile::tempdir().unwrap());
        let mut knows = Knows::new(empty.path());
        knows.change(|_| {}, today(), ENGLISH).unwrap();
        assert!(!empty.path().exists());
        let adds = |book: &mut Book| book.sentences.push("I walk".into());
        knows.change(adds, today(), ENGLISH).unwrap();
        assert_eq!(told(&empty.knows().page.book), ["I walk"]);
    }

    #[test]
    fn all_that_goes_leaves_no_file() {
        let folder = Folder::new("# Mine\n- I walk\n## The door\nIts code is 4711");
        let mut knows = folder.knows();
        let before = book("- I walk");
        knows.clear().unwrap();
        assert_eq!(told(knows.book()), [""; 0]);
        knows.learn(&before, &Book::default(), today(), ENGLISH).unwrap();
        assert!(!folder.path().exists());
        knows.learn(&Book::default(), &before, today(), ENGLISH).unwrap();
        assert_eq!(folder.text(), "# What Dardo knows of you\n\n- I walk\n");
    }

    #[test]
    fn a_file_that_cannot_be_read_is_never_written_over() {
        let long = "x".repeat(LONGEST as usize + 1);
        for wrong in [&b"- I walk \xff\xfe"[..], long.as_bytes()] {
            let folder = Folder::new("");
            folder.write(wrong);
            let mut knows = Knows::new(folder.path());
            assert!(knows.look().is_err(), "they hear why");
            assert!(knows.look().is_ok(), "and once is enough");
            let after = book("## Marta\nMy partner");
            assert!(knows.learn(&Book::default(), &after, today(), ENGLISH).is_err());
            assert!(fs::read(folder.path()).unwrap() == wrong);
            assert_eq!(told(knows.book()), ["Marta: My partner"], "until the end of this day");
            // They mend it, and it counts again.
            folder.write("- I walk");
            knows.look().unwrap();
            assert_eq!(told(knows.book()), ["I walk"]);
            knows.learn(&book("- I walk"), &after, today(), ENGLISH).unwrap();
            assert_eq!(folder.text(), "# What Dardo knows of you\n\n## Marta\nMy partner\n");
        }
    }

    /// Nothing changes in it when they give its rights back.
    #[cfg(unix)]
    #[test]
    fn it_is_read_as_soon_as_it_can_be() {
        use std::os::unix::fs::PermissionsExt;
        let folder = Folder::new("- I walk");
        let may = |mode| fs::set_permissions(folder.path(), fs::Permissions::from_mode(mode)).unwrap();
        may(0o000);
        // Whoever may do everything reads it all the same.
        if fs::read(folder.path()).is_ok() {
            return;
        }
        let mut knows = Knows::new(folder.path());
        assert_eq!(knows.look().unwrap_err().kind(), io::ErrorKind::PermissionDenied);
        assert!(
            knows
                .learn(&Book::default(), &book("- I run"), today(), ENGLISH)
                .is_err()
        );
        may(0o600);
        knows.look().unwrap();
        assert_eq!(told(knows.book()), ["I walk"]);
    }

    /// The same way back and forth, however often.
    #[test]
    fn what_they_told_an_older_version_moves_into_a_file_that_they_can_read() {
        let folder = Folder::new("");
        fs::remove_file(folder.path()).unwrap();
        let mut knows = folder.knows();
        let mut there = ["I walk", "I use Zed"].map(String::from).to_vec();
        knows.take_over(&there, today(), ENGLISH).unwrap();
        assert_eq!(folder.text(), "# What Dardo knows of you\n\n- I walk\n- I use Zed\n");
        // Now it has cards, and that one knows them, too.
        let before = knows.book().clone();
        let after = book("- I walk\n- I use Zed\n## Marta\nMy partner");
        knows.learn(&before, &after, today(), ENGLISH).unwrap();
        let older = knows.for_older(&there, &BTreeSet::new(), today()).unwrap();
        there = older.lines();
        assert_eq!(there[1..], ["I walk", "I use Zed", "Marta: My partner"]);
        assert_eq!(knows.stands_there(older, ENGLISH).unwrap(), [""; 0]);
        // They told it something more there, and had something forgotten.
        there[1] = "I run".into();
        let mut knows = folder.knows();
        knows.take_over(&there, today(), ENGLISH).unwrap();
        assert_eq!(told(folder.knows().book()), ["I use Zed", "I run", "Marta: My partner"]);
        let older = knows.for_older(&there, &BTreeSet::new(), today()).unwrap();
        assert_eq!(
            knows.stands_there(older, ENGLISH).unwrap(),
            ["I walk"],
            "in no copy of it"
        );
        let beside = folder.path().with_extension("older.md");
        assert!(beside.exists());
        knows.clear().unwrap();
        assert!(!beside.exists());
        let older = knows.for_older(&there, &BTreeSet::new(), today()).unwrap();
        assert_eq!(knows.stands_there(older, ENGLISH).unwrap(), [""; 0]);
        assert!(!beside.exists(), "nothing is known");
    }

    /// Of the number of an identity document an older version knows only when it was told that itself.
    #[test]
    fn an_older_version_gets_no_secret() {
        let folder = Folder::new("- I walk\n- My DNI is 12345678Z\n## The door\nIts code is 4711");
        let told = |had: &[&str]| {
            let had: Vec<String> = had.iter().map(|one| (*one).into()).collect();
            let older = folder.knows().for_older(&had, &BTreeSet::new(), today()).unwrap();
            older.lines()[1..].to_vec()
        };
        assert_eq!(told(&[]), ["I walk"]);
        assert_eq!(told(&["My DNI is 12345678Z"]), ["I walk", "My DNI is 12345678Z"]);
    }

    /// Who told it something has it kept once there is room again, and nobody goes by another file until then.
    #[cfg(unix)]
    #[test]
    fn what_could_not_be_written_is_written_later() {
        use std::os::unix::fs::PermissionsExt;

        let folder = Folder::new("- I walk");
        let mut knows = folder.knows();
        let may = |mode| fs::set_permissions(folder.0.path().join("own"), fs::Permissions::from_mode(mode)).unwrap();
        may(0o500);
        let (before, after) = (book("- I walk"), book("- I walk\n## Marta\nMy partner"));
        // Whoever may do everything writes it all the same.
        if knows.learn(&before, &after, today(), ENGLISH).is_ok() {
            return may(0o700);
        }
        assert!(knows.for_older(&[], &BTreeSet::new(), today()).is_none());
        assert!(knows.take_over(&[], today(), ENGLISH).is_err());
        may(0o700);
        knows.take_over(&[], today(), ENGLISH).unwrap();
        assert_eq!(told(folder.knows().book()), ["I walk", "Marta: My partner"]);
        assert!(knows.for_older(&[], &BTreeSet::new(), today()).is_some());
    }

    #[cfg(unix)]
    #[test]
    fn nobody_else_on_this_computer_reads_it() {
        use std::os::unix::fs::PermissionsExt;
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("own/knows.md");
        let mut knows = Knows::new(path.clone());
        knows.take_over(&["I walk".into()], today(), ENGLISH).unwrap();
        assert_eq!(fs::metadata(path).unwrap().permissions().mode() & 0o077, 0);
    }
}
