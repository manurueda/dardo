//! What the reader of the whole doubted.

use super::*;

/// The app is slow with the first line of an entry. Its hand lets go at once, and the list hears what came of the line only
/// then, as a session tells it. Until then nobody can put it back.
#[test]
fn what_they_take_back_in_its_first_line_goes_back_too() {
    for (line, state) in [
        (Line::Undo(1), "undoing"),
        (Line::Change(1, step("open the notes")), "undoing"),
    ] {
        let said = format!("{line:?}");
        let mut list = heard(Helpers::default(), &["Open the photos."]);
        answers(&mut list, [Line::Now(1, step("open the photos"))]);
        assert_eq!(ids(&next(&mut list, FIRST)), [1]);
        list.runs(1, 7);
        list.hears(sentence(2, "No, not that."));
        answers(&mut list, [line]);
        assert!(list.turn(1).is_some(), "{said}");
        list.ends(1, Ended::GivesBack);
        assert_eq!((next(&mut list, FIRST), list.has_open()), (vec![], true), "{said}");
        list.did(1, 7);
        assert_eq!(states(&list), [state], "{said}: {:?}", list.entries());
        assert_eq!(next(&mut list, FIRST)[0].undoes, [7], "{said}");
    }
}
