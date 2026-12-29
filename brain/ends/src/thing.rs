//! What somebody waits for, in words by which it is found again after a
//! restart.

use std::fmt::{self, Display, Formatter};
use std::str::FromStr;

/// A program that runs. Its number is given to another one later, so the
/// moment when it began goes with it, in microseconds since 1970.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Born {
    pub pid: i32,
    pub at: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Thing {
    /// A file that a program still writes, by its number on the disk and
    /// where it was last.
    Download {
        by: Born,
        file: u64,
        path: String,
    },
    /// What a shell waits for: one program, or several with pipes between
    /// them.
    Command {
        shell: Born,
        programs: Vec<Born>,
    },
    Program(Born),
    /// A tab, or a window without any, by the words of its title without what
    /// moves in it.
    Tab {
        app: Born,
        words: String,
    },
}

impl Display for Born {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        write!(f, "{}@{}", self.pid, self.at)
    }
}

impl Display for Thing {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Thing::Download { by, file, path } => write!(f, "download {by} {file} {path}"),
            Thing::Command { shell, programs } => {
                write!(f, "command {shell}")?;
                programs.iter().try_for_each(|one| write!(f, " {one}"))
            }
            Thing::Program(one) => write!(f, "program {one}"),
            Thing::Tab { app, words } => write!(f, "tab {app} {words}"),
        }
    }
}

/// Nobody can say what it was, as when another version wrote it down.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Unknown;

impl FromStr for Born {
    type Err = Unknown;

    fn from_str(text: &str) -> Result<Born, Unknown> {
        let (pid, at) = text.split_once('@').ok_or(Unknown)?;
        let (pid, at) = (pid.parse().map_err(|_| Unknown)?, at.parse().map_err(|_| Unknown)?);
        Ok(Born { pid, at })
    }
}

impl FromStr for Thing {
    type Err = Unknown;

    fn from_str(text: &str) -> Result<Thing, Unknown> {
        let (kind, rest) = text.split_once(' ').ok_or(Unknown)?;
        let (first, rest) = rest.split_once(' ').unwrap_or((rest, ""));
        let first: Born = first.parse()?;
        Ok(match (kind, rest) {
            ("download", rest) => {
                let (file, path) = rest.split_once(' ').ok_or(Unknown)?;
                Thing::Download {
                    by: first,
                    file: file.parse().map_err(|_| Unknown)?,
                    path: path.to_owned(),
                }
            }
            ("command", rest) => {
                let programs: Result<Vec<Born>, Unknown> = rest.split(' ').map(str::parse).collect();
                Thing::Command {
                    shell: first,
                    programs: programs?,
                }
            }
            ("program", "") => Thing::Program(first),
            ("tab", words) => Thing::Tab {
                app: first,
                words: words.to_owned(),
            },
            _ => return Err(Unknown),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_comes_back_as_it_was_written() {
        let one = |pid| Born {
            pid,
            at: 1_798_300_000_123_456,
        };
        let all = [
            Thing::Download {
                by: one(512),
                file: 88_123,
                path: "/Downloads/The report  2.pdf.crdownload".into(),
            },
            Thing::Command {
                shell: one(733),
                programs: vec![one(740), one(741)],
            },
            Thing::Program(one(740)),
            Thing::Tab {
                app: one(512),
                words: "Fix the tests — part 2".into(),
            },
            Thing::Tab {
                app: one(512),
                words: String::new(),
            },
        ];
        for thing in all {
            assert_eq!(thing.to_string().parse(), Ok(thing));
        }
    }

    #[test]
    fn what_nobody_can_read_is_unknown() {
        for text in [
            "",
            "download",
            "download 512",
            "download 512@1 /report.pdf",
            "command 512@1",
            "command 512@1 cargo",
            "program 512",
            "program 512@1 cargo",
            "upload 512@1 7 /report.pdf",
        ] {
            assert_eq!(text.parse::<Thing>(), Err(Unknown), "{text:?}");
        }
    }
}
