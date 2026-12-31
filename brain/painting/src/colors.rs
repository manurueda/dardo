//! Colors by their names, and how alike two of them look.

use dardo_text::text::lower;

/// Red, green and blue.
pub type Color = [u8; 3];

/// Those of the web, and what else models and paint programs call a color.
#[rustfmt::skip]
const NAMES: &[(&str, u32)] = &[
    ("aliceblue", 0xf0f8ff), ("antiquewhite", 0xfaebd7), ("aqua", 0x00ffff), ("aquamarine", 0x7fffd4),
    ("azure", 0xf0ffff), ("beige", 0xf5f5dc), ("bisque", 0xffe4c4), ("black", 0x000000), ("blanchedalmond", 0xffebcd),
    ("blue", 0x0000ff), ("blueviolet", 0x8a2be2), ("brown", 0x8b4513), ("burlywood", 0xdeb887), ("cadetblue", 0x5f9ea0),
    ("chartreuse", 0x7fff00), ("chocolate", 0xd2691e), ("coral", 0xff7f50), ("cornflowerblue", 0x6495ed),
    ("cornsilk", 0xfff8dc), ("cream", 0xfffdd0), ("crimson", 0xdc143c), ("cyan", 0x00ffff), ("darkblue", 0x00008b),
    ("darkbrown", 0x5c3317), ("darkcyan", 0x008b8b), ("darkgoldenrod", 0xb8860b), ("darkgray", 0x555555),
    ("darkgreen", 0x006400), ("darkgrey", 0x555555), ("darkkhaki", 0xbdb76b), ("darkmagenta", 0x8b008b),
    ("darkolivegreen", 0x556b2f), ("darkorange", 0xff8c00), ("darkorchid", 0x9932cc), ("darkpink", 0xe75480),
    ("darkpurple", 0x4b0082), ("darkred", 0x8b0000), ("darksalmon", 0xe9967a), ("darkseagreen", 0x8fbc8f),
    ("darkslateblue", 0x483d8b), ("darkslategray", 0x2f4f4f), ("darkslategrey", 0x2f4f4f), ("darkturquoise", 0x00ced1),
    ("darkviolet", 0x9400d3), ("darkyellow", 0xb8860b), ("deeppink", 0xff1493), ("deepskyblue", 0x00bfff),
    ("dimgray", 0x696969), ("dimgrey", 0x696969), ("dodgerblue", 0x1e90ff), ("firebrick", 0xb22222),
    ("floralwhite", 0xfffaf0), ("forestgreen", 0x228b22), ("fuchsia", 0xff00ff), ("gainsboro", 0xdcdcdc),
    ("ghostwhite", 0xf8f8ff), ("gold", 0xffd700), ("goldenrod", 0xdaa520), ("gray", 0x808080), ("green", 0x008000),
    ("greenyellow", 0xadff2f), ("grey", 0x808080), ("honeydew", 0xf0fff0), ("hotpink", 0xff69b4),
    ("indianred", 0xcd5c5c), ("indigo", 0x4b0082), ("ivory", 0xfffff0), ("khaki", 0xf0e68c), ("lavender", 0xe6e6fa),
    ("lavenderblush", 0xfff0f5), ("lawngreen", 0x7cfc00), ("lemonchiffon", 0xfffacd), ("lightblue", 0xadd8e6),
    ("lightbrown", 0xc49a6c), ("lightcoral", 0xf08080), ("lightcyan", 0xe0ffff), ("lightgoldenrodyellow", 0xfafad2),
    ("lightgray", 0xd3d3d3), ("lightgreen", 0x90ee90), ("lightgrey", 0xd3d3d3), ("lightorange", 0xffb860),
    ("lightpink", 0xffb6c1), ("lightpurple", 0xc8a2d8), ("lightsalmon", 0xffa07a), ("lightseagreen", 0x20b2aa),
    ("lightskyblue", 0x87cefa), ("lightslategray", 0x778899), ("lightslategrey", 0x778899),
    ("lightsteelblue", 0xb0c4de), ("lightyellow", 0xffffe0), ("lime", 0x00ff00), ("limegreen", 0x32cd32),
    ("linen", 0xfaf0e6), ("magenta", 0xff00ff), ("maroon", 0x800000), ("mediumaquamarine", 0x66cdaa),
    ("mediumblue", 0x0000cd), ("mediumorchid", 0xba55d3), ("mediumpurple", 0x9370db), ("mediumseagreen", 0x3cb371),
    ("mediumslateblue", 0x7b68ee), ("mediumspringgreen", 0x00fa9a), ("mediumturquoise", 0x48d1cc),
    ("mediumvioletred", 0xc71585), ("midnightblue", 0x191970), ("mint", 0x98ff98), ("mintcream", 0xf5fffa),
    ("mistyrose", 0xffe4e1), ("moccasin", 0xffe4b5), ("navajowhite", 0xffdead), ("navy", 0x000080),
    ("oldlace", 0xfdf5e6), ("olive", 0x808000), ("olivedrab", 0x6b8e23), ("orange", 0xffa500), ("orangered", 0xff4500),
    ("orchid", 0xda70d6), ("palegoldenrod", 0xeee8aa), ("palegreen", 0x98fb98), ("paleturquoise", 0xafeeee),
    ("palevioletred", 0xdb7093), ("papayawhip", 0xffefd5), ("peach", 0xffcba4), ("peachpuff", 0xffdab9),
    ("peru", 0xcd853f), ("pink", 0xffb6c1), ("plum", 0xdda0dd), ("powderblue", 0xb0e0e6), ("purple", 0x800080),
    ("rebeccapurple", 0x663399), ("red", 0xff0000), ("rosybrown", 0xbc8f8f), ("royalblue", 0x4169e1),
    ("saddlebrown", 0x8b4513), ("salmon", 0xfa8072), ("sandybrown", 0xf4a460), ("seagreen", 0x2e8b57),
    ("seashell", 0xfff5ee), ("sienna", 0xa0522d), ("silver", 0xc0c0c0), ("skin", 0xffdbac), ("skyblue", 0x87ceeb),
    ("slateblue", 0x6a5acd), ("slategray", 0x708090), ("slategrey", 0x708090), ("snow", 0xfffafa),
    ("springgreen", 0x00ff7f), ("steelblue", 0x4682b4), ("tan", 0xd2b48c), ("teal", 0x008080), ("thistle", 0xd8bfd8),
    ("tomato", 0xff6347), ("turquoise", 0x40e0d0), ("violet", 0xee82ee), ("wheat", 0xf5deb3), ("white", 0xffffff),
    ("whitesmoke", 0xf5f5f5), ("yellow", 0xffff00), ("yellowgreen", 0x9acd32),
];

