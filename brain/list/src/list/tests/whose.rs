//! Each sentence belongs to exactly one: to an entry of the Director, to a hand that does
//! all of it, or to nobody yet. Whoever gets what they say next reads that first.

use super::trial::{goes_whole, says};
use super::*;

/// Somebody is at something, so what they say now is for the Director.
fn at_work() -> List {
    let mut list = List::default();
    says(&mut list, "Open the mail.");
    goes_whole(&mut list);
    list.did(1, 7);
    list
}

#[test]
fn half_a_sentence_is_read_with_the_rest_of_it() {
    // Whether the Director says so or not.
    for line in [Line::Wait, Line::Done] {
        let mut list = at_work();
        says(&mut list, "And tell");
        answers(&mut list, [line]);
        assert_eq!(list.nobodys_words(), "And tell");
        says(&mut list, "Ana about it.");
        answers(&mut list, [Line::Now(2, step("tell Ana about the mail"))]);
        assert_eq!(
            (list.nobodys_words(), &list.entries()[1].from[..]),
            (String::new(), &[3][..])
        );
        list.ends(1, done());
        assert_eq!(next(&mut list, FIRST)[0].from, [2, 3]);
    }
}

/// Nothing was left to do when they stopped in the middle, so that order was over before they went on.
#[test]
fn the_rest_finds_its_beginning_when_all_else_is_done() {
    for (later, before, whole) in [(3, "And tell", vec![2, 3]), (60, "", vec![3])] {
        let mut list = at_work();
        says(&mut list, "And tell");
        answers(&mut list, [Line::Done]);
        list.ends(1, done());
        assert_eq!(list.finishes().last(), Some(&Event::Over(1)));
        let mut rest = sentence(3, "Ana about it.");
        rest.began += Duration::from_secs(later);
        list.hears(rest);
        assert_eq!(list.nobodys_words(), before);
        let words = format!("{before} Ana about it.").trim_start().to_owned();
        let given = list.goes_whole(words.clone(), Instant::now()).0;
        assert_eq!((given.what, given.from), (What::Whole(words), whole));
    }
}

#[test]
fn behind_other_lines_only_their_last_sentence_is_not_clear_yet() {
    let mut list = at_work();
    says(&mut list, "Play some jazz.");
    says(&mut list, "And tell");
    answers(&mut list, [Line::Now(2, step("play some jazz")), Line::Wait]);
    assert_eq!(list.nobodys_words(), "And tell");
}

#[test]
fn a_hand_that_gets_the_rest_gets_the_beginning_too() {
    let mut list = at_work();
    says(&mut list, "And tell");
    answers(&mut list, [Line::Wait]);
    list.ends(1, done());
    says(&mut list, "Ana about it.");
    let both = format!("{} Ana about it.", list.nobodys_words());
    let given = list.goes_whole(both.clone(), Instant::now()).0;
    assert_eq!((given.what, &given.from[..]), (What::Whole(both), &[2, 3][..]));
    assert_eq!(list.nobodys_words(), "");
    // They go on, so all of it is one question again.
    list.talks();
    list.not_yet(given.id);
    assert_eq!(list.nobodys_words(), "And tell");
}

/// No answer came, so one hand got all of it. What the Director says later of a part of that reaches the same hand, and
/// nobody else begins with the part.
#[test]
fn what_went_along_with_all_that_they_said_is_a_part_of_it() {
    let mut list = heard(Helpers::default(), &["Open the mail.", "And the map."]);
    let parts = [Line::Now(1, step("open the mail")), Line::Now(2, step("open the map"))];
    answers(&mut list, parts);
    says(&mut list, "And the notes.");
    list.asks().unwrap();
    list.lost();
    list.finishes();
    assert_eq!(states(&list), ["dropped", "dropped", "now"]);
    assert_eq!(ids(&next(&mut list, FIRST)), [3]);
    // They go on before that is done.
    says(&mut list, "No, not the map.");
    list.asks().unwrap();
    let told: Vec<(Id, Vec<Id>)> = list.told().0.into_iter().map(|entry| (entry.id, entry.also)).collect();
    assert_eq!(told, [(3, vec![1, 2, 4])], "it gets a number for the notes, too");
    list.tells(Line::Change(2, step("open the photos")), allows);
    list.answered();
    assert_eq!(states(&list), ["dropped", "dropped", "taken"]);
    let all = "Open the mail. And the map. And the notes. No, not the map.";
    assert_eq!(list.turn(3), Some(Turn::Changes(What::Whole(all.into()))));
}

/// The Director was lost in the middle of an answer, while a hand waits for theirs. So one hand gets what they said, and
/// what is written down of it goes along.
#[test]
fn what_was_written_down_before_the_director_was_lost_goes_along() {
    let mut list = List::default();
    says(&mut list, "Send it to Ana.");
    list.finishes();
    next(&mut list, FIRST);
    says(&mut list, "Open the mail.");
    list.asks().unwrap();
    list.tells(Line::Now(2, step("open the mail")), allows);
    list.lost();
    list.ends(1, Ended::Asks("Which one?".into()));
    let given = goes_whole(&mut list);
    assert_eq!((given.id, states(&list)), (3, vec!["asks", "taken"]));
    list.talks();
    list.not_yet(given.id);
    assert_eq!(states(&list), ["asks", "now"], "they go on, so it is as it was");
}

