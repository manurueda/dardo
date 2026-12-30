//! What the drawing shows from one moment to the next. It goes on by itself, until somebody presses the real key: then
//! it does what that does, and some seconds later it goes on by itself again.

use std::collections::BTreeSet;

use dardo_app::{Modifier, Shortcut};

/// By itself, in seconds from where it begins: the finger comes down, somebody speaks, the finger lets go, what they
/// asked for is there, and it begins again.
const COMES_DOWN: f64 = 0.9;
const SPEAKS: f64 = 1.7;
const LETS_GO: f64 = 3.5;
const OPENS: f64 = 3.9;
const AGAIN: f64 = 6.6;
/// Their own key: whoever holds it for less than this only presses it.
const HELD: f64 = 0.3;
/// From when they let go: what they asked for is there, and then it goes on by itself.
const OPENED: f64 = 0.3;
const LOOKS: f64 = 3.3;
/// Before it goes on by itself after a press that was none.
const RESTS: f64 = 0.6;
/// From one letter to the next. Many of them come faster: all are there before the finger lets go.
const LETTER: f64 = 0.09;
const ALL_LETTERS: f64 = 1.5;
/// How long the finger takes, something that comes or goes, and a line that gets its light or loses it.
const FINGER: f64 = 0.2;
const COMES: f64 = 0.17;
const FILLS: f64 = 0.35;
const EMPTIES: f64 = 0.1;

/// How far each thing is, from 0 to 1.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Shows {
    /// The finger with the key under it, and the light of the dart.
    pub down: f64,
    /// So many letters of what somebody says, and how well one sees them.
    pub letters: usize,
    pub said: f64,
    /// What comes of it.
    pub opened: f64,
    /// The light on each of the three lines.
    pub steps: [f64; 3],
}

/// What moves it, and for how long already.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Goes {
    ByItself(f64),
    /// They want less to move: it stands where somebody speaks.
    Stands,
    /// They hold their own key.
    Held(f64),
    /// They let go of it.
    Left(f64),
}

/// The moments of it. `Speaks`: since when.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Moment {
    Rests,
    Down,
    Speaks(f64),
    LetsGo,
    Opened,
}

#[derive(Debug)]
pub struct Clock {
    goes: Goes,
    /// How many letters there are to say.
    letters: usize,
    stands: bool,
    shows: Shows,
}

impl Clock {
    /// `stands`: Reduce Motion.
    pub fn new(letters: usize, stands: bool) -> Clock {
        let mut clock = Clock {
            goes: Goes::ByItself(0.0),
            letters,
            stands,
            shows: Shows::default(),
        };
        clock.goes_on();
        clock.shows = clock.aims();
        clock
    }

    pub fn shows(&self) -> Shows {
        self.shows
    }

    /// Nothing changes any more until they press the key.
    pub fn is_still(&self) -> bool {
        self.goes == Goes::Stands && self.shows == self.aims()
    }

    pub fn pass(&mut self, seconds: f64) {
        self.goes = match self.goes {
            Goes::ByItself(since) if since + seconds < AGAIN => Goes::ByItself(since + seconds),
            Goes::ByItself(since) => Goes::ByItself((since + seconds) % AGAIN),
            Goes::Stands => Goes::Stands,
            Goes::Held(since) => Goes::Held(since + seconds),
            Goes::Left(since) => Goes::Left(since + seconds),
        };
        if matches!(self.goes, Goes::Left(since) if since >= LOOKS) {
            self.goes_on();
        }
        let (was, aims) = (self.shows, self.aims());
        let near = |from: f64, to: f64, lasts: f64| match seconds / lasts {
            step if (to - from).abs() <= step => to,
            step => from + step.copysign(to - from),
        };
        self.shows = Shows {
            down: near(was.down, aims.down, FINGER),
            letters: aims.letters,
            said: near(was.said, aims.said, COMES),
            opened: near(was.opened, aims.opened, COMES),
            steps: std::array::from_fn(|step| {
                let (from, to) = (was.steps[step], aims.steps[step]);
                near(from, to, if to > from { FILLS } else { EMPTIES })
            }),
        };
    }

    pub fn goes_down(&mut self) {
        self.goes = Goes::Held(0.0);
    }

