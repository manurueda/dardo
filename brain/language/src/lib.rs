//! All that Dardo shows and says by itself. The texts are in `texts`, a file for each language,
//! and `docs/languages.md` says how one writes them. `build.rs` makes them a part of the
//! program: a text that is not there does not compile, and nothing is read when it starts.

#[cfg(test)]
#[allow(dead_code)]
mod before;
#[cfg(test)]
mod same;

pub mod keys;
pub mod learn;
pub mod news;
mod sentence;
pub mod sharing;
mod shown;
mod told;
pub mod writing;

/// A type for each table of `en.toml`, and all of them for each language.
#[allow(clippy::all)]
mod written {
    use crate::sentence::Part::{Gap, Keys, Words};

    include!(concat!(env!("OUT_DIR"), "/texts.rs"));
}

pub use shown::{Written, shown_in};
pub use told::{Around, Failed, Told};
pub use written::{
    Texts, claude, clock, first_steps, light, list, menu, menu_box, notices, orders, unseen, welcome, whats_new, window,
};

/// For who makes Dardo and for a terminal, whatever its user reads: the diary, what
/// is told on GitHub, `dardo doctor`.
pub const ENGLISH: &Texts = written::WRITTEN[0];

/// `None`: nobody knows yet what they read.
pub fn texts(language: Option<Written>) -> &'static Texts {
    language.unwrap_or(Written::ENGLISH).texts()
}
