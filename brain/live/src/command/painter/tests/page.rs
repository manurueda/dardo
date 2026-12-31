//! A real answer on the page where it went wrong, without a browser: JS Paint's own pixels, its brush and its bucket. The
//! hands take their time for each line, and pictures are taken while they are still at it.

use dardo_lines::outline::{Spot, by_hand};
use dardo_planner::Posted;
use dardo_protocol::brain::FrameMeta;

use super::*;

const GIRAFFE: &str = include_str!("../../../../../painting/tests/said/giraffe-5.txt");

/// What there is on the screen, in pixels of its picture, and how many of them a point has.
const SCREEN: (usize, usize) = (480, 840);
const POINT: f64 = 1.25;
/// Where the canvas is, in points. It has a pixel for each of them.
const CORNER: (f64, f64) = (80.0, 162.0);
const CANVAS: (usize, usize) = (290, 440);
/// The first color of its palette, in the picture. They are as far from each other as they are wide, and a little more.
const PALETTE: (usize, usize) = (62, 789);
const WIDE: usize = 16;
const STEP: usize = 20;
const COLORS: [[u32; 14]; 2] = [
    [
        0, 0x808080, 0x800000, 0x808000, 0x008000, 0x008080, 0x000080, 0x800080, 0x808040, 0x004040, 0x0080FF,
        0x004080, 0x4000FF, 0x804000,
    ],
    [
        0xFFFFFF, 0xC0C0C0, 0xFF0000, 0xFFFF00, 0x00FF00, 0x00FFFF, 0x0000FF, 0xFF00FF, 0xFFFF80, 0x00FF80, 0x80FFFF,
        0x8080FF, 0xFF0080, 0xFF8040,
    ],
];

/// For the hand, from one place to the next with the pen down, and with the pen lifted.
const FRAME: Duration = Duration::from_millis(17);
const LIFTED: Duration = Duration::from_millis(55);
/// Where the pointer is when somebody asks, in points: they have clicked on the canvas, and left it there.
const POINTER: Spot = (110.0, 422.0);
/// What a picture shows of it, as JS Paint's pencil looked in a real one: how light each pixel is, from 0 to v.
/// Its tip is the pixel of the pointer.
const PENCIL: [&str; 21] = [
    "....u.vqppops.",
    ".....url858iru",
    "..v.uqkehigfiq",
    "..u.utfbr.tddp",
    "...tro7cr.nfhq",
    "...src4bol9gpt",
    "vuvsqafi745iru",
    "..toehruf5dnsu",
    "uutp8k.qe6lsvu",
    "vtpjenvj4anru.",
    "utj8nuse8mruv.",
    "urj9oui3aot.u.",
    "rientud7jqsu..",
    "th6k.n6dqtu...",
    "sj28i86jrt....",
    "th3457jqtu.v..",
    "ti227jsu......",
    "sj48kstuuv....",
    "tg7jrtvv......",
    "sjiquu........",
    "uqquuu........",
];
/// In that pencil, across and down.
const TIP: (usize, usize) = (1, 18);
/// The screen has two pixels for a point, and a Mac makes the picture smaller. So much of a pixel that is 0.1, 0.3, 0.5
/// and so on of them away goes into one of the picture, measured on a real one: a narrow gap between two lines is gray.
const SHARES: [f64; 13] = [
    0.485, 0.451, 0.43, 0.37, 0.287, 0.22, 0.154, 0.084, 0.034, 0.014, -0.008, -0.01, -0.015,
];
/// Until the page shows what it did, and until a picture of it is here. On the Mac where it went wrong the painter went
/// on 96 ms after a move of the pointer at the earliest, and 153 in the middle of 32 drawings.
const SHOWS: Duration = Duration::from_millis(30);
const COMES: Duration = Duration::from_millis(100);

/// What the hands do at once.
enum Step {
    /// The brush, or the bucket. Each is at its place.
    Takes {
        fills: bool,
        at: Spot,
    },
    /// In points of the screen: a stroke, or a click.
    Goes(Vec<Spot>),
    Moves(Spot),
    Undoes,
}

/// A place of the picture, to a tenth of a point, as a Mac has it.
fn on_screen((x, y): Spot) -> Spot {
    let place = |pixel: f64| ((pixel + 0.5) / POINT * 10.0).round() / 10.0;
    (place(x), place(y))
}

