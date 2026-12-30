//! Plays the voice of the agent as it comes. On a thread of its own: a speaker
//! takes its time to start, and an answer can come faster than it is spoken.

#[cfg(target_os = "macos")]
mod this_mac;

use std::collections::VecDeque;
use std::mem;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};

use dardo_protocol::media::RATE;

use crate::mouth::Mouth;
#[cfg(target_os = "macos")]
pub use this_mac::Player;

/// How long the speaker runs with nothing to play. An answer comes in pieces,
/// and starting again between two of them would be heard as a pause.
const LINGER: Duration = Duration::from_secs(1);

/// The speaker takes sound in slices, which are shorter than this.
const SLICE: Duration = Duration::from_millis(20);

enum Order {
    Play(Vec<i16>),
    /// Or it goes on.
    Pause(bool),
    Flush,
}

/// Plays what is in the ring while it is on, and silence when that is empty.
pub trait Output {
    fn start(&mut self) -> Result<(), String>;
    /// When it returns, nobody reads the ring.
    fn stop(&mut self);
    /// Not while the sound of the Mac is off.
    fn is_heard(&self) -> bool;
}

struct Playing<O> {
    output: O,
    mouth: Arc<Mouth>,
    /// What the ring has no room for yet.
    waiting: VecDeque<i16>,
    is_on: bool,
    /// All of it waits, and what comes meanwhile.
    is_paused: bool,
    /// Since when there is nothing to play.
    quiet: Option<Instant>,
    /// So many pieces were given to the player and are not over, and it has
    /// taken so many of them.
    busy: Arc<AtomicUsize>,
    taken: usize,
}

impl<O: Output> Playing<O> {
    fn new(output: O, mouth: Arc<Mouth>, busy: Arc<AtomicUsize>) -> Playing<O> {
        Playing {
            output,
            mouth,
            waiting: VecDeque::new(),
            is_on: false,
            is_paused: false,
            quiet: None,
            busy,
            taken: 0,
        }
    }

    fn work(mut self, orders: &Receiver<Order>) {
        let mut wait = None;
        loop {
            let order = match wait {
                Some(wait) => orders.recv_timeout(wait),
                None => orders.recv().map_err(RecvTimeoutError::from),
            };
            match order {
                Ok(Order::Play(sound)) => self.take(sound),
                Ok(Order::Pause(is_paused)) => self.pause(is_paused),
                Ok(Order::Flush) => self.flush(),
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => break,
            }
            wait = self.turn(Instant::now());
            self.count();
        }
        self.stop();
    }

    fn take(&mut self, sound: impl IntoIterator<Item = i16>) {
        self.waiting.extend(sound);
        self.taken += 1;
    }

    /// Those that it has taken are over once nothing is left of any.
    fn count(&mut self) {
        if self.waiting.is_empty() && !self.mouth.has_more() {
            self.busy.fetch_sub(mem::take(&mut self.taken), Ordering::AcqRel);
        }
    }

    fn flush(&mut self) {
        self.stop();
        self.mouth.forget();
    }

    /// What nobody has heard yet comes back out of the ring: whoever listens meanwhile waits for
    /// nothing more of it.
    fn pause(&mut self, is_paused: bool) {
        self.is_paused = is_paused;
        if is_paused && mem::take(&mut self.is_on) {
            self.output.stop();
            let mut rest = vec![0.0; self.mouth.next.waiting()];
            self.mouth.next.read(&mut rest);
            for sample in rest.into_iter().rev() {
                self.waiting.push_front((sample * 32_768.0) as i16);
            }
            self.mouth.forget();
        }
    }

    /// Does what is due. How long until something is again, if there is no
    /// order before.
    fn turn(&mut self, now: Instant) -> Option<Duration> {
        if self.is_paused {
            return None;
        }
        let is_over = self.waiting.is_empty() && !self.mouth.has_more();
        if !is_over && !self.output.is_heard() {
            // It would only keep them from being heard.
            self.flush();
            return None;
        }
        let waiting = &mut self.waiting;
        let sound = std::iter::from_fn(|| waiting.pop_front());
        self.mouth.next.write(sound.map(|sample| f32::from(sample) / 32_768.0));
        let ready = self.mouth.next.waiting();
        if ready > 0 {
            self.quiet = None;
            if !self.is_on && self.output.start().is_err() {
                // There is nothing to play it on now. The next piece tries
                // again.
                self.flush();
                return None;
            }
            self.is_on = true;
            let played = if self.waiting.is_empty() { ready } else { ready / 2 };
            return Some(Duration::from_secs(1) * played as u32 / RATE + SLICE);
        }
        if !self.is_on {
            return None;
        }
        let quiet = now - *self.quiet.get_or_insert(now);
        if quiet >= LINGER {
            self.stop();
            return None;
        }
        Some(LINGER - quiet)
    }

