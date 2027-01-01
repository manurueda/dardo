//! What the app works with, and does not know how it is made: the program
//! hands over the real ones, and a test plays them.

use std::any::Any;
use std::io;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;

use dardo_eyes::{Seen, Sight};
use dardo_hands::{Hands, Stops, Stroke, Takeover, Tolerance};
use dardo_kernel::config::Env;
use dardo_kernel::connection::Connection;
use dardo_kernel::{Account, Config};
use dardo_language::Texts;
use dardo_protocol::ends::{Sign, Works};
use dardo_providers::{Choice, Kept, Offer, Pick, Trouble};
use dardo_system::Desk;
use dardo_text::Language;
use dardo_update::Updates;
use dardo_usage::Letterbox;
use dardo_voice::{Access, Heard, Permission, Reading, Whom};
use futures_util::future::LocalBoxFuture;
use tokio::sync::mpsc::UnboundedReceiver;

use crate::claude::Missing;

pub struct Ports {
    pub brains: Rc<dyn Brains>,
    pub mac: Rc<dyn Mac>,
    pub sound: Rc<dyn Sound>,
    pub updates: Rc<dyn Updates>,
    pub diary: Rc<dyn Diary>,
    /// To those who make Dardo. `None`: whoever built it named no address. Then nobody is asked
    /// anything, and nothing can be sent.
    pub letterbox: Option<Rc<dyn Letterbox>>,
    pub places: Places,
    /// Of this program, without the keys in it.
    pub env: Env,
}

/// Where things are.
pub struct Places {
    /// The app itself.
    pub app: PathBuf,
    /// The folder with its settings and what it remembers.
    pub folder: PathBuf,
}

/// It goes on for as long as somebody holds this.
pub type Running = Box<dyn Any>;

/// Hears what happens with something that is at work, whether another tab hides it by then,
/// and of a download that is whole what its file is called.
pub type TellSign = Box<dyn Fn(Sign, bool, Option<String>) + Send + Sync>;

/// Why something failed, in the language that they read when they look.
pub type Why = Box<dyn Fn(&Texts) -> String>;

/// A speech model did not come.
pub struct NotFetched {
    /// For the end of a sentence: "the disk is full".
    pub why: Why,
    /// What came was for nothing too often. It comes again only when they want it.
    pub is_over: bool,
}

/// Brains in this program, and what they can think with.
pub trait Brains {
    /// Its models get ready at once.
    fn start(&self, config: Rc<Config>) -> Result<Rc<dyn Brain>, String>;

    /// Whoever can think without a key, and whoever the settings name, with
    /// what stops each.
    fn providers(&self, config: Rc<Config>) -> LocalBoxFuture<'static, Vec<Provider>>;

    /// Everybody who could think for the user, as each stands with them now.
    fn offers(&self, config: Rc<Config>) -> LocalBoxFuture<'static, Vec<Offer>>;

    /// What there is to choose of whoever thinks with these settings, the one first that does while nothing is
    /// chosen. None: nobody answers there, or they have no list.
    fn choices(&self, config: Rc<Config>) -> LocalBoxFuture<'static, Vec<Choice>>;
    /// Writes into the settings file of the user which model they want of this one, and how much it is to think.
    /// `config`: with that. An error is why it is not written.
    fn keep(&self, provider: &dardo_providers::Provider, kept: &Kept, config: &Config) -> Result<(), String>;

    /// Has whom they took say a word. Only after that something is kept: the key in the
    /// Keychain, and who it is in the settings file of the user.
    fn take(&self, pick: Pick, config: Rc<Config>) -> LocalBoxFuture<'static, Result<(), Trouble>>;

    /// The key that is saved for this one goes. An error is why it does not.
    fn forget_key(&self, provider: &'static dardo_providers::Provider) -> LocalBoxFuture<'static, Result<(), String>>;

    /// The speech models that can run on this Mac.
    fn speech_models(&self) -> Vec<SpeechModel>;

    /// `told`: how much of it is here, from 0 to 1. One that did not come to
    /// its end goes on where it was the next time.
    fn download(&self, spec: &str, told: Box<dyn Fn(f64)>) -> LocalBoxFuture<'static, Result<(), NotFetched>>;

    /// Has Claude Code come to this Mac. An error is why it did not, in a
    /// sentence.
    fn install_claude(&self) -> LocalBoxFuture<'static, Result<(), Why>>;

    /// Opens their browser, and waits until they have signed in to this plan there. An error is why they have not, in
    /// a sentence.
    fn sign_in(
        &self,
        provider: &'static dardo_providers::Provider,
        config: Rc<Config>,
    ) -> LocalBoxFuture<'static, Result<(), Why>>;

    /// Has Claude Code take this program among its tools, wherever the user works
    /// with it. An error is why it did not, in a sentence.
    fn add_to_claude(&self) -> LocalBoxFuture<'static, Result<(), Why>>;
}

pub trait Brain {
    /// Until the app hangs up. An error is why the brain does not want it.
    fn attend(&self, app: Connection) -> LocalBoxFuture<'static, Result<(), String>>;

