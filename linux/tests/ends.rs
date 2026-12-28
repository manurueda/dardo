//! The program in a terminal, and how it ends there: Claude Code comes to the end of what it is at, and ends then too.
#![cfg(target_os = "linux")]

use std::fs::File;
use std::io::{Read, Write};
use std::process::{Child, Command};

use dardo_console::testing::{Home, Window, renews_a_login_to_its_end};
use rustix::pty::{OpenptFlags, grantpt, openpt, ptsname, unlockpt};

struct Terminal {
    dardo: Child,
    /// What is typed and what stands there. `None`: its window is closed.
    window: Option<File>,
}

impl Window for Terminal {
    fn open(home: &Home) -> Terminal {
        let window = openpt(OpenptFlags::RDWR | OpenptFlags::NOCTTY | OpenptFlags::CLOEXEC).unwrap();
        grantpt(&window).unwrap();
        unlockpt(&window).unwrap();
        let inside = ptsname(&window, vec![]).unwrap();
        let inside = File::options()
            .read(true)
            .write(true)
            .open(inside.to_str().unwrap())
            .unwrap();
        // With that Ctrl+C and the end of the window are for the program, as in any terminal.
        let dardo = Command::new("setsid")
            .args(["--ctty", env!("CARGO_BIN_EXE_dardo-linux")])
            .args(["--fake", "--decider", "local"])
            .env("HOME", home.path())
            .stdin(inside.try_clone().unwrap())
            .stdout(inside.try_clone().unwrap())
            .stderr(inside)
            .spawn()
            .unwrap();
        Terminal {
            dardo,
            window: Some(window.into()),
        }
    }

    fn types(&mut self, keys: &str) {
        self.window.as_ref().unwrap().write_all(keys.as_bytes()).unwrap();
    }

    fn shows(&mut self) -> String {
        let mut more = [0; 1024];
        let read = self.window.as_ref().unwrap().read(&mut more).unwrap_or(0);
        String::from_utf8_lossy(&more[..read]).into()
    }

    fn closes(&mut self) {
        self.window = None;
    }

    fn kills(&mut self) {
        self.dardo.kill().unwrap();
    }

    fn ends(&mut self) -> bool {
        self.dardo.wait().unwrap().success()
    }
}

#[test]
fn a_login_is_renewed_to_its_end_however_the_program_ends() {
    renews_a_login_to_its_end::<Terminal>(env!("CARGO_BIN_EXE_dardo-linux-fixture-claude"));
}
