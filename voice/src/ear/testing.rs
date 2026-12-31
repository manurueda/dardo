//! A room to try the ear in. Dardo's voice goes out through a loudspeaker and comes back late and with its echoes,
//! somebody may talk, and the microphone hears it all.

use std::f32::consts::{PI, TAU};
use std::sync::Arc;
use std::time::Instant;

use dardo_protocol::media::RATE;

use super::echo::decibels;
use super::{Ear, Goes};
use crate::chunks::CHUNK;
use crate::mouth::Mouth;

pub struct Noise(u32);

impl Noise {
    pub fn new(seed: u32) -> Noise {
        Noise(seed.wrapping_mul(2_654_435_761) | 1)
    }

    /// Between -1 and 1.
    pub fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0 as f32 / u32::MAX as f32 * 2.0 - 1.0
    }

    fn within(&mut self, from: f32, to: f32) -> f32 {
        from + (self.next() + 1.0) / 2.0 * (to - from)
    }
}

pub fn samples(seconds: f32) -> usize {
    (seconds * RATE as f32) as usize
}

/// Somebody who says nothing in particular: syllables of a hiss and a vowel, some of them after a pause.
pub fn voice(pitch: f32, seconds: f32, seed: u32) -> Vec<f32> {
    const VOWELS: [[f32; 3]; 5] = [
        [780.0, 1300.0, 2500.0],
        [480.0, 1900.0, 2600.0],
        [310.0, 2250.0, 3000.0],
        [500.0, 950.0, 2500.0],
        [340.0, 800.0, 2400.0],
    ];
    let (mut noise, mut sound) = (Noise::new(seed), Vec::new());
    let (mut turn, mut ring) = (0.0_f32, [[0.0_f32; 2]; 3]);
    while sound.len() < samples(seconds) {
        let vowel = VOWELS[(noise.within(0.0, 4.99)) as usize];
        let (hiss, tone) = (samples(noise.within(0.02, 0.07)), samples(noise.within(0.1, 0.22)));
        let (from, to) = (pitch * noise.within(0.85, 1.2), pitch * noise.within(0.8, 1.15));
        for at in 0..hiss + tone {
            let along = (at as f32 - hiss as f32) / tone as f32;
            let push = if along < 0.0 {
                0.15 * noise.next()
            } else {
                turn = (turn + (from + (to - from) * along) / RATE as f32).fract();
                (0.5 - turn) * (PI * along).sin().max(0.0).sqrt() + 0.02 * noise.next()
            };
            let mut sum = 0.0;
            for (([one, two], formant), wide) in ring.iter_mut().zip(vowel).zip([90.0, 120.0, 180.0]) {
                let fade = (-PI * wide / RATE as f32).exp();
                let next =
                    push * (1.0 - fade) + 2.0 * fade * (TAU * formant / RATE as f32).cos() * *one - fade * fade * *two;
                (*two, *one) = (*one, next);
                sum += next;
            }
            sound.push(sum);
        }
        if noise.next() > 0.6 {
            sound.extend(vec![0.0; samples(noise.within(0.05, 0.25))]);
        }
    }
    sound.truncate(samples(seconds));
    let peak = sound.iter().fold(0.0_f32, |peak, sample| peak.max(sample.abs()));
    sound.iter().map(|sample| 0.5 * sample / peak).collect()
}

/// How loud a voice is while it sounds, in decibels.
pub fn loudness(sound: &[f32]) -> f32 {
    let mut powers: Vec<f32> = sound
        .chunks(480)
        .map(|some| some.iter().map(|sample| sample * sample).sum::<f32>() / 480.0)
        .collect();
    let most = powers.iter().fold(0.0_f32, |most, power| most.max(*power));
    powers.retain(|power| *power > 1e-3 * most);
    decibels(powers.iter().sum::<f32>() / powers.len().max(1) as f32)
}

pub fn louder(sound: &[f32], by: f32) -> Vec<f32> {
    sound.iter().map(|sample| sample * 10.0_f32.powf(by / 20.0)).collect()
}

/// The way through a room: at once, by its walls, and then a thousand times.
pub fn walls(echoes: f32, much: f32, noise: &mut Noise) -> Vec<f32> {
    let length = samples(echoes.clamp(0.1, 1.2));
    let mut way: Vec<f32> = (0..length)
        .map(|at| noise.next() * (-6.9 * at as f32 / RATE as f32 / echoes).exp())
        .collect();
    way.iter_mut().take(samples(0.004)).for_each(|sample| *sample *= 0.2);
    let all = way.iter().map(|sample| sample * sample).sum::<f32>().sqrt();
    way.iter_mut().for_each(|sample| *sample *= much / all);
    way[samples(0.0015)] += 1.0;
    for (at, much) in [(0.0031, 0.35), (0.0057, 0.3), (0.0094, 0.22), (0.014, 0.18)] {
        way[samples(at)] += much * noise.next().signum();
    }
    way
}

