//! Whether a sound has the pitch of a voice. Keys, coughs and a door have none.

use dardo_protocol::media::RATE;

/// The pitch is far below the highest tones: a third of the samples is enough.
const EVERY: usize = 3;
const FRAME: usize = 40 * RATE as usize / 1000 / EVERY;
/// So many times 20 ms are a voice.
const ENOUGH: usize = 3;
/// From the voice of a child to the lowest one.
const HIGHEST: usize = RATE as usize / EVERY / 400;
const LOWEST: usize = RATE as usize / EVERY / 70;
/// How much a voice is like itself one period later. Noise is about 0.2.
const ALIKE: f32 = 0.55;

pub fn has_voice(sound: &[f32]) -> bool {
    pitched(sound).iter().filter(|is| **is).count() >= ENOUGH
}

/// For each 20 ms, whether there is a pitch.
fn pitched(sound: &[f32]) -> Vec<bool> {
    let few: Vec<f32> = sound.chunks_exact(EVERY).map(|some| some.iter().sum()).collect();
    few.windows(FRAME + LOWEST).step_by(FRAME / 2).map(repeats).collect()
}

fn repeats(sound: &[f32]) -> bool {
    let first = &sound[..FRAME];
    let loud: f32 = first.iter().map(|sample| sample * sample).sum();
    (HIGHEST..=LOWEST).any(|later| {
        let (mut both, mut then) = (0.0, 0.0);
        for (one, other) in first.iter().zip(&sound[later..]) {
            both += one * other;
            then += other * other;
        }
        both > ALIKE * (loud * then).sqrt() + f32::MIN_POSITIVE
    })
}

#[cfg(test)]
mod tests {
    use std::f32::consts::TAU;

    use super::*;

    #[test]
    fn a_voice_has_a_pitch_and_noise_has_none() {
        let mut noise = crate::ear::testing::Noise::new(3);
        let hiss: Vec<f32> = (0..RATE as usize).map(|_| 0.1 * noise.next()).collect();
        assert_eq!(pitched(&hiss).iter().filter(|is| **is).count(), 0);
        for pitch in [80.0, 120.0, 210.0, 330.0] {
            let voice: Vec<f32> = (0..RATE as usize)
                .map(|at| {
                    let turn = TAU * pitch * at as f32 / RATE as f32;
                    0.02 * noise.next() + (3..9).map(|tone| (turn * tone as f32).sin()).sum::<f32>() / 30.0
                })
                .collect();
            let steps = pitched(&voice);
            assert!(steps.iter().all(|is| *is), "{pitch}: {steps:?}");
        }
    }
}
