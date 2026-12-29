//! What the user says instead of typing it.
//!
//! - [`ears`]: the microphone, and the model that writes down what it hears.
//! - [`listening`]: who is heard, and when: by the keys for it ([`twice`]), and by who
//!   else uses a microphone ([`others`]). What fails is tried again with [`patience`].
//! - [`telling`]: what they read of all that.
//! - [`conversation`]: what they read of what they said, and what they type meanwhile.
//!
//! What is done with it is up to the [`session`](crate::session).

pub mod conversation;
pub mod ears;
pub mod listening;
pub mod others;
pub mod patience;
pub mod soft;
pub mod telling;
pub mod twice;

use std::mem;

use dardo_kernel::Config;
use dardo_kernel::config::{EarlySpeech, Env, split_spec};
use dardo_kernel::egress::{ON_DEVICE_SPEECH, gets_words, is_off, voice_stays_local};
use dardo_kernel::recipient::recipients;

use self::ears::Ears;
use self::telling::MEANWHILE;
use crate::args::Args;
use crate::runner::Words;
use crate::terminal::Terminal;

/// How they are heard.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Way {
    /// A model can hold a conversation with them, so the microphone is open all the time.
    /// Else only while they hold the keys, and what they say is done as if they had
    /// typed it.
    pub converses: bool,
    /// So many bytes of a speech model have to come first.
    pub missing: Option<u64>,
    /// Who gets their voice: nobody, unless they have named a service for it.
    pub to: Vec<String>,
    /// Who holds the conversation, and sees the screen for that.
    pub with: Vec<String>,
    /// What they press for it.
    pub keys: &'static str,
    /// What they read once they have muted it.
    pub muted: &'static str,
}

impl Way {
    pub fn new(config: &Config, ears: &dyn Ears, words: &Words) -> Way {
        let live = config.live_provider.as_str();
        // One that hears them itself does not, if their voice stays here.
        let converses = !is_off(live) && (gets_words(live) || !voice_stays_local(config));
        let hears_all = (converses && !gets_words(live)).then_some(live);
        Way {
            converses,
            missing: ears.missing(config),
            to: recipients([config.stt.as_str()].into_iter().chain(hears_all), config),
            with: recipients(converses.then_some(live), config),
            keys: match converses {
                true => words.how_to_mute,
                false => words.how_to_talk,
            },
            muted: words.muted,
        }
    }
}

/// What hears them. `Err`: they only type, as they want it, or as nobody is there who
/// could say something, or for this reason, which they are to read.
pub fn ears(args: &Args, env: &Env, terminal: &mut dyn Terminal) -> Result<Box<dyn Ears>, Option<String>> {
    if args.text.is_some() || args.fake || !terminal.is_there() {
        return Err(None);
    }
    let mut ears = terminal.ears().ok_or(None)?;
    // What is wrong with their settings, they read in a moment.
    let config = args.settings.clone().load(env.clone()).map_err(|_| None)?;
    if is_off(&config.stt) {
        return Err(None);
    }
    match ears.trouble(&config) {
        Some(why) => Err(Some(format!("{why} {MEANWHILE}"))),
        None => Ok(ears),
    }
}

/// The settings for the brain. `None`: they only type.
///
/// It looks for a model on this computer each time that it needs one, and the user reads
/// here, and not from it, when that is still to come.
pub fn for_the_brain(config: &Config, way: Option<&Way>) -> Config {
    let mut config = config.clone();
    if !way.is_some_and(|way| way.converses) {
        config.live_provider = "off".into();
    }
    if way.is_none() {
        config.stt = "off".into();
    }
    if ON_DEVICE_SPEECH.contains(&split_spec(&config.stt).0.as_str()) {
        if config.stt_early == EarlySpeech::Auto {
            config.stt_early = EarlySpeech::On;
        }
        config.local_stt = mem::replace(&mut config.stt, "off".into());
    }
    config
}

#[cfg(test)]
mod tests;
