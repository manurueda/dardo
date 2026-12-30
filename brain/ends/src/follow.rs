//! From what there is to see of a thing, each second, to the few things that
//! are worth a word: it is over, it rests, it goes on, it stands still.

use dardo_protocol::ends::Sign;

/// What there is to see of it at one moment.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Seen {
    /// It is at work. The number changes for as long as it gets on, whatever
    /// it counts. `None`: nobody can tell whether it does.
    Works(Option<u64>),
    /// It is no longer, and so it ended or rests.
    Is(Sign),
    /// Its app has no window.
    Nothing,
    /// Its app did not say all in time, so nobody knows.
    Unsaid,
}

/// So long nothing of it has moved when they hear of that, in seconds.
const STILL: f64 = 600.0;

/// So long nobody could see it when it is given up, or when they hear that its
/// app does not answer.
const UNSEEN: f64 = 60.0;

/// So long an end has to last before it counts, in seconds.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Lasts {
    /// One that says of itself that it went well.
    pub well: f64,
    pub any: f64,
    /// That it does not get on any more, which is no end.
    pub still: f64,
}

/// Follows one thing.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Follow {
    lasts: Lasts,
    /// Since when it is not at work.
    ended: Option<f64>,
    unseen: Option<f64>,
    unsaid: Option<f64>,
    /// Its number, and since when it has that.
    moved: Option<(u64, f64)>,
    said: Option<Sign>,
}

impl Follow {
    pub fn new(lasts: Lasts) -> Follow {
        Follow {
            lasts,
            ..Follow::default()
        }
    }

    /// What is worth a word now, each once. `now`: in seconds, by a clock that
    /// stands still while the computer sleeps.
    pub fn sees(&mut self, seen: Seen, now: f64) -> Option<Sign> {
        let sign = match seen {
            Seen::Works(far) => self.works(far, now),
            Seen::Is(sign) => self.is(sign, now),
            Seen::Nothing => {
                let since = *self.unseen.get_or_insert(now);
                (now - since >= UNSEEN).then_some(Sign::Lost)
            }
            Seen::Unsaid => {
                let since = *self.unsaid.get_or_insert(now);
                let is_news = now - since >= UNSEEN && self.said.is_none();
                is_news.then_some(Sign::Silent)
            }
        };
        if seen != Seen::Nothing {
            self.unseen = None;
        }
        if seen != Seen::Unsaid {
            self.unsaid = None;
        }
        // An end counts for as long as somebody sees it.
        if matches!(seen, Seen::Nothing | Seen::Unsaid) {
            self.ended = None;
        }
        let news = sign.filter(|sign| self.said != Some(*sign));
        self.said = news.or(self.said);
        news
    }

    fn works(&mut self, far: Option<u64>, now: f64) -> Option<Sign> {
        self.ended = None;
        if let (Some((before, since)), Some(far)) = (self.moved, far)
            && before == far
        {
            return (now - since >= STILL).then_some(Sign::Still);
        }
        self.moved = far.map(|far| (far, now));
        // They were told that it rests or stands still, and that is over.
        matches!(self.said, Some(Sign::Rests | Sign::Still)).then_some(Sign::Moves)
    }

    fn is(&mut self, sign: Sign, now: f64) -> Option<Sign> {
        self.moved = None;
        // How it ended can be known a moment later than that it did.
        let since = *self.ended.get_or_insert(now);
        let lasts = match sign {
            Sign::Well => self.lasts.well,
            Sign::Still => self.lasts.still,
            _ => self.lasts.any,
        };
        (now - since >= lasts).then_some(sign)
    }

    /// It seems to be over, and a moment later that is certain.
    pub fn is_unsure(&self) -> bool {
        self.ended.is_some() && !matches!(self.said, Some(Sign::Rests | Sign::Still))
    }

    /// Nothing more comes after that.
    pub fn is_through(&self) -> bool {
        use Sign::{Badly, Lost, Over, Stopped, Well};
        matches!(self.said, Some(Well | Badly | Stopped | Over | Lost))
    }
}

/// What a program says of itself when it ends.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Exit {
    Well,
    Badly,
    /// Something ended it: ctrl+c, or the system.
    Stopped,
}

