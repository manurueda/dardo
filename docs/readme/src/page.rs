//! Fills the page in. `{{name}}` is a text of the language. `{{picture NAME
//! WIDTH}}` is a picture in both looks, and the text `NAME.shows`, or else its
//! title, is what it says to who cannot see it. `{{film NAME WIDTH}}` is a picture
//! that moves, with the one that it ends with for who wants no motion.
//! `{{languages}}` are the links to the other languages. In a text, `{root}` is the
//! way to the root.

use crate::place;
use crate::texts::Texts;

/// The languages in which somebody speaks in the films. The others see the English ones.
const FILMED: [&str; 2] = ["en", "es"];

pub fn fill(page: &str, language: &str, texts: &Texts, all: &[(&str, Texts)]) -> Result<String, String> {
    let root = if language == "en" { "" } else { "../../" };
    let mut filled = String::new();
    let mut rest = page;
    while let Some((before, after)) = rest.split_once("{{") {
        let (what, after) = after.split_once("}}").ok_or("a {{ has no end")?;
        filled += before;
        filled += &match what.split(' ').collect::<Vec<_>>()[..] {
            ["languages"] => links(language, all, root),
            ["picture", name, width] => picture(name, width, language, texts)?,
            ["film", name, width] => film(name, width, language, texts)?,
            [key] => texts.get(key)?.to_owned(),
            _ => return Err(format!("what is {what}?")),
        };
        rest = after;
    }
    Ok((filled + rest).replace("{root}", root))
}

fn links(language: &str, all: &[(&str, Texts)], root: &str) -> String {
    let link = |(other, texts): &(&str, Texts)| match *other == language {
        true => format!("<b>{}</b>", texts.name),
        false => format!("<a href=\"{root}{}\">{}</a>", place(other), texts.name),
    };
    all.iter().map(link).collect::<Vec<_>>().join(" &nbsp; ")
}

fn picture(name: &str, width: &str, language: &str, texts: &Texts) -> Result<String, String> {
    let (shows, file) = (
        in_words(name, texts)?,
        format!("{{root}}assets/readme/{language}/{name}"),
    );
    Ok(format!(
        "<picture><source media=\"(prefers-color-scheme: dark)\" srcset=\"{file}-dark.webp\">\
         <img src=\"{file}-light.webp\" alt=\"{shows}\" width=\"{width}\"></picture>"
    ))
}

fn film(name: &str, width: &str, language: &str, texts: &Texts) -> Result<String, String> {
    let spoken = if FILMED.contains(&language) { language } else { "en" };
    let (shows, file) = (in_words(name, texts)?, format!("{{root}}assets/readme/{spoken}/{name}"));
    Ok(format!(
        "<picture><source media=\"(prefers-reduced-motion: reduce)\" srcset=\"{file}-still.webp\">\
         <img src=\"{file}.webp\" alt=\"{shows}\" width=\"{width}\"></picture>"
    ))
}

/// What a picture says to who cannot see it.
fn in_words(name: &str, texts: &Texts) -> Result<String, String> {
    let shows = texts.get(&format!("{name}.shows"));
    let shows = shows.or_else(|_| texts.get(&format!("{name}.title")))?;
    Ok(shows.replace("<br>", " "))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn languages() -> Vec<(&'static str, Texts)> {
        let read = |written| Texts::read(written).unwrap();
        vec![
            (
                "en",
                read("# English\n\n## pay.title\nIt never<br>pays\n\n## more\n[More]({root}docs/more.md)"),
            ),
            (
                "es",
                read("# Español\n\n## pay.title\nNo<br>paga\n\n## more\n[Más]({root}docs/more.md)"),
            ),
        ]
    }

    fn filled(page: &str, language: usize) -> Result<String, String> {
        let all = languages();
        fill(page, all[language].0, &all[language].1, &all)
    }

    #[test]
    fn a_name_becomes_its_text_and_the_way_to_the_root_is_right() {
        assert_eq!(filled("# {{more}}.", 0).unwrap(), "# [More](docs/more.md).");
        assert_eq!(filled("# {{more}}.", 1).unwrap(), "# [Más](../../docs/more.md).");
        assert_eq!(filled("{{less}}", 0), Err("no text is called less".into()));
        assert_eq!(filled("{{more", 0), Err("a {{ has no end".into()));
    }

    #[test]
    fn a_picture_has_both_looks_and_its_title_in_words() {
        assert_eq!(
            filled("{{picture pay 830}}", 1).unwrap(),
            "<picture><source media=\"(prefers-color-scheme: dark)\" srcset=\"../../assets/readme/es/pay-dark.webp\">\
             <img src=\"../../assets/readme/es/pay-light.webp\" alt=\"No paga\" width=\"830\"></picture>"
        );
    }

    #[test]
    fn a_film_stands_still_for_who_wants_no_motion() {
        assert_eq!(
            filled("{{film pay 410}}", 1).unwrap(),
            "<picture><source media=\"(prefers-reduced-motion: reduce)\" srcset=\"../../assets/readme/es/pay-still.webp\">\
             <img src=\"../../assets/readme/es/pay.webp\" alt=\"No paga\" width=\"410\"></picture>"
        );
    }

    #[test]
    fn a_language_without_films_shows_the_english_ones_in_its_own_words() {
        let french = Texts::read("# Français\n\n## pay.shows\nNe paie pas").unwrap();
        let shown = fill("{{film pay 410}}", "fr", &french, &[]).unwrap();
        assert!(
            shown.contains("src=\"../../assets/readme/en/pay.webp\" alt=\"Ne paie pas\""),
            "{shown}"
        );
        assert!(!shown.contains("/fr/"), "{shown}");
    }

    #[test]
    fn the_other_languages_are_links() {
        assert_eq!(
            filled("{{languages}}", 1).unwrap(),
            "<a href=\"../../README.md\">English</a> &nbsp; <b>Español</b>"
        );
    }
}
