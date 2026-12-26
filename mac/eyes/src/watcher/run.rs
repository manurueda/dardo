//! A watcher at work, one turn after another. After each turn goes what macOS left
//! behind in it, so this is for a Mac alone.

use std::iter;
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::Instant;

use objc2::rc::autoreleasepool;

use super::{Event, Watcher, newest};
use crate::audience::End;
use crate::camera::Camera;
use crate::secrets::Looker;

impl<C: Camera, L: Looker> Watcher<C, L> {
    /// Until nobody looks any more or there is nothing to see.
    pub fn run(mut self, events: &Receiver<Event<C::Pixels>>) {
        let end = loop {
            let done = autoreleasepool(|_| {
                let wait = self.wakes().saturating_duration_since(Instant::now());
                match events.recv_timeout(wait) {
                    Ok(event) => newest(iter::once(event).chain(events.try_iter()).collect())
                        .try_for_each(|event| self.take(event, Instant::now())),
                    Err(RecvTimeoutError::Timeout) => self.wake(Instant::now()),
                    Err(RecvTimeoutError::Disconnected) => Err(End::Unwatched),
                }
            });
            if let Err(end) = done {
                break end;
            }
        };
        self.audience.end(end);
    }
}