    fn stop(&mut self) {
        if std::mem::take(&mut self.is_on) {
            self.output.stop();
        }
        self.quiet = None;
        // A long answer took a lot of room.
        self.waiting = VecDeque::new();
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use super::*;

    /// A speaker that a test hears.
    #[derive(Clone, Default)]
    struct Fake {
        is_broken: bool,
        is_off: bool,
        done: Rc<RefCell<Vec<&'static str>>>,
    }

    impl Output for Fake {
        fn start(&mut self) -> Result<(), String> {
            self.done.borrow_mut().push("start");
            if self.is_broken {
                Err("there is no speaker".into())
            } else {
                Ok(())
            }
        }

        fn stop(&mut self) {
            self.done.borrow_mut().push("stop");
        }

        fn is_heard(&self) -> bool {
            !self.is_off
        }
    }

    impl Playing<Fake> {
        fn with(fake: Fake) -> Playing<Fake> {
            Playing::new(fake, Arc::default(), Arc::default())
        }

        fn play(&mut self, sound: impl IntoIterator<Item = i16>, now: Instant) -> Option<Duration> {
            self.busy.fetch_add(1, Ordering::AcqRel);
            self.take(sound);
            self.turn(now)
        }

        /// So many pieces are not over.
        fn left(&mut self) -> usize {
            self.count();
            self.busy.load(Ordering::Acquire)
        }

        /// What the speaker takes in that time.
        fn heard(&self, time: Duration) -> Vec<i16> {
            let mut sound = vec![0.0; (time.as_secs_f64() * f64::from(RATE)).round() as usize];
            let count = self.mouth.next.read(&mut sound);
            sound[..count].iter().map(|sample| (sample * 32_768.0) as i16).collect()
        }

        fn done(&self) -> Vec<&'static str> {
            self.output.done.take()
        }
    }

    const LONG: Duration = Duration::from_secs(9);

    #[test]
    fn it_speaks_with_the_first_piece() {
        let now = Instant::now();
        let mut voice = Playing::with(Fake::default());
        assert_eq!(voice.turn(now), None, "nothing to do until something comes");
        assert!(voice.play(1..=3, now).is_some());
        assert!(voice.play(4..=6, now).is_some());
        assert_eq!(voice.done(), ["start"]);
        assert_eq!(voice.heard(LONG), [1, 2, 3, 4, 5, 6]);
    }

    #[test]
    fn an_answer_that_comes_at_once_is_spoken_without_a_gap() {
        let answer: Vec<i16> = (0..5 * RATE).map(|at| (at % 30_000) as i16).collect();
        let mut now = Instant::now();
        let mut voice = Playing::with(Fake::default());
        let mut heard = Vec::new();
        let mut wait = voice.play(answer.iter().copied(), now);
        let mut turns = 0;
        while heard.len() < answer.len() {
            let time = wait.expect("there is more to play");
            now += time;
            let sound = voice.heard(time);
            let is_over = heard.len() + sound.len() == answer.len();
            assert!(
                is_over || sound.len() == (time.as_secs_f64() * f64::from(RATE)).round() as usize,
                "a gap"
            );
            heard.extend(sound);
            wait = voice.turn(now);
            turns += 1;
        }
        assert!(heard == answer);
        assert!(turns < 20, "{turns}");
        assert_eq!(voice.done(), ["start"]);
    }

    #[test]
    fn when_the_user_speaks_it_stops_and_the_next_answer_is_heard() {
        let now = Instant::now();
        let mut voice = Playing::with(Fake::default());
        voice.play(std::iter::repeat_n(1, 100_000), now);
        voice.heard(Duration::from_millis(100));
        voice.flush();
        assert_eq!(voice.done(), ["start", "stop"]);
        assert_eq!(voice.turn(now), None);
        assert!(voice.heard(LONG).is_empty());
        voice.play([7; 5], now);
        assert_eq!((voice.done(), voice.heard(LONG)), (vec!["start"], vec![7; 5]));
        voice.flush();
        voice.flush();
        assert_eq!(voice.done(), ["stop"], "once is enough");
    }

