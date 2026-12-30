//! What a microphone hears as the brain takes it: 24 kHz, one channel, 40 ms
//! at a time.

use std::f32::consts::TAU;
use std::sync::Arc;
use std::time::Duration;

use dardo_protocol::media::RATE;

use crate::resample::Resampler;

/// 40 ms.
pub const CHUNK: usize = 960;

/// Nobody hears what swings less often than this in a second, and a voice swings more than
/// three times as often.
const DEEPEST: f32 = 20.0;

/// One channel of 16 bits, shared: handing it on is free.
pub type Samples = Arc<[i16]>;

/// Gives the whole ones, as soon as there are any.
#[derive(Default)]
pub struct Chunks {
    resampler: Option<(u32, Resampler)>,
    /// So far from zero is the middle of the sound: a third of the loudest there is, with the
    /// microphones of some laptops. Nobody hears that, but whoever measures how loud it is
    /// takes it for a sound that never ends.
    /// https://github.com/thefreshoffice/omarchy-speaker-calibrator/pull/28
    middle: f32,
    waiting: Vec<i16>,
}

impl Chunks {
    /// `rate`: of `sound`. It changes with the device, in the middle of a
    /// word.
    pub fn feed(&mut self, sound: &[f32], rate: u32) {
        if self.resampler.as_ref().is_none_or(|(from, _)| *from != rate) {
            self.end();
            self.resampler = Some((rate, Resampler::new(rate, RATE)));
        }
        let follows = 1.0 - (-TAU * DEEPEST / rate as f32).exp();
        let around = sound.iter().map(|sample| {
            // One that is no number would stay in the middle for ever.
            let sample = if sample.is_finite() { *sample } else { self.middle };
            self.middle += follows * (sample - self.middle);
            sample - self.middle
        });
        let around: Vec<f32> = around.collect();
        if let Some((_, resampler)) = &mut self.resampler {
            resampler.feed(&around, &mut self.waiting);
        }
    }

    /// For how long the last of it has been here. A busy computer lets it wait.
    pub fn waits(&self) -> Duration {
        Duration::from_secs(1) * self.waiting.len() as u32 / RATE
    }

    /// Nothing more comes: what is left, and its end is shorter than a chunk.
    pub fn finish(mut self) -> Vec<Samples> {
        self.end();
        self.waiting.chunks(CHUNK).map(Samples::from).collect()
    }

    fn end(&mut self) {
        if let Some((_, resampler)) = self.resampler.take() {
            resampler.finish(&mut self.waiting);
        }
    }
}

impl Iterator for Chunks {
    type Item = Samples;

    fn next(&mut self) -> Option<Samples> {
        let chunk = self.waiting.get(..CHUNK)?.into();
        self.waiting.drain(..CHUNK);
        Some(chunk)
    }
}