fn add(sound: &mut Vec<f32>, at: usize, part: &[f32]) {
    if sound.len() < at + part.len() {
        sound.resize(at + part.len(), 0.0);
    }
    sound[at..]
        .iter_mut()
        .zip(part)
        .for_each(|(sample, more)| *sample += more);
}

fn through(way: &[f32], sound: &[f32], at: usize, into: &mut Vec<f32>) {
    if into.len() < at + sound.len() + way.len() {
        into.resize(at + sound.len() + way.len(), 0.0);
    }
    for (at, sample) in (at..).zip(sound).filter(|(_, sample)| **sample != 0.0) {
        into[at..]
            .iter_mut()
            .zip(way)
            .for_each(|(into, way)| *into += sample * way);
    }
}

/// So long after it began it comes out of something else, in seconds.
#[derive(Clone, Copy)]
pub struct Moves {
    pub after: f32,
    /// And so much later the player knows that.
    pub known: f32,
    /// How late and how loud it was until then. `None`: they had headphones, and hear no more of it.
    pub before: Option<(f32, f32)>,
}

#[derive(Clone)]
pub struct Scene<'a> {
    pub own: &'a [f32],
    /// How loud it is in the microphone, in decibels. And how late, in seconds.
    pub loud: f32,
    pub late: f32,
    /// What the speaker says of that.
    pub way: f32,
    /// From 0, a loudspeaker that changes nothing, to 1, one that is turned up too far.
    pub bends: f32,
    /// In how many seconds the room falls silent.
    pub echoes: f32,
    /// Somebody speaks, and since when it did. So loud.
    pub theirs: Option<(&'a [f32], f32)>,
    pub their_loud: f32,
    pub noise: f32,
    /// Something else that sounds, from the start.
    pub besides: &'a [f32],
    /// It comes out of something else in the middle.
    pub moves: Option<Moves>,
    /// The microphone opens so long after it began to speak.
    pub opens: Option<f32>,
    /// So many pieces come at once, and late: the computer has other things to do.
    pub busy: usize,
    pub seed: u32,
}

