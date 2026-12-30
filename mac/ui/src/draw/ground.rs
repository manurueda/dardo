//! How rows lie below each other: which on a plate together, and how far each
//! is from the next.

use std::ops::Range;

use crate::page::{First, Gap, Ground, Kind, Look, Row, Style};

/// From the edge of a plate to its first row, and to its last one.
pub const EDGE: f64 = 8.0;

/// What of a row tells where it lies.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Place {
    pub ground: Ground,
    pub gap: Gap,
    /// Its words begin after a sign.
    pub is_in: bool,
    /// It is about the row above it, and has a button of its own.
    pub holds: bool,
    pub told: Option<Told>,
    /// It says what was used, and is nearer to the plate over it than others are.
    pub is_tally: bool,
    /// It is the key that invites to look, which has a light under it.
    pub invites: bool,
    /// Small words that may go on in a next line, with no air of their own.
    pub is_low: bool,
}

/// How a thing that one can say stands on the page.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Told {
    /// Its words are large, and it is the first one.
    Large,
    Marked,
    /// With nothing before it: it is so by itself.
    Bare,
}

/// Of a page.
#[derive(Debug, PartialEq, Default)]
pub struct Laid {
    /// The first row of each plate, and the one after its last.
    pub plates: Vec<Range<usize>>,
    /// The rows with a line between them and the next one, and whether the words of
    /// that one begin after a sign: the line begins with them.
    pub lined: Vec<(usize, bool)>,
    /// Between a row and the next one.
    pub gaps: Vec<f64>,
    /// Over the first row, and under the last one: a plate goes beyond them.
    pub ends: [f64; 2],
    /// The row with a light under it.
    pub lit: Option<usize>,
    /// The row of what was used with another one under it: the line between those is a whole point.
    pub counted: Option<usize>,
}

impl Place {
    pub fn of(row: &Row) -> Place {
        let has = |is: fn(&Kind) -> bool| row.controls.iter().any(|control| is(&control.kind));
        Place {
            is_tally: has(|kind| matches!(kind, Kind::Tally(_))),
            invites: has(|kind| {
                matches!(
                    kind,
                    Kind::Button {
                        look: Look::Invites,
                        ..
                    }
                )
            }),
            is_low: row.wraps && row.style == Style::Label,
            ground: row.ground,
            gap: row.gap,
            is_in: row.sign.is_some() || row.round.is_some() || row.is_under,
            holds: row.is_under && !row.controls.is_empty(),
            told: row.controls.iter().find_map(|control| match &control.kind {
                Kind::Phrase(phrase) if phrase.is_large => Some(Told::Large),
                Kind::Phrase(phrase) if phrase.first == First::Nothing => Some(Told::Bare),
                Kind::Phrase(_) => Some(Told::Marked),
                _ => None,
            }),
        }
    }

    fn is_on_a_plate(&self) -> bool {
        self.ground == Ground::Plate
    }
}

/// `between`: from what is over a plate to that.
pub fn lay(rows: &[Place], between: f64) -> Laid {
    let mut laid = Laid::default();
    for (place, row) in rows.iter().enumerate() {
        let before = place.checked_sub(1).map(|before| &rows[before]);
        let goes_on = before.is_some_and(Place::is_on_a_plate) && row.is_on_a_plate() && row.gap != Gap::Wide;
        if goes_on {
            laid.gaps.push(match row.gap {
                Gap::None if row.holds => EDGE,
                Gap::None => 0.0,
                _ => 2.0 * EDGE,
            });
            if row.gap == Gap::Usual {
                laid.lined.push((place - 1, row.is_in));
            }
        } else if let Some(before) = before {
            laid.gaps.push(apart(before, row, between));
        }
        match laid.plates.last_mut() {
            Some(plate) if goes_on => plate.end = place + 1,
            _ if row.is_on_a_plate() => laid.plates.push(place..place + 1),
            _ => {}
        }
    }
    let beyond = |row: Option<&Place>| {
        if row.is_some_and(Place::is_on_a_plate) {
            EDGE
        } else {
            0.0
        }
    };
    laid.ends = [beyond(rows.first()), beyond(rows.last())];
    laid.lit = rows.iter().position(|row| row.invites);
    laid.counted = rows.windows(2).position(|two| two.iter().all(|row| row.is_tally));
    laid
}

fn apart(above: &Place, below: &Place, between: f64) -> f64 {
    let gap = match (above.told, below.told) {
        _ if below.invites => 14.0,
        _ if above.invites => {
            if below.is_low {
                12.0
            } else {
                6.0
            }
        }
        _ if below.is_tally && above.is_on_a_plate() => 10.0,
        (Some(Told::Large), _) | (_, Some(Told::Large)) => 16.0,
        // Those that are so by themselves have a name, and are closer.
        (Some(Told::Bare), Some(Told::Bare)) => 6.0,
        (None, Some(Told::Bare)) => 8.0,
        (Some(_), None) => 22.0,
        (Some(_), Some(_)) if below.gap == Gap::Wide => 18.0,
        _ => between_grounds(above, below, between),
    };
    let plates = [above, below].into_iter().filter(|place| place.is_on_a_plate());
    gap + EDGE * plates.count() as f64
}

