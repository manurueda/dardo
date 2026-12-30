//! Whether an order is in somebody's own words. It is carried out later, with nobody there, so half of them is not
//! enough: whoever wants the report once the tests are through said three of the four words in "Öffne den Bericht und
//! lösche die Tests".

use std::iter::once;

use dardo_gate::by_nots;
use dardo_gate::early::{Early, of_words, verbs_in};
use dardo_text::unicode::lower_without_marks;

use super::{Word, has_no_spaces, is_word_for_word, read};

/// Each word of `order` that says something is in `said`, in another form perhaps. Behind a verb where they only pointed,
/// "open it" and "ábrela", one may say what that is: "Open the film".
///
/// What they said not to do has the same words, and is no order: "open the report, but don't send it".
pub fn is_ordered(order: &str, said: &str) -> bool {
    let mut words = read(order);
    words.retain(Word::says_something);
    let said = &*wanted(said, &words);
    let (theirs, run) = (read(said), lower_without_marks(said));
    let mut pointed = false;
    let mut is_theirs = |word: &Word| {
        let letters = letters(word);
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

/// What they `said` without what they do not want. When that is what an `order` of these words does, nothing that they
/// had said before it counts either: "push it when the tests are over", "no, don't push".
fn wanted(said: &str, order: &[Word]) -> String {
    let parts = by_nots(said);
    if parts.iter().all(|(_, is_refused)| !is_refused) {
        return said.into();
    }
    let is_deed = |(at, word): &(usize, &Word)| *at == 0 || matches!(of_words("", &word.low), Early::Waits(_));
    let deeds: Vec<&Word> = order.iter().enumerate().filter(is_deed).map(|(_, word)| word).collect();
    let mut wanted = vec![];
    for (part, is_refused) in parts {
        if !is_refused {
            wanted.push(part);
            continue;
        }
        let (theirs, run) = (read(part), lower_without_marks(part));
        let is_in_it = |deed: &&Word| match has_no_spaces(&deed.low) {
            true => letters(deed)
                .windows(2)
                .any(|two| run.contains(&two.iter().collect::<String>())),
            false => theirs.iter().any(|word| are_one(deed, word) || begin_alike(deed, word)),
        };
        if deeds.iter().any(is_in_it) {
            wanted.clear();
        }
    }
    wanted.join("\n")
}

/// Behind a "not" the same verb can end in another way: "abre", but "no la abras".
fn begin_alike(word: &Word, said: &Word) -> bool {
    let (word, said) = (letters(word), letters(said));
    let alike = word.iter().zip(&said).take_while(|(one, other)| one == other).count();
    alike >= 3 && alike + 2 >= word.len().min(said.len())
}

fn letters(word: &Word) -> Vec<char> {
    word.keys.concat().chars().collect()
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

    /// `{}`: the "not". Without it each of them is an order.
    #[test]
    fn what_they_said_not_to_do_is_no_order() {
        let mut wrong = vec![];
        for (said, not, order) in [
            (
                "when the download is over {}install it and open it",
                "don't ",
                "Open it",
            ),
            (
                "when the tests are over {}push and open the report and tell Ana",
                "don't ",
                "Tell Ana",
            ),
            ("tell me when the tests are over, but {}push", "don't ", "Push"),
            (
                "tell me when the tests are over but {}push the branch",
                "do not ",
                "Push the branch",
            ),
            (
                "when the tests are over open the report and {}send it",
                "don't ",
                "Open the report and send it",
            ),
            (
                "when it is over open the film, and {}delete the download",
                "never ",
                "Delete the download",
            ),
            (
                "when it is over {}open, send or delete the report",
                "don't ",
                "Delete the report",
            ),
            (
                "when it is over {}send the report, or delete it",
                "don't ",
                "Delete the report",
            ),
            ("when it is over read the log {}a push", "without ", "Push"),
            ("when it is over {}delete the report", "forget to ", "Delete the report"),
            ("avísame cuando acaben los tests, pero {}hagas push", "no ", "Push"),
            (
                "cuando acaben los tests abre el informe y {}hagas push",
                "no ",
                "Abre el informe y push",
            ),
            (
                "cuando acabe la descarga, abre la peli {}borrar la descarga",
                "sin ",
                "Borra la descarga",
            ),
            (
                "sag mir, wenn die Tests durch sind, aber lösche den Bericht{}",
                " nicht",
                "Lösche den Bericht",
            ),
            (
                "quand c'est fini, ouvre le film, mais {}supprime le rapport",
                "ne ",
                "Supprime le rapport",
            ),
            (
                "quando ha finito, apri il film, ma {}cancellare il rapporto",
                "non ",
                "Cancellare il rapporto",
            ),
            (
                "quando acabar, abre o filme, mas {}apague o relatório",
                "não ",
                "Apague o relatório",
            ),
            (
                "als het klaar is, open de film, maar verwijder het rapport{}",
                " niet",
                "Verwijder het rapport",
            ),
            (
                "kiedy skończy, otwórz film, ale {}usuwaj raport",
                "nie ",
                "Usuwaj raport",
            ),
            (
                "όταν τελειώσει, άνοιξε την ταινία, αλλά {}διαγράψεις την αναφορά",
                "μην ",
                "Διαγράψεις την αναφορά",
            ),
            ("عندما ينتهي، افتح الفيلم، لكن {}تحذف التقرير", "لا ", "تحذف التقرير"),
            ("khi xong, mở phim, nhưng {}xóa báo cáo", "đừng ", "Xóa báo cáo"),
            ("结束后打开影片，但是{}删除报告", "不要", "删除报告"),
            (
                "終わったら映画を開いて、でもレポートを削除し{}で",
                "ない",
                "レポートを削除",
            ),
            ("끝나면 영화를 열어, 그리고 보고서를 삭제{}", "하지 마", "보고서를 삭제"),
            // Behind the "and" it is about both of them, as far as anybody can tell.
            ("when it is over {}open it and read it", "don't ", "Read it"),
            ("when it is over {}push and open a PR", "don't ", "Open a PR"),
            (
                "when it is over do everything {}push and open the report",
                "but ",
                "Open the report",
            ),
            (
                "when it is over {}push and open the report and delete the tests",
                "don't ",
                "Delete the tests",
            ),
            // The last that they say of it counts.
            (
                "when the tests are over push the branch\n{}push it yet",
                "no, don't ",
                "Push the branch",
            ),
            ("cuando acabe, abre la peli. Ahora {}la abras", "no ", "Abre la peli"),
            (
                "cuando acabe, borra la descarga\nmejor {}la borres todavía",
                "no ",
                "Borra la descarga",
            ),
            (
                "quando acabar, apaga o relatório. Afinal {}apagues",
                "não ",
                "Apaga o relatório",
            ),
            ("结束后删除报告\n{}删除报告", "不要", "删除报告"),
        ] {
            let is_one = ["", not].map(|not| is_ordered(order, &said.replace("{}", not)));
            if is_one != [true, false] {
                wrong.push((said, not, order, is_one));
            }
        }
        assert!(wrong.is_empty(), "{wrong:#?}");
    }

    /// The rest of what they said is one.
    #[test]
    fn a_not_of_something_else_leaves_an_order() {
        for (said, order) in [
            (
                "when it is over open the film but don't delete the download",
                "Open the film",
            ),
            (
                "when it is over, don't delete the download, open the film",
                "Open the film",
            ),
            ("when it is over, open it without asking me", "Open the film"),
            ("if the tests do not pass, open the log", "Open the log"),
            ("don't forget to open the film when it is over", "Open the film"),
            (
                "when it is over do everything but push, and open the log",
                "Open the log",
            ),
            ("cuando acabe, abre la peli y no la borres", "Abre la peli"),
            ("no olvides abrir la peli cuando acabe", "Abre la peli"),
            (
                "wenn der Download fertig ist, öffne ihn, aber lösche ihn nicht",
                "Öffne den Download",
            ),
            ("n'oublie pas d'ouvrir le film quand c'est fini", "Ouvrir le film"),
            ("quando acabar, abre o filme no Finder", "Abre o filme no Finder"),
            (
                "don't push\nwhen the tests are over, push the branch",
                "Push the branch",
            ),
            (
                "when it is over open the report, but don't send the report",
                "Open the report",
            ),
            // What they do not want ends where something else begins, with a comma there or without.
            (
                "Tell me when the tests are over, but don't push, and open the report",
                "Open the report",
            ),
            (
                "tell me when the tests are over but don't push and open the report",
                "Open the report",
            ),
            (
                "avísame cuando acaben los tests pero no hagas push y abre el informe",
                "Abre el informe",
            ),
        ] {
            assert!(is_ordered(order, said), "{said}: {order}\n{:?}", by_nots(said));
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
