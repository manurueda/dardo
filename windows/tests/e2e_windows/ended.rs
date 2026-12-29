//! The program in a console, and how it ends there: Claude Code comes to the end of what it is at, and ends then too.

use std::io::{Read, Write};
use std::process::{ChildStdin, ChildStdout, Command, Stdio};

use dardo_console::testing::{Home, Window, renews_a_login_to_its_end};
use windows::Win32::Foundation::{HANDLE, WAIT_OBJECT_0};
use windows::Win32::System::Console::SetConsoleCtrlHandler;
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::Threading::{
    GetExitCodeProcess, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE, PROCESS_TERMINATE,
    TerminateProcess, WaitForSingleObject,
};
use windows::core::Owned;

use crate::opened::wait_for;

/// As in VS Code or Windows Terminal: its window is one of theirs, and hands on what is typed.
struct Console {
    dardo: Owned<HANDLE>,
    /// `None`: its window is closed.
    typed: Option<ChildStdin>,
    shown: ChildStdout,
}

/// The Dardo that this one has started. Windows gives a number again once its program has ended: so another one, of long
/// ago, can name the same number as its parent.
fn started_by(parent: u32) -> Option<u32> {
    let is_ours = |one: &PROCESSENTRY32W| {
        one.th32ParentProcessID == parent && String::from_utf16_lossy(&one.szExeFile).starts_with("dardo-windows.exe\0")
    };
    let mut one = PROCESSENTRY32W {
        dwSize: size_of::<PROCESSENTRY32W>() as u32,
        ..PROCESSENTRY32W::default()
    };
    // SAFETY: a list that is ours, and an entry that says its size and outlives the calls.
    unsafe {
        let all = Owned::new(CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0).unwrap());
        let mut next = Process32FirstW(*all, &raw mut one);
        while next.is_ok() && !is_ours(&one) {
            next = Process32NextW(*all, &raw mut one);
        }
        next.is_ok().then_some(one.th32ProcessID)
    }
}

impl Window for Console {
    fn open(home: &Home) -> Console {
        // Whoever started this may have said that Ctrl+C is for nobody below it.
        // SAFETY: it takes nothing.
        unsafe { SetConsoleCtrlHandler(None, false) }.unwrap();
        let mut console = Command::new("conhost.exe")
            .args(["--headless", "--width", "200", "--height", "50", "--"])
            .arg(env!("CARGO_BIN_EXE_dardo-windows"))
            .args(["--fake", "--decider", "local"])
            .envs([("HOME", home.path()), ("USERPROFILE", home.path())])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let dardo = wait_for("program", || started_by(console.id()));
        let may = PROCESS_SYNCHRONIZE | PROCESS_TERMINATE | PROCESS_QUERY_LIMITED_INFORMATION;
        Console {
            // SAFETY: the number of a program that runs, and nobody else has this handle.
            dardo: unsafe { Owned::new(OpenProcess(may, false, dardo).unwrap()) },
            typed: console.stdin.take(),
            shown: console.stdout.take().unwrap(),
        }
    }

    fn types(&mut self, keys: &str) {
        self.typed.as_mut().unwrap().write_all(keys.as_bytes()).unwrap();
    }

    fn shows(&mut self) -> String {
        let mut more = [0; 1024];
        let read = self.shown.read(&mut more).unwrap_or(0);
        String::from_utf8_lossy(&more[..read]).into()
    }

    fn closes(&mut self) {
        self.typed = None;
    }

    fn kills(&mut self) {
        // SAFETY: an open handle, and a number.
        unsafe { TerminateProcess(*self.dardo, 1) }.unwrap();
    }

    fn ends(&mut self) -> bool {
        let mut code = 0;
        // SAFETY: an open handle, and a number that outlives the call.
        unsafe {
            assert_eq!(WaitForSingleObject(*self.dardo, 20_000), WAIT_OBJECT_0);
            GetExitCodeProcess(*self.dardo, &raw mut code).unwrap();
        }
        code == 0
    }
}

#[test]
fn a_login_is_renewed_to_its_end_however_the_program_ends() {
    renews_a_login_to_its_end::<Console>(env!("CARGO_BIN_EXE_dardo-fixture-claude"));
}
