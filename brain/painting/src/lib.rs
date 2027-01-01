//! A picture that is painted in the program in front. A model writes its shapes, what is in front first. Which of their
//! lines are seen, where a bucket is poured and with which color of the palette is worked out here: a model gets that
//! wrong, or thinks about it for many seconds.

mod bucket;
mod canvas;
mod colors;
mod mask;
mod owners;
mod palette;
mod trial;

use std::collections::HashSet;

use dardo_lines::outline::{Mark, Outline, Spot, Stroke, distance, pixel};
use dardo_lines::{Area, Point};
use dardo_picture::Picture;

pub use bucket::Came;
pub use canvas::plain_areas;
pub use colors::{Color, difference, named};
pub use palette::{Palette, Swatch};
pub use trial::Trial;

use canvas::Canvas;
use mask::{Mask, Part, Shape};
use owners::owners;

/// As wide as a brush draws, in pixels of the picture, and a little more.
const INK: f64 = 5.0;
/// A shape that lies this much on what is there is painted on it. Any other goes on behind it.
const ON_IT: f64 = 0.7;
/// But for one that is nearly as large as what it lies on, and looks out from under it: that is a shadow.
const SHADOW: f64 = 0.7;
const ALL_OF_IT: f64 = 0.97;
/// A stroke keeps so far off a tool.
const AROUND: i64 = 2;
/// So far a line goes on under what hides the rest of it, in pixels. A thin pen would leave a gap there, and a color would
/// run out.
const UNDER: usize = 2;
/// And of what is seen, this is the least that is a line.
const SHORTEST: usize = 2;
/// The least that gets color: so many pixels, and so far from a line.
const LEAST: usize = 9;
const DEEPEST: u32 = 2;
/// Two colors that differ by less look the same in a compressed picture.
const VISIBLE: f64 = 60.0;
/// So many places of the ground are looked at, and when a fifth of them has another color by now a bucket ran over.
const GROUND: usize = 32;
const RAN_OVER: usize = 5;
/// When so many places of the lines have the color that was poured, it went on a line.
const TURNED: usize = 12;
/// Of its lines, all but one in so many have to be seen where they were drawn.
const THERE: usize = 4;
/// The pointer, or the shape of a brush under it, hides nothing that is so far from it.
const POINTER: f64 = 28.0;
/// A line is drawn no farther than this from where it should be: some programs make it smooth.
const SMOOTH: i64 = 2;
/// Nor does it reach as far as this, however wide a brush is.
const BESIDE: f64 = 9.0;
/// So many places of a line are looked at.
const PLACES: usize = 60;

/// What is painted so far, on a screenshot of one size.
#[derive(Debug, Clone)]
pub struct Painting {
    /// Shapes that hide what comes after them.
    taken: Mask,
    /// No stroke goes there.
    off: Mask,
    /// Where the canvas is. `None`: nobody knows.
    canvas: Option<Canvas>,
    /// And where it was when another picture was painted on it: by now it is no plain area any more.
    known: Option<Area>,
    /// The empty sheet that the first line is on, and so all of it.
    sheet: Option<Area>,
    ink: Mask,
    /// Where the middle of its lines is.
    middles: Vec<Point>,
    /// From this one on it is that of the last ones.
    last: usize,
    /// Which of the shapes is seen at each pixel, by its number, from 1 on. 0: none that gets a color.
    seen: Vec<u16>,
    colors: Vec<Color>,
}

/// A stroke that closes.
struct Closed {
    inside: Shape,
    /// It is painted on what was there. Any other goes on behind that.
    is_on_it: bool,
}

/// One color of the palette and where it goes, the largest part first.
#[derive(Debug, Clone, PartialEq)]
pub struct Pour {
    pub color: Color,
    pub at: Vec<Spot>,
}

impl Painting {
    pub fn new(width: usize, height: usize) -> Painting {
        Painting {
            taken: Mask::empty(width, height),
            off: Mask::empty(width, height),
            canvas: None,
            known: None,
            sheet: None,
            ink: Mask::empty(width, height),
            middles: vec![],
            last: 0,
            seen: vec![0; width * height],
            colors: vec![],
        }
    }

    /// On what this shows.
    pub fn on(screen: Picture) -> Painting {
        Painting {
            canvas: Some(Canvas::new(screen.clone())),
            ..Painting::new(screen.width, screen.height)
        }
    }

    /// What lies on the canvas, as a bar of tools: a stroke that began there would press it.
    pub fn keeps_off(&mut self, area: Area) {
        for y in area.y - AROUND..area.y + area.h + AROUND {
            for x in area.x - AROUND..area.x + area.w + AROUND {
                if let Some(pixel) = self.off.pixel_at(x as f64, y as f64) {
                    self.off.set(pixel, true);
                }
            }
        }
    }

    pub fn is_empty(&self) -> bool {
        self.ink.is_empty()
    }

    /// `now`: the dot of this trial is there, and no line yet. The pointer lay on the canvas when the picture began, and is
    /// aside by now. Else a line that goes there later looks as if nothing had changed, and bare paper as if something had.
    pub fn sees_behind_the_pointer(&mut self, trial: &Trial, now: &Picture) {
        if self.fits(now)
            && let Some(canvas) = &mut self.canvas
        {
            canvas.uncovers(trial.rest(), now);
        }
    }

    /// The canvas that all of the outline is drawn on. `None`: none that anybody sees is there.
    pub fn canvas_of(&mut self, outline: &Outline) -> Option<Area> {
        let marks: Vec<Mark> = outline.0.iter().flat_map(|stroke| stroke.marks(1.0)).collect();
        self.canvas_under(&marks)?
    }

    /// A line was seen on this canvas, before this picture began.
    pub fn was_drawn_on(&mut self, canvas: Area) {
        self.known = Some(canvas);
    }

    /// `None`: this is no picture of a screen, and nobody has looked.
    fn canvas_under(&mut self, marks: &[Mark]) -> Option<Option<Area>> {
        let known = self.known_under(marks.iter().map(|mark| pixel(mark.at)));
        let canvas = self.canvas.as_mut()?;
        if known.is_none() && self.middles.is_empty() {
            self.sheet = canvas.sheet_under(marks);
        }
        Some(known.or(self.sheet).or_else(|| canvas.under(marks)))
    }

    /// Where another picture was painted, if most of these places are there.
    fn known_under(&self, places: impl ExactSizeIterator<Item = Point> + Clone) -> Option<Area> {
        let inside = |area: &Area| places.clone().filter(|at| area.contains(*at)).count();
        self.known.filter(|area| 2 * inside(area) > places.len())
    }

