//! Plays the voice on the speaker of this Mac.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{Sender, channel};
use std::thread;

use super::{Order, Playing};
use crate::mouth::Mouth;
use crate::speaker::Speaker;

/// Nothing runs while nothing plays. When the last of them is dropped, it is silent at once.
#[derive(Clone)]
pub struct Player {
    orders: Sender<Order>,
    /// So many pieces are not over.
    busy: Arc<AtomicUsize>,
}

impl Player {
    /// What it plays, `mouth` says.
    pub fn new(mouth: Arc<Mouth>) -> Player {
        let (orders, todo) = channel();
        let player = Player {
            orders,
            busy: Arc::default(),
        };
        let busy = player.busy.clone();
        let work = move || Playing::new(Speaker::new(mouth.clone()), mouth, busy).work(&todo);
        // Without a thread there is no voice, and everything else works.
        let _ = thread::Builder::new().name("voice".into()).spawn(work);
        player
    }

    /// 24 kHz, one channel. It comes after what is still to be played.
    pub fn play(&self, sound: &[i16]) {
        self.busy.fetch_add(1, Ordering::AcqRel);
        if self.orders.send(Order::Play(sound.into())).is_err() {
            self.busy.store(0, Ordering::Release);
        }
    }

    /// Not all that it was told to play is over.
    pub fn is_busy(&self) -> bool {
        self.busy.load(Ordering::Acquire) > 0
    }

    /// Not a word of it, nor of what it is told to play meanwhile, until it goes on where it was.
    pub fn pause(&self, is_paused: bool) {
        let _ = self.orders.send(Order::Pause(is_paused));
    }

    /// The user speaks: what was not played yet is not heard any more.
    pub fn flush(&self) {
        let _ = self.orders.send(Order::Flush);
    }
}
