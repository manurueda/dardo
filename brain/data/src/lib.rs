//! What Dardo keeps in files of the user, which nobody else can read: the
//! notes about apps, the logs of its sessions, the record of what they asked for,
//! the tokens of today, when something was last paid, a report on their folder,
//! what the Mac app found out about itself, and what they say, if they want that
//! recorded.

mod app_check;
mod dated;
pub mod early;
mod entry;
mod folder;
mod kept;
mod last_payment;
mod lately;
mod moment;
mod notes;
mod question;
mod record;
mod recordings;
mod repeats;
mod run_log;
mod tokens;
mod tried;

use std::io::{self, Write, stderr};
use std::path::Path;

use dardo_kernel::private::reason;

pub use app_check::{AppCheck, Lack, SOME_APPS_ONLY};
pub use dardo_protocol::brain::{By, End};
pub use early::Early;
pub use entry::{Did, Entry, Times, began};
pub use folder::report;
pub use kept::{MAX_SAID, counted, without, without_texts};
pub use last_payment::LastPayment;
pub use lately::Lately;
pub use moment::{Moment, today};
pub use notes::{Notes, NotesError, same_app};
pub use question::question;
pub use record::Record;
pub use recordings::Recordings;
pub use repeats::KeptRepeats;
pub use run_log::RunLog;
pub use tokens::TokensToday;
pub use tried::{Tried, tried};

fn complain(file: &Path, error: &io::Error) {
    // An app that is gone reads nothing any more.
    let _ = writeln!(stderr(), "cannot write {}: {}", file.display(), reason(error));
}