fn between_grounds(above: &Place, below: &Place, between: f64) -> f64 {
    match (above.ground, below.ground) {
        (Ground::Head, _) => 6.0,
        (_, Ground::Head) => 18.0,
        _ if below.gap == Gap::None => 2.0,
        (_, Ground::Plate) => between,
        (Ground::Window, Ground::Window) => 10.0,
        (Ground::Plate, Ground::Window) => 18.0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::page::{button, line};

    const BETWEEN: f64 = 14.0;

    const fn place(ground: Ground, gap: Gap) -> Place {
        Place {
            ground,
            gap,
            is_in: false,
            holds: false,
            told: None,
            is_tally: false,
            invites: false,
            is_low: false,
        }
    }

    const TITLE: Place = place(Ground::Window, Gap::Usual);
    const HEAD: Place = place(Ground::Head, Gap::Usual);
    const ROW: Place = place(Ground::Plate, Gap::Usual);
    const CLOSE: Place = place(Ground::Plate, Gap::None);
    const APART: Place = place(Ground::Plate, Gap::Wide);

    #[test]
    fn rows_lie_on_one_plate_until_something_else_begins() {
        let rows = [TITLE, ROW, ROW, CLOSE, APART, TITLE, ROW, CLOSE, CLOSE];
        let laid = lay(&rows, BETWEEN);
        assert_eq!(laid.plates, [1..4, 4..5, 6..9]);
        assert_eq!(laid.lined, [(1, false)], "not over what is about the row above it");
        assert_eq!(laid.gaps.len(), rows.len() - 1);
        assert_eq!(laid.ends, [0.0, EDGE], "it ends with a plate");
    }

    #[test]
    fn what_is_about_the_row_above_is_close_to_it() {
        let about = place(Ground::Window, Gap::None);
        let laid = lay(&[TITLE, about, TITLE], BETWEEN);
        assert!(laid.plates.is_empty() && laid.lined.is_empty());
        let [close, usual] = laid.gaps[..] else {
            panic!("two gaps between three rows");
        };
        assert!(close < usual, "{:?}", laid.gaps);
        assert_eq!(lay(&[], BETWEEN), Laid::default());
    }

    #[test]
    fn two_buttons_below_each_other_do_not_touch() {
        let chooses = Place {
            is_in: true,
            holds: true,
            ..CLOSE
        };
        let laid = lay(&[ROW, chooses, chooses, CLOSE], BETWEEN);
        assert_eq!(laid.gaps, [EDGE, EDGE, 0.0], "words alone stay close");
        assert!(laid.plates.len() == 1 && laid.plates[0] == (0..4) && laid.lined.is_empty());
        let voice = line("Voice").close().under();
        assert!(!Place::of(&voice).holds);
        assert!(Place::of(&voice.with(button("Fetch", |_| {}))).holds);
        assert!(!Place::of(&line("Speak out loud").with(button("Hear", |_| {}))).holds);
    }

    #[test]
    fn a_line_begins_where_the_words_under_it_do() {
        let signed = Place { is_in: true, ..ROW };
        let laid = lay(&[ROW, signed, ROW], BETWEEN);
        assert_eq!(laid.lined, [(0, true), (1, false)]);
    }

    #[test]
    fn what_one_can_say_stands_as_it_was_drawn() {
        let told = |told| Place {
            told: Some(told),
            ..TITLE
        };
        let version = Place {
            gap: Gap::Wide,
            ..told(Told::Marked)
        };
        let rows = [
            TITLE,
            told(Told::Large),
            told(Told::Marked),
            told(Told::Marked),
            version,
            TITLE,
            told(Told::Bare),
            told(Told::Bare),
        ];
        assert_eq!(lay(&rows, BETWEEN).gaps, [16.0, 16.0, 10.0, 18.0, 22.0, 8.0, 6.0]);
    }

    /// As it was drawn: 10 from what is wrong to what was used, 14 from there to the key, and 9 from that without its
    /// side to what is below.
    #[test]
    fn the_key_has_its_room_and_its_light() {
        let invites = Place { invites: true, ..TITLE };
        let used = Place {
            is_tally: true,
            ..APART
        };
        let laid = lay(
            &[TITLE, ROW, used, Place { is_tally: true, ..ROW }, invites, TITLE],
            BETWEEN,
        );
        assert_eq!(
            laid.gaps,
            [14.0 + EDGE, 10.0 + 2.0 * EDGE, 2.0 * EDGE, 14.0 + EDGE, 6.0]
        );
        assert_eq!((laid.plates, laid.lit), (vec![1..2, 2..4], Some(4)));
        assert_eq!((laid.lined, laid.counted), (vec![(2, false)], Some(2)));
        let laid = lay(&[TITLE, invites, TITLE], BETWEEN);
        assert_eq!((laid.gaps, laid.lit), (vec![14.0, 6.0], Some(1)), "nothing was used");
        let records = Place { is_low: true, ..TITLE };
        let gaps = lay(&[invites, records, TITLE], BETWEEN).gaps;
        assert_eq!(
            gaps,
            [12.0, 10.0],
            "its words are as far from the key as any at the foot"
        );
    }
    /// As it was drawn: from plate to plate 16, and with a name for the next one 18 to
    /// that and 22 from there, of which the name itself is 16.
    #[test]
    fn a_plate_is_near_its_name_and_far_from_the_one_before() {
        let laid = lay(&[ROW, APART, HEAD, ROW], 16.0);
        assert_eq!(laid.plates, [0..1, 1..2, 3..4]);
        assert_eq!(laid.gaps, [16.0 + 2.0 * EDGE, 18.0 + EDGE, 6.0 + EDGE]);
    }
}
