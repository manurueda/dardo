//! The row under what did not work: at its beginning what reports it, and at its end the buttons to go on.

use dardo_system::Rect;

pub(crate) const HIGH: f64 = 30.0;
/// From a button to the next one.
const GAP: f64 = 6.0;
/// The least between what reports it and the buttons: its ground, which is there while the pointer
/// is, goes that far.
const APART: f64 = 8.0;

/// How wide what reports it is, with its flag and without it.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Report {
    pub flagged: f64,
    pub bare: f64,
}

/// Where all of them are, from the top left corner of the row, for who reads from the left.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Foot {
    pub report: Rect,
    pub has_flag: bool,
    /// In the order in which they were given.
    pub ways: Vec<Rect>,
    pub high: f64,
}

impl Report {
    fn wide(self, has_flag: bool) -> f64 {
        if has_flag { self.flagged } else { self.bare }
    }

    /// In one row with the buttons.
    fn beside(self, has_flag: bool, ways: &[f64]) -> f64 {
        let apart = if ways.is_empty() { 0.0 } else { APART };
        self.wide(has_flag) + apart + in_a_row(ways)
    }
}

/// How wide the row has to be, and never wider than `most`: before something of it goes, the card gets wider.
pub(crate) fn needs(most: f64, report: Report, ways: &[f64]) -> f64 {
    let looks = [report.beside(true, ways), report.beside(false, ways), in_a_row(ways)];
    let one_by_one = ways.iter().copied().fold(0.0, f64::max).min(most);
    looks.into_iter().find(|wide| *wide <= most).unwrap_or(one_by_one)
}

/// In a row so wide. The first of the `ways` is the likelier one, and stands at the end. Where there is no room for all
/// of it the flag goes first, and then what reports it goes under them. The buttons keep their pictures.
pub(crate) fn foot(room: f64, report: Report, ways: &[f64]) -> Foot {
    let is_all_there = |has_flag: &bool| report.beside(*has_flag, ways) <= room;
    if let Some(has_flag) = [true, false].into_iter().find(is_all_there) {
        return Foot {
            report: Rect::new(0.0, 0.0, report.wide(has_flag), HIGH),
            has_flag,
            ways: from_the_end(room, ways),
            high: HIGH,
        };
    }
    let ways: Vec<Rect> = match in_a_row(ways) <= room {
        true => from_the_end(room, ways),
        false => {
            let rows = ways.iter().map(|wide| wide.min(room)).zip(0..);
            let places = rows.map(|(wide, row)| Rect::new(room - wide, f64::from(row) * (HIGH + GAP), wide, HIGH));
            places.collect()
        }
    };
    let under = ways.last().map_or(0.0, |last| last.bottom() + GAP);
    let has_flag = report.flagged <= room;
    Foot {
        report: Rect::new(0.0, under, report.wide(has_flag).min(room), HIGH),
        has_flag,
        ways,
        high: under + HIGH,
    }
}

fn in_a_row(ways: &[f64]) -> f64 {
    ways.iter().sum::<f64>() + GAP * ways.len().saturating_sub(1) as f64
}

fn from_the_end(room: f64, ways: &[f64]) -> Vec<Rect> {
    let mut end = room;
    let places = ways.iter().map(|wide| {
        let place = Rect::new(end - wide, 0.0, *wide, HIGH);
        end = place.x - GAP;
        place
    });
    places.collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// On the usual card, and on the widest.
    const USUAL: f64 = 344.0;
    const MOST: f64 = 394.0;

    fn report(words: f64) -> Report {
        Report {
            flagged: words + 21.0,
            bare: words,
        }
    }

    /// What reports it, and each of the others: from where to where, and in which row.
    fn places(foot: &Foot) -> Vec<(f64, f64, f64)> {
        let all = foot.ways.iter().chain([&foot.report]);
        all.map(|place| (place.x, place.right(), place.y / (HIGH + GAP)))
            .collect()
    }

    #[test]
    fn the_likelier_one_stands_at_the_end() {
        let usual = foot(USUAL, report(80.0), &[118.0, 98.0]);
        assert!(usual.has_flag);
        assert_eq!(
            places(&usual),
            [(226.0, 344.0, 0.0), (122.0, 220.0, 0.0), (0.0, 101.0, 0.0)]
        );
        assert_eq!(usual.high, HIGH);
    }

    #[test]
    fn it_is_wider_before_something_goes() {
        for (way, wide, has_flag, rows) in [
            (100.0, 335.0, true, 1.0),
            (129.0, 393.0, true, 1.0),
            (135.0, 384.0, false, 1.0),
            // The buttons have a row of their own.
            (150.0, 306.0, true, 2.0),
            (190.0, 386.0, true, 2.0),
            // And here each of them has one.
            (200.0, 200.0, true, 3.0),
            (500.0, MOST, true, 3.0),
        ] {
            let ways = [way; 2];
            assert_eq!(needs(MOST, report(100.0), &ways), wide, "{way}");
            // As wide as another card is, too.
            for room in [wide.max(USUAL), MOST] {
                let foot = foot(room, report(100.0), &ways);
                let high = rows * (HIGH + GAP) - GAP;
                assert_eq!((foot.has_flag, foot.high), (has_flag, high), "{way} in {room}");
                let places: Vec<_> = foot.ways.iter().chain([&foot.report]).collect();
                for (n, place) in places.iter().enumerate() {
                    let is_inside = place.x >= 0.0 && place.right() <= room && place.bottom() <= foot.high;
                    assert!(is_inside, "{way} in {room}: {place:?}");
                    let others = &places[n + 1..];
                    assert!(
                        others.iter().all(|other| place.common(**other).is_none()),
                        "{way} in {room}"
                    );
                }
            }
        }
    }

    #[test]
    fn with_nothing_to_go_on_there_is_what_reports_it() {
        let alone = foot(USUAL, report(80.0), &[]);
        assert_eq!((alone.report, alone.has_flag), (Rect::new(0.0, 0.0, 101.0, HIGH), true));
        assert_eq!((alone.high, needs(MOST, report(80.0), &[])), (HIGH, 101.0));
        let long = foot(USUAL, report(400.0), &[400.0]);
        assert!(long.report.right() <= USUAL && long.ways[0].x >= 0.0);
    }
}
