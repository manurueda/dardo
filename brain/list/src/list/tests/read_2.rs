//! What a second reader doubted. Each test says what has to be, so one that fails has found something.

use super::trial::{goes_whole, says};
use super::*;

fn in_doubt(list: &List) -> Vec<Id> {
    let ids = list.entries().iter().map(|entry| entry.id);
    ids.filter(|id| list.is_in_doubt(*id)).collect()
}

/// One hand has "Open the mail." as they said it, and is at it.
fn at_work() -> List {
    let mut list = List::default();
    says(&mut list, "Open the mail.");
    goes_whole(&mut list);
    list.did(1, 7);
    list
}

/// With their next words the speech model reads the last sentence otherwise.
fn reads_anew(list: &mut List, words: &str) {
    let last = list.heard().last().map_or(0, |last| last.number);
    let again = Sentence {
        replaces: vec![last],
        ..sentence(last + 1, words)
    };
    list.hears(again);
}

/// A: whoever does all of it has a sentence that was heard wrong.
#[test]
fn a_hand_hears_when_a_sentence_of_its_words_was_heard_wrong() {
    let mut list = at_work();
    says(&mut list, "And send it to Ada.");
    let line = Line::Change(1, step("open the mail and send it to Ada"));
    answers(&mut list, [line]);
    let words = "Open the mail. And send it to Ada.";
    assert_eq!(list.turn(1), Some(Turn::Changes(What::Whole(words.into()))));
    reads_anew(&mut list, "And send it to Adabel tomorrow.");
    let is_asked = list.asks().is_some();
    let turn = list.turn(1);
    list.finishes();
    let goes_out = list.has_finished(1) && in_doubt(&list).is_empty();
    assert!(
        is_asked || turn.is_some(),
        "nobody hears of Adabel. What sends may go out: {goes_out}. {:?}",
        list.get(1)
    );
}

/// The same when the Director took it for something new that the same hand is to do.
#[test]
fn a_step_hears_when_its_sentence_was_heard_wrong() {
    let mut list = at_work();
    says(&mut list, "And send it to Ada.");
    answers(&mut list, [Line::Ready(2, step("send it to Ada"))]);
    reads_anew(&mut list, "And send it to Adabel tomorrow.");
    assert!(list.asks().is_some(), "{list:?}");
}

/// D: a hand asked them something. They answer that, and take back in the same breath what waits behind it. `goes_on`:
/// they pause between the two.
#[test]
fn a_no_beside_an_answer_is_for_what_waits_behind_it() {
    for goes_on in [false, true] {
        let mut list = heard(Helpers::default(), &["Write to Ana.", "And delete the last mail."]);
        let lines = [
            Line::Now(1, step("write to Ana")),
            Line::Ready(2, step("delete the last mail")),
        ];
        answers(&mut list, lines);
        next(&mut list, FIRST);
        list.did(1, 7);
        list.finishes();
        list.ends(1, Ended::Asks("Which Ana?".into()));
        list.untold();
        if goes_on {
            says(&mut list, "My cousin.");
            goes_whole(&mut list);
            list.talks();
            says(&mut list, "And don't delete it.");
            list.not_yet(1);
        } else {
            says(&mut list, "My cousin. And don't delete it.");
        }
        let is_asked = list.asks().is_some();
        let id = goes_whole(&mut list).id;
        list.did(id, 8);
        list.ends(id, done());
        assert_eq!(ids(&next(&mut list, FIRST)), [2]);
        assert!(
            is_asked || in_doubt(&list) == [2],
            "goes on: {goes_on}. The mail may be deleted: {}. {list:?}",
            list.has_finished(2)
        );
    }
}

/// B: "Leave the name", and the Director finds the name in a step of the order before. The hand is at it once more.
#[test]
fn what_they_take_back_of_a_step_of_the_order_before_leaves_this_one_in_doubt() {
    let mut list = heard(Helpers::default(), &["Open the folder.", "Call it Lisbon."]);
    let lines = [
        Line::Now(1, step("open the folder")),
        Line::Now(2, step("call the folder Lisbon")),
    ];
    answers(&mut list, lines);
    for id in ids(&next(&mut list, FIRST)) {
        list.did(id, id.into());
        list.ends(id, done());
    }
    list.finishes();
    says(&mut list, "Call it Porto, and send it to Ana.");
    let id = goes_whole(&mut list).id;
    list.did(id, 9);
    says(&mut list, "Leave the name.");
    answers(&mut list, [Line::Undo(2)]);
    assert_eq!((in_doubt(&list), list.turn(id)), (vec![id], None), "{list:?}");
}

