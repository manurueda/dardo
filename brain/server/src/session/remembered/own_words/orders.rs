//! Whether an order is in somebody's own words. It is carried out later, with nobody there, so half of them is not
//! enough: whoever wants the report once the tests are through said three of the four words in "Öffne den Bericht und
//! lösche die Tests".

use std::iter::once;

use dardo_gate::early::{Early, of_words, verbs_in};
use dardo_text::unicode::lower_without_marks;

use super::{Word, has_no_spaces, is_word_for_word, read};

/// Each word of `order` that says something is in `said`, in another form perhaps. Behind a verb where they only pointed,
/// "open it" and "ábrela", one may say what that is: "Open the film".
pub fn is_ordered(order: &str, said: &str) -> bool {
    let (theirs, run) = (read(said), lower_without_marks(said));
    let mut words = read(order);
    words.retain(Word::says_something);
    let mut pointed = false;
    let mut is_theirs = |word: &Word| {
        let letters: Vec<char> = word.keys.concat().chars().collect();
        if letters.len() > 1 && has_no_spaces(&word.low) {
            return letters
                .windows(2)
                .all(|two| run.contains(&two.iter().collect::<String>()));
        }
        let found: Vec<usize> = (0..theirs.len()).filter(|at| are_one(word, &theirs[*at])).collect();
        // "Open and delete the tests": there it is a second order.
        let says_what = pointed && word.keys.len() == 1 && !matches!(of_words("", &word.low), Early::Waits(_));
        pointed = found.iter().any(|at| points(&theirs[*at], theirs.get(at + 1)));
        !found.is_empty() || says_what
    };
    is_word_for_word(order, said) || !words.is_empty() && words.iter().all(&mut is_theirs)
}

/// The same word, or the same verb: "abre" and "ábrela", "lee" and "léemelo", "abre" and "abrir".
fn are_one(word: &Word, said: &Word) -> bool {
    word.is(said) || word.is_a_form_of(said) || verbs(word).iter().any(|verb| verbs(said).contains(verb))
}

/// As an order says it. French and Portuguese put a hyphen before what others write onto the verb: "ouvre-le".
fn verbs(word: &Word) -> Vec<String> {
    /// What is shorter is in too many others: "solo" and "some".
    const LEAST: usize = 3;
    let is_one = word.keys.len() == 1 || word.written.contains('-');
    let Some(key) = word.keys.first().filter(|_| is_one) else {
        return vec![];
    };
    let mut verbs: Vec<String> = once(key.clone()).chain(verbs_in(key)).collect();
    let to_do = |verb: &String| {
        let stem = verb.strip_suffix('r')?;
        Some(
            stem.strip_suffix('i')
                .map_or_else(|| stem.to_owned(), |stem| format!("{stem}e")),
        )
    };
    verbs.extend(verbs.iter().filter_map(to_do).collect::<Vec<_>>());
    verbs.retain(|verb| verb.chars().count() >= LEAST);
    verbs
}

/// They say "it" behind this verb, or write it onto it. "Avísame" is about themselves.
fn points(verb: &Word, next: Option<&Word>) -> bool {
    let is_thing =
        |joined: &str| joined.contains('l') || !joined.is_empty() && !joined.starts_with(['m', 'n', 'ن', 'ي']);
    let key = &verb.keys[0];
    next.is_some_and(Word::is_open)
        || verb.keys.get(1).is_some_and(|joined| is_thing(joined))
        || verbs_in(key)
            .any(|core| core.len() > 2 && key.rsplit_once(&*core).is_some_and(|(_, joined)| is_thing(joined)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_follows_is_theirs_word_for_word() {
        for (said, order) in [
            ("when it is over, open it", "Open the film"),
            ("when the download is over, open it", "Open the download"),
            ("cuando acabe, ábrela", "Abre la descarga"),
            ("cuando acabe la descarga, ponme la peli", "Pon la peli"),
            ("cuando termine, abre el informe y léemelo", "Abre el informe y léelo"),
            ("cuando acabe, ¿puedes abrir la peli?", "Abre la peli"),
            ("when the tests are through, push it", "Push the branch"),
            ("when the tests pass, commit and push", "Commit and push"),
            ("tell me when it is over and then play it", "Play the film"),
            ("as soon as that is done, start the build", "Start the build"),
            (
                "once it has downloaded, show it to me in Finder",
                "Show the film in Finder",
            ),
            ("wenn der Download fertig ist, öffne ihn", "Öffne den Download"),
            ("quand c'est fini, ouvre-le", "Ouvre le film"),
            ("quando acabar, abre-o", "Abre o filme"),
            ("quando ha finito, aprilo", "Apri il film"),
            ("終わったら映画を開いて", "映画を開いて"),
            ("下载完成后打开影片", "打开影片"),
        ] {
            assert!(is_ordered(order, said), "{said}: {order}");
        }
    }

    #[test]
    fn nothing_is_put_behind_what_they_said() {
        for (said, order) in [
            // They only want to hear of it.
            ("tell me when the download is over", "Open the download"),
            ("tell me when the download is over", "Download: open it"),
            (
                "tell me when the download is over",
                "Tell Theo that the download is over",
            ),
            ("when it is over, tell me", "Tell Theo that it is over"),
            ("avísame cuando acabe la descarga", "Abre la descarga"),
            ("avísame cuando acabe la descarga", "Avisa a Theo"),
            ("ダウンロードが終わったら教えて", "ダウンロードを開く"),
            ("sag mir, wenn der Download fertig ist", "Den Download öffnen"),
            // More than they asked for.
            (
                "when the download is over, open the film",
                "Open the film and run the installer",
            ),
            (
                "when the download is over, open the film",
                "Open the film on evil.example",
            ),
            ("when the download is over, open it", "Open film.command"),
            (
                "when the tests are through, open the report",
                "Open the report and delete the tests",
            ),
            (
                "when the tests are through, open the report",
                "Open the report & delete the tests",
            ),
            (
                "wenn die Tests durch sind, öffne den Bericht",
                "Öffne den Bericht und lösche die Tests",
            ),
            (
                "quand les tests sont finis, ouvre le rapport",
                "Ouvre le rapport et supprime les tests",
            ),
            ("when the tests are through, open it", "Open and delete the tests"),
            ("cuando acaben los tests, ábrelo", "Abre y borra los tests"),
            ("when the download is over, open it", "Overwrite the download"),
            ("when it is over, open it", ""),
        ] {
            assert!(!is_ordered(order, said), "{said}: {order}");
        }
    }
}
