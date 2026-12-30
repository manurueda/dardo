//! What the app hears and says on this Mac.

use std::cell::OnceCell;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};

use dardo_app::Running;
use dardo_voice::{Headphones, Heard, Microphone, Mouth, Others, Player, Reader, Reading, Whom};
use futures_util::FutureExt;
use futures_util::future::LocalBoxFuture;
use tokio::sync::mpsc::UnboundedReceiver;

/// Nobody hears the voice of a model before there is one to play.
#[derive(Default)]
pub struct Sound {
    /// All that it says. The microphone never takes that for somebody.
    mouth: Arc<Mouth>,
    player: OnceCell<Player>,
    reader: Arc<OnceLock<Reader>>,
    headphones: OnceCell<Headphones>,
    /// They went off in the middle of what a model says with a voice of its own. The rest of that still
    /// comes, until they talk again.
    is_cut: Arc<AtomicBool>,
}

impl Sound {
    fn player(&self) -> &Player {
        let player = self.player.get_or_init(|| Player::new(self.mouth.clone()));
        self.headphones.get_or_init(|| {
            let (player, reader, is_cut) = (player.clone(), self.reader.clone(), self.is_cut.clone());
            // What it says now was for them alone.
            Headphones::watch(self.mouth.clone(), move || {
                is_cut.fetch_or(player.is_busy(), Ordering::AcqRel);
                if let Some(reader) = reader.get() {
                    reader.stop();
                }
                player.flush();
            })
        });
        player
    }
}

impl dardo_app::Sound for Sound {
    fn listen(&self, input: Option<&str>) -> (Running, UnboundedReceiver<Heard>) {
        let (microphone, heard) = Microphone::open(input, self.mouth.clone());
        (Box::new(microphone), heard)
    }

    fn others(&self) -> (Running, UnboundedReceiver<Vec<Whom>>) {
        let (others, them) = Others::watch();
        (Box::new(others), them)
    }

    fn play(&self, samples: &[i16]) {
        if !self.is_cut.load(Ordering::Acquire) {
            self.player().play(samples);
        }
    }

    fn read(&self, reading: Reading) {
        // Through the player, where the microphone knows of it.
        let reader = || {
            let player = self.player().clone();
            Reader::new(move |sound| player.play(sound))
        };
        self.reader.get_or_init(reader).read(reading);
    }

    fn speaks(&self) -> bool {
        self.reader.get().is_some_and(Reader::is_busy) || self.player.get().is_some_and(Player::is_busy)
    }

    fn pause(&self, is_paused: bool) {
        if let Some(player) = self.player.get() {
            player.pause(is_paused);
        }
    }

    fn hush(&self) {
        self.is_cut.store(false, Ordering::Release);
        if let Some(reader) = self.reader.get() {
            reader.stop();
        }
        if let Some(player) = self.player.get() {
            player.flush();
        }
    }

    fn transcribe(&self, samples: Vec<i16>, language: &str) -> LocalBoxFuture<'static, Result<String, String>> {
        let language = language.to_owned();
        async move { dardo_voice::transcribe(&samples, &language).await }.boxed_local()
    }
}
