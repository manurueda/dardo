//! The colors that a program offers: small plain squares or rounds, side by side.

use dardo_lines::{Area, Element, Point};
use dardo_picture::Picture;
use dardo_text::text::lower;

use crate::colors::{Color, difference, may_look_like, mistake, named};
use crate::{color_at, mean, middle};

#[derive(Debug, Clone, PartialEq)]
pub struct Palette(Vec<Swatch>);

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Swatch {
    pub color: Color,
    /// Its middle, in pixels of the picture.
    pub at: Point,
}

/// Across and down, in pixels of the picture.
const SMALLEST: usize = 5;
const LARGEST: usize = 48;
/// In the same plain area, each of red, green and blue is this alike. A compressed picture is never quite plain.
const PLAIN: u8 = 26;
/// And where one begins, a pixel is this much like those beside it. In the shade between two colors it is not.
const FLAT: u8 = 14;
/// Fewer than this are no palette, but the buttons of a window or a chart.
const LEAST: usize = 6;
/// So many of them are more than a gray.
const LEAST_BRIGHT: usize = 3;
const BRIGHT: u8 = 80;
/// Two colors of a palette differ by this at least, or they count once.
const ANOTHER: f64 = 45.0;
/// From one to the next, in sizes of one. The one between them may not be seen: what is chosen has a mark on it.
const APART: f64 = 3.4;

impl Palette {
    /// By the names that the program gives them: `Yellow`, `Color: #ffcc00`. The yellow of one is the orange of another one,
    /// so what `picture` shows there counts, unless that is only the word on a button.
    pub fn told<'a>(elements: impl IntoIterator<Item = &'a Element>, picture: &Picture) -> Option<Palette> {
        let swatch = |element: &Element| {
            let area = element.area;
            let side = 2 * LARGEST as i64;
            let is_small = area.w > 0 && area.h > 0 && area.w <= side && area.h <= side;
            let names = [&element.title, &element.label, &element.help, &element.value];
            let told = names.into_iter().find_map(|name| said(name)).filter(|_| is_small)?;
            let shown = inside(picture, area).filter(|shown| may_look_like(told, *shown));
            Some(Swatch {
                color: shown.unwrap_or(told),
                at: area.center(),
            })
        };
        Palette::of(elements.into_iter().filter_map(swatch).collect())
    }

    /// As they are seen.
    pub fn seen(picture: &Picture) -> Option<Palette> {
        let plain = plain_areas(picture);
        let mut left: Vec<&Plain> = plain.iter().filter(|area| area.may_be_one()).collect();
        let mut best: Option<Palette> = None;
        while let Some(first) = left.pop() {
            let (mut group, mut next) = (vec![first], 0);
            while let Some(&one) = group.get(next) {
                next += 1;
                let (beside, others) = left.into_iter().partition(|other| one.is_beside(other));
                left = others;
                group.extend::<Vec<_>>(beside);
            }
            let found = Palette::of(on_the_grid(&group, picture));
            let count = |palette: &Option<Palette>| palette.as_ref().map_or(0, |palette| palette.0.len());
            if count(&found) > count(&best) {
                best = found;
            }
        }
        best
    }

    pub(crate) fn of(swatches: Vec<Swatch>) -> Option<Palette> {
        let mut different: Vec<Color> = vec![];
        for swatch in &swatches {
            if different.iter().all(|color| difference(*color, swatch.color) > ANOTHER) {
                different.push(swatch.color);
            }
        }
        let bright = different.iter().filter(|color| spread(color) >= BRIGHT).count();
        (different.len() >= LEAST && bright >= LEAST_BRIGHT).then_some(Palette(swatches))
    }

    /// The one that looks most like it.
    pub fn nearest(&self, color: Color) -> Swatch {
        self.nearest_of(color, |_| true).expect("a palette has some")
    }

    pub fn nearest_of(&self, color: Color, may_be: impl Fn(Color) -> bool) -> Option<Swatch> {
        let far = |swatch: &&Swatch| mistake(color, swatch.color);
        let those = self.0.iter().filter(|swatch| may_be(swatch.color));
        those.min_by(|a, b| far(a).total_cmp(&far(b))).copied()
    }
}

