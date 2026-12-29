//! What one hears of a written answer: its words, short, without signs, links or code. Of a password, a card or a code
//! nothing at all: somebody else may be in the room.

use dardo_kernel::redact::is_never_kept;
use dardo_text::sentences::sentences;
use dardo_text::tongue::Tongue;

/// In letters, about twenty seconds. All of it is on the screen.
const MOST: usize = 300;
/// What was said is over with one of these.
const ENDS: &str = ".,;:!?…。！？؟।";

/// `None`: nothing of it is for the ear.
pub fn to_say(text: &str, tongue: Tongue) -> Option<String> {
    let words = without_signs(text);
    if is_never_kept(&words) {
        return None;
    }
    let mut said = String::new();
    for sentence in sentences(&words, tongue) {
        if said.is_empty() {
            said = cut(sentence);
        } else if said.chars().count() + sentence.chars().count() < MOST {
            said = said + " " + sentence;
        } else {
            break;
        }
    }
    (!said.is_empty()).then_some(said)
}

/// A sentence, no longer than all may be.
fn cut(sentence: &str) -> String {
    let Some((end, _)) = sentence.char_indices().nth(MOST) else {
        return sentence.into();
    };
    let part = &sentence[..end];
    let end = part.rfind([',', ';', ':']).or_else(|| part.rfind(' ')).unwrap_or(end);
    format!("{}.", &part[..end])
}

fn without_signs(text: &str) -> String {
    let (mut said, mut is_code) = (String::new(), false);
    for line in text.lines().map(str::trim) {
        let is_edge = line.starts_with("```");
        is_code ^= is_edge;
        // A table is something to look at.
        if is_edge || is_code || line.starts_with('|') {
            continue;
        }
        let (line, is_new) = without_its_sign(line);
        let words = words(&without_code(&without_links(line)));
        if !words.contains(char::is_alphanumeric) {
            continue;
        }
        if !said.is_empty() {
            let goes_on = !is_new && words.starts_with(char::is_lowercase);
            let is_over = said
                .trim_end_matches(|c| "\"'”’»)]".contains(c))
                .ends_with(|c| ENDS.contains(c));
            said.push_str(if goes_on || is_over { " " } else { ". " });
        }
        said.push_str(&words);
    }
    said
}

/// Of a heading or of a line in a list, and whether it is one.
fn without_its_sign(line: &str) -> (&str, bool) {
    let (sign, words) = line.split_once(char::is_whitespace).unwrap_or((line, ""));
    let is_number = || {
        sign.strip_suffix(['.', ')'])
            .is_some_and(|number| number.parse::<u8>().is_ok())
    };
    if matches!(sign, "-" | "*" | "+" | "•" | ">") || sign.chars().all(|c| c == '#') || is_number() {
        // What there is to do can have a box.
        let done = ["[ ] ", "[x] "].iter().find_map(|sign| words.strip_prefix(sign));
        return (done.unwrap_or(words), true);
    }
    (line, false)
}

/// "[words](address)" is its words, and a picture is nothing.
fn without_links(line: &str) -> String {
    let (mut said, mut rest) = (String::new(), line);
    while let Some((before, after)) = rest.split_once("](") {
        let (Some(from), Some((_, next))) = (before.rfind('['), after.split_once(')')) else {
            break;
        };
        let (before, words) = (&before[..from], &before[from + 1..]);
        said.push_str(before.trim_end_matches('!'));
        // "[1](address)" says where it is from.
        if !before.ends_with('!') && words.contains(char::is_alphabetic) {
            said.push_str(words);
        }
        rest = next;
    }
    said + rest
}

/// The name of a file or of a button stays.
fn without_code(line: &str) -> String {
    let parts: Vec<&str> = line.split('`').collect();
    let is_code = |at: usize| at % 2 == 1 && at + 1 < parts.len();
    let is_name = |part: &str| part.chars().all(|c| c.is_alphanumeric() || " ./~-_'’".contains(c));
    let stays = |(at, part): (usize, &&str)| (!is_code(at) || is_name(part)).then(|| part.to_string());
    parts.iter().enumerate().filter_map(stays).collect()
}

fn words(line: &str) -> String {
    let mut said = String::new();
    for word in line.split_whitespace().map(word) {
        // Between two parts of a sentence there is a pause.
        let word = if matches!(&*word, "—" | "–" | "-" | "·") {
            ","
        } else {
            &*word
        };
        let is_mark = word.chars().all(|c| ENDS.contains(c));
        if is_mark && said.ends_with(|c| ENDS.contains(c)) {
            continue;
        }
        if !is_mark && !said.is_empty() {
            said.push(' ');
        }
        said.push_str(word);
    }
    said
}

/// Of a path the end, and of an address nothing.
fn word(word: &str) -> String {
    let core = word.trim_matches(|c: char| !c.is_alphanumeric() && !"/~".contains(c));
    let last = core.trim_end_matches('/').rsplit('/').next().unwrap_or_default();
    let is_file = || core.contains('/') && last.rsplit_once('.').is_some_and(|(_, kind)| is_word(kind));
    let heard = match () {
        () if is_address(core) => "",
        () if core.starts_with("~/") || core.starts_with('/') || is_file() => last,
        () => core,
    };
    // Inside a word it stands between two, and around one it is a sign.
    let heard = heard.replace('_', " ");
    let word = word.replacen(core, &heard, 1);
    let word = word.replace('→', "–").replace(is_sign, "");
    // They stood around the address.
    ["()", "[]", "«»", "“”", "\"\""]
        .iter()
        .fold(word, |word, empty| word.replace(empty, ""))
}