    /// What a pen draws of it. With a color each of its strokes is a shape, closed or not. `None`: all of it is hidden.
    pub fn draw(&mut self, outline: &Outline, color: Option<Color>) -> Option<Outline> {
        let (before, seen) = (self.taken.clone(), self.seen.clone());
        let strokes = outline.0.iter().cloned();
        let strokes: Vec<Stroke> = match color {
            Some(_) => strokes.map(Stroke::closed).collect(),
            None => strokes.collect(),
        };
        let marks: Vec<Mark> = strokes.iter().flat_map(|stroke| stroke.marks(1.0)).collect();
        let canvas = self.canvas_under(&marks);
        // Where nothing looks like a canvas, a line would drag whatever is there.
        let is_there = |at: Point| canvas.is_none_or(|area| area.is_some_and(|area| area.contains(at)));
        let (mut drawn, mut shapes) = (vec![], vec![]);
        let first = self.middles.len();
        for stroke in &strokes {
            let (parts, shape) = self.stroke(stroke, &before, is_there);
            drawn.extend(parts);
            shapes.extend(shape);
        }
        shapes.sort_by_key(|shape| usize::MAX - shape.inside.size());
        for (n, shape) in shapes.iter().enumerate() {
            let around = shapes[..n].iter().filter(|other| other.inside.holds(&shape.inside));
            if color.is_some() && around.count() % 2 == 1 {
                // A hole, as in a letter: what was there is there.
                for pixel in shape.inside.pixels() {
                    self.seen[pixel] = seen[pixel];
                    self.taken.set(pixel, before.is_on(pixel));
                }
                continue;
            }
            self.colors.extend(color);
            let number = color.map_or(0, |_| self.colors.len() as u16);
            for pixel in shape
                .inside
                .pixels()
                .filter(|&pixel| before.is_on(pixel) == shape.is_on_it)
            {
                let is_there = is_there(before.at(pixel));
                self.seen[pixel] = if is_there { number } else { 0 };
            }
            if !shape.is_on_it {
                self.taken.add(&shape.inside);
            }
        }
        if drawn.is_empty() {
            return None;
        }
        self.last = first;
        Some(Outline(drawn))
    }

    /// Its last lines are its first ones.
    pub fn has_just_begun(&self) -> bool {
        self.last == 0
    }

    /// Whether `next` can be drawn on this screen: the last lines are seen there, and nothing has come
    /// around them or where these go since the picture began, as a window does. The pointer is still where
    /// the last ones end.
    pub fn takes(&self, next: &Outline, now: &Picture) -> bool {
        let Some(before) = self.canvas.as_ref().map(Canvas::picture) else {
            // Nobody knows what was there.
            return true;
        };
        if !self.fits(now) || self.ran_over(before, now) {
            return false;
        }
        let last = &self.middles[self.last..];
        let is_hidden = |at: &Point| last.last().is_some_and(|pointer| apart(*pointer, *at) < POINTER);
        let is_drawn = |at: &Point| has_changed_near(before, now, *at, SMOOTH);
        let seen: Vec<Point> = some_of(last).filter(|at| !is_hidden(at)).collect();
        let drawn = seen.iter().filter(|at| is_drawn(at)).count();
        let is_its_own =
            |at: &Point| self.taken.has(spot(*at)) || self.middles.iter().any(|it| apart(*it, *at) < BESIDE);
        let is_covered = |at: &Point| has_changed(before, now, *at) && !is_hidden(at) && !is_its_own(at);
        let marks: Vec<Mark> = next.0.iter().flat_map(|stroke| stroke.marks(1.0)).collect();
        let way: Vec<Point> = some_of(&marks).map(|mark| pixel(mark.at)).collect();
        let covered = way.iter().filter(|at| is_covered(at)).count();
        // Whatever a stroke begins on goes along with it.
        let mut begins = next.0.iter().map(|stroke| pixel(stroke.from));
        2 * drawn >= seen.len() && THERE * covered <= way.len() && !begins.any(|at| is_covered(&at))
    }

    /// `before`: what hides something of it, which other strokes of the same line do not.
    fn stroke(
        &mut self,
        stroke: &Stroke,
        before: &Mask,
        is_there: impl Fn(Point) -> bool,
    ) -> (Vec<Stroke>, Option<Closed>) {
        let marks = stroke.marks(1.0);
        let is_shape = stroke.is_closed() && !stroke.is_dot();
        let shape = is_shape.then(|| before.shape(marks.iter().map(|mark| mark.at)));
        let covered = match &shape {
            Some(shape) => shape.share_in(before),
            None => {
                let hidden = marks.iter().filter(|mark| before.has(mark.at)).count();
                hidden as f64 / marks.len() as f64
            }
        };
        let is_shadow = || {
            shape
                .as_ref()
                .is_some_and(|shape| covered < ALL_OF_IT && self.is_shadow(shape))
        };
        let is_on_it = covered >= ON_IT && !is_shadow();
        let is_free = |mark: &Mark| is_there(pixel(mark.at)) && !self.off.has(mark.at);
        let is_seen =
            |mark: &Mark| is_free(mark) && (covered == 0.0 || covered == 1.0 || before.has(mark.at) == is_on_it);
        let drawn = seen_parts(stroke, &marks, is_seen, is_free, is_shape);
        for part in &drawn {
            for mark in part.marks(1.0) {
                self.ink.dot(mark.at, INK / 2.0);
                self.middles.push(pixel(mark.at));
            }
        }
        (drawn, shape.map(|inside| Closed { inside, is_on_it }))
    }

    /// Whether a shape that lies on another one for the most part is about as large as that.
    fn is_shadow(&self, shape: &Shape) -> bool {
        let mut under = vec![0; self.colors.len() + 1];
        shape
            .pixels()
            .for_each(|pixel| under[usize::from(self.seen[pixel])] += 1);
        let most = (1..under.len()).max_by_key(|&number| under[number]);
        let size = |number| self.seen.iter().filter(|&&seen| usize::from(seen) == number).count();
        most.is_some_and(|number| shape.size() as f64 >= SHADOW * size(number) as f64)
    }

    /// What is without its color, in the order in which the colors came. `now`: with all of its lines on it. `looks`: how
    /// the palette has a color, and what looks like that already gets none.
    /// A bucket fills what hangs together between the lines that are there, and so all of that gets one color: of the shape
    /// that most of it is. A hand cuts corners, and then a little of each shape lies beyond its line. None goes on the ink,
    /// which would take all lines that hang together, nor where another one is: it would run back to where that came from.
    pub fn pours(&self, now: &Picture, looks: impl Fn(Color) -> Color) -> Vec<Pour> {
        if !self.fits(now) {
            return vec![];
        }
        let areas = self.taken.like(self.free_in(now)).numbers();
        let owners = owners(&areas, &self.seen);
        let looks: Vec<Color> = self.colors.iter().map(|color| looks(*color)).collect();
        let is_bare = |pixel: usize| {
            let number = self.seen[pixel];
            let is_of_it = number > 0 && owners[areas[pixel]] == number && !self.off.is_on(pixel);
            is_of_it && !looks_like(color_of(now, pixel), looks[usize::from(number) - 1])
        };
        let mut parts = self.taken.like(is_bare).parts();
        parts.retain(|part| part.size >= LEAST && part.depth >= DEEPEST);
        parts.sort_by_key(|part| usize::MAX - part.size);
        let mut pours: Vec<Pour> = vec![];
        for color in &self.colors {
            if pours.iter().all(|pour| pour.color != *color) {
                pours.push(Pour {
                    color: *color,
                    at: vec![],
                });
            }
        }
        // A line that is not there cuts nothing in two.
        let mut filled = HashSet::new();
        for Part { deepest, .. } in parts {
            let Some(pixel) = self.taken.pixel_at(deepest.0, deepest.1) else {
                continue;
            };
            let color = self.colors[usize::from(self.seen[pixel]) - 1];
            let pour = pours.iter_mut().find(|pour| pour.color == color);
            if let Some(pour) = pour.filter(|_| filled.insert(areas[pixel])) {
                pour.at.push(deepest);
            }
        }
        pours.retain(|pour| !pour.at.is_empty());
        pours
    }

    /// Those of these places that no color has reached so far.
    pub fn free(&self, now: &Picture, places: &[Spot]) -> Vec<Spot> {
        let is_free = self.free_in(now);
        let has_none = |(x, y): &Spot| self.taken.pixel_at(*x, *y).is_some_and(&is_free);
        places.iter().copied().filter(has_none).collect()
    }

