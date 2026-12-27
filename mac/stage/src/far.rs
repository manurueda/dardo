//! How far a long request is, from nothing to all of it, and the way from one step to the next.

use std::time::{Duration, Instant};

use crate::life::{ease_out, share};
use crate::list::Part;
use crate::strip::Piece;

/// A step that ends is crossed off first, and then all of it is a little farther.
const WAITS: Duration = Duration::from_millis(200);
const GOES: Duration = Duration::from_millis(460);

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Far {
    from: f64,
    to: f64,
    /// `None`: it is there.
    since: Option<Instant>,
}

impl Far {
    /// It begins there.
    pub fn new(pieces: &[Piece]) -> Far {
        let to = far(pieces);
        Far {
            from: to,
            to,
            since: None,
        }
    }

    /// So far are they now. `is_still`: they want nothing that moves.
    pub fn go_on(&mut self, pieces: &[Piece], is_still: bool, now: Instant) {
        let to = far(pieces);
        if to != self.to {
            // From where it is, also when the step before has not taken it there yet.
            *self = Far {
                from: self.share(now),
                to,
                since: Some(now),
            };
        }
        if is_still || !self.moves(now) {
            (self.from, self.since) = (self.to, None);
        }
    }

    /// From 0, nothing, to 1, all of it.
    pub fn share(&self, now: Instant) -> f64 {
        let way = self
            .since
            .map_or(1.0, |since| ease_out(share(since + WAITS, GOES, now)));
        self.from + (self.to - self.from) * way
    }

    /// Whether it is somewhere else in a moment.
    pub fn moves(&self, now: Instant) -> bool {
        self.since.is_some_and(|since| now < since + WAITS + GOES)
    }
}

/// What is behind them, also what nobody did, and half of what they are at.
fn far(pieces: &[Piece]) -> f64 {
    let its = |piece: &Piece| match piece.part {
        Part::Done | Part::Skipped | Part::Failed => 1.0,
        Part::Now | Part::Waits | Part::Loads => 0.5,
        _ => 0.0,
    };
    pieces.iter().map(its).sum::<f64>() / pieces.len().max(1) as f64
}

#[cfg(test)]
mod tests {
    use super::*;

    /// "xx>.." is the third of five.
    fn pieces(all: &str) -> Vec<Piece> {
        let piece = |letter| Piece {
            part: match letter {
                'x' => Part::Done,
                '-' => Part::Skipped,
                '!' => Part::Failed,
                '>' => Part::Now,
                '?' => Part::Waits,
                _ => Part::ToCome,
            },
            was: None,
        };
        all.chars().map(piece).collect()
    }

    fn at(start: Instant, ms: u64) -> Instant {
        start + Duration::from_millis(ms)
    }

    #[test]
    fn it_is_what_is_behind_them_and_half_of_what_they_are_at() {
        for n in 0..17 {
            let all: String = (0..17)
                .map(|place| match place {
                    _ if place < n => 'x',
                    _ if place == n => '>',
                    _ => '.',
                })
                .collect();
            let far = Far::new(&pieces(&all)).share(Instant::now());
            assert!((far - (n as f64 + 0.5) / 17.0).abs() < 1e-9, "{n}: {far}");
        }
        let far = |all| Far::new(&pieces(all)).share(Instant::now());
        assert_eq!([far("x-!?"), far("xxxx"), far("...."), far("")], [0.875, 1.0, 0.0, 0.0]);
    }

    #[test]
    fn a_step_is_crossed_off_before_it_goes_on() {
        let start = Instant::now();
        let mut far = Far::new(&pieces(">..."));
        far.go_on(&pieces("x>.."), false, start);
        assert_eq!((far.share(at(start, 199)), far.moves(at(start, 199))), (0.125, true));
        let halfway = far.share(at(start, 400));
        assert!(0.125 < halfway && halfway < 0.375, "{halfway}");
        assert_eq!((far.share(at(start, 660)), far.moves(at(start, 660))), (0.375, false));
    }

    #[test]
    fn the_next_one_takes_it_on_from_where_it_is() {
        let start = Instant::now();
        let mut far = Far::new(&pieces(">..."));
        far.go_on(&pieces("x>.."), false, start);
        let there = far.share(at(start, 300));
        assert!(there > 0.125);
        far.go_on(&pieces("xx>."), false, at(start, 300));
        assert_eq!(far.share(at(start, 300)), there, "nobody sees it jump");
        assert_eq!(far.share(at(start, 499)), there, "that one is crossed off, too");
        assert_eq!(far.share(at(start, 960)), 0.625);
        // Told the same again, it stays.
        far.go_on(&pieces("xx>."), false, at(start, 961));
        assert_eq!((far.share(at(start, 961)), far.moves(at(start, 961))), (0.625, false));
    }

    #[test]
    fn it_is_there_at_once_for_who_wants_nothing_that_moves() {
        let start = Instant::now();
        let mut far = Far::new(&pieces(">..."));
        far.go_on(&pieces("x>.."), true, start);
        assert_eq!((far.share(start), far.moves(start)), (0.375, false));
    }
}
