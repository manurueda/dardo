//! What Dardo is doing, step by step, with the words that people ask for it.

use dardo_text::text::{split, strip};
use dardo_text::unicode::lower_without_marks;

use crate::pattern::fits_any;
use crate::words::{without_courtesies, without_stutter};

/// What they want of that list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Steps {
    Open,
    Fold,
}

/// "My list" is what they have to do themselves, and never one of these.
const OPEN: &[&str] = &[
    "show me the|your list|steps [of|in dardo]",
    "open the|your list|steps [of|in dardo]",
    "ensename|muestrame|abre la|tu lista [de dardo]",
    "ensename|muestrame|abre los|tus pasos [de dardo]",
];
const FOLD: &[&str] = &[
    "close|hide|dismiss the|your list|steps [of|in dardo]",
    "cierra|quita|esconde|oculta la|tu lista [de dardo]",
    "cierra|quita|esconde|oculta los|tus pasos [de dardo]",
];
/// Whatever is in front can be meant, too.
const FOLD_IT: &[&str] = &["close|hide|dismiss it", "cierrala|quitala|escondela|ocultala"];

/// Only for somebody who sees that list: else it can be one on the page that they look at. `just_opened`: with their
/// words, a moment ago. `None`: they want something else.
pub fn steps(request: &str, just_opened: bool) -> Option<Steps> {
    let whole = without_stutter(without_courtesies(strip(request)).words);
    let low = lower_without_marks(whole.trim_matches(['¡', '!', '¿', '?', '.', ' ']));
    let words = split(&low);
    let fits = |ways: &[&str]| fits_any(ways, &words);
    if fits(OPEN) {
        Some(Steps::Open)
    } else if fits(FOLD) || just_opened && fits(FOLD_IT) {
        Some(Steps::Fold)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pattern::ways;

    #[test]
    fn every_way_can_be_said() {
        for (all, wanted) in [(OPEN, Steps::Open), (FOLD, Steps::Fold)] {
            for way in all.iter().flat_map(|pattern| ways(pattern)) {
                assert_eq!(steps(&way, false), Some(wanted), "{way}");
            }
        }
        for way in FOLD_IT.iter().flat_map(|pattern| ways(pattern)) {
            assert_eq!(steps(&way, true), Some(Steps::Fold), "{way}");
            assert_eq!(steps(&way, false), None, "whatever is in front: {way}");
        }
    }

    #[test]
    fn it_is_said_as_people_say_it() {
        for (said, wanted) in [
            ("Show me the list.", Steps::Open),
            ("Hey Dardo, can you show me your steps?", Steps::Open),
            ("Enséñame la lista, por favor.", Steps::Open),
            ("Vale, muéstrame los pasos.", Steps::Open),
            ("¡Abre la lista!", Steps::Open),
            ("Okay, close the list.", Steps::Fold),
            ("Oye Dardo, cierra la lista.", Steps::Fold),
        ] {
            assert_eq!(steps(said, false), Some(wanted), "{said}");
        }
    }

    #[test]
    fn all_else_is_something_else() {
        for said in [
            "",
            "Show me my list.",
            "Enséñame mi lista.",
            "Enséñame la lista de la compra.",
            "Show me the list of films.",
            "Show me the first step.",
            "Close the window.",
            "Cierra la ventana.",
            "Cierra la lista de reproducción.",
            "The list.",
            "La lista",
            "Don't show me the list.",
            "Show me the list and go on.",
        ] {
            assert_eq!(steps(said, true), None, "{said}");
        }
    }
}