/// How far a color is from a gray.
fn spread(color: &Color) -> u8 {
    let (least, most) = (color.iter().min(), color.iter().max());
    most.unwrap_or(&0) - least.unwrap_or(&0)
}

/// The color of most of its middle part: not that of its edge, nor of a mark on it.
fn inside(picture: &Picture, Area { x, y, w, h }: Area) -> Option<Color> {
    let across = |from: i64, long: i64| from + long / 5..=from + long - long / 5;
    let places = across(y, h).flat_map(|y| across(x, w).map(move |x| (x, y)));
    middle(places.filter_map(|at| color_at(picture, at)).collect())
}

/// The color that a name is of, when it is of nothing else.
fn said(name: &str) -> Option<Color> {
    let name = lower(name);
    let is_about_it = |word: &&str| !matches!(*word, "color" | "colour" | "swatch" | "set" | "select" | "use" | "to");
    let words = name.split(|c: char| !(c.is_alphanumeric() || c == '#'));
    let words: Vec<&str> = words.filter(|word| !word.is_empty()).filter(is_about_it).collect();
    match words.len() {
        1..=3 => named(&words.concat()),
        _ => None,
    }
}

/// Pixels of one color, each beside another one.
#[derive(Debug, Clone, Copy)]
struct Plain {
    left: usize,
    top: usize,
    right: usize,
    bottom: usize,
    size: usize,
}

impl Plain {
    fn sides(&self) -> [usize; 2] {
        [self.right - self.left + 1, self.bottom - self.top + 1]
    }

    fn middle(&self) -> [f64; 2] {
        [
            (self.left + self.right) as f64 / 2.0,
            (self.top + self.bottom) as f64 / 2.0,
        ]
    }

    /// Small, and about as wide as it is high: a square or a round, and no letter.
    fn may_be_one(&self) -> bool {
        let [w, h] = self.sides();
        let is_small = |side: usize| (SMALLEST..=LARGEST).contains(&side);
        is_small(w) && is_small(h) && w * 5 >= h * 3 && h * 5 >= w * 3 && self.size * 5 >= w * h * 3
    }

    /// As large as the other one, and next to it in a row or a column.
    fn is_beside(&self, other: &Plain) -> bool {
        let ([w, h], [their_w, their_h]) = (self.sides(), other.sides());
        let is_like = |a: usize, b: usize| a.abs_diff(b) <= 2 + a.min(b) / 5;
        let ([x, y], [their_x, their_y]) = (self.middle(), other.middle());
        let (across, down) = ((x - their_x).abs(), (y - their_y).abs());
        let near = APART * w.max(h) as f64;
        let in_line = across <= 2.0 && down <= near || down <= 2.0 && across <= near;
        is_like(w, their_w) && is_like(h, their_h) && in_line
    }
}

