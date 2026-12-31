//! A picture in the paint program in front. The model writes its shapes with their colors, what is in front first. What
//! of them is seen, where a bucket is poured and which color of the palette it takes is worked out here.

#[cfg(test)]
mod tests;

use std::sync::Arc;
use std::time::Duration;

use dardo_kernel::job::off_thread;
use dardo_lines::outline::{Outline, Spot, Stroke, distance};
use dardo_lines::{Area, Element, Point, Scale, quote};
use dardo_painting::{Came, Color, Painting, Palette, Pour, Swatch, Trial, is_colored, looks_like, named};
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
/// And in a program that is slow, something is seen of it by then.
const FILLS_IN_THE_END: Duration = Duration::from_secs(3);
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
/// So often all shapes are looked at: what has no color yet gets it the second time.
const LOOKS: usize = 2;
/// Two places in a shape that are no farther apart are the same, in pixels.
const SAME_PLACE: f64 = 4.0;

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
    painting: Arc<Painting>,
    palette: Arc<Palette>,
    /// The screen when a color was seen to fill for the last time, or before all of them.
    now: Colors,
    /// The color that the program has, and its place in the palette. `None`: nobody knows it.
    had: Color,
    taken: Option<Point>,
    /// One was seen to fill. Until then it may be a brush.
    is_bucket: bool,
    /// What was poured until then and is too small to tell.
    unsure: Vec<Spot>,
    /// So many colors came to nothing until then.
    in_vain: usize,
    /// A color ran out of there, so none is left in it.
    leaking: Vec<Spot>,
}