/// `yellow`, `light blue`, `#c80` or `#cc8800`. `None`: it is no color.
pub fn named(name: &str) -> Option<Color> {
    let name: String = lower(name)
        .chars()
        .filter(|c| c.is_alphanumeric() || *c == '#')
        .collect();
    if let Some(digits) = name.strip_prefix('#') {
        return hex(digits);
    }
    let at = NAMES.binary_search_by(|(known, _)| known.cmp(&name.as_str())).ok()?;
    let [_, color @ ..] = NAMES[at].1.to_be_bytes();
    Some(color)
}

fn hex(digits: &str) -> Option<Color> {
    let read = |digits: &str| u8::from_str_radix(digits, 16).ok();
    let part = |n: usize| match digits.len() {
        // An opacity after it is nothing that a bucket has.
        3 | 4 => digits.get(n..=n).and_then(read).map(|half| half * 17),
        6 | 8 => digits.get(2 * n..2 * n + 2).and_then(read),
        _ => None,
    };
    Some([part(0)?, part(1)?, part(2)?])
}

/// As the eye sees it, more or less: 0 for the same, about 765 for black and white.
pub fn difference(a: Color, b: Color) -> f64 {
    let [red, green, blue] = [0, 1, 2].map(|n| f64::from(a[n]) - f64::from(b[n]));
    let mean = (f64::from(a[0]) + f64::from(b[0])) / 2.0;
    ((2.0 + mean / 256.0) * red * red + 4.0 * green * green + (2.0 + (255.0 - mean) / 256.0) * blue * blue).sqrt()
}

/// How wrong a color of a palette is in the place of another one. First of all it has the same hue: a pink cat is no gray
/// one. A little lighter or darker matters less, and much is as bad: no icing is pink where it is brown.
pub fn mistake(wanted: Color, taken: Color) -> f64 {
    let (wanted, taken) = (Seen::of(wanted), Seen::of(taken));
    if wanted.is_gray() != taken.is_gray() {
        return 1.0 + (wanted.light - taken.light).abs();
    }
    let turned = ((wanted.hue - taken.hue) / 2.0).sin().abs();
    let hue = 2.0 * (wanted.strength * taken.strength).sqrt() * turned;
    // A pale one in the place of a strong one is worse than the other way around.
    let paler = (wanted.strength - taken.strength).max(0.0);
    3.0 * hue + (wanted.strength - taken.strength).abs() + paler + 2.0 * (wanted.light - taken.light).powi(2)
}

/// Whether a swatch of this name can be of this color. A program has its own black, red and yellow. A button that says `Red`
/// and is gray shows no color at all.
pub fn may_look_like(name: Color, shown: Color) -> bool {
    let most = if Seen::of(name).is_gray() { 0.5 } else { 1.0 };
    mistake(name, shown) < most
}

/// A color in Oklab, which is made after what the eye sees.
struct Seen {
    light: f64,
    strength: f64,
    hue: f64,
}

