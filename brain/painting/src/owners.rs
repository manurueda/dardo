//! Which shape gives its color to what hangs together.

use std::collections::HashMap;

/// For each area, by its number, the shape that gets it, or 0. `areas` and `shapes`: of each pixel, and 0 is none.
/// Most of the area is of that shape. Where still more of it is of none, a little of the shape lies beyond its line. Only
/// when most of the shape is there the line has a gap, and a try tells.
pub fn owners(areas: &[usize], shapes: &[u16]) -> Vec<u16> {
    let mut sizes: HashMap<(usize, u16), usize> = HashMap::new();
    let mut all: HashMap<u16, usize> = HashMap::new();
    for (area, shape) in areas.iter().zip(shapes) {
        *sizes.entry((*area, *shape)).or_default() += 1;
        *all.entry(*shape).or_default() += 1;
    }
    let mut shares: Vec<_> = sizes
        .iter()
        .filter(|((area, shape), _)| *area > 0 && *shape > 0)
        .map(|(both, size)| (*size, *both))
        .collect();
    // The largest is the last, and that one stays.
    shares.sort_unstable();
    let mut owners = vec![0; areas.iter().max().map_or(1, |most| most + 1)];
    for (size, (area, shape)) in shares {
        let of_none = sizes.get(&(area, 0)).copied().unwrap_or_default();
        let is_beyond = of_none > size && 2 * size < all[&shape];
        owners[area] = if is_beyond { 0 } else { shape };
    }
    owners
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_that_hangs_together_gets_the_color_of_most_of_it() {
        // Area 1 is of shape 1 and a little of 2, area 2 the other way around, and area 3 is of none.
        let areas = [0, 1, 1, 1, 1, 2, 2, 2, 3, 3, 3];
        let shapes = [1, 1, 1, 1, 2, 2, 2, 1, 0, 0, 1];
        assert_eq!(owners(&areas, &shapes), [0, 1, 2, 0]);
        // The rest of shape 1 has its color by now, or all of it is open to what is around it.
        assert_eq!(owners(&[0, 0, 0, 1, 1, 1], &[1, 1, 1, 0, 0, 1]), [0, 0]);
        assert_eq!(owners(&[1, 1, 1], &[0, 0, 1]), [0, 1]);
        assert_eq!(owners(&[0, 0], &[1, 1]), [0]);
    }
}
