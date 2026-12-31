//! Screens to test with, drawn in points as an app does: what is in them ends
//! between two pixels.

use crate::Gray;

const WIDTH: usize = 640;
const HEIGHT: usize = 400;

/// From " " to "z": five columns of dots each, the top one in the lowest bit.
const LETTERS: &str = "\
0000000000\
00005F00000007000700147F147F14242A7F2A12231308646236495620500008070300001C2241000041221C002A1C7F1C2A08083E0808\
0080703000080808080800006060002010080402\
3E5149453E00427F400072494949462141494D331814127F1027454545393C4A49493141211109073649494936464949291E\
0000140000004034000000081422411414141414004122140802015909063E415D594E\
7C1211127C7F494949363E414141227F4141413E7F494949417F090909013E414151737F0808087F00417F41002040413F01\
7F081422417F404040407F021C027F7F0408107F3E4141413E7F090909063E4151215E7F09192946264949493203017F0103\
3F4040403F1F2040201F3F4038403F6314081463030478040361594D4543\
007F4141410204081020004141417F040201020440404040400003070800\
20545478407F284444383844444428384444287F385454541800087E090218A4A49C787F0804047800447D40002040403D00\
7F1028440000417F40007C047804787C080404783844444438FC1824241818242418FC7C080404084854545424\
04043F44243C4040207C1C2040201C3C4030403C44281028444C9090907C4464544C44";

/// How wide and high a dot is, in points, and how far it is to the next letter.
const DOT: f64 = 1.3;
const LETTER: f64 = 6.0 * DOT;