    pub fn goes_up(&mut self) {
        match self.goes {
            Goes::Held(since) if since >= HELD => self.goes = Goes::Left(0.0),
            _ => self.drops(),
        }
    }

    /// Nothing comes of what they press.
    pub fn drops(&mut self) {
        if matches!(self.goes, Goes::Held(_)) {
            self.goes = Goes::ByItself(-RESTS);
            self.goes_on();
        }
    }

    /// By itself, or not at all.
    fn goes_on(&mut self) {
        self.goes = match self.goes {
            _ if self.stands => Goes::Stands,
            Goes::ByItself(since) => Goes::ByItself(since),
            _ => Goes::ByItself(0.0),
        };
    }

    fn moment(&self) -> Moment {
        match self.goes {
            Goes::Stands => Moment::Speaks(ALL_LETTERS),
            Goes::Held(since) if since < HELD => Moment::Down,
            Goes::Held(since) => Moment::Speaks(since - HELD),
            Goes::Left(since) if since < OPENED => Moment::LetsGo,
            Goes::Left(_) => Moment::Opened,
            Goes::ByItself(since) => match since {
                ..COMES_DOWN => Moment::Rests,
                ..SPEAKS => Moment::Down,
                ..LETS_GO => Moment::Speaks(since - SPEAKS),
                ..OPENS => Moment::LetsGo,
                _ => Moment::Opened,
            },
        }
    }

    /// Where everything is on its way to.
    fn aims(&self) -> Shows {
        let is = |holds: bool| f64::from(u8::from(holds));
        let moment = self.moment();
        let (is_down, has_said) = match moment {
            Moment::Rests | Moment::Opened => (false, false),
            Moment::Down | Moment::Speaks(_) => (true, true),
            Moment::LetsGo => (false, true),
        };
        let done = match moment {
            Moment::Rests => 0,
            Moment::Down => 1,
            Moment::Speaks(_) => 2,
            Moment::LetsGo | Moment::Opened => 3,
        };
        Shows {
            down: is(is_down),
            letters: match moment {
                Moment::Rests | Moment::Down => 0,
                Moment::Speaks(since) => self.letters_after(since),
                Moment::LetsGo | Moment::Opened => self.letters,
            },
            said: is(has_said),
            opened: is(moment == Moment::Opened),
            steps: std::array::from_fn(|step| is(step < done)),
        }
    }

    /// The first one is there at once.
    fn letters_after(&self, since: f64) -> usize {
        let each = LETTER.min(ALL_LETTERS / self.letters.max(1) as f64);
        (1 + (since / each) as usize).min(self.letters)
    }
}

/// What they do with their own key.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Press {
    #[default]
    Up,
    /// It is down, and nothing else.
    Down,
    /// With another key it is something else, until it is up again.
    Other,
}

