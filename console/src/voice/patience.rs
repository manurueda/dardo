//! What failed is tried again by itself: soon at first, then less and less
//! often. As in the app for the Mac (`mac/app/src/app/patience.rs`).

use std::time::{Duration, Instant};

const SHORTEST: Duration = Duration::from_secs(1);

/// What went well for so long had worked: the next failure is a first one.
const WORKED: Duration = Duration::from_secs(60);

#[derive(Debug, Default)]
pub struct Patience {
    /// In a row, with the last one.
    pub failures: u32,
    /// When it was tried last.
    tried: Option<Instant>,
}

impl Patience {
    /// When to try it again, after a pause of `longest` at most.
    pub fn failed(&mut self, now: Instant, longest: Duration) -> Instant {
        let had_worked = self.tried.is_none_or(|tried| now >= tried + WORKED);
        self.failures = if had_worked { 1 } else { self.failures + 1 };
        let again = now + longest.min(SHORTEST * 2_u32.saturating_pow(self.failures - 1));
        self.tried = Some(again);
        again
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LONGEST: Duration = Duration::from_secs(10);

    #[test]
    fn it_waits_longer_each_time_until_it_has_worked() {
        let mut patience = Patience::default();
        let mut now = Instant::now();
        for (nth, pause) in [(1, 1), (2, 2), (3, 4), (4, 8), (5, 10), (6, 10)] {
            let again = patience.failed(now, LONGEST);
            assert_eq!((patience.failures, again - now), (nth, Duration::from_secs(pause)));
            now = again;
        }
        for _ in 0..100 {
            now = patience.failed(now, LONGEST);
        }
        assert_eq!(patience.failures, 106);
        now = patience.failed(now + Duration::from_secs(59), LONGEST);
        assert_eq!(patience.failures, 107, "it went on for a moment only");
        patience.failed(now + WORKED, LONGEST);
        assert_eq!(patience.failures, 1);
    }
}