/// What they do for a line, and how long they need for each.
fn steps(line: &str) -> Vec<(Duration, Step)> {
    let goes = |stroke: &Stroke| {
        let places: Vec<Spot> = stroke.marks(1.0).iter().map(|mark| on_screen(mark.at)).collect();
        let hand = by_hand(&places, 60.0);
        (LIFTED + FRAME * (hand.len() as u32 - 1), Step::Goes(hand))
    };
    let place = |(x, y): (i64, i64)| on_screen((x as f64, y as f64));
    let step = match Grammar::default().read(line).unwrap().unwrap().verb {
        Verb::Trace(outline) => return outline.0.iter().map(goes).collect(),
        Verb::Click { at, .. } => Step::Takes {
            fills: at.1 < 270,
            at: place(at),
        },
        Verb::Move(to) => Step::Moves(place(to)),
        Verb::Press(_) => Step::Undoes,
        other => panic!("{other:?}"),
    };
    vec![(LIFTED, step)]
}

/// The app answers when the page has heard of the last one.
fn lasts(line: &str) -> Duration {
    steps(line).iter().map(|(time, _)| *time).sum::<Duration>() + LIFTED
}

struct Page {
    canvas: RefCell<Picture>,
    before: RefCell<Vec<Picture>>,
    color: Cell<Color>,
    fills: Cell<bool>,
    pointer: Cell<Spot>,
    /// The canvas when the bucket was taken: all lines, and no color.
    lines: RefCell<Option<Picture>>,
}

impl Page {
    fn new() -> Page {
        let (width, height) = CANVAS;
        Page {
            canvas: RefCell::new(Picture {
                width,
                height,
                rgb: WHITE.repeat(width * height),
            }),
            before: RefCell::default(),
            color: Cell::default(),
            fills: Cell::default(),
            pointer: Cell::new(POINTER),
            lines: RefCell::default(),
        }
    }

    /// `None`: beside the canvas.
    fn at(&self, (x, y): (i64, i64)) -> Option<Color> {
        let canvas = self.canvas.borrow();
        let is_on_it = x >= 0 && y >= 0 && x < canvas.width as i64 && y < canvas.height as i64;
        is_on_it.then(|| [0, 1, 2].map(|part| canvas.rgb[3 * (y as usize * canvas.width + x as usize) + part]))
    }

    fn put(&self, (x, y): (i64, i64), color: Color) {
        if self.at((x, y)).is_some() {
            self.canvas.borrow_mut().rgb[3 * (y as usize * CANVAS.0 + x as usize)..][..3].copy_from_slice(&color);
        }
    }

    fn does(&self, step: &Step) {
        match step {
            Step::Takes { fills, at } => {
                self.fills.set(*fills);
                self.pointer.set(*at);
                self.lines.replace(fills.then(|| self.canvas.borrow().clone()));
            }
            Step::Goes(hand) => {
                self.hears(hand);
                self.pointer.set(hand[hand.len() - 1]);
            }
            Step::Moves(to) => self.pointer.set(*to),
            Step::Undoes => {
                let before = self.before.borrow_mut().pop();
                before.into_iter().for_each(|before| drop(self.canvas.replace(before)));
            }
        }
    }

    fn hears(&self, hand: &[Spot]) {
        let places: Vec<(i64, i64)> = hand.iter().map(|at| on_canvas(*at)).collect();
        if self.at(places[0]).is_none() {
            let is_there = |(x, y, _): &(usize, usize, Color)| {
                let place = |from: usize| from as f64 / POINT..(from + WIDE) as f64 / POINT;
                place(*x).contains(&hand[0].0) && place(*y).contains(&hand[0].1)
            };
            let (.., color) = palette().find(is_there).expect("a color is there");
            return self.color.set(color);
        }
        self.before.borrow_mut().push(self.canvas.borrow().clone());
        if self.fills.get() {
            self.fill(places[0]);
        } else {
            self.brush(&places);
        }
    }

    /// From each place that it hears of to the next one, and never across a corner.
    fn brush(&self, places: &[(i64, i64)]) {
        self.dot(places[0]);
        for pair in places.windows(2) {
            let ((mut x, mut y), to) = (pair[0], pair[1]);
            let (across, down) = ((to.0 - x).abs(), (to.1 - y).abs());
            let (right, below) = ((to.0 - x).signum(), (to.1 - y).signum());
            let mut off = across - down;
            while (x, y) != to {
                let twice = 2 * off;
                if twice > -down {
                    off -= down;
                    x += right;
                }
                self.dot((x, y));
                if twice < across {
                    off += across;
                    y += below;
                }
                self.dot((x, y));
            }
        }
    }

