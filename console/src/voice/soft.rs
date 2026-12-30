//! Whether the microphone is too quiet. The brain takes what is softer than anybody at a desk for the room, and says
//! nothing of it: whoever talks would wait for an answer that never comes.

use dardo_protocol::media::RATE;
use dardo_speech::{SHORTEST_SILENCE, Vad, Voice, has_a_voice};

/// So many times softer than the brain hears is still somebody: 16 dB.
const SOFTER: i16 = 6;

/// It looks until somebody was heard once. From then on whoever is softer is farther away.
pub struct Soft {
    /// A service that hears by itself has a rule of its own.
    is_brain: bool,
    /// The microphone that is open.
    name: String,
    /// As the brain hears, and louder.
    hears: Option<(Vad, Vad)>,
}

impl Soft {
    /// `is_brain`: it finds what is said.
    pub fn new(is_brain: bool) -> Soft {
        let vad = || Vad::new(RATE, SHORTEST_SILENCE);
        Soft {
            is_brain,
            name: String::new(),
            hears: is_brain.then(|| (vad(), vad())),
        }
    }

    /// How loud another one is, nobody knows yet.
    pub fn opened(&mut self, name: String) {
        if name != self.name {
            *self = Soft {
                name,
                ..Soft::new(self.is_brain)
            };
        }
    }

    /// Whether they are to read of it now: once for each microphone.
    pub fn is_news(&mut self, sound: &[i16]) -> bool {
        let Some((brain, louder)) = &mut self.hears else {
            return false;
        };
        let is_heard = brain.feed(sound) == Some(Voice::Started);
        let sound: Vec<i16> = sound.iter().map(|sample| sample.saturating_mul(SOFTER)).collect();
        let is_soft = matches!(louder.feed(&sound), Some(Voice::Ended(said)) if has_a_voice(&said, RATE));
        if is_heard || is_soft {
            self.hears = None;
        }
        is_soft && !is_heard
    }
}
