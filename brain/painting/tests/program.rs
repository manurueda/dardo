//! What a model has written becomes a painting, in a pretended paint program.

use dardo_lines::Scale;
use dardo_lines::outline::{Outline, Spot, Stroke, by_hand, distance};
use dardo_painting::{Color, Painting, Palette, named};
use dardo_picture::Picture;

/// The screenshot, and how much larger the canvas of the program is than what it shows of it.
const SHOWN: [usize; 2] = [1280, 831];
const LARGER: f64 = 1.18;
const WHITE: Color = [255; 3];
const BLACK: Color = [0; 3];

/// A canvas, a round brush of four pixels, and a bucket that fills all that has the color it is poured on.
#[derive(Clone)]
struct Program {
    canvas: Picture,
}

impl Program {
    fn new() -> Program {
        let [width, height] = SHOWN.map(|side| (side as f64 * LARGER) as usize);
        Program {
            canvas: Picture {
                width,
                height,
                rgb: vec![255; width * height * 3],
            },
        }
    }

    fn at(&self, (x, y): (usize, usize)) -> Color {
        let at = 3 * (y * self.canvas.width + x);
        [0, 1, 2].map(|part| self.canvas.rgb[at + part])
    }

    fn put(&mut self, (x, y): (usize, usize), color: Color) {
        let at = 3 * (y * self.canvas.width + x);
        self.canvas.rgb[at..at + 3].copy_from_slice(&color);
    }

    fn on_canvas((x, y): Spot) -> Spot {
        ((x + 0.5) * LARGER, (y + 0.5) * LARGER)
    }

    /// It hears of a place for each frame, and joins them with straight lines.
    fn brush(&mut self, stroke: &Stroke) {
        let places: Vec<Spot> = stroke.marks(1.0).iter().map(|mark| Self::on_canvas(mark.at)).collect();
        let hand = by_hand(&places, 60.0);
        for pair in hand.windows(2) {
            let steps = (2.0 * distance(pair[0], pair[1])).ceil().max(1.0);
            for step in 0..=steps as u32 {
                let share = f64::from(step) / steps;
                let at = |from: f64, to: f64| from + (to - from) * share;
                self.dot((at(pair[0].0, pair[1].0), at(pair[0].1, pair[1].1)));
            }
        }
    }

    fn dot(&mut self, (x, y): Spot) {
        let (left, top) = (x.floor() as i64 - 2, y.floor() as i64 - 2);
        for row in 0..4 {
            for column in 0..4 {
                let is_corner = [0, 3].contains(&row) && [0, 3].contains(&column);
                let (x, y) = ((left + column) as usize, (top + row) as usize);
                if !is_corner && x < self.canvas.width && y < self.canvas.height {
                    self.put((x, y), BLACK);
                }
            }
        }
    }

    fn bucket(&mut self, at: Spot, color: Color) {
        let (x, y) = Self::on_canvas(at);
        let first = (x as usize, y as usize);
        let ground = self.at(first);
        if ground == color {
            return;
        }
        let mut next = vec![first];
        while let Some((x, y)) = next.pop() {
            if self.at((x, y)) != ground {
                continue;
            }
            self.put((x, y), color);
            next.extend((x > 0).then(|| (x - 1, y)));
            next.extend((y > 0).then(|| (x, y - 1)));
            next.extend((x + 1 < self.canvas.width).then(|| (x + 1, y)));
            next.extend((y + 1 < self.canvas.height).then(|| (x, y + 1)));
        }
    }

    /// The place at the left of this one that has a line.
    fn line_beside(&self, (x, y): Spot) -> Spot {
        let is_line = |x: &f64| {
            let (x, y) = Self::on_canvas((*x, y));
            self.at((x as usize, y as usize)) == BLACK
        };
        let beside = (0..x as usize).rev().map(|x| x as f64).find(is_line);
        (beside.expect("a line is there"), y)
    }

    /// As the brain sees it.
    fn shown(&self) -> Picture {
        let mut shown = Picture::black(SHOWN[0], SHOWN[1]);
        for y in 0..SHOWN[1] {
            for x in 0..SHOWN[0] {
                let (across, down) = Self::on_canvas((x as f64, y as f64));
                let color = self.at((across as usize, down as usize));
                let at = 3 * (y * SHOWN[0] + x);
                shown.rgb[at..at + 3].copy_from_slice(&color);
            }
        }
        shown
    }

