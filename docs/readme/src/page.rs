//! Fills the page in. `{{name}}` is a text of the language, and a text may name
//! others in the same way. `{{picture NAME WIDTH}}` is a picture in both looks, and
//! the text `NAME.shows`, or else its title, is what it says to who cannot see it.
//! `{{picture NAME WIDTH OTHER}}` shows the picture OTHER on a phone. `{{moving NAME
//! WIDTH}}` is one that moves, and stands still for who wants no motion. `{{film NAME
//! WIDTH}}` is a recording, the same in both looks, and stands still on its last picture
//! for them. `{{film NAME WIDTH right}}` is one with the text at its left. `{{sign NAME}}`
//! is a small one that looks the same everywhere. `{{folded
//! `{{line NAME}}` is a text without its ends of lines, and `{{languages}}` are the links
//! to the other languages. In a text, `{root}` is the way to the root, and `{windows}` in
//! how many languages the windows of Dardo are.

use dardo_language::Written;

use crate::place;
use crate::texts::Texts;

/// The languages in which somebody speaks in the films. The others see the English ones.
const FILMED: [&str; 2] = ["en", "es"];
/// What was filmed in English only.
const ENGLISH: &str = "giraffe";

pub fn fill(page: &str, language: &str, texts: &Texts, all: &[(&str, Texts)]) -> Result<String, String> {
    let root = if language == "en" { "" } else { "../../" };
    let mut filled = page.to_owned();
    // A text may name others, and those name none.
    for _ in 0..2 {
        filled = fill_once(&filled, language, texts, all, root)?;
    }
    let windows = Written::all().count().to_string();
    Ok(filled.replace("{root}", root).replace("{windows}", &windows))
}

fn fill_once(page: &str, language: &str, texts: &Texts, all: &[(&str, Texts)], root: &str) -> Result<String, String> {
    let mut filled = String::new();
    let mut rest = page;
    while let Some((before, after)) = rest.split_once("{{") {
        let (what, after) = after.split_once("}}").ok_or("a {{ has no end")?;
        filled += before;
        filled += &match what.split(' ').collect::<Vec<_>>()[..] {
            ["languages"] => links(language, all, root),
            ["picture", name, width] => picture(name, width, language, texts, &Shown::Always)?,
            ["picture", name, width, other] => picture(name, width, language, texts, &Shown::OnPhones(other))?,
            ["moving", name, width] => picture(name, width, language, texts, &Shown::Moving)?,
            ["film", name, width] => film(name, width, "", language, texts)?,
            ["film", name, width, "right"] => film(name, width, " align=\"right\"", language, texts)?,
            ["sign", name] => sign(name, texts)?,
            ["folded", key] => folded(texts.get(key)?)?,
            ["line", key] => line(language, texts.get(key)?),
            [key] => texts.get(key)?.to_owned(),
            _ => return Err(format!("what is {what}?")),
        };
        rest = after;
    }
    Ok(filled + rest)
}

fn links(language: &str, all: &[(&str, Texts)], root: &str) -> String {
    // Between the letters of East Asia a line may end anywhere. A word joiner holds a name together.
    let whole = |name: &str| match name.contains(|letter| letter > '\u{2fff}') {
        true => name.chars().map(String::from).collect::<Vec<_>>().join("\u{2060}"),
        false => name.to_owned(),
    };
    let link = |(other, texts): &(&str, Texts)| match *other == language {
        true => format!("<b>{}</b>", whole(&texts.name)),
        false => format!("<a href=\"{root}{}\">{}</a>", place(other), whole(&texts.name)),
    };
    all.iter().map(link).collect::<Vec<_>>().join(" &nbsp; ")
}

/// When which picture is there.
enum Shown<'a> {
    Always,
    /// A phone gets the other one.
    OnPhones(&'a str),
    /// Who wants no motion gets one that stands still.
    Moving,
}

