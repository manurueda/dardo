//! All that leaves a Dardo for the people who make it: how it is used, once the user has said yes
//! to that, and a sentence of theirs, each time they press the button that sends it.
//!
//! How it is used cannot hold a word of theirs. An [`Event`] is `Copy`: it is made of numbers and
//! of words out of our own lists ([`lists`]), and has no place for a text. A [`Sentence`] is what
//! they read beside the pointer, letter for letter, and nothing goes with it. Only these two make a
//! [`Letter`], and nothing but a letter can be posted. What can ever stand in one is in
//! `all-that-is-sent.txt`. A test holds that to the code, so nobody adds anything without the
//! others seeing it.
//!
//! Where it goes stands nowhere in the code: whoever builds a Dardo to publish it names the
//! address ([`Place`]). Without one nobody is asked, and there is nothing to press. Whoever has set
//! `DO_NOT_TRACK` is not asked either.

mod consent;
mod event;
#[cfg(test)]
mod everything;
mod letter;
pub mod lists;
mod month;
mod place;
mod sentence;
#[cfg(any(test, feature = "testing"))]
pub mod testing;
mod usage;
mod version;

pub use consent::{Consent, Number};
pub use event::{About, Event, Request};
pub use letter::{Letter, Letterbox};
pub use month::Month;
pub use place::Place;
pub use sentence::{LONGEST, Sentence};
pub use usage::{Batch, EVERY, Sent, Usage, example, may_be_told};
pub use version::Version;