fn plain_areas(picture: &Picture) -> Vec<Plain> {
    let (width, height) = (picture.width, picture.height);
    let color = |pixel: usize| [0, 1, 2].map(|part| picture.rgb[3 * pixel + part]);
    let beside = |pixel: usize| {
        let (x, y) = (pixel % width, pixel / width);
        let sides = [
            (x > 0).then(|| pixel - 1),
            (x + 1 < width).then(|| pixel + 1),
            (y > 0).then(|| pixel - width),
            (y + 1 < height).then(|| pixel + width),
        ];
        sides.into_iter().flatten()
    };
    let is_alike = |pixel: usize, of: Color, most: u8| (0..3).all(|part| color(pixel)[part].abs_diff(of[part]) <= most);
    let mut is_left = vec![true; width * height];
    let mut areas = vec![];
    let mut pixels = vec![];
    for first in 0..width * height {
        if !is_left[first] {
            continue;
        }
        let of = color(first);
        // One that begins at the edge of a square takes in the lines around it, and is no square any more.
        if !beside(first).all(|pixel| is_alike(pixel, of, FLAT)) {
            continue;
        }
        is_left[first] = false;
        pixels.clear();
        pixels.push(first);
        let mut area = Plain {
            left: first % width,
            top: first / width,
            right: first % width,
            bottom: first / width,
            size: 0,
        };
        while let Some(pixel) = pixels.pop() {
            let (x, y) = (pixel % width, pixel / width);
            area.size += 1;
            area.left = area.left.min(x);
            area.right = area.right.max(x);
            area.top = area.top.min(y);
            area.bottom = area.bottom.max(y);
            for pixel in beside(pixel) {
                if is_left[pixel] && is_alike(pixel, of, PLAIN) {
                    is_left[pixel] = false;
                    pixels.push(pixel);
                }
            }
        }
        areas.push(area);
    }
    areas
}

/// Every one of them, and what is missing between them: one that has the color of what is around it.
fn on_the_grid(group: &[&Plain], picture: &Picture) -> Vec<Swatch> {
    let lines = |side: usize| {
        let mut lines: Vec<f64> = vec![];
        for area in group {
            let at = area.middle()[side];
            if lines.iter().all(|line| (line - at).abs() > 2.0) {
                lines.push(at);
            }
        }
        lines.sort_by(f64::total_cmp);
        with_gaps(&lines)
    };
    let (columns, rows) = (lines(0), lines(1));
    let half = group.iter().flat_map(|area| area.sides()).max().unwrap_or_default() as i64 / 2 + 3;
    let place = |x: &f64, y: &f64| {
        let at = (x.round() as i64, y.round() as i64);
        let color = mean(picture, at)?;
        let is_like = |dx: i64, dy: i64, most: u8| {
            let there = color_at(picture, (at.0 + dx, at.1 + dy));
            there.is_some_and(|there| (0..3).all(|part| there[part].abs_diff(color[part]) <= most))
        };
        let around = [(1, 0), (-1, 0), (0, 1), (0, -1)];
        let is_plain = around.into_iter().all(|(dx, dy)| is_like(dx, dy, 2 * PLAIN));
        // Nothing around a place where there is none, or only the edge of the next one.
        let has_edge = |(dx, dy): &(i64, i64)| (2..=half).any(|far| !is_like(dx * far, dy * far, PLAIN));
        let is_one = is_plain && around.iter().filter(|side| has_edge(side)).count() > 1;
        is_one.then_some(Swatch { color, at })
    };
    rows.iter()
        .flat_map(|y| columns.iter().filter_map(move |x| place(x, y)))
        .collect()
}

/// They are as far apart as most of them, so one that is missing in between has its place, too.
fn with_gaps(lines: &[f64]) -> Vec<f64> {
    let mut steps: Vec<f64> = lines.windows(2).map(|pair| pair[1] - pair[0]).collect();
    steps.sort_by(f64::total_cmp);
    let step = steps.get(steps.len() / 2).copied().unwrap_or(f64::MAX);
    let mut all = lines.to_vec();
    for pair in lines.windows(2) {
        let missing = ((pair[1] - pair[0]) / step).round() as usize;
        all.extend((1..missing.min(4)).map(|n| pair[0] + step * n as f64));
    }
    all
}

#[cfg(test)]
mod tests {
    use dardo_lines::Area;
    use dardo_lines::testing::element;

    use super::*;

    const GROUND: Color = [192, 192, 192];

    fn canvas(width: usize, height: usize, ground: Color) -> Picture {
        Picture {
            width,
            height,
            rgb: ground.repeat(width * height),
        }
    }

    fn square(picture: &mut Picture, [x, y, w, h]: [usize; 4], color: Color) {
        for row in y..y + h {
            for column in x..x + w {
                let at = 3 * (row * picture.width + column);
                picture.rgb[at..at + 3].copy_from_slice(&color);
            }
        }
    }

