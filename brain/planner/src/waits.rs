//! Notice a run that only waits. Nothing looks again by itself here, so whoever waits for a download, or for the next
//! minute, asks the model again and again until somebody stops it.

use std::time::Duration;

/// After so long the model hears of it, and so long is all. A slow page is there by then.
const TOLD: Duration = Duration::from_secs(20);
const LAST: Duration = Duration::from_secs(60);
/// A turn counts as so much at least: to ask the model takes its time, too.
const LEAST: Duration = Duration::from_secs(5);

/// For the model, when it is [`Waited::Long`].
pub const NOT_HERE: &str = "You have only waited for a while now. Nobody can wait here for what takes minutes, or look \
                            again every few of them. If that is what they want, write nothing but say \"...\", and tell \
                            them in one short sentence that you cannot do it here.";

/// What follows from a turn, after the ones before it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Waited {
    No,
    /// The model has to hear [`NOT_HERE`].
    Long,
    /// Nobody goes on.
    TooLong,
}

#[derive(Debug, Default)]
pub struct Waits {
    so_far: Duration,
}

impl Waits {
    /// A turn ended. `waited`: all of its waits. `acted`: it did something, too.
    pub fn turn(&mut self, waited: Duration, acted: bool) -> Waited {
        if acted {
            self.so_far = Duration::ZERO;
        }
        if acted || waited.is_zero() {
            return Waited::No;
        }
        let before = self.so_far;
        self.so_far += waited.max(LEAST);
        if self.so_far >= LAST {
            Waited::TooLong
        } else if self.so_far >= TOLD && before < TOLD {
            Waited::Long
        } else {
            Waited::No
        }
    }
}
