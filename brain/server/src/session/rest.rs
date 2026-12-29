//! What they dictate is written, and goes out in a moment: many go on behind a whole sentence. When they had finished is
//! known here only for a conversation without a list. One that has a list asks that.

use std::cell::Cell;
use std::time::Duration;

use dardo_kernel::job::{unless, wait_until};
use tokio::sync::Notify;
use tokio::time::{Instant, sleep};

#[derive(Default)]
pub struct Rest {
    /// When they had said the last words, as far as anybody could tell.
    said_at: Cell<Option<Instant>>,
    /// They make a sound, and nobody knows yet whether that is more of it.
    talks: Cell<bool>,
    waits: Cell<bool>,
    /// The last that they said is that it goes out, so nothing more of it comes.
    is_let_go: Cell<bool>,
    is_quiet: Notify,
    goes_now: Notify,
}

impl Rest {
    pub fn is_said(&self) {
        self.said_at.set(Some(Instant::now()));
        self.is_let_go.set(false);
    }

    /// `None`: they have said nothing.
    pub fn silent_for(&self) -> Option<Duration> {
        self.said_at.get().map(|at| at.elapsed())
    }

    pub fn talks(&self, yes: bool) {
        self.talks.set(yes);
        self.is_quiet.notify_waiters();
    }

    /// Ends when that is so long ago and they are quiet. Nobody hears here that they go on: the conversation knows that a
    /// line [waits](Rest::waits), and drops it then.
    pub async fn is_silent(&self, time: Duration) -> bool {
        let left = self.silent_for().map(|silent| time.saturating_sub(silent));
        sleep(left.unwrap_or_default()).await;
        wait_until(&self.is_quiet, || (!self.talks.get()).then_some(true)).await
    }

    /// A text waits until this ends, or until they say that it [goes now](Rest::goes_now). The answer is whether it goes.
    pub async fn unless_it_goes(&self, silent: impl Future<Output = bool>) -> bool {
        let _waits = Waits::begin(&self.waits);
        unless(self.goes_now.notified(), silent).await.unwrap_or(true)
    }

    pub fn waits(&self) -> bool {
        self.waits.get()
    }

    /// Whether they said that it goes, and nothing else since.
    pub fn is_let_go(&self) -> bool {
        self.is_let_go.get()
    }

    pub fn goes_now(&self) {
        self.is_let_go.set(true);
        self.goes_now.notify_waiters();
    }
}

/// A line waits until this is dropped.
struct Waits<'a>(&'a Cell<bool>);

impl Waits<'_> {
    fn begin(waits: &Cell<bool>) -> Waits<'_> {
        waits.set(true);
        Waits(waits)
    }
}

impl Drop for Waits<'_> {
    fn drop(&mut self) {
        self.0.set(false);
    }
}

#[cfg(test)]
mod tests {
    use futures_util::future::join;
    use tokio::time::timeout;

    use super::*;

    const THREE: Duration = Duration::from_secs(3);

    async fn lasts(rest: &Rest) -> u128 {
        let began = Instant::now();
        assert!(rest.unless_it_goes(rest.is_silent(THREE)).await);
        began.elapsed().as_millis()
    }

    #[tokio::test(start_paused = true)]
    async fn it_counts_from_their_last_words() {
        let rest = Rest::default();
        assert_eq!(rest.silent_for(), None);
        assert!(lasts(&rest).await < 5, "nobody has said anything");
        rest.is_said();
        sleep(Duration::from_secs(1)).await;
        assert_eq!(rest.silent_for(), Some(Duration::from_secs(1)));
        assert!((2000..2005).contains(&lasts(&rest).await));
        assert!(lasts(&rest).await < 5, "it is over");
    }

    /// It may be the next sentence or a cough, and only the conversation can tell.
    #[tokio::test(start_paused = true)]
    async fn nothing_goes_while_they_make_a_sound() {
        let rest = Rest::default();
        rest.is_said();
        let they = async {
            sleep(Duration::from_millis(2900)).await;
            rest.talks(true);
            sleep(Duration::from_secs(1)).await;
            assert!(rest.waits());
            rest.talks(false);
        };
        let (waited, ()) = join(lasts(&rest), they).await;
        assert_eq!(waited, 3900);
    }

    #[tokio::test(start_paused = true)]
    async fn it_goes_when_they_say_so_until_they_say_something_else() {
        let rest = Rest::default();
        rest.is_said();
        let they = async {
            assert!(rest.waits() && !rest.is_let_go());
            sleep(Duration::from_secs(1)).await;
            rest.goes_now();
        };
        let (waited, ()) = join(lasts(&rest), they).await;
        assert_eq!((waited, rest.waits(), rest.is_let_go()), (1000, false, true));
        rest.is_said();
        assert!(!rest.is_let_go());
        // The line was dropped.
        let dropped = timeout(Duration::from_millis(1), lasts(&rest)).await;
        assert!(dropped.is_err() && !rest.waits());
    }
}
