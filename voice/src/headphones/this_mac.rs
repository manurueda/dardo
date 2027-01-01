//! What macOS says of the device in use, and when that is another one.

use std::sync::{Arc, Mutex, PoisonError};

use super::Device;
use crate::core_audio::{DEFAULT_OUTPUT, KIND, Listener, NAME, OUTPUT_STREAMS, Object, PART, SYSTEM, TRANSPORT};
use crate::loudspeaker::{in_use, way};
use crate::mouth::Mouth;

/// Follows what Dardo says from one device to the next, until it is dropped.
pub struct Headphones {
    _changes: Listener,
}

impl Headphones {
    /// `off`: from now on the others would hear it, or nobody. It is told on a thread of its own.
    pub fn watch(mouth: Arc<Mouth>, off: impl Fn() + Send + Sync + 'static) -> Headphones {
        let look = || in_use().map(|output| (output, may_be_headphones(output)));
        // One that is gone says nothing any more of what it was.
        let last = Mutex::new(look());
        let changes = Listener::new(SYSTEM, &DEFAULT_OUTPUT, move || {
            let mut last = last.lock().unwrap_or_else(PoisonError::into_inner);
            let was = std::mem::replace(&mut *last, look());
            if was == *last {
                return;
            }
            mouth.takes(way());
            mouth.moves();
            let is_private = |one: Option<(Object, bool)>| one.is_some_and(|(_, is)| is);
            if is_private(was) && !is_private(*last) {
                off();
            }
        });
        Headphones { _changes: changes }
    }
}

fn may_be_headphones(output: Object) -> bool {
    let letters = |code: Option<u32>| code.unwrap_or_default().to_be_bytes();
    let stream = output.list(&OUTPUT_STREAMS).into_iter().next();
    let device = Device {
        name: output.text(&NAME).unwrap_or_default(),
        wire: letters(output.get(&TRANSPORT)),
        part: letters(output.get(&PART)),
        kind: letters(stream.and_then(|stream| stream.get(&KIND))),
    };
    device.may_be_headphones()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Whatever this Mac has: it can be asked, and nothing is told before that changes.
    #[test]
    fn while_nothing_changes_nothing_is_told() {
        let (tell, told) = std::sync::mpsc::channel();
        let mouth = Arc::new(Mouth::default());
        let headphones = Headphones::watch(mouth.clone(), move || tell.send(()).expect("somebody waits"));
        drop(headphones);
        assert_eq!((told.try_recv().is_err(), mouth.moved()), (true, 0));
    }
}
