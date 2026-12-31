//! The user's voice, and an ear that knows it. The sound of a piece is as loud as its number, so the ear hears what
//! came through the app and the brain, and nothing else. Each sound has a length of its own.

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::iter::repeat_n;
use std::rc::Rc;
use std::time::Duration;

use dardo_kernel::speech::Samples;
use dardo_kernel::{Recognizer, SpeechError};
use dardo_protocol::media::RATE;
use futures_util::future::LocalBoxFuture;
use tokio::time::{Instant, sleep};

use crate::diary::Diary;
use crate::happened::What;
use crate::order::{COUGHS, Order};

/// A microphone gives so much at once.
pub const MOMENT: Duration = Duration::from_millis(20);
const SAMPLES: usize = RATE as usize / 50;

const LOUD: i16 = 4000;
/// How much louder each piece is than the one before it, for a brain that is a program of its
/// own: its ear gets the sound at another rate, where a level is no longer exact.
const APART: i16 = 100;
/// The sound of a room.
const QUIET: i16 = 1;
/// The speech model on a Mac hears all that they said so far in so much (measured).
const HEARS_WITHIN: Duration = Duration::from_millis(90);

pub struct Voice {
    diary: Rc<Diary>,
    /// The pieces of all orders until now. The first one has the number 1.
    said: RefCell<Vec<String>>,
    /// What is still to be heard, a moment at a time: the number of a piece, or 0 for the room.
    air: RefCell<VecDeque<usize>>,
    /// What was heard last.
    last: Cell<usize>,
}

impl Voice {
    pub fn new(diary: Rc<Diary>) -> Voice {
        Voice {
            diary,
            said: RefCell::default(),
            air: RefCell::default(),
            last: Cell::default(),
        }
    }

    pub fn says(&self, order: &Order) {
        for (n, words) in order.say.iter().enumerate() {
            let number = {
                let mut said = self.said.borrow_mut();
                said.push(words.clone());
                said.len()
            };
            self.sounds(number, order.lasts(n));
            let pause = order.pauses.get(n).copied().unwrap_or_default();
            self.sounds(0, Duration::from_millis(pause));
        }
    }

    /// For so long, in whole moments.
    fn sounds(&self, number: usize, time: Duration) {
        let moments = time.as_millis().div_ceil(MOMENT.as_millis());
        self.air.borrow_mut().extend(repeat_n(number, moments as usize));
    }

    /// They have said it all.
    pub fn is_silent(&self) -> bool {
        self.air.borrow().is_empty() && self.last.get() == 0
    }

    /// What a microphone gives now, which is the sound of the last moment: of the room, when they say nothing.
    pub fn next(&self) -> Vec<i16> {
        let number = self.air.borrow_mut().pop_front().unwrap_or_default();
        if self.last.replace(number) != number {
            let what = match number {
                0 => What::Quiet,
                _ => What::Says(self.said.borrow()[number - 1].clone()),
            };
            self.diary.notes_at(Instant::now() - MOMENT, what);
        }
        let loud = match number {
            0 => QUIET,
            _ => LOUD + number as i16,
        };
        vec![loud; SAMPLES]
    }

    /// The same moment for a brain that is a program of its own.
    pub fn next_apart(&self) -> Vec<i16> {
        let apart = |sample| match sample > LOUD {
            true => LOUD + (sample - LOUD) * APART,
            false => sample,
        };
        self.next().into_iter().map(apart).collect()
    }

    /// What that ear has heard, after as long as the other one takes.
    pub async fn hears_a_recording(&self, samples: &[i16]) -> String {
        sleep(HEARS_WITHIN).await;
        // Between two pieces the level is on its way from one to the other for a moment.
        let numbers = samples.chunks_exact(80).filter_map(|moment| {
            let (low, high) = (moment.iter().min()?, moment.iter().max()?);
            let is_level = high.saturating_sub(*low) < APART / 5;
            (is_level && *low > LOUD + APART / 2).then(|| ((low - LOUD + APART / 2) / APART) as usize)
        });
        self.words_of(numbers.collect())
    }