impl Seen {
    fn of(color: Color) -> Seen {
        let [red, green, blue] = color.map(|part| {
            let part = f64::from(part) / 255.0;
            match part <= 0.04045 {
                true => part / 12.92,
                false => ((part + 0.055) / 1.055).powf(2.4),
            }
        });
        let long = (0.412_221_470_8 * red + 0.536_332_536_3 * green + 0.051_445_994_9 * blue).cbrt();
        let middle = (0.211_903_498_2 * red + 0.680_699_545_1 * green + 0.107_396_956_6 * blue).cbrt();
        let short = (0.088_302_461_9 * red + 0.281_718_837_6 * green + 0.629_978_700_5 * blue).cbrt();
        let a = 1.977_998_495_1 * long - 2.428_592_205_0 * middle + 0.450_593_709_9 * short;
        let b = 0.025_904_037_1 * long + 0.782_771_766_2 * middle - 0.808_675_766_0 * short;
        Seen {
            light: 0.210_454_255_3 * long + 0.793_617_785_0 * middle - 0.004_072_046_8 * short,
            strength: a.hypot(b),
            hue: b.atan2(a),
        }
    }

    fn is_gray(&self) -> bool {
        self.strength < 0.03
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_color_has_a_name_or_a_number() {
        assert!(NAMES.is_sorted_by(|a, b| a.0 < b.0));
        for (name, color) in [
            ("yellow", Some([255, 255, 0])),
            ("Light Blue", Some([173, 216, 230])),
            ("dark-brown", Some([0x5c, 0x33, 0x17])),
            ("#f4C04e", Some([0xf4, 0xc0, 0x4e])),
            ("#c80", Some([0xcc, 0x88, 0])),
            ("#c80a55ff", Some([0xc8, 0x0a, 0x55])),
            ("#c80a5", None),
            ("#gggggg", None),
            ("Pencil", None),
            ("", None),
        ] {
            assert_eq!(named(name), color, "{name}");
        }
    }

    #[test]
    fn what_looks_alike_differs_least() {
        let [yellow, cream, black, white] = ["yellow", "cream", "black", "white"].map(|name| named(name).unwrap());
        assert_eq!(difference(yellow, yellow), 0.0);
        assert!((760.0..770.0).contains(&difference(black, white)));
        assert!(difference(cream, white) < difference(yellow, white));
    }

    /// Of the 28 colors that an old palette has.
    #[test]
    fn somebody_would_choose_the_same_one() {
        let palette = [
            "000000", "808080", "800000", "808000", "008000", "008080", "000080", "800080", "808040", "004040",
            "0080ff", "004080", "4000ff", "804000", "ffffff", "c0c0c0", "ff0000", "ffff00", "00ff00", "00ffff",
            "0000ff", "ff00ff", "ffff80", "00ff80", "80ffff", "8080ff", "ff0080", "ff8040",
        ];
        for (name, chosen) in [
            ("yellow", "ffff00"),
            ("gold", "ffff00"),
            ("brown", "804000"),
            ("dark brown", "804000"),
            ("saddlebrown", "804000"),
            ("orange", "ff8040"),
            ("pink", "ff0080"),
            ("hotpink", "ff0080"),
            ("skin", "ffff80"),
            ("light blue", "80ffff"),
            ("sky blue", "80ffff"),
            ("dark green", "008000"),
            ("forest green", "008000"),
            ("light green", "00ff80"),
            ("dark red", "800000"),
            ("crimson", "ff0000"),
            ("light gray", "c0c0c0"),
            ("dark gray", "808080"),
            ("ivory", "ffffff"),
            ("#222222", "000000"),
        ] {
            assert_eq!(nearest(name, &palette), chosen, "{name}");
        }
    }

    /// The 12 that another program shows, as a compressed picture has them.
    #[test]
    fn no_dark_color_stands_for_a_light_one() {
        let palette = [
            "000000", "7b5347", "f74136", "fd9800", "ffe941", "70ff06", "fffffb", "9d9f9e", "4baf59", "80d8fc",
            "2b63f8", "9929af",
        ];
        for (name, chosen) in [
            ("pink", "f74136"),
            ("brown", "7b5347"),
            ("cream", "ffe941"),
            ("light blue", "80d8fc"),
            ("dark green", "4baf59"),
        ] {
            assert_eq!(nearest(name, &palette), chosen, "{name}");
        }
    }

    fn nearest<'a>(name: &str, palette: &[&'a str]) -> &'a str {
        let wanted = named(name).unwrap();
        let far = |other: &&str| mistake(wanted, named(&format!("#{other}")).unwrap());
        palette
            .iter()
            .copied()
            .min_by(|a, b| far(a).total_cmp(&far(b)))
            .unwrap()
    }
}
