//! What is not over, in the user's own words.

use super::*;

#[test]
fn what_is_left_is_told_in_their_own_words_and_once() {
    let mut list = heard(Helpers::default(), &["Look at the mail.", "Write to Ana that I come."]);
    let lines = [
        Line::Now(1, step("open the mail")),
        // Both come from the same sentences.
        Line::Text(2, "Ana".into()),
        Line::Ready(3, Step::Send(2)),
    ];
    answers(&mut list, lines);
    let both = "Look at the mail. Write to Ana that I come.";
    assert_eq!(list.left(), [both], "the Director heard them together");

    next(&mut list, FIRST);
    list.hears(sentence(3, "Then the calendar, please."));
    answers(&mut list, [Line::Now(4, step("open the calendar"))]);
    list.adds(By::Typed, What::Whole("rename the folder".into()));
    list.adds(By::Program("Notes".into()), What::Whole("play a song".into()));
    let calendar = "Then the calendar, please.";
    assert_eq!(list.left(), [both, calendar, "rename the folder"]);
    list.takes_back(Which::This(4));
    assert_eq!(list.left(), [both, "rename the folder"]);
}

#[test]
fn what_only_goes_back_is_not_left_and_what_begins_again_is() {
    let mut list = heard(Helpers::default(), &["Open the photos.", "And the map."]);
    answers(&mut list, [Line::Now(1, step("open the photos"))]);
    next(&mut list, FIRST);
    list.did(1, 5);
    list.hears(sentence(3, "No, the notes."));
    answers(&mut list, [Line::Change(1, step("open the notes"))]);
    let all = "Open the photos. And the map. No, the notes.";
    assert_eq!(list.left(), [all], "its hand has not let go yet");
    list.ends(1, Ended::GivesBack);
    assert_eq!((states(&list), list.left()), (vec!["undoing"], vec![all.to_owned()]));

    list.takes_back(Which::This(1));
    assert_eq!((states(&list), list.left()), (vec!["undoing"], vec![]));
    list.finishes();
    next(&mut list, FIRST);
    list.ends(1, Ended::Undone(vec![]));
    assert_eq!(list.left(), Vec::<String>::new());
}

#[test]
fn after_a_restart_the_same_is_left() {
    let mut list = heard(Helpers::default(), &["Open the mail.", "Call my mother."]);
    answers(&mut list, [Line::Now(1, step("open the mail"))]);
    list.hears(sentence(3, "Open the mail."));
    answers(&mut list, [Line::Ready(2, step("open the mail once more"))]);
    list.adds(By::Typed, What::Whole("play a song".into()));
    list.adds(By::Typed, What::Whole("play a song".into()));
    let left = list.left();
    assert_eq!(left.len(), 4, "they want that song twice: {left:?}");

    let mut after = List::default();
    after.restores(left.clone());
    assert_eq!(after.left(), left);
    after.takes_up();
    assert_eq!(after.left(), left, "it is not over because it goes on");
    // Of what was taken up the first hand has all.
    next(&mut after, FIRST);
    after.stops();
    assert_eq!(after.left(), Vec::<String>::new());
}

#[test]
fn something_is_open_until_all_that_they_said_and_typed_is_over() {
    let mut list = List::default();
    list.adds(By::Program("Notes".into()), What::Whole("play a song".into()));
    list.talks();
    assert!(!list.has_open(), "a noise, and what a program wants, are not theirs");
    list.hears(sentence(1, "Open the mail."));
    assert!(list.has_open(), "nobody has it yet");
    list.finishes();
    assert!(list.has_open());
    let id = list.goes_whole("Open the mail.".into(), Instant::now()).0.id;
    assert!(list.has_open());
    list.ends(id, done());
    assert!(!list.has_open());

    let (typed, _) = list.adds(By::Typed, What::Whole("rename the folder".into()));
    assert!(list.has_open());
    list.takes(typed, FIRST, Instant::now());
    list.ends(typed, done());
    assert!(!list.has_open());
}
