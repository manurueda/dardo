//! Which channel of a device is heard: the first one that was about as loud as any other
//! lately. Some devices have their only microphone at the second input, such as the
//! Scarlett Solo. And never a mix: of the two microphones of some laptops one gives its
//! sound upside down, and both together are silence.

use super::Format;

/// About as loud is a tenth of the power. Two microphones that hear the same differ by
/// less, and a voice is far more than what an input gives that nobody uses.
const LESS: f64 = 0.1;

/// What was heard counts half after so many samples, which is less than a second.
/// Something may have been plugged in, with a bang.
const FADES: f64 = 12_000.0;

#[derive(Default)]
pub struct Channels {
    /// How loud each of them was at most.
    lately: Vec<f64>,
}

impl Channels {
    /// The one that is heard, of the next piece of `sound`.
    pub fn heard(&mut self, sound: &[u8], format: Format) -> impl Iterator<Item = f32> {
        let fades = 0.5f64.powf((sound.len() / format.frame) as f64 / FADES);
        self.lately.resize(format.frame / format.sample, 0.0);
        for (channel, lately) in self.lately.iter_mut().enumerate() {
            *lately = power(format.channel(sound, channel)).max(fades * *lately);
        }
        let most = self.lately.iter().copied().fold(0.0, f64::max);
        let heard = self.lately.iter().position(|lately| *lately >= LESS * most);
        format.channel(sound, heard.unwrap_or_default())
    }
}

/// How much it moves. What only stands beside zero is no sound.
fn power(sound: impl Iterator<Item = f32>) -> f64 {
    let sum = |(count, sum, squares), sample| (count + 1.0, sum + sample, squares + sample * sample);
    let (count, sum, squares) = sound.map(f64::from).fold((0.0, 0.0, 0.0), sum);
    let count = f64::max(count, 1.0);
    squares / count - (sum / count).powi(2)
}

#[cfg(test)]
mod tests {
    use std::f32::consts::TAU;

    use super::*;

    const RATE: usize = 48_000;
    /// As much as a device gives at once.
    const PIECE: usize = RATE / 100;

    /// So loud, of this moment. Another one for each `hertz`.
    fn tone(loud: f32, hertz: f32, at: usize) -> f32 {
        loud * (TAU * hertz * at as f32 / RATE as f32).sin()
    }

    /// What is heard of a device with these channels in so many seconds.
    fn heard<const N: usize>(seconds: usize, sound: impl Fn(usize) -> [f32; N]) -> Vec<f32> {
        let format = Format::new(3, 32, 4 * N as u16).unwrap();
        let mut channels = Channels::default();
        let all: Vec<usize> = (0..seconds * RATE).collect();
        let pieces = all.chunks(PIECE).flat_map(|piece| {
            let piece: Vec<u8> = piece
                .iter()
                .flat_map(|at| sound(*at))
                .flat_map(f32::to_le_bytes)
                .collect();
            channels.heard(&piece, format).collect::<Vec<_>>()
        });
        pieces.collect()
    }

    fn voice(at: usize) -> f32 {
        // It comes and goes four times a second.
        tone(0.1, 200.0, at) * tone(1.0, 2.0, at).abs()
    }

    /// The hiss of an input that nobody uses is there all the time.
    #[test]
    fn a_microphone_is_heard_at_whatever_input_it_is() {
        let said: Vec<f32> = (0..2 * RATE).map(voice).collect();
        for input in 0..4 {
            let sound = |at| {
                let mut all = [tone(0.001, 5_000.0, at); 4];
                all[input] = voice(at);
                all
            };
            assert!(heard(2, sound)[PIECE..] == said[PIECE..], "{input}");
        }
        assert!(heard(2, |at| [voice(at)]) == said);
    }

    #[test]
    fn of_two_that_are_upside_down_to_each_other_one_is_heard() {
        let said: Vec<f32> = (0..2 * RATE).map(voice).collect();
        assert!(heard(2, |at| [voice(at), -voice(at)]) == said);
        // The second one is a little nearer to them, and to the fan.
        let sound = |at| [voice(at), -1.5 * voice(at) + tone(0.01, 90.0, at)];
        assert!(heard(2, sound)[RATE..] == said[RATE..]);
    }

    /// For a moment, and not until it is closed.
    #[test]
    fn what_bangs_or_stands_beside_zero_hides_nobody() {
        let bang = |at| if at < PIECE { tone(1.0, 1_000.0, at) } else { 0.0 };
        let all = heard(4, |at| [0.3 + bang(at), voice(at)]);
        let said: Vec<f32> = (0..4 * RATE).map(voice).collect();
        assert!(all[3 * RATE..] == said[3 * RATE..]);
    }
}
