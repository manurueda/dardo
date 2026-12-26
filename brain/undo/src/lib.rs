//! How each line is taken back, and what became of that. The app keeps what was
//! there before a line, and puts it back when it is asked to. Whoever says that
//! something may begin early asks here first whether there is a way back.
//!
//! Nothing here touches a computer: the app says how a thing is, and makes it be
//! like before ([`Computer`]). In which order that happens, and what is the
//! user's by now and stays, is decided here.

mod back;
mod computer;
mod due;
mod edit;
mod kept;
mod plays;
mod taken;
#[cfg(test)]
mod testing;
mod way;

use dardo_lines::LineId;
use futures_util::future::LocalBoxFuture;

pub use computer::{Computer, Look};
pub use due::{Due, due};
pub use edit::{Edit, edit};
pub use kept::Kept;
pub use plays::opposite;
pub use taken::{Became, Stays, Taken, Thing};
pub use way::{Way, way};

/// Whoever can put things back.
pub trait TakesBack {
    /// All that these lines did, the last one first. The answer has one for each
    /// thing.
    fn take_back<'a>(&'a self, lines: &'a [LineId]) -> LocalBoxFuture<'a, Vec<Taken>>;
}
