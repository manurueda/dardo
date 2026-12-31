//! Live: an open microphone, a model that hears the user and sees the screen,
//! and the tools it works with.

mod app_asks;
mod command;
mod desk;
mod directed;
mod ears;
mod errand;
mod eyes;
mod failure;
mod finder;
mod history;
mod in_hand;
mod kept;
mod line;
mod live;
mod matching;
mod meant;
mod mind;
mod named;
mod operator;
mod picture;
mod plan;
mod pointing;
mod prompt;
#[cfg(test)]
mod random_talk;
mod reply;
mod request;
mod sentences;
mod sight;
mod still;
mod targets;
#[cfg(any(test, feature = "testing"))]
pub mod testing;
mod theirs;
mod thinking;
mod tools;
mod user;
mod voiced;
mod waiting;
mod way;

pub use app_asks::{after_the_end, is_meant};
pub use command::LOOK_AT_IT;
pub use desk::{
    ActingTurn, Adds, Before, Delegated, Desk, IN_THEIR_WORDS, NOT_UNDERSTOOD, News, Note, Order, Ordered, Since, Works,
};
pub use errand::Errand;
pub use eyes::{Act, Eyes};
pub use failure::{Failure, SignsIn};
pub use finder::Finder;
pub use history::{PAST_LASTS, Past};
pub use live::{Listed, Live, Meanwhile, Parts};
pub use matching::{names_it, speaks_of, who_is};
pub use mind::Answer;
pub use named::{is_named, is_still, one_command, one_named, one_switch};
pub use plan::{End, Plan, Step, not_to};
pub use prompt::{Reaches, for_computer, for_ears, for_space, instructions, with_a_way_to_tell};
pub use reply::asks;
pub use targets::Targets;
pub use theirs::THEIRS_LASTS;
pub use tools::{AFTER_A_FAILURE, BUSY, Tools};
pub use voiced::voiced;
pub use way::{MOST_WAYS, Way};
