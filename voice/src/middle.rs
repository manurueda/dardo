//! What a microphone hears around zero, for one whose silence is something else.

use std::f32::consts::TAU;

/// Nobody hears what swings less often than this in a second, and a voice swings more than
/// three times as often.
const DEEPEST: f32 = 20.0;

/// So far from zero is the middle of the sound: a third of the loudest there is, with the
/// microphones of some laptops. Nobody hears that, but whoever measures how loud it is
/// takes it for a sound that never ends.
/// https://github.com/thefreshoffice/omarchy-speaker-calibrator/pull/28
#[derive(Default)]
pub struct Middle(f32);

impl Middle {
    /// Leaves of `sound` what swings around it. `rate`: of the device, which can be another
    /// one now.
    pub fn leaves(&mut self, sound: &mut [f32], rate: u32) {
        let follows = 1.0 - (-TAU * DEEPEST / rate as f32).exp();
        for sample in sound {
            // One that is no number would stay in the middle for ever.
            let heard = if sample.is_finite() { *sample } else { self.0 };
            self.0 += follows * (heard - self.0);
            *sample = heard - self.0;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chunks::{Chunks, level};

    /// So loud is the end of it for the brain.
    fn loud(middle: &mut Middle, mut sound: Vec<f32>, rate: u32) -> f64 {
        middle.leaves(&mut sound, rate);
        let mut chunks = Chunks::default();
        chunks.feed(&sound, rate);
        level(chunks.last().as_deref().unwrap_or_default())
    }

    /// For half a second, around `beside`.
    fn tone(beside: f32, amplitude: f32, hertz: f32, rate: u32) -> Vec<f32> {
        let turn = TAU * hertz / rate as f32;
        (0..rate / 2)
            .map(|at| beside + amplitude * (turn * at as f32).sin())
            .collect()
    }

    /// It differs from one device to the next.
    #[test]
    fn a_microphone_whose_middle_is_not_zero_gives_the_sound_alone() {
        let mut middle = Middle::default();
        for (beside, rate) in [(0.35, 48_000), (-0.35, 16_000), (0.02, 192_000), (0.0, 44_100)] {
            assert_eq!(loud(&mut middle, tone(beside, 0.0, 440.0, rate), rate), 0.0, "{beside}");
            let is = loud(&mut middle, tone(beside, 0.05, 440.0, rate), rate);
            assert!((is - level(&[1_159; 960])).abs() < 0.001, "{beside}: {is}");
        }
        assert_eq!(loud(&mut middle, vec![f32::NAN; 4_800], 48_000), 0.0);
        let after = loud(&mut middle, tone(0.0, 0.05, 440.0, 48_000), 48_000);
        assert!(after > 0.4, "it goes on after what is no number");
    }

    #[test]
    fn a_deep_voice_stays_as_loud_as_it_is() {
        let is = loud(&mut Middle::default(), tone(0.0, 0.1, 80.0, 48_000), 48_000);
        assert!((is - level(&[2_317; 960])).abs() < 0.01, "within half a decibel: {is}");
    }
}
