//! One of several things, on a tile of its own: what it is about, its name, and
//! a few words under that. And the same as one of a list, where only its name is.

use dardo_stage::Text;
use dardo_stage::lettering::Weight;
use objc2_foundation::{NSPoint, NSRect, NSSize};

use super::faces::{LISTED, State};
use super::look::{ANSWER, CHOSEN, INK, PALE, Shade, TOUCHED, Theme};
use super::plates::{ROUND, draw_plate, edged};
use super::shapes::{area, fill, plate};
use super::signs;
use super::words::Setting;
use crate::page::{Front, Style, Tile, Under};

/// A tile, and one of the list.
pub const SIZE: NSSize = NSSize::new(228.0, 96.0);
pub const NAME: NSSize = NSSize::new(196.0, 34.0);
/// Where the sign is in both, how large, and where the words begin.
const SIGN: [f64; 2] = [16.0, 18.0];
const NAMED: f64 = 44.0;
/// How far down in a tile the middle of the name is, and where the words under that begin.
pub const LINE: f64 = 27.0;
const UNDER: f64 = 39.0;
/// After the words.
const FREE: f64 = 16.0;
/// So many lines have room under the name.
const LINES: usize = 2;
/// In search of the width at which the lines are as long as each other.
const STEPS: usize = 6;

pub fn size(is_tile: bool) -> NSSize {
    if is_tile { SIZE } else { NAME }
}

/// `whole` can be wider than a tile: the words have the room that they have in the others.
pub fn draw(tile: &Tile, whole: NSRect, state: State) {
    draw_plate(whole, ROUND, state.theme.is_strong);
    let touched = match state {
        State { is_down: true, .. } => Some(CHOSEN),
        State { is_near: true, .. } => Some(TOUCHED),
        _ => None,
    };
    if let Some(shade) = touched {
        fill(&plate(whole, ROUND), shade);
    }
    let NSPoint { x, y } = whole.origin;
    draw_name(
        tile,
        area(x, y, SIZE.width, 2.0 * LINE),
        State { is_on: false, ..state },
    );
    draw_under(tile, whole, state.theme);
}

/// The words under its name.
pub fn draw_under(tile: &Tile, whole: NSRect, theme: Theme) {
    let NSPoint { x, y } = whole.origin;
    let (text, wide) = under(tile, theme);
    text.paint_in(area(x + NAMED, y + UNDER, wide, text.size().height));
}

/// Under the one of the list that is open.
pub fn draw_mark(whole: NSRect, theme: Theme) {
    let shape = |area: NSRect| plate(area, LISTED);
    fill(&shape(whole), CHOSEN);
    if theme.is_strong {
        edged(whole, shape);
    }
}

/// In a row of a list, or in the first line of a tile.
pub fn draw_name(tile: &Tile, whole: NSRect, state: State) {
    let NSRect { origin, size } = whole;
    let [left, side] = SIGN;
    let ink = if state.is_on { INK } else { PALE };
    let place = area(origin.x + left, origin.y, side, size.height);
    match &tile.front {
        Front::Sign(sign) => signs::draw(*sign, place, side, ink),
        Front::Letter(letter) => {
            let setting = name().inked(ink);
            // In the middle of where a sign would be, and as wide as it needs.
            let wide = setting.width(letter);
            let place = area(place.mid().x - wide / 2.0, place.origin.y, wide, place.size.height);
            setting.write(letter, place, state.theme);
        }
    }
    let room = area(origin.x + NAMED, origin.y, room(size.width), size.height);
    name().write(&tile.name, room, state.theme);
}

/// Of the words in a tile, or in a row of the list.
fn room(width: f64) -> f64 {
    let free = if width < SIZE.width { FREE / 2.0 } else { FREE };
    width - NAMED - free
}

fn name() -> Setting {
    Setting::of(Style::Body).weighing(Weight::Medium)
}

/// Whether one sees all that it says: its name, and on a tile the words under that.
pub fn is_whole(tile: &Tile, is_tile: bool) -> bool {
    let theme = Theme::default();
    let name = name().text(&tile.name, room(size(is_tile).width), theme);
    !(name.is_cut() || is_tile && under(tile, theme).0.is_cut())
}

