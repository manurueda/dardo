//! What Dardo does again and again, in a file of the user, so that it goes on after a restart and after an update.

use std::cell::{Cell, RefCell};
use std::fs;
use std::path::{Path, PathBuf};

use dardo_kernel::private;
use dardo_repeat::Repeats;
use tokio::sync::watch;

use crate::complain;

pub struct KeptRepeats {
    file: PathBuf,
    all: RefCell<Repeats>,
    /// What the file has now.
    written: RefCell<Vec<u8>>,
    is_kept: Cell<bool>,
    news: watch::Sender<()>,
}

impl KeptRepeats {
    pub fn in_folder(data_dir: &Path) -> KeptRepeats {
        let file = data_dir.join("repeats.json");
        let written = fs::read(&file).unwrap_or_default();
        KeptRepeats {
            all: RefCell::new(Repeats::read(serde_json::from_slice(&written).unwrap_or_default())),
            file,
            written: RefCell::new(written),
            is_kept: Cell::new(true),
            news: watch::Sender::default(),
        }
    }

    pub fn read<T>(&self, read: impl FnOnce(&Repeats) -> T) -> T {
        read(&self.all.borrow())
    }

    /// Something of them changes. It is written down at once, and whoever follows them looks again.
    pub fn change<T>(&self, change: impl FnOnce(&mut Repeats) -> T) -> T {
        let changed = change(&mut self.all.borrow_mut());
        let kept = serde_json::to_vec(self.all.borrow().all()).unwrap_or_default();
        if kept != *self.written.borrow() && !(self.written.borrow().is_empty() && kept == b"[]") {
            let done = private::replace(&self.file, &kept);
            self.is_kept.set(done.is_ok());
            match done {
                Ok(()) => drop(self.written.replace(kept)),
                Err(error) => complain(&self.file, &error),
            }
        }
        self.stir();
        changed
    }

    /// The last change is in the file. With a full disk it is not, and after a restart nobody would know of it.
    pub fn is_kept(&self) -> bool {
        self.is_kept.get()
    }

    /// Whoever follows them looks again: something else that counts for them is another one now.
    pub fn stir(&self) {
        self.news.send_replace(());
    }

    pub fn follow(&self) -> watch::Receiver<()> {
        self.news.subscribe()
    }
}

#[cfg(test)]
mod tests {
    use dardo_lines::repeating::Repeating;
    use dardo_lines::{Grammar, Verb};
    use dardo_repeat::Wish;

    use super::*;

    const NOW: f64 = 1_800_000_000.0;

    fn wish(line: &str) -> Wish {
        match Grammar::default().read(line) {
            Some(Ok(line)) => match line.verb {
                Verb::Repeat(Repeating::Begins(every)) => Wish::of(*every, |_, _| NOW),
                other => panic!("{other:?}"),
            },
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn it_goes_on_after_a_restart() {
        let data = tempfile::tempdir().unwrap();
        let kept = KeptRepeats::in_folder(data.path());
        kept.change(|all| all.woke(NOW));
        assert!(
            !data.path().join("repeats.json").exists(),
            "nobody has asked for anything"
        );
        let news = kept.follow();
        kept.change(|all| all.begin(wish("every 3000 tell \"Get up\""), NOW).map(|_| ()).unwrap());
        assert!(news.has_changed().unwrap());
        let again = KeptRepeats::in_folder(data.path());
        let mut before = kept.read(|all| all.all().to_vec());
        // Nobody has just asked for one that was there before.
        before[0].at_once = false;
        assert_eq!(again.read(|all| all.all().to_vec()), before);
        again.change(|all| all.stop_all());
        assert!(KeptRepeats::in_folder(data.path()).read(|all| all.all().is_empty()));
    }

    #[test]
    fn a_file_that_nobody_can_read_is_none() {
        let data = tempfile::tempdir().unwrap();
        fs::write(data.path().join("repeats.json"), "{").unwrap();
        assert!(KeptRepeats::in_folder(data.path()).read(|all| all.all().is_empty()));
    }
}