/// How loud, for the rings around the companion: 1 as loud as it can be, 0
/// from 50 dB below that.
pub fn level(samples: &[i16]) -> f64 {
    let power: f64 = samples
        .iter()
        .map(|&sample| (f64::from(sample) / 32_768.0).powi(2))
        .sum();
    let decibels = 10.0 * (power / samples.len().max(1) as f64).log10();
    ((decibels + 50.0) / 50.0).clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(amplitude: f32, rate: u32, seconds: f64) -> Vec<f32> {
        let count = (f64::from(rate) * seconds) as usize;
        let turn = std::f32::consts::TAU * 440.0 / rate as f32;
        (0..count).map(|at| amplitude * (turn * at as f32).sin()).collect()
    }

    fn lengths(chunks: impl IntoIterator<Item = Samples>) -> Vec<usize> {
        chunks.into_iter().map(|chunk| chunk.len()).collect()
    }

    #[test]
    fn a_chunk_is_ready_every_40_ms() {
        let mut chunks = Chunks::default();
        let mut ready = Vec::new();
        for buffer in tone(0.3, 44_100, 0.2).chunks(1_024) {
            chunks.feed(buffer, 44_100);
            ready.extend(&mut chunks);
        }
        assert!(ready.iter().all(|chunk| chunk.len() == 960 && level(chunk) > 0.5));
        // The fifth is whole when what comes after its last sample is known.
        assert_eq!((ready.len(), lengths(chunks.finish())), (4, vec![960]));
    }

    #[test]
    fn the_end_is_shorter_and_not_lost() {
        let mut chunks = Chunks::default();
        chunks.feed(&tone(0.5, RATE, 2_000.0 / 24_000.0), RATE);
        let ready = lengths(&mut chunks);
        assert_eq!((ready, lengths(chunks.finish())), (vec![960, 960], vec![80]));
        assert!(Chunks::default().finish().is_empty());
    }

    #[test]
    fn another_device_goes_on_where_the_last_one_stopped() {
        let mut chunks = Chunks::default();
        for rate in [48_000, 16_000, 44_100, 48_000] {
            chunks.feed(&tone(0.5, rate, 0.1), rate);
        }
        let all: usize = lengths(&mut chunks).iter().sum();
        let rest: usize = lengths(chunks.finish()).iter().sum();
        assert_eq!(all + rest, 4 * 2_400);
    }

    #[test]
    fn a_quiet_room_is_sound_too() {
        let mut chunks = Chunks::default();
        chunks.feed(&[0.0; 9_600], 48_000);
        let quiet: Vec<_> = chunks.by_ref().chain(Chunks::default()).collect();
        assert_eq!(quiet.len(), 4);
        assert!(quiet.iter().all(|chunk| level(chunk) == 0.0));
    }

    /// It differs from one device to the next.
    #[test]
    fn a_microphone_whose_middle_is_not_zero_gives_the_sound_alone() {
        let mut chunks = Chunks::default();
        let mut heard = |middle: f32, sound: &[f32], rate| {
            let moved: Vec<f32> = sound.iter().map(|sample| middle + sample).collect();
            chunks.feed(&moved, rate);
            level(chunks.by_ref().last().as_deref().unwrap_or_default())
        };
        for (middle, rate) in [(0.35, 48_000), (-0.35, 16_000), (0.02, 192_000), (0.0, 44_100)] {
            assert_eq!(heard(middle, &tone(0.0, rate, 0.4), rate), 0.0, "{middle}");
            let loud = heard(middle, &tone(0.05, rate, 0.4), rate);
            assert!((loud - level(&[1_159; 960])).abs() < 0.001, "{middle}: {loud}");
        }
        assert_eq!(heard(0.0, &[f32::NAN; 4_800], 48_000), 0.0);
        assert!(
            heard(0.0, &tone(0.05, 48_000, 0.4), 48_000) > 0.4,
            "it goes on after what is no number"
        );
    }

    #[test]
    fn a_deep_voice_stays_as_loud_as_it_is() {
        let turn = std::f32::consts::TAU * 80.0 / 48_000.0;
        let deep: Vec<f32> = (0..24_000).map(|at| 0.1 * (turn * at as f32).sin()).collect();
        let mut chunks = Chunks::default();
        chunks.feed(&deep, 48_000);
        let loud = level(chunks.last().as_deref().unwrap_or_default());
        assert!(
            (loud - level(&[2_317; 960])).abs() < 0.01,
            "within half a decibel: {loud}"
        );
    }

    #[test]
    fn the_level_is_how_loud_it_is() {
        let wave = |loud: f64| -> Vec<i16> { (0..960).map(|at| (loud * (f64::from(at) / 3.0).sin()) as i16).collect() };
        assert_eq!(level(&[0; 960]), 0.0);
        assert_eq!(level(&[]), 0.0);
        assert_eq!(level(&wave(16.0)), 0.0, "a hiss is no voice");
        assert!(level(&wave(16_000.0)) > 0.8);
        assert!((level(&[1_843; 960]) - 0.5).abs() < 0.001, "25 dB below the loudest");
        assert_eq!(level(&[i16::MIN; 960]), 1.0);
    }
}