impl<'a> Scene<'a> {
    pub fn new(own: &'a [f32]) -> Scene<'a> {
        Scene {
            own,
            loud: -22.0,
            late: 0.045,
            way: 0.02,
            bends: 0.3,
            echoes: 0.35,
            theirs: None,
            their_loud: -28.0,
            noise: -62.0,
            besides: &[],
            moves: None,
            opens: None,
            busy: 1,
            seed: 7,
        }
    }
}

/// What came of it. Times are in seconds since Dardo began to speak.
#[derive(Default)]
pub struct Outcome {
    /// The loudest that its own voice was in any sound that was given as it came.
    pub leaks: f32,
    /// How often it held its breath, and when it was silent for good.
    pub breaths: usize,
    pub silent: Option<f32>,
    /// What they said over it, or nothing, and when that was given.
    pub over: Option<(Vec<f32>, f32)>,
    /// All that was given after that phrase began.
    pub still: Vec<f32>,
    /// All that was given as nobody's, or after it had finished.
    pub given: Vec<f32>,
    /// How much of its voice was played.
    pub said: usize,
    /// The same moments of `given`, as they said them.
    pub steps: Vec<(f32, &'static str)>,
}

pub fn play(scene: &Scene) -> Outcome {
    let mouth = Arc::new(Mouth::with_room(scene.own.len().max(1)));
    mouth.opens();
    mouth.takes(samples(scene.way));
    mouth.next.write(scene.own.iter().copied());
    let mut noise = Noise::new(scene.seed);
    let way = walls(scene.echoes, 0.5, &mut noise);
    let their_way = walls(scene.echoes, 0.35, &mut noise);
    let strength = decibels(way.iter().map(|sample| sample * sample).sum());
    let gain = 10.0_f32.powf((scene.loud - loudness(scene.own) - strength) / 20.0);
    let peak = scene.own.iter().fold(1e-6_f32, |peak, sample| peak.max(sample.abs()));
    let lead = samples(0.96);
    let mut others = vec![0.0; lead];
    if let Some((theirs, at)) = scene.theirs {
        let mut heard = Vec::new();
        through(&their_way, theirs, 0, &mut heard);
        add(
            &mut others,
            (lead as f32 + at * RATE as f32) as usize,
            &louder(&heard, scene.their_loud - loudness(&heard)),
        );
    }
    add(&mut others, 0, scene.besides);
    let opens = scene.opens.map_or(0, |at| lead + samples(at));
    let length = others
        .len()
        .max(lead + scene.own.len() + samples(scene.late + 1.5))
        .next_multiple_of(CHUNK);
    let (mut own, mut env, mut outcome) = (
        Vec::new(),
        0.0_f32,
        Outcome {
            leaks: -120.0,
            ..Outcome::default()
        },
    );
    let mut ear = None;
    let mut was_held = false;
    let mut now = Instant::now();
    let mut waiting = Vec::new();
    for at in (0..length).step_by(CHUNK) {
        if let Some(moves) = &scene.moves
            && (at..at + CHUNK).contains(&(lead + samples(moves.after + moves.known)))
        {
            mouth.moves();
            if moves.before.is_none() {
                mouth.forget();
            }
        }
        let mut out = [0.0; CHUNK];
        if at >= lead {
            for slice in out.chunks_mut(CHUNK / 4) {
                mouth.say(slice, now);
            }
        }
        outcome.said += out.iter().filter(|sample| **sample != 0.0).count();
        // A small loudspeaker presses the loud parts together, and then they bend.
        let mut bent: Vec<f32> = out
            .iter()
            .map(|sample| {
                env = sample.abs().max(env * 0.9998);
                let pressed = sample / (env / peak * (1.0 + 2.0 * scene.bends)).max(1.0).sqrt();
                let bend = 0.5 + 2.5 * scene.bends;
                if scene.bends == 0.0 {
                    *sample
                } else {
                    (bend * pressed / peak).tanh() / bend.tanh() * peak
                }
            })
            .collect();
        if let Some(moves) = &scene.moves
            && at < lead + samples(moves.after)
        {
            if let Some((late, loud)) = moves.before {
                let bent = louder(&bent, 20.0 * gain.log10() + loud - scene.loud);
                through(&their_way, &bent, at + samples(late), &mut own);
            }
            bent.fill(0.0);
        }
        through(
            &way,
            &louder(&bent, 20.0 * gain.log10()),
            at + samples(scene.late),
            &mut own,
        );
        own.resize(own.len().max(at + CHUNK), 0.0);
        now += std::time::Duration::from_millis(40);
        if at < opens {
            continue;
        }
        let ear = ear.get_or_insert_with(|| Ear::new(mouth.clone()));
        let floor = 3.0_f32.sqrt() * 10.0_f32.powf(scene.noise / 20.0);
        let heard: Vec<i16> = (at..at + CHUNK)
            .map(|at| own[at] + others.get(at).unwrap_or(&0.0) + floor * noise.next())
            .map(|sample| (sample * 32_768.0) as i16)
            .collect();
        waiting.push((heard, now, at));
        if waiting.len() < scene.busy && at + CHUNK < length {
            continue;
        }
        for (heard, now, at) in waiting.drain(..) {
            let time = (at + CHUNK) as f32 / RATE as f32 - lead as f32 / RATE as f32;
            let goes = ear.turn(heard.into(), now);
            if mouth.is_held() && !was_held {
                outcome.breaths += 1;
                outcome.silent = Some(time);
                outcome.steps.push((time, "held"));
            } else if was_held && !mouth.is_held() {
                outcome.silent = None;
                outcome.steps.push((time, "goes on"));
            }
            was_held = mouth.is_held();
            let floats = |sound: &[i16]| {
                sound
                    .iter()
                    .map(|sample| f32::from(*sample) / 32_768.0)
                    .collect::<Vec<f32>>()
            };
            let raw = match goes {
                Goes::Nothing(_) => 0,
                Goes::On(sound) if outcome.over.is_some() => {
                    outcome.still.extend(floats(&sound));
                    sound.len()
                }
                Goes::On(sound) => {
                    outcome.given.extend(floats(&sound));
                    sound.len()
                }
                Goes::After(sound) => {
                    outcome.steps.push((time, "after"));
                    outcome.given.extend(floats(&sound));
                    sound.len().min(CHUNK)
                }
                Goes::Over(sound) => {
                    outcome
                        .steps
                        .push((time, if sound.is_empty() { "over, nothing" } else { "over" }));
                    outcome.over = Some((floats(&sound), time));
                    0
                }
            };
            for part in own[at + CHUNK - raw..at + CHUNK].chunks(480) {
                let power = part.iter().map(|sample| sample * sample).sum::<f32>() / 480.0;
                outcome.leaks = outcome.leaks.max(decibels(power));
            }
        }
    }
    outcome
}
