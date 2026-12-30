//! The switch with which Dardo works behind their windows. It had another name before, and who wants it on says what they
//! want rather than what it is called: "let me use my Mac while you work".

use std::sync::LazyLock;

use dardo_language::Written;
use regex::Regex;

use crate::dictated::words;
use crate::spoken::{pattern, plain};

/// What it was called until 0.6.0. In other languages nobody reads what they ask for.
const ONCE: [&str; 2] = ["work behind my windows", "trabajar detras de mis ventanas"];

/// All the names that it has, and had.
static NAMES: LazyLock<Vec<String>> = LazyLock::new(|| {
    let now = Written::all().map(|language| plain(language.texts().window.works_behind));
    now.chain(ONCE.map(str::to_owned)).collect()
});

static ON: LazyLock<Regex> = LazyLock::new(|| {
    asks(&[
        "work behind my windows",
        "let me (?:use|have|keep) my (?:mac|computer|mouse) while (?:you|it|dardo) works?",
        "trabaj(?:a|ar|es) detras de mis ventanas",
        "deja(?:me|rme) (?:usar|utilizar) (?:el|la|mi) (?:mac|ordenador|raton|computadora|compu|mouse) \
             mientras (?:dardo )?trabaj(?:a|as|es)",
    ])
});

static OFF: LazyLock<Regex> = LazyLock::new(|| {
    asks(&[
        "stop working behind my windows",
        "(?:don't|dont|do not) work behind my windows",
        "deja de trabajar detras de mis ventanas",
        "no trabajes(?: mas)? detras de mis ventanas",
    ])
});

/// A clause that begins so. A "no" before it is never left out: "no trabajes" is the contrary.
fn asks(words: &[&str]) -> Regex {
    let before = "and|ok|okay|now|always|please|hey|dardo|can you|could you|from now on|\
                  y|vale|ahora|siempre|por favor|porfa|oye|quiero que|puedes|a partir de ahora";
    pattern(&format!(r"^(?:(?:{before}) )*(?:{})\b", words.join("|")))
}

/// Of a clause that wants it on or off, without its name: the same with it.
pub(crate) fn turns(clause: &str) -> Option<&'static str> {
    match (ON.is_match(clause), OFF.is_match(clause)) {
        (true, _) => Some("turn on work behind my windows"),
        (_, true) => Some("turn off work behind my windows"),
        _ => None,
    }
}

/// Whether this name of a control stands in a clause, word for word. That switch may have any of its names there.
pub(crate) fn names(clause: &str, name: &str) -> bool {
    let is_it = NAMES.iter().any(|one| one == name);
    has(clause, name) || is_it && names_it(clause)
}

/// Whether a clause has a name of that switch in it. No other app has one that is called so.
pub(crate) fn names_it(clause: &str) -> bool {
    NAMES.iter().any(|name| has(clause, name))
}

fn has(clause: &str, name: &str) -> bool {
    let (said, name): (Vec<&str>, Vec<&str>) = (words(clause).collect(), words(name).collect());
    !name.is_empty() && said.windows(name.len()).any(|said| said == name)
}

#[cfg(test)]
mod tests {
    use dardo_lines::Element;

    use crate::asked_for::AskedFor;
    use crate::testing::element;

    /// As it is called in both of these languages.
    const SWITCH: [&str; 2] = [
        "Let me use my Mac while it works",
        "Dejarme usar el Mac mientras trabaja",
    ];

    fn covers(words: &str, name: &str, is_on: bool) -> bool {
        let on = Element {
            value: u8::from(is_on).to_string(),
            ..element("AXCheckBox", name)
        };
        AskedFor::in_words(words).changes(&on)
    }

    #[test]
    fn it_goes_on_and_off_with_the_old_words_and_the_new() {
        for (words, turns_on) in [
            ("Work behind my windows.", true),
            ("From now on, work behind my windows, please", true),
            ("ok Dardo, let me use my Mac while you work", true),
            ("let me use my Mac while it works", true),
            ("turn on work behind my windows", true),
            ("Turn on “Let me use my Mac while it works” in Dardo", true),
            ("Trabaja detrás de mis ventanas.", true),
            ("quiero que trabajes detrás de mis ventanas", true),
            ("Déjame usar el Mac mientras trabajas", true),
            // As one says it in America.
            ("Déjame usar la Mac mientras trabajas", true),
            ("déjame usar mi computadora mientras trabajas", true),
            ("activa trabajar detrás de mis ventanas", true),
            (
                "activa dejarme usar el Mac mientras trabaja en los ajustes de Dardo",
                true,
            ),
            ("Stop working behind my windows", false),
            ("turn off work behind my windows", false),
            ("turn off let me use my Mac while it works", false),
            ("Deja de trabajar detrás de mis ventanas", false),
            ("desactiva trabajar detrás de mis ventanas en Dardo", false),
            ("quita dejarme usar el Mac mientras trabaja", false),
        ] {
            for name in SWITCH {
                assert!(covers(words, name, !turns_on), "{words}: {name}");
                assert!(!covers(words, name, turns_on), "it is so already, {words}: {name}");
            }
            assert!(!covers(words, "Live", !turns_on), "{words}");
        }
    }

    #[test]
    fn whoever_only_speaks_of_it_is_asked() {
        for words in [
            "What does work behind my windows do?",
            "write to Ana: work behind my windows",
            "escribe trabaja detrás de mis ventanas",
            "Don't turn on work behind my windows",
            "no actives trabajar detrás de mis ventanas",
            "clean behind my windows",
            "let me use the other Mac",
            "turn on Live in Dardo",
        ] {
            for is_on in [false, true] {
                assert!(!covers(words, SWITCH[0], is_on), "{words}: {is_on}");
            }
        }
    }

    #[test]
    fn what_else_they_ask_for_in_that_breath_is_not_about_dardo() {
        for (words, others) in [
            (
                "Let me use my Mac while it works and delete all the old drafts",
                ["Delete all", "Delete"],
            ),
            (
                "Put Work behind my windows on and pay the invoice",
                ["Pay", "Send messages"],
            ),
            (
                "Let me use my Mac while it works and add the file at once",
                ["At once", "Save"],
            ),
            ("Work behind my windows and start Claude Code", ["Claude Code", "Start"]),
        ] {
            assert!(covers(words, SWITCH[0], false), "{words}");
            for other in others {
                assert!(!covers(words, other, false), "{words}: {other}");
            }
        }
        // That one is on already, and a press would turn it off.
        assert!(!covers(
            "Work behind my windows and delete the old files",
            SWITCH[0],
            true
        ));
    }
}
