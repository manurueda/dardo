//! Hearing: from microphone samples to words.

mod audio;
mod doubt;
mod early;
mod fallback;
mod make;
mod on_device;
mod one_phrase;
mod pause;
mod room;
mod seam;
mod services;
mod takes_back;
#[cfg(test)]
mod testing;
mod utterance;
mod vad;
mod voice;
mod wake;

pub use audio::{level, resampled};
pub use doubt::{doubted, in_doubt};
pub use early::EarlyTranscriber;
pub use make::{early_enabled, make, push_to_talk};
pub use on_device::{
    HOW_TO_GET_ONE, MODELS, NoSuchModel, OnDevice, SpeechModel, Store, StoreError, Tries, can_run, find, tongue_of,
};
pub use one_phrase::OnePhrase;
pub use pause::{Pause, PauseWatch};
pub use seam::join;
pub use services::{ServerState, WhisperServer};
pub use takes_back::{Said, takes_back};
pub use utterance::{clean_transcript, ends_with_para_dardo, is_cancel, is_murmur, is_mute, is_stop, may_be_for_dardo};
pub use vad::{SHORTEST_SILENCE, Vad, Voice};
pub use voice::has_a_voice;
pub use wake::wake;
