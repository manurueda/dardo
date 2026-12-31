use std::cell::{Cell, RefCell};
use std::rc::Rc;

use dardo_kernel::Frame;
use dardo_kernel::model::Space;
use dardo_lines::outline::{distance, pixel};
use dardo_lines::{Grammar, Verb};
use dardo_painting::Color;
use dardo_planner::How;
use tokio::sync::mpsc::unbounded_channel;
use tokio::task::{LocalSet, spawn_local};

use super::*;
use crate::command::Command;
use crate::desk::News;
use crate::testing::{World, button};
use crate::tools::Tools;

mod page;

const WIDTH: usize = 320;
const HEIGHT: usize = 240;
const GROUND: Color = [192; 3];
const WHITE: Color = [255; 3];
const COLORS: [&str; 14] = [
    "black", "gray", "maroon", "olive", "green", "navy", "#804000", "white", "silver", "red", "yellow", "lime", "blue",
    "cyan",
];
/// Where the first color of each row is, and how far it is to the next one.
const PALETTE: (usize, usize) = (100, 210);
const STEP: usize = 14;

const BRUSH: &str = "click @\"Brush\"";
const FILL: &str = "click @\"Fill\"";
const BODY: &str = "draw \"M100 50L200 50L200 100L100 100Z\" fill=yellow";
const LEG: &str = "draw \"M120 80L140 80L140 150L120 150Z\" fill=saddlebrown";
const TAIL: &str = "draw \"M190 70L250 70\"";
const POUR: &str = "pour";

/// A paint program that does what the lines say: a brush and a bucket at the left, a palette under the canvas.
struct Program {
    screen: RefCell<Picture>,
    before: RefCell<Vec<Picture>>,
    fills: Cell<bool>,
    color: Cell<Color>,
    has_palette: bool,
    /// Whoever presses this color still has the one before.
    dead: Option<&'static str>,
    /// The places the bucket is poured on that it does not hear of, by their number.
    misses: &'static [usize],
    /// And those that lie on a line of the picture.
    slips: &'static [usize],
    poured: Cell<usize>,
    /// These two are one shape for its bucket, by a gap that no picture shows.
    joins: [(usize, usize); 2],
    /// Its brush leaves this out: x, y, w and h.
    gap: [usize; 4],
    /// Where the last line has left the pointer. It is in the pictures, too.
    pointer: Cell<(usize, usize)>,
    /// So many steps go back with one press.
    steps_back: usize,
    /// The page is scrolled when so many lines are done, right after a picture of that.
    scrolls_after: Option<usize>,
    /// It is no paint program: this is what a drag does in it.
    drags: Option<fn(&Program, &Stroke)>,
}

impl Program {
    fn new() -> Program {
        Program::with(true, [0; 4])
    }

    fn with(has_palette: bool, gap: [usize; 4]) -> Program {
        let program = Program {
            screen: RefCell::new(Picture {
                width: WIDTH,
                height: HEIGHT,
                rgb: GROUND.repeat(WIDTH * HEIGHT),
            }),
            before: RefCell::default(),
            fills: Cell::default(),
            color: Cell::new([0; 3]),
            has_palette,
            dead: None,
            misses: &[],
            slips: &[],
            poured: Cell::default(),
            joins: [(0, 0); 2],
            gap,
            pointer: Cell::default(),
            steps_back: 1,
            scrolls_after: None,
            drags: None,
        };
        program.square([60, 10, 240, 180], WHITE);
        for (n, name) in COLORS.iter().enumerate().filter(|_| has_palette) {
            let (x, y) = Program::swatch(n);
            program.square([x - 1, y - 1, 11, 11], [64; 3]);
            program.square([x, y, 10, 10], named(name).unwrap());
        }
        program
    }

    fn swatch(n: usize) -> (usize, usize) {
        (PALETTE.0 + n % 7 * STEP, PALETTE.1 + n / 7 * STEP)
    }

    fn put(&self, (x, y): (usize, usize), color: Color) {
        self.screen.borrow_mut().rgb[3 * (y * WIDTH + x)..][..3].copy_from_slice(&color);
    }

    fn at(&self, (x, y): (usize, usize)) -> Color {
        let screen = self.screen.borrow();
        [0, 1, 2].map(|part| screen.rgb[3 * (y * WIDTH + x) + part])
    }

    fn square(&self, [x, y, w, h]: [usize; 4], color: Color) {
        (y..y + h).for_each(|y| (x..x + w).for_each(|x| self.put((x, y), color)));
    }