    /// A letter for each square of so many pixels, by what most of it is.
    fn letters(&self, [left, top, right, bottom]: [usize; 4], side: usize) -> Vec<String> {
        let shown = self.shown();
        let of = |column: usize, row: usize| {
            let mut counts = [('.', 0, WHITE), ('#', 0, BLACK), ('y', 0, YELLOW), ('b', 0, BROWN)];
            for y in row..row + side {
                for x in column..column + side / 2 {
                    let at = 3 * (y * SHOWN[0] + x);
                    let color: Color = [0, 1, 2].map(|part| shown.rgb[at + part]);
                    counts
                        .iter_mut()
                        .filter(|(.., of)| *of == color)
                        .for_each(|count| count.1 += 1);
                }
            }
            counts
                .into_iter()
                .max_by_key(|(_, count, _)| *count)
                .map_or(' ', |(letter, ..)| letter)
        };
        let row = |row: usize| {
            (left..right)
                .step_by(side / 2)
                .map(|column| of(column, row))
                .collect::<String>()
        };
        (top..bottom)
            .step_by(side)
            .map(|top| row(top).trim_end_matches('.').to_owned())
            .collect()
    }
}

const YELLOW: Color = [255, 255, 0];
const BROWN: Color = [0x80, 0x40, 0];

/// Paints what a model wrote. `gap`: this line of it stops too early.
fn paint(said_lines: &str, gap: Option<usize>) -> (Painting, Program) {
    let (mut painting, mut program) = (Painting::new(SHOWN[0], SHOWN[1]), Program::new());
    let shapes = said_lines.lines().filter_map(|line| line.strip_prefix("draw "));
    for (n, line) in shapes.enumerate() {
        let path = line.split('"').nth(1).unwrap();
        let color = line.split_once("fill=").map(|(_, name)| match name {
            "yellow" => YELLOW,
            "brown" | "#804000" | "#808000" => BROWN,
            other => named(other).unwrap_or_else(|| panic!("{other} is no color")),
        });
        let outline = Outline::read(path, Scale::Pixels(1280, 831)).unwrap();
        let Some(drawn) = painting.draw(&outline, color) else {
            continue;
        };
        for stroke in &drawn.0 {
            match gap == Some(n) {
                true => {
                    let marks = stroke.marks(1.0);
                    program.brush(&stroke.part(marks[0], marks[marks.len() * 9 / 10]));
                }
                false => program.brush(stroke),
            }
        }
    }
    (painting, program)
}

const GIRAFFES: [&str; 5] = [
    include_str!("said/giraffe-1.txt"),
    include_str!("said/giraffe-2.txt"),
    include_str!("said/giraffe-3.txt"),
    include_str!("said/giraffe-4.txt"),
    include_str!("said/giraffe-5.txt"),
];

#[test]
fn every_shape_gets_its_color_and_the_ground_none() {
    for (n, giraffe) in GIRAFFES.into_iter().enumerate() {
        let (painting, mut program) = paint(giraffe, None);
        let before = program.shown();
        assert!(painting.is_on(&before), "giraffe {n}");
        let pours = painting.pours(&before, |color| color);
        for pour in &pours {
            for at in &pour.at {
                program.bucket(*at, pour.color);
            }
        }
        let now = program.shown();
        assert!(painting.is_on(&now), "giraffe {n} with its colors");
        for pour in &pours {
            for (x, y) in &pour.at {
                let at = 3 * (*y as usize * SHOWN[0] + *x as usize);
                assert_eq!(now.rgb[at..at + 3], pour.color, "giraffe {n}: {x} {y}");
            }
        }
        assert!(!painting.ran_over(&before, &now), "giraffe {n}");
        assert!((10..30).contains(&pours.iter().map(|pour| pour.at.len()).sum::<usize>()));
    }
}

