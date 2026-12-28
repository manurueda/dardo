//! They may have said "no", and nobody who does something was told of it: their words were lost, or the Director misread
//! them.

use super::trial::{goes_whole, says};
use super::*;

/// The mail is open, and the last one is to be deleted.
fn asked_for_two() -> List {
    let mut list = heard(Helpers::default(), &["Open the mail.", "Delete the last one."]);
    let lines = [
        Line::Now(1, step("open the mail")),
        Line::Ready(2, step("delete the last one")),
    ];
    answers(&mut list, lines);
    list
}

/// Then nobody understood them.
fn lost() -> List {
    let mut list = asked_for_two();
    list.talks();
    list.misses_the_end();
    list
}

pub fn in_doubt(list: &List) -> Vec<Id> {
    let ids = list.entries().iter().map(|entry| entry.id);
    ids.filter(|id| list.is_in_doubt(*id)).collect()
}

#[test]
fn what_they_wanted_before_words_were_lost_is_in_doubt() {
    let mut list = lost();
    assert_eq!(
        ids(&next(&mut list, FIRST)),
        [1, 2],
        "their hand asks them, and nobody waits for more"
    );
    assert!(list.has_finished(2) && in_doubt(&list) == [1, 2]);
    // A cough says nothing about it, and neither does something else.
    list.talks();
    list.finishes();
    says(&mut list, "What time is it?");
    answers(&mut list, [Line::Now(3, step("say what time it is"))]);
    list.finishes();
    assert_eq!(in_doubt(&list), [1, 2], "and not what they said since");
    list.is_sure(2);
    assert_eq!(in_doubt(&list), [1], "they said yes to that one");
    // The next time it may have been "no" once more.
    list.talks();
    list.misses_the_end();
    assert_eq!(in_doubt(&list), [1, 2, 3]);
    list.ends(1, done());
    list.ends(2, done());
    assert_eq!(ids(&next(&mut list, FIRST)), [3]);
    list.ends(3, done());
    says(&mut list, "Close the notes.");
    list.finishes();
    assert!(in_doubt(&list).is_empty(), "it is another order");
}

#[test]
fn what_they_say_about_it_ends_the_doubt() {
    for (words, line, left) in [
        ("Yes.", Line::Done, &[][..]),
        ("Go on.", Line::Done, &[]),
        ("Delete the last one!", Line::Done, &[1]),
        ("Open the mail. Delete the last one.", Line::Done, &[]),
        (
            "The first one, I mean.",
            Line::Change(2, step("delete the first one")),
            &[1],
        ),
        // A yes to one of them would be one to all.
        ("Yes, and what time is it?", Line::Done, &[1, 2]),
        ("Thanks.", Line::Done, &[1, 2]),
        ("Never mind the mail.", Line::Undo(1), &[1, 2]),
    ] {
        let mut list = lost();
        says(&mut list, words);
        answers(&mut list, [line]);
        list.finishes();
        assert_eq!(in_doubt(&list), left, "{words}");
    }
}

/// The Director is slower than they are, and what it writes then is about the words before.
#[test]
fn what_is_written_down_only_after_that_is_in_doubt_as_well() {
    let mut list = heard(Helpers::default(), &["Open the mail.", "Delete the last one."]);
    asks(&mut list).expect("there is something to ask it");
    list.misses_the_end();
    assert!(list.has_open(), "{list:?}");
    for line in [
        Line::Now(1, step("open the mail")),
        Line::Ready(2, step("delete the last one")),
        Line::Change(2, step("delete the first one")),
    ] {
        list.tells(line, allows);
    }
    list.answered();
    assert!(list.has_finished(2) && in_doubt(&list) == [1, 2], "{list:?}");
}

/// Whoever does all of it may have been told more, and nobody knows which part they mean.
#[test]
fn a_whole_stays_in_doubt_whatever_they_add() {
    let mut list = List::default();
    says(&mut list, "Write to Ana and send it.");
    let id = goes_whole(&mut list).id;
    list.did(id, 7);
    list.talks();
    list.misses_the_end();
    says(&mut list, "And that I am late.");
    answers(&mut list, [Line::Change(id, step("write to Ana that I am late"))]);
    list.finishes();
    assert_eq!((list.get(id).unwrap().from.len(), in_doubt(&list)), (2, vec![id]));
    says(&mut list, "Yes.");
    assert!(in_doubt(&list).is_empty());
}

/// "Leave the name", and the Director finds the name only in what is done and over. The hand that gives it another one
/// does not hear of that.
#[test]
fn what_they_take_back_of_the_order_before_can_be_about_this_one_too() {
    let mut list = List::default();
    says(&mut list, "Call the folder Lisbon.");
    let first = goes_whole(&mut list).id;
    list.did(first, 7);
    list.ends(first, done());
    says(&mut list, "Call it Porto, and open it.");
    let id = goes_whole(&mut list).id;
    list.did(id, 8);
    says(&mut list, "Leave the name.");
    answers(&mut list, [Line::Undo(first)]);
    // So is the first one by these words, and nothing comes of that: it is over.
    assert_eq!((in_doubt(&list), list.turn(id)), (vec![first, id], None));
    says(&mut list, "Yes.");
    assert!(in_doubt(&list).is_empty());
}

/// A model can misread it, and then nobody hears of it who was about to send something.
#[test]
fn a_no_that_the_director_made_something_new_of_leaves_all_before_it_in_doubt() {
    let new = |words: &str| Line::Now(3, step(words));
    for (words, line, left) in [
        ("Don't delete it yet.", new("write that it stays"), &[1, 2][..]),
        ("No, the first one.", new("open the first one"), &[1, 2]),
        ("Wait, I want to read it.", Line::Done, &[1, 2]),
        ("Wait, I want to read it.", Line::Wait, &[]),
        ("Don't delete it yet.", Line::Undo(2), &[]),
        ("No, the first one.", Line::Change(2, step("delete the first one")), &[]),
        ("What time is it?", new("say what time it is"), &[]),
    ] {
        let mut list = asked_for_two();
        says(&mut list, words);
        answers(&mut list, [line]);
        list.finishes();
        assert_eq!(in_doubt(&list), left, "{words}");
    }
}

#[test]
fn a_yes_is_for_what_they_said_before_it() {
    let mut list = asked_for_two();
    list.is_sure(2);
    says(&mut list, "Don't delete it yet.");
    answers(&mut list, [Line::Now(3, step("write that it stays"))]);
    assert_eq!(in_doubt(&list), [1, 2], "they said no since");
    list.is_sure(2);
    assert_eq!(in_doubt(&list), [1]);
    says(&mut list, "Go on.");
    list.finishes();
    assert!(in_doubt(&list).is_empty());
}
