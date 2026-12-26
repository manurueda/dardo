//! A hand asked them something. Nothing is under way then, and what they say next is
//! for that hand.

use super::*;

/// What they want went whole to the first hand, and that asks them something.
fn asks_which_one() -> List {
    let mut list = heard(Helpers::default(), &["Write to Ana."]);
    let id = list.goes_whole("Write to Ana.".into(), Instant::now()).0.id;
    list.did(id, 3);
    list.ends(id, Ended::Asks("Which Ana?".into()));
    list
}

#[test]
fn the_answer_to_a_question_goes_to_the_hand_that_asked() {
    let mut list = asks_which_one();
    assert!(!list.has_begun(), "nobody is at anything");
    list.hears(sentence(2, "My cousin."));
    assert_eq!(
        (list.asks(), list.has_begun()),
        (None, false),
        "it is one sentence alone"
    );

    let (given, events) = list.goes_whole("My cousin.".into(), Instant::now());
    assert_eq!(given.said, "Write to Ana. My cousin.");
    let expected = [Event::Is(1), Event::Added(2), Event::Is(2), Event::Finished];
    assert_eq!(events, expected);
    assert_eq!(states(&list), ["dropped", "taken"]);
    assert_eq!(list.entries()[0].ran, [3], "what it did stays");
    assert_eq!(list.ends(2, done()).last(), Some(&Event::Over(1)));
}

#[test]
fn whoever_says_more_than_an_answer_is_heard_by_the_director_too() {
    let mut list = asks_which_one();
    list.hears(sentence(2, "My cousin."));
    list.stands(2);
    list.hears(sentence(3, "And open the calendar."));
    assert!(list.asks().is_some() && !list.has_begun());
}

/// The answer is for the list then: other hands work from it, too.
#[test]
fn while_something_else_is_under_way_an_answer_is_no_sentence_alone() {
    let mut list = heard(Helpers::default(), &["Open the mail.", "Write to Ana."]);
    let lines = [Line::Now(1, step("open the mail")), Line::Now(2, step("write to Ana"))];
    answers(&mut list, lines);
    next(&mut list, FIRST);
    list.ends(2, Ended::Asks("Which Ana?".into()));
    assert!(list.has_begun());
    list.hears(sentence(3, "My cousin."));
    assert!(list.asks().is_some());
}

/// Whatever they typed is an order of its own, which holds none of theirs open.
#[test]
fn an_answer_by_voice_ends_the_question_to_what_they_typed() {
    let mut list = List::default();
    let (typed, _) = list.adds(By::Typed, What::Whole("write to Ana".into()));
    list.takes(typed, FIRST, Instant::now());
    list.ends(typed, Ended::Asks("Which Ana?".into()));
    list.hears(sentence(1, "My cousin."));
    assert_eq!(list.asks(), None);
    list.goes_whole("My cousin.".into(), Instant::now());
    assert_eq!(states(&list), ["dropped", "taken"]);
}