impl Pouring<'_> {
    /// Shapes that have no color yet, worked out beside all else.
    async fn bare(&self) -> Vec<Pour> {
        let (painting, palette) = (self.painting.clone(), self.palette.clone());
        let now = self.now.picture.clone();
        off_thread(move || painting.pours(&now, |color| palette.nearest(color).color)).await
    }

    /// Each color of the palette with all that it is for. Where one ran out there comes none.
    fn fills(&self, pours: &[Pour]) -> Vec<Fill> {
        let mut fills: Vec<Fill> = vec![];
        let is_tight = |at: &&Spot| self.leaking.iter().all(|leak| distance(*leak, **at) > SAME_PLACE);
        for pour in pours {
            let swatch = self.palette.nearest(pour.color);
            let at = pour.at.iter().filter(is_tight).copied();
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
        let Some(now) = now.filter(|now| shows(&now.picture)) else {
            self.tools.takes_no_line();
            return self.refused(line, NO_LINE);
        };
        if let Some(mut painting) = self.tools.takes_the_painting() {
            painting.sees_behind_the_pointer(&trial, &now.picture);
            self.tools.paints(painting);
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
            let is_there = painting.is_on(&screen);
            (Arc::new(painting), is_there, Palette::seen(&screen))
        });
        let ((painting, is_there, seen), elements) = join(work, self.tools.elements()).await;
        // Where a program names its colors, that is surer than looking for squares.
        let told = elements.and_then(|elements| Palette::told(&elements, &now.picture));
        let palette = told.or(seen);
        let outcome = match palette {
            _ if !is_there => self.refused(line, NOT_THERE),
            None => self.has_no_colors(line),
            Some(palette) => {
                let ink = painting.ink_of(&now.picture, &palette);
                let ink = ink.expect("its lines are there");
                let is_ink = |lines| looks_like(lines, ink.color);
                let pouring = Pouring {
                    line,
                    // A palette that does not have the color of the lines was not what they were drawn with.
                    taken: painting.ink_in(&now.picture).is_some_and(is_ink).then_some(ink.at),
                    had: ink.color,
                    painting: painting.clone(),
                    palette: Arc::new(palette),
                    now,
                    is_bucket: false,
                    unsure: vec![],
                    in_vain: 0,
                    leaking: vec![],
                };
                self.colors(pouring, ink).await
            }
        };
        self.tools.paints(Arc::unwrap_or_clone(painting));
        outcome
    }

    fn has_no_colors(&self, line: &str) -> Outcome {
        self.tools.says_that_there_are_no_colors();
        Outcome::new(line, true, NO_COLORS)
    }

    /// `ink`: the color that the lines have. It is there first, and last again for what is drawn next.
    async fn colors(&mut self, mut pouring: Pouring<'_>, ink: Swatch) -> Outcome {
        let line = pouring.line;
        let count = |pours: &[Pour]| pours.iter().map(|pour| pour.at.len()).sum::<usize>();
        let mut pours = pouring.bare().await;
        let (places, colors) = (count(&pours), pouring.fills(&pours).len());
        let mut bare = 0;
        for look in 0..LOOKS {
            let mut fills = pouring.fills(&pours);
            fills.sort_by_key(|fill| fill.swatch != ink);
            for (n, fill) in fills.iter().enumerate() {
                let then = fills.get(n + 1).map_or(ink, |next| next.swatch);
                match self.fills(&mut pouring, fill, then).await {
                    Ok(()) => {}
                    // Most of them have their colors by then.
                    Err(None) if look > 0 => break,
                    Err(None) => return self.refused(line, NOT_THERE),
                    // It is in another window than the canvas, so it was no palette.
                    Err(Some(outcome)) if n == 0 && outcome.told.contains(NotDone::OffTargetWindow.as_str()) => {
                        return self.has_no_colors(line);
                    }
                    Err(Some(outcome)) => return outcome,
                }
            }
            // The pointer lay on the last of them a moment ago.
            if let Some(act) = self.acted {
                self.eyes.settled(act).await;
            }
            let Some(now) = self.eyes.picture().await else {
                return self.refused(line, self.eyes.why_not());
            };
            if !pouring.is_bucket {
                if pouring.in_vain > 0 {
                    return self.has_no_bucket(&pouring, &[], now).await;
                }
                break;
            }
            // The page has moved: then nobody can tell what is left.
            if !pouring.painting.is_on(&now.picture) {
                break;
            }
            pouring.now = now;
            pours = pouring.bare().await;
            bare = count(&pours);
        }
        let leaking = pouring.leaking.len();
        let how = match bare.max(leaking) {
            0 => format!("{places} places in {colors} colors"),
            bare if bare == leaking => {
                format!("{places} places, and {bare} left without a color: it ran out of there")
            }
            bare => format!("{places} places, and {bare} left without a color"),
        };
        Outcome {
            came: Some(Ok(())),
            ..Outcome::new(line, true, how)
        }
    }

    /// One color, in all of its places. What goes wrong is taken back, and then each of them is tried once more alone. The
    /// error is why no other color is poured, and `None` that what was drawn is not there any more.
    async fn fills(&mut self, pouring: &mut Pouring<'_>, fill: &Fill, then: Swatch) -> Result<(), Option<Outcome>> {
        let had = pouring.had;
        let at = self.still_bare(pouring, fill.swatch, &fill.at).await.ok_or(None)?;
        let after = self.fill(pouring, fill.swatch, &at, then).await?;
        let swatch = fill.swatch;
        let poured = Fill { swatch, at };
        let (went_wrong, after) = self.went_wrong(pouring, &poured, after).await.ok_or(None)?;
        if !went_wrong {
            return Ok(self.judges(pouring, &poured, had, after).await?);
        }
        pouring.is_bucket = true;
        self.takes_back(pouring, swatch.color, &poured.at, after).await?;
        if let [at] = poured.at[..] {
            pouring.leaking.push(at);
            return Ok(());
        }
        for one in &poured.at {
            sleep(APART).await;
            let at = self.still_bare(pouring, swatch, &[*one]).await.ok_or(None)?;
            let after = self.fill(pouring, swatch, &at, then).await?;
            let alone = Fill { swatch, at };
            let (went_wrong, after) = self.went_wrong(pouring, &alone, after).await.ok_or(None)?;
            if went_wrong {
                self.takes_back(pouring, swatch.color, &alone.at, after).await?;
                pouring.leaking.push(*one);
            } else {
                pouring.now = after;
            }
        }
        Ok(())
    }

    /// Whether a color went where it should not, and the picture that shows it. `None`: what was drawn is not there.
    /// Two places can be one shape for the program, and then all have their color before the last of them is poured on.
    /// So what is fine is looked at once more when the screen holds still.
    async fn went_wrong(&self, pouring: &Pouring<'_>, poured: &Fill, after: Colors) -> Option<(bool, Colors)> {
        let went_wrong = |after: &Colors| {
            let both = [&pouring.now.picture, &after.picture];
            pouring.painting.went_wrong(both, poured.swatch.color)
        };
        let is_wrong = went_wrong(&after)?;
        if is_wrong || poured.at.len() < 2 {
            return Some((is_wrong, after));
        }
        self.eyes.holds_still().await;
        let still = self.eyes.picture().await;
        // Then the page may have moved: that says nothing of the color.
        let still = still.and_then(|still| Some((went_wrong(&still)?, still)));
        Some(still.unwrap_or((false, after)))
    }

    /// What came of a color that did not run over. One that is not seen to fill is only left out, once another one was.
    async fn judges(
        &mut self,
        pouring: &mut Pouring<'_>,
        fill: &Fill,
        had: Color,
        after: Colors,
    ) -> Result<(), Outcome> {
        let painting = &pouring.painting;
        let both = [&pouring.now.picture, &after.picture];
        let came = |at: &Spot| painting.came(both, *at, fill.swatch.color, had);
        let sure = fill.at.iter().filter(|at| painting.can_tell(**at));
        let came: Vec<Came> = sure.map(came).collect();
        if came.contains(&Came::Filled) {
            pouring.is_bucket = true;
            pouring.now = after;
        } else if came.is_empty() {
            pouring.unsure.extend(&fill.at);
        } else if pouring.is_bucket || came.contains(&Came::Wrong) {
            pouring.is_bucket = true;
            self.takes_back(pouring, fill.swatch.color, &fill.at, after).await?;
        } else {
            pouring.in_vain += 1;
            if came.contains(&Came::Dotted) || pouring.in_vain == TRIES {
                return Err(self.has_no_bucket(pouring, &fill.at, after).await);
            }
        }
        Ok(())
    }

    /// All that was poured so far are the dots of a brush, or nothing.
    async fn has_no_bucket(&mut self, pouring: &Pouring<'_>, places: &[Spot], now: Colors) -> Outcome {
        let places = [&pouring.unsure, places].concat();
        match self.takes_back(pouring, pouring.had, &places, now).await {
            Ok(()) => self.refused(pouring.line, NO_BUCKET),
            Err(outcome) => outcome,
        }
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
        let is_new = pouring.taken != Some(swatch.at) && !places.is_empty();
        let dot = |swatch: Swatch| Stroke::dot((swatch.at.0 as f64, swatch.at.1 as f64));
        let first = is_new.then(|| dot(swatch));
        let dots = first.into_iter().chain(places.iter().copied().map(Stroke::dot));
        let dots = Outline(dots.chain([dot(then)]).collect());
        let outcome = self.act_as(pouring.line, Some(&along(&dots))).await;
        let Some(act) = self.acted.filter(|_| outcome.went_well) else {
            return Err(outcome);
        };
        let had = std::mem::replace(&mut pouring.had, then.color);
        pouring.taken = Some(then.at);
        let came = |now: &Picture, at: &Spot| {
            let both = [&pouring.now.picture, now];
            pouring.painting.came(both, *at, swatch.color, had)
        };
        let is_done = |came: Came| matches!(came, Came::Filled | Came::Wrong);
        let is_poured = |now: &Picture| places.iter().all(|at| is_done(came(now, at)));
        let shows = |now: &Picture| places.iter().any(|at| came(now, at) != Came::Nothing);
        let mut now = self.eyes.picture_after(act, FILLS_WITHIN, is_poured).await;
        if !places.is_empty() && now.as_ref().is_some_and(|now| !shows(&now.picture)) {
            now = self.eyes.picture_after(act, FILLS_IN_THE_END, shows).await;
        }
        now.ok_or_else(|| self.refused(pouring.line, self.eyes.why_not()))
    }

    /// Those of the places that no color has reached meanwhile. `None`: what was drawn or this color is not where it was.
    async fn still_bare(&self, pouring: &Pouring<'_>, swatch: Swatch, places: &[Spot]) -> Option<Vec<Spot>> {
        let Pouring { painting, now, .. } = pouring;
        if now.is(&self.eyes.look()?) {
            return Some(painting.free(&now.picture, places));
        }
        let newest = self.eyes.picture().await?;
        let at = (swatch.at.0 as f64, swatch.at.1 as f64);
        let is_there = pouring.taken == Some(swatch.at)
            || is_colored(&newest.picture, at, swatch.color)
            || painting.is_back(&now.picture, &newest.picture, &[at]);
        let is_still = painting.is_on(&newest.picture) && !painting.ran_over(&now.picture, &newest.picture);
        (is_there && is_still).then(|| painting.free(&newest.picture, places))
    }

    /// Until these places and what is around the picture are as they were before. Each of them was one step, or none: then
    /// the last step is a line of the picture, and `now` shows that they are. A program can also take back several at
    /// once: when the picture is gone, the next step is of whoever drew before.
    async fn takes_back(
        &mut self,
        pouring: &Pouring<'_>,
        color: Color,
        places: &[Spot],
        mut now: Colors,
    ) -> Result<(), Outcome> {
        let mut steps = places.iter();
        loop {
            let both = [&pouring.now.picture, &now.picture];
            if pouring.painting.is_back(both[0], both[1], places) {
                return Ok(());
            }
            let is_there = pouring.painting.went_wrong(both, color).is_some();
            if !is_there || steps.next().is_none() {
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
    }
}

/// The line that draws it.
fn along(outline: &Outline) -> String {
    format!("drag {}", quote(&outline.to_string()))
}
