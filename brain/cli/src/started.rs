//! What starts this program in a terminal, for the lines that tell somebody what to type. It is
//! `dardo` only where they have such a command: on a Mac it is the whole path, and `./dardo` in
//! the folder that they unpacked.

use std::env::args_os;
use std::ffi::OsString;
use std::path::Path;
use std::sync::OnceLock;

use dardo_providers::typed_path;

static STARTED: OnceLock<&'static str> = OnceLock::new();

/// For a program of ours that begins: from now on its lines name it as the user did.
pub fn is_named_as_started() {
    if let Some(first) = args_os().next().filter(|first| !first.is_empty()) {
        let _ = STARTED.set(typed(first));
    }
}

pub fn command() -> &'static str {
    STARTED.get().copied().unwrap_or("dardo")
}

/// What a line of ours says to type, in the words that start it here.
pub fn as_started(line: &str) -> String {
    named(line, command())
}

fn typed(first: OsString) -> &'static str {
    match first.to_string_lossy() {
        first if cfg!(windows) && first.contains(' ') => format!("\"{first}\"").leak(),
        first if cfg!(windows) => first.into_owned().leak(),
        first => typed_path(Path::new(&*first)),
    }
}

/// In a sentence its name has a capital, and in the name of a file something stands around it.
fn named(line: &str, command: &str) -> String {
    let mut named = String::with_capacity(line.len());
    let mut done = 0;
    for (at, name) in line.match_indices("dardo") {
        let end = at + name.len();
        let is_within = |c: char| c.is_alphanumeric() || r"./\-_".contains(c);
        let is_typed = matches!(&line.as_bytes()[end..], [b' ', b'a'..=b'z' | b'-', ..]);
        if is_typed && !line[..at].ends_with(is_within) {
            named.extend([&line[done..at], command]);
            done = end;
        }
    }
    named + &line[done..]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_they_are_to_type_begins_as_they_began() {
        let there = r"/Applications/Free\ Fall.app/Contents/MacOS/Dardo";
        for command in ["./dardo", there, r#""C:\Free Fall\dardo.exe""#] {
            for (line, named_so) in [
                ("dardo models", "COMMAND models"),
                ("To think with it: dardo use groq", "To think with it: COMMAND use groq"),
                (
                    "no Groq API key (dardo key groq, or set GROQ_API_KEY)",
                    "no Groq API key (COMMAND key groq, or set GROQ_API_KEY)",
                ),
                (
                    "Type “dardo key openai” in a terminal, then start Dardo again.",
                    "Type “COMMAND key openai” in a terminal, then start Dardo again.",
                ),
                (
                    "First dardo key groq, then dardo use groq",
                    "First COMMAND key groq, then COMMAND use groq",
                ),
                (
                    "there is no option --x: see dardo --help",
                    "there is no option --x: see COMMAND --help",
                ),
            ] {
                assert_eq!(named(line, command), named_so.replace("COMMAND", command));
            }
            for line in [
                "",
                "dardo 0.6.0",
                "usage: dardo <command> [options]",
                "From now on groq:m thinks for Dardo.",
                "Settings come from ~/.config/dardo/config.toml and ./dardo.toml",
                "It is ./dardo key groq already",
                r"It is C:\apps\dardo key groq already",
            ] {
                assert_eq!(named(line, command), line);
            }
        }
    }

    #[test]
    fn a_shell_reads_it_as_one_word() {
        for (first, on_windows, elsewhere) in [
            ("dardo", "dardo", "dardo"),
            ("./dardo", "./dardo", "./dardo"),
            ("/free fall/dardo", "\"/free fall/dardo\"", r"/free\ fall/dardo"),
        ] {
            let expected = if cfg!(windows) { on_windows } else { elsewhere };
            assert_eq!(typed(first.into()), expected);
        }
    }

    /// Whoever only tests them did not start them.
    #[test]
    fn it_is_dardo_until_a_program_says_so() {
        assert_eq!((command(), as_started("dardo use")), ("dardo", "dardo use".into()));
    }
}
