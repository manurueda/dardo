//! They look for a word while they dictate: "tell her that…", "eh…". Nothing of it was lost, so nobody asks them for it.
//! But it can go on after a silence, so whoever sends it has to know.

use super::doubt::in_doubt;
use super::trial::{goes_whole, says};
use super::*;

/// They write to Ana, and something of it was done when they went on.
fn at_a_message(words: &str) -> List {
    let mut list = List::default();
    says(&mut list, words);
    let id = goes_whole(&mut list).id;
    list.did(id, 7);
    list
}

/// They say this, and the hand that writes to Ana hears it.
fn goes_on(list: &mut List, words: &str) {
    says(list, words);
    answers(list, [Line::Change(1, step(words))]);
}

#[test]
fn it_is_known_until_they_have_gone_on_and_for_the_rest_of_the_message() {
    let mut list = at_a_message("Tell Ana that I am late.");
    assert_eq!(list.looked_for_a_word(1), Looked::Never);
    goes_on(&mut list, "And that she");
    list.looks_for_a_word();
    list.finishes();
    assert_eq!(list.looked_for_a_word(1), Looked::Last);
    // A cough is no word.
    list.talks();
    list.finishes();
    assert_eq!(list.looked_for_a_word(1), Looked::Last);
    for words in ["can begin.", "And bring bread.", "Eso no lo sé.", "Thanks."] {
        goes_on(&mut list, words);
        list.finishes();
        assert_eq!(list.looked_for_a_word(1), Looked::Before, "{words}");
    }
    goes_on(&mut list, "Eh,");
    list.looks_for_a_word();
    assert_eq!(list.looked_for_a_word(1), Looked::Last);
    assert!(in_doubt(&list).is_empty(), "no word of it was lost");
}

#[test]
fn it_is_over_with_the_order() {
    let mut list = at_a_message("Tell Ana that");
    list.looks_for_a_word();
    list.finishes();
    list.ends(1, done());
    says(&mut list, "Write to Theo.");
    let id = goes_whole(&mut list).id;
    assert_eq!(list.looked_for_a_word(id), Looked::Never);
}

/// The first words of an order, too: it can be all that they say.
#[test]
fn half_a_message_is_known_as_that_when_one_hand_has_it() {
    let mut list = List::default();
    says(&mut list, "Dile a Ana que");
    let id = goes_whole(&mut list).id;
    list.looks_for_a_word();
    assert_eq!(list.looked_for_a_word(id), Looked::Last);
}

#[test]
fn it_is_over_once_they_say_that_it_may_go() {
    for (words, is_over) in [
        ("Yes.", true),
        ("Send it.", true),
        ("Vale, envíalo.", true),
        ("Dile que lo mande.", false),
        ("Don't send it.", false),
        ("No lo mandes.", false),
        ("Delete it.", false),
    ] {
        let mut list = at_a_message("Dile a Ana que, eh,");
        list.looks_for_a_word();
        goes_on(&mut list, words);
        list.finishes();
        assert_eq!(list.looked_for_a_word(1) == Looked::Never, is_over, "{words}");
    }
    let mut list = at_a_message("Dile a Ana que, eh,");
    list.looks_for_a_word();
    list.is_sure(1);
    assert_eq!(
        list.looked_for_a_word(1),
        Looked::Never,
        "they said yes to a line of it"
    );
    goes_on(&mut list, "y que");
    list.looks_for_a_word();
    assert_eq!(list.looked_for_a_word(1), Looked::Last, "and once more since");
}

/// A question comes, and they go on as if it was not there. So they dictate in pieces, and the next one can wait until there
/// are no more.
#[test]
fn whoever_goes_on_over_a_question_had_not_finished() {
    let mut list = at_a_message("Tell Ana that I am late.");
    list.finishes();
    goes_on(&mut list, "And that she can begin.");
    list.goes_on_over_a_question();
    list.finishes();
    assert_eq!(list.looked_for_a_word(1), Looked::Before);
    goes_on(&mut list, "Send it.");
    assert_eq!(list.looked_for_a_word(1), Looked::Never);
}

/// With the rest of it the speech model hears the sentence as one.
#[test]
fn a_sentence_that_was_heard_again_with_its_rest_had_the_hum_all_the_same() {
    let mut list = at_a_message("Tell Ana that I am late.");
    goes_on(&mut list, "And that she");
    list.looks_for_a_word();
    let last = list.last_heard();
    list.hears(Sentence {
        replaces: vec![last],
        ..sentence(last + 1, "And that she can begin.")
    });
    list.finishes();
    assert_eq!(list.looked_for_a_word(1), Looked::Before);
}

/// "Tell Ana that, eh, I am late. And open the notes."
#[test]
fn what_they_only_asked_for_after_it_does_not_wait() {
    let mut list = at_a_message("Tell Ana that, eh,");
    list.looks_for_a_word();
    goes_on(&mut list, "I am late.");
    says(&mut list, "And open the notes.");
    answers(&mut list, [Line::Now(2, step("open the notes"))]);
    list.finishes();
    let id = list.entries()[1].id;
    assert_eq!(
        (list.looked_for_a_word(1), list.looked_for_a_word(id)),
        (Looked::Before, Looked::Never)
    );
}

/// Of the second reader: somebody comes in, the phone rings, or a noise is written down.
#[test]
fn half_a_message_is_half_a_message_whatever_they_say_to_others() {
    let mut list = at_a_message("Dile a Ana que");
    list.looks_for_a_word();
    list.finishes();
    says(&mut list, "¿Quieres un café?");
    answers(&mut list, [Line::Done]);
    list.finishes();
    assert_eq!(list.looked_for_a_word(1), Looked::Last);
    goes_on(&mut list, "llego tarde.");
    list.finishes();
    assert_eq!(list.looked_for_a_word(1), Looked::Before);
}
