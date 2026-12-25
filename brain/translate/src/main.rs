//! For whoever writes the texts of a language. `docs/languages.md` says how it goes.

use std::path::Path;
use std::process::ExitCode;
use std::{env, fs, io};

use dardo_translate::Languages;

const TEXTS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../language/texts");
const HOW: &str = "\
dardo-translate lacks FOLDER [CODE]...  writes there, for each language, a file with what it lacks
dardo-translate put [FOLDER]            puts the files that are filled in back in their place";

fn main() -> ExitCode {
    let words: Vec<String> = env::args().skip(1).collect();
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    let done = match words[..] {
        ["lacks", folder, ref codes @ ..] => lacks(Path::new(folder), codes),
        ["put"] => put(None),
        ["put", folder] => put(Some(Path::new(folder))),
        _ => {
            eprintln!("{HOW}");
            return ExitCode::FAILURE;
        }
    };
    match done {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

/// `codes`: only these, and a variant among them is given all texts.
fn lacks(folder: &Path, codes: &[&str]) -> io::Result<bool> {
    let all = Languages::read(Path::new(TEXTS))?;
    fs::create_dir_all(folder)?;
    let meant = |code: &str| codes.is_empty() || codes.contains(&code);
    for language in all.all().iter().skip(1).filter(|language| meant(&language.code)) {
        match all.lacks(language, !codes.is_empty()) {
            Some((count, file)) => {
                fs::write(folder.join(format!("{}.toml", language.code)), file)?;
                println!("{}: {count}", language.code);
            }
            None => println!("{}: it has them all", language.code),
        }
    }
    Ok(true)
}

/// Every file is written once more, with nothing in it that English has not.
fn put(filled: Option<&Path>) -> io::Result<bool> {
    let all = Languages::read(Path::new(TEXTS))?;
    let mut is_right = true;
    for language in all.all().iter().skip(1) {
        let name = format!("{}.toml", language.code);
        let new = filled.map(|folder| folder.join(&name)).filter(|file| file.exists());
        let new = new.map_or(Ok(String::new()), fs::read_to_string)?;
        let (file, mistakes) = all.put(language, &new);
        fs::write(Path::new(TEXTS).join(name), file)?;
        for mistake in mistakes {
            is_right = false;
            eprintln!("{mistake}");
        }
    }
    let left = Languages::read(Path::new(TEXTS))?.check();
    left.iter().for_each(|mistake| eprintln!("{mistake}"));
    Ok(is_right && left.is_empty())
}
