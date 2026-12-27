//! "Go on", after they stopped everything.

use super::trial::{goes_whole, says};
use super::*;

/// A hand is at the first of three things, and nobody has begun with the others.
fn at_the_first() -> List {
    let mut list = heard(Helpers::default(), &["Open the mail."]);
    answers(&mut list, [Line::Now(1, step("open the mail"))]);
    next(&mut list, FIRST);
    says(&mut list, "Open the notes.");
    says(&mut list, "Delete the last one.");
    let lines = [
        Line::Now(2, step("open the notes")),
        Line::Now(3, step("delete the last one")),
    ];
    answers(&mut list, lines);
    assert_eq!(states(&list), ["taken", "now", "ready"]);
    list
}

/// What stands on the list again.
fn goes_on(list: &mut List) -> Vec<Event> {
    list.goes_whole("go on".into(), Instant::now());
    list.resumes()
}

#[test]
fn what_nobody_had_begun_with_stands_behind_what_was_under_way() {
    for have_finished in [true, false] {
        let mut list = at_the_first();
        if have_finished {
            list.finishes();
        }
        list.stops();
        assert_eq!((list.ends(1, Ended::GivesBack), list.stops()), (vec![], vec![]));

        assert_eq!(goes_on(&mut list), [Event::Is(2), Event::Is(3)]);
        assert_eq!(states(&list), ["dropped", "taken", "now", "ready"]);
        assert_eq!(list.said(), "Open the notes. Delete the last one.");
        assert!(list.has_finished(3) && next(&mut list, FIRST).is_empty());
        list.ends(4, done());
        let given = next(&mut list, FIRST);
        assert_eq!(ids(&given), [2, 3]);
        assert_eq!(given[1].what, What::Do("delete the last one".into()));
        assert_eq!(list.resumes(), [], "only once");
        list.ends(2, done());
        assert_eq!(list.ends(3, done())[..2], [Event::Is(3), Event::Over(2)]);
    }
}

/// Their last words can be "no, not that one", or they asked to wait.
#[test]
fn nothing_goes_on_that_they_may_not_want_any_more() {
    let last_words: [fn(&mut List); 5] = [
        |list| says(list, "No, leave it there."),
        |list| {
            says(list, "No, leave it there.");
            asks(list).unwrap();
            list.finishes();
        },
        |list| {
            says(list, "No, leave it there.");
            answers(list, [Line::Undo(9)]);
        },
        |list| {
            says(list, "One moment.");
            answers(list, [Line::Wait]);
        },
        |list| {
            list.talks();
            list.misses_the_end();
        },
    ];
    for (nth, says_last) in last_words.into_iter().enumerate() {
        let mut list = at_the_first();
        says_last(&mut list);
        list.stops();
        assert_eq!(goes_on(&mut list), [], "{nth}");
    }
}

/// The hand knows what it had, and nobody wants what they took back.
#[test]
fn only_what_they_want_and_nobody_knows_of_comes_back() {
    let mut list = at_the_first();
    list.takes_back(Which::This(2));
    list.adds(By::Typed, What::Whole("play a song".into()));
    list.finishes();
    list.ends(1, done());
    assert_eq!(ids(&next(&mut list, FIRST)), [3]);
    list.ends(3, Ended::GivesBack);
    list.stops();
    assert_eq!(goes_on(&mut list), []);
}

#[test]
fn a_text_and_its_sending_come_back_together() {
    for has_begun in [false, true] {
        let writer = Helpers {
            writer: true,
            scouts: false,
        };
        let mut list = heard(writer, &["Write to Ana that I come later.", "Send it."]);
        let lines = [
            Line::Text(1, "Ana".into()),
            Line::Add(1, Part::Words("I come later.".into())),
            Line::Ready(2, Step::Send(1)),
        ];
        answers(&mut list, lines);
        if has_begun {
            next(&mut list, Hand::Writer);
        }
        list.finishes();
        list.stops();
        let both = if has_begun {
            vec![]
        } else {
            vec![Event::Is(1), Event::Is(2)]
        };
        assert_eq!(goes_on(&mut list), both);
    }
}

#[test]
fn after_other_words_nothing_comes_back() {
    let mut list = at_the_first();
    list.finishes();
    list.stops();
    says(&mut list, "How late is it?");
    let given = goes_whole(&mut list);
    list.ends(given.id, done());
    assert_eq!(goes_on(&mut list), []);
}
