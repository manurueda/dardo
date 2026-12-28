//! What the files of a crate say of whose work it is.

use std::path::{Path, PathBuf};
use std::{fs, io};

/// What a file is called that is there for that alone.
const NAMES: [&str; 7] = [
    "authors",
    "copying",
    "copyright",
    "licen",
    "notice",
    "third_party",
    "third-party",
];
const SOURCES: [&str; 5] = [".c", ".cc", ".h", ".rs", ".s"];
/// Of these folders nothing gets into a program.
const LEFT_OUT: [&str; 5] = ["benches", "examples", "out", "target", "tests"];
/// A comment with one of these is a whole license.
const GRANTS: [&str; 3] = [
    "permission is hereby granted",
    "permission to use, copy, modify",
    "redistribution and use in source and binary forms",
];

pub struct Found {
    /// Where it was, as seen from the folder of the crate.
    pub folder: PathBuf,
    /// Whether it is a file for that alone, and not the comment that a source file begins with.
    pub file: bool,
    pub text: String,
}

pub fn of(crate_folder: &Path) -> io::Result<Vec<Found>> {
    let mut found = Vec::new();
    look(crate_folder, Path::new(""), &mut found)?;
    Ok(found)
}

fn look(crate_folder: &Path, folder: &Path, found: &mut Vec<Found>) -> io::Result<()> {
    let inside = fs::read_dir(crate_folder.join(folder))?.map(|one| Ok(one?.path()));
    let mut inside = inside.collect::<io::Result<Vec<_>>>()?;
    inside.sort();
    for path in inside {
        let name = path.file_name().unwrap_or_default().to_string_lossy().to_lowercase();
        let source = SOURCES.iter().any(|end| name.ends_with(end));
        if path.is_dir() {
            if !LEFT_OUT.contains(&name.as_str()) {
                look(crate_folder, &folder.join(path.file_name().unwrap_or_default()), found)?;
            }
        } else if source || is_for_that(&name) {
            let whole = String::from_utf8_lossy(&fs::read(&path)?).into_owned();
            let text = if source { opening(&whole) } else { whole };
            if !source || grants(&text) {
                found.push(Found {
                    folder: folder.into(),
                    file: !source,
                    text,
                });
            }
        }
    }
    Ok(())
}

/// By its name in small letters. `OFL.txt` is the license of a font.
fn is_for_that(name: &str) -> bool {
    name.starts_with("ofl") || NAMES.iter().any(|part| name.contains(part))
}

/// The comment that a source file begins with, without its signs.
fn opening(source: &str) -> String {
    let source = source.trim_start();
    let lines: Vec<&str> = match source.strip_prefix("/*") {
        Some(rest) => rest.split("*/").next().unwrap_or_default().lines().collect(),
        None => source.lines().take_while(|line| line.starts_with("//")).collect(),
    };
    let bare = |line: &str| {
        let line = line.trim().trim_start_matches(['/', '*', '!']);
        line.strip_prefix(' ').unwrap_or(line).to_string()
    };
    lines.into_iter().map(bare).collect::<Vec<_>>().join("\n")
}

fn grants(comment: &str) -> bool {
    let words = comment.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase();
    GRANTS.iter().any(|grant| words.contains(grant))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_license_goes_by_its_name() {
        for name in [
            "license-mit",
            "licence",
            "unlicense",
            "copying",
            "copyright.md",
            "third_party",
            "ofl.txt",
            "notice",
        ] {
            assert!(is_for_that(name), "{name}");
        }
        for name in ["readme.md", "cargo.toml", "profile.txt"] {
            assert!(!is_for_that(name), "{name}");
        }
    }

    #[test]
    fn a_source_file_can_begin_with_a_license() {
        let slashes = "// Copyright Ada\n//\n// Permission is hereby\n// granted\n\n//! What it does.\nfn one() {}\n";
        let stars = "/*\n * Copyright Ada\n *\n * Permission is hereby\n * granted */\nfn one() {}\n";
        assert_eq!(opening(slashes), "Copyright Ada\n\nPermission is hereby\ngranted");
        assert_eq!(opening(stars).trim(), "Copyright Ada\n\nPermission is hereby\ngranted");
        assert!(grants(&opening(slashes)) && grants(&opening(stars)));
        assert!(!grants(&opening("// Copyright Ada. See LICENSE.\nfn one() {}\n")));
        assert_eq!(opening("fn one() {} // Permission is hereby granted"), "");
    }
}
