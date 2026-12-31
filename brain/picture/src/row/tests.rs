//! Lists that go on while somebody answers, and screens on which only something
//! beside the row does.

mod screen;

use std::slice::from_ref;

use self::screen::{ALONE, Beside, Button, FORM, LISTS, Looks, Row, draw};
use super::{By, GOES_ON, is_another_row, up_and_down};
use crate::Gray;

/// Pixels of the picture for each point of the screen: of one that is 1440
/// points wide, and of one with 2560.
const SCALES: [f64; 2] = [1280.0 / 1440.0, 0.5];
/// The row that somebody points at. No list here has fewer than three.
const ROW: usize = 1;

const MAILS: [Row; 12] = [
    ["Ada Lind", "The bridge on Sunday", "14:05"],
    ["Grace", "Your tickets for Oslo", "13:52"],
    ["Nora", "Lunch?", "13:10"],
    ["Theo", "Minutes of the meeting", "12:41"],
    ["Marta", "Two photos of the boat", "11:30"],
    ["Ana", "The keys are at the bar", "10:02"],
    ["Lin", "A question", "9:47"],
    ["Omar", "Invoice for October", "Sun"],
    ["Iris", "See you there", "Sat"],
    ["Bo", "Hi", "Sat"],
    ["Paul", "The code of the gate", "Fri"],
    ["Eva Holm", "Nothing new", "Fri"],
];
/// Only one digit is another one.
const FILES: [Row; 12] = [
    ["IMG_2041.jpg", "Photo, 2.1 MB", "Sunday"],
    ["IMG_2042.jpg", "Photo, 2.1 MB", "Sunday"],
    ["IMG_2043.jpg", "Photo, 2.1 MB", "Sunday"],
    ["IMG_2044.jpg", "Photo, 2.1 MB", "Sunday"],
    ["IMG_2045.jpg", "Photo, 2.1 MB", "Sunday"],
    ["IMG_2046.jpg", "Photo, 2.1 MB", "Sunday"],
    ["IMG_2047.jpg", "Photo, 2.1 MB", "Sunday"],
    ["IMG_2048.jpg", "Photo, 2.1 MB", "Sunday"],
    ["IMG_2049.jpg", "Photo, 2.1 MB", "Sunday"],
    ["IMG_2050.jpg", "Photo, 2.1 MB", "Sunday"],
    ["IMG_2051.jpg", "Photo, 2.1 MB", "Sunday"],
    ["IMG_2052.jpg", "Photo, 2.1 MB", "Sunday"],
];

/// The sides of all are alike.
const FIELDS: [[Row; 4]; 2] = [
    [["Name", "", ""], ["Street", "", ""], ["Town", "", ""], ["Mail", "", ""]],
    [
        ["Name", "  Ada", ""],
        ["Street", "  Harbour 4", ""],
        ["Town", "  Oslo", ""],
        ["Mail", "  ada", ""],
    ],
];

