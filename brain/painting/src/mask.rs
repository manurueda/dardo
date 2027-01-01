//! Pixels of a picture, each of them on or off.

use dardo_lines::Point;
use dardo_lines::outline::Spot;

#[derive(Debug, Clone)]
pub struct Mask {
    width: usize,
    height: usize,
    on: Vec<bool>,
}

/// The pixels inside of a line that closes, by their places in a mask.
pub struct Shape(Vec<usize>);

/// Pixels that are on, each beside another one of them.
pub struct Part {
    pub size: usize,
    /// How far its middle is from what is off, in steps across and down.
    pub depth: u32,
    pub deepest: Spot,
}

impl Mask {
    pub fn empty(width: usize, height: usize) -> Mask {
        Mask {
            width,
            height,
            on: vec![false; width * height],
        }
    }

    /// Another one of this size.
    pub fn like(&self, is_on: impl Fn(usize) -> bool) -> Mask {
        Mask {
            on: (0..self.on.len()).map(is_on).collect(),
            ..*self
        }
    }

    pub fn is_as_large(&self, width: usize, height: usize) -> bool {
        (self.width, self.height) == (width, height)
    }

    pub fn is_empty(&self) -> bool {
        !self.on.contains(&true)
    }

    pub fn is_on(&self, pixel: usize) -> bool {
        self.on[pixel]
    }

    pub fn has(&self, (x, y): Spot) -> bool {
        self.pixel_at(x.round(), y.round()).is_some_and(|pixel| self.on[pixel])
    }

    pub fn pixel_at(&self, x: f64, y: f64) -> Option<usize> {
        let is_there = x >= 0.0 && y >= 0.0 && x < self.width as f64 && y < self.height as f64;
        is_there.then(|| y as usize * self.width + x as usize)
    }

    pub fn at(&self, pixel: usize) -> Point {
        ((pixel % self.width) as i64, (pixel / self.width) as i64)
    }

    fn place(&self, pixel: usize) -> Spot {
        ((pixel % self.width) as f64, (pixel / self.width) as f64)
    }

    pub fn set(&mut self, pixel: usize, is_on: bool) {
        self.on[pixel] = is_on;
    }

    pub fn add(&mut self, shape: &Shape) {
        shape.0.iter().for_each(|&pixel| self.on[pixel] = true);
    }

    pub fn dot(&mut self, (x, y): Spot, radius: f64) {
        let around = |middle: f64| (middle - radius).ceil() as i64..=(middle + radius).floor() as i64;
        for row in around(y) {
            for column in around(x) {
                let (column, row) = (column as f64, row as f64);
                if (column - x).hypot(row - y) <= radius
                    && let Some(pixel) = self.pixel_at(column, row)
                {
                    self.on[pixel] = true;
                }
            }
        }
    }

    /// What is inside of a line through these places, as much of it as the picture has. Where the line goes around
    /// twice is inside, too.
    pub fn shape(&self, places: impl Iterator<Item = Spot>) -> Shape {
        let places: Vec<Spot> = places.collect();
        let mut crossed: Vec<Vec<(f64, i32)>> = vec![vec![]; self.height];
        let last = places.last().copied();
        for (from, to) in last
            .into_iter()
            .chain(places.iter().copied())
            .zip(places.iter().copied())
        {
            let (top, bottom) = (from.1.min(to.1), from.1.max(to.1));
            let turns = if to.1 > from.1 { 1 } else { -1 };
            let rows = top.ceil().max(0.0) as usize..(bottom.ceil().max(0.0) as usize).min(self.height);
            for row in rows {
                let share = (row as f64 - from.1) / (to.1 - from.1);
                crossed[row].push((from.0 + (to.0 - from.0) * share, turns));
            }
        }
        let mut pixels = vec![];
        for (row, crossed) in crossed.iter_mut().enumerate() {
            crossed.sort_by(|a, b| a.0.total_cmp(&b.0));
            let mut turns = 0;
            for pair in crossed.windows(2) {
                turns += pair[0].1;
                if turns != 0 {
                    let begins = pair[0].0.ceil().max(0.0) as usize;
                    let ends = ((pair[1].0.floor() + 1.0).max(0.0) as usize).min(self.width);
                    pixels.extend((begins..ends).map(|column| row * self.width + column));
                }
            }
        }
        // One that two of its stretches end on.
        pixels.sort_unstable();
        pixels.dedup();
        Shape(pixels)
    }

