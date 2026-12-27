//! Fills the page in. `{{name}}` is a text of the language. `{{picture NAME
//! WIDTH}}` is a picture in both looks, and the text `NAME.shows`, or else its
//! title, is what it says to who cannot see it. `{{moving NAME WIDTH}}` is one that
//! moves, and stands still for who wants no motion. `{{film NAME WIDTH}}` is a recording,
//! the same in both looks, and stands still on its last picture for them. `{{languages}}`
//! are the links to the other languages. In a text, `{root}` is the way to the root, and
//! `{windows}` in how many languages the windows of Dardo are.

use dardo_language::Written;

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
            ["picture", name, width] => picture(name, width, language, texts, false)?,
            ["moving", name, width] => picture(name, width, language, texts, true)?,
            ["film", name, width] => film(name, width, language, texts)?,
            [key] => texts.get(key)?.to_owned(),
            _ => return Err(format!("what is {what}?")),
        };
        rest = after;
    }
    let windows = Written::all().count().to_string();
    Ok((filled + rest).replace("{root}", root).replace("{windows}", &windows))
}

fn links(language: &str, all: &[(&str, Texts)], root: &str) -> String {
    let link = |(other, texts): &(&str, Texts)| match *other == language {
        true => format!("<b>{}</b>", texts.name),
        false => format!("<a href=\"{root}{}\">{}</a>", place(other), texts.name),
    };
    all.iter().map(link).collect::<Vec<_>>().join(" &nbsp; ")
}

fn picture(name: &str, width: &str, language: &str, texts: &Texts, moves: bool) -> Result<String, String> {
    let (shows, file) = (
        in_words(name, texts)?,
        format!("{{root}}assets/readme/{language}/{name}"),
    );
    let dark = "prefers-color-scheme: dark";
    // The first one that is right counts.
    let still = match moves {
        true => format!(
            "<source media=\"(prefers-reduced-motion: reduce) and ({dark})\" srcset=\"{file}-dark.webp\">\
             <source media=\"(prefers-reduced-motion: reduce)\" srcset=\"{file}-light.webp\">"
        ),
        false => String::new(),
    };
    let which = if moves { "-moves" } else { "" };
    Ok(format!(
        "<picture>{still}<source media=\"({dark})\" srcset=\"{file}-dark{which}.webp\">\
         <img src=\"{file}-light{which}.webp\" alt=\"{shows}\" width=\"{width}\"></picture>"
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
    fn the_languages_of_the_windows_are_counted() {
        let english = Texts::read("# English\n\n## windows\nIn {windows} languages").unwrap();
        let all = [("en", english)];
        let page = fill("{{windows}}.", "en", &all[0].1, &all).unwrap();
        assert_eq!(page, format!("In {} languages.", Written::all().count()));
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
    fn one_that_moves_stands_still_for_who_wants_no_motion() {
        let one =
            |media: &str, file: &str| format!("<source media=\"{media}\" srcset=\"assets/readme/en/{file}.webp\">");
        let still = "(prefers-reduced-motion: reduce)";
        let dark = "(prefers-color-scheme: dark)";
        let all = [
            one(&format!("{still} and {dark}"), "pay-dark"),
            one(still, "pay-light"),
            one(dark, "pay-dark-moves"),
        ];
        assert_eq!(
            filled("{{moving pay 830}}", 0).unwrap(),
            format!(
                "<picture>{}<img src=\"assets/readme/en/pay-light-moves.webp\" alt=\"It never pays\" width=\"830\"></picture>",
                all.concat()
            )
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