/// What became of a list: its rows then and now.
type Went = (&'static str, fn(&[Row; 12]) -> [Vec<Row>; 2]);

const WENT: [Went; 7] = [
    ("one came in", |all| [all[1..].to_vec(), all.to_vec()]),
    ("two came in", |all| [all[2..].to_vec(), all.to_vec()]),
    ("the first went out", |all| [all.to_vec(), all[1..].to_vec()]),
    ("the row went out", |all| {
        let mut now = all.to_vec();
        now.remove(ROW);
        [all.to_vec(), now]
    }),
    ("the next one went before it", |all| {
        let mut now = all.to_vec();
        now.swap(ROW, ROW + 1);
        [all.to_vec(), now]
    }),
    ("sorted anew", |all| [all.to_vec(), all.iter().rev().copied().collect()]),
    ("another page", |all| [all[..5].to_vec(), all[6..].to_vec()]),
];

/// Which cases were taken for something else, and why.
#[derive(Default)]
struct Tried {
    all: usize,
    wrong: Vec<String>,
}

impl Tried {
    /// Whether the place shows another row on the second screen than on the first.
    /// The two sizes take turns.
    fn says(&mut self, is_another: bool, looks: &Looks, rows: [&[Row]; 2], beside: Beside, says: &str) {
        let scale = SCALES[self.all % 2];
        self.all += 1;
        let (then, at) = draw(looks, rows[0], ROW, beside, 0, scale);
        let (now, _) = draw(looks, rows[1], ROW, beside, 1, scale);
        let row = super::Row::between(&then, &now, at, &[]).unwrap();
        if row.is_another() == is_another {
            return;
        }
        // For whoever reads why: how much of it went, and by how many pixels.
        let most = |count: &dyn Fn(By) -> usize| up_and_down(GOES_ON).map(|by| (count(by), by)).max();
        let went = most(&|by| row.stands_there(by)).unwrap();
        let alike = most(&|by| row.look_alike(by)).unwrap();
        let cells = [&row.changed, &row.turned, &row.same].map(Vec::len);
        let buttons = &row.buttons[..row.buttons.len().min(4)];
        let numbers = format!("{cells:?}, went {went:?}, alike {alike:?}, buttons {buttons:?}");
        self.wrong.push(format!(
            "{}, {}, {says}, {scale:.2}: {numbers}",
            looks.says, rows[0][0][0]
        ));
    }

    fn are_right(self, at_least: usize) {
        let Tried { all, wrong } = self;
        assert!(
            all >= at_least && wrong.is_empty(),
            "{} of {all}: {wrong:#?}",
            wrong.len()
        );
    }
}

#[test]
fn a_list_that_goes_on_has_another_row_there() {
    let mut tried = Tried::default();
    for looks in &LISTS {
        for (says, lists) in WENT {
            for rows in [&MAILS, &FILES] {
                let [then, now] = lists(rows);
                tried.says(true, looks, [&then, &now], Beside::Nothing, says);
            }
        }
        // The next list has them the other way round.
        tried.all += 1;
    }
    tried.are_right(150);
}

#[test]
fn it_is_seen_whatever_moves_beside_it() {
    let mut tried = Tried::default();
    for (n, looks) in LISTS.iter().enumerate() {
        for beside in Beside::ALL.into_iter().skip(n % 3).step_by(3) {
            tried.says(true, looks, [&MAILS[1..], &MAILS], beside, &format!("{beside:?}"));
        }
    }
    tried.are_right(80);
}

/// Two letters are no name to go by. What stands there now is one.
#[test]
fn a_name_in_place_of_a_shorter_one_is_seen() {
    let mut tried = Tried::default();
    let to_do = |it| [["Lunch", "", ""], [it, "", ""], ["Snow", "", ""]];
    for looks in LISTS
        .iter()
        .filter(|looks| looks.button == Button::Hover)
        .cycle()
        .take(6)
    {
        let [then, now] = ["Hi", "Chairs for the garden"].map(to_do);
        tried.says(true, looks, [&then, &now], Beside::Nothing, "a longer one");
    }
    tried.are_right(6);
}

/// The model can point anywhere.
#[test]
fn every_place_of_a_screen_has_bounds() {
    for (looks, rows) in [
        (&LISTS[0], &MAILS[..]),
        (&LISTS[7], &MAILS),
        (&ALONE[0].0, from_ref(&ALONE[0].1)),
    ] {
        let (screen, _) = draw(looks, rows, ROW, Beside::Nothing, 0, 0.5);
        let (right, bottom) = (screen.width as i64 - 1, screen.height as i64 - 1);
        for x in [0, 1, 10, right / 2, right - 10, right] {
            for y in [0, 1, 10, 30, bottom / 2, bottom - 10, bottom] {
                assert!(
                    !is_another_row(&screen, &screen, (x, y), &[]),
                    "{}: {x} {y}",
                    looks.says
                );
            }
        }
        assert!(
            is_another_row(&screen, &screen, (right + 1, 0), &[]),
            "there is nothing"
        );
        let (width, height) = (screen.width, screen.height / 2);
        let half = Gray {
            width,
            height,
            levels: screen.levels[..width * height].to_vec(),
        };
        assert!(is_another_row(&screen, &half, (0, 0), &[]), "another screen");
        assert!(
            !is_another_row(&half, &half, (0, 0), &[screen]),
            "one that says nothing"
        );
    }
}

/// Nobody has to look again because of these.
#[test]
fn what_moves_beside_a_row_makes_no_other_one_of_it() {
    let mut tried = Tried::default();
    let mails = LISTS.iter().map(|looks| (looks, &MAILS[..], &Beside::ALL[..], 3));
    // Rows that look the same but for a digit: there any change in one counts.
    let files = LISTS.iter().map(|looks| (looks, &FILES[..], &Beside::NOT_IN_IT[..], 3));
    let alone = ALONE
        .iter()
        .map(|(looks, row)| (looks, from_ref(row), &Beside::ALL[..], 2));
    let fields = FIELDS.iter().map(|rows| (&FORM, &rows[..], &Beside::NOT_IN_IT[..], 1));
    for (n, (looks, rows, all, every)) in mails.chain(files).chain(alone).chain(fields).enumerate() {
        for beside in all.iter().skip(n % every).step_by(every) {
            tried.says(false, looks, [rows, rows], *beside, &format!("{beside:?}"));
        }
    }
    tried.are_right(200);
}

/// The first time that it moves on the ground of the list costs a look, and not
/// the next ones. By then a row has to be known by what stands still.
#[test]
fn what_never_stands_still_is_left_out_the_next_time() {
    let mut wrong = vec![];
    let lists = LISTS.iter().step_by(3).map(|looks| (looks, &MAILS[..]));
    let alone = ALONE.iter().step_by(3).map(|(looks, row)| (looks, from_ref(row)));
    for (n, (looks, rows)) in lists.chain(alone).enumerate() {
        let scale = SCALES[n % 2];
        // At these moments, and without so many of the first rows.
        let at = |(now, first): (usize, usize)| draw(looks, &rows[first..], ROW, Beside::Log, now, scale);
        let is_another = |others: [(usize, usize); 2], seen, now| {
            let (seen, place) = at(seen);
            is_another_row(&seen, &at(now).0, place, &others.map(|other| at(other).0))
        };
        let mut says = |what: &str, is_so: bool| {
            if !is_so {
                wrong.push(format!("{}, {what}, {scale:.2}", looks.says));
            }
        };
        says("the next time", !is_another([(0, 0), (1, 0)], (2, 0), (3, 0)));
        if rows.len() > 1 {
            says("then a mail comes in", is_another([(0, 1), (1, 1)], (2, 1), (3, 0)));
        }
        // No name has stood still.
        if rows.len() > 1 && looks.button != Button::Hover {
            says("mail after mail", is_another([(0, 2), (1, 1)], (2, 1), (3, 0)));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}
