//! A picture in the paint program in front. The model writes its shapes with their colors, what is in front first. What
//! of them is seen, where a bucket is poured and which color of the palette it takes is worked out here.

#[cfg(test)]
mod tests;

use std::time::Duration;

use dardo_kernel::job::off_thread;
use dardo_lines::outline::{Outline, Spot, Stroke};
use dardo_lines::{Area, Element, Point, Scale, quote};
use dardo_painting::{Painting, Palette, Pour, Swatch, Trial, is_colored, looks_like, named};
use dardo_picture::Picture;
use dardo_protocol::NotDone;
use futures_util::future::{LocalBoxFuture, join};
use tokio::time::sleep;

use super::{Command, Doer, Outcome};
use crate::desk::Note;
use crate::eyes::{Act, Colors};
use crate::matching::BUTTON;

/// A bucket has filled a shape by then, and a picture shows it.
const FILLS_WITHIN: Duration = Duration::from_secs(1);
/// The same color pressed again sooner is a double click, which opens a dialog in some programs.
const APART: Duration = Duration::from_millis(600);
/// A button is no larger than this, in pixels. A canvas can say that it is one.
const TOOL: i64 = 200;
/// The keys that take back what was done last.
const UNDO: &str = "press cmd+z";

/// A line is in the picture by then, if it was drawn.
const SHOWS_WITHIN: Duration = Duration::from_millis(1200);

/// And one of a program that is slow.
const SHOWS_IN_THE_END: Duration = Duration::from_secs(3);
/// So often a picture may begin where nothing is drawn, for one thing that they ask for.
const TRIES: usize = 2;

/// What the model is told of a shape or of the colors.
const NOT_ASKED: &str = "not run: they have not asked for a picture";
const NO_CANVAS: &str = "not drawn: no empty canvas is seen there. Look where it is";
const NO_LINE: &str = "a dot was tried there, and no small one is seen: that is no canvas, no brush is taken, or it is too \
                       wide. Nothing more was drawn. Look whether it did something, and undo only that";
const GIVES_UP: &str = "not run: two pictures began where nothing is drawn. Tell them so, and end";
const NOT_SEEN: &str = "not run: you have no screenshot to draw in";
const ONLY_A_PLACE: &str = "a shape needs more than one place";
const NOTHING_DRAWN: &str = "not run: write a draw line for each shape first";
const NOT_THERE: &str = "not run: what you drew is not on the screen as you wrote it. Look whether the brush was taken, \
                         and whether the canvas has moved or something came over it";
const NO_COLORS: &str = "there is nothing to color with, so the picture has no colors. They have been told";
const NO_BUCKET: &str =
    "nothing was filled: click what fills an area first, and end with DONE if there is no such tool";
const RAN_OUT: &str = "the color ran out of a shape, and undoing it did not bring back what was there";

/// A color of the palette, and all that gets it.
struct Fill {
    swatch: Swatch,
    at: Vec<Spot>,
}

/// What a bucket is at.
struct Pouring<'a> {
    /// The command that asks for it.
    line: &'a str,
    painting: &'a Painting,
    /// The screen as it was seen last.
    now: Colors,
    /// The color that the program has, by its place in the palette. `None`: nobody knows it.
    taken: Option<Point>,
}

