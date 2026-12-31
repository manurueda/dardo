//! The microphones of this computer: on a Mac through Core Audio.
//! On Windows through WASAPI, and on Linux through PipeWire.

#[cfg(any(not(target_os = "macos"), test))]
mod channels;
#[cfg(any(target_os = "linux", test))]
pub mod graph;
#[cfg(not(any(target_os = "macos", windows, all(target_os = "linux", feature = "pipewire"))))]
mod none;
#[cfg(all(target_os = "linux", feature = "pipewire"))]
pub mod remote;
#[cfg(all(target_os = "linux", feature = "pipewire"))]
mod this_linux;
#[cfg(target_os = "macos")]
mod this_mac;
#[cfg(windows)]
mod this_windows;

#[cfg(not(any(target_os = "macos", windows, all(target_os = "linux", feature = "pipewire"))))]
pub use none::{NoSound as Here, is_there};
#[cfg(all(target_os = "linux", feature = "pipewire"))]
pub use this_linux::{PipeWire as Here, is_there};
#[cfg(target_os = "macos")]
pub use this_mac::{CoreAudio, inputs};
#[cfg(windows)]
pub use this_windows::{Com, Wasapi as Here, is_there};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Input {
    /// Stays the same when it was unplugged, and after a restart.
    pub id: String,
    pub name: String,
    /// The lid is closed over it, and nobody is heard through it.
    pub is_shut: bool,
}

/// macOS makes two devices of a headset, and names them after its address.
fn speaker_of(microphone: &str) -> Option<String> {
    Some(format!("{}:output", microphone.strip_suffix(":input")?))
}

/// Never a mix: a microphone may have channels that say nothing of where they
/// are, and Core Audio mixes those to silence.
fn first_channel(samples: &[f32], channels: usize) -> impl Iterator<Item = f32> {
    samples.iter().copied().step_by(channels.max(1))
}

/// How the sound of a device is written. On Windows it is not always `f32`, as on a Mac.
#[cfg(any(not(target_os = "macos"), test))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Format {
    is_float: bool,
    /// Of one sample, and of one from each channel.
    sample: usize,
    frame: usize,
}

#[cfg(any(not(target_os = "macos"), test))]
impl Format {
    /// `kind`: 1 is whole numbers and 3 is floats, as Windows counts them. `None`: it is
    /// something else, and nobody reads that here.
    fn new(kind: u32, bits: u16, frame: u16) -> Option<Format> {
        let is_known = matches!((kind, bits), (1, 16 | 24 | 32) | (3, 32));
        let (sample, frame) = (usize::from(bits / 8), usize::from(frame));
        (is_known && frame >= sample).then_some(Format {
            is_float: kind == 3,
            sample,
            frame,
        })
    }

    fn channel(self, sound: &[u8], channel: usize) -> impl Iterator<Item = f32> {
        let of_it = channel * self.sample..(channel + 1) * self.sample;
        sound
            .chunks_exact(self.frame)
            .map(move |frame| self.read(&frame[of_it.clone()]))
    }

    /// The bytes of a short number are the high ones of a long number, so one rule is
    /// enough for all of them. Windows fills a number that has bits to spare like that, too.
    fn read(self, sample: &[u8]) -> f32 {
        let mut bytes = [0; 4];
        bytes[4 - sample.len()..].copy_from_slice(sample);
        match self.is_float {
            true => f32::from_le_bytes(bytes),
            false => i32::from_le_bytes(bytes) as f32 / -(i32::MIN as f32),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chunks::{Chunks, level};

    /// Of many channels, as a device gives them: one sample of each in turn.
    fn sound(channels: usize, heard: usize) -> Vec<f32> {
        let sample = |at: usize| match at % channels == heard {
            true => 0.25 * (std::f32::consts::TAU * 440.0 / 48_000.0 * (at / channels) as f32).sin(),
            false => 0.0,
        };
        (0..4_800 * channels).map(sample).collect()
    }

    fn heard(channels: usize, heard: usize) -> Vec<f64> {
        let mut chunks = Chunks::default();
        let first: Vec<_> = first_channel(&sound(channels, heard), channels).collect();
        chunks.feed(&first, 48_000);
        chunks.finish().iter().map(|chunk| level(chunk)).collect()
    }

    #[test]
    fn the_first_channel_is_heard_whatever_the_others_are() {
        for channels in [1, 2, 3, 9] {
            let levels = heard(channels, 0);
            assert_eq!(levels.len(), 3);
            assert!(
                levels.iter().all(|level| *level > 0.6),
                "{channels} channels: {levels:?}"
            );
        }
        for channels in [2, 3, 9] {
            assert_eq!(heard(channels, 1), [0.0; 3], "{channels} channels");
        }
    }

    /// As a device of Windows writes it.
    fn written(sound: &[f32], kind: u32, bits: u16) -> Vec<u8> {
        let write = |sample: &f32| match kind {
            3 => sample.to_le_bytes(),
            _ => ((f64::from(*sample) * 2f64.powi(31)) as i32).to_le_bytes(),
        };
        let short = 4 - usize::from(bits / 8);
        sound
            .iter()
            .flat_map(|sample| write(sample)[short..].to_vec())
            .collect()
    }

    #[test]
    fn the_same_sound_is_heard_in_every_format_of_windows() {
        for (kind, bits) in [(1, 16), (1, 24), (1, 32), (3, 32)] {
            for (channels, channel) in [(1, 0), (2, 0), (2, 1), (4, 0), (4, 3)] {
                let mut sound = sound(channels, channel);
                // As loud as it gets, in both directions.
                (sound[channel], sound[channels + channel]) = (-1.0, 0.999);
                let format = Format::new(kind, bits, channels as u16 * bits / 8).unwrap();
                let heard: Vec<_> = format.channel(&written(&sound, kind, bits), channel).collect();
                let said: Vec<_> = first_channel(&sound[channel..], channels).collect();
                assert_eq!(heard.len(), said.len());
                let is_close = |(heard, said): (&f32, &f32)| (heard - said).abs() < 1e-4;
                assert!(
                    heard.iter().zip(&said).all(is_close),
                    "{kind}, {bits} bits, {channel} of {channels} channels"
                );
            }
        }
    }

    #[test]
    fn what_nobody_reads_is_no_format() {
        // The one of old telephones, 8 bits, a float that is twice as long, and no channel.
        for (kind, bits, frame) in [(6, 8, 1), (1, 8, 2), (3, 64, 16), (1, 16, 0)] {
            assert_eq!(Format::new(kind, bits, frame), None, "{kind}, {bits} bits");
        }
    }

    #[test]
    fn the_speaker_of_a_headset_is_told_by_its_address() {
        let speaker = speaker_of("00-11-22-33-44-55:input");
        assert_eq!(speaker.as_deref(), Some("00-11-22-33-44-55:output"));
        assert_eq!(speaker_of("BuiltInMicrophoneDevice"), None);
    }
}
