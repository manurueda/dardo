//! The row under what did not work: at its beginning what reports it, and at its end the buttons to go on.

use dardo_system::Rect;

pub(crate) const HIGH: f64 = 30.0;
/// From a button to the next one.
const GAP: f64 = 6.0;
/// The least between what reports it and the buttons: its ground, which is there while the pointer
/// is, goes that far.
const APART: f64 = 8.0;

/// How wide something is with the picture before its words, and without it.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Wide {
    pub pictured: f64,
    pub bare: f64,
}

/// Where all of them are, from the top left corner of the row, for who reads from the left.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Foot {
    pub report: Rect,
    pub has_flag: bool,
    /// In the order in which they were given.
    pub ways: Vec<Rect>,
    pub have_icons: bool,
    pub high: f64,
}

impl Wide {
    fn of(self, is_pictured: bool) -> f64 {
        if is_pictured { self.pictured } else { self.bare }
    }
}

/// In a row so wide. The first of the `ways` is the likelier one, and stands at the end. Where there is no room for all of
/// it the flag goes first, then the icons, and then what reports it goes under them.
pub(crate) fn foot(room: f64, report: Wide, ways: &[Wide]) -> Foot {
    let gaps = GAP * ways.len().saturating_sub(1) as f64;
    let wide = |have_icons: bool| ways.iter().map(|way| way.of(have_icons)).sum::<f64>() + gaps;
    let apart = if ways.is_empty() { 0.0 } else { APART };
    let is_all_there = |(has_flag, have_icons): &(bool, bool)| report.of(*has_flag) + apart + wide(*have_icons) <= room;
    let looks = [(true, true), (false, true), (false, false)];
    if let Some((has_flag, have_icons)) = looks.into_iter().find(is_all_there) {
        return Foot {
            report: Rect::new(0.0, 0.0, report.of(has_flag), HIGH),
            has_flag,
            ways: from_the_end(room, 0.0, ways.iter().map(|way| way.of(have_icons))),
            have_icons,
            high: HIGH,
        };
    }
    // Alone in its row each of them has room for its icon.
    let is_one_row = wide(false) <= room;
    let have_icons = wide(true) <= room || !is_one_row && ways.iter().all(|way| way.pictured <= room);
    let widths = ways.iter().map(|way| way.of(have_icons).min(room));
    let ways: Vec<Rect> = match is_one_row {
        true => from_the_end(room, 0.0, widths),
        false => {
            let rows = widths.zip(0..);
            let places = rows.map(|(wide, row)| Rect::new(room - wide, f64::from(row) * (HIGH + GAP), wide, HIGH));
            places.collect()
        }
    };
    let under = ways.last().map_or(0.0, |last| last.bottom() + GAP);
    let has_flag = report.pictured <= room;
    Foot {
        report: Rect::new(0.0, under, report.of(has_flag).min(room), HIGH),
        has_flag,
        ways,
        have_icons,
        high: under + HIGH,
    }
}

fn from_the_end(room: f64, y: f64, widths: impl Iterator<Item = f64>) -> Vec<Rect> {
    let mut end = room;
    let places = widths.map(|wide| {
        let place = Rect::new(end - wide, y, wide, HIGH);
        end = place.x - GAP;
        place
    });
    places.collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const ROOM: f64 = 344.0;

    fn wide(words: f64) -> Wide {
        Wide {
            pictured: words + 48.0,
            bare: words + 28.0,
        }
    }

    fn report(words: f64) -> Wide {
        Wide {
            pictured: words + 21.0,
            bare: words,
        }
    }

    /// What reports it, and each of the others: from where to where, and in which row.
    fn places(foot: &Foot) -> Vec<(f64, f64, f64)> {
        let all = foot.ways.iter().chain([&foot.report]);
        all.map(|place| (place.x, place.right(), place.y / (HIGH + GAP))).collect()
    }

    #[test]
    fn the_likelier_one_stands_at_the_end() {
        let usual = foot(ROOM, report(80.0), &[wide(70.0), wide(50.0)]);
        assert!(usual.has_flag && usual.have_icons);
        assert_eq!(places(&usual), [(226.0, 344.0, 0.0), (122.0, 220.0, 0.0), (0.0, 101.0, 0.0)]);
        assert_eq!(usual.high, HIGH);
    }

    #[test]
    fn where_there_is_no_room_the_flag_goes_first_and_then_the_icons() {
        let looks = |foot: &Foot| (foot.has_flag, foot.have_icons, foot.high);
        for (words, look) in [
            (50.0, (true, true, HIGH)),
            (62.0, (false, true, HIGH)),
            (76.0, (false, false, HIGH)),
            // The buttons have a row of their own, where the icons fit again.
            (90.0, (true, true, 2.0 * HIGH + GAP)),
            (125.0, (true, false, 2.0 * HIGH + GAP)),
            // And here each of them has one.
            (180.0, (true, true, 3.0 * HIGH + 2.0 * GAP)),
        ] {
            let foot = foot(ROOM, report(100.0), &[wide(words), wide(words)]);
            assert_eq!(looks(&foot), look, "{words}");
            let places = foot.ways.iter().chain([&foot.report]).collect::<Vec<_>>();
            for (n, place) in places.iter().enumerate() {
                assert!(place.x >= 0.0 && place.right() <= ROOM && place.bottom() <= foot.high, "{words}: {place:?}");
                let others = &places[n + 1..];
                assert!(others.iter().all(|other| place.common(**other).is_none()), "{words}: {place:?}");
            }
        }
    }

    #[test]
    fn with_nothing_to_go_on_there_is_what_reports_it() {
        let alone = foot(ROOM, report(80.0), &[]);
        assert_eq!((alone.report, alone.has_flag), (Rect::new(0.0, 0.0, 101.0, HIGH), true));
        assert_eq!(alone.high, HIGH);
        let long = foot(ROOM, report(400.0), &[wide(400.0)]);
        assert!(long.report.right() <= ROOM && long.ways[0].x >= 0.0);
    }
}