    /// For each pixel, how many steps across and down it is to the next one that is off. Nothing beyond the edge is on.
    fn depths(&self) -> Vec<u32> {
        let mut depths = vec![0; self.on.len()];
        let step = |depths: &[u32], x: usize, y: usize, across: bool, back: bool| {
            let there = match (across, back) {
                (true, true) => x.checked_sub(1).map(|x| (x, y)),
                (true, false) => Some((x + 1, y)).filter(|_| x + 1 < self.width),
                (false, true) => y.checked_sub(1).map(|y| (x, y)),
                (false, false) => Some((x, y + 1)).filter(|_| y + 1 < self.height),
            };
            there.map_or(0, |(x, y)| depths[y * self.width + x])
        };
        for pixel in (0..self.on.len()).filter(|&pixel| self.on[pixel]) {
            let (x, y) = (pixel % self.width, pixel / self.width);
            depths[pixel] = 1 + step(&depths, x, y, true, true).min(step(&depths, x, y, false, true));
        }
        for pixel in (0..self.on.len()).rev().filter(|&pixel| self.on[pixel]) {
            let (x, y) = (pixel % self.width, pixel / self.width);
            let after = 1 + step(&depths, x, y, true, false).min(step(&depths, x, y, false, false));
            depths[pixel] = depths[pixel].min(after);
        }
        depths
    }

    pub fn parts(&self) -> Vec<Part> {
        let depths = self.depths();
        let mut left = self.on.clone();
        let mut parts = vec![];
        for first in 0..left.len() {
            if !left[first] {
                continue;
            }
            left[first] = false;
            let (mut pixels, mut next) = (vec![first], 0);
            while let Some(&pixel) = pixels.get(next) {
                next += 1;
                for beside in self.beside(pixel) {
                    if left[beside] {
                        left[beside] = false;
                        pixels.push(beside);
                    }
                }
            }
            parts.push(self.part(&pixels, &depths));
        }
        parts
    }

    /// At each pixel, the number of what hangs together there, from 1 on. 0: it is off.
    pub fn numbers(&self) -> Vec<usize> {
        let mut numbers = vec![0; self.on.len()];
        let mut number = 0;
        for first in 0..self.on.len() {
            if !self.on[first] || numbers[first] > 0 {
                continue;
            }
            number += 1;
            numbers[first] = number;
            let mut next = vec![first];
            while let Some(pixel) = next.pop() {
                for beside in self.beside(pixel) {
                    if self.on[beside] && numbers[beside] == 0 {
                        numbers[beside] = number;
                        next.push(beside);
                    }
                }
            }
        }
        numbers
    }

    fn beside(&self, pixel: usize) -> impl Iterator<Item = usize> + use<> {
        let (x, width, end) = (pixel % self.width, self.width, self.on.len());
        let sides = [
            (x > 0).then(|| pixel - 1),
            (x + 1 < width).then(|| pixel + 1),
            pixel.checked_sub(width),
            Some(pixel + width).filter(|&below| below < end),
        ];
        sides.into_iter().flatten()
    }

    fn part(&self, pixels: &[usize], depths: &[u32]) -> Part {
        let depth = pixels.iter().map(|&pixel| depths[pixel]).max().unwrap_or_default();
        let deepest: Vec<Spot> = pixels
            .iter()
            .filter(|&&pixel| depths[pixel] == depth)
            .map(|&pixel| self.place(pixel))
            .collect();
        // Of those that are as deep, the one in the middle.
        let mean = |side: fn(&Spot) -> f64| deepest.iter().map(side).sum::<f64>() / deepest.len() as f64;
        let middle = (mean(|at| at.0), mean(|at| at.1));
        let far = |at: &Spot| (at.0 - middle.0).hypot(at.1 - middle.1);
        let nearest = deepest.iter().copied().min_by(|a, b| far(a).total_cmp(&far(b)));
        Part {
            size: pixels.len(),
            depth,
            deepest: nearest.unwrap_or_default(),
        }
    }

    /// Places that are so many steps away from what is on, all around it, and at most this many.
    pub fn around(&self, steps: u32, most: usize) -> Vec<Spot> {
        let depths = self.like(|pixel| !self.on[pixel]).depths();
        // The edge of the picture counts as on.
        let is_inside = |&(x, y): &Spot| {
            let steps = f64::from(steps);
            x > steps && y > steps && x + steps < self.width as f64 && y + steps < self.height as f64
        };
        let there = (0..depths.len()).filter(|&pixel| depths[pixel] == steps);
        let places: Vec<Spot> = there.map(|pixel| self.place(pixel)).filter(is_inside).collect();
        let apart = places.len().div_ceil(most.max(1)).max(1);
        places.into_iter().step_by(apart).collect()
    }
}