/// One drop turns all lines that hang together, and those of an eye or a spot stay as they were.
#[test]
fn a_drop_on_a_line_is_noticed_and_no_other() {
    for (n, giraffe) in GIRAFFES.into_iter().enumerate() {
        let (painting, mut program) = paint(giraffe, None);
        for pour in painting.pours(&program.shown(), |color| color) {
            let before = program.shown();
            // One that has the color of the lines changes nothing on them.
            for at in pour.at.iter().filter(|_| pour.color != BLACK) {
                let mut slipped = program.clone();
                slipped.bucket(program.line_beside(*at), pour.color);
                let now = slipped.shown();
                let went_wrong = painting.went_wrong([&before, &now], pour.color);
                assert_eq!(went_wrong, Some(true), "giraffe {n}, {at:?} in {:?}", pour.color);
                assert!(!painting.is_back(&before, &now, &[*at]), "giraffe {n}, {at:?}");
            }
            for at in &pour.at {
                program.bucket(*at, pour.color);
            }
            let went_wrong = painting.went_wrong([&before, &program.shown()], pour.color);
            assert_eq!(went_wrong, Some(false), "giraffe {n} in {:?}", pour.color);
        }
    }
}

/// The page was scrolled, or another tool than a brush was taken: a bucket would fill whatever is there.
#[test]
fn a_picture_that_is_elsewhere_is_noticed() {
    let (painting, program) = paint(GIRAFFES[0], None);
    let mut shown = program.shown();
    shown.rgb.rotate_right(3 * (SHOWN[0] * 6 + 3));
    assert!(!painting.is_on(&shown));
    assert!(!painting.is_on(&Program::new().shown()));
    assert!(!painting.is_on(&Picture::black(SHOWN[0], SHOWN[1])));
}

#[test]
fn a_bucket_that_finds_a_gap_is_noticed() {
    // The outline of the body.
    let (painting, mut program) = paint(GIRAFFES[0], Some(0));
    let before = program.shown();
    let pours = painting.pours(&before, |color| color);
    program.bucket(pours[0].at[0], pours[0].color);
    assert!(painting.ran_over(&before, &program.shown()));
}

#[test]
fn it_looks_like_a_giraffe() {
    const GIRAFFE: &[&str] = &[
        "",
        "..................................##..b#",
        "..................................##.##",
        "............................#yyy##yyy###",
        "..............................###yyy##yyy#",
        "..............................##yyyyyyyyyyyy",
        ".............................#byyyyyyyyyyyy#",
        ".............................##yyyy#",
        "............................#byyyyy#",
        "............................##yyyyy",
        "............................#y#bb##",
        "...........................##yy#b##",
        "...........................#yyyyyy",
        "..........................###b#yy#",
        "...................yyyyyyyyybbbyy#",
        "...........#yyyyyyyyyyyyyyyyyyyyy#",
        ".........#yyyyyyyyyyyyyyyyyyyyyyy",
        "........#yyyyy#bbbyyy#bbbbbyyyyy#",
        "......#.#yyyyybbbb#yyybbbb#yyyyy#",
        ".....#..#yyyyyyyb#yyyyyyyyy#bby#",
        "....#....#yyyyyyyyyyyyyyyyyy##y#",
        "....#....#yyyyy#...###yy##yyyyy",
        "....#...#b#yyyy#.....#bbb#.#yyy#",
        "..#bb..#bb#yyyy......#bbb#..yyyy#",
        "..#bb##bbb#yyyy.......bbb#...#yyy#",
        "..#b#bbb#.#yyy#.......bbb#.....yyy#",
        "...#bb#....yyy#.......#bbb......#yyy#",
        "..#bb......yyy#.......#bbb........#yy#",
        "...#.......#yy#.......#bbb",
        "...........#yy#........#b#",
        "",
    ];
    let (painting, mut program) = paint(GIRAFFES[2], None);
    for pour in painting.pours(&program.shown(), |color| color) {
        for at in &pour.at {
            program.bucket(*at, pour.color);
        }
    }
    let seen = program.letters([530, 240, 770, 550], 10);
    assert_eq!(seen, GIRAFFE);
}

#[test]
fn a_canvas_is_no_palette() {
    let (_, program) = paint(GIRAFFES[1], None);
    assert_eq!(Palette::seen(&program.shown()), None);
}