    fn does(&self, line: &str) {
        let line = Grammar::default().read(line).unwrap().unwrap();
        if let Some((x, y)) = line.end_point() {
            self.pointer.set((x as usize, y as usize));
        }
        match line.verb {
            Verb::Click { at, .. } => self.fills.set(at.1 > 60),
            Verb::Press(_) => {
                let mut before = self.before.borrow_mut();
                let left = before.len().saturating_sub(self.steps_back);
                let first = before.drain(left..).next();
                first.into_iter().for_each(|before| drop(self.screen.replace(before)));
            }
            Verb::Trace(outline) => outline.0.iter().for_each(|stroke| match self.drags {
                Some(drags) => drags(self, stroke),
                None => self.strokes(stroke),
            }),
            Verb::Move(_) => {}
            verb => panic!("{verb}"),
        }
    }

    fn strokes(&self, stroke: &Stroke) {
        let (x, y) = pixel(stroke.from);
        let from = (x as usize, y as usize);
        if from.1 > 195 {
            let is_on = |n: &usize| {
                let (x, y) = Program::swatch(*n);
                (x..x + 10).contains(&from.0) && (y..y + 10).contains(&from.1)
            };
            let taken = (0..COLORS.len()).find(is_on).filter(|_| self.has_palette);
            let name = COLORS[taken.expect("a color is there")];
            if self.dead != Some(name) {
                self.color.set(named(name).unwrap());
            }
            return;
        }
        if !self.fills.get() {
            self.before.borrow_mut().push(self.screen.borrow().clone());
            return self.brushes(stroke);
        }
        let nth = self.poured.replace(self.poured.get() + 1);
        if self.misses.contains(&nth) {
            return;
        }
        self.before.borrow_mut().push(self.screen.borrow().clone());
        self.pours(if self.slips.contains(&nth) {
            self.line_beside(from)
        } else {
            from
        });
    }

    fn line_beside(&self, (x, y): (usize, usize)) -> (usize, usize) {
        let is_line = |x: &usize| self.at((*x, y)) == [0; 3];
        ((0..x).rev().find(is_line).expect("a line is there"), y)
    }

    fn brushes(&self, stroke: &Stroke) {
        let [left, top, wide, high] = self.gap;
        for (x, y) in stroke.marks(1.0).iter().map(|mark| pixel(mark.at)) {
            for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1), (2, 1), (1, 2), (2, 2), (2, 0), (0, 2)] {
                let at = (x as usize + dx - 1, y as usize + dy - 1);
                let is_left_out = (left..left + wide).contains(&at.0) && (top..top + high).contains(&at.1);
                if !is_left_out {
                    self.put(at, self.color.get());
                }
            }
        }
    }

    fn pours(&self, from: (usize, usize)) {
        let (ground, color) = (self.at(from), self.color.get());
        let mut next = vec![from];
        while let Some(at) = next.pop() {
            let is_on_it = (60..300).contains(&at.0) && (10..190).contains(&at.1);
            if is_on_it && self.at(at) == ground && ground != color {
                self.put(at, color);
                next.extend([(at.0 + 1, at.1), (at.0 - 1, at.1), (at.0, at.1 + 1), (at.0, at.1 - 1)]);
                let end = self.joins.iter().position(|end| *end == at);
                next.extend(end.map(|end| self.joins[1 - end]));
            }
        }
    }

    fn frame(&self, t: f64) -> Frame {
        Frame::new(self.shown(&self.screen.borrow()), WIDTH as u32, HEIGHT as u32, t)
    }

    fn shown(&self, screen: &Picture) -> Vec<u8> {
        let mut screen = screen.clone();
        let (x, y) = self.pointer.get();
        for (y, x) in (y..HEIGHT.min(y + 16)).flat_map(|y| (x..WIDTH.min(x + 12)).map(move |x| (y, x))) {
            screen.rgb[3 * (y * WIDTH + x)..][..3].fill(0);
        }
        screen.to_jpeg(91)
    }
}

/// What came of these lines in that program.
async fn paints(world: &World, program: Program, lines: &[&str]) -> (Rc<Program>, Vec<Outcome>) {
    paints_in(world, program, Space::Pixels, lines).await
}

