//! When something was pressed to pay, the last time, so that the next session knows that there was one. What it was, what
//! it cost and who got it is not kept.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use dardo_kernel::private;

use crate::complain;

pub struct LastPayment {
    file: PathBuf,
}

impl LastPayment {
    pub fn in_folder(data_dir: &Path) -> LastPayment {
        LastPayment {
            file: data_dir.join("last-payment.json"),
        }
    }

    /// `None`: there was none. Nor does anybody know when the clock of the computer has been put back since.
    pub fn age(&self) -> Option<Duration> {
        let at: u64 = serde_json::from_slice(&fs::read(&self.file).ok()?).ok()?;
        now().checked_sub(Duration::from_secs(at))
    }

    pub fn is_now(&self) {
        let at = now().as_secs().to_string();
        if let Err(error) = private::replace(&self.file, at.as_bytes()) {
            complain(&self.file, &error);
        }
    }
}

fn now() -> Duration {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_next_session_knows_when_it_was() {
        let folder = tempfile::tempdir().unwrap();
        let last = LastPayment::in_folder(folder.path());
        assert_eq!(last.age(), None);
        last.is_now();
        let next = LastPayment::in_folder(folder.path());
        assert!(next.age().unwrap() < Duration::from_secs(60));
        for (written, is_known) in [
            ("9000000000", false),
            ("1700000000", true),
            ("soon", false),
            ("", false),
        ] {
            fs::write(&last.file, written).unwrap();
            assert_eq!(next.age().is_some(), is_known, "{written}");
        }
    }
}
