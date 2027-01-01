//! Puts the README together: one page, and a file of texts for each language.
//!
//! `cargo run -p dardo-readme` writes `README.md`, and `README.LANGUAGE.md` beside the
//! texts. `cargo run -p dardo-readme -- words es` says the words of one language as the
//! pictures read them, and `cargo run -p dardo-readme -- stars FOLDER` draws the chart
//! of the stars that `FOLDER/stars.txt` has, beside it.

mod page;
mod stars;
mod texts;

use std::path::{Path, PathBuf};
use std::{env, fs, io};

use stars::Stars;
use texts::Texts;

/// The languages, in the order of the links at the top.
const LANGUAGES: [&str; 9] = ["en", "es", "fr", "de", "it", "pt", "ja", "ko", "zh"];

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Where the page of a language is, as seen from the root.
fn place(language: &str) -> String {
    match language {
        "en" => "README.md".into(),
        other => format!("docs/readme/README.{other}.md"),
    }
}

fn read(language: &str) -> Result<Texts, String> {
    let file = root().join(format!("docs/readme/texts/{language}.md"));
    let written = fs::read_to_string(&file).map_err(|why| format!("{}: {why}", file.display()))?;
    Texts::read(&written).map_err(|why| format!("{language}: {why}"))
}

/// Every page as it has to be, with its place.
fn pages() -> Result<Vec<(String, String)>, String> {
    let template = include_str!("../page.md");
    let languages: Vec<(&str, Texts)> = LANGUAGES
        .iter()
        .map(|language| Ok((*language, read(language)?)))
        .collect::<Result<_, String>>()?;
    languages
        .iter()
        .map(|(language, texts)| {
            let page = page::fill(template, language, texts, &languages);
            Ok((place(language), page.map_err(|why| format!("{language}: {why}"))?))
        })
        .collect()
}

/// The chart in both looks, from the hours in the same folder.
fn stars(folder: &Path) -> Result<(), String> {
    let file = folder.join("stars.txt");
    let written = fs::read_to_string(&file).map_err(|why| format!("{}: {why}", file.display()))?;
    let stars = Stars::read(&written)?;
    for (name, dark) in [("stars-light.svg", false), ("stars-dark.svg", true)] {
        fs::write(folder.join(name), stars.draw(dark)).map_err(|why| format!("{name}: {why}"))?;
    }
    Ok(())
}

fn write() -> Result<(), String> {
    for (place, file) in pages()? {
        fs::write(root().join(&place), file).map_err(|why: io::Error| format!("{place}: {why}"))?;
    }
    Ok(())
}

fn main() -> Result<(), String> {
    let asked: Vec<String> = env::args().skip(1).collect();
    match asked.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        [] => write(),
        ["words", language] => {
            println!("window.TEXT = {};", read(language)?.as_json());
            Ok(())
        }
        ["stars", folder] => stars(Path::new(folder)),
        _ => Err("say nothing, or: words LANGUAGE, or: stars FOLDER".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pages_are_as_they_are_written_here() {
        for (place, file) in pages().unwrap() {
            let written = fs::read_to_string(root().join(&place)).unwrap_or_default();
            assert!(written == file, "{place} is old: cargo run -p dardo-readme");
        }
    }

    #[test]
    fn every_picture_is_there() {
        for (place, page) in pages().unwrap() {
            let beside = root().join(&place);
            // GitHub keeps the film at the top, and the chart is on a branch of its own: neither is a file here.
            let named = page.split(['"', '\n']).filter(|part| part.contains("assets/"));
            for name in named.filter(|name| !name.starts_with("https://")) {
                let file = beside.with_file_name(name);
                assert!(file.is_file(), "{place}: {name}: docs/readme/pictures.sh");
            }
        }
    }

    #[test]
    fn every_language_has_the_same_texts() {
        let english = read("en").unwrap();
        for language in LANGUAGES {
            let texts = read(language).unwrap();
            assert_eq!(texts.keys(), english.keys(), "{language}");
        }
    }

    /// It is written by hand in each of them, and each writes the unit its own way.
    #[test]
    fn every_language_says_how_large_the_program_is() {
        let size = |language: &str| {
            let texts = read(language).unwrap();
            let said = texts.get("inside.is.with").unwrap();
            let mut numbers = said.split(|letter: char| !letter.is_ascii_digit());
            numbers.find(|number| !number.is_empty()).map(str::to_owned)
        };
        for language in LANGUAGES {
            assert_eq!(size(language), size("en"), "{language}");
        }
    }
}