impl Doer<'_> {
    /// `command` draws or pours. In a box: all other lines would carry the room that this needs.
    pub(super) fn paints<'b>(&'b mut self, line: &'b str, command: &'b Command) -> LocalBoxFuture<'b, Outcome> {
        Box::pin(async move {
            if !self.tools.may_draw() {
                return self.refused(line, NOT_ASKED);
            }
            match command {
                Command::Draw { path, fill } => self.draws(line, path, fill.as_deref()).await,
                _ => self.pours(line).await,
            }
        })
    }

    /// A shape of the picture, with the color that a bucket gives it later.
    async fn draws(&mut self, line: &str, path: &str, fill: Option<&str>) -> Outcome {
        let Some(shown) = self.tools.shown() else {
            return self.refused(line, NOT_SEEN);
        };
        let size = (shown.width as usize, shown.height as usize);
        let scale = match self.tools.scale() {
            Scale::Unknown => Scale::Pixels(size.0 as i64, size.1 as i64),
            scale => scale,
        };
        // A single place would be a click on whatever is there.
        let outline = Outline::read(path, scale).and_then(|Outline(mut strokes)| {
            strokes.retain(|stroke| !stroke.is_dot());
            if strokes.is_empty() {
                Err(ONLY_A_PLACE.to_owned())
            } else {
                Ok(Outline(strokes))
            }
        });
        let outline = match outline {
            Ok(outline) => outline,
            // The others are drawn, and it may write this one again.
            Err(why) => {
                return Outcome {
                    is_otherwise: true,
                    ..Outcome::new(line, true, format!("not drawn: {why}"))
                };
            }
        };
        if self.tools.took_no_line() >= TRIES {
            return self.refused(line, GIVES_UP);
        }
        let before = self.painting_of(size).await;
        let mut painting = before.clone();
        let canvas = painting.canvas_of(&outline);
        // Once there is a line in it, what lies beside the canvas is only left out.
        if canvas.is_none() && before.is_empty() {
            return self.refused(line, NO_CANVAS);
        }
        let drawn = painting.draw(&outline, fill.and_then(named));
        self.tools.paints(painting);
        let Some(drawn) = drawn else {
            return Outcome::quiet();
        };
        // Between two lines a window can come over the canvas, or a page is scrolled. And some programs put
        // the brush away after one.
        if let Some(act) = self.drew
            && !self.sees(act, |now| before.takes(&drawn, now)).await
        {
            if before.has_just_begun() {
                self.tools.takes_no_line();
            }
            self.tools.paints(before);
            return self.refused(line, NOT_THERE);
        }
        // The first line of a picture shows whether that is a canvas.
        let outcome = match canvas.filter(|_| before.is_empty()) {
            Some(canvas) => self.tries(line, &drawn, canvas).await,
            None => self.act_as(line, Some(&along(&drawn))).await,
        };
        if !outcome.went_well {
            self.tools.takes_the_painting();
            if !before.is_empty() {
                self.tools.paints(before);
            }
            return outcome;
        }
        (self.drew, self.took_a_tool) = (self.acted, false);
        Outcome {
            told: String::new(),
            ..outcome
        }
    }

    /// A touch where a line begins, and all of them once that has left a dot. What is there may be a
    /// window, a card or a day of a calendar: a drag moves it, or makes something of it, and draws nothing.
    async fn tries(&mut self, line: &str, drawn: &Outline, canvas: Area) -> Outcome {
        let Some(was) = self.eyes.picture().await else {
            return self.refused(line, self.eyes.why_not());
        };
        let Some(trial) = Trial::of(drawn, canvas, &was.picture) else {
            return self.refused(line, NO_CANVAS);
        };
        let touch = Outline(vec![trial.touch.clone()]);
        let outcome = self.act_as(line, Some(&along(&touch))).await;
        if !outcome.went_well {
            return outcome;
        }
        // The pointer is in the pictures, and would lie on it.
        let (x, y) = trial.aside();
        let outcome = self.act_as(line, Some(&format!("move {x} {y}"))).await;
        let Some(act) = self.acted.filter(|_| outcome.went_well) else {
            return outcome;
        };
        let shows = |now: &Picture| trial.shows(&was.picture, now);
        let now = self.eyes.picture_after(act, SHOWS_WITHIN, shows).await;
        if !now.is_some_and(|now| shows(&now.picture)) {
            self.tools.takes_no_line();
            return self.refused(line, NO_LINE);
        }
        self.tools.takes_lines(canvas, (was.picture.width, was.picture.height));
        self.act_as(line, Some(&along(drawn))).await
    }

    /// Whether the screen is so by now, or in time after `act`.
    async fn sees(&self, act: Act, is_so: impl Fn(&Picture) -> bool) -> bool {
        if self.eyes.picture().await.is_some_and(|now| is_so(&now.picture)) {
            return true;
        }
        let now = self.eyes.picture_after(act, SHOWS_IN_THE_END, &is_so).await;
        now.is_some_and(|now| is_so(&now.picture))
    }

    /// What is painted so far, if it is still there, or an empty canvas.
    async fn painting_of(&self, size: (usize, usize)) -> Painting {
        let Some(painting) = self.tools.takes_the_painting() else {
            return self.canvas(size).await;
        };
        // Between two lines of a reply that is seen when it is known where the next one goes.
        if self.drew.is_some() {
            return painting;
        }
        let now = self.eyes.picture().await;
        let is_there = now.is_some_and(|now| painting.is_on(&now.picture));
        if is_there { painting } else { self.canvas(size).await }
    }

    /// Nothing is on it yet but the tools of the program.
    async fn canvas(&self, (width, height): (usize, usize)) -> Painting {
        let (now, elements) = join(self.eyes.picture(), self.tools.elements()).await;
        let screen = now.map(|now| now.picture);
        let mut painting = match screen.filter(|it| (it.width, it.height) == (width, height)) {
            Some(screen) => Painting::on(screen),
            None => Painting::new(width, height),
        };
        if let Some(canvas) = self.tools.last_canvas((width, height)) {
            painting.was_drawn_on(canvas);
        }
        let elements = elements.unwrap_or_default();
        let is_tool = |it: &&Element| BUTTON.contains(&&*it.role) && it.area.w <= TOOL && it.area.h <= TOOL;
        elements
            .iter()
            .filter(is_tool)
            .for_each(|tool| painting.keeps_off(tool.area));
        painting
    }

    /// Gives every shape its color.
    async fn pours(&mut self, line: &str) -> Outcome {
        // No tool was taken after the last stroke, so there is none that fills.
        if self.drew.is_some() && !self.took_a_tool {
            return self.has_no_colors(line);
        }
        let Some(painting) = self.tools.takes_the_painting() else {
            return self.refused(line, NOTHING_DRAWN);
        };
        // The last stroke is in the picture. The tool that was taken since needs none.
        if let Some(act) = self.drew {
            self.tools.note(Note::Looked(self.eyes.settled(act).await));
        }
        let Some(now) = self.eyes.picture().await else {
            self.tools.paints(painting);
            return self.refused(line, self.eyes.why_not());
        };
        let screen = now.picture.clone();
        let work = off_thread(move || {
            let pours = painting.is_on(&screen).then(|| painting.pours(&screen));
            (painting, pours, Palette::seen(&screen))
        });
        let ((painting, pours, seen), elements) = join(work, self.tools.elements()).await;
        // Where a program names its colors, that is surer than looking for squares.
        let told = elements.and_then(|elements| Palette::told(&elements, &now.picture));
        let palette = told.or(seen);
        let outcome = match (pours, palette) {
            (None, _) => self.refused(line, NOT_THERE),
            (_, None) => self.has_no_colors(line),
            (Some(pours), Some(palette)) => {
                let ink = painting.ink_of(&now.picture, &palette);
                let ink = ink.expect("its lines are there");
                let is_ink = |lines| looks_like(lines, ink.color);
                let pouring = Pouring {
                    line,
                    painting: &painting,
                    // A palette that does not have the color of the lines was not what they were drawn with.
                    taken: painting.ink_in(&now.picture).is_some_and(is_ink).then_some(ink.at),
                    now,
                };
                self.colors(pouring, &palette, &pours, ink).await
            }
        };
        self.tools.paints(painting);
        outcome
    }

    fn has_no_colors(&self, line: &str) -> Outcome {
        self.tools.says_that_there_are_no_colors();
        Outcome::new(line, true, NO_COLORS)
    }

    /// `ink`: the color that the lines have. It is there first, and last again for what is drawn next.
    async fn colors(&mut self, mut pouring: Pouring<'_>, palette: &Palette, pours: &[Pour], ink: Swatch) -> Outcome {
        let line = pouring.line;
        let mut fills = by_swatch(palette, pours, &pouring.now.picture);
        fills.sort_by_key(|fill| fill.swatch != ink);
        let (mut places, mut bare) = (0, 0);
        for (n, fill) in fills.iter().enumerate() {
            let then = fills.get(n + 1).map_or(ink, |next| next.swatch);
            match self.fills(&mut pouring, fill, then).await {
                Ok(left_out) => bare += left_out,
                // It is in another window than the canvas, so it was no palette.
                Err(outcome) if n == 0 && outcome.told.contains(NotDone::OffTargetWindow.as_str()) => {
                    return self.has_no_colors(line);
                }
                Err(outcome) => return outcome,
            }
            places += fill.at.len();
        }
        let how = match bare {
            0 => format!("{places} places in {} colors", fills.len()),
            _ => format!("{places} places, and {bare} left without a color: it ran out of there"),
        };
        Outcome {
            came: Some(Ok(())),
            ..Outcome::new(line, true, how)
        }
    }

    /// One color, in all of its places. What runs over the ground is taken back, and then each of them is tried once more
    /// alone. The answer is how many of them stay without it, and the error why no other color is poured.
    async fn fills(&mut self, pouring: &mut Pouring<'_>, fill: &Fill, then: Swatch) -> Result<usize, Outcome> {
        let after = self.fill(pouring, fill.swatch, &fill.at, then).await?;
        let painting = pouring.painting;
        let is_filled = |at: &Spot| painting.is_filled(&after.picture, *at, fill.swatch.color);
        let ran_over = painting.ran_over(&pouring.now.picture, &after.picture);
        if !ran_over && fill.at.iter().any(is_filled) {
            pouring.now = after;
            return Ok(0);
        }
        self.takes_back(pouring, &fill.at, after).await?;
        if !ran_over {
            return Err(self.refused(pouring.line, NO_BUCKET));
        }
        if fill.at.len() == 1 {
            return Ok(1);
        }
        let mut left_out = 0;
        for at in &fill.at {
            sleep(APART).await;
            let after = self.fill(pouring, fill.swatch, &[*at], then).await?;
            if painting.ran_over(&pouring.now.picture, &after.picture) {
                self.takes_back(pouring, &[*at], after).await?;
                left_out += 1;
            } else {
                pouring.now = after;
            }
        }
        Ok(left_out)
    }

    /// The color is taken and poured, and then the next one is taken: so the pointer lies on nothing that was filled. The
    /// answer is what the screen shows by then.
    async fn fill(
        &mut self,
        pouring: &mut Pouring<'_>,
        swatch: Swatch,
        places: &[Spot],
        then: Swatch,
    ) -> Result<Colors, Outcome> {
        let is_new = pouring.taken != Some(swatch.at);
        if !self.is_as_it_was(pouring, is_new.then_some(swatch), places).await {
            return Err(self.refused(pouring.line, NOT_THERE));
        }
        let dot = |swatch: Swatch| Stroke::dot((swatch.at.0 as f64, swatch.at.1 as f64));
        let first = is_new.then(|| dot(swatch));
        let dots = first.into_iter().chain(places.iter().copied().map(Stroke::dot));
        let dots = Outline(dots.chain([dot(then)]).collect());
        let outcome = self.act_as(pouring.line, Some(&along(&dots))).await;
        let Some(act) = self.acted.filter(|_| outcome.went_well) else {
            return Err(outcome);
        };
        pouring.taken = Some(then.at);
        let last = places.last().copied().unwrap_or_default();
        let is_there = |now: &Picture| pouring.painting.is_filled(now, last, swatch.color);
        let now = self.eyes.picture_after(act, FILLS_WITHIN, is_there).await;
        now.ok_or_else(|| self.refused(pouring.line, self.eyes.why_not()))
    }

    /// Whether all that is pressed next looks as when it was worked out.
    async fn is_as_it_was(&self, pouring: &Pouring<'_>, swatch: Option<Swatch>, places: &[Spot]) -> bool {
        let Some(newest) = self.eyes.look() else {
            return false;
        };
        if pouring.now.is(&newest) {
            return true;
        }
        let Some(newest) = self.eyes.picture().await else {
            return false;
        };
        let is_still = |swatch: Swatch| {
            let at = (swatch.at.0 as f64, swatch.at.1 as f64);
            is_colored(&newest.picture, at, swatch.color)
        };
        let Pouring { painting, now, .. } = pouring;
        painting.is_on(&newest.picture)
            && painting.is_back(&now.picture, &newest.picture, places)
            && swatch.is_none_or(is_still)
    }

    /// Until these places and what is around the picture are as they were before. Each of them was one step,
    /// or none: then the last step is a line of the picture, and `now` shows that they are.
    async fn takes_back(&mut self, pouring: &mut Pouring<'_>, places: &[Spot], mut now: Colors) -> Result<(), Outcome> {
        let mut steps = places.iter();
        while !pouring.painting.is_back(&pouring.now.picture, &now.picture, places) {
            if steps.next().is_none() {
                return Err(self.refused(pouring.line, RAN_OUT));
            }
            let outcome = self.act_as(pouring.line, Some(UNDO)).await;
            let Some(act) = self.acted.filter(|_| outcome.went_well) else {
                return Err(outcome);
            };
            self.eyes.settled(act).await;
            let Some(after) = self.eyes.picture().await else {
                return Err(self.refused(pouring.line, self.eyes.why_not()));
            };
            now = after;
        }
        pouring.now = now;
        Ok(())
    }
}

/// Each color of the palette with all that it is for. What has that color already gets none.
fn by_swatch(palette: &Palette, pours: &[Pour], now: &Picture) -> Vec<Fill> {
    let mut fills: Vec<Fill> = vec![];
    for pour in pours {
        let swatch = palette.nearest(pour.color);
        let is_new = |at: &&Spot| !is_colored(now, **at, swatch.color);
        let at = pour.at.iter().filter(is_new).copied();
        match fills.iter_mut().find(|fill| fill.swatch == swatch) {
            Some(fill) => fill.at.extend(at),
            None => fills.push(Fill {
                swatch,
                at: at.collect(),
            }),
        }
    }
    fills.retain(|fill| !fill.at.is_empty());
    fills
}

/// The line that draws it.
fn along(outline: &Outline) -> String {
    format!("drag {}", quote(&outline.to_string()))
}