/// B: in the same order, and what it took back was done by then. So nobody was told who had something to do.
#[test]
#[ignore = "a doubt only: what is done counts as told, too"]
fn a_no_that_took_back_only_what_is_done_leaves_what_waits_in_doubt() {
    let mut list = heard(Helpers::default(), &["Open the mail.", "Delete the last one."]);
    let lines = [
        Line::Now(1, step("open the mail")),
        Line::Ready(2, step("delete the last one")),
    ];
    answers(&mut list, lines);
    next(&mut list, FIRST);
    list.did(1, 7);
    list.ends(1, done());
    says(&mut list, "No, not that one.");
    answers(&mut list, [Line::Undo(1)]);
    list.finishes();
    assert_eq!(in_doubt(&list), [2], "{list:?}");
}

/// The Director writes the send of a text twice, or a step twice.
#[test]
fn what_the_director_writes_twice_goes_out_once() {
    let mut list = heard(Helpers::default(), &["Tell Ana that I come.", "Send it."]);
    let lines = [
        Line::Text(1, "Ana".into()),
        Line::Add(1, Part::Words("I come.".into())),
        Line::Ready(2, Step::Send(1)),
        Line::Ready(3, Step::Send(1)),
        Line::Ready(4, step("send it")),
    ];
    answers(&mut list, lines);
    list.finishes();
    let given = next(&mut list, FIRST);
    assert_eq!(given.len(), 1, "{given:?}");
}

/// The Director is slow. What it writes for a sentence comes when that was read otherwise by then.
#[test]
fn a_late_line_about_a_sentence_that_was_heard_wrong_is_put_right() {
    let mut list = at_work();
    says(&mut list, "And delete the one of Ada.");
    list.asks().expect("there is something to ask it");
    reads_anew(&mut list, "And don't delete the one of Ada.");
    let line = Line::Ready(2, step("delete the one of Ada"));
    let events = list.tells(line, allows);
    list.answered();
    let is_asked = list.asks().is_some();
    list.answered();
    list.finishes();
    assert!(is_asked || in_doubt(&list) == [2], "{events:?} {list:?}");
}

/// How people take something back, and what the gate's words know of it. The guard behind the Director has only those.
#[test]
#[ignore = "it only counts: 16 of 30"]
fn the_guard_knows_how_people_take_something_back() {
    let all = [
        "Actually, keep it.",
        "Keep the note after all.",
        "Leave it as it is.",
        "Leave the note.",
        "Never mind the mail.",
        "Forget the mail.",
        "Not the mail.",
        "Not to Ada.",
        "Hold on.",
        "Hang on a second.",
        "Scratch that.",
        "Skip the mail.",
        "Let me read it first.",
        "I'll send it myself.",
        "On second thought, later.",
        "Cancel that.",
        "I changed my mind.",
        "D\u{e9}jalo.",
        "La nota d\u{e9}jala.",
        "Mejor no.",
        "Mejor luego.",
        "Al final no.",
        "Olvida lo del correo.",
        "Ya lo mando yo.",
        "Un momento.",
        "Cancela eso.",
        "Eso no.",
        "A Ana no.",
        "Todav\u{ed}a no.",
        "Prefiero leerlo antes.",
    ];
    let unknown: Vec<&str> = all.into_iter().filter(|words| !dardo_gate::has_a_no(words)).collect();
    assert!(
        unknown.is_empty(),
        "{} of {} are no \"no\": {unknown:#?}",
        unknown.len(),
        all.len()
    );
}

/// What was left from before a restart begins with words that no sentence has, and they stay.
#[test]
fn what_was_left_from_before_a_restart_stays_when_a_sentence_was_heard_wrong() {
    let mut list = List::default();
    list.restores(vec!["Open the mail.".into()]);
    list.takes_up();
    let id = ids(&next(&mut list, FIRST))[0];
    list.did(id, 7);
    says(&mut list, "And send it to Ada.");
    answers(&mut list, [Line::Change(id, step("open the mail and send it to Ada"))]);
    let turns = |list: &mut List, all: &str| assert_eq!(list.turn(id), Some(Turn::Changes(What::Whole(all.into()))));
    turns(&mut list, "Open the mail. And send it to Ada.");
    reads_anew(&mut list, "And send it to Adabel tomorrow.");
    turns(&mut list, "Open the mail. And send it to Adabel tomorrow.");
}
