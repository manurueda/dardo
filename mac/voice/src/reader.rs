//! Reads the replies aloud with a voice of the Mac. On a thread of its own,
//! where the voice stays: it takes its time to load.

use std::ptr::NonNull;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::Duration;

use block2::RcBlock;
use dardo_protocol::media::RATE;
use objc2::rc::{Retained, autoreleasepool};
use objc2_avf_audio::{
    AVAudioBuffer, AVAudioPCMBuffer, AVSpeechBoundary, AVSpeechSynthesisVoice, AVSpeechSynthesizer, AVSpeechUtterance,
    AVSpeechUtteranceMaximumSpeechRate, AVSpeechUtteranceMinimumSpeechRate,
};
use objc2_foundation::NSString;

use crate::player::Player;
use crate::resample::Resampler;

/// A voice that gives nothing for so long will not go on.
const SOON: Duration = Duration::from_secs(2);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Voice {
    pub id: String,
    pub name: String,
    /// With its country, such as `en-US`.
    pub language: String,
}

/// The voices of this Mac, by language and name. It takes a moment: not for
/// the main thread.
pub fn voices() -> Vec<Voice> {
    // SAFETY: a voice never changes.
    let describe = |voice: Retained<AVSpeechSynthesisVoice>| unsafe {
        Voice {
            id: voice.identifier().to_string(),
            name: voice.name().to_string(),
            language: voice.language().to_string(),
        }
    };
    // SAFETY: it only reads.
    let mut voices: Vec<_> = unsafe { AVSpeechSynthesisVoice::speechVoices() }
        .into_iter()
        .map(describe)
        .collect();
    voices.sort_by(|a, b| (&a.language, &a.name).cmp(&(&b.language, &b.name)));
    voices
}

/// Dropped, it says nothing more.
pub struct Reader {
    orders: Sender<Order>,
    /// How often it was stopped. Of what it was told before that nothing goes to the player any more.
    stops: Arc<Mutex<usize>>,
}

struct Order {
    line: String,
    stops: usize,
}

impl Reader {
    /// `voice`: the `id` of one of [`voices`]. Without one, or when it is not
    /// there any more, it is the Mac's own for the language of the user.
    /// `rate`: from 0 to 1, and 0.5 is how people speak.
    ///
    /// It speaks through `player`, where the microphone knows of it.
    pub fn new(voice: Option<&str>, rate: f64, player: Player) -> Reader {
        let (orders, todo) = channel();
        let stops = Arc::new(Mutex::new(0));
        let (voice, shared) = (voice.map(String::from), stops.clone());
        let work = move || {
            autoreleasepool(|_| {
                Aloud::new(voice.as_deref(), rate).work(&todo, &shared, move |sound| player.play(sound))
            });
        };
        // Without a thread nothing is read aloud, and everything else works.
        let _ = thread::Builder::new().name("reader".into()).spawn(work);
        Reader { orders, stops }
    }

    /// After what it is saying now.
    pub fn say(&self, text: &str) {
        if let Some(line) = line(text) {
            let _ = self.orders.send(Order {
                line: line.into(),
                stops: *lock(&self.stops),
            });
        }
    }

    /// At once, and what waited is not said either. What the player has by then is for the player to forget.
    pub fn stop(&self) {
        *lock(&self.stops) += 1;
    }
}

impl Drop for Reader {
    fn drop(&mut self) {
        self.stop();
    }
}

fn lock<T>(shared: &Mutex<T>) -> MutexGuard<'_, T> {
    shared.lock().unwrap_or_else(PoisonError::into_inner)
}

/// What there is to say of a text.
fn line(text: &str) -> Option<&str> {
    Some(text.trim()).filter(|line| !line.is_empty())
}

struct Aloud {
    synthesizer: Retained<AVSpeechSynthesizer>,
    voice: Option<Retained<AVSpeechSynthesisVoice>>,
    rate: f32,
}

/// What came of a line.
enum Next {
    Piece,
    Enough,
    Over,
}