async fn paints_in(world: &World, program: Program, space: Space, lines: &[&str]) -> (Rc<Program>, Vec<Outcome>) {
    let tools = [button("Brush", 5, 20), button("Fill", 5, 80), button("Zoom", 240, 12)];
    world.desk.shows(tools);
    world.ring.push(program.frame(world.clock.now()));
    let program = Rc::new(program);
    let (desk, ring, clock, its) = (world.desk.clone(), world.ring.clone(), world.clock, program.clone());
    let acts = async move {
        let mut done = 0;
        loop {
            sleep(Duration::from_millis(1)).await;
            let new = desk.lines.borrow()[done..].to_vec();
            done += new.len();
            let poured = its.poured.get();
            new.iter().for_each(|line| its.does(line));
            if !new.is_empty() {
                // One is taken before the last place is poured on, too. They come a little later.
                let before = its.before.borrow();
                let early = before.last().filter(|_| its.poured.get() > poured);
                let early = early.map(|screen| its.shown(screen));
                let shown = its.shown(&its.screen.borrow());
                let (ring, its) = (ring.clone(), its.clone());
                spawn_local(async move {
                    sleep(Duration::from_millis(150)).await;
                    let comes = |jpeg| ring.push(Frame::new(jpeg, WIDTH as u32, HEIGHT as u32, clock.now()));
                    if let Some(early) = early {
                        comes(early);
                        sleep(Duration::from_millis(60)).await;
                    }
                    comes(shown);
                    if its.scrolls_after == Some(done) {
                        sleep(Duration::from_millis(1)).await;
                        its.screen.borrow_mut().rgb.rotate_right(3 * WIDTH * 30);
                        ring.push(its.frame(clock.now()));
                    }
                });
            }
        }
    };
    let outcomes = does_while(world, space, lines, acts).await;
    (program, outcomes)
}

/// What came of these lines while a program does what it hears.
async fn does_while(
    world: &World,
    space: Space,
    lines: &[&str],
    program: impl Future<Output = ()> + 'static,
) -> Vec<Outcome> {
    let tools = world.tools(unbounded_channel().0);
    world.desk.draws.set(true);
    assert!(tools.is_to_draw("Draw me a giraffe"));
    tools.are_for("a model", space);
    tools.looks_at(world.ring.newest().as_ref());
    let works = LocalSet::new();
    works.spawn_local(program);
    let works_until_then = async {
        let outcomes = does(world, &tools, lines).await;
        sleep(Duration::from_millis(5)).await;
        outcomes
    };
    works.run_until(works_until_then).await
}

async fn does(world: &World, tools: &Tools, lines: &[&str]) -> Vec<Outcome> {
    let (eyes, gives_time) = (world.eyes(), Cell::default());
    let mut doer = Doer::new(tools, &eyes, &gives_time);
    let mut outcomes = vec![];
    for line in lines {
        let command = Command::read(line).unwrap().unwrap();
        outcomes.push(doer.run(line, &command).await);
    }
    outcomes
}

fn told(outcomes: &[Outcome]) -> Vec<(bool, &str)> {
    outcomes.iter().map(|it| (it.went_well, &*it.told)).collect()
}

#[tokio::test(start_paused = true)]
async fn a_model_writes_shapes_and_the_rest_is_worked_out() {
    let world = World::new();
    let (program, came) = paints(&world, Program::new(), &[BRUSH, BODY, LEG, TAIL, FILL, POUR]).await;
    assert_eq!(
        *world.desk.lines.borrow(),
        [
            "click 25 30",
            // A dot shows that this is a canvas.
            "drag \"M100 50L101 50\"",
            "move 283 173",
            "drag \"M100 50L200 50L200 100L100 100L100 50\"",
            // Only what hangs down from the body, and what stands out of it.
            "drag \"M140 98L140 150L120 150L120 98\"",
            "drag \"M199 70L250 70\"",
            "click 25 90",
            // A color, all that gets it, and the next color.
            "drag \"M147 229ZM151 75ZM189 215Z\"",
            // In the end the black of the lines again.
            "drag \"M130 125ZM105 215Z\"",
        ]
    );
    assert_eq!(
        told(&came),
        [
            (true, "click 25 30 (ok)"),
            (true, ""),
            (true, ""),
            (true, ""),
            (true, "click 25 90 (ok)"),
            (true, "pour (2 places in 2 colors)"),
        ]
    );
    let [yellow, brown] = ["yellow", "#804000"].map(|name| named(name).unwrap());
    let colors = [(110, 60), (190, 90), (130, 140), (220, 60), (62, 12)].map(|at| program.at(at));
    assert_eq!(colors, [yellow, yellow, brown, WHITE, WHITE]);
    assert_eq!(program.color.get(), [0; 3]);
}

#[tokio::test(start_paused = true)]
async fn a_pen_presses_no_tool() {
    let world = World::new();
    let lines = [
        "draw \"M25 30Z\"",
        "draw \"M25 30L290 30\"",
        "draw \"M25 22L25 38\" fill=red",
    ];
    let (_, came) = paints(&world, Program::new(), &lines).await;
    // One is on the canvas, and two are beside it.
    let first = ["drag \"M61 30L62 30\"", "move 283 173"];
    let rest = "drag \"M61 30L237 30M282 30L290 30\"";
    assert_eq!(*world.desk.lines.borrow(), [first[0], first[1], rest]);
    let why = "draw \"M25 30Z\" (not drawn: a shape needs more than one place)";
    assert_eq!(told(&came)[0], (true, why));
    assert!(came[0].is_otherwise && !came[1].is_otherwise && !came[2].is_otherwise);
}