    /// As the brain gets it.
    fn compressed(picture: &Picture) -> Picture {
        Picture::from_jpeg(&picture.to_jpeg(91)).unwrap()
    }

    const OLD: [&str; 14] = [
        "black", "#808080", "maroon", "olive", "green", "teal", "navy", "purple", "#808040", "#004040", "#0080ff",
        "#004080", "#4000ff", "#804000",
    ];
    const BRIGHT_ONES: [&str; 14] = [
        "white", "silver", "red", "yellow", "lime", "cyan", "blue", "magenta", "#ffff80", "#00ff80", "#80ffff",
        "#8080ff", "#ff0080", "#ff8040",
    ];

    /// Two rows of squares with a dark edge at two sides, as old paint programs have them.
    fn paint(side: usize, step: usize) -> Picture {
        let mut picture = canvas(600, 400, GROUND);
        square(&mut picture, [80, 20, 480, 300], [255; 3]);
        // The two colors that are taken, one over the other.
        square(&mut picture, [20, 345, 20, 20], [0; 3]);
        square(&mut picture, [30, 355, 20, 20], [255; 3]);
        for (row, colors) in [OLD, BRIGHT_ONES].into_iter().enumerate() {
            for (column, name) in colors.into_iter().enumerate() {
                let (x, y) = (70 + column * step, 340 + row * step);
                square(&mut picture, [x - 1, y - 1, side + 1, side + 1], [64; 3]);
                square(&mut picture, [x, y, side, side], named(name).unwrap());
            }
        }
        compressed(&picture)
    }

    #[test]
    fn squares_side_by_side_are_a_palette() {
        for (side, step) in [(11, 14), (13, 16), (20, 26), (7, 9)] {
            let palette = Palette::seen(&paint(side, step)).unwrap_or_else(|| panic!("none of {side}"));
            for (row, colors) in [OLD, BRIGHT_ONES].into_iter().enumerate() {
                for (column, name) in colors.into_iter().enumerate() {
                    let (x, y) = palette.nearest(named(name).unwrap()).at;
                    let is_in = |at: i64, start: usize| (start as i64..(start + side) as i64).contains(&at);
                    let is_it = is_in(x, 70 + column * step) && is_in(y, 340 + row * step);
                    assert!(is_it, "{name} of {side}: {x} {y}");
                }
            }
            // The nearest brown and orange, as somebody would choose them.
            let place = |column: usize, row: usize| {
                let middle = |start: usize| (start + side / 2) as i64;
                (middle(70 + column * step), middle(340 + row * step))
            };
            for (name, column, row) in [("brown", 13, 0), ("orange", 13, 1), ("gold", 3, 1), ("dark red", 2, 0)] {
                let (at, there) = (palette.nearest(named(name).unwrap()).at, place(column, row));
                assert!(
                    at.0.abs_diff(there.0) <= 2 && at.1.abs_diff(there.1) <= 2,
                    "{name}: {at:?}"
                );
            }
        }
    }

    /// As old paint programs have them, with two pixels for a point: each color lies in a frame that is dark above it and
    /// light below, so black and white run together with theirs.
    fn in_frames() -> Picture {
        let mut picture = canvas(600, 100, GROUND);
        for (row, colors) in [OLD, BRIGHT_ONES].into_iter().enumerate() {
            for (column, name) in colors.into_iter().enumerate() {
                let (x, y) = (40 + 16 * column, 9 + 16 * row);
                let mut put =
                    |[x, y, w, h]: [usize; 4], color| square(&mut picture, [2 * x, 2 * y, 2 * w, 2 * h], color);
                put([x, y, 16, 16], [255; 3]);
                put([x, y, 15, 15], [128; 3]);
                put([x + 1, y + 1, 14, 14], GROUND);
                put([x + 1, y + 1, 13, 13], [0; 3]);
                put([x + 2, y + 2, 12, 12], named(name).unwrap());
            }
        }
        picture
    }

