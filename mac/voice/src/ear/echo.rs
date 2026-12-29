//! What a microphone hears besides a voice that is known. Dardo's own goes out through a loudspeaker into a room, and
//! comes back late, with other colours and many times over. Whatever its last moments do not explain is somebody else.

use std::f32::consts::PI;
use std::ops::Range;
use std::sync::Arc;

use dardo_protocol::media::RATE;
use realfft::num_complex::{Complex32, Complex64};
use realfft::{ComplexToReal, RealFftPlanner, RealToComplex};

/// Sound is looked at in pieces of 32 ms, a new one every 8.
pub const PIECE: usize = 768;
pub const HOP: usize = 192;
/// So many moments of its own voice are in the air at once: 128 ms of a room.
const TAPS: usize = 16;
/// The first of them comes so much before the loudest.
pub const EARLY: usize = 3 * HOP;
/// What `others` needs of its own voice from before the sound it looks at.
pub const LEAD: usize = (TAPS - 1) * HOP;
/// All that a voice has, and what is enough to know that there is one: 300 to 4000 Hz.
pub const ALL: Range<usize> = 1..PIECE / 2 + 1;
pub const SPEECH: Range<usize> = 10..128;
/// A loudspeaker bends the sound, and somebody may speak over it: what is explained worst counts least, and all is
/// explained again.
const ROUNDS: usize = 3;
/// Only this much of the sound says how late it is: a small loudspeaker has no lower tones.
const LOWEST: f32 = 300.0;
/// The lateness is measured in steps of so many samples.
const STEP: usize = 4;

/// The same tones moment by moment: first all moments of one tone, then those of the next.
pub struct Tones {
    is: Range<usize>,
    moments: usize,
    cells: Vec<Complex32>,
}

impl Tones {
    /// How loud those of `these` are in each moment, in decibels of the loudest sound that there can be.
    pub fn levels(&self, these: Range<usize>) -> Vec<f32> {
        let mut power = vec![0.0; self.moments];
        let rows = self.cells.chunks_exact(self.moments.max(1));
        for (_, tone) in self.is.clone().zip(rows).filter(|(tone, _)| these.contains(tone)) {
            for (power, cell) in power.iter_mut().zip(tone) {
                *power += cell.norm_sqr();
            }
        }
        power
            .iter()
            .map(|power| decibels(4.0 * power / (PIECE * PIECE) as f32))
            .collect()
    }
}

pub struct Echo {
    window: Vec<f32>,
    forward: Arc<dyn RealToComplex<f32>>,
    back: Arc<dyn ComplexToReal<f32>>,
    planner: RealFftPlanner<f32>,
}

impl Echo {
    pub fn new() -> Echo {
        let mut planner = RealFftPlanner::new();
        Echo {
            window: (0..PIECE).map(|at| (PI * at as f32 / PIECE as f32).sin()).collect(),
            forward: planner.plan_fft_forward(PIECE),
            back: planner.plan_fft_inverse(PIECE),
            planner,
        }
    }

    pub fn tones(&self, sound: &[f32], is: Range<usize>) -> Tones {
        let moments = (sound.len() + HOP).saturating_sub(PIECE) / HOP;
        let mut cells = vec![Complex32::ZERO; is.len() * moments];
        let mut piece = self.forward.make_input_vec();
        let mut row = self.forward.make_output_vec();
        let mut scratch = self.forward.make_scratch_vec();
        for (moment, sound) in sound.windows(PIECE).step_by(HOP).enumerate() {
            for ((slot, sample), weight) in piece.iter_mut().zip(sound).zip(&self.window) {
                *slot = sample * weight;
            }
            // The buffers were made for it.
            let _ = self.forward.process_with_scratch(&mut piece, &mut row, &mut scratch);
            for (tone, cell) in row[is.clone()].iter().enumerate() {
                cells[tone * moments + moment] = *cell;
            }
        }
        Tones { is, moments, cells }
    }