/// Without the writer a hand reads what they said, and not what the Director made of it.
#[test]
fn whoever_writes_a_text_does_all_that_they_said_with_it() {
    let mut list = at_work();
    let text = Line::Text(3, "Ana".into());
    says(&mut list, "Play some jazz, open the map and tell Ana that I come.");
    answers(
        &mut list,
        [
            Line::Ready(2, step("play some jazz")),
            text,
            Line::Add(3, Part::Words("I come.".into())),
            Line::Ready(4, Step::Send(3)),
            Line::Ready(5, step("open the map")),
        ],
    );
    says(&mut list, "No, no jazz.");
    answers(&mut list, [Line::Undo(2)]);
    list.ends(1, done());
    list.finishes();
    let given = next(&mut list, FIRST);
    let words = "Play some jazz, open the map and tell Ana that I come. No, no jazz.";
    assert_eq!((given.len(), &given[0].what), (1, &What::Whole(words.into())));
    assert_eq!(given[0].from, [2, 3]);
    assert_eq!(states(&list), ["done", "dropped", "taken"], "nothing is left beside it");
    assert_eq!(list.get(given[0].id).unwrap().also, [3, 4, 5]);
}

/// It can be the "no" to a part of what that hand does.
#[test]
fn what_the_director_cannot_place_is_read_in_the_end_by_whoever_does_all_of_it() {
    for (line, hears) in [(Line::Undo(9), true), (Line::Done, false)] {
        let mut list = at_work();
        says(&mut list, "No, not that one.");
        answers(&mut list, [line]);
        assert_eq!(list.turn(1), None, "they may say more");
        list.finishes();
        if hears {
            answers(&mut list, [Line::Done]);
        }
        let all = "Open the mail. No, not that one.";
        let told = match hears {
            true => Turn::Changes(What::Whole(all.into())),
            false => Turn::Finished,
        };
        assert_eq!(list.turn(1), Some(told));
    }
}

/// "One moment" is nothing to do, and with this one they had asked for something.
#[test]
fn a_sentence_of_which_no_line_was_taken_is_known_as_that() {
    for (line, is_refused) in [(Line::Undo(9), true), (Line::Wait, false)] {
        let mut list = at_work();
        says(&mut list, "Find the train.");
        answers(&mut list, [line]);
        assert_eq!(
            (&*list.nobodys_words(), list.has_refused_words()),
            ("Find the train.", is_refused)
        );
        // Whoever gets what they say next gets it, too.
        says(&mut list, "The one to the coast.");
        answers(&mut list, [Line::Now(2, step("find the train to the coast"))]);
        assert!(!list.has_refused_words());
    }
}

/// The Director takes back what is done, and it can as well be about what somebody is at now.
#[test]
fn a_no_to_what_is_done_reaches_whoever_is_at_the_next() {
    let mut list = at_work();
    says(&mut list, "Tell Ana that I come.");
    list.ends(1, done());
    let id = goes_whole(&mut list).id;
    list.did(id, 8);
    says(&mut list, "No, not like that.");
    answers(&mut list, [Line::Undo(1)]);
    let both = "Tell Ana that I come. No, not like that.";
    assert_eq!(list.turn(id), Some(Turn::Changes(What::Whole(both.into()))));
}

/// They pressed the cross beside it in the app, so no sentence says so.
#[test]
fn whoever_reads_the_words_for_what_they_took_back_is_told() {
    let mut list = at_work();
    says(&mut list, "Tell Ana and Theo that I come, and play some jazz.");
    let lines = [
        Line::Text(2, "Ana".into()),
        Line::Add(2, Part::Words("I come.".into())),
        Line::Ready(3, Step::Send(2)),
        Line::Text(4, "Theo".into()),
        Line::Add(4, Part::Words("I come.".into())),
        Line::Ready(5, Step::Send(4)),
        Line::Ready(6, step("play some jazz")),
    ];
    answers(&mut list, lines);
    let ana = list.get(2).unwrap().what.clone();
    list.takes_back(Which::This(2));
    list.takes_back(Which::This(6));
    list.ends(1, done());
    list.finishes();
    let given = next(&mut list, FIRST);
    assert!(
        matches!(&given[0].what, What::Whole(words) if words.starts_with("Tell Ana and Theo")),
        "{given:?}"
    );
    // Nobody would know which text "send it" is about.
    assert_eq!(given[0].not_wanted, [ana, What::Do("play some jazz".into())]);
}

#[test]
fn what_a_hand_has_the_director_hears_and_has_not_to_answer() {
    let mut list = at_work();
    says(&mut list, "And the calendar.");
    list.asks().unwrap();
    let (_, sentences, taken) = list.told();
    assert_eq!((sentences.len(), taken), (2, vec![1]));
}

/// It gave the number that the list has for the whole, too.
#[test]
fn a_number_belongs_to_what_the_director_gave_it_to_last() {
    let mut list = List::default();
    says(&mut list, "Open the calendar.");
    goes_whole(&mut list);
    says(&mut list, "And look at Thursday.");
    list.not_yet(1);
    let id = goes_whole(&mut list).id;
    list.talks();
    list.asks().unwrap();
    list.tells(Line::Now(1, step("look at Thursday in the calendar")), allows);
    list.answered();
    says(&mut list, "And tell Ana that I come.");
    let lines = [
        Line::Text(id, "Ana".into()),
        Line::Add(id, Part::Words("I come.".into())),
    ];
    answers(&mut list, lines);
    let What::Text { text, .. } = &list.entries()[1].what else {
        panic!("{:?}", list.entries());
    };
    assert_eq!(text.whole(), "I come.");
    says(&mut list, "No, not to Ana.");
    answers(&mut list, [Line::Undo(id)]);
    assert_eq!(states(&list), ["taken", "dropped"]);
}
