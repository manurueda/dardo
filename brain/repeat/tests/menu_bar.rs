//! How much of what goes on by itself has room in the menu bar is plain logic of the app: here it is tried without a
//! Mac.

#[path = "../../../mac/ui/src/shell/room.rs"]
mod room;
#[path = "../../../mac/ui/src/page/round.rs"]
mod round;

mod page {
    pub use crate::round::{Beside, Round};
}

use page::{Beside, Round};
use room::Room;

fn two() -> Beside {
    let round = |app: &str| Round::at(0.0, 300.0, 600, false).of(Some(app.into()));
    Beside {
        rounds: vec![round("Mail"), round("Messages")],
        says: "4 min".into(),
        means: "Every 10 min: See whether Ada has written".into(),
    }
}

/// So many seconds in an app that fills the screen, and a moment out of it.
fn visits(room: &mut Room, seconds: u32) {
    (0..seconds).for_each(|_| room.look(false));
    (0..2).for_each(|_| room.look(true));
}

#[test]
fn all_of_it_is_there_after_an_app_that_filled_the_screen() {
    let is_less = |seconds: &u32| {
        let mut room = Room::default();
        room.look(true);
        visits(&mut room, *seconds);
        room.fits(two()) != Some(two())
    };
    let less: Vec<u32> = (1..=20).filter(is_less).collect();
    assert!(less.is_empty(), "less of it is there after so many seconds: {less:?}");
}

#[test]
fn there_is_a_ring_to_click_after_three_short_visits_to_one() {
    let mut room = Room::default();
    room.look(true);
    (0..3).for_each(|_| visits(&mut room, 4));
    assert!(room.fits(two()).is_some(), "only the dart is left");
}
