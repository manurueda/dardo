//! Who offers models that Dardo can use, what each one needs, and what it can.
//!
//! One row for each, in `table`: whoever speaks a protocol that is known here
//! is a new row and no code. Nothing here asks anybody, reads a setting or knows a
//! system. The settings and the consent ask this (`brain/kernel`), and so do the
//! adapters, one for each protocol (`brain/models`).

mod barred;
mod provider;
mod spec;
mod table;
mod trouble;

pub use barred::{BARRED, Barred};
pub use provider::{At, Chat, Key, Picture, Provider, Speaks, Thinking};
pub use spec::{bare_model, split_spec};
pub use table::{all, find};
pub use trouble::Trouble;