/// Two presses on the same color are a double click, which opens a dialog in some programs.
#[tokio::test(start_paused = true)]
async fn no_color_is_pressed_twice() {
    for (shapes, poured) in [
        // Black is what the program has, so what is black comes first.
        (
            &[BODY, "draw \"M120 60L140 60L140 80L120 80Z\" fill=black"][..],
            &["drag \"M135 70ZM147 229Z\"", "drag \"M170 75ZM105 215Z\""][..],
        ),
        (
            &["draw \"M120 60L140 60L140 80L120 80Z\" fill=#222"],
            &["drag \"M135 70ZM105 215Z\""],
        ),
    ] {
        let world = World::new();
        let lines = [&[BRUSH], shapes, &[FILL, POUR]].concat();
        let (_, came) = paints(&world, Program::new(), &lines).await;
        assert!(came.iter().all(|outcome| outcome.went_well), "{came:?}");
        assert_eq!(world.desk.lines.borrow()[shapes.len() + 4..], *poured);
    }
}

/// An eye is too small to see what became of it, and what has another color than it should is left without one.
#[tokio::test(start_paused = true)]
async fn a_color_that_does_not_fill_ends_none_of_the_others() {
    let eye = "draw \"M160 60L170 60L170 70L160 70Z\" fill=red";
    let arm = "draw \"M220 60L260 60L260 120L220 120Z\" fill=red";
    for (red, how) in [
        (eye, "pour (3 places in 3 colors)"),
        (arm, "pour (3 places, and 1 left without a color)"),
    ] {
        let program = Program {
            dead: Some("red"),
            ..Program::new()
        };
        let lines = [BRUSH, red, BODY, LEG, FILL, POUR];
        let (program, came) = paints(&World::new(), program, &lines).await;
        assert_eq!(told(&came)[5], (true, how));
        let [yellow, brown] = ["yellow", "#804000"].map(|name| named(name).unwrap());
        let colors = [(110, 60), (130, 140), (240, 90)].map(|at| program.at(at));
        assert_eq!(colors, [yellow, brown, WHITE], "{red}");
    }
}

/// The line between the two has a gap. A second color would run back into the first one.
#[tokio::test(start_paused = true)]
async fn two_shapes_that_are_open_to_each_other_get_one_color() {
    let world = World::new();
    let program = Program::with(true, [126, 96, 8, 9]);
    let (program, came) = paints(&world, program, &[BRUSH, BODY, LEG, FILL, POUR]).await;
    assert_eq!(told(&came)[4], (true, "pour (1 places in 1 colors)"));
    let yellow = named("yellow").unwrap();
    assert_eq!([(110, 60), (130, 140)].map(|at| program.at(at)), [yellow; 2]);
}

/// So does what a line of the program cuts off from the rest of its shape.
#[tokio::test(start_paused = true)]
async fn what_has_no_color_in_the_end_is_poured_once_more() {
    let program = Program {
        misses: &[0],
        ..Program::new()
    };
    let (program, came) = paints(&World::new(), program, &[BRUSH, BODY, LEG, FILL, POUR]).await;
    assert_eq!(told(&came)[4], (true, "pour (2 places in 2 colors)"));
    let [yellow, brown] = ["yellow", "#804000"].map(|name| named(name).unwrap());
    assert_eq!([(110, 60), (130, 140)].map(|at| program.at(at)), [yellow, brown]);
}

/// Then nobody can tell any more what has a color, nor what went wrong.
#[tokio::test(start_paused = true)]
async fn what_moves_in_the_end_is_not_poured_once_more() {
    let arm = "draw \"M220 60L260 60L260 120L220 120Z\" fill=red";
    let missed = "pour (3 places, and 2 left without a color)";
    for (misses, scrolls, how, lines) in [
        (&[][..], 10, "pour (3 places in 3 colors)", 10),
        (&[1, 2], 11, missed, 12),
    ] {
        let world = World::new();
        let program = Program {
            misses,
            scrolls_after: Some(scrolls),
            ..Program::new()
        };
        let (_, came) = paints(&world, program, &[BRUSH, BODY, LEG, arm, FILL, POUR]).await;
        assert_eq!(told(&came)[5], (true, how));
        assert_eq!(world.desk.lines.borrow().len(), lines, "{misses:?}");
    }
}