fn picture(name: &str, width: &str, language: &str, texts: &Texts, shown: &Shown) -> Result<String, String> {
    let shows = in_words(name, texts)?;
    let file = |name: &str| format!("{{root}}assets/readme/{language}/{name}");
    let dark = "prefers-color-scheme: dark";
    // The first one that is right counts.
    let both = |when: &str, light: String, in_the_dark: String| {
        format!(
            "<source media=\"({when}) and ({dark})\" srcset=\"{in_the_dark}\">\
             <source media=\"({when})\" srcset=\"{light}\">"
        )
    };
    let (first, which) = match shown {
        Shown::Always => (String::new(), ""),
        Shown::OnPhones(other) => (
            both(
                "max-width: 600px",
                file(&format!("{other}-light.webp")),
                file(&format!("{other}-dark.webp")),
            ),
            "",
        ),
        Shown::Moving => (
            both(
                "prefers-reduced-motion: reduce",
                file(&format!("{name}-light.webp")),
                file(&format!("{name}-dark.webp")),
            ),
            "-moves",
        ),
    };
    let file = file(name);
    Ok(format!(
        "<picture>{first}<source media=\"({dark})\" srcset=\"{file}-dark{which}.webp\">\
         <img src=\"{file}-light{which}.webp\" alt=\"{shows}\" width=\"{width}\"></picture>"
    ))
}

fn film(name: &str, width: &str, side: &str, language: &str, texts: &Texts) -> Result<String, String> {
    let is_spoken = FILMED.contains(&language) && name != ENGLISH;
    let spoken = if is_spoken { language } else { "en" };
    let (shows, file) = (in_words(name, texts)?, format!("{{root}}assets/readme/{spoken}/{name}"));
    Ok(format!(
        "<picture><source media=\"(prefers-reduced-motion: reduce)\" srcset=\"{file}-still.webp\">\
         <img{side} src=\"{file}.webp\" alt=\"{shows}\" width=\"{width}\"></picture>"
    ))
}

/// What a picture says to who cannot see it.
fn in_words(name: &str, texts: &Texts) -> Result<String, String> {
    let shows = texts.get(&format!("{name}.shows"));
    let shows = shows.or_else(|_| texts.get(&format!("{name}.title")))?;
    Ok(shows.replace("<br>", " "))
}

/// The word of a sign is `sign.NAME`.
fn sign(name: &str, texts: &Texts) -> Result<String, String> {
    let word = texts.get(&format!("sign.{name}"))?;
    Ok(format!(
        "<img src=\"{{root}}assets/readme/{name}.svg\" alt=\"{word}\" width=\"20\">"
    ))
}

/// A text without the ends of its lines, which only a table needs. Japanese and Chinese have no spaces.
fn line(language: &str, text: &str) -> String {
    text.replace("<br>", if ["ja", "zh"].contains(&language) { "" } else { " " })
}

