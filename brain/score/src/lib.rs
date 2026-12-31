//! Invented orders, played through the whole brain with stand-ins for the ear,
//! the models and the computer, and what of each came when. For tests only.

mod app;
mod back;
mod busy;
mod claude;
mod compare;
mod count;
mod diary;
mod director;
mod doors;
mod greeting;
mod hand;
mod happened;
mod mac;
mod order;
mod play;
mod plays;
mod promise;
mod screen;
mod stages;
mod voice;
mod yes;

pub use compare::difference;
pub use count::Count;
pub use director::Wrong;
pub use happened::{Happened, Moment, Question, Ran, What};
pub use mac::{App, Effect, Mac, Thing, Window};
pub use order::{Order, Times, Typed, read};
pub use play::Player;
pub use plays::{Play, without};
pub use promise::{Found, NotYet, Promise, news};
pub use stages::Stages;