/// Its lines have none of the palette, so the nearest one is not what it has.
#[tokio::test(start_paused = true)]
async fn a_pen_can_have_a_color_of_its_own() {
    let program = Program::new();
    program.color.set([100, 100, 0]);
    let body = BODY.replace("yellow", "olive");
    let (program, came) = paints(&World::new(), program, &[BRUSH, &body, FILL, POUR]).await;
    assert_eq!(told(&came)[3], (true, "pour (1 places in 1 colors)"));
    assert_eq!(program.at((110, 60)), named("olive").unwrap());
}

#[tokio::test(start_paused = true)]
async fn what_runs_over_the_ground_is_taken_back_and_tried_once_more_alone() {
    let world = World::new();
    // The left side of the smaller one has a hole.
    let program = Program::with(true, [218, 100, 5, 20]);
    let two = "draw \"M100 50L200 50L200 100L100 100ZM220 90L280 90L280 130L220 130Z\" fill=yellow";
    let (program, came) = paints(&world, program, &[BRUSH, two, LEG, FILL, POUR]).await;
    let lines = world.desk.lines.borrow();
    let poured: Vec<&str> = lines.iter().skip(6).map(String::as_str).collect();
    assert_eq!(
        poured,
        [
            "drag \"M147 229ZM155 75ZM249 110ZM189 215Z\"",
            "press cmd+z",
            "press cmd+z",
            "drag \"M147 229ZM155 75ZM189 215Z\"",
            "drag \"M147 229ZM249 110ZM189 215Z\"",
            "press cmd+z",
            "drag \"M130 131ZM105 215Z\"",
        ]
    );
    let left_out = "pour (3 places, and 1 left without a color: it ran out of there)";
    assert_eq!(told(&came)[4], (true, left_out));
    let [yellow, brown] = ["yellow", "#804000"].map(|name| named(name).unwrap());
    let colors = [(110, 60), (250, 110), (130, 140), (62, 12)].map(|at| program.at(at));
    assert_eq!(colors, [yellow, WHITE, brown, WHITE]);
}

/// The bucket falls on a line, and all that hang together with it have its color, but not those of the sun. So it looks as if
/// most of the picture were gone.
#[tokio::test(start_paused = true)]
async fn a_color_that_turns_the_lines_is_taken_back() {
    let sun = "draw \"M230 110L280 110L280 170L230 170Z\" fill=yellow";
    let program = Program {
        slips: &[0, 2],
        ..Program::new()
    };
    let (program, came) = paints(&World::new(), program, &[BRUSH, BODY, LEG, sun, FILL, POUR]).await;
    let left_out = "pour (3 places, and 1 left without a color: it ran out of there)";
    assert_eq!(told(&came)[5], (true, left_out));
    let [yellow, brown] = ["yellow", "#804000"].map(|name| named(name).unwrap());
    let colors = [(110, 60), (250, 140), (130, 140), (62, 12)].map(|at| program.at(at));
    assert_eq!(colors, [WHITE, yellow, brown, WHITE]);
    assert_eq!(
        [(150, 50), (230, 140)].map(|at| program.at(at)),
        [[0; 3]; 2],
        "a line of each"
    );
}

/// Both ears are one shape for the bucket. So all have their color when a picture is taken, and then the last place, which
/// nobody needs any more, falls on a line of the head.
#[tokio::test(start_paused = true)]
async fn a_color_is_looked_at_when_the_last_place_is_poured_on() {
    let ears = [
        "draw \"M200 60L250 60L250 90L200 90Z\" fill=red",
        "draw \"M70 60L100 60L100 90L70 90Z\" fill=red",
    ];
    let program = Program {
        slips: &[2],
        joins: [(225, 75), (85, 75)],
        ..Program::new()
    };
    let lines = [BRUSH, BODY, ears[0], ears[1], FILL, POUR];
    let (program, came) = paints(&World::new(), program, &lines).await;
    assert_eq!(told(&came)[5], (true, "pour (3 places in 2 colors)"));
    let [yellow, red, black] = ["yellow", "red", "black"].map(|name| named(name).unwrap());
    let shapes = [(150, 75), (225, 75), (85, 75)].map(|at| program.at(at));
    let lines = [(150, 50), (250, 75), (70, 75)].map(|at| program.at(at));
    assert_eq!((shapes, lines), ([yellow, red, red], [black; 3]));
}

