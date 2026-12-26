//! An app in a ring: how long until its time comes, without words.

/// The app that something is about, in a ring that fills until its time comes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Round {
    /// By its name. `None`: it is about none, and the dart stands in the ring.
    pub app: Option<String>,
    /// So many of [`Round::STEPS`].
    pub filled: u8,
    /// It is its turn: a piece of the ring goes around, and has come so many of [`Round::TURN`] far.
    pub turns: Option<u8>,
}

impl Round {
    /// The smallest step that one sees.
    pub const STEPS: u8 = 60;
    /// It goes around once in a second.
    pub const TURN: u8 = 12;

    /// `now` and `next`: in seconds since 1970, and `every` in seconds.
    pub fn at(now: f64, next: f64, every: u32, is_its_turn: bool) -> Round {
        let share = 1.0 - (next - now) / f64::from(every.max(1));
        Round {
            app: None,
            filled: (share.clamp(0.0, 1.0) * f64::from(Round::STEPS)).round() as u8,
            turns: is_its_turn.then(|| (now.rem_euclid(1.0) * f64::from(Round::TURN)) as u8),
        }
    }

    pub fn of(self, app: Option<String>) -> Round {
        Round { app, ..self }
    }
}

/// What stands beside the dart in the menu bar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Beside {
    /// The one that comes first is the last of them: it stands beside the words.
    pub rounds: Vec<Round>,
    pub says: String,
    /// All of it, for the pointer and for who does not see it.
    pub means: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_fills_until_the_time_comes_and_goes_around_then() {
        let filled = |left: f64| Round::at(1000.0, 1000.0 + left, 600, false).filled;
        assert_eq!([600.0, 300.0, 0.0].map(filled), [0, 30, 60]);
        assert_eq!(
            [900.0, -5.0].map(filled),
            [0, 60],
            "the clock on the wall was changed, or it waits for them"
        );
        let turns = |now: f64| Round::at(now, now, 600, true).turns;
        assert_eq!([7.0, 7.5, 7.99].map(turns), [Some(0), Some(6), Some(11)]);
    }
}