    /// Whether no line and no color has reached a pixel since the picture began. Who knows only what is there by now takes
    /// the color of the ground for it.
    fn free_in<'a>(&'a self, now: &'a Picture) -> impl Fn(usize) -> bool + 'a {
        let before = self.canvas.as_ref().map(Canvas::picture);
        let ground = before.is_none().then(|| self.bare_in(now)).flatten();
        move |pixel| {
            let was = before.map(|before| color_of(before, pixel)).or(ground);
            was.is_some_and(|was| looks_like(color_of(now, pixel), was))
        }
    }

    /// Whether this is a picture of the screen that it is painted on.
    pub fn fits(&self, picture: &Picture) -> bool {
        self.taken.is_as_large(picture.width, picture.height)
    }

    /// Whether its lines are there: most of them look like their ink, and the ground does not.
    pub fn is_on(&self, now: &Picture) -> bool {
        self.shows(now, now, None)
    }

    /// The same, with the ink and the ground that it had `before`, or with this color on them.
    fn shows(&self, before: &Picture, now: &Picture, color: Option<Color>) -> bool {
        let both = self.ink_in(before).zip(self.bare_in(before));
        let Some((ink, bare)) = both.filter(|(ink, bare)| self.fits(now) && !looks_like(*ink, *bare)) else {
            return false;
        };
        let is_like = |at: Point, color: Color| {
            color_at(now, at).is_some_and(|there| difference(there, color) < difference(there, bare))
        };
        let is_under = |at: Point| color.is_some_and(|color| is_like(at, color));
        // A hand cuts a corner by a pixel.
        let is_near = |(x, y): &&Point| {
            let beside = [(0, 0), (1, 0), (-1, 0), (0, 1), (0, -1)].map(|(dx, dy)| (x + dx, y + dy));
            beside.into_iter().any(|at| is_like(at, ink) || is_under(at))
        };
        let seen = self.middles.iter().filter(is_near).count();
        let ground = self.ground();
        let bare = ground.iter().filter(|at| !is_like(**at, ink) || is_under(**at)).count();
        seen * THERE >= self.middles.len() * (THERE - 1) && bare * THERE >= ground.len() * (THERE - 1)
    }

    /// The color that its lines have there. `None`: there are none.
    pub fn ink_in(&self, now: &Picture) -> Option<Color> {
        let bare = self.bare_in(now)?;
        let mut inks: Vec<Color> = self.middles.iter().filter_map(|at| color_at(now, *at)).collect();
        // A thin line has it only here and there, and is paler in all other places.
        inks.sort_by(|a, b| difference(*b, bare).total_cmp(&difference(*a, bare)));
        inks.truncate(inks.len().div_ceil(4));
        middle(inks)
    }

    /// The one of the palette that its lines were drawn with. A thin line looks paler than its ink, and never darker.
    pub fn ink_of(&self, now: &Picture, palette: &Palette) -> Option<Swatch> {
        let (ink, bare) = self.ink_in(now).zip(self.bare_in(now))?;
        let is_no_paler = |color| difference(color, bare) + VISIBLE >= difference(ink, bare);
        palette.nearest_of(ink, is_no_paler).or(Some(palette.nearest(ink)))
    }

    fn bare_in(&self, now: &Picture) -> Option<Color> {
        middle(self.ground().into_iter().filter_map(|at| color_at(now, at)).collect())
    }

    /// Places around the picture that no shape and no line is near. The page beside its paper has another color, often a
    /// dark gray, so a place there is none, unless the picture leaves hardly any other.
    fn ground(&self) -> Vec<Point> {
        let painted = self
            .taken
            .like(|pixel| self.taken.is_on(pixel) || self.ink.is_on(pixel));
        let around: Vec<Point> = painted.around(2 * INK as u32, GROUND).into_iter().map(pixel).collect();
        let paper = self.known_under(self.middles.iter().copied()).or(self.sheet);
        let is_on_it = |at: &Point| paper.is_none_or(|paper| paper.contains(*at));
        let on_it: Vec<Point> = around.iter().copied().filter(is_on_it).collect();
        if THERE * on_it.len() >= around.len() {
            on_it
        } else {
            around
        }
    }

    /// Whether the ground has another color now than it had `before`: what was poured found a gap.
    pub fn ran_over(&self, before: &Picture, now: &Picture) -> bool {
        let ground = self.ground();
        let changed = ground.iter().filter(|at| has_changed(before, now, **at)).count();
        changed > 0 && changed * RAN_OVER >= ground.len()
    }

    /// Whether a color went where it should not: over the ground, or on a line and so on all that hang together with it.
    /// `None`: what was drawn is not there any more.
    pub fn went_wrong(&self, [before, now]: [&Picture; 2], color: Color) -> Option<bool> {
        // It may be on so many of them that they are no lines to look at. An eye still has the ink.
        if !self.is_on(now) {
            return self.shows(before, now, Some(color)).then_some(true);
        }
        let ink = self.ink_in(before).filter(|ink| !looks_like(*ink, color));
        let has = |picture, at: Point, color| color_at(picture, at).is_some_and(|there| looks_like(there, color));
        // A thin line looks like what was filled beside it, in a compressed picture.
        let bare = self.bare_in(before);
        let is_filled = |at| bare.is_some_and(|bare| has(before, at, bare) && has(now, at, color));
        let is_poured_on = |at: Point| !around(at, INK as i64).any(is_filled);
        let turned = |ink| {
            let has_turned =
                |at: &&Point| has(before, **at, ink) && has(now, **at, color) && has_changed(before, now, **at);
            let turned = self.middles.iter().filter(has_turned);
            turned.filter(|at| is_poured_on(**at)).count()
        };
        Some(self.ran_over(before, now) || ink.is_some_and(|ink| turned(ink) >= TURNED))
    }

    /// Whether these places, the lines and the ground are as they were `before`.
    pub fn is_back(&self, before: &Picture, now: &Picture, places: &[Spot]) -> bool {
        // What was poured a little beside its place has turned the lines and not the place.
        let turned = self.middles.iter().filter(|at| has_changed(before, now, **at)).count();
        let has_lines = turned < TURNED.min(self.middles.len() / THERE).max(1);
        let has_changed = |at: &Spot| has_changed_near(before, now, pixel(*at), 1);
        has_lines && !self.ran_over(before, now) && !places.iter().any(has_changed)
    }
}

/// Whether a place has this color, as well as a compressed picture shows it.
pub fn is_colored(picture: &Picture, at: Spot, color: Color) -> bool {
    mean(picture, pixel(at)).is_some_and(|there| looks_like(there, color))
}

/// Whether two colors look the same in a compressed picture.
pub fn looks_like(a: Color, b: Color) -> bool {
    difference(a, b) <= VISIBLE
}

/// Of many places these are enough.
fn some_of<T: Copy>(all: &[T]) -> impl Iterator<Item = T> {
    all.iter().copied().step_by(all.len().div_ceil(PLACES).max(1))
}

fn apart(a: Point, b: Point) -> f64 {
    distance(spot(a), spot(b))
}

fn spot((x, y): Point) -> Spot {
    (x as f64, y as f64)
}

fn has_changed(before: &Picture, now: &Picture, at: Point) -> bool {
    let both = color_at(before, at).zip(color_at(now, at));
    both.is_some_and(|(before, now)| !looks_like(before, now))
}

/// The same, or no farther than `near` from there.
fn has_changed_near(before: &Picture, now: &Picture, at: Point, near: i64) -> bool {
    around(at, near).any(|at| has_changed(before, now, at))
}