/// Some programs take back at once all that came in a few seconds. One press more
/// is about what the user drew before.
#[tokio::test(start_paused = true)]
async fn what_they_drew_before_is_not_taken_back() {
    let program = Program {
        slips: &[1],
        // The dot, three shapes and two places.
        steps_back: 6,
        ..Program::new()
    };
    let theirs = [(220, 160), (250, 160)];
    for (x, y) in theirs {
        let before = program.screen.borrow().clone();
        program.before.borrow_mut().push(before);
        program.square([x, y, 20, 3], [0; 3]);
    }
    let shapes = [
        "draw \"M100 50L200 50L200 100L100 100Z\"",
        "draw \"M200 60L250 60L250 90L200 90Z\" fill=red",
        "draw \"M70 60L100 60L100 90L70 90Z\" fill=red",
    ];
    let world = World::new();
    let lines = [&[BRUSH], &shapes[..], &[FILL, POUR]].concat();
    let (program, came) = paints(&world, program, &lines).await;
    assert_eq!(told(&came)[5], (false, &*format!("pour ({RAN_OUT})")));
    let lines = world.desk.lines.borrow();
    let undone = lines.iter().filter(|line| *line == UNDO).count();
    assert_eq!((undone, theirs.map(|at| program.at(at))), (1, [[0; 3]; 2]));
}

/// They hear so, and nothing is pressed.
#[tokio::test(start_paused = true)]
async fn without_a_palette_or_a_bucket_only_the_lines_are_drawn() {
    for (has_palette, lines) in [
        (false, &[BRUSH, BODY, FILL, POUR][..]),
        (false, &[BRUSH, BODY, POUR]),
        // Whoever sees no bucket takes none.
        (true, &[BRUSH, BODY, POUR]),
    ] {
        let world = World::new();
        let (_, came) = paints(&world, Program::with(has_palette, [0; 4]), lines).await;
        assert_eq!(world.desk.lines.borrow().len(), lines.len() + 1);
        assert!(came.iter().all(|outcome| outcome.went_well && !outcome.is_otherwise));
        let news = world.desk.news.borrow();
        assert_eq!(
            *news,
            [News::Says(world.desk.tongue.get().texts().meanwhile.no_colors.into())]
        );
    }
}

/// Its dots go again.
#[tokio::test(start_paused = true)]
async fn what_is_no_bucket_is_noticed_with_the_first_color() {
    let world = World::new();
    let (program, came) = paints(&world, Program::new(), &[BRUSH, BODY, LEG, "click @\"Brush\"", POUR]).await;
    assert_eq!(told(&came)[4], (false, &*format!("pour ({NO_BUCKET})")));
    assert_eq!(world.desk.lines.borrow().last().unwrap(), "press cmd+z");
    assert_eq!(program.at((150, 75)), WHITE);
    assert!(world.desk.news.borrow().is_empty());
}

/// It belongs to another program, and the hands refuse to go from one window to another.
#[tokio::test(start_paused = true)]
async fn a_palette_in_another_window_is_none() {
    let world = World::new();
    let refused = Ok(How::Failed("off_target_window: it goes on in another window".into()));
    let ran = [(); 5].map(|()| Ok(How::Ran));
    world.desk.ends.borrow_mut().extend(ran.into_iter().chain([refused]));
    let (_, came) = paints(&world, Program::new(), &[BRUSH, BODY, FILL, POUR]).await;
    assert!(came[3].went_well, "{came:?}");
    assert_eq!(world.desk.news.borrow().len(), 1);
}

/// They scroll the page while it is worked out.
#[tokio::test(start_paused = true)]
async fn nothing_is_poured_where_something_else_is_by_now() {
    let world = World::new();
    let mut program = Program::new();
    program.scrolls_after = Some(6);
    // Meanwhile the app says what is there.
    world.desk.lists_in.set(Duration::from_millis(200));
    let (_, came) = paints(&world, program, &[BRUSH, BODY, LEG, FILL, POUR]).await;
    assert_eq!(told(&came)[4], (false, &*format!("pour ({NOT_THERE})")));
    assert_eq!(world.desk.lines.borrow().len(), 6, "nothing is pressed");
}

#[tokio::test(start_paused = true)]
async fn a_stroke_that_did_not_run_is_not_in_the_picture() {
    let world = World::new();
    let ran = [(); 4].map(|()| Ok(How::Ran));
    let stopped = Ok(How::Failed("target_changed".into()));
    world.desk.ends.borrow_mut().extend(ran.into_iter().chain([stopped]));
    let (_, came) = paints(&world, Program::new(), &[BRUSH, BODY, LEG, LEG]).await;
    let leg = LEG.split_once(" fill").unwrap().0;
    assert!(told(&came)[2].1.starts_with(leg) && !came[2].went_well, "{came:?}");
    // It is behind the body again, and not on itself.
    let lines = world.desk.lines.borrow();
    assert_eq!(lines[4], lines[5]);
    assert!(Command::read(LEG).unwrap().unwrap().is_needed(), "all behind it waits");
}