impl Shape {
    pub fn pixels(&self) -> impl Iterator<Item = usize> {
        self.0.iter().copied()
    }

    pub fn size(&self) -> usize {
        self.0.len()
    }

    /// Whether the other one lies in it, but for a bit of its edge.
    pub fn holds(&self, other: &Shape) -> bool {
        let outside = other
            .0
            .iter()
            .filter(|pixel| self.0.binary_search(pixel).is_err())
            .count();
        outside * 50 <= other.size()
    }

    /// How much of it lies on what is on there.
    pub fn share_in(&self, mask: &Mask) -> f64 {
        let on = self.pixels().filter(|&pixel| mask.is_on(pixel)).count();
        on as f64 / self.0.len().max(1) as f64
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `#` is on.
    fn mask(rows: &[&str]) -> Mask {
        let width = rows[0].len();
        Mask {
            width,
            height: rows.len(),
            on: rows.concat().bytes().map(|letter| letter == b'#').collect(),
        }
    }

    fn rows(mask: &Mask) -> Vec<String> {
        let row = |row: &[bool]| row.iter().map(|&on| if on { '#' } else { '.' }).collect();
        mask.on.chunks(mask.width).map(row).collect()
    }

    fn filled(places: &[Spot]) -> Vec<String> {
        let mut mask = Mask::empty(7, 5);
        let shape = mask.shape(places.iter().copied());
        mask.add(&shape);
        rows(&mask)
    }

    #[test]
    fn a_line_that_closes_has_an_inside() {
        let square = [(1.0, 1.0), (4.0, 1.0), (4.0, 3.5), (1.0, 3.5)];
        let inside = [".......", ".####..", ".####..", ".####..", "......."];
        assert_eq!(filled(&square), inside);
        // Either way around.
        assert_eq!(filled(&square.iter().rev().copied().collect::<Vec<_>>()), inside);
        // As much of it as the picture has.
        let large = [(-9.0, 2.0), (99.0, 2.0), (99.0, 99.0), (-9.0, 99.0)];
        assert_eq!(filled(&large), [".......", ".......", "#######", "#######", "#######"]);
        assert_eq!(filled(&[(3.0, 3.0)]), ["......."; 5]);
        assert_eq!(filled(&[]), ["......."; 5]);
    }

    #[test]
    fn where_a_line_goes_around_twice_is_inside_too() {
        let once = [(0.0, 0.0), (6.0, 0.0), (6.0, 4.0), (0.0, 4.0)];
        let twice = [&once[..], &once].concat();
        assert_eq!(filled(&twice), filled(&once));
    }

    #[test]
    fn each_part_says_where_it_is_deepest() {
        let mask = mask(&[
            "#####....", //
            "#####..#.",
            "#####....",
            "#####.###",
            "#####.###",
        ]);
        let parts = mask.parts();
        let said: Vec<_> = parts.iter().map(|part| (part.size, part.depth, part.deepest)).collect();
        assert_eq!(said, [(25, 3, (2.0, 2.0)), (1, 1, (7.0, 1.0)), (6, 1, said[2].2)]);
        assert!((6.0..9.0).contains(&said[2].2.0));
        assert_eq!(mask.share(), 32);
    }

    #[test]
    fn a_dot_is_round_and_what_is_around_it_keeps_its_distance() {
        let mut mask = Mask::empty(40, 40);
        mask.dot((20.0, 20.0), 2.5);
        assert_eq!(mask.share(), 21);
        let around = mask.around(8, 12);
        assert!((8..=12).contains(&around.len()), "{around:?}");
        for (x, y) in around {
            let far = (x - 20.0).hypot(y - 20.0);
            assert!((6.0..11.0).contains(&far), "{x} {y}");
        }
        // The edge of the picture is no ground.
        assert!(Mask::empty(40, 40).around(8, 12).is_empty());
        // Not all of it is there.
        mask.dot((-1.0, 39.5), 2.5);
        assert!(mask.has((0.0, 39.0)) && !mask.has((-1.0, 39.0)));
    }

    impl Mask {
        fn share(&self) -> usize {
            self.on.iter().filter(|on| **on).count()
        }
    }
}