/// This place, and all that are no farther than `near` from it.
fn around((x, y): Point, near: i64) -> impl Iterator<Item = Point> {
    let row = move |dy: i64| (-near..=near).map(move |dx| (x + dx, y + dy));
    (-near..=near).flat_map(row)
}

fn color_of(picture: &Picture, pixel: usize) -> Color {
    [0, 1, 2].map(|part| picture.rgb[3 * pixel + part])
}

fn color_at(picture: &Picture, (x, y): Point) -> Option<Color> {
    let (x, y) = (usize::try_from(x).ok()?, usize::try_from(y).ok()?);
    let is_there = x < picture.width && y < picture.height;
    is_there.then(|| color_of(picture, y * picture.width + x))
}

/// Of all of them, in each of its parts.
fn middle(mut colors: Vec<Color>) -> Option<Color> {
    let middle = colors.len() / 2;
    let mut part = |part: usize| {
        colors.sort_by_key(|color| color[part]);
        colors.get(middle).map(|color| color[part])
    };
    Some([part(0)?, part(1)?, part(2)?])
}

/// Of the nine pixels around there: a compressed picture has some that are off.
fn mean(picture: &Picture, at: Point) -> Option<Color> {
    let colors = around(at, 1).map(|at| color_at(picture, at));
    let colors: Vec<Color> = colors.collect::<Option<_>>()?;
    let sum = |part: usize| colors.iter().map(|color| usize::from(color[part])).sum::<usize>();
    Some([0, 1, 2].map(|part| (sum(part) / colors.len()) as u8))
}

/// The parts of a stroke that are seen, each as a stroke of its own. `is_free`: where a pen may go.
fn seen_parts(
    stroke: &Stroke,
    marks: &[Mark],
    is_seen: impl Fn(&Mark) -> bool,
    is_free: impl Fn(&Mark) -> bool,
    is_shape: bool,
) -> Vec<Stroke> {
    let seen: Vec<bool> = marks.iter().map(is_seen).collect();
    let mut runs: Vec<(usize, usize)> = vec![];
    for (n, mark) in marks.iter().enumerate() {
        let is_near = seen[n.saturating_sub(UNDER)..marks.len().min(n + UNDER + 1)].contains(&true);
        match (is_near && is_free(mark), runs.last_mut()) {
            (true, Some((_, end))) if *end + 1 == n => *end = n,
            (true, _) => runs.push((n, n)),
            (false, _) => {}
        }
    }
    if runs == [(0, marks.len() - 1)] {
        return vec![stroke.clone()];
    }
    let part = |(start, end): (usize, usize)| stroke.part(marks[start], marks[end]);
    let is_long =
        |(start, end): &(usize, usize)| seen[*start..=*end].iter().filter(|is_seen| **is_seen).count() >= SHORTEST;
    // Of a shape that begins where it is seen, the last part goes on into the first.
    let goes_around = is_shape && runs.len() > 1 && runs[0].0 == 0 && runs[runs.len() - 1].1 == marks.len() - 1;
    let mut parts = vec![];
    if goes_around {
        let (first, last) = (runs.remove(0), runs.pop().expect("there are two"));
        parts.push(part(last).then(part(first)));
    }
    parts.extend(runs.into_iter().filter(is_long).map(part));
    parts
}

#[cfg(test)]
mod tests {
    use dardo_lines::Scale;

    use super::*;

    const YELLOW: Color = [255, 255, 0];
    const BROWN: Color = [128, 64, 0];

    fn painting() -> Painting {
        Painting::new(300, 200)
    }

    /// The canvas, with black lines wherever it was drawn.
    fn canvas(painting: &Painting) -> Picture {
        let ink = |pixel: usize| if painting.ink.is_on(pixel) { [0; 3] } else { [255; 3] };
        Picture {
            width: 300,
            height: 200,
            rgb: (0..300 * 200).flat_map(ink).collect(),
        }
    }

    fn pours(painting: &Painting) -> Vec<Pour> {
        painting.pours(&canvas(painting), |color| color)
    }

    fn draw(painting: &mut Painting, d: &str, color: Option<Color>) -> Vec<String> {
        let outline = Outline::read(d, Scale::Pixels(300, 200)).unwrap();
        let drawn = painting.draw(&outline, color).map_or(vec![], |drawn| drawn.0);
        drawn.iter().map(Stroke::to_string).collect()
    }

    const BODY: &str = "M100 50L200 50L200 100L100 100Z";

    #[test]
    fn what_comes_after_a_shape_goes_on_behind_it() {
        let mut painting = painting();
        assert_eq!(
            draw(&mut painting, BODY, Some(YELLOW)),
            ["M100 50L200 50L200 100L100 100L100 50"]
        );
        // A leg: only what hangs down from the body.
        let leg = draw(&mut painting, "M120 80L140 80L140 150L120 150Z", Some(YELLOW));
        assert_eq!(leg, ["M140 98L140 150L120 150L120 98"]);
        // One line of a tail, which begins behind it.
        assert_eq!(draw(&mut painting, "M190 70L250 70", None), ["M199 70L250 70"]);
        // Nothing is left of what is all behind.
        assert!(draw(&mut painting, "M198 60L202 60L202 62L198 62Z", None).len() < 2);
        let pours = pours(&painting);
        assert_eq!(pours.len(), 1);
        let is_in = |[left, top, right, bottom]: [f64; 4], (x, y): Spot| x > left && x < right && y > top && y < bottom;
        assert!(
            is_in([100.0, 50.0, 200.0, 100.0], pours[0].at[0]),
            "the larger one first"
        );
        assert!(is_in([120.0, 100.0, 140.0, 150.0], pours[0].at[1]));
        assert_eq!(pours[0].at.len(), 2);
    }

    /// These squares on a gray window: x, y, w, h and the color.
    fn window(squares: &[([usize; 4], Color)]) -> Painting {
        let mut screen = Picture {
            width: 300,
            height: 200,
            rgb: vec![192; 300 * 200 * 3],
        };
        for ([left, top, wide, high], color) in squares {
            for (y, x) in (*top..top + high).flat_map(|y| (*left..left + wide).map(move |x| (y, x))) {
                screen.rgb[3 * (y * 300 + x)..][..3].copy_from_slice(color);
            }
        }
        Painting::on(screen)
    }

    #[test]
    fn a_stroke_begins_and_ends_on_the_canvas() {
        // A handle stands out from it.
        let mut painting = window(&[([50, 20, 200, 160], [255; 3]), ([46, 97, 4, 6], [255; 3])]);
        let drawn = draw(&mut painting, "M30 50L200 50L200 100L30 100Z", Some(YELLOW));
        assert_eq!(drawn, ["M51 50L200 50L200 100L51 100"]);
        assert_eq!(draw(&mut painting, "M220 150L280 150", None), ["M220 150L248 150"]);
        let at = pours(&painting)[0].at[0];
        assert!((52.0..198.0).contains(&at.0) && (52.0..98.0).contains(&at.1), "{at:?}");
        // A window that is plain all over may be one.
        let line = "M5 100L295 100";
        assert_eq!(draw(&mut window(&[]), line, None), [line]);
    }

    /// White paper is a plain part of these, and as compressed as the brain gets it.
    fn paper_on(ground: Color, [left, top, wide, high]: [usize; 4]) -> Picture {
        let mut screen = Picture {
            width: 300,
            height: 200,
            rgb: ground.repeat(300 * 200),
        };
        for y in top..top + high {
            screen.rgb[3 * (y * 300 + left)..][..3 * wide].fill(255);
        }
        Picture::from_jpeg(&screen.to_jpeg(91)).unwrap()
    }