    /// What a picture with `share` as many pixels shows of it, when all of it lies so much farther to the left and up.
    fn smaller(picture: &Picture, share: f64, [left, up]: [f64; 2]) -> Picture {
        let [width, height] = [picture.width, picture.height].map(|side| (side as f64 * share) as usize - 2);
        let step = 1.0 / share;
        let covers = |from: f64| {
            let part = move |at: usize| (from + step).min(at as f64 + 1.0) - from.max(at as f64);
            (from as usize..(from + step).ceil() as usize).map(move |at| (at, part(at) / step))
        };
        let pixel = |x: usize, y: usize| {
            let mut sum = [0.0; 3];
            for (row, high) in covers(up + y as f64 * step) {
                for (column, wide) in covers(left + x as f64 * step) {
                    let color = color_at(picture, (column as i64, row as i64)).unwrap();
                    (0..3).for_each(|part| sum[part] += f64::from(color[part]) * high * wide);
                }
            }
            sum.map(|part| part.round() as u8)
        };
        let places = (0..height).flat_map(|y| (0..width).map(move |x| (x, y)));
        let rgb = places.flat_map(|(x, y)| pixel(x, y)).collect();
        Picture { width, height, rgb }
    }

    /// The brain gets a picture of 1,280 pixels, however many points a screen has.
    #[test]
    fn no_color_is_missing_at_any_size() {
        let screen = in_frames();
        let asides = [0.0, 0.5, 1.0, 1.5];
        let asides = || asides.into_iter().flat_map(|x| asides.map(|y| [x, y]));
        for points in [1024.0, 1280.0, 1440.0, 1512.0, 1728.0, 1920.0] {
            for aside in asides() {
                let share = 1280.0 / points / 2.0;
                let picture = compressed(&smaller(&screen, share, aside));
                let palette = Palette::seen(&picture).unwrap_or_else(|| panic!("none on {points} points"));
                for (row, colors) in [OLD, BRIGHT_ONES].into_iter().enumerate() {
                    for (column, name) in colors.into_iter().enumerate() {
                        let at = palette.nearest(named(name).unwrap()).at;
                        let is_in = |at: i64, aside: f64, start: usize| {
                            (at as f64 / share + aside - 2.0 * start as f64 - 16.0).abs() < 10.0
                        };
                        let is_it = is_in(at.0, aside[0], 40 + 16 * column) && is_in(at.1, aside[1], 9 + 16 * row);
                        assert!(is_it, "{name} on {points} points, {aside:?} aside: {at:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn rounds_are_one_as_well() {
        let mut picture = canvas(600, 200, [243; 3]);
        for (n, name) in ["black", "red", "orange", "yellow", "green", "blue", "indigo", "pink"]
            .iter()
            .enumerate()
        {
            let (middle, color) = (60 + 30 * n as i64, named(name).unwrap());
            for y in -10..=10_i64 {
                for x in -10..=10_i64 {
                    if x * x + y * y <= 100 {
                        square(&mut picture, [(middle + x) as usize, (80 + y) as usize, 1, 1], color);
                    }
                }
            }
        }
        let palette = Palette::seen(&compressed(&picture)).unwrap();
        for (name, x) in [("yellow", 150), ("black", 60), ("pink", 270)] {
            let at = palette.nearest(named(name).unwrap()).at;
            assert!(at.0.abs_diff(x) <= 2 && at.1.abs_diff(80) <= 2, "{name}: {at:?}");
        }
    }

    #[test]
    fn other_small_squares_are_none() {
        let empty = canvas(600, 400, GROUND);
        assert_eq!(Palette::seen(&empty), None);
        // Buttons, all alike, and grays.
        let mut buttons = empty.clone();
        for n in 0..12 {
            square(&mut buttons, [40 + 26 * n, 40, 20, 20], [230; 3]);
            square(&mut buttons, [40 + 26 * n, 80, 20, 20], [20 * n as u8; 3]);
        }
        assert_eq!(Palette::seen(&compressed(&buttons)), None);
        // The three colors of a window, and a chart.
        let mut window = empty;
        for (n, name) in ["red", "yellow", "green"].iter().enumerate() {
            square(&mut window, [20 + 20 * n, 20, 12, 12], named(name).unwrap());
        }
        for (n, name) in ["red", "blue", "green", "orange", "purple", "teal", "pink"]
            .iter()
            .enumerate()
        {
            square(
                &mut window,
                [100 + 30 * n, 300 - 30 * n, 20, 60 + 30 * n],
                named(name).unwrap(),
            );
        }
        assert_eq!(Palette::seen(&compressed(&window)), None);
    }

    #[test]
    fn a_program_may_name_its_colors() {
        let names = [
            "Black",
            "Color: Red",
            "Light Blue",
            "#ffcc00",
            "Set color to green",
            "purple swatch",
            "White",
        ];
        let button = |(n, name): (usize, &str)| Element {
            area: Area {
                x: 30 * n as i64,
                y: 10,
                w: 20,
                h: 20,
            },
            ..element("AXButton", name)
        };
        let elements: Vec<Element> = names.into_iter().enumerate().map(button).collect();
        let screen = canvas(400, 100, GROUND);
        let palette = Palette::told(&elements, &screen).unwrap();
        for (name, x) in [("red", 40), ("yellow", 100), ("lime", 130), ("white", 190)] {
            assert_eq!(palette.nearest(named(name).unwrap()).at, (x, 20), "{name}");
        }
        assert_eq!(Palette::told(&elements[..5], &screen), None, "too few");
        let others = [
            "Pencil",
            "Brush",
            "Red wine list",
            "Orange Juice Shop Menu",
            "Fill",
            "Undo",
            "Mint",
        ];
        let others: Vec<Element> = others.into_iter().enumerate().map(button).collect();
        assert_eq!(Palette::told(&others, &screen), None);
        let wide = elements.iter().map(|element| Element {
            area: Area { w: 300, ..element.area },
            ..element.clone()
        });
        assert_eq!(Palette::told(&wide.collect::<Vec<_>>(), &screen), None);
    }

    /// Its own black and yellow are what it paints with. The one that is chosen has a mark on it.
    #[test]
    fn a_name_is_the_color_that_is_seen_there() {
        let colors: [(&str, Color); 8] = [
            ("Black", [0x1d, 0x1d, 0x1f]),
            ("White", [255; 3]),
            ("Red", [0xf0, 0x44, 0x3a]),
            ("Orange", [0xff, 0x9a, 0x1f]),
            ("Yellow", [0xff, 0xd2, 0x3f]),
            ("Green", [0x3d, 0xbb, 0x61]),
            ("Purple", [0x9a, 0x5c, 0xf0]),
            ("Pink", [0xff, 0x9f, 0xc0]),
        ];
        let mut screen = canvas(400, 100, GROUND);
        let mut elements = vec![];
        for (n, (name, color)) in colors.into_iter().enumerate() {
            let area = Area {
                x: 20 + 30 * n as i64,
                y: 40,
                w: 20,
                h: 20,
            };
            square(&mut screen, [20 + 30 * n, 40, 20, 20], color);
            elements.push(Element {
                area,
                ..element("AXButton", name)
            });
        }
        square(&mut screen, [27, 49, 6, 2], [255; 3]);
        // Only the word is on it.
        elements.push(Element {
            area: Area {
                x: 300,
                y: 40,
                w: 40,
                h: 20,
            },
            ..element("AXButton", "Blue")
        });
        let palette = Palette::told(&elements, &compressed(&screen)).unwrap();
        for (name, color) in colors {
            let taken = palette.nearest(named(name).unwrap()).color;
            assert!(difference(taken, color) < 12.0, "{name}: {taken:?}");
        }
        assert_eq!(palette.nearest([0, 0, 255]).color, [0, 0, 255]);
    }
}
