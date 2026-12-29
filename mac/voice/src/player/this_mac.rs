//! Plays the voice on the speaker of this Mac.

use std::sync::Arc;
use std::sync::mpsc::{Sender, channel};
use std::thread;

use super::{Order, Playing};
use crate::mouth::Mouth;
use crate::speaker::Speaker;

/// Nothing runs while nothing plays. When the last of them is dropped, it is silent at once.
#[derive(Clone)]
pub struct Player {
    orders: Sender<Order>,
}

impl Player {
    /// What it plays, `mouth` says.
    pub fn new(mouth: Arc<Mouth>) -> Player {
        let (orders, todo) = channel();
        let work = move || Playing::new(Speaker::new(mouth.clone()), mouth).work(&todo);
        // Without a thread there is no voice, and everything else works.
        let _ = thread::Builder::new().name("voice".into()).spawn(work);
        Player { orders }
    }

    /// 24 kHz, one channel. It comes after what is still to be played.
    pub fn play(&self, sound: &[i16]) {
        let _ = self.orders.send(Order::Play(sound.into()));
    }

    /// The user speaks: what was not played yet is not heard any more.
    pub fn flush(&self) {
        let _ = self.orders.send(Order::Flush);
    }
}