    /// Most pages are white and a very light gray by now. A head that looks over the edge of the paper is cut there, and an
    /// ear beside it is not drawn at all, however much of the page is around.
    #[test]
    fn paper_ends_where_a_light_gray_begins() {
        let grounds = [[0xf1, 0xf2, 0xf5], [0xf5, 0xf5, 0xf7], [0xf8, 0xf9, 0xfa]];
        for (ground, paper) in grounds
            .iter()
            .flat_map(|ground| [(ground, [50, 20, 200, 160]), (ground, [40, 30, 140, 130])])
        {
            let screen = paper_on(*ground, paper);
            let [left, top, wide, high] = paper.map(|side| side as i64);
            let is_it = |area: &Area| {
                let off = [
                    area.x - left,
                    area.y - top,
                    area.x + area.w - left - wide,
                    area.y + area.h - top - high,
                ];
                off.iter().all(|off| off.abs() <= 3)
            };
            let told = plain_areas(&screen);
            assert!(told.iter().any(|(area, _)| is_it(area)), "{ground:?} {told:?}");
            let mut painting = Painting::on(screen);
            let head = Outline::read("M100 25L170 25L170 110L100 110Z", Scale::Pixels(300, 200)).unwrap();
            assert!(painting.canvas_of(&head).is_some_and(|area| is_it(&area)), "{ground:?}");
            draw(&mut painting, "M100 25L170 25L170 110L100 110Z", Some(YELLOW));
            assert_eq!(draw(&mut painting, "M120 5L140 5L140 15L120 15Z", Some(BROWN)), [""; 0]);
            assert!(painting.middles.iter().all(|(_, y)| *y >= top), "{ground:?}");
        }
    }

    /// The night behind a lighthouse goes from side to side of the paper, and the page beside that is a dark gray.
    #[test]
    fn what_lies_beside_the_paper_is_no_ground_of_a_picture() {
        // The last one leaves no paper around it.
        for ([top, bottom], has_ground) in [([40, 120], true), ([26, 120], true), ([26, 174], false)] {
            let mut painting = Painting::on(paper_on([123; 3], [50, 20, 200, 160]));
            let night = format!("M56 {top}L244 {top}L244 {bottom}L56 {bottom}Z");
            draw(&mut painting, &night, Some(BROWN));
            let now = drawn(&painting, [0; 3], 0);
            assert!(painting.is_on(&now), "{night}");
            assert_eq!(painting.pours(&now, |color| color)[0].at.len(), 1, "{night}");
            let empty = painting.canvas.as_ref().unwrap().picture();
            assert!(!has_ground || !painting.is_on(empty), "{night}");
        }
    }

    /// Paper that is not the same everywhere, on a gray page.
    #[test]
    fn rough_paper_is_a_canvas_as_well() {
        let mut screen = Picture {
            width: 300,
            height: 200,
            rgb: vec![192; 300 * 200 * 3],
        };
        for (y, x) in (20..180).flat_map(|y| (50..250).map(move |x| (y, x))) {
            screen.rgb[3 * (y * 300 + x)..][..3].fill(232 + ((7 * x + 11 * y) % 24) as u8);
        }
        let told = plain_areas(&screen);
        let is_paper = |area: &Area| [area.x, area.y, area.w, area.h] == [51, 21, 198, 158];
        assert!(told.iter().any(|(area, _)| is_paper(area)), "{told:?}");
        let mut painting = Painting::on(screen);
        let line = Outline::read("M100 50L200 150", Scale::Pixels(300, 200)).unwrap();
        assert!(painting.canvas_of(&line).is_some_and(|area| is_paper(&area)));
    }

    /// A canvas in the middle of a plain page, and a button that is too small for one.
    #[test]
    fn the_largest_plain_areas_come_first() {
        let mut screen = Picture {
            width: 600,
            height: 400,
            rgb: [192; 3].repeat(600 * 400),
        };
        for ([left, top, wide, high], color) in [([200, 100, 180, 150], [255; 3]), ([20, 20, 100, 40], [0; 3])] {
            for (y, x) in (top..top + high).flat_map(|y| (left..left + wide).map(move |x| (y, x))) {
                screen.rgb[3 * (y * 600 + x)..][..3].copy_from_slice(&color);
            }
        }
        let areas = plain_areas(&screen);
        let told: Vec<([i64; 4], Color)> = areas.iter().map(|(a, color)| ([a.x, a.y, a.w, a.h], *color)).collect();
        assert_eq!(told, [([1, 1, 598, 398], [192; 3]), ([201, 101, 178, 148], [255; 3])]);
    }

    /// Words, a photo, a list: a line there would drag something.
    #[test]
    fn nothing_is_drawn_where_no_canvas_is_seen() {
        let checked = |n: usize| {
            (
                [n % 30 * 10, n / 30 * 10, 10, 10],
                [[0; 3], [255; 3]][(n % 30 + n / 30) % 2],
            )
        };
        let squares: Vec<([usize; 4], Color)> = (0..600).map(checked).collect();
        let mut painting = window(&squares);
        let outline = Outline::read("M50 50L250 50L250 150Z", Scale::Pixels(300, 200)).unwrap();
        assert_eq!(painting.canvas_of(&outline), None);
        assert_eq!(painting.draw(&outline, Some(YELLOW)), None);
        assert!(painting.is_empty());
        // Another picture was painted there, so that nothing plain is left of it.
        painting.was_drawn_on(Area {
            x: 40,
            y: 20,
            w: 220,
            h: 150,
        });
        let drawn = painting.draw(&outline, None).unwrap();
        assert_eq!(drawn.to_string(), "M50 50L250 50L250 150L50 50");
        let beside = Outline::read("M5 180L290 180", Scale::Pixels(300, 200)).unwrap();
        assert_eq!(painting.canvas_of(&beside), None);
        let mut there = window(&[([50, 20, 200, 160], [255; 3])]);
        let area = there.canvas_of(&outline).unwrap();
        assert_eq!([area.x, area.y, area.w, area.h], [51, 21, 198, 158]);
    }

    #[test]
    fn a_picture_that_was_there_is_no_edge_of_the_canvas() {
        let sky_and_grass = [
            ([50, 20, 200, 80], [128, 255, 255]),
            ([50, 100, 200, 80], [0, 128, 0]),
            ([100, 60, 60, 70], [255, 255, 0]),
        ];
        let tree = "M180 50L220 50L220 150L180 150L180 50";
        assert_eq!(draw(&mut window(&sky_and_grass), tree, Some(BROWN)), [tree]);
        // A cloud alone reaches as far as the sky.
        let cloud = draw(&mut window(&sky_and_grass), "M40 30L90 30L90 50L40 50Z", Some(YELLOW));
        assert_eq!(cloud, ["M51 30L90 30L90 50L51 50"]);
    }

    #[test]
    fn a_stroke_keeps_off_a_tool_on_the_canvas() {
        let mut painting = painting();
        painting.keeps_off(Area {
            x: 140,
            y: 40,
            w: 20,
            h: 20,
        });
        painting.keeps_off(Area {
            x: -5,
            y: 190,
            w: 900,
            h: 900,
        });
        let drawn = draw(&mut painting, "M100 50L200 50L200 195", None);
        assert_eq!(drawn, ["M100 50L137 50", "M162 50L200 50L200 187"]);
        assert!(
            painting
                .draw(&Outline::read("M10 195L90 195", Scale::Pixels(300, 200)).unwrap(), None)
                .is_none()
        );
    }