/// The words under the name, in lines as long as each other: no short word is left alone.
/// And how wide their room is.
fn under(tile: &Tile, theme: Theme) -> (Text, f64) {
    let (words, ink): (&str, Shade) = match &tile.under {
        Under::Said(words) | Under::Seen(words, _) => (words, ANSWER),
        Under::About(words) => (words, PALE),
    };
    let setting = Setting::of(Style::Body).inked(ink).wrapped(true);
    let set = |width: f64| setting.tried(words, width, theme).at_most(LINES);
    let mut wide = room(SIZE.width);
    let all = set(wide);
    if all.is_cut() || all.size().height <= setting.pitch() {
        return (all, wide);
    }
    // None of them is broken.
    let longest = words.split_whitespace().map(|word| setting.width(word));
    let mut narrow = longest.fold(wide / 2.0, f64::max).min(wide);
    for _ in 0..STEPS {
        let middle = narrow.midpoint(wide);
        match set(middle).is_cut() {
            true => narrow = middle,
            false => wide = middle,
        }
    }
    let wide = wide.ceil();
    (set(wide), wide)
}

#[cfg(test)]
mod tests {
    use dardo_app::View;
    use dardo_language::Written;

    use super::*;
    use crate::own::Own;
    use crate::page::{Cards, Sign, Tiles};
    use crate::pages::{knows, say};
    use crate::shown::Body;
    use crate::testing::samples::ready;

    /// The names of the user end in dots there, and ours never do.
    #[test]
    fn a_kind_and_what_one_says_have_room_in_every_language() {
        let mut cut = vec![];
        for language in Written::all() {
            let Body::Tiles(Tiles { tiles, .. }) = say::body(&say::tests::in_language(language), &Own::default())
            else {
                panic!("{language:?}: nobody looks for anything");
            };
            let no_room = tiles
                .iter()
                .filter(|tile| !is_whole(tile, true) || !is_whole(tile, false));
            cut.extend(no_room.map(|tile| format!("{}: {}", language.code(), tile.heard())));
        }
        assert!(cut.is_empty(), "{cut:#?}");
    }

    /// Of what Dardo knows of somebody who has told it nothing: only our own words.
    #[test]
    fn the_first_two_cards_have_room_in_every_language() {
        let mut cut = vec![];
        for language in Written::all() {
            let view = View {
                shown_in: Some(language),
                ..ready()
            };
            let Body::Cards(Cards { tiles, none, .. }) = knows::body(&view, &Own::default()) else {
                panic!("{language:?}: they lie on tiles");
            };
            assert_eq!(tiles.len(), 2);
            let no_room = tiles
                .iter()
                .filter(|tile| !is_whole(tile, true) || !is_whole(tile, false));
            cut.extend(no_room.map(|tile| format!("{}: {}", language.code(), tile.heard())));
            // Each on one line, over all of them.
            let across = 3.0 * SIZE.width;
            let lines = none.expect("what one can say").into_iter();
            cut.extend(lines.filter(|line| name().width(line) > across));
        }
        assert!(cut.is_empty(), "{cut:#?}");
    }

    #[test]
    fn what_has_no_room_ends_in_dots_and_no_word_is_broken() {
        let tile = |under: &str| Tile {
            front: Front::Sign(Sign::Send),
            name: "Messages".into(),
            under: Under::About(under.into()),
        };
        let lines = |words: &str| {
            let (text, wide) = under(&tile(words), Theme::default());
            let lines = text.size().height / Setting::of(Style::Body).pitch();
            (lines.round(), wide)
        };
        let widest = room(SIZE.width);
        assert_eq!(lines("Your sister"), (1.0, widest));
        let (many, wide) = lines("Your sister, and she lives in Lisbon");
        assert!(many == 2.0 && wide < widest, "{many} {wide}");
        let word = "Benachrichtigungen";
        let (many, wide) = lines(&format!("{word} an"));
        let needs = Setting::of(Style::Body).width(word);
        assert!(many <= 2.0 && wide >= needs.floor(), "{many} {wide} {needs}");
        let long = "Your sister, she lives in Lisbon, and you write to her every Sunday morning";
        assert_eq!(lines(long), (2.0, widest));
        assert!(!is_whole(&tile(long), true) && is_whole(&tile(long), false));
        assert!(is_whole(&tile("Your sister, and she lives in Lisbon"), true));
    }
}
