//! They go on behind a sentence that is over, and a hand has it by then. They have not finished.

use super::trial::says;
use super::*;

const MAIL: &str = "Open the mail and send what is there.";
const JAZZ: &str = "And play some jazz.";

/// The first sentence is with a hand, as this one, and they talk on.
fn goes_early() -> (List, Id) {
    let mut list = List::default();
    says(&mut list, MAIL);
    let (given, events) = list.goes_early(MAIL.into(), Instant::now());
    assert!(!events.contains(&Event::Finished), "{events:?}");
    (list, given.id)
}

#[test]
fn nothing_goes_out_for_it_and_it_can_still_go_away() {
    let (mut list, id) = goes_early();
    assert!(list.is_on_trial(id) && !list.has_finished(id));
    assert_eq!(list.asks(), Some(Asked::default()), "whether it stands by itself");
    assert_eq!(list.not_yet(id), [Event::Changed(id)]);
    assert!(list.entries().is_empty() && list.may_go_whole() && list.has_heard());
    // They finish, and all of it is one question.
    says(&mut list, JAZZ);
    let given = trial::goes_whole(&mut list);
    assert_eq!((&given.from[..], list.has_finished(given.id)), (&[1, 2][..], true));
}

/// Also when it is done by then. One hand with all their words would do it once more.
#[test]
fn once_something_has_come_of_it_the_rest_is_for_the_director() {
    for is_done in [false, true] {
        let (mut list, id) = goes_early();
        list.came_of(id);
        if is_done {
            list.ends(id, done());
        }
        says(&mut list, JAZZ);
        assert!(!list.may_go_whole() && !list.has_finished(id), "{is_done}");
        answers(&mut list, [Line::Now(id + 1, step("play some jazz"))]);
        assert!(!list.entries()[1].is_added, "they said it in one go");
        assert!(list.finishes().contains(&Event::Finished), "{is_done}");
        let first = if is_done { "done" } else { "taken" };
        assert_eq!((states(&list), list.has_finished(id)), (vec![first, "now"], true));
    }
}

/// "Open the mail" was only half of it, and by then the mail is open.
#[test]
fn when_it_is_heard_otherwise_its_hand_hears_that() {
    let (mut list, id) = goes_early();
    list.came_of(id);
    let otherwise = Sentence {
        replaces: vec![1],
        ..sentence(2, "Open the mail of last week.")
    };
    assert!(list.hears(otherwise).contains(&Event::Changed(id)));
    let changes = Turn::Changes(What::Whole("Open the mail of last week.".into()));
    assert_eq!(list.turn(id), Some(changes));
    assert_eq!(list.entries().len(), 1);
}

/// It thought that they would say more of it, and they do not. The first hand has not read it, as it would have at the end.
#[test]
fn a_sentence_that_the_director_waited_with_is_read_once_more_at_the_end() {
    for (line, are) in [
        (Line::Now(2, step("play some jazz")), &["done", "now"][..]),
        (Line::Wait, &["done"]),
    ] {
        let (mut list, id) = goes_early();
        list.came_of(id);
        says(&mut list, JAZZ);
        answers(&mut list, [Line::Wait]);
        assert_eq!(list.asks(), None, "only when nothing more comes");
        assert_eq!(list.finishes(), []);
        assert_eq!(list.asks().map(|asked| asked.finished), Some(true));
        list.tells(line, allows);
        list.answered();
        list.ends(id, done());
        assert_eq!((list.asks(), &states(&list)[..]), (None, are), "once");
    }
}
