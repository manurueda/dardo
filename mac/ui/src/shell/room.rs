//! How much of what stands beside the dart the menu bar has room for.

use crate::page::Beside;

/// macOS shows nothing at all of what has no room. So much later it is sure that this is why.
const SURE: u8 = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Room {
    less: Less,
    /// So many times in a row nobody could see it.
    unseen: u8,
    /// Nobody sees the dart without the rest either: all of the menu bar is hidden.
    is_hidden: bool,
    /// The last one that somebody could see.
    seen: Option<Less>,
    /// That one is tried once more.
    is_tried: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
enum Less {
    #[default]
    Nothing,
    Words,
    /// All but the ring of the one that comes first.
    Others,
    All,
}

impl Room {
    /// Whether one sees the dart now, with what stands beside it.
    pub fn look(&mut self, is_seen: bool) {
        if is_seen {
            (self.unseen, self.is_hidden) = (0, false);
            // There was room for more before it was gone: then the menu bar was, as behind an app that fills the screen.
            let before = self.seen.filter(|before| *before < self.less && !self.is_tried);
            self.is_tried = before.is_some();
            match before {
                Some(before) => self.less = before,
                None => self.seen = Some(self.less),
            }
            return;
        }
        if self.is_hidden {
            return;
        }
        self.unseen += 1;
        if self.unseen < SURE {
            return;
        }
        self.unseen = 0;
        self.less = match self.less {
            Less::Nothing => Less::Words,
            Less::Words => Less::Others,
            Less::Others => Less::All,
            Less::All => {
                self.is_hidden = true;
                Less::Nothing
            }
        };
    }

    pub fn fits(self, all: Beside) -> Option<Beside> {
        let words = String::new();
        match self.less {
            Less::Nothing => Some(all),
            Less::Words => Some(Beside { says: words, ..all }),
            Less::Others => {
                let first = all.rounds.last().cloned();
                Some(Beside {
                    rounds: first.into_iter().collect(),
                    says: words,
                    ..all
                })
            }
            Less::All => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::page::Round;

    fn two() -> Beside {
        let round = |app: &str| Round::at(0.0, 300.0, 600, false).of(Some(app.into()));
        Beside {
            rounds: vec![round("Mail"), round("Messages")],
            says: "4 min".into(),
            means: "Every 10 min: See whether Ada has written".into(),
        }
    }

    fn unseen(room: &mut Room) {
        (0..SURE).for_each(|_| room.look(false));
    }

    #[test]
    fn the_words_go_first_and_then_the_rings_but_one() {
        let mut room = Room::default();
        room.look(false);
        assert_eq!(room.fits(two()), Some(two()), "it can be on its way");
        unseen(&mut room);
        let fits = room.fits(two()).unwrap();
        assert_eq!((fits.rounds.len(), &*fits.says), (2, ""));
        unseen(&mut room);
        let fits = room.fits(two()).unwrap();
        assert_eq!(fits.rounds, two().rounds[1..], "the one that comes first");
        unseen(&mut room);
        assert_eq!(room.fits(two()), None);
        room.look(true);
        assert_eq!(room.fits(two()), None, "the dart alone has room");
    }

    /// However long they were in an app that fills the screen.
    #[test]
    fn what_had_room_comes_back_with_the_menu_bar() {
        for seconds in 1..20 {
            let mut room = Room::default();
            room.look(true);
            (0..seconds).for_each(|_| room.look(false));
            (0..2).for_each(|_| room.look(true));
            assert_eq!(room.fits(two()), Some(two()), "after {seconds} s");
        }
    }

    #[test]
    fn it_gives_way_to_what_another_app_puts_there() {
        let mut room = Room::default();
        room.look(true);
        // It is tried once more, as if the menu bar had been away.
        for says in ["4 min", ""] {
            unseen(&mut room);
            room.look(true);
            assert_eq!(room.fits(two()).unwrap().says, says);
        }
        room.look(true);
        assert_eq!(room.fits(two()).unwrap().says, "", "and then no more");
    }

    #[test]
    fn a_hidden_menu_bar_says_nothing_of_its_room() {
        let mut room = Room::default();
        (0..4).for_each(|_| unseen(&mut room));
        assert_eq!(room.fits(two()), Some(two()));
        (0..4).for_each(|_| unseen(&mut room));
        assert_eq!(
            room.fits(two()),
            Some(two()),
            "it is there when the menu bar comes down"
        );
        room.look(true);
        unseen(&mut room);
        assert_eq!(room.fits(two()).unwrap().says, "");
    }
}
