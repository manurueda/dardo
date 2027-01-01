//! What Dardo's voice comes out of. When that is another device in the middle, its voice goes on there, and
//! the microphone has to learn how it sounds. But when headphones go off, macOS would say the rest of it to
//! the whole room.

#[cfg(target_os = "macos")]
mod this_mac;

#[cfg(target_os = "macos")]
pub use this_mac::Headphones;

/// What Core Audio says of a device for sound out. Its codes have four letters.
#[derive(Debug, Clone, Default)]
struct Device {
    name: String,
    /// How it is connected.
    wire: [u8; 4],
    /// Which of its parts sounds.
    part: [u8; 4],
    /// What it takes itself for.
    kind: [u8; 4],
}

impl Device {
    /// Whatever the others do not hear for sure: nothing tells a box without a cable from headphones, and
    /// it is better to say too little than too much.
    fn may_be_headphones(&self) -> bool {
        match &self.wire {
            // The socket of a Mac is a device of its own, or a part of the only one.
            b"bltn" => self.part == *b"hdpn" || self.kind == *b"hdph",
            b"hdmi" | b"dprt" | b"airp" => false,
            // Those of a display hang on such a cable, too, and headsets take themselves for loudspeakers.
            b"usb " => !self.name.contains("Display"),
            _ => true,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_what_the_others_surely_hear_is_no_headphones() {
        for (name, wire, part, kind, is) in [
            ("MacBook Pro Speakers", b"bltn", b"ispk", b"spkr", false),
            ("External Headphones", b"bltn", b"hdpn", b"hdph", true),
            ("External Headphones", b"bltn", b"hdpn", &[0; 4], true),
            ("External Headphones", b"bltn", &[0; 4], b"hdph", true),
            ("Mac mini Speakers", b"bltn", &[0; 4], &[0; 4], false),
            ("A television", b"hdmi", &[0; 4], b"hdmi", false),
            ("A display", b"dprt", &[0; 4], b"dprt", false),
            ("The kitchen", b"airp", &[0; 4], &[0; 4], false),
            ("Studio Display Speakers", b"usb ", &[0; 4], b"spkr", false),
            ("LG UltraFine Display Audio", b"usb ", &[0; 4], &[0; 4], false),
            ("USB Headset", b"usb ", &[0; 4], b"spkr", true),
            ("Earbuds", b"blue", &[0; 4], b"hdph", true),
            ("Earbuds", b"blue", &[0; 4], b"spkr", true),
            ("Of a program", b"virt", &[0; 4], &[0; 4], true),
        ] {
            let device = Device {
                name: name.into(),
                wire: *wire,
                part: *part,
                kind: *kind,
            };
            assert_eq!(device.may_be_headphones(), is, "{device:?}");
        }
    }
}