    /// The sound of them, `length` samples.
    pub fn sound(&self, tones: &Tones, length: usize) -> Vec<f32> {
        let (mut sound, mut weights) = (vec![0.0; length], vec![0.0; length]);
        let mut row = self.back.make_input_vec();
        let mut piece = self.back.make_output_vec();
        let mut scratch = self.back.make_scratch_vec();
        for moment in 0..tones.moments {
            row.fill(Complex32::ZERO);
            for (tone, cell) in tones.is.clone().enumerate() {
                row[cell] = tones.cells[tone * tones.moments + moment];
            }
            // Neither has a phase.
            row[0].im = 0.0;
            row[PIECE / 2].im = 0.0;
            let _ = self.back.process_with_scratch(&mut row, &mut piece, &mut scratch);
            let at = moment * HOP;
            for (((sound, all), sample), weight) in sound[at..]
                .iter_mut()
                .zip(&mut weights[at..])
                .zip(&piece)
                .zip(&self.window)
            {
                *sound += sample * weight / PIECE as f32;
                *all += weight * weight;
            }
        }
        for (sample, weight) in sound.iter_mut().zip(weights) {
            *sample /= f32::max(weight, 0.01);
        }
        sound
    }

    /// Of what was heard, the part that its own voice does not explain, and the part that it does.
    ///
    /// `own`: as it would be heard at the same time as `heard` if the way took no time, and from [`LEAD`] samples before.
    /// `alone`: so many moments of it are likely to be its own voice alone. They say how it sounds here.
    pub fn others(&self, own: &[f32], heard: &[f32], is: Range<usize>, alone: usize) -> (Tones, Tones) {
        let heard = self.tones(heard, is.clone());
        let own = self.tones(own, is.clone());
        let moments = heard.moments;
        let (mut others, mut known) = (
            Vec::with_capacity(heard.cells.len()),
            Vec::with_capacity(heard.cells.len()),
        );
        if own.moments >= moments + TAPS - 1 {
            for (own, heard) in own
                .cells
                .chunks_exact(own.moments.max(1))
                .zip(heard.cells.chunks_exact(moments.max(1)))
            {
                let rest = unexplained(own, heard, alone.min(moments));
                known.extend(heard.iter().zip(&rest).map(|(all, rest)| all - rest));
                others.extend(rest);
            }
        }
        let tones = |cells| Tones {
            is: is.clone(),
            moments,
            cells,
        };
        (tones(others), tones(known))
    }

    /// How many samples later than in `own` the same voice comes in `heard`, and how surely it is the same one: how far
    /// that moment stands out among all. `own` begins `most` samples before `heard`.
    pub fn lateness(&mut self, own: &[f32], heard: &[f32], most: usize) -> (usize, f32) {
        let length = own.len().next_power_of_two();
        let forward = self.planner.plan_fft_forward(length);
        let back = self.planner.plan_fft_inverse(length / STEP);
        let spectrum = |sound: &[f32]| {
            let (mut padded, mut row) = (forward.make_input_vec(), forward.make_output_vec());
            padded[..sound.len()].copy_from_slice(sound);
            let _ = forward.process(&mut padded, &mut row);
            row
        };
        let (own, heard) = (spectrum(own), spectrum(heard));
        let mut both = back.make_input_vec();
        let lowest = (LOWEST / RATE as f32 * length as f32) as usize;
        for ((both, own), heard) in both.iter_mut().zip(&own).zip(&heard).skip(lowest) {
            // Each tone says when, and none how loud.
            let turn = own * heard.conj();
            *both = turn / (turn.norm() + f32::MIN_POSITIVE);
        }
        if let Some(last) = both.last_mut() {
            *last = Complex32::ZERO;
        }
        let mut alike = back.make_output_vec();
        let _ = back.process(&mut both, &mut alike);
        let alike = &alike[..(most / STEP + 1).min(alike.len())];
        let mean = (alike.iter().map(|is| is * is).sum::<f32>() / alike.len() as f32).sqrt();
        let best = alike
            .iter()
            .enumerate()
            .max_by(|(_, one), (_, other)| one.abs().total_cmp(&other.abs()));
        let (at, peak) = best.map_or((0, 0.0), |(at, peak)| (at, peak.abs()));
        (most.saturating_sub(at * STEP), peak / (mean + f32::MIN_POSITIVE))
    }
}