    #[test]
    fn what_lies_on_a_shape_is_painted_on_it() {
        let mut painting = painting();
        draw(&mut painting, BODY, Some(YELLOW));
        let patch = "M110 60L130 60L130 80L110 80L110 60";
        assert_eq!(draw(&mut painting, patch, Some(BROWN)), [patch]);
        // One that looks over the edge ends there.
        let over = draw(&mut painting, "M150 42L170 42L170 72L150 72Z", Some(BROWN));
        assert_eq!(over, ["M170 48L170 72L150 72L150 48"]);
        // An eye without a color stays as the canvas is.
        draw(&mut painting, "M180 60L195 60L195 75L180 75Z", None);
        let pours = pours(&painting);
        assert_eq!(
            pours.iter().map(|pour| (pour.color, pour.at.len())).collect::<Vec<_>>(),
            [(YELLOW, 1), (BROWN, 2)]
        );
        for (x, y) in pours.iter().flat_map(|pour| &pour.at) {
            assert!(!(178.0..197.0).contains(x) || !(58.0..77.0).contains(y), "{x} {y}");
        }
    }

    #[test]
    fn a_shadow_lies_behind_what_throws_it() {
        let mut painting = painting();
        draw(&mut painting, BODY, Some(YELLOW));
        let shadow = draw(&mut painting, "M108 56L208 56L208 106L108 106Z", Some(BROWN));
        assert_eq!(shadow, ["M199 56L208 56L208 106L108 106L108 98"]);
        // A frame in it lies on it, as large as it is.
        let frame = "M104 54L196 54L196 96L104 96L104 54";
        assert_eq!(draw(&mut painting, frame, Some(BROWN)), [frame]);
    }

    #[test]
    fn a_shape_that_begins_behind_another_one_stays_whole_where_it_is_seen() {
        let mut painting = painting();
        draw(&mut painting, BODY, Some(YELLOW));
        // It begins in the middle of what is seen of it.
        let below = draw(&mut painting, "M160 130L130 130L130 90L190 90L190 130Z", Some(BROWN));
        assert_eq!(below, ["M190 98L190 130L160 130L130 130L130 98"]);
    }

    #[test]
    fn shapes_of_one_line_do_not_hide_each_other() {
        let mut painting = painting();
        let two = "M20 20L60 20L60 60L20 60L20 20M40 40L80 40L80 80L40 80L40 40";
        assert_eq!(draw(&mut painting, two, Some(BROWN)).len(), 2);
        // Where they cross, each part gets its color.
        assert_eq!(pours(&painting)[0].at.len(), 3);
    }

    #[test]
    fn what_lies_inside_of_another_shape_of_its_line_is_a_hole() {
        let hole = "M130 80L170 80L170 120L130 120Z";
        let around = "M100 50L200 50L200 150L100 150Z";
        for letter in [[around, hole], [hole, around]] {
            let mut painting = painting();
            assert_eq!(draw(&mut painting, &letter.concat(), Some(YELLOW)).len(), 2);
            // What is behind it is seen through it.
            assert!(!draw(&mut painting, "M140 100L260 100L260 110L140 110Z", Some(BROWN)).is_empty());
            let pours = pours(&painting);
            let is_in_the_hole = |(x, y): &Spot| (130.0..170.0).contains(x) && (80.0..120.0).contains(y);
            assert!(!pours[0].at.iter().any(is_in_the_hole), "{pours:?}");
            assert_eq!(
                pours[1].at.iter().filter(|at| is_in_the_hole(at)).count(),
                1,
                "{pours:?}"
            );
        }
    }

    #[test]
    fn what_is_too_small_for_a_bucket_gets_none() {
        let mut painting = painting();
        assert!(painting.is_empty());
        draw(&mut painting, "M50 50L55 50L55 55L50 55Z", Some(BROWN));
        assert!(!painting.is_empty());
        assert_eq!(pours(&painting), []);
        // Nobody can say what is on another screen.
        assert_eq!(painting.pours(&Picture::black(10, 10), |color| color), []);
    }

    #[test]
    fn no_color_goes_on_a_line_that_is_there() {
        let mut painting = painting();
        draw(&mut painting, BODY, Some(YELLOW));
        let mut now = canvas(&painting);
        assert_eq!(painting.ink_in(&now), Some([0; 3]));
        // A brush that is much wider, in another color, and a line of before in the middle of it.
        let thick = |x: usize, y: usize| {
            let is_edge = [100, 200].iter().any(|edge| x.abs_diff(*edge) < 12) && (38..112).contains(&y);
            let is_top = [50, 100].iter().any(|edge| y.abs_diff(*edge) < 12) && (88..212).contains(&x);
            is_edge || is_top || x.abs_diff(150) < 3
        };
        for y in 0..200 {
            for x in 0..300 {
                if thick(x, y) {
                    now.rgb[3 * (y * 300 + x)..][..3].copy_from_slice(&[200, 0, 0]);
                }
            }
        }
        assert_eq!(painting.ink_in(&now), Some([200, 0, 0]));
        let pours = painting.pours(&now, |color| color);
        assert_eq!(pours[0].at.len(), 2);
        for (x, y) in &pours[0].at {
            assert!(!thick(*x as usize, *y as usize) && (62.0..88.0).contains(y), "{x} {y}");
        }
    }

    /// The line between the two is a little beside its place, as of a hand that cuts a corner.
    #[test]
    fn what_hangs_together_gets_one_color() {
        let mut painting = painting();
        draw(&mut painting, BODY, Some(YELLOW));
        draw(&mut painting, "M190 50L260 50L260 100L190 100Z", Some(BROWN));
        let mut now = canvas(&painting);
        cover(&mut now, [197, 53, 6, 45], [255; 3]);
        cover(&mut now, [182, 50, 5, 50], [0; 3]);
        // The edge of a line is gray.
        cover(&mut now, [187, 53, 3, 45], [128; 3]);
        let [yellow, brown] = &painting.pours(&now, |color| color)[..] else {
            panic!("one for each");
        };
        assert!(yellow.at.len() == 1 && yellow.at[0].0 < 182.0, "{yellow:?}");
        assert!(brown.at.len() == 1 && brown.at[0].0 > 200.0, "{brown:?}");
        // On white paper a white one gets none.
        let as_white = |color| if color == YELLOW { [255; 3] } else { color };
        assert_eq!(painting.pours(&now, as_white).len(), 1);
        // The other color is there by now: a second one would run back to where that came from.
        cover(&mut now, [200, 53, 58, 45], YELLOW);
        assert_eq!(painting.free(&now, &[yellow.at[0], brown.at[0]]), yellow.at);
        assert_eq!(painting.pours(&now, |color| color).len(), 1);
    }

    #[test]
    fn a_color_on_a_line_went_wrong() {
        let mut painting = painting();
        draw(&mut painting, BODY, Some(YELLOW));
        let before = canvas(&painting);
        let mut now = before.clone();
        cover(&mut now, [103, 53, 95, 45], YELLOW);
        assert_eq!(painting.went_wrong([&before, &now], YELLOW), Some(false));
        // Its place was on the line, which has the color from there on.
        let mut now = before.clone();
        cover(&mut now, [98, 48, 105, 5], YELLOW);
        assert_eq!(painting.went_wrong([&before, &now], YELLOW), Some(true));
        let black = canvas(&painting);
        assert_eq!(painting.went_wrong([&before, &black], [0; 3]), Some(false));
    }

