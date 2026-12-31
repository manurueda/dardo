//! The brain of Dardo, put together: the only place that picks adapters.
//! And the command line over it.

mod access;
mod adapters;
mod args;
mod choose;
mod doctor;
mod given;
mod hidden;
mod key;
mod live;
mod mcp;
mod models;
mod notes;
mod outside;
mod question;
pub mod runtime;
mod serve;
mod speech_model;
mod start;
mod started;
mod tried;
mod who;

use std::env::args_os;
use std::fmt;
use std::io::{self, Write};

use dardo_kernel::config::{ConfigError, Env};
use dardo_providers::NotOpen;
pub use dardo_server::keep_no_log;
pub use dardo_vault::vault;

use crate::args::Command;
pub use crate::given::{Given, Settings};
pub use crate::hidden::line as hidden_line;
pub use crate::outside::{Installed, Outside};
pub use crate::question::{Person, leaves};
pub use crate::start::start;
pub use crate::started::{as_started, command, is_named_as_started};

/// Why a command did not do what it was asked: a sentence for the user.
#[derive(Debug, PartialEq)]
enum Failure {
    /// What they typed or set is wrong.
    Usage(String),
    Other(String),
}

impl From<io::Error> for Failure {
    fn from(error: io::Error) -> Failure {
        Failure::Other(error.to_string())
    }
}

impl From<ConfigError> for Failure {
    fn from(error: ConfigError) -> Failure {
        Failure::Usage(error.to_string())
    }
}

impl From<NotOpen> for Failure {
    fn from(why: NotOpen) -> Failure {
        Failure::Other(why.to_string())
    }
}

impl fmt::Display for Failure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (Failure::Usage(why) | Failure::Other(why)) = self;
        f.write_str(why)
    }
}

/// Asks somebody at a terminal who should think for Dardo. It is kept, in the settings of
/// theirs, once whoever it is has answered. `false`: they left. An error is a sentence for them.
pub fn ask_who_thinks(settings: &Settings, env: &Env, person: &mut dyn Person) -> Result<bool, String> {
    let asked = choose::ask(settings, env, person);
    asked.map(|taken| taken.is_some()).map_err(|why| why.to_string())
}

/// Asks somebody at a terminal for the key of whoever thinks, if the one that they saved is
/// for another address than their settings have by now. `false`: they left.
pub fn ask_for_its_key(settings: &Settings, env: &Env, person: &mut dyn Person) -> Result<bool, String> {
    choose::ask_for_its_key(settings, env, person).map_err(|why| why.to_string())
}

/// A line of ours for whoever started the program.
fn tell(line: impl fmt::Display) {
    tell_as_it_is(as_started(&line.to_string()));
}

/// One with words of theirs in it. They may be gone, and what the program does goes on
/// without them.
fn tell_as_it_is(line: impl fmt::Display) {
    let _ = writeln!(io::stdout(), "{line}");
}

/// The `dardo` program.
pub fn main() -> ! {
    is_named_as_started();
    let code = match run() {
        Ok(()) => 0,
        Err(Failure::Other(why)) => {
            complain(&why);
            1
        }
        Err(Failure::Usage(why)) => {
            complain(&why);
            2
        }
    };
    leave(code)
}

fn complain(why: &str) {
    let _ = writeln!(io::stderr(), "error: {}", as_started(why));
}

fn run() -> Result<(), Failure> {
    let args: Result<Vec<String>, _> = args_os().skip(1).map(|arg| arg.into_string()).collect();
    let args = args.map_err(|arg| Failure::Usage(format!("{arg:?} is not text")))?;
    let command = args::parse(&args).map_err(Failure::Usage)?;
    let env = Env::from_process().with_vault(vault());
    match command {
        Command::Help => tell(args::HELP),
        Command::Version => tell(concat!("dardo ", env!("CARGO_PKG_VERSION"))),
        Command::Serve(serve) => serve::run(serve, env)?,
        Command::SpeechModel(action) => speech_model::run(action, env)?,
        Command::Notes(notes) => notes::run(notes, env)?,
        Command::Models(models) => models::run(models, env)?,
        Command::Use(chosen) => choose::run(chosen, env)?,
        Command::Key(key) => key::run(key, env)?,
        Command::Tried(tried) => tried::run(tried, env)?,
        Command::Doctor(doctor) => doctor::run(doctor, env)?,
        Command::Mcp => mcp::run(env)?,
    }
    Ok(())
}

/// Ends the program. The C++ of the speech models would take itself apart
/// while a model still runs on its thread, and crash. By now all that has to
/// end has ended.
pub fn leave(code: i32) -> ! {
    // SAFETY: it takes a number and does not return.
    unsafe { libc::_exit(code) }
}