impl Press {
    /// `is_modifier`: one that is only held, went down or up. Otherwise a key was pressed.
    pub fn after(self, keys: &Shortcut, is_modifier: bool) -> Press {
        if !keys.modifiers.contains(&Modifier::Control) {
            return Press::Up;
        }
        let is_alone = is_modifier && keys.modifiers == BTreeSet::from([Modifier::Control]);
        match self {
            Press::Up | Press::Down if is_alone => Press::Down,
            _ => Press::Other,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LETTERS: usize = 12;

    fn after(clock: &mut Clock, seconds: f64) -> Shows {
        // As often as a screen shows something new.
        for _ in 0..(seconds * 60.0).round() as usize {
            clock.pass(1.0 / 60.0);
        }
        clock.shows()
    }

    const RESTS: Shows = Shows {
        down: 0.0,
        letters: 0,
        said: 0.0,
        opened: 0.0,
        steps: [0.0; 3],
    };

    const SPEAKS: Shows = Shows {
        down: 1.0,
        letters: LETTERS,
        said: 1.0,
        opened: 0.0,
        steps: [1.0, 1.0, 0.0],
    };

    const OPENED: Shows = Shows {
        down: 0.0,
        letters: LETTERS,
        said: 0.0,
        opened: 1.0,
        steps: [1.0; 3],
    };

    #[test]
    fn by_itself_it_shows_all_of_it_and_begins_again() {
        let mut clock = Clock::new(LETTERS, false);
        for round in 0..2 {
            assert_eq!(after(&mut clock, 0.85), RESTS, "{round}");
            let down = after(&mut clock, 0.8);
            assert_eq!((down.down, down.letters, down.steps), (1.0, 0, [1.0, 0.0, 0.0]));
            let speaks = after(&mut clock, 0.3);
            assert!((1..LETTERS).contains(&speaks.letters), "{speaks:?}");
            assert_eq!(after(&mut clock, 1.5), SPEAKS);
            let lets_go = after(&mut clock, 0.4);
            assert_eq!((lets_go.down, lets_go.letters, lets_go.opened), (0.0, LETTERS, 0.0));
            assert_eq!(after(&mut clock, 0.35), OPENED);
            after(&mut clock, 2.4);
        }
    }

    #[test]
    fn it_follows_their_own_key_and_then_goes_on_by_itself() {
        let mut clock = Clock::new(LETTERS, false);
        // In the middle of what it shows by itself.
        after(&mut clock, 4.5);
        clock.goes_down();
        let down = after(&mut clock, 0.25);
        assert_eq!((down.down, down.letters, down.opened), (1.0, 0, 0.0));
        assert_eq!(after(&mut clock, 20.0), SPEAKS, "for as long as they hold it");
        clock.goes_up();
        let lets_go = after(&mut clock, 0.25);
        assert_eq!((lets_go.down, lets_go.letters, lets_go.opened), (0.0, LETTERS, 0.0));
        assert_eq!(after(&mut clock, 3.0), OPENED);
        assert_eq!(after(&mut clock, 0.5), RESTS);
        assert_eq!(after(&mut clock, 2.8), SPEAKS);
    }

    #[test]
    fn a_short_press_only_goes_down_and_up() {
        let mut clock = Clock::new(LETTERS, false);
        clock.goes_down();
        assert_eq!(after(&mut clock, 0.25).down, 1.0);
        clock.goes_up();
        assert_eq!(after(&mut clock, 1.4), RESTS);
        assert_eq!(after(&mut clock, 0.4).down, 1.0, "by itself");
    }

    #[test]
    fn with_another_key_nothing_comes_of_it() {
        let mut clock = Clock::new(LETTERS, false);
        clock.goes_down();
        after(&mut clock, 1.0);
        clock.drops();
        assert_eq!(after(&mut clock, 1.0), RESTS);
        // And when the key goes up later, that is nothing new.
        clock.goes_up();
        assert_eq!(after(&mut clock, 0.8).down, 1.0);
    }

    #[test]
    fn who_wants_less_to_move_sees_one_moment_until_they_press_it() {
        let mut clock = Clock::new(LETTERS, true);
        assert_eq!((clock.shows(), clock.is_still()), (SPEAKS, true));
        clock.goes_down();
        assert!(!clock.is_still());
        after(&mut clock, 2.0);
        clock.goes_up();
        assert_eq!(after(&mut clock, 2.0), OPENED);
        assert_eq!((after(&mut clock, 2.0), clock.is_still()), (SPEAKS, true));
    }

    #[test]
    fn all_letters_are_there_before_the_finger_lets_go() {
        for letters in [1, 12, 40] {
            let mut clock = Clock::new(letters, false);
            assert_eq!(after(&mut clock, 3.4).letters, letters);
        }
    }

    #[test]
    fn only_control_alone_counts() {
        let keys = |modifiers: &[Modifier]| Shortcut {
            code: Some(59),
            modifiers: modifiers.iter().copied().collect(),
        };
        let (none, alone) = (keys(&[]), keys(&[Modifier::Control]));
        let both = keys(&[Modifier::Control, Modifier::Option]);
        assert_eq!(Press::Up.after(&alone, true), Press::Down);
        assert_eq!(Press::Down.after(&none, true), Press::Up);
        // Control and then a letter, or a second modifier, which goes up first.
        assert_eq!(Press::Down.after(&alone, false), Press::Other);
        assert_eq!(Press::Down.after(&both, true), Press::Other);
        assert_eq!(Press::Other.after(&alone, true), Press::Other);
        assert_eq!(Press::Other.after(&none, true), Press::Up);
        assert_eq!(Press::Up.after(&keys(&[Modifier::Shift]), true), Press::Up);
    }
}