    /// Round, and four pixels wide.
    fn dot(&self, (x, y): (i64, i64)) {
        let is_corner = |(across, down): &(i64, i64)| across % 3 == 0 && down % 3 == 0;
        let all = (0..4).flat_map(|down| (0..4).map(move |across| (across, down)));
        let dots = all.filter(|place| !is_corner(place));
        dots.for_each(|(across, down)| self.put((x - 2 + across, y - 2 + down), self.color.get()));
    }

    fn fill(&self, from: (i64, i64)) {
        let (ground, color) = (self.at(from), self.color.get());
        let mut next = vec![from];
        while let Some((x, y)) = next.pop() {
            if self.at((x, y)) == ground && ground != Some(color) {
                self.put((x, y), color);
                next.extend([(x + 1, y), (x - 1, y), (x, y + 1), (x, y - 1)]);
            }
        }
    }

    /// All of the screen in a picture, and the pointer in it.
    fn shown(&self) -> Vec<u8> {
        let (width, height) = SCREEN;
        let mut rgb = GROUND.repeat(width * height);
        let mut put = |x: usize, y: usize, color: Color| rgb[3 * (y * width + x)..][..3].copy_from_slice(&color);
        for (left, top, color) in palette() {
            for (x, y) in (0..WIDE).flat_map(|y| (0..WIDE).map(move |x| (x, y))) {
                let is_edge = [x, y].iter().any(|side| [0, WIDE - 1].contains(side));
                put(left + x, top + y, if is_edge { [64; 3] } else { color });
            }
        }
        // First across, for each row of the canvas and one beside it, and then down.
        let (columns, rows) = (seen_in(CORNER.0, CANVAS.0), seen_in(CORNER.1, CANVAS.1));
        let across = |y: i64| -> Vec<[f64; 3]> {
            let color = |x: i64| self.at((x, y)).unwrap_or(GROUND).map(f64::from);
            let mixed = |x| mix(mixed_from(x, CORNER.0).map(|(x, share)| (color(x), share)));
            columns.clone().map(mixed).collect()
        };
        let across: Vec<Vec<[f64; 3]>> = (-1..=CANVAS.1 as i64).map(across).collect();
        for y in rows {
            let row = |y: i64| &across[(y.clamp(-1, CANVAS.1 as i64) + 1) as usize];
            let parts: Vec<_> = mixed_from(y, CORNER.1).map(|(y, share)| (row(y), share)).collect();
            for (n, x) in columns.clone().enumerate() {
                let color = mix(parts.iter().map(|(row, share)| (row[n], *share)));
                put(x, y, color.map(|part| part.round() as u8));
            }
        }
        let (x, y) = self.pointer.get();
        let (left, top) = ((x * POINT) as usize - TIP.0, (y * POINT) as usize - TIP.1);
        for (down, row) in PENCIL.iter().enumerate() {
            for (across, light) in row.chars().enumerate() {
                if let Some(light) = light.to_digit(32) {
                    put(left + across, top + down, [8 * light as u8 + 4; 3]);
                }
            }
        }
        Picture { width, height, rgb }.to_jpeg(91)
    }
}

/// The pixels of the picture that show this side of the canvas.
fn seen_in(corner: f64, long: usize) -> std::ops::Range<usize> {
    (corner * POINT) as usize..((corner + long as f64) * POINT).ceil() as usize
}

/// From which pixels of the canvas one of the picture is mixed, and how much of each is in it.
fn mixed_from(pixel: usize, corner: f64) -> impl Iterator<Item = (i64, f64)> {
    let middle = (pixel as f64 + 0.5) * 2.0 / POINT;
    let near = (middle - 3.0).floor() as i64..(middle + 3.0).ceil() as i64;
    let share = move |at: i64| {
        let far = (at as f64 + 0.5 - middle).abs();
        // 0.1, 0.3, 0.5 and so on.
        SHARES.get((5.0 * far) as usize).copied().unwrap_or_default()
    };
    let all: f64 = near.clone().map(share).sum();
    near.map(move |at| (at.div_euclid(2) - corner as i64, share(at) / all))
}