/// Who it is from, what it says and when it came.
pub type Row = [&'static str; 3];

/// What is pressed at the end of a row.
#[derive(Clone, Copy, PartialEq)]
pub enum Button {
    /// A small picture, the same in every row.
    Bin,
    /// It is there only under the pointer, between two others.
    Hover,
    Says(&'static str),
    /// No button: a box to write in, with its name before it.
    Field,
}

/// How a list looks, or something with a button that stands alone.
#[derive(Clone, Copy)]
pub struct Looks {
    pub says: &'static str,
    /// Of a row, in points.
    tall: f64,
    /// Some are higher than others.
    is_uneven: bool,
    pub button: Button,
    /// Between the rows, and between what is in them.
    lines: [bool; 2],
    /// Its button is below its words.
    is_card: bool,
    /// Its two lines and its button, from its top, where they are not in its middle.
    places: Option<[f64; 3]>,
    /// So many more lines are below those.
    more: usize,
    /// So many side by side.
    across: usize,
    is_dark: bool,
    from_right: bool,
    /// What stands above the only row.
    above: &'static [&'static str],
}

const PLAIN: Looks = Looks {
    says: "a bin in each row",
    tall: 40.0,
    is_uneven: false,
    button: Button::Bin,
    lines: [false; 2],
    is_card: false,
    places: None,
    more: 0,
    across: 1,
    is_dark: false,
    from_right: false,
    above: &[],
};

pub const LISTS: [Looks; 18] = [
    PLAIN,
    Looks {
        says: "lines between the rows",
        lines: [true, false],
        ..PLAIN
    },
    Looks {
        says: "a table",
        lines: [true; 2],
        button: Button::Says("Delete"),
        ..PLAIN
    },
    Looks {
        says: "a table with low rows",
        lines: [true; 2],
        tall: 22.0,
        ..PLAIN
    },
    Looks {
        says: "low rows",
        tall: 22.0,
        ..PLAIN
    },
    Looks {
        says: "high rows",
        tall: 72.0,
        ..PLAIN
    },
    Looks {
        says: "rows of different height",
        is_uneven: true,
        ..PLAIN
    },
    Looks {
        says: "posts",
        places: Some([10.0, 30.0, 14.0]),
        more: 2,
        is_uneven: true,
        tall: 84.0,
        ..PLAIN
    },
    Looks {
        says: "notes with a bin in the corner",
        places: Some([36.0, 54.0, 12.0]),
        tall: 78.0,
        ..PLAIN
    },
    Looks {
        says: "a bin under the pointer",
        button: Button::Hover,
        ..PLAIN
    },
    Looks {
        says: "a bin under the pointer, dark",
        button: Button::Hover,
        is_dark: true,
        ..PLAIN
    },
    Looks {
        says: "a button in each row, dark",
        button: Button::Says("Send"),
        tall: 52.0,
        is_dark: true,
        ..PLAIN
    },
    Looks {
        says: "from the right",
        from_right: true,
        ..PLAIN
    },
    Looks {
        says: "from the right, under the pointer",
        from_right: true,
        button: Button::Hover,
        ..PLAIN
    },
    Looks {
        says: "cards",
        is_card: true,
        tall: 118.0,
        button: Button::Says("Delete"),
        ..PLAIN
    },
    Looks {
        says: "cards with a bin",
        is_card: true,
        tall: 96.0,
        lines: [true, false],
        ..PLAIN
    },
    Looks {
        says: "cards side by side",
        is_card: true,
        across: 2,
        tall: 96.0,
        ..PLAIN
    },
    Looks {
        says: "two high cards",
        is_card: true,
        across: 2,
        tall: 200.0,
        button: Button::Says("Pay"),
        ..PLAIN
    },
];

pub const FORM: Looks = Looks {
    says: "a form",
    button: Button::Field,
    ..PLAIN
};

const CHAT: Looks = Looks {
    says: "a chat",
    button: Button::Says("Send"),
    above: &[
        "Ada: are you there?",
        "Yes, on my way",
        "Ada: where are the keys?",
        "At home",
        "Ada: no",
    ],
    ..PLAIN
};

/// Each with what stands beside its button.
pub const ALONE: [(Looks, Row); 6] = [
    (CHAT, ["", "They are at the bar", ""]),
    (
        Looks {
            says: "a chat, dark",
            is_dark: true,
            ..CHAT
        },
        ["", "They are at the bar", ""],
    ),
    (
        Looks {
            says: "an empty field",
            ..CHAT
        },
        ["", "", ""],
    ),
    (
        Looks {
            says: "a payment",
            button: Button::Says("Pay 240.00"),
            above: &["Two tickets for Oslo", "Row 4, at the window", "Monday, 9:40"],
            ..PLAIN
        },
        ["Total", "240.00", ""],
    ),
    (
        Looks {
            says: "a question",
            button: Button::Says("Delete"),
            above: &["Delete three files?"],
            ..PLAIN
        },
        ["", "", "Cancel"],
    ),
    (
        Looks {
            says: "a toolbar",
            above: &["The bridge", "See you on Sunday"],
            ..PLAIN
        },
        ["Reply", "Forward", "Archive"],
    ),
];

/// What else is on the screen, and is another one at the next moment.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Beside {
    Nothing,
    Clock,
    Seconds,
    Cursor,
    /// Between two letters, or at the side of a field.
    CursorComes,
    Spinner,
    Film,
    Advert,
    /// A window with a program that writes line after line.
    Terminal,
    /// The mark of what nobody has read.
    MarkGoes,
    MarkComes,
    /// The ground of the row, when the pointer comes over it.
    Tint,
    /// It is selected.
    Blue,
    /// "2 min ago".
    Ago,
    /// How many there are, in the list of the boxes.
    Count,
    /// Something is written further up.
    Message,
    /// What a program writes, line after line, on the ground of the list.
    Log,
}