/// One tone: what is left of `heard` without the best mixture of the last moments of `own`, which the first `alone` of
/// them say.
fn unexplained(own: &[Complex32], heard: &[Complex32], alone: usize) -> Vec<Complex32> {
    let (re, im): (Vec<f32>, Vec<f32>) = own.iter().map(|cell| (cell.re, cell.im)).unzip();
    let moments = || re.windows(TAPS).zip(im.windows(TAPS)).zip(heard);
    let mut rest = heard.to_vec();
    let mut weights = vec![1.0; alone];
    for _ in 0..ROUNDS {
        let (mut both_re, mut both_im) = ([[0.0; TAPS]; TAPS], [[0.0; TAPS]; TAPS]);
        let (mut with_re, mut with_im) = ([0.0; TAPS], [0.0; TAPS]);
        for (((re, im), heard), weight) in moments().zip(&weights) {
            for tap in 0..TAPS {
                let (a, b) = (weight * re[tap], weight * im[tap]);
                for (((both_re, both_im), re), im) in both_re[tap].iter_mut().zip(&mut both_im[tap]).zip(re).zip(im) {
                    *both_re += a * re + b * im;
                    *both_im += a * im - b * re;
                }
                with_re[tap] += a * heard.re + b * heard.im;
                with_im[tap] += a * heard.im - b * heard.re;
            }
        }
        let number = |re: f32, im: f32| Complex64::new(f64::from(re), f64::from(im));
        let mut both: [[_; TAPS]; TAPS] =
            std::array::from_fn(|row| std::array::from_fn(|column| number(both_re[row][column], both_im[row][column])));
        let loud = (0..TAPS).map(|tap| both[tap][tap].re).sum::<f64>() / TAPS as f64;
        for (tap, row) in both.iter_mut().enumerate() {
            row[tap] += 1e-6 + 1e-3 * loud;
        }
        let mix = solve(both, std::array::from_fn(|tap| number(with_re[tap], with_im[tap])));
        let mix = mix.map(|part| (part.re as f32, part.im as f32));
        for (((re, im), heard), rest) in moments().zip(&mut rest) {
            let (mut sum_re, mut sum_im) = (0.0, 0.0);
            for (((a, b), re), im) in mix.iter().zip(re).zip(im) {
                sum_re += a * re - b * im;
                sum_im += a * im + b * re;
            }
            *rest = heard - Complex32::new(sum_re, sum_im);
        }
        let mean = rest[..alone].iter().map(Complex32::norm_sqr).sum::<f32>() / alone as f32;
        for (weight, rest) in weights.iter_mut().zip(&rest) {
            *weight = 1.0 / (rest.norm_sqr() + 0.1 * mean + f32::MIN_POSITIVE);
        }
        let all = weights.iter().sum::<f32>() / weights.len() as f32;
        weights.iter_mut().for_each(|weight| *weight /= all);
    }
    rest
}

/// `x` where `a * x = b`. `a` is the same mirrored and conjugated, and positive: no row has to change places.
fn solve(mut a: [[Complex64; TAPS]; TAPS], mut b: [Complex64; TAPS]) -> [Complex64; TAPS] {
    for at in 0..TAPS {
        let (row, right) = (a[at], b[at]);
        for below in at + 1..TAPS {
            let part = a[below][at] / row[at];
            for (cell, above) in a[below].iter_mut().zip(row).skip(at) {
                *cell -= part * above;
            }
            b[below] -= part * right;
        }
    }
    for at in (0..TAPS).rev() {
        let known: Complex64 = (at + 1..TAPS).map(|after| a[at][after] * b[after]).sum();
        b[at] = (b[at] - known) / a[at][at];
    }
    b
}

pub fn decibels(power: f32) -> f32 {
    10.0 * (power + 1e-12).log10()
}