#[tokio::test(start_paused = true)]
async fn a_shape_that_nobody_can_read_is_told_and_the_others_are_drawn() {
    let world = World::new();
    let (_, came) = paints(&world, Program::new(), &[BRUSH, "draw \"M10 banana\"", BODY]).await;
    assert_eq!(world.desk.lines.borrow().len(), 4);
    assert!(
        came[1].went_well && came[1].is_otherwise && came[1].told.contains("not drawn"),
        "{came:?}"
    );
    assert!(came[2].went_well);
}

/// Then a bucket would fill whatever is there now.
#[tokio::test(start_paused = true)]
async fn nothing_is_poured_when_the_picture_is_not_there() {
    let world = World::new();
    let mut program = Program::new();
    // No brush draws there.
    program.gap = [60, 10, 240, 180];
    let (_, came) = paints(&world, program, &[BRUSH, BODY, FILL, POUR]).await;
    assert_eq!(told(&came)[1], (false, &*format!("{BODY} ({NO_LINE})")));
    assert_eq!(told(&came)[3], (false, &*format!("pour ({NOTHING_DRAWN})")));
    let world = World::new();
    let (_, came) = paints(&world, Program::new(), &[FILL, POUR]).await;
    assert_eq!(told(&came)[1], (false, &*format!("pour ({NOTHING_DRAWN})")));
}

/// It writes thousandths of the screen, and the pointer gets pixels.
#[tokio::test(start_paused = true)]
async fn a_model_that_counts_on_a_grid_draws_as_well() {
    let world = World::new();
    let body = "draw \"M500 250L750 250L750 500L500 500Z\" fill=red";
    let (program, came) = paints_in(&world, Program::new(), Space::Norm1000, &[BRUSH, body, FILL, POUR]).await;
    let body = &world.desk.lines.borrow()[1..4];
    assert_eq!(
        body,
        [
            "drag \"M160 60L161 60\"",
            "move 283 173",
            "drag \"M160 60L240 60L240 120L160 120L160 60\"",
        ]
    );
    assert!(came.iter().all(|outcome| outcome.went_well), "{came:?}");
    assert_eq!(program.at((200, 90)), [255, 0, 0]);
}

/// What was painted for the request before stays as it is: a new one begins on top of it.
#[tokio::test(start_paused = true)]
async fn another_request_begins_another_picture() {
    let world = World::new();
    let tools = world.tools(unbounded_channel().0);
    tools.paints(Painting::new(WIDTH, HEIGHT));
    tools.begin("");
    let painting = tools.takes_the_painting();
    tools.paints(painting.expect("the same request goes on"));
    tools.begin("now a cat");
    assert!(tools.takes_the_painting().is_none());
}

/// A line of theirs moves it along.
fn moves(program: &Program, stroke: &Stroke) {
    let ((left, top), (x, y)) = (pixel(stroke.from), pixel(stroke.end()));
    let (dx, dy) = ((x - left) as usize, (y - top) as usize);
    program.square([60, 10, 240, 180], GROUND);
    program.square([60 + dx, 10 + dy, 240 - dx, 180 - dy], WHITE);
}

/// An hour of a day.
fn makes_an_event(program: &Program, stroke: &Stroke) {
    let (_, y) = pixel(stroke.from);
    program.square([64, y as usize - 10, 220, 40], [64, 128, 255]);
}

/// As wide as the brush of GIMP is when it comes: a picture of such lines is a blot.
fn blots(program: &Program, stroke: &Stroke) {
    let (x, y) = pixel(stroke.from);
    program.square([x as usize - 12, y as usize - 12, 24, 24], [0; 3]);
}

/// A card or a window that goes with the pointer, a calendar, a wide brush, a page that takes no line at all. A second
/// shape is tried too, for a brush that was not taken, and then nothing more is drawn.
#[tokio::test(start_paused = true)]
async fn what_takes_no_line_gets_a_touch_and_no_more() {
    let nothing = |_: &Program, _: &Stroke| {};
    for drags in [moves as fn(&Program, &Stroke), makes_an_event, blots, nothing] {
        let world = World::new();
        let mut program = Program::new();
        program.drags = Some(drags);
        let shapes = [BRUSH, BODY, LEG, TAIL];
        let (_, came) = paints(&world, program, &shapes).await;
        let refused = |shape: &str, why: &str| (false, format!("{shape} ({why})"));
        let told: Vec<(bool, String)> = came.iter().map(|it| (it.went_well, it.told.clone())).collect();
        let body = refused(BODY, NO_LINE);
        assert_eq!(told[1..], [body, refused(LEG, NO_LINE), refused(TAIL, GIVES_UP)]);
        let lines = world.desk.lines.borrow();
        assert_eq!(lines[1..3], ["drag \"M100 50L101 50\"", "move 283 173"]);
        assert_eq!(lines.len(), 1 + 2 + 2, "{lines:?}");
    }
}

