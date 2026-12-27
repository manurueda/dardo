//! Puts the README together: one page, and a file of texts for each language.
//!
//! `cargo run -p dardo-readme` writes `README.md`, `README.LANGUAGE.md` beside
//! the texts, and the chart of the stars. `cargo run -p dardo-readme -- words es`
//! says the words of one language as the pictures read them.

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
fn pages(stars: &Stars) -> Result<Vec<(String, String)>, String> {
    let template = include_str!("../page.md");
    let (many, day) = (stars.all().to_string(), stars.until());
    let languages: Vec<(&str, Texts)> = LANGUAGES
        .iter()
        .map(|language| Ok((*language, read(language)?)))
        .collect::<Result<_, String>>()?;
    languages
        .iter()
        .map(|(language, texts)| {
            let page = page::fill(template, language, texts, &languages);
            let page = page.map_err(|why| format!("{language}: {why}"))?;
            Ok((place(language), page.replace("{stars}", &many).replace("{day}", &day)))
        })
        .collect()
}

fn stars() -> Result<Stars, String> {
    let file = root().join("docs/readme/stars.txt");
    let written = fs::read_to_string(&file).map_err(|why| format!("{}: {why}", file.display()))?;
    Stars::read(&written)
}

/// Every file as it has to be, with its place: the pages, and the chart in both looks.
fn files() -> Result<Vec<(String, String)>, String> {
    let stars = stars()?;
    let mut files = pages(&stars)?;
    files.push(("assets/stars-light.svg".into(), stars.draw(false)));
    files.push(("assets/stars-dark.svg".into(), stars.draw(true)));
    Ok(files)
}

fn write() -> Result<(), String> {
    for (place, page) in files()? {
        fs::write(root().join(&place), page).map_err(|why: io::Error| format!("{place}: {why}"))?;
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
        _ => Err("say nothing, or: words LANGUAGE".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_files_are_as_the_texts_and_the_stars_say() {
        for (place, page) in files().unwrap() {
            let written = fs::read_to_string(root().join(&place)).unwrap_or_default();
            assert!(written == page, "{place} is old: cargo run -p dardo-readme");
        }
    }

    #[test]
    fn every_picture_is_there() {
        for (place, page) in pages(&stars().unwrap()).unwrap() {
            let beside = root().join(&place);
            // GitHub keeps the film at the top: its address is no file of ours.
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
}