fn mix(parts: impl Iterator<Item = ([f64; 3], f64)>) -> [f64; 3] {
    parts.fold([0.0; 3], |sum, (color, share)| {
        [0, 1, 2].map(|part| sum[part] + color[part] * share)
    })
}

/// The pixel of the canvas at this place of the screen.
fn on_canvas((x, y): Spot) -> (i64, i64) {
    ((x - CORNER.0).floor() as i64, (y - CORNER.1).floor() as i64)
}

/// Its colors, each with its left and its top.
fn palette() -> impl Iterator<Item = (usize, usize, Color)> {
    let color = |rgb: u32| [16, 8, 0].map(|part| (rgb >> part) as u8);
    COLORS.iter().enumerate().flat_map(move |(row, colors)| {
        let at = move |n: usize| (PALETTE.0 + n * STEP, PALETTE.1 + row * STEP);
        colors
            .iter()
            .enumerate()
            .map(move |(n, rgb)| (at(n).0, at(n).1, color(*rgb)))
    })
}

/// `taken`: when it was, by the clock of the Mac, which is that of the brain here.
fn picture(jpeg: Vec<u8>, taken: f64, now: f64) -> Frame {
    let mut frame = Frame::new(jpeg, SCREEN.0 as u32, SCREEN.1 as u32, now);
    frame.client_ts = Some(now);
    frame.describe(FrameMeta {
        captured: Some(taken),
        ..FrameMeta::default()
    });
    frame
}

/// What came of what a model said, on that page.
async fn draws(world: &World, page: &Rc<Page>, said: &str) -> Vec<Outcome> {
    let now = world.clock.now();
    world.ring.push(picture(page.shown(), now, now));
    world.desk.lasts.set(Some(lasts));
    let (desk, ring, clock, page) = (world.desk.clone(), world.ring.clone(), world.clock, page.clone());
    let acts = async move {
        for n in 0.. {
            while desk.lines.borrow().len() <= n {
                sleep(Duration::from_millis(1)).await;
            }
            let line = desk.lines.borrow()[n].clone();
            let begun = clock.now();
            desk.posted.set(Some(Posted {
                at: begun + lasts(&line).as_secs_f64(),
                client_at: Some(begun),
            }));
            for (time, step) in steps(&line) {
                sleep(time).await;
                page.does(&step);
                let (jpeg, ring) = (page.shown(), ring.clone());
                spawn_local(async move {
                    sleep(SHOWS).await;
                    let taken = clock.now();
                    sleep(COMES).await;
                    ring.push(picture(jpeg, taken, clock.now()));
                });
            }
        }
    };
    let lines: Vec<&str> = said.lines().filter(|line| *line != "DONE").collect();
    does_while(world, Space::Pixels, &lines, acts).await
}

/// The pointer lay where the tail came to be, and the first picture shows it. By that picture the tail looked cut in two,
/// and the color for its lower part went on a line: nearly all of them turned orange.
#[tokio::test(start_paused = true)]
async fn the_lines_of_a_real_giraffe_stay_black() {
    let (world, page) = (World::new(), Rc::new(Page::new()));
    let drawn = draws(&world, &page, GIRAFFE).await;
    let lines = page.lines.take().expect("the bucket was taken");
    let canvas = page.canvas.borrow();
    let pixels = lines.rgb.chunks(3).zip(canvas.rgb.chunks(3));
    let turned = pixels.filter(|(line, now)| *line == [0; 3] && *now != [0; 3]).count();
    let undone = world
        .desk
        .lines
        .borrow()
        .iter()
        .filter(|line| line.starts_with("press"))
        .count();
    // None ran out, so none was taken back.
    assert_eq!((turned, undone), (0, 0), "{:?}", told(&drawn).last());
    let colors = [
        ((206, 72), [255, 255, 128]),
        ((192, 28), [255, 128, 64]),
        ((138, 301), [255, 128, 64]),
        ((50, 224), [255, 128, 64]),
        ((28, 322), [128, 64, 0]),
    ];
    for (place, color) in colors {
        assert_eq!(page.at(place), Some(color), "{place:?}");
    }
    assert_eq!(told(&drawn).last(), Some(&(true, "pour (22 places in 4 colors)")));
}