impl Exit {
    /// By what `wait` gives of a program.
    pub fn of(status: i32) -> Exit {
        match (status & 0x7f, (status >> 8) & 0xff) {
            (0, 0) => Exit::Well,
            // So a shell says that ctrl+c or somebody else ended a program.
            (0, 130 | 143) => Exit::Stopped,
            (0, _) => Exit::Badly,
            _ => Exit::Stopped,
        }
    }
}

/// How a line ended that a shell began, with one program in it or several and
/// pipes between them. `None`: nobody heard how that one ended.
pub fn ended(all: &[Option<Exit>]) -> Sign {
    let has = |exit| all.contains(&exit);
    match all {
        _ if has(Some(Exit::Stopped)) => Sign::Stopped,
        [] => Sign::Over,
        _ if has(None) => Sign::Over,
        [Some(Exit::Badly)] => Sign::Badly,
        // `grep` says that it failed when it found nothing.
        _ if has(Some(Exit::Badly)) => Sign::Over,
        _ => Sign::Well,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What it says, each second from 0 on.
    fn says([well, any]: [f64; 2], seen: &[Seen]) -> Vec<(usize, Sign)> {
        let mut follow = Follow::new(Lasts { well, any, still: any });
        let said = seen.iter().enumerate();
        said.filter_map(|(at, one)| Some((at, follow.sees(*one, at as f64)?)))
            .collect()
    }

    const WORKS: Seen = Seen::Works(None);
    const RESTS: Seen = Seen::Is(Sign::Rests);

    #[test]
    fn an_end_counts_once_it_lasts() {
        use Seen::Is;
        // A file on its way is closed for a moment before it has its name.
        let whole = [WORKS, RESTS, Is(Sign::Well), Is(Sign::Well)];
        assert_eq!(says([0.0, 3.0], &whole), [(2, Sign::Well)]);
        // Between two commands of a line.
        let between = [WORKS, Is(Sign::Well), WORKS, WORKS, Is(Sign::Well), Is(Sign::Well)];
        assert_eq!(says([1.0, 1.0], &between), [(5, Sign::Well)]);
        let title = [WORKS, RESTS, RESTS, WORKS, RESTS, RESTS, RESTS, RESTS, RESTS];
        assert_eq!(says([3.0, 3.0], &title), [(7, Sign::Rests)]);
    }

    /// A Mac with much to do does not answer for a while, and then only half.
    #[test]
    fn an_end_that_nobody_sees_for_a_while_begins_again() {
        let gone = Seen::Is(Sign::Stopped);
        for none in [Seen::Nothing, Seen::Unsaid] {
            let seen = [WORKS, gone, none, none, none, gone, WORKS];
            assert_eq!(says([3.0, 3.0], &seen), [], "{none:?}");
        }
    }

    /// A download breaks off, its browser tries once more, and it comes in.
    #[test]
    fn what_stands_still_is_no_end() {
        const STILL: Seen = Seen::Is(Sign::Still);
        let seen = [WORKS, STILL, STILL, STILL, STILL, WORKS, Seen::Is(Sign::Well)];
        let said = [(3, Sign::Still), (5, Sign::Moves), (6, Sign::Well)];
        assert_eq!(says([0.0, 2.0], &seen), said);
        let mut follow = Follow::default();
        follow.sees(STILL, 0.0);
        assert!(!follow.is_unsure() && !follow.is_through());
    }

    #[test]
    fn how_it_ended_may_be_known_a_moment_later() {
        let seen = [WORKS, Seen::Is(Sign::Over), Seen::Is(Sign::Badly)];
        assert_eq!(says([1.0, 1.0], &seen), [(2, Sign::Badly)]);
    }

    #[test]
    fn it_is_unsure_for_as_long_as_an_end_has_to_last() {
        let mut follow = Follow::new(Lasts {
            well: 1.0,
            any: 1.0,
            still: 1.0,
        });
        let unsure = [(WORKS, false), (RESTS, true), (RESTS, false), (WORKS, false)];
        for (at, (seen, is_unsure)) in unsure.into_iter().enumerate() {
            follow.sees(seen, at as f64);
            assert_eq!(follow.is_unsure(), is_unsure, "{at}");
        }
    }

    #[test]
    fn what_rested_can_go_on_and_rest_again() {
        let seen = [WORKS, RESTS, RESTS, WORKS, WORKS, RESTS, RESTS];
        let said = [(2, Sign::Rests), (3, Sign::Moves), (6, Sign::Rests)];
        assert_eq!(says([1.0, 1.0], &seen), said);
    }

    #[test]
    fn what_does_not_get_on_for_ten_minutes_stands_still() {
        let mut follow = Follow::default();
        for at in 0..600 {
            assert_eq!(follow.sees(Seen::Works(Some(7)), f64::from(at)), None, "{at}");
        }
        assert_eq!(follow.sees(Seen::Works(Some(7)), 600.0), Some(Sign::Still));
        assert_eq!(follow.sees(Seen::Works(Some(7)), 5000.0), None, "they have heard it");
        assert_eq!(follow.sees(Seen::Works(Some(8)), 5001.0), Some(Sign::Moves));
        assert_eq!(follow.sees(Seen::Works(Some(8)), 5601.0), Some(Sign::Still));
        // Nobody can tell of this one whether it gets on.
        assert_eq!(says([0.0, 0.0], &[WORKS; 700]), []);
    }

    #[test]
    fn an_app_that_does_not_answer_is_waited_for_and_then_given_up() {
        let mut follow = Follow::default();
        for at in 0..59 {
            assert_eq!(follow.sees(Seen::Nothing, f64::from(at)), None);
        }
        assert_eq!(follow.sees(WORKS, 59.0), None);
        assert_eq!(follow.sees(Seen::Nothing, 60.0), None);
        assert!(!follow.is_through());
        assert_eq!(follow.sees(Seen::Nothing, 120.0), Some(Sign::Lost));
        assert!(follow.is_through());
    }

    #[test]
    fn an_app_that_says_only_half_is_told_once_and_asked_further() {
        let mut follow = Follow::new(Lasts {
            well: 3.0,
            any: 3.0,
            still: 3.0,
        });
        for at in 0..60 {
            assert_eq!(follow.sees(Seen::Unsaid, f64::from(at)), None);
        }
        assert_eq!(follow.sees(Seen::Unsaid, 60.0), Some(Sign::Silent));
        assert_eq!(follow.sees(Seen::Unsaid, 5000.0), None, "they have read it");
        assert!(!follow.is_through());
        assert_eq!(follow.sees(WORKS, 5001.0), None);
        for (at, sign) in [(5002.0, None), (5005.0, Some(Sign::Rests))] {
            assert_eq!(follow.sees(RESTS, at), sign);
        }
        // They know that it rests, and only that it goes on is news.
        assert_eq!(follow.sees(Seen::Unsaid, 5006.0), None);
        assert_eq!(follow.sees(Seen::Unsaid, 5100.0), None);
        assert_eq!(follow.sees(WORKS, 5101.0), Some(Sign::Moves));
    }

    #[test]
    fn programs_say_how_they_ended() {
        for (status, exit) in [
            (0, Exit::Well),
            (1 << 8, Exit::Badly),
            (3 << 8, Exit::Badly),
            (2, Exit::Stopped),
            (9, Exit::Stopped),
            (130 << 8, Exit::Stopped),
            (143 << 8, Exit::Stopped),
            (6 | 0x80, Exit::Stopped),
        ] {
            assert_eq!(Exit::of(status), exit, "{status:#x}");
        }
    }

    #[test]
    fn a_line_with_pipes_went_well_when_all_of_it_did() {
        use Exit::{Badly, Stopped, Well};
        for (all, sign) in [
            (&[Some(Well)][..], Sign::Well),
            (&[Some(Badly)], Sign::Badly),
            (&[None], Sign::Over),
            (&[], Sign::Over),
            (&[Some(Well), Some(Well)], Sign::Well),
            // The tests failed, and `tee` did not. Or `grep` found nothing.
            (&[Some(Badly), Some(Well)], Sign::Over),
            (&[Some(Well), Some(Badly)], Sign::Over),
            (&[Some(Well), None], Sign::Over),
            (&[Some(Stopped), None], Sign::Stopped),
        ] {
            assert_eq!(ended(all), sign, "{all:?}");
        }
    }
}
