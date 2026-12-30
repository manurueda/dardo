//! What Dardo says on this Mac: what is still to come, and sample by sample what it has just said, for the microphone
//! that hears it as well. The thread of the sound itself takes from it, and never waits.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use dardo_protocol::media::RATE;

use crate::ring::Ring;

/// Half a second, or a little more: the thread that fills it wakes up twice in that time while there is more to play.
const AHEAD: usize = RATE as usize / 2;
/// It remembers this much. The slowest way to a loudspeaker, over the network to a television, takes two seconds.
pub const REACH: usize = 7 * RATE as usize / 2;
/// Whoever reads takes a moment, and meanwhile more is said.
const ROOM: usize = (REACH + RATE as usize).next_power_of_two();

pub struct Mouth {
    /// What comes next.
    pub next: Ring,
    /// The bits of the samples that were said, the last [`ROOM`] of all. There from the first word on.
    said: OnceLock<Box<[AtomicU32]>>,
    count: AtomicUsize,
    start: Instant,
    /// When the last of them went to the speaker, in nanoseconds from `start`.
    at: AtomicU64,
    /// How many samples the way to the loudspeaker takes, as far as the Mac knows.
    way: AtomicUsize,
    /// It holds its breath: silence, and later it goes on where it was.
    is_held: AtomicBool,
    /// Somebody is talking: what has not begun yet waits.
    waits: AtomicBool,
    has_begun: AtomicBool,
    /// So often it came out of something else than before.
    moves: AtomicUsize,
}

impl Default for Mouth {
    fn default() -> Mouth {
        Mouth::with_room(AHEAD)
    }
}

impl Mouth {
    pub fn with_room(ahead: usize) -> Mouth {
        Mouth {
            next: Ring::new(ahead),
            said: OnceLock::new(),
            count: AtomicUsize::new(0),
            start: Instant::now(),
            at: AtomicU64::new(0),
            way: AtomicUsize::new(0),
            is_held: AtomicBool::new(false),
            waits: AtomicBool::new(false),
            has_begun: AtomicBool::new(false),
            moves: AtomicUsize::new(0),
        }
    }

    /// Before the first word: there is no time for that later.
    pub fn opens(&self) {
        self.said.get_or_init(|| (0..ROOM).map(|_| AtomicU32::new(0)).collect());
    }

    /// On the thread of the sound: gives it what comes next, and remembers it. Nothing before it opened.
    pub fn say(&self, into: &mut [f32], now: Instant) {
        let Some(said) = self.said.get() else {
            return into.fill(0.0);
        };
        let waits = self.waits.load(Ordering::Acquire) && !self.has_begun.load(Ordering::Relaxed);
        let is_silent = waits || self.is_held();
        let there = if is_silent { 0 } else { self.next.read(into) };
        into[there..].fill(0.0);
        if !is_silent {
            self.has_begun.store(there == into.len(), Ordering::Relaxed);
        }
        self.at.store((now - self.start).as_nanos() as u64, Ordering::Relaxed);
        let count = self.count.load(Ordering::Relaxed);
        for (at, sample) in (count..).zip(&*into) {
            said[at % ROOM].store(sample.to_bits(), Ordering::Relaxed);
        }
        self.count.store(count + into.len(), Ordering::Release);
    }

    /// What was said since `place`, which moves on, and until `now`: at most the last [`REACH`] samples. And how long
    /// before that the last of them went to the speaker.
    pub fn since(&self, place: &mut usize, now: Instant) -> (Vec<f32>, Duration) {
        let count = self.count.load(Ordering::Acquire);
        let last = self.start + Duration::from_nanos(self.at.load(Ordering::Relaxed));
        // Whoever comes late asks for what was said by then.
        let later = last.saturating_duration_since(now).as_secs_f64() * f64::from(RATE);
        let end = count.saturating_sub(later as usize).max(*place);
        let first = (*place).max(end.saturating_sub(REACH));
        *place = end;
        let said = self.said.get().map_or(&[][..], |said| said);
        let said = (first..end).filter_map(|at| said.get(at % ROOM));
        let said = said.map(|bits| f32::from_bits(bits.load(Ordering::Relaxed))).collect();
        (said, now.saturating_duration_since(last))
    }

    /// Whether it has more to say, now or when it goes on.
    pub fn has_more(&self) -> bool {
        self.next.waiting() > 0
    }

    pub fn hold(&self, is_held: bool) {
        self.is_held.store(is_held, Ordering::Release);
    }