    #[test]
    fn what_a_color_has_covered_is_not_gone() {
        let mut painting = painting();
        draw(&mut painting, "M120 65L145 65L145 85L120 85Z", None);
        draw(&mut painting, BODY, Some(YELLOW));
        let before = canvas(&painting);
        // All lines of the body, and those of the eye in it stay black.
        let mut now = before.clone();
        for side in [[98, 48, 105, 5], [98, 98, 105, 5], [98, 48, 5, 55], [198, 48, 5, 55]] {
            cover(&mut now, side, YELLOW);
        }
        // A dark one, on a part of the ground.
        let navy = [0, 0, 128];
        let mut dark = before.clone();
        cover(&mut dark, [0, 0, 300, 47], navy);
        for (now, color) in [(&now, YELLOW), (&dark, navy)] {
            assert!(!painting.is_on(now), "{color:?}");
            assert_eq!(painting.went_wrong([&before, now], color), Some(true), "{color:?}");
        }
        // The page has moved.
        let mut now = before.clone();
        now.rgb.rotate_right(3 * (300 * 12 + 12));
        assert_eq!(painting.went_wrong([&before, &now], YELLOW), None);
    }

    /// A thin red line is brown in a compressed picture, until red is beside it.
    #[test]
    fn a_shape_may_have_the_color_of_its_thin_line() {
        let mut painting = painting();
        draw(&mut painting, BODY, Some([244, 67, 54]));
        let mut before = canvas(&painting);
        let ink = before.rgb.chunks_exact_mut(3).filter(|there| there[0] == 0);
        ink.for_each(|there| there.copy_from_slice(&[183, 91, 70]));
        let mut now = before.clone();
        cover(&mut now, [98, 48, 105, 55], [244, 67, 54]);
        assert_eq!(painting.went_wrong([&before, &now], [244, 67, 54]), Some(false));
    }

    /// Black beside white is a little gray in a compressed picture: it looks like a dark color from the beginning.
    #[test]
    fn a_dark_color_has_turned_no_line_that_was_so_before() {
        let dark = [28, 28, 30];
        let mut painting = painting();
        draw(&mut painting, "M120 65L145 65L145 85L120 85Z", Some(dark));
        draw(&mut painting, BODY, None);
        let mut before = canvas(&painting);
        cover(&mut before, [98, 48, 5, 55], [14; 3]);
        let mut now = before.clone();
        cover(&mut now, [123, 68, 19, 14], dark);
        assert_eq!(painting.went_wrong([&before, &now], dark), Some(false));
        // It falls on a line of the body.
        for side in [[98, 48, 105, 5], [98, 98, 105, 5], [198, 48, 5, 55]] {
            cover(&mut now, side, dark);
        }
        assert_eq!(painting.went_wrong([&before, &now], dark), Some(true));
    }

    /// A glint in an eye on white paper.
    #[test]
    fn what_looks_as_it_should_gets_no_color() {
        let mut painting = painting();
        draw(&mut painting, BODY, Some([250, 250, 240]));
        let now = canvas(&painting);
        assert_eq!(painting.pours(&now, |color| color), []);
        // The palette has only one that is seen.
        assert_eq!(painting.pours(&now, |_| YELLOW).len(), 1);
    }

    /// A line of the program is so pale that nobody saw it, and a bucket stops there.
    #[test]
    fn what_is_cut_off_is_without_a_color_in_the_end() {
        let mut painting = painting();
        draw(&mut painting, BODY, Some(YELLOW));
        let mut now = canvas(&painting);
        for y in 50..100 {
            now.rgb[3 * (y * 300 + 150)..][..3].fill(240);
        }
        let at = painting.pours(&now, |color| color).remove(0).at;
        assert_eq!(at.len(), 1);
        let sides = if at[0].0 < 150.0 { [102, 151] } else { [151, 102] };
        cover(&mut now, [sides[0], 52, 48, 47], YELLOW);
        let left = painting.pours(&now, |color| color).remove(0).at;
        assert_eq!(left.len(), 1);
        assert_eq!(left[0].0 < 150.0, sides[1] < 150);
        cover(&mut now, [sides[1], 52, 48, 47], YELLOW);
        assert_eq!(painting.pours(&now, |color| color), []);
    }

    /// A pencil of one pixel, in a picture that has fewer pixels than the screen.
    #[test]
    fn a_thin_line_is_pale_in_most_places() {
        let mut painting = painting();
        draw(&mut painting, BODY, Some(YELLOW));
        let mut now = canvas(&painting);
        now.rgb.fill(255);
        assert!(!painting.is_on(&now), "nothing is drawn");
        for (n, (x, y)) in painting.middles.iter().enumerate() {
            let at = 3 * (*y as usize * now.width + *x as usize);
            now.rgb[at..at + 3].fill(20 * (n % 8) as u8);
        }
        assert!(painting.is_on(&now));
        // They were black, though a dark gray looks more like them.
        let colors = [[255, 0, 0], [0, 255, 0], [0, 0, 255], [255; 3], [80; 3], [0; 3]];
        let swatch = |(n, color)| Swatch {
            color,
            at: (n as i64, 0),
        };
        let palette = Palette::of(colors.into_iter().enumerate().map(swatch).collect()).unwrap();
        now.rgb.iter_mut().for_each(|part| *part = (*part).max(50));
        assert_eq!(palette.nearest(painting.ink_in(&now).unwrap()).color, [80; 3]);
        assert_eq!(painting.ink_of(&now, &palette).map(|ink| ink.color), Some([0; 3]));
        assert_eq!(painting.pours(&now, |color| color)[0].at.len(), 1);
    }

    /// Its lines on the screen that it began on, in this color and so many pixels lower.
    fn drawn(painting: &Painting, color: Color, lower: usize) -> Picture {
        let mut now = painting.canvas.as_ref().unwrap().picture().clone();
        for (x, y) in &painting.middles {
            let at = 3 * ((*y as usize + lower) * now.width + *x as usize);
            now.rgb[at..at + 3].copy_from_slice(&color);
        }
        now
    }

    fn cover(screen: &mut Picture, [left, top, wide, high]: [usize; 4], color: Color) {
        for y in top..top + high {
            screen.rgb[3 * (y * 300 + left)..][..3 * wide].copy_from_slice(&color.repeat(wide));
        }
    }

    /// A body behind a line, on a sheet where the pointer lay when the picture began. And two pictures from when it had
    /// left: with the dot of the trial, and with all lines.
    fn began_under_a_pointer(pointer: [usize; 4]) -> (Painting, Trial, [Picture; 2]) {
        const LINE: &str = "M120 75L180 75";
        let sheet = ([50, 20, 200, 160], [255; 3]);
        let mut clean = window(&[sheet]);
        let line = Outline::read(LINE, Scale::Pixels(300, 200)).unwrap();
        let area = clean.canvas_of(&line).unwrap();
        let mut dot = clean.canvas.as_ref().unwrap().picture().clone();
        let trial = Trial::of(&line, area, &dot).unwrap();
        let mut painting = window(&[sheet, (pointer, [0; 3])]);
        for painting in [&mut clean, &mut painting] {
            draw(painting, LINE, None);
            draw(painting, BODY, Some(YELLOW));
        }
        let mut lines = dot.clone();
        cover(&mut dot, [118, 73, 5, 5], [0; 3]);
        for pixel in (0..300 * 200).filter(|pixel| clean.ink.is_on(*pixel)) {
            lines.rgb[3 * pixel..][..3].fill(0);
        }
        (painting, trial, [dot, lines])
    }