    #[test]
    fn it_goes_on_where_it_was_paused_with_what_came_meanwhile() {
        let now = Instant::now();
        let answer: Vec<i16> = (0..2 * RATE).map(|at| (at % 30_000) as i16 - 15_000).collect();
        let mut voice = Playing::with(Fake::default());
        voice.play(answer.iter().copied(), now);
        let mut heard = voice.heard(Duration::from_millis(100));
        voice.pause(true);
        assert!(!voice.mouth.has_more(), "the microphone waits for nothing more of it");
        assert_eq!(voice.play([7; 5], now), None);
        assert_eq!((voice.heard(LONG).len(), voice.left()), (0, 2));
        voice.pause(false);
        while voice.turn(now).is_some() && voice.left() > 0 {
            heard.extend(voice.heard(LONG));
        }
        assert!(heard == [&answer[..], &[7; 5]].concat());
        assert_eq!(voice.done(), ["start", "stop", "start"]);
    }

    #[test]
    fn what_was_paused_is_forgotten_with_all_the_rest() {
        let now = Instant::now();
        let mut voice = Playing::with(Fake::default());
        voice.play([1; 50_000], now);
        voice.pause(true);
        voice.flush();
        voice.pause(false);
        assert_eq!((voice.turn(now), voice.heard(LONG).len(), voice.left()), (None, 0, 0));
        voice.play([2; 5], now);
        assert_eq!(voice.heard(LONG), [2; 5]);
    }

    #[test]
    fn it_is_busy_until_the_last_piece_was_heard_or_forgotten() {
        let now = Instant::now();
        let mut voice = Playing::with(Fake::default());
        voice.play([1; 2_400], now);
        voice.play([1; 2_400], now);
        voice.heard(Duration::from_millis(150));
        assert_eq!(voice.left(), 2);
        voice.heard(Duration::from_millis(50));
        assert_eq!(voice.left(), 0);
        voice.play([1; 2_400], now);
        // One more that it has not seen yet.
        voice.busy.fetch_add(1, Ordering::AcqRel);
        voice.flush();
        assert_eq!(voice.left(), 1);
    }

    #[test]
    fn nothing_runs_while_nothing_plays() {
        let mut now = Instant::now();
        let mut voice = Playing::with(Fake::default());
        let played = voice.play([1; 2_400], now).unwrap();
        assert_eq!(played, Duration::from_millis(100) + SLICE);
        now += played;
        voice.heard(played);
        assert_eq!(voice.turn(now), Some(LINGER));
        now += LINGER / 2;
        assert_eq!(voice.turn(now), Some(LINGER / 2));
        assert_eq!(voice.done(), ["start"]);
        now += LINGER / 2;
        assert_eq!((voice.turn(now), voice.done()), (None, vec!["stop"]));
    }

    #[test]
    fn it_goes_on_over_a_pause_between_two_pieces() {
        let mut now = Instant::now();
        let mut voice = Playing::with(Fake::default());
        for _ in 0..3 {
            now += voice.play([1; 2_400], now).unwrap();
            assert_eq!(voice.heard(LONG).len(), 2_400);
            assert_eq!(voice.turn(now), Some(LINGER), "each pause counts from its start");
            now += LINGER / 10 * 9;
        }
        assert_eq!(voice.done(), ["start"]);
    }

    #[test]
    fn without_a_speaker_nothing_piles_up() {
        let now = Instant::now();
        let mut voice = Playing::with(Fake {
            is_broken: true,
            ..Fake::default()
        });
        for _ in 0..2 {
            assert_eq!(voice.play([1; 50_000], now), None);
            assert!(voice.waiting.is_empty() && !voice.mouth.has_more());
        }
        assert_eq!(voice.done(), ["start", "start"], "there may be one by now");
        voice.output.is_broken = false;
        voice.play([1; 5], now);
        assert_eq!(voice.heard(LONG), [1; 5]);
    }

    #[test]
    fn with_the_sound_of_the_mac_off_nothing_is_played_later() {
        let now = Instant::now();
        let mut voice = Playing::with(Fake {
            is_off: true,
            ..Fake::default()
        });
        assert_eq!(voice.play([1; 50_000], now), None);
        assert!(voice.done().is_empty() && voice.heard(LONG).is_empty());
        voice.output.is_off = false;
        voice.play([2; 50_000], now);
        assert_eq!(voice.heard(Duration::from_millis(100)), [2; 2_400]);
        // They turn it off in the middle of a word.
        voice.output.is_off = true;
        assert_eq!(voice.turn(now), None);
        assert_eq!((voice.done(), voice.heard(LONG)), (vec!["start", "stop"], vec![]));
    }
}
