//! What Dardo knows of its user: sentences of theirs, and a card for each thing that they call by a name. All of it stands
//! in one file that they can read and change. Here is what it looks like, how it changes, and how it is read and written;
//! who may change it is not for here.

mod by_hand;
mod ends;
mod file;
mod fits;
mod given;
mod join;
mod name;
mod needed;
mod offered;
mod older;
mod opens;
mod page;
mod put;
mod take;

pub use by_hand::{Fields, Wrong, put, sentences};
pub use file::Knows;
pub use fits::fits;
pub use given::given;
pub use needed::Last;
pub use offered::Offered;
pub use older::Older;
pub use opens::{Opens, mends, openable, opens};
pub use page::{Page, names_in};
pub use put::{Change, New};
pub use take::{Gone, listed, remove, the_one};
