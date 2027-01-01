//! Reads aloud with a voice of the Mac. On a thread of its own, where the
//! voice stays: it takes its time to load.

use std::ptr::NonNull;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use block2::RcBlock;
use dardo_protocol::media::RATE;
use objc2::msg_send;
use objc2::rc::{Retained, autoreleasepool};
use objc2::runtime::{AnyClass, NSObject};
use objc2_avf_audio::{
    AVAudioBuffer, AVAudioPCMBuffer, AVSpeechBoundary, AVSpeechSynthesisVoice, AVSpeechSynthesisVoiceTraits,
    AVSpeechSynthesizer, AVSpeechUtterance, AVSpeechUtteranceMaximumSpeechRate, AVSpeechUtteranceMinimumSpeechRate,
};
use objc2_foundation::{NSDictionary, NSNumber, NSString};

use crate::resample::Resampler;
use crate::voices::{Kind, Reading, Voice, choose, language_of, speaking, suffice};

/// A voice that gives nothing for so long gives no more.
struct Patience {
    /// macOS has to load it for its first word. On Macs that were busy, or had
    /// little memory left, that took from 2 to more than 5 seconds.
    begins: Duration,
    goes_on: Duration,
}
const PATIENCE: Patience = Patience {
    begins: Duration::from_secs(30),
    goes_on: Duration::from_secs(5),
};
/// Some sound and its rate. `None` after the last of a text.
type Piece = Option<(Vec<f32>, u32)>;
/// For so long the list of the voices holds, and one that has spoken speaks
/// again at once.
const LASTS: Duration = Duration::from_secs(60);
/// How long one waits for macOS to bring a voice, and how often it is looked for.
const COMES: Duration = Duration::from_secs(60);
const LOOKS: Duration = Duration::from_secs(1);

/// The voices of macOS, by language and name. It takes a moment: not for the
/// main thread.
pub fn voices() -> Vec<Voice> {
    // SAFETY: a voice never changes.
    let describe = |voice: Retained<AVSpeechSynthesisVoice>| unsafe {
        let is_a_joke = voice
            .voiceTraits()
            .contains(AVSpeechSynthesisVoiceTraits::IsNoveltyVoice);
        let (id, name) = (voice.identifier().to_string(), voice.name().to_string());
        (!is_a_joke && is_for_apps(&id)).then(|| Voice {
            // "Mónica (Premium)"
            name: name.split(" (").next().unwrap_or(&name).to_owned(),
            language: voice.language().to_string(),
            kind: Kind::of(&id, voice.quality().0),
            id,
        })
    };
    // SAFETY: it only reads.
    let mut voices: Vec<_> = unsafe { AVSpeechSynthesisVoice::speechVoices() }
        .into_iter()
        .filter_map(describe)
        .collect();
    voices.sort_by(|a, b| (&a.language, &a.name).cmp(&(&b.language, &b.name)));
    voices
}

/// macOS brings the usual voice of a language when its [small one](Kind::Small)
/// speaks. This has it say a dot to nobody, and gives all the voices that there
/// are once that has come. Without one it waits a minute, so not on the main thread.
pub fn fetch(small: &Voice) -> Vec<Voice> {
    let reader = Aloud::new(Arc::default(), |_: &[i16]| {});
    reader.write(".", small, 0.5, |_| false);
    let until = Instant::now() + COMES;
    loop {
        let all = voices();
        if !speaking(&all, &small.language).is_empty() || Instant::now() > until {
            return all;
        }
        thread::sleep(LOOKS);
    }
}

/// Those that macOS keeps for itself are in its list, too. An app that asks for
/// one of them gets a voice that speaks only English.
fn is_for_apps(id: &str) -> bool {
    let kinds = ["super-compact.", "compact.", "enhanced.", "premium."];
    let of_apple = id.strip_prefix("com.apple.voice.");
    !id.starts_with("com.apple.siri.") && of_apple.is_none_or(|rest| kinds.iter().any(|kind| rest.starts_with(kind)))
}

/// Dropped, it reads nothing more.
pub struct Reader {
    orders: Sender<Order>,
    /// How often it was stopped. Of what it was told before that nothing goes
    /// to the player any more.
    stops: Arc<Mutex<usize>>,
    /// So many texts are still to be read.
    waiting: Arc<AtomicUsize>,
}

struct Order {
    reading: Reading,
    stops: usize,
}

impl Reader {
    /// `plays`: takes the sound, 24 kHz and one channel, faster than it is
    /// spoken, on a thread of its own. There is some only while the main thread
    /// of the program runs its loop: that is where macOS hands it over.
    pub fn new(plays: impl Fn(&[i16]) + Send + 'static) -> Reader {
        let (orders, todo) = channel();
        let reader = Reader {
            orders,
            stops: Arc::default(),
            waiting: Arc::default(),
        };
        let (stops, waiting) = (reader.stops.clone(), reader.waiting.clone());
        let work = move || autoreleasepool(|_| Aloud::new(stops, plays).work(&todo, &waiting));
        // Without a thread nothing is read aloud, and everything else works.
        let _ = thread::Builder::new().name("reader".into()).spawn(work);
        reader
    }

