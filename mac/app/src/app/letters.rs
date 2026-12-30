//! What leaves for those who make Dardo. A sentence of theirs stands beside their pointer as it
//! would go, and goes when they press its button. All that left they can read afterwards.

use std::path::PathBuf;
use std::time::SystemTime;
use std::{fs, io};

use dardo_kernel::private;
use dardo_lines::Fault;
use dardo_usage::lists::System;
use dardo_usage::{About, Batch, Number, Sent, Sentence, Usage, Version, may_be_told};
use futures_util::stream::once;

use super::did::Did;
use super::{App, Errand, then};
use crate::ports::{Places, Ports};
use crate::show::now;

/// The last ones that left, for them to read.
pub fn sent_file(places: &Places) -> PathBuf {
    places.folder.join("sent.json")
}

/// `version`: of this program.
pub(super) fn usage(ports: &Ports, version: &str) -> Usage {
    let about = About {
        version: Version::of(version).unwrap_or_default(),
        system: System::Mac,
        system_version: Version::of(&ports.mac.macos()),
    };
    let sent = fs::read(sent_file(&ports.places)).unwrap_or_default();
    let sent: Vec<Sent> = serde_json::from_slice(&sent).unwrap_or_default();
    Usage::new(about, may_be_told(ports.letterbox.is_some(), &ports.env), sent)
}

impl App {
    pub(super) fn follow_letters(&mut self) {
        self.view.sent = self.usage.sent();
    }

    /// Where nothing can be sent from they get what can be reported.
    pub(super) fn has_to_send(&mut self, said: &str) {
        let sentence = Sentence::of(said).filter(|_| self.ports.letterbox.is_some());
        let Some(sentence) = sentence else {
            return self.report(&Fault::default());
        };
        self.did(Did::Reported);
        let button = self.tongue.texts().meanwhile.send_to_dardo;
        self.show.stage.letter(sentence.as_str(), button, now());
    }

    /// They pressed it: what they have read goes, letter for letter.
    pub(super) fn send(&mut self, words: &str) {
        let Some(sentence) = Sentence::of(words) else { return };
        match Number::random() {
            Ok(number) => {
                let letter = sentence.letter(number).into();
                let told = move |app: &mut App, arrived| app.has_sent(&sentence, arrived);
                self.post(Errand::Sentence(number), letter, told);
            }
            Err(why) => self.has_sent(&sentence, Err(why)),
        }
    }

    /// It is theirs to try once more. Nothing goes by itself.
    fn has_sent(&mut self, sentence: &Sentence, arrived: Result<(), String>) {
        let texts = self.tongue.texts();
        match arrived {
            Ok(()) => {
                self.ports.diary.write("The sentence has arrived");
                self.show.stage.say(texts.meanwhile.sent_to_dardo, now());
            }
            Err(why) => {
                self.ports.diary.write(&format!("The sentence did not arrive: {why}"));
                self.show
                    .stage
                    .letter(sentence.as_str(), texts.menu_box.try_again, now());
            }
        }
    }

    /// They can read it from the moment it leaves. `told`: what comes after it.
    pub(super) fn post(
        &mut self,
        errand: Errand,
        letters: Batch,
        told: impl FnOnce(&mut App, Result<(), String>) + 'static,
    ) {
        let Some(letterbox) = &self.ports.letterbox else { return };
        let post = letterbox.post(letters.letters().to_vec());
        self.usage.goes_out(&letters, SystemTime::now());
        self.keep_sent();
        let news = async move {
            let arrived = post.await;
            then(move |app| {
                app.usage.told(&letters, arrived.is_ok());
                app.keep_sent();
                told(app, arrived);
            })
        };
        self.errands.start(errand, once(news));
    }

    /// Nobody misses it so much that they have to hear that the disk is full.
    fn keep_sent(&self) {
        let sent = serde_json::to_vec_pretty(&*self.usage.sent()).unwrap_or_default();
        let _ = private::replace(&sent_file(&self.ports.places), &sent);
    }

    pub(super) fn forget_sent(&mut self) -> io::Result<()> {
        self.usage.forget_sent();
        private::delete(&sent_file(&self.ports.places))
    }
}
