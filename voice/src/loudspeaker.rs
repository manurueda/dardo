//! The loudspeaker in use, or the headphones: how long a sound takes to come out, and whether anybody hears it.

use dardo_protocol::media::RATE;
use objc2_core_audio::kAudioDeviceTransportTypeAirPlay;

use crate::core_audio::{AHEAD, DEFAULT_OUTPUT, MUTE, Object, PACE, SAFETY, SYSTEM, TRANSPORT, WAY, volume};

/// Over the network it is sent ahead, whatever the device says.
const AIRPLAY: f64 = 2.0;

pub fn in_use() -> Option<Object> {
    SYSTEM.get(&DEFAULT_OUTPUT).filter(|device| *device != Object(0))
}

/// In samples of ours, as far as the Mac knows: what a television adds it does not.
pub fn way() -> usize {
    let Some(device) = in_use() else { return 0 };
    let pace = device.get(&PACE).filter(|pace| *pace > 0.0).unwrap_or(48_000.0);
    let frames: u32 = [WAY, SAFETY, AHEAD]
        .iter()
        .filter_map(|property| device.get(property))
        .sum();
    let seconds = f64::from(frames) / pace;
    let is_far = device.get(&TRANSPORT) == Some(kAudioDeviceTransportTypeAirPlay);
    (if is_far { seconds.max(AIRPLAY) } else { seconds } * f64::from(RATE)) as usize
}

/// Not while the sound of the Mac is off. One that has no such switch is on.
pub fn is_on() -> bool {
    let Some(device) = in_use() else { return false };
    let is_mute = device.get(&MUTE) == Some(1);
    // Some have one volume, and some one for each side.
    let volumes: Vec<f32> = (0..=2).filter_map(|channel| device.get(&volume(channel))).collect();
    !is_mute && (volumes.is_empty() || volumes.iter().any(|volume| *volume > 0.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sound_takes_a_moment_and_no_minute() {
        println!("{} samples, and it is {}", way(), if is_on() { "on" } else { "off" });
        assert!(way() < 4 * RATE as usize);
    }
}