impl Aloud {
    fn new(voice: Option<&str>, rate: f64) -> Aloud {
        // SAFETY: a number of the system, there for as long as the program
        // runs.
        let (slowest, fastest) = unsafe { (AVSpeechUtteranceMinimumSpeechRate, AVSpeechUtteranceMaximumSpeechRate) };
        // SAFETY: the synthesizer stays on this thread.
        unsafe {
            Aloud {
                synthesizer: AVSpeechSynthesizer::new(),
                voice: voice.and_then(|id| AVSpeechSynthesisVoice::voiceWithIdentifier(&NSString::from_str(id))),
                rate: slowest + (fastest - slowest) * rate.clamp(0.0, 1.0) as f32,
            }
        }
    }

    fn work(
        self,
        orders: &Receiver<Order>,
        stops: &Arc<Mutex<usize>>,
        plays: impl Fn(&[i16]) + Clone + Send + Sync + 'static,
    ) {
        // The first line would wait half a second for the voice to load.
        self.write(".", |_| false);
        for order in orders {
            let (stops, plays) = (stops.clone(), plays.clone());
            let takes = move |sound: &[i16]| {
                // Until it was played: nobody stops it in between.
                let stops = lock(&stops);
                let goes_on = *stops == order.stops;
                if goes_on {
                    plays(sound);
                }
                goes_on
            };
            autoreleasepool(|_| self.write(&order.line, takes));
        }
    }

    /// Gives `takes` the sound of a line, 24 kHz and one channel, faster than it is spoken, until that has enough of it.
    /// Nobody hears it by that. It returns when there is no more.
    fn write(&self, line: &str, takes: impl Fn(&[i16]) -> bool + Send + Sync + 'static) {
        let (tells, told) = channel();
        let pieces = Mutex::new((None, tells));
        let block = RcBlock::new(move |buffer: NonNull<AVAudioBuffer>| {
            let mut pieces = lock(&pieces);
            let (resampler, tells) = &mut *pieces;
            let mut sound = Vec::new();
            // SAFETY: it is lent for this call.
            let next = match unsafe { samples(buffer.as_ref()) } {
                Some((heard, rate)) => {
                    resampler
                        .get_or_insert_with(|| Resampler::new(rate, RATE))
                        .feed(&heard, &mut sound);
                    if takes(&sound) { Next::Piece } else { Next::Enough }
                }
                None => {
                    if let Some(resampler) = resampler.take() {
                        resampler.finish(&mut sound);
                    }
                    takes(&sound);
                    Next::Over
                }
            };
            let _ = tells.send(next);
        });
        // SAFETY: the block is copied, and may run anywhere.
        unsafe {
            self.synthesizer
                .writeUtterance_toBufferCallback(&self.utterance(line), RcBlock::as_ptr(&block))
        };
        drop(block);
        loop {
            match told.recv_timeout(SOON) {
                Ok(Next::Piece) => {}
                Ok(Next::Over) => return,
                Ok(Next::Enough) | Err(_) => break,
            }
        }
        // SAFETY: on the thread where the synthesizer was made.
        unsafe { self.synthesizer.stopSpeakingAtBoundary(AVSpeechBoundary::Immediate) };
    }

    fn utterance(&self, line: &str) -> Retained<AVSpeechUtterance> {
        // SAFETY: it was made here, and nobody else has it yet.
        unsafe {
            let utterance = AVSpeechUtterance::speechUtteranceWithString(&NSString::from_str(line));
            utterance.setVoice(self.voice.as_deref());
            utterance.setRate(self.rate);
            utterance
        }
    }
}