impl Beside {
    pub const ALL: [Beside; 16] = [
        Beside::Nothing,
        Beside::Clock,
        Beside::Seconds,
        Beside::Cursor,
        Beside::CursorComes,
        Beside::Spinner,
        Beside::Film,
        Beside::Advert,
        Beside::Terminal,
        Beside::MarkGoes,
        Beside::MarkComes,
        Beside::Tint,
        Beside::Blue,
        Beside::Ago,
        Beside::Count,
        Beside::Message,
    ];
    /// Nothing of the row is another.
    pub const NOT_IN_IT: [Beside; 11] = [
        Beside::Clock,
        Beside::Seconds,
        Beside::Cursor,
        Beside::CursorComes,
        Beside::Spinner,
        Beside::Film,
        Beside::Advert,
        Beside::Terminal,
        Beside::Tint,
        Beside::Count,
        Beside::Message,
    ];
}

struct Screen {
    is_dark: bool,
    scale: f64,
    levels: Vec<f64>,
}

impl Screen {
    /// `x, y, w, h` in points. A pixel that it covers in part gets a part.
    fn fill(&mut self, [x, y, w, h]: [f64; 4], level: f64) {
        let level = if self.is_dark { 255.0 - 0.88 * level } else { level };
        let scale = self.scale;
        let pixels = |from: f64, long: f64, most: usize| {
            let (from, to) = (from * scale, (from + long) * scale);
            let covered = move |n: usize| (n, to.min(n as f64 + 1.0) - from.max(n as f64));
            (from as usize..(to.ceil() as usize).min(most)).map(covered)
        };
        for (line, tall) in pixels(y, h, HEIGHT) {
            for (column, wide) in pixels(x, w, WIDTH) {
                let pixel = &mut self.levels[line * WIDTH + column];
                *pixel += (level - *pixel) * tall * wide;
            }
        }
    }

    /// `x, y`: the left top corner of its first letter.
    fn write(&mut self, x: f64, y: f64, words: &str, level: f64) {
        for (n, letter) in words.bytes().enumerate() {
            for column in 0..5 {
                let at = usize::from(letter - b' ') * 10 + column * 2;
                let dots = u8::from_str_radix(&LETTERS[at..at + 2], 16).unwrap();
                for dot in (0..8).filter(|dot| dots >> dot & 1 == 1) {
                    let left = x + n as f64 * LETTER + column as f64 * DOT;
                    self.fill([left, y + f64::from(dot) * DOT, DOT, DOT], level);
                }
            }
        }
    }

    /// `x, y`: its middle.
    fn bin(&mut self, x: f64, y: f64, level: f64) {
        self.fill([x - 7.0, y - 6.0, 14.0, 1.5], level);
        self.fill([x - 2.5, y - 8.0, 5.0, 1.5], level);
        self.boxed([x - 5.0, y - 4.0, 10.0, 12.0], level);
        self.fill([x - 0.7, y - 1.0, 1.4, 6.0], level);
    }

    fn boxed(&mut self, [x, y, w, h]: [f64; 4], level: f64) {
        for side in [
            [x, y, w, 1.5],
            [x, y + h - 1.5, w, 1.5],
            [x, y, 1.5, h],
            [x + w - 1.5, y, 1.5, h],
        ] {
            self.fill(side, level);
        }
    }

    fn gray(self) -> Gray {
        let levels = self.levels.iter().map(|level| level.round() as u8).collect();
        Gray {
            width: WIDTH,
            height: HEIGHT,
            levels,
        }
    }

    fn log(&mut self, now: usize, level: f64) {
        let says = [
            "$ make",
            "cc main.c",
            "cc window.c",
            "2 warnings",
            "ld -o boat",
            "ok",
            "$ ls -la",
        ];
        for line in 0..28 {
            let words = says[(line * 5 + now * 15 + line / 7) % says.len()];
            self.write(582.0, 8.0 + 15.0 * line as f64, words, level);
        }
    }