    /// After what it is reading now.
    pub fn read(&self, reading: Reading) {
        let stops = *lock(&self.stops);
        self.waiting.fetch_add(1, Ordering::AcqRel);
        if self.orders.send(Order { reading, stops }).is_err() {
            self.waiting.store(0, Ordering::Release);
        }
    }

    /// At once, and what waited is not read either. What the player has by
    /// then is for the player to forget.
    pub fn stop(&self) {
        *lock(&self.stops) += 1;
    }

    /// There is something to read whose sound the player has not got yet.
    pub fn is_busy(&self) -> bool {
        self.waiting.load(Ordering::Acquire) > 0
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

/// It stays on the thread of the reader.
struct Aloud<P> {
    synthesizer: Retained<AVSpeechSynthesizer>,
    /// And when it looked for them.
    voices: Option<(Vec<Voice>, Instant)>,
    /// The voice that spoke last, and when.
    spoke: Option<(String, Instant)>,
    stops: Arc<Mutex<usize>>,
    plays: P,
}

impl<P: Fn(&[i16])> Aloud<P> {
    fn new(stops: Arc<Mutex<usize>>, plays: P) -> Aloud<P> {
        Aloud {
            // SAFETY: it stays on this thread.
            synthesizer: unsafe { AVSpeechSynthesizer::new() },
            voices: None,
            spoke: None,
            stops,
            plays,
        }
    }

    fn work(mut self, orders: &Receiver<Order>, waiting: &AtomicUsize) {
        for Order { reading, stops } in orders {
            autoreleasepool(|_| self.read(&reading, stops));
            waiting.fetch_sub(1, Ordering::AcqRel);
        }
    }

    fn read(&mut self, reading: &Reading, stops: usize) {
        if *lock(&self.stops) != stops {
            return;
        }
        let text = reading.text.trim();
        let guess = guess(text);
        let guess = guess.as_ref().map(|(language, sure)| (&**language, *sure));
        let language = language_of(text, guess, &reading.language);
        let chosen = reading.voice.as_deref();
        self.voices
            .take_if(|(voices, looked)| looked.elapsed() > LASTS || !suffice(voices, chosen, language));
        let (voices, _) = self.voices.get_or_insert_with(|| (voices(), Instant::now()));
        let Some(voice) = choose(voices, chosen, language) else {
            return;
        };
        let is_ready = |(id, at): &(String, Instant)| *id == voice.id && at.elapsed() < LASTS;
        if !text.is_empty() {
            self.write(text, &voice, reading.rate, |sound| {
                // Until it was played: nobody stops it in between.
                let count = lock(&self.stops);
                let goes_on = *count == stops;
                if goes_on {
                    (self.plays)(sound);
                }
                goes_on
            });
        } else if !self.spoke.as_ref().is_some_and(is_ready) {
            self.write(".", &voice, reading.rate, |_| false);
        }
        self.spoke = Some((voice.id, Instant::now()));
    }

    /// Gives `takes` the sound of it, 24 kHz and one channel, until that has
    /// enough or there is no more. Nobody hears it by that.
    fn write(&self, text: &str, voice: &Voice, rate: f64, takes: impl Fn(&[i16]) -> bool) {
        let (tells, told) = channel();
        // On the main thread, which has other things to do: it only copies.
        let block = RcBlock::new(move |buffer: NonNull<AVAudioBuffer>| {
            // SAFETY: it is lent for this call.
            let _ = tells.send(unsafe { samples(buffer.as_ref()) });
        });
        let utterance = utterance(text, voice, rate);
        // SAFETY: the block is copied, and may run anywhere.
        unsafe {
            self.synthesizer
                .writeUtterance_toBufferCallback(&utterance, RcBlock::as_ptr(&block));
        }
        drop(block);
        if !hand_on(&told, &PATIENCE, takes) {
            // SAFETY: on the thread where the synthesizer was made.
            unsafe { self.synthesizer.stopSpeakingAtBoundary(AVSpeechBoundary::Immediate) };
        }
    }
}

/// Gives `takes` what macOS tells of a text, 24 kHz and one channel. Whether
/// that was all of it.
fn hand_on(told: &Receiver<Piece>, patience: &Patience, takes: impl Fn(&[i16]) -> bool) -> bool {
    let (mut resampler, mut wait) = (None, patience.begins);
    while let Ok(piece) = told.recv_timeout(wait) {
        wait = patience.goes_on;
        let mut sound = Vec::new();
        let Some((heard, rate)) = piece else {
            resampler
                .into_iter()
                .for_each(|resampler: Resampler| resampler.finish(&mut sound));
            takes(&sound);
            return true;
        };
        resampler
            .get_or_insert_with(|| Resampler::new(rate, RATE))
            .feed(&heard, &mut sound);
        if !takes(&sound) {
            break;
        }
    }
    false
}

fn utterance(text: &str, voice: &Voice, rate: f64) -> Retained<AVSpeechUtterance> {
    // SAFETY: the numbers are the system's, there for as long as the program
    // runs. And the utterance was made here: nobody else has it yet.
    unsafe {
        let (slowest, fastest) = (AVSpeechUtteranceMinimumSpeechRate, AVSpeechUtteranceMaximumSpeechRate);
        let utterance = AVSpeechUtterance::speechUtteranceWithString(&NSString::from_str(text));
        utterance.setVoice(AVSpeechSynthesisVoice::voiceWithIdentifier(&NSString::from_str(&voice.id)).as_deref());
        utterance.setRate(slowest + (fastest - slowest) * rate.clamp(0.0, 1.0) as f32);
        utterance
    }
}

/// The first channel, and its rate. `None`: this one is empty, and the last of
/// a text.
///
/// # Safety
///
/// Nobody changes the buffer meanwhile.
unsafe fn samples(buffer: &AVAudioBuffer) -> Piece {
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

#[link(name = "NaturalLanguage", kind = "framework")]
unsafe extern "C" {}

/// The language that macOS takes a text for, and how sure that is, from 0 to 1.
fn guess(text: &str) -> Option<(String, f64)> {
    let class = AnyClass::get(c"NLLanguageRecognizer")?;
    // SAFETY: the class has these, with these types. The recognizer is made
    // here, and stays on this thread.
    let guesses: Retained<NSDictionary<NSString, NSNumber>> = unsafe {
        let recognizer: Retained<NSObject> = msg_send![class, new];
        let _: () = msg_send![&recognizer, processString: &*NSString::from_str(text)];
        msg_send![&recognizer, languageHypothesesWithMaximum: 1_usize]
    };
    let (languages, sure) = guesses.to_vecs();
    Some((languages.first()?.to_string(), sure.first()?.doubleValue()))
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use super::*;

    #[test]
    fn voices_are_listed_by_language_and_name() {
        let voices = voices();
        assert!(voices.iter().all(|voice| !voice.id.is_empty()));
        assert!(
            voices
                .iter()
                .all(|voice| !voice.name.is_empty() && !voice.name.contains(" ("))
        );
        assert!(voices.is_sorted_by_key(|voice| (voice.language.clone(), voice.name.clone())));
    }

    #[test]
    fn only_those_are_listed_that_speak_for_an_app() {
        for (id, is) in [
            ("com.apple.voice.compact.es-ES.Monica", true),
            ("com.apple.voice.premium.en-US.Ava", true),
            ("com.apple.eloquence.es-ES.Flo", true),
            ("org.example.voice.Ada", true),
            ("com.apple.siri.natural.Nora", false),
            ("com.apple.voice.Tara.premium", false),
        ] {
            assert_eq!(is_for_apps(id), is, "{id}");
        }
    }

    /// Nobody heard the first text that Dardo read on a busy Mac: the voice came
    /// after five seconds, and was not waited for.
    #[test]
    fn a_voice_that_has_to_be_loaded_is_waited_for() {
        let patience = Patience {
            begins: Duration::from_secs(20),
            goes_on: Duration::from_millis(50),
        };
        let (tells, told) = channel();
        let loads = thread::spawn(move || {
            thread::sleep(Duration::from_millis(250));
            let _ = tells.send(Some((vec![0.5; RATE as usize], RATE)));
        });
        let heard = Cell::new(0);
        let is_whole = hand_on(&told, &patience, |sound| {
            heard.set(heard.get() + sound.len());
            true
        });
        loads.join().unwrap();
        assert!(heard.get() > 0 && !is_whole, "{} samples", heard.get());
    }

    #[test]
    fn a_text_tells_its_language() {
        for (text, language) in [
            ("Ya he mandado el mensaje a Ana.", "es"),
            ("The train leaves at half past nine from platform four.", "en"),
            ("Le train part à neuf heures et demie, voie quatre.", "fr"),
            ("アナにメッセージを送りました。", "ja"),
        ] {
            let (guess, sure) = guess(text).unwrap();
            assert!(guess == language && sure > 0.9, "{text}: {guess}, {sure}");
        }
        assert_eq!(guess(""), None);
    }

    #[test]
    fn it_is_said_in_the_voice_and_as_fast_as_the_user_wants() {
        let voice = voices().into_iter().next().expect("a Mac has voices");
        for (rate, as_apple_counts) in [(-1.0, 0.0), (0.0, 0.0), (0.5, 0.5), (1.0, 1.0), (7.0, 1.0)] {
            let said = utterance("I typed hello", &voice, rate);
            // SAFETY: it stays on this thread, and a voice never changes.
            let (text, rate, id) = unsafe {
                (
                    said.speechString(),
                    said.rate(),
                    said.voice().map(|voice| voice.identifier()),
                )
            };
            assert_eq!((text.to_string().as_str(), rate), ("I typed hello", as_apple_counts));
            assert_eq!(id.map(|id| id.to_string()), Some(voice.id.clone()));
        }
    }
}