    pub fn is_held(&self) -> bool {
        self.is_held.load(Ordering::Acquire)
    }

    pub fn wait(&self, waits: bool) {
        self.waits.store(waits, Ordering::Release);
    }

    pub fn way(&self) -> usize {
        self.way.load(Ordering::Relaxed)
    }

    pub fn takes(&self, way: usize) {
        self.way.store(way, Ordering::Relaxed);
    }

    /// From now on it comes out of something else, and nobody knows how it sounds there.
    pub fn moves(&self) {
        self.moves.fetch_add(1, Ordering::Release);
    }

    /// How often that was so.
    pub fn moved(&self) -> usize {
        self.moves.load(Ordering::Acquire)
    }

    /// What was still to come is not said any more, and nothing holds back what comes after it. For the thread that
    /// fills it, while none takes from it.
    pub fn forget(&self) {
        self.next.clear();
        self.has_begun.store(false, Ordering::Relaxed);
        self.hold(false);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What the speaker takes of it next.
    fn takes(mouth: &Mouth, count: usize) -> Vec<f32> {
        let mut sound = vec![9.0; count];
        mouth.say(&mut sound, Instant::now());
        sound
    }

    fn speaking(count: usize) -> Mouth {
        let mouth = Mouth::with_room(count);
        mouth.opens();
        mouth.next.write((1..=count).map(|at| at as f32));
        mouth
    }

    #[test]
    fn it_remembers_what_it_said_and_each_of_it_once() {
        let (mouth, mut place) = (speaking(5), 0);
        assert!(mouth.since(&mut place, Instant::now()).0.is_empty());
        assert_eq!(takes(&mouth, 3), [1.0, 2.0, 3.0]);
        assert_eq!(mouth.since(&mut place, Instant::now()).0, [1.0, 2.0, 3.0]);
        assert_eq!(takes(&mouth, 3), [4.0, 5.0, 0.0]);
        assert_eq!(
            mouth.since(&mut place, Instant::now()).0,
            [4.0, 5.0, 0.0],
            "its silence too"
        );
        assert!(mouth.since(&mut place, Instant::now()).0.is_empty());
    }

    #[test]
    fn whoever_comes_late_gets_the_last_of_it() {
        let (mouth, mut place) = (speaking(2 * REACH), 0);
        takes(&mouth, 2 * REACH);
        let (said, _) = mouth.since(&mut place, Instant::now());
        assert_eq!(
            (said.len(), said[0], said[REACH - 1]),
            (REACH, (REACH + 1) as f32, (2 * REACH) as f32)
        );
    }

    /// The microphone gives its sound in one piece when the computer had no time for it.
    #[test]
    fn whoever_asks_about_a_moment_ago_hears_no_more_than_was_said_by_then() {
        let (mouth, mut place) = (speaking(RATE as usize), 0);
        let now = Instant::now();
        takes(&mouth, RATE as usize / 2);
        let then = |at: u64| now + Duration::from_millis(at);
        mouth
            .at
            .store((then(500) - mouth.start).as_nanos() as u64, Ordering::Relaxed);
        let mut said = |at| mouth.since(&mut place, then(at)).0.len();
        assert_eq!(
            [said(100), said(100), said(300), said(500), said(600)],
            [2_400, 0, 4_800, 4_800, 0]
        );
    }

    #[test]
    fn it_goes_on_where_it_held_its_breath() {
        let mouth = speaking(4);
        assert_eq!(takes(&mouth, 2), [1.0, 2.0]);
        mouth.hold(true);
        assert_eq!((takes(&mouth, 2), mouth.has_more()), (vec![0.0; 2], true));
        mouth.hold(false);
        assert_eq!((takes(&mouth, 2), mouth.has_more()), (vec![3.0, 4.0], false));
    }

    #[test]
    fn it_waits_only_before_its_first_word() {
        let mouth = speaking(6);
        mouth.wait(true);
        assert_eq!(takes(&mouth, 2), [0.0; 2]);
        mouth.wait(false);
        assert_eq!(takes(&mouth, 2), [1.0, 2.0]);
        mouth.wait(true);
        assert_eq!(takes(&mouth, 2), [3.0, 4.0]);
    }

    #[test]
    fn what_was_forgotten_is_not_said_and_holds_nothing_back() {
        let mouth = speaking(4);
        mouth.hold(true);
        mouth.forget();
        assert!(!mouth.has_more());
        mouth.next.write([7.0]);
        assert_eq!(takes(&mouth, 1), [7.0]);
    }
}
