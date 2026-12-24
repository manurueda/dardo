//! Words with the user, in the terminal the program was started from.

#[cfg(any(windows, test))]
mod typed;
#[cfg(unix)]
mod unix;
#[cfg(windows)]
mod windows;

use std::io::{IsTerminal, Write, stderr, stdin, stdout};
use std::mem;

#[cfg(unix)]
use self::unix::Keys;
#[cfg(windows)]
use self::windows::Keys;

pub trait Terminal {
    /// Somebody is there who can answer.
    fn is_there(&self) -> bool;
    /// Throws away what was typed and nobody has read yet.
    fn forget(&mut self);
    /// Waits for a line. `None`: nobody is there to write one.
    fn read(&mut self, prompt: &str) -> Option<String>;
    /// A line that they have ended with Return. It waits for none.
    fn typed(&mut self) -> Option<String>;
    fn tell(&mut self, words: &str);
    /// What stands now, in one line. The next one is written over it.
    fn show(&mut self, now: &str);

    /// Waits for the answer. What was typed before the question is none: it can
    /// even be of the agent, that wrote while this window was in front.
    fn ask(&mut self, question: &str) -> Option<String> {
        self.forget();
        self.read(question)
    }
}

#[derive(Default)]
pub struct Console {
    keys: Keys,
    /// The letters of the line that stands now.
    shown: usize,
}

impl Terminal for Console {
    fn is_there(&self) -> bool {
        stdin().is_terminal()
    }

    fn forget(&mut self) {
        if self.is_there() {
            self.keys.forget();
        }
    }

    fn read(&mut self, prompt: &str) -> Option<String> {
        if !self.is_there() {
            return None;
        }
        self.leave_the_line();
        // Not among the words that another program may be reading.
        let _ = write!(stderr(), "{prompt} ");
        let mut line = String::new();
        let read = stdin().read_line(&mut line).ok()?;
        (read > 0).then(|| line.trim().into())
    }

    fn typed(&mut self) -> Option<String> {
        if !self.is_there() {
            return None;
        }
        let line = self.keys.line()?;
        // Their Return ended the line that stood there.
        self.shown = 0;
        Some(line.trim().into())
    }

    fn tell(&mut self, words: &str) {
        self.leave_the_line();
        // Whoever read them may be gone by now.
        let _ = writeln!(stdout(), "{words}");
    }

    fn show(&mut self, now: &str) {
        // With a bell for a new one: they look at another window.
        let bell = if self.shown == 0 { "\x07" } else { "" };
        let _ = write!(stderr(), "{bell}{}", over(self.shown, now));
        self.shown = now.chars().count();
    }
}

impl Console {
    fn leave_the_line(&mut self) {
        if mem::take(&mut self.shown) > 0 {
            let _ = writeln!(stderr());
        }
    }
}

/// From the beginning of the line, and nothing is left of the `before` letters
/// that stood there. What they type comes after it.
fn over(before: usize, now: &str) -> String {
    let left = before.saturating_sub(now.chars().count());
    format!("\r{now} {}{}", " ".repeat(left), "\x08".repeat(left))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_leaves_nothing_of_the_one_before_it() {
        assert_eq!(over(0, "in 10 s"), "\rin 10 s ");
        assert_eq!(over(7, "in 9 s"), "\rin 9 s  \x08");
        assert_eq!(over(6, "¿qué?"), "\r¿qué?  \x08");
    }
}
