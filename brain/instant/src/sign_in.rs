//! Nobody is signed in to whoever thinks, and a card says so over a button. These words press it.

use dardo_language::Written;
use dardo_text::unicode::lower_without_marks;

use crate::pattern::fits_any;

/// Where that is, by a name that [`dardo_lines::itself`] knows.
pub const PLACE: &str = "Dardo sign in";

const WAYS: &[&str] = &["sign|log [me] in [again]", "inicia|iniciar [la] sesion [otra vez]"];
/// Around what is on the card: "sign in to my Claude plan".
const AROUND: [&str; 6] = ["to", "with", "my", "en", "con", "mi"];

/// `card`: the words that stand over the button. Whoever names something else means a page of that.
pub fn is_wanted(words: &[&str], card: &[String]) -> bool {
    let is_there = |word: &&str| AROUND.contains(word) || card.iter().any(|one| one == word);
    let is_said = |end: usize| fits_any(WAYS, &words[..end]) && words[end..].iter().all(is_there);
    (1..=words.len()).any(is_said) || is_the_button(&words.join(" "))
}

/// In all languages: nobody knows the one of so few words.
fn is_the_button(said: &str) -> bool {
    Written::all().any(|language| lower_without_marks(language.texts().first_steps.sign_in) == said)
}

#[cfg(test)]
mod tests {
    use dardo_lines::itself::{Part, part_of};
    use dardo_text::text::split;

    use super::*;
    use crate::pattern::ways;
    use crate::words::as_order;

    #[test]
    fn every_way_can_be_said() {
        assert_eq!(part_of(PLACE), Some(Part::SignIn));
        for way in WAYS.iter().flat_map(|pattern| ways(pattern)) {
            let words = split(&way);
            assert!(is_wanted(&words, &[]), "{way}");
            // Else nobody could say it: the verb is an order by then.
            assert_eq!(as_order(&words), (words[0], 1), "{way}");
        }
    }
}