    fn words_in(&self, samples: &[i16]) -> String {
        // A moment is as loud from its beginning to its end, so some of its samples say which one it is.
        let loud = samples.iter().step_by(SAMPLES / 8).filter(|sample| **sample > LOUD);
        self.words_of(loud.map(|sample| (sample - LOUD) as usize).collect())
    }

    /// The pieces with these numbers. One that is heard for a while is there many times.
    fn words_of(&self, mut numbers: Vec<usize>) -> String {
        numbers.dedup();
        let said = self.said.borrow();
        let words = numbers.iter().map(|number| &*said[number - 1]);
        words.filter(|words| *words != COUGHS).collect::<Vec<_>>().join(" ")
    }
}

/// It is ready at once.
impl Recognizer for Voice {
    fn name(&self) -> &str {
        "cohere:transcribe-2-nano"
    }

    fn transcribe(&self, samples: Samples, _rate: u32) -> LocalBoxFuture<'_, Result<String, SpeechError>> {
        Box::pin(async move {
            sleep(HEARS_WITHIN).await;
            Ok(self.words_in(&samples))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::happened::Moment;

    fn order() -> Order {
        Order {
            say: ["Open the mail", "and read it."].map(String::from).into(),
            pauses: vec![50],
            ms: Some(vec![100, 60]),
            ..Order::default()
        }
    }

    #[tokio::test(start_paused = true)]
    async fn the_ear_hears_the_pieces_whose_sound_is_in_it() {
        let voice = Voice::new(Rc::default());
        voice.says(&order());
        let sound: Vec<Vec<i16>> = (0..13).map(|_| voice.next()).collect();
        let heard = async |from: usize, to: usize| {
            let start = Instant::now();
            let words = voice.transcribe(sound[from..to].concat().into(), RATE).await.unwrap();
            assert_eq!(start.elapsed(), HEARS_WITHIN);
            words
        };
        assert_eq!(heard(0, 13).await, "Open the mail and read it.");
        assert_eq!(heard(0, 7).await, "Open the mail");
        assert_eq!(heard(4, 9).await, "Open the mail and read it.");
        assert_eq!(
            (heard(8, 13).await, heard(5, 8).await),
            ("and read it.".into(), String::new())
        );
    }

    #[tokio::test(start_paused = true)]
    async fn a_cough_is_a_sound_without_words() {
        let voice = Voice::new(Rc::default());
        voice.says(&Order {
            say: ["Go", COUGHS, "on."].map(String::from).into(),
            pauses: vec![20, 20],
            ms: Some(vec![20, 20, 20]),
            ..Order::default()
        });
        let sound: Vec<Vec<i16>> = (0..5).map(|_| voice.next()).collect();
        let heard = |moments: &[Vec<i16>]| voice.words_in(&moments.concat());
        assert_eq!((heard(&sound), heard(&sound[2..3])), ("Go on.".into(), String::new()));
        assert!(sound[2][0] > LOUD);
    }

    #[tokio::test(start_paused = true)]
    async fn each_sound_has_its_length_and_the_room_goes_on() {
        let diary = Rc::<Diary>::default();
        let voice = Voice::new(diary.clone());
        voice.says(&order());
        for _ in 0..20 {
            sleep(MOMENT).await;
            assert_eq!(voice.next().len(), SAMPLES);
        }
        assert!(voice.is_silent());
        let expected = [
            (0, What::Says("Open the mail".into())),
            (100, What::Quiet),
            // A pause of 50 ms is three moments.
            (160, What::Says("and read it.".into())),
            (220, What::Quiet),
        ];
        let expected = expected.map(|(at, what)| Moment { at, what });
        assert_eq!(diary.tells("").all, expected);
    }
}
