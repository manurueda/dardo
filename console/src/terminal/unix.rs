//! What is typed in a terminal on Unix, which keeps it line by line.

use std::io::stdin;

#[derive(Default)]
pub struct Keys {
    /// They closed it, with Ctrl+D or with the window.
    is_over: bool,
}

impl Keys {
    /// Also a line that has no end yet.
    pub fn forget(&mut self) {
        // SAFETY: it takes two numbers. Without a terminal it does nothing.
        unsafe { libc::tcflush(libc::STDIN_FILENO, libc::TCIFLUSH) };
    }

    pub fn line(&mut self) -> Option<String> {
        let mut input = libc::pollfd {
            fd: libc::STDIN_FILENO,
            events: libc::POLLIN,
            revents: 0,
        };
        // SAFETY: one entry, which lives as long as the call. It does not wait.
        let is_there = unsafe { libc::poll(&raw mut input, 1, 0) } > 0;
        let mut line = String::new();
        let read = is_there.then(|| stdin().read_line(&mut line))?;
        self.is_over = match &read {
            Ok(many) => *many == 0,
            Err(why) => why.raw_os_error() == Some(libc::EIO),
        };
        (read.ok()? > 0).then_some(line)
    }

    pub fn is_over(&self) -> bool {
        self.is_over
    }
}
