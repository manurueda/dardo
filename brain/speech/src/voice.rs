//! Whether somebody's voice is in a sound. Every word has a vowel, and a breath, a cough
//! and a knock on the table have none: that tells them apart even where the model is not
//! sure of either.

use crate::audio::resampled;

/// Samples a second, as an engine gets them.
const RATE: u32 = 16_000;

/// A voice swings between 70 and 400 times a second. One swing takes so many samples.
const SHORTEST: usize = RATE as usize / 400;
const LONGEST: usize = RATE as usize / 70;
/// A look at the sound has 25 ms of it, and every 10 ms there is one.
const LOOK: usize = RATE as usize / 40;
const STEP: usize = RATE as usize / 100;
/// So much a voice is like itself a swing later, where 1 is the same. All of 322 recorded
/// numbers have this, also beside a fan and other people, and none of 255 breaths, coughs,
/// knocks and the like (measured). With 0.4 every second key of a keyboard has it as well.
const ALIKE: f32 = 0.5;
/// In so many looks, one after the other.
const LOOKS: usize = 3;
/// What has no more than this of the power of the loudest look is the room.
const QUIET: f32 = 0.02;

pub fn has_a_voice(sound: &[i16], rate: u32) -> bool {
    let wave: Vec<f32> = resampled(sound, rate, RATE).map(|level| level as f32).collect();
    is_voiced(&wave)
}

/// `wave` is as an engine gets it, at `RATE`.
pub(crate) fn is_voiced(wave: &[f32]) -> bool {
    let looks = || wave.windows(LOOK + LONGEST).step_by(STEP);
    let power = |look: &[f32]| product(&look[..LOOK], &look[..LOOK]);
    let loudest = looks().map(power).fold(0.0, f32::max);
    let mut in_a_row = 0;
    looks().any(|look| {
        let is_voiced = power(look) > QUIET * loudest && swings(look);
        in_a_row = if is_voiced { in_a_row + 1 } else { 0 };
        in_a_row == LOOKS
    })
}

fn swings(look: &[f32]) -> bool {
    let now = &look[..LOOK];
    let power = product(now, now);
    (SHORTEST..=LONGEST).any(|swing| {
        let later = &look[swing..swing + LOOK];
        product(now, later) >= ALIKE * (power * product(later, later)).sqrt()
    })
}

fn product(one: &[f32], other: &[f32]) -> f32 {
    one.iter().zip(other).map(|(x, y)| x * y).sum()
}

#[cfg(test)]
mod tests {
    use std::f32::consts::TAU;

    use super::*;
    use crate::testing::{hiss, recorded, tone};

    /// Half a second of this, from the time in seconds and a hiss.
    fn sound(at: impl Fn(f32, f32) -> f32) -> Vec<f32> {
        let hiss = hiss(RATE / 2).enumerate();
        hiss.map(|(sample, hiss)| at(sample as f32 / RATE as f32, hiss as f32))
            .collect()
    }

    /// Of a deep one and of a child's.
    #[test]
    fn a_vowel_has_a_voice_also_beside_a_fan() {
        for swings in [80.0, 120.0, 350.0] {
            let vowel = |time: f32| {
                (1..5)
                    .map(|over| (TAU * swings * over as f32 * time).sin())
                    .sum::<f32>()
            };
            assert!(is_voiced(&sound(|time, _| 0.05 * vowel(time))), "{swings}");
            assert!(is_voiced(&sound(|time, hiss| 0.05 * (vowel(time) + hiss))), "{swings}");
        }
    }

    /// Not with the hum of a fan under it either, nor while the table rings.
    #[test]
    fn a_breath_and_a_knock_have_none() {
        let hum = |time: f32| 0.7 * (TAU * 100.0 * time).sin();
        let ring = |time: f32| (TAU * 180.0 * time).sin();
        assert!(!is_voiced(&sound(|_, hiss| 0.05 * hiss)));
        assert!(!is_voiced(&sound(|time, hiss| 0.05 * (hiss + hum(time)))));
        assert!(!is_voiced(&sound(|time, hiss| (-80.0 * time).exp() * hiss)));
        assert!(!is_voiced(&sound(|time, _| (-150.0 * time).exp() * ring(time))));
        assert!(!is_voiced(&sound(|_, _| 0.0)), "nor has silence");
        assert!(!is_voiced(&[0.5; 10]));
    }

    /// Whatever rate a microphone gives.
    #[test]
    fn a_recording_of_any_rate_tells_it() {
        for rate in [16_000, 24_000, 44_100, 48_000] {
            assert!(has_a_voice(&tone(rate, 300, -30.0, 120.0), rate), "{rate}");
            let breath: Vec<i16> = hiss(rate / 2).map(|level| (level * 1000.0) as i16).collect();
            assert!(!has_a_voice(&breath, rate), "{rate}");
        }
        assert!(has_a_voice(&recorded("en_stop"), 16_000));
        assert!(!has_a_voice(&[], 24_000));
    }

    /// The hum of a lamp before and after a breath is no voice.
    #[test]
    fn what_is_much_quieter_than_the_rest_does_not_count() {
        let breath = |time: f32| if (0.1..0.4).contains(&time) { 0.1 } else { 0.0 };
        let hum = |loud: f32| sound(|time, hiss| breath(time) * hiss + loud * (TAU * 100.0 * time).sin());
        assert!(!is_voiced(&hum(0.003)));
        assert!(is_voiced(&hum(0.1)));
    }
}