fn is_address(word: &str) -> bool {
    let is_site = |(site, _): (&str, &str)| site.rsplit_once('.').is_some_and(|(_, last)| is_word(last));
    let starts = ["www.", "mailto:"].iter().any(|start| word.starts_with(start));
    word.contains("://") || starts || word.split_once('/').is_some_and(is_site)
}

fn is_word(text: &str) -> bool {
    text.chars().all(char::is_alphabetic) && !text.is_empty()
}

/// Nobody says it, or a voice says its name: "smiling face".
fn is_sign(c: char) -> bool {
    match c {
        // What keys are called.
        '⌘' | '⌥' | '⌃' | '⇧' => false,
        '*' | '_' | '#' | '~' | '^' | '|' | '\\' | '<' | '>' | '•' => true,
        '\u{2190}'..='\u{21ff}' | '\u{2300}'..='\u{27bf}' | '\u{2900}'..='\u{2bff}' => true,
        '\u{fe00}'..='\u{fe0f}' | '\u{1f000}'..='\u{1faff}' | '\u{e0000}'..='\u{e007f}' => true,
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn said(text: &str) -> String {
        to_say(text, Tongue::SPANISH).unwrap_or_default()
    }

    #[test]
    fn a_plain_answer_is_said_as_it_is() {
        for text in [
            "Ya he mandado el mensaje a Ana.",
            "Son las 8:05, y el tren sale a las 9:30 (vía 4).",
            "¿Lo envío a ana@example.com?",
            "Cuesta 23,50 € y/o 25 $.",
            "Pulsa ⌘S para guardarlo.",
        ] {
            assert_eq!(said(text), text);
        }
    }

    #[test]
    fn nobody_hears_signs_links_or_code() {
        for (text, heard) in [
            ("**Listo**: he creado _la nota_ 🎉", "Listo: he creado la nota"),
            (
                "## Trenes\n- El de las *8*\n- El de las 9\n",
                "Trenes. El de las 8. El de las 9",
            ),
            ("1. Abre Ajustes\n2) Pulsa Red", "Abre Ajustes. Pulsa Red"),
            ("- [x] Llamar a Nora\n- [ ] Comprar pan", "Llamar a Nora. Comprar pan"),
            (
                "Está en [la página de Renfe](https://example.com/a?b=1).",
                "Está en la página de Renfe.",
            ),
            (
                "Lo dice su web (https://example.com/a) [1](https://example.com).",
                "Lo dice su web.",
            ),
            ("Mira www.example.com/trenes", "Mira"),
            ("Aquí lo ves: ![el plano](plano.png)", "Aquí lo ves:"),
            (
                "Se arregla así:\n```\nlet a = 1;\n```\nY ya está.",
                "Se arregla así: Y ya está.",
            ),
            ("Pon `x = f(1)` en `main.rs`.", "Pon en main.rs."),
            (
                "Lo he guardado en ~/Documents/Casa/carta.pdf.",
                "Lo he guardado en carta.pdf.",
            ),
            ("| Tren | Hora |\n|---|---|\n| 1 | 8:05 |\nEl primero.", "El primero."),
            ("Madrid → Sevilla — tres horas", "Madrid, Sevilla, tres horas"),
            ("La carpeta es fotos_de_casa", "La carpeta es fotos de casa"),
            ("Una línea que\nsigue en la otra", "Una línea que sigue en la otra"),
        ] {
            assert_eq!(said(text), heard, "{text}");
        }
    }

    #[test]
    fn where_nothing_is_left_it_is_silent() {
        for text in ["", " \n ", "👍", "---", "https://example.com", "```\nls\n```"] {
            assert_eq!(to_say(text, Tongue::SPANISH), None, "{text}");
        }
    }

    #[test]
    fn of_a_password_a_card_or_a_code_nothing_is_heard() {
        for text in [
            "La contraseña de la wifi es gato-azul.",
            "He abierto la nota. Tu contraseña está en la segunda línea.",
            "The code is 482 913.",
            "Tu código es el 4829.",
            "Pago con la tarjeta 4242 4242 4242 4242.",
            "Tu PIN es 4821",
        ] {
            assert_eq!(to_say(text, Tongue::SPANISH), None, "{text}");
        }
    }

    #[test]
    fn a_long_answer_is_heard_up_to_the_end_of_a_sentence() {
        let sentence = "Hay un tren cada hora, y el último sale a las diez de la noche.";
        let heard = said(&[sentence; 20].join(" "));
        assert_eq!(heard, [sentence; 4].join(" "));
        let endless = "uno, dos y ".repeat(60);
        let heard = said(&endless);
        assert!(heard.chars().count() <= MOST && heard.ends_with("y uno."), "{heard}");
    }
}