/// Each part of the text begins with its question, between two stars.
fn folded(text: &str) -> Result<String, String> {
    let part = |part: &str| -> Result<String, String> {
        let (question, answer) = part
            .strip_prefix("**")
            .and_then(|part| part.split_once("**"))
            .ok_or(format!("this begins with no question: {part}"))?;
        Ok(format!(
            "<details>\n<summary><b>{question}</b></summary>\n\n{}\n\n</details>",
            answer.trim()
        ))
    };
    Ok(text.split("\n\n").map(part).collect::<Result<Vec<_>, _>>()?.join("\n"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn languages() -> Vec<(&'static str, Texts)> {
        let read = |written| Texts::read(written).unwrap();
        vec![
            (
                "en",
                read(
                    "# English\n\n## pay.title\nIt never<br>pays\n\n## more\n[More]({root}docs/more.md)\n\n\
                     ## asked\n**Why?** So.\n\n**Is it?** It is.\n\n## both.shows\n{{asked}}\n\n## sign.yes\nyes",
                ),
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
    fn a_text_names_others() {
        assert_eq!(
            filled("{{both.shows}}", 0).unwrap(),
            "**Why?** So.\n\n**Is it?** It is."
        );
    }

    #[test]
    fn a_text_stands_on_one_line() {
        assert_eq!(filled("{{pay.title}}", 0).unwrap(), "It never<br>pays");
        assert_eq!(filled("{{line pay.title}}", 0).unwrap(), "It never pays");
        assert_eq!(line("ja", "はい、<br>払って"), "はい、払って");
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
    fn a_phone_and_who_wants_no_motion_get_another_picture() {
        let one =
            |media: &str, file: &str| format!("<source media=\"{media}\" srcset=\"assets/readme/en/{file}.webp\">");
        let (still, phone) = ("(prefers-reduced-motion: reduce)", "(max-width: 600px)");
        let dark = "(prefers-color-scheme: dark)";
        for (asked, when, other, which) in [
            ("{{moving pay 830}}", still, "pay", "-moves"),
            ("{{picture pay 830 small}}", phone, "small", ""),
        ] {
            let all = [
                one(&format!("{when} and {dark}"), &format!("{other}-dark")),
                one(when, &format!("{other}-light")),
                one(dark, &format!("pay-dark{which}")),
            ];
            assert_eq!(
                filled(asked, 0).unwrap(),
                format!(
                    "<picture>{}<img src=\"assets/readme/en/pay-light{which}.webp\" alt=\"It never pays\" width=\"830\"></picture>",
                    all.concat()
                )
            );
        }
    }

    #[test]
    fn a_film_stands_still_for_who_wants_no_motion() {
        assert_eq!(
            filled("{{film pay 400}}", 1).unwrap(),
            "<picture><source media=\"(prefers-reduced-motion: reduce)\" srcset=\"../../assets/readme/es/pay-still.webp\">\
             <img src=\"../../assets/readme/es/pay.webp\" alt=\"No paga\" width=\"400\"></picture>"
        );
    }

    #[test]
    fn a_language_without_films_shows_the_english_ones_in_its_own_words() {
        let french = Texts::read("# Français\n\n## pay.shows\nNe paie pas").unwrap();
        let shown = fill("{{film pay 400}}", "fr", &french, &[]).unwrap();
        assert!(
            shown.contains("src=\"../../assets/readme/en/pay.webp\" alt=\"Ne paie pas\""),
            "{shown}"
        );
        assert!(!shown.contains("/fr/"), "{shown}");
    }

    #[test]
    fn a_film_in_english_only_stands_beside_the_text() {
        let spanish = Texts::read("# Español\n\n## giraffe.shows\nUna jirafa").unwrap();
        let shown = fill("{{film giraffe 38% right}}", "es", &spanish, &[]).unwrap();
        let film = "<img align=\"right\" src=\"../../assets/readme/en/giraffe.webp\" alt=\"Una jirafa\" width=\"38%\">";
        assert!(shown.contains(film), "{shown}");
    }

    #[test]
    fn a_question_unfolds_its_answer_and_a_sign_has_a_word() {
        assert_eq!(
            filled("{{folded asked}}", 0).unwrap(),
            "<details>\n<summary><b>Why?</b></summary>\n\nSo.\n\n</details>\n\
             <details>\n<summary><b>Is it?</b></summary>\n\nIt is.\n\n</details>"
        );
        assert!(filled("{{folded more}}", 0).is_err());
        assert_eq!(
            filled("{{sign yes}}", 0).unwrap(),
            "<img src=\"assets/readme/yes.svg\" alt=\"yes\" width=\"20\">"
        );
    }

    #[test]
    fn the_other_languages_are_links() {
        assert_eq!(
            filled("{{languages}}", 1).unwrap(),
            "<a href=\"../../README.md\">English</a> &nbsp; <b>Español</b>"
        );
        let all = [("ja", Texts::read("# 日本語\n\n## more\nもっと").unwrap())];
        let page = fill("{{languages}}", "ja", &all[0].1, &all).unwrap();
        assert_eq!(page, "<b>日\u{2060}本\u{2060}語</b>");
    }
}