    /// Dark then and dark now: the line looked like a place where nothing was drawn.
    #[test]
    fn no_color_goes_on_a_line_where_the_pointer_lay() {
        let (mut painting, trial, [dot, lines]) = began_under_a_pointer([155, 66, 12, 18]);
        let places = |painting: &Painting| painting.pours(&lines, |color| color)[0].at.len();
        assert_eq!(places(&painting), 2);
        painting.sees_behind_the_pointer(&trial, &dot);
        assert_eq!(places(&painting), 1);
    }

    /// Dark then and white now: it looked as if a window had come.
    #[test]
    fn a_line_begins_where_the_pointer_lay() {
        let (mut painting, trial, [dot, lines]) = began_under_a_pointer([220, 60, 12, 20]);
        let next = Outline::read("M226 70L240 100", Scale::Pixels(300, 200)).unwrap();
        assert!(!painting.takes(&next, &lines));
        painting.sees_behind_the_pointer(&trial, &dot);
        assert!(painting.takes(&next, &lines));
    }

    #[test]
    fn a_line_goes_on_where_the_last_one_is_seen() {
        let read = |d: &str| Outline::read(d, Scale::Pixels(300, 200)).unwrap();
        let leg = read("M120 110L120 160L140 160");
        let mut painting = window(&[([50, 20, 200, 160], [255; 3])]);
        draw(&mut painting, BODY, Some(YELLOW));
        assert!(painting.has_just_begun());
        // Whatever its color is, and where a program makes it smooth.
        for (color, lower) in [([0; 3], 0), (YELLOW, 0), ([0; 3], 2)] {
            assert!(
                painting.takes(&leg, &drawn(&painting, color, lower)),
                "{color:?} {lower}"
            );
        }
        // The brush was put away, or the page is scrolled.
        let empty = painting.canvas.as_ref().unwrap().picture().clone();
        assert!(!painting.takes(&leg, &empty));
        assert!(!painting.takes(&leg, &drawn(&painting, [0; 3], 30)));
        // The last one counts, and not those before it.
        let body = drawn(&painting, [0; 3], 0);
        draw(&mut painting, "M220 40L220 160", None);
        assert!(!painting.has_just_begun());
        assert!(painting.takes(&leg, &drawn(&painting, [0; 3], 0)));
        assert!(!painting.takes(&leg, &body));
        // An eye is all under the pointer.
        let lines = drawn(&painting, [0; 3], 0);
        draw(&mut painting, "M110 60L116 60L116 66Z", None);
        assert!(painting.takes(&leg, &lines));
    }

    /// Another line, or a color, is no window.
    #[test]
    fn nothing_is_drawn_on_what_came_over_the_canvas() {
        let mut painting = window(&[([50, 20, 200, 160], [255; 3])]);
        draw(&mut painting, BODY, Some(YELLOW));
        let read = |d: &str| Outline::read(d, Scale::Pixels(300, 200)).unwrap();
        let leg = read("M120 101L120 160L140 160L140 101");
        let mut now = drawn(&painting, [0; 3], 0);
        cover(&mut now, [101, 51, 98, 48], YELLOW);
        assert!(painting.takes(&leg, &now) && painting.takes(&read("M150 75L150 140"), &now));
        // It covers half of the way, the place where a stroke begins, or all of the canvas.
        for window in [[60, 130, 150, 40], [225, 50, 20, 20], [50, 20, 200, 160]] {
            let mut now = now.clone();
            cover(&mut now, window, [40, 44, 52]);
            let next = read("M120 110L120 160L140 160M230 60L230 150L160 150");
            assert!(!painting.takes(&next, &now), "{window:?}");
        }
        // Another screen.
        assert!(!painting.takes(&leg, &Picture::black(10, 10)));
    }

    /// A program has a yellow of its own. Where it did not take one, what is poured has the color of before.
    #[test]
    fn what_became_of_a_shape_is_seen() {
        let mut painting = painting();
        draw(&mut painting, BODY, Some(YELLOW));
        let before = canvas(&painting);
        let at = pours(&painting)[0].at[0];
        let came = |color: Color| {
            let mut now = before.clone();
            cover(&mut now, [103, 53, 95, 45], color);
            painting.came([&before, &now], at, YELLOW, [200, 0, 0])
        };
        let colors = [YELLOW, [255, 190, 60], [210, 10, 10], [255; 3]];
        let all = [Came::Filled, Came::Filled, Came::Wrong, Came::Nothing];
        assert_eq!(colors.map(came), all);
        draw(&mut painting, "M210 60L220 60L220 70L210 70Z", Some(BROWN));
        let eye = pours(&painting)[1].at[0];
        assert!(painting.can_tell(at) && !painting.can_tell(eye));
    }

    /// It is there before the color is.
    #[test]
    fn a_pointer_is_no_color() {
        for side in [11, 18, 24, 60] {
            let mut painting = painting();
            let right = 100 + side;
            let shape = format!("M100 50L{right} 50L{right} {} L100 {}Z", 50 + side, 50 + side);
            draw(&mut painting, &shape, Some(BROWN));
            let before = canvas(&painting);
            let at = pours(&painting)[0].at[0];
            let mut now = before.clone();
            cover(&mut now, [at.0 as usize, at.1 as usize, 12, 16], [0; 3]);
            let came = |now: &Picture| painting.came([&before, now], at, BROWN, [200, 0, 0]);
            assert_eq!(came(&now), Came::Dotted, "{side}");
            for pixel in (0..300 * 200).filter(|pixel| painting.seen[*pixel] == 1 && !painting.ink.is_on(*pixel)) {
                now.rgb[3 * pixel..][..3].copy_from_slice(&BROWN);
            }
            assert_eq!(came(&now), Came::Filled, "{side}");
        }
    }

    #[test]
    fn what_was_there_before_is_back() {
        let mut painting = painting();
        draw(&mut painting, BODY, Some(YELLOW));
        let before = canvas(&painting);
        let at = pours(&painting)[0].at[0];
        let mut now = before.clone();
        cover(&mut now, [98, 48, 105, 5], YELLOW);
        assert!(!painting.is_back(&before, &now, &[at]), "a line");
        let mut now = before.clone();
        assert!(painting.is_back(&before, &now, &[at]) && !is_colored(&now, at, YELLOW));
        // A brush only makes a dot.
        let (x, y) = pixel(at);
        for pixel in (-3..=3).flat_map(|dy| (-3..=3).map(move |dx| (y + dy) * 300 + x + dx)) {
            now.rgb[3 * pixel as usize..][..3].copy_from_slice(&YELLOW);
        }
        let came = |now: &Picture| painting.came([&before, now], at, YELLOW, [0; 3]);
        assert!(painting.can_tell(at) && is_colored(&now, at, YELLOW));
        assert_eq!([came(&before), came(&now)], [Came::Nothing, Came::Dotted]);
        for pixel in 60 * 300 + 110..60 * 300 + 90 * 300 {
            if painting.taken.is_on(pixel) && !painting.ink.is_on(pixel) {
                now.rgb[3 * pixel..][..3].copy_from_slice(&YELLOW);
            }
        }
        assert_eq!(came(&now), Came::Filled);
        assert!(!painting.is_back(&before, &now, &[at]));
        assert!(!painting.ran_over(&before, &now));
        now.rgb = YELLOW.repeat(300 * 200);
        assert!(painting.ran_over(&before, &now) && !painting.is_back(&before, &now, &[]));
    }
}