/// The first channel, and its rate. `None`: this one is empty, and the last of a line.
///
/// # Safety
///
/// Nobody changes the buffer meanwhile.
unsafe fn samples(buffer: &AVAudioBuffer) -> Option<(Vec<f32>, u32)> {
    let buffer = buffer.downcast_ref::<AVAudioPCMBuffer>()?;
    // SAFETY: each of these only reads, and gives null when the samples are of another kind.
    let (count, step, rate, whole, parts) = unsafe {
        let rate = buffer.format().sampleRate();
        (
            buffer.frameLength(),
            buffer.stride(),
            rate,
            buffer.int16ChannelData(),
            buffer.floatChannelData(),
        )
    };
    if count == 0 {
        return None;
    }
    let at = (0..count as usize).map(|at| at * step);
    // SAFETY: there are so many samples in the first channel, so far from each other.
    let sound = unsafe {
        match (whole.is_null(), parts.is_null()) {
            (false, _) => at.map(|at| f32::from(*(*whole).add(at).as_ptr()) / 32_768.0).collect(),
            (_, false) => at.map(|at| *(*parts).add(at).as_ptr()).collect(),
            _ => vec![0.0; count as usize],
        }
    };
    Some((sound, rate as u32))
}

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use super::*;

    #[test]
    fn a_line_is_what_there_is_to_say() {
        assert_eq!(line("  I typed hello\n"), Some("I typed hello"));
        assert_eq!((line(""), line(" \n\t ")), (None, None));
    }

    #[test]
    fn it_is_said_in_the_voice_and_as_fast_as_the_user_wants() {
        let voice = voices().into_iter().next();
        let id = voice.as_ref().map(|voice| voice.id.as_str());
        for (rate, as_apple_counts) in [(-1.0, 0.0), (0.0, 0.0), (0.5, 0.5), (1.0, 1.0), (7.0, 1.0)] {
            let said = Aloud::new(id, rate).utterance("I typed hello");
            // SAFETY: it stays on this thread, and a voice never changes.
            let (text, rate, voice) = unsafe {
                (
                    said.speechString(),
                    said.rate(),
                    said.voice().map(|voice| voice.identifier()),
                )
            };
            assert_eq!((text.to_string().as_str(), rate), ("I typed hello", as_apple_counts));
            assert_eq!(voice.map(|voice| voice.to_string()).as_deref(), id);
        }
    }

    #[test]
    fn a_voice_that_is_gone_is_the_macs_own() {
        assert!(Aloud::new(Some("ai.dardo.test.nobody"), 0.5).voice.is_none());
    }

    #[test]
    fn voices_are_listed_by_language_and_name() {
        let voices = voices();
        assert!(
            voices
                .iter()
                .all(|voice| !voice.id.is_empty() && !voice.name.is_empty())
        );
        assert!(voices.is_sorted_by_key(|voice| (voice.language.clone(), voice.name.clone())));
    }

    /// Into a list, and never aloud.
    fn written(aloud: &Aloud, line: &str, most: usize) -> Vec<i16> {
        let sound = Arc::new(Mutex::new(Vec::new()));
        let all = sound.clone();
        aloud.write(line, move |piece| {
            let mut all = all.lock().unwrap();
            all.extend_from_slice(piece);
            all.len() < most
        });
        Arc::try_unwrap(sound).map_or_else(|all| all.lock().unwrap().clone(), |all| all.into_inner().unwrap())
    }

    #[test]
    fn a_line_becomes_sound_and_nobody_hears_it() {
        let since = Instant::now();
        let aloud = Aloud::new(None, 0.5);
        for line in ["I typed hello.", "And then I typed it a second time."] {
            let sound = written(&aloud, line, usize::MAX);
            println!("{line} {} ms of sound after {:?}", sound.len() / 24, since.elapsed());
            assert!(sound.len() > RATE as usize / 2 && sound.iter().any(|sample| sample.unsigned_abs() > 1_000));
        }
        let long = "And so it goes on. ".repeat(40);
        let part = written(&aloud, &long, RATE as usize);
        println!("{} ms of a long one after {:?}", part.len() / 24, since.elapsed());
        assert!(part.len() < 4 * RATE as usize, "it stops when nobody wants more");
        assert!(
            !written(&aloud, "I typed hello.", usize::MAX).is_empty(),
            "and goes on with the next"
        );
    }

    /// The two kinds of voices that a Mac comes with.
    #[test]
    fn it_speaks_faster_for_who_wants_that() {
        let all = voices();
        for name in ["Mónica", "Flo", "Samantha"] {
            let Some(voice) = all.iter().find(|voice| voice.name.starts_with(name)) else {
                println!("no {name}");
                continue;
            };
            let lengths = [0.4, 0.45, 0.5, 0.55, 0.6].map(|rate| {
                let line = "Hola, soy Dardo. Ya he mandado el mensaje a Ana.";
                written(&Aloud::new(Some(&voice.id), rate), line, usize::MAX).len() as f32 / RATE as f32
            });
            println!("{} {}: {lengths:?} s", voice.name, voice.language);
            assert!(lengths[0] > lengths[2] && lengths[2] > lengths[4], "{lengths:?}");
        }
    }
}
