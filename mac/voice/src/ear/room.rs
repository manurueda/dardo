//! The room while Dardo is silent: how loud its noise is, and whether somebody is talking in it.

use dardo_protocol::media::RATE;

use super::echo::decibels;
use crate::chunks::Samples;

/// As the brain has it, in decibels: a voice is so far above the noise, and no quieter than this.
const ABOVE: f32 = 12.0;
const FAINTEST: f32 = -45.0;
/// Before anything was heard.
pub const UNHEARD: f32 = -60.0;
/// They are talking while they pause for less than this.
const PAUSE: usize = RATE as usize / 2;
/// Whatever goes on for longer is a television, and not somebody who has to finish first.
const LONGEST: usize = 4 * RATE as usize;

pub struct Room {
    noise: f32,
    /// Since when somebody has been talking, and for how long they have paused.
    talking: Option<usize>,
    pause: usize,
    dice: u32,
}

impl Room {
    pub fn new() -> Room {
        Room {
            noise: UNHEARD,
            talking: None,
            pause: 0,
            dice: 1,
        }
    }

    /// Whether somebody is talking, whom Dardo has to let finish.
    pub fn hears(&mut self, samples: &[i16]) -> bool {
        let sound: Vec<f32> = samples.iter().map(|sample| f32::from(*sample) / 32_768.0).collect();
        if self.is_loud(&sound) {
            self.pause = 0;
        } else {
            self.noise = 0.95 * self.noise + 0.05 * level(&sound);
            self.pause += samples.len();
        }
        self.talking = match self.talking {
            _ if self.pause >= PAUSE => None,
            None if self.pause > 0 => None,
            since => Some(since.unwrap_or(0) + samples.len()),
        };
        self.talking.is_some_and(|since| since < LONGEST)
    }

    /// Whether the brain would take it for a voice, whatever it is.
    pub fn is_loud(&self, sound: &[f32]) -> bool {
        level(sound) > FAINTEST.max(self.noise + ABOVE)
    }

    /// Whether the last of it was a voice.
    pub fn is_voice(&self) -> bool {
        self.pause == 0
    }

    /// As loud as the room, and nothing else.
    pub fn noise(&mut self, length: usize) -> Samples {
        let loud = 32_768.0 * 3.0_f32.sqrt() * 10.0_f32.powf(self.noise / 20.0);
        (0..length)
            .map(|_| {
                self.dice ^= self.dice << 13;
                self.dice ^= self.dice >> 17;
                self.dice ^= self.dice << 5;
                (loud * (self.dice as f32 / u32::MAX as f32 * 2.0 - 1.0)) as i16
            })
            .collect()
    }
}

fn level(sound: &[f32]) -> f32 {
    decibels(sound.iter().map(|sample| sample * sample).sum::<f32>() / sound.len().max(1) as f32)
}
