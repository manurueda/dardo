//! What Dardo knows of its user: sentences of theirs, and a card for each thing that they call by a name. All of it stands
//! in one file that they can read and change. Here is what it looks like, and how it changes; who may change it, and
//! where it lies, is not for here.

mod join;
mod name;
mod page;
mod put;
mod take;

pub use join::joined;
pub use page::Page;
pub use put::{Change, New};
pub use take::{Gone, listed, remove, the_one};