    /// `y`: the middle of the row. `now`: the next moment.
    fn beside(&mut self, beside: Beside, y: f64, now: usize) {
        let one_of = |words: [&'static str; 2]| words[now % 2];
        match beside {
            Beside::Clock => self.write(586.0, y - 4.0, one_of(["14:05", "14:06"]), 90.0),
            Beside::Seconds => self.write(586.0, y - 4.0, one_of(["0:41", "0:42"]), 90.0),
            Beside::Cursor if now.is_multiple_of(2) => self.fill([438.0, y - 8.0, 1.5, 16.0], 20.0),
            Beside::CursorComes if now % 2 == 1 => self.fill([273.0, y - 8.0, 1.5, 16.0], 20.0),
            Beside::Spinner => {
                let spokes = [[0, -7], [5, -5], [7, 0], [5, 5], [0, 7], [-5, 5], [-7, 0], [-5, -5]];
                for (n, spoke) in spokes.into_iter().enumerate() {
                    let [right, down] = spoke.map(f64::from);
                    let level = 60.0 + 24.0 * ((n + 8 - now * 3 % 8) % 8) as f64;
                    self.fill([600.0 + right, y + down, 3.0, 3.0], level);
                }
            }
            Beside::Film => {
                for n in 0..26 * 32 {
                    let level = (n * 7919 + now * 104_729) % 1009 % 256;
                    let (column, line) = ((n % 26) as f64, (n / 26) as f64);
                    self.fill([580.0 + column * 5.0, y - 80.0 + line * 5.0, 5.0, 5.0], level as f64);
                }
            }
            Beside::Advert => {
                self.fill([580.0, y - 60.0, 130.0, 120.0], 205.0);
                self.write(590.0, y - 40.0, one_of(["SALE", "NEW"]), 20.0);
                self.write(590.0, y - 4.0, one_of(["Boats -30%", "Shoes, two"]), 20.0);
                self.fill([600.0 + 30.0 * now as f64, y + 20.0, 40.0, 30.0], 120.0);
            }
            Beside::Terminal => {
                self.fill([574.0, 0.0, 146.0, 450.0], 28.0);
                self.log(now, 205.0);
            }

            Beside::Count => self.write(108.0, y - 4.0, one_of(["12", "13"]), 90.0),
            Beside::Log => self.log(now, 90.0),
            Beside::Message => self.write(420.0, 14.0, one_of(["1 new", "2 new"]), 90.0),
            _ => {}
        }
    }
}

/// A window with these rows. At `row` is the pointer, or the last one when
/// there are not so many. `now`: which moment it is, from 0. With the place of
/// the button in that row.
pub fn draw(looks: &Looks, rows: &[Row], row: usize, beside: Beside, now: usize, scale: f64) -> (Gray, (i64, i64)) {
    let ground = if looks.is_dark { 255.0 - 0.88 * 255.0 } else { 255.0 };
    let mut screen = Screen {
        is_dark: looks.is_dark,
        scale,
        levels: vec![ground; WIDTH * HEIGHT],
    };
    screen.fill([0.0, 0.0, 150.0, 800.0], 244.0);
    for (n, words) in ["Inbox", "Starred", "Sent", "Drafts", "Bills", "Travel", "Bin"]
        .into_iter()
        .enumerate()
    {
        screen.write(16.0, 54.0 + 34.0 * n as f64, words, 90.0);
    }
    screen.write(166.0, 14.0, "Mailbox", 40.0);
    let goes_up = usize::from(beside == Beside::Message) * now;
    for n in 0..looks.above.len() {
        let words = looks.above[(n + goes_up) % looks.above.len()];
        screen.write(180.0, 316.0 - 24.0 * (looks.above.len() - n) as f64, words, 60.0);
    }
    let mut top = if looks.above.is_empty() { 50.0 } else { 325.0 };
    let mut at = (0.0, 0.0);
    for (n, &[from, about, when]) in rows.iter().enumerate() {
        let tall = looks.tall
            + if looks.is_uneven {
                16.0 * (about.len() % 3) as f64
            } else {
                0.0
            };
        if top + tall > 440.0 {
            break;
        }
        let is_it = n == row.min(rows.len() - 1);
        let (ground, letters) = match beside {
            Beside::Blue if is_it && now % 2 == 1 => (110.0, [255.0; 3]),
            Beside::Tint if is_it && now % 2 == 1 => (242.0, [40.0, 90.0, 120.0]),
            _ if is_it && looks.button == Button::Hover => (247.0, [40.0, 90.0, 120.0]),
            _ => (255.0, [40.0, 90.0, 120.0]),
        };
        let wide = 410.0 / looks.across as f64;
        let aside = (n % looks.across) as f64 * wide;
        screen.fill([150.0 + aside, top, wide, tall], ground);
        let x = |left: f64, wide: f64| match looks.across {
            1 if looks.from_right => 710.0 - left - wide,
            1 => left,
            _ => 150.0 + aside + 0.48 * (left + wide / 2.0 - 150.0) - wide / 2.0,
        };
        let long = |words: &str| words.len() as f64 * LETTER;
        // Of its words, one or two lines, and of its button.
        let middle = top + tall / 2.0;
        let (first, second, button) = match looks.places {
            Some([first, second, button]) => (top + first, top + second, top + button),
            None if looks.is_card => (top + 14.0, top + 34.0, top + tall - 22.0),
            None if looks.tall > 60.0 => (middle - 14.0, middle + 6.0, middle),
            None => (middle - 4.0, middle - 4.0, middle),
        };
        let when = match beside {
            Beside::Ago if is_it => ["2 min", "3 min"][now % 2],
            _ => when,
        };
        let after = if first == second { 268.0 } else { 180.0 };
        screen.write(x(180.0, long(from)), first, from, letters[0]);
        screen.write(x(after, long(about)), second, about, letters[1]);
        for n in 1..=looks.more {
            screen.write(
                180.0,
                second + 16.0 * n as f64,
                &about[n.min(about.len())..],
                letters[1],
            );
        }
        if !(is_it && looks.button == Button::Hover) {
            screen.write(x(450.0, long(when)), first, when, letters[2]);
        }
        let end = match looks.button {
            Button::Bin => {
                screen.bin(x(530.0, 0.0), button, letters[1]);
                530.0
            }
            Button::Hover if is_it => {
                screen.boxed([x(484.0, 12.0), button - 6.0, 12.0, 12.0], letters[1]);
                screen.bin(x(514.0, 0.0), button, letters[1]);
                screen.fill([x(532.0, 12.0), button - 2.0, 12.0, 4.0], letters[1]);
                514.0
            }
            Button::Hover => 514.0,
            Button::Field => {
                screen.boxed([270.0, button - 13.0, 270.0, 26.0], 120.0);
                405.0
            }
            Button::Says(words) => {
                let wide = long(words) + 14.0;
                screen.fill([x(552.0 - wide, wide), button - 11.0, wide, 22.0], 105.0);
                screen.write(x(559.0 - wide, long(words)), button - 4.0, words, 255.0);
                552.0 - wide / 2.0
            }
        };
        if is_it {
            at = (x(end, 0.0), button);
            let mark = [x(162.0, 8.0), first, 8.0, 8.0];
            if (beside == Beside::MarkGoes && now.is_multiple_of(2)) || (beside == Beside::MarkComes && now % 2 == 1) {
                screen.fill(mark, 110.0);
            }
        }
        if looks.lines[0] {
            screen.fill([150.0, top + tall - 1.0, 410.0, 1.0], 222.0);
        }
        if looks.lines[1] {
            for left in [262.0, 444.0, 492.0] {
                screen.fill([left, top, 1.0, tall], 222.0);
            }
        }
        if (n + 1).is_multiple_of(looks.across) {
            top += tall;
        }
    }
    screen.beside(beside, at.1, now);
    let pixel = |point: f64| (point * scale) as i64;
    (screen.gray(), (pixel(at.0), pixel(at.1)))
}
