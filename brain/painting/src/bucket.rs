//! What a bucket has made of a shape. That is told by what is seen: a program has its own idea of a color, and what was
//! taken for a bucket may be a brush.

use dardo_lines::Point;
use dardo_lines::outline::{Spot, pixel};
use dardo_picture::Picture;

use crate::{BESIDE, Color, Painting, apart, color_at, has_changed, looks_like, middle};

/// So far around a place one looks, in pixels.
const NEAR: i64 = 16;
/// Of what no dot of a brush reaches, one part in so many has changed when it is filled. A line that is wider than it was
/// written may cut off the rest.
const SOME: usize = 4;
/// The pointer hides no more of what no dot reaches, in pixels. Of a place that has less of it, nobody can tell what came.
const POINTER: usize = 120;

/// What has become of a place.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Came {
    Filled,
    /// It has the color of before, because the program did not take the new one.
    Wrong,
    /// Only a dot is there.
    Dotted,
    Nothing,
}

impl Painting {
    /// What has become of this place from one picture to the other. `had`: the color of the program until then.
    pub fn came(&self, [before, now]: [&Picture; 2], at: Spot, color: Color, had: Color) -> Came {
        // The pointer may have lain there, and what is black already does not change.
        let is_open = |place: &Point| color_at(before, *place).is_some_and(|there| !looks_like(there, color));
        let inside: Vec<Point> = self.inside(at).into_iter().filter(is_open).collect();
        let is_new = |place: &Point| has_changed(before, now, *place);
        let new: Vec<Point> = inside.iter().copied().filter(is_new).collect();
        let colors: Vec<Color> = new.iter().filter_map(|place| color_at(now, *place)).collect();
        let [all, some] = [&inside, &new].map(|places| far(places, at));
        let can_tell = all >= POINTER;
        // A small one lies between lines that are mixed into its color. One pixel of it is enough.
        let made = if can_tell {
            middle(colors).into_iter().collect()
        } else {
            colors
        };
        let is = |color: Color| made.iter().any(|there| looks_like(*there, color));
        if made.is_empty() {
            Came::Nothing
        } else if can_tell && some * SOME < all {
            Came::Dotted
        } else if is(color) {
            Came::Filled
        } else if is(had) {
            Came::Wrong
        } else if some >= POINTER {
            Came::Filled
        } else {
            Came::Dotted
        }
    }

    /// Whether so much is seen of the shape there that a dot does not fill it. Of an eye it is not, nor of the glint in it.
    pub fn can_tell(&self, at: Spot) -> bool {
        far(&self.inside(at), at) >= POINTER
    }

    /// What is near of the shape there, but for the pixels beside a line: a compressed picture mixes the two colors. Of the
    /// smallest there is only the place itself.
    fn inside(&self, at: Spot) -> Vec<Point> {
        let shape_at = |(x, y): Point| {
            let there = self.taken.pixel_at(x as f64, y as f64)?;
            (!self.ink.is_on(there)).then(|| self.seen[there])
        };
        let (x, y) = pixel(at);
        let shape = shape_at((x, y));
        let is_inside = |(x, y): &Point| {
            let around = [(0, 0), (1, 0), (-1, 0), (0, 1), (0, -1)];
            shape.is_some() && around.iter().all(|(dx, dy)| shape_at((x + dx, y + dy)) == shape)
        };
        let near = (-NEAR..=NEAR).flat_map(|dy| (-NEAR..=NEAR).map(move |dx| (x + dx, y + dy)));
        let inside: Vec<Point> = near.filter(is_inside).collect();
        if inside.is_empty() { vec![(x, y)] } else { inside }
    }
}

/// So many of these are where no dot reaches.
fn far(places: &[Point], at: Spot) -> usize {
    places.iter().filter(|place| apart(**place, pixel(at)) > BESIDE).count()
}