/// From the third pixel on, as a browser takes along what can be moved.
fn takes_along(program: &Program, stroke: &Stroke) {
    if distance(stroke.from, stroke.end()) >= 3.0 {
        moves(program, stroke);
    }
}

/// The same with an event of a calendar.
fn makes_from_there(program: &Program, stroke: &Stroke) {
    if distance(stroke.from, stroke.end()) >= 3.0 {
        makes_an_event(program, stroke);
    }
}

#[tokio::test(start_paused = true)]
async fn what_a_drag_moves_or_makes_is_as_it_was() {
    for drags in [takes_along as fn(&Program, &Stroke), makes_from_there] {
        let world = World::new();
        let mut program = Program::new();
        let empty = program.screen.borrow().rgb.clone();
        program.drags = Some(drags);
        let (program, came) = paints(&world, program, &[BRUSH, BODY, LEG, TAIL]).await;
        assert!(came[1..].iter().all(|it| !it.went_well), "{came:?}");
        let is_as_it_was = program.screen.borrow().rgb == empty;
        assert!(is_as_it_was, "{:?}", world.desk.lines.borrow());
    }
}

/// They scroll the page while the model writes the next line.
#[tokio::test(start_paused = true)]
async fn nothing_is_drawn_once_the_picture_is_gone() {
    let world = World::new();
    world.desk.takes.set(Duration::from_millis(500));
    let mut program = Program::new();
    // The brush, the touch, the pointer aside, and the first line.
    program.scrolls_after = Some(4);
    let (_, came) = paints(&world, program, &[BRUSH, BODY, LEG, TAIL]).await;
    assert_eq!(told(&came)[2], (false, &*format!("{LEG} ({NOT_THERE})")));
    let lines = world.desk.lines.borrow();
    assert_eq!(lines.len(), 4, "{lines:?}");
}

/// Its brush is there for one line. Then the pointer chooses, and moves what is there.
fn draws_once(program: &Program, stroke: &Stroke) {
    let is_first = program.before.borrow().is_empty();
    if is_first {
        program.strokes(stroke);
    } else {
        moves(program, stroke);
    }
}

#[tokio::test(start_paused = true)]
async fn a_brush_that_is_put_away_drags_nothing_more() {
    let world = World::new();
    let mut program = Program::new();
    program.drags = Some(draws_once);
    let (_, came) = paints(&world, program, &[BRUSH, BODY, LEG, TAIL]).await;
    assert_eq!(told(&came)[2], (false, &*format!("{LEG} ({NOT_THERE})")));
    let lines = world.desk.lines.borrow();
    assert_eq!(lines.len(), 4, "{lines:?}");
}

/// The last line of the picture is what one step back would take away.
#[tokio::test(start_paused = true)]
async fn a_tool_that_does_nothing_takes_no_line_away() {
    let world = World::new();
    let mut program = Program::new();
    program.drags = Some(|program, stroke| {
        if !stroke.is_dot() || stroke.from.1 > 195.0 {
            program.strokes(stroke);
        }
    });
    let lines = [BRUSH, BODY, TAIL, FILL, POUR];
    let (program, came) = paints(&world, program, &lines).await;
    assert_eq!(told(&came)[4], (false, &*format!("pour ({NO_BUCKET})")));
    assert_eq!(program.at((230, 70)), [0; 3], "{:?}", world.desk.lines.borrow());
}

/// A page or a message can ask for one, and a line of it would drag what is there.
#[tokio::test(start_paused = true)]
async fn nobody_draws_who_was_not_asked_for_a_picture() {
    let world = World::new();
    world.desk.draws.set(true);
    let tools = world.tools(unbounded_channel().0);
    world.ring.push(Program::new().frame(world.clock.now()));
    tools.looks_at(world.ring.newest().as_ref());
    tools.begin("Read me this page");
    let path = "drag \"M100 50L200 50\"";
    let came = does(&world, &tools, &[BODY, POUR, path]).await;
    assert_eq!(
        told(&came)[..2],
        [
            (false, &*format!("{} ({NOT_ASKED})", BODY)),
            (false, &*format!("pour ({NOT_ASKED})"))
        ]
    );
    assert!(
        !came[2].went_well && came[2].told.contains("drag needs X1 Y1 X2 Y2"),
        "{came:?}"
    );
    assert!(world.desk.lines.borrow().is_empty());
    // It is asked for now. A path is for `draw` alone.
    assert!(tools.is_to_draw("Draw me a giraffe"));
    let came = does(&world, &tools, &[path]).await;
    assert!(!came[0].went_well, "{came:?}");
    assert!(world.desk.lines.borrow().is_empty());
}