    /// Whether other programs may ask it for something. None may until it hears of
    /// this.
    fn let_programs_ask(&self, on: bool);
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Provider {
    /// As it is written before the model: `claude-code`.
    pub vendor: String,
    /// "Claude".
    pub name: String,
    /// What stops it. `None`: it works.
    pub problem: Option<Trouble>,
    /// What stops it, when the app can have that brought.
    pub missing: Option<Missing>,
    /// Who is signed in to it, where it says that.
    pub account: Option<Account>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpeechModel {
    pub spec: String,
    pub is_here: bool,
    /// What it writes down, of the languages that Dardo knows.
    pub hears: Vec<Language>,
}

pub trait Mac {
    fn desk(&self) -> Arc<dyn Desk>;

    fn hands(&self) -> Rc<Hands>;

    fn watch(&self, sight: Sight) -> (Running, UnboundedReceiver<Seen>);

    /// Whether the user touches the mouse or the keyboard. `None`: nobody can tell.
    fn guard(&self) -> Option<(Rc<dyn Guard>, UnboundedReceiver<Takeover>)>;

    /// Without asking the user.
    fn access(&self, permission: Permission) -> Access;

    /// Has macOS ask them, or opens its settings when it does not ask again.
    fn allow(&self, permission: Permission);

    /// Those of macOS, where they change it.
    fn open_settings(&self, permission: Permission);

    /// The names of the apps that are on it.
    fn apps(&self) -> Vec<String>;

    /// The names of the tabs and windows that are open. That takes the apps a moment.
    fn open_now(&self) -> LocalBoxFuture<'static, Vec<String>>;

    /// What is at work on it and ends by itself. `of`: what the user calls it, or
    /// nothing. That takes the apps a moment, too.
    fn at_work(&self, of: String) -> LocalBoxFuture<'static, Works>;

    /// Follows one of them, by the name that `at_work` gave it for that. `tell` hears
    /// on any thread what happens there.
    fn follow(&self, thing: &str, tell: TellSign) -> Running;

    /// It does not go to sleep by itself for as long as somebody holds this. `None`:
    /// it runs on its battery, and sleeps as always.
    fn stay_awake(&self) -> Option<Running>;

    /// How many times somebody clicked, in any app, since the Mac started.
    fn clicks(&self) -> u32;

    /// Whether the screen is locked, so that nobody sees what is on it.
    fn is_locked(&self) -> bool;

    /// Whether VoiceOver reads the screen to them.
    fn has_voice_over(&self) -> bool;

    /// Whether macOS asks them something, such as whether the app may see the
    /// screen. It waits for the answer.
    fn asks(&self) -> bool;

    /// Whether it has a way to the internet: at once, and each time that
    /// changes. Nobody there is asked.
    fn internet(&self) -> (Running, UnboundedReceiver<bool>);

    /// Into the clipboard.
    fn copy(&self, text: &str);

    /// Opens a page in their browser.
    fn browse(&self, page: &str);

    /// The version of the system, such as "27.0".
    fn macos(&self) -> String;

    /// Those that the user reads, the one they like best first: "es-ES".
    fn languages(&self) -> Vec<String>;
}

pub trait Guard {
    /// Whether there is something now that they can interrupt, and with what.
    fn heed(&self, stops: Stops);

    fn tolerate(&self, tolerance: Tolerance);

    /// The modifiers alone that they talk with, as an event says that they are
    /// down. `None`: they talk with other keys.
    fn talk_with(&self, modifiers: Option<u64>);

    /// What they press for Dardo itself, as to mute it: nobody takes over with
    /// that.
    fn leave(&self, ours: Vec<Stroke>);
}

pub trait Sound {
    /// `input`: the id of a microphone. `None`: the one the Mac uses.
    fn listen(&self, input: Option<&str>) -> (Running, UnboundedReceiver<Heard>);

    /// The other apps that use a microphone, by the names that the user knows:
    /// at once, and each time that they are others. None is opened for it.
    fn others(&self) -> (Running, UnboundedReceiver<Vec<Whom>>);

    /// The voice of a model, at 24 kHz.
    fn play(&self, samples: &[i16]);

    /// Reads it aloud after what it is reading now, in a voice of this Mac that
    /// speaks its language. Without one it is silent.
    fn read(&self, reading: Reading);

    /// It says something, or is about to.
    fn speaks(&self) -> bool;

    /// Not a word, nor of what it is told to say meanwhile, until it goes on where it was.
    fn pause(&self, is_paused: bool);

    /// Not another word.
    fn hush(&self);

    /// What was said, as this Mac understands it by itself.
    fn transcribe(&self, samples: Vec<i16>, language: &str) -> LocalBoxFuture<'static, Result<String, String>>;
}

/// What happened and when, for whoever looks for what went wrong.
pub trait Diary {
    /// One line more. That it could not be written is no problem of the user.
    fn write(&self, line: &str);

    /// All of it. The next line begins another one.
    fn delete(&self) -> io::Result<()>;
}
