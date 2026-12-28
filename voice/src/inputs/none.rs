//! For a system that has no file of its own here, and for a Linux that was built without
//! PipeWire: nobody can be heard, and whoever asks reads why.

use crate::microphone::{Bell, Inputs, Line, Lost};

pub struct NoSound;

pub fn is_there() -> Result<(), Lost> {
    Err(why())
}

fn why() -> Lost {
    Lost::Shut("this Dardo was built without a way to hear".into())
}

impl Inputs for NoSound {
    type Device = ();

    fn open(&self, _: Option<&str>, _: &Bell) -> Result<Line<()>, Lost> {
        Err(why())
    }

    fn is_current(&self, (): &(), _: Option<&str>) -> bool {
        true
    }

    fn is_shut(&self, (): &()) -> bool {
        false
    }

    fn is_wireless(&self, (): &()) -> bool {
        false
    }
}
