//! What runs on the Mac, how each of that ends, and which files it writes. macOS
//! says so without a permission.

use std::time::Duration;

use dardo_ends::file::{At, Lies, Open};
use dardo_ends::follow::Exit;
use dardo_ends::table::Table;
use dardo_ends::thing::Born;

/// Everything here is as it is at that moment, from any thread.
pub trait Runs: Send + Sync {
    /// Also what belongs to somebody else, as far as macOS says so.
    fn table(&self) -> Table;
    /// Whether that one runs, and no other that got its number since.
    fn lives(&self, one: Born) -> bool;
    /// What a program was begun with: itself, and what was typed after it. That
    /// can hold a key or an address, so nobody keeps it.
    fn words(&self, pid: i32) -> Vec<String>;
    /// The folder that it works in.
    fn folder(&self, pid: i32) -> Option<String>;
    /// So much it has worked until now, in any measure.
    fn worked(&self, pid: i32) -> Option<u64>;
    /// The files that it has open to write in them.
    fn writes(&self, pid: i32) -> Vec<Open>;
    fn at(&self, path: &str) -> At;
    /// Where the file of that number lies, whatever it is called now.
    /// `folder`: one of the same disk.
    fn lies(&self, file: u64, folder: &str) -> Lies;
    fn exits(&self) -> Box<dyn Exits>;
}

/// Hears how programs end, each at once. Nobody has to have begun them.
pub trait Exits: Send {
    /// Also this one from now on. One that has ended already says nothing.
    fn hear(&mut self, one: Born);
    /// Those that have ended since. With none, the first one that ends within that time.
    fn next(&mut self, within: Duration) -> Vec<(Born, Exit)>;
}
