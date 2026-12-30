//! The other programs that use a microphone, as on a call, and which of them
//! counts by now: by the rules of the app for the Mac (`mac/app/src/others.rs`).

use std::time::{Duration, Instant};

use dardo_voice::Whom;

/// Shorter is no use of one: a program only tries it.
const BEGINS: Duration = Duration::from_millis(500);
/// One that changes to another microphone uses none for a moment.
const ENDS: Duration = Duration::from_secs(1);

#[derive(Debug, Default)]
pub struct Others {
    /// Who began first is the first.
    users: Vec<User>,
    /// Somebody has told of them. Until then a call may go on already.
    pub is_known: bool,
}

#[derive(Debug)]
struct User {
    who: Whom,
    /// It has one open, or none, since then.
    is_there: bool,
    since: Instant,
    /// For so long that it counts, or for so short a time that it still does.
    counts: bool,
    /// They want to be heard as long as it has one.
    is_let: bool,
}

impl Others {
    /// These have one open now, and nobody else.
    pub fn are(&mut self, them: Vec<Whom>, now: Instant) {
        self.look(now);
        // Whoever is there from the start may have been for long.
        let is_first = !std::mem::replace(&mut self.is_known, true);
        for user in &mut self.users {
            let is_there = them.contains(&user.who);
            if is_there != user.is_there {
                (user.is_there, user.since) = (is_there, now);
            }
        }
        for who in them {
            if !self.users.iter().any(|user| user.who == who) {
                self.users.push(User {
                    who,
                    is_there: true,
                    since: now,
                    counts: is_first,
                    is_let: false,
                });
            }
        }
    }

    /// Time has gone by.
    pub fn look(&mut self, now: Instant) {
        for user in &mut self.users {
            let sure = if user.is_there { BEGINS } else { ENDS };
            if now >= user.since + sure {
                user.counts = user.is_there;
            }
        }
        self.users.retain(|user| user.is_there || user.counts);
    }

    /// Whom what they say is for.
    pub fn first(&self) -> Option<&Whom> {
        let mut count = self.users.iter().filter(|user| user.counts && !user.is_let);
        count.next().map(|user| &user.who)
    }

    /// They want to be heard all the same, until each of these has stopped.
    pub fn let_be(&mut self) {
        for user in self.users.iter_mut().filter(|user| user.counts) {
            user.is_let = true;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Told in milliseconds from a start. Nobody has one open then.
    struct World(Others, Instant);

    impl World {
        fn new() -> World {
            let start = Instant::now();
            let mut others = Others::default();
            others.are(vec![], start);
            World(others, start)
        }

        fn are(&mut self, ms: u64, names: &[&str]) {
            let them = names.iter().map(|name| Whom::App((*name).into())).collect();
            self.0.are(them, self.1 + Duration::from_millis(ms));
        }

        /// Empty: nobody.
        fn first(&mut self, ms: u64) -> String {
            self.0.look(self.1 + Duration::from_millis(ms));
            self.0.first().map(Whom::to_string).unwrap_or_default()
        }
    }

    #[test]
    fn a_program_counts_once_it_has_one_for_a_while_and_for_a_moment_after() {
        let mut world = World::new();
        world.are(1000, &["Zoom"]);
        assert_eq!((&*world.first(1499), &*world.first(1500)), ("", "Zoom"));
        world.are(10_000, &[]);
        assert_eq!((&*world.first(10_999), &*world.first(11_000)), ("Zoom", ""));
        // It only tries one, however often.
        for ms in [20_000, 20_500, 21_000] {
            world.are(ms, &["Zoom"]);
            assert_eq!(world.first(ms + 400), "");
            world.are(ms + 400, &[]);
        }
        // It changes to another one.
        world.are(30_000, &["Zoom"]);
        world.first(31_000);
        world.are(32_000, &[]);
        world.are(32_900, &["Zoom"]);
        assert_eq!(world.first(33_300), "Zoom");
    }

    #[test]
    fn whoever_has_one_from_the_start_counts_at_once() {
        let mut others = Others::default();
        others.are(vec![Whom::Call], Instant::now());
        assert_eq!(others.first(), Some(&Whom::Call));
    }

    #[test]
    fn they_are_heard_all_the_same_until_it_has_stopped() {
        let mut world = World::new();
        world.are(0, &["Zoom"]);
        assert_eq!(world.first(500), "Zoom");
        world.0.let_be();
        assert_eq!(world.first(600), "");
        // It changes to another one.
        world.are(1000, &[]);
        world.are(1500, &["Zoom"]);
        assert_eq!(world.first(9000), "");
        world.are(9000, &["Zoom", "Dictation"]);
        assert_eq!(world.first(9500), "Dictation", "that is somebody else");
        world.are(10_000, &[]);
        world.are(12_000, &["Zoom"]);
        assert_eq!(world.first(12_500), "Zoom", "that is the next call");
    }
}
