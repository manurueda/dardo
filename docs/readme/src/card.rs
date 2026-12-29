//! The card beside what one can say. It is the one that asks before a payment, without its words: its sheet, its lines and
//! its arrow are drawn by the rule of `mac/stage/src/paint/pay_card`. It has no words, so one is enough for all languages.
//!
//! It is an SVG: sharp at every size, and a hundredth of what a film of it would weigh. Light goes out from the arrow, line by
//! line. Whoever wants nothing to move sees it at rest, and so does a program that cannot move it: the file sees to that.

use std::f64::consts::TAU;
use std::fmt::Write;

use crate::stars::{BODY, NEEDLE};

/// What is not the same in the light and in the dark.
struct Look {
    name: &'static str,
    /// The card itself, from its upper left to its lower right.
    sheet: [&'static str; 3],
    /// The light that falls on its upper left.
    light: &'static str,
    lines: [&'static str; 4],
    arrow: [&'static str; 5],
    /// The strip of light across it: where, and how much.
    sheen: &'static [(f64, f64)],
    /// The light on its edge, from the top to the bottom.
    rim: [f64; 3],
    /// How much ink is around that: on a white page the card is as light as what lies around it.
    edge: f64,
}

const LOOKS: [Look; 2] = [
    Look {
        name: "dark",
        sheet: ["#242734", "#14151d", "#0c0d13"],
        light: "#343849",
        lines: ["#ffe2a8", "#ffb648", "#ff8a55", "#f0689e"],
        arrow: ["#fff8e8", "#ffdc93", "#ffb648", "#ff8a55", "#f0689e"],
        sheen: &[(0.1, 0.0), (0.46, 0.1), (0.5, 0.15), (0.54, 0.1), (0.9, 0.0)],
        rim: [0.36, 0.08, 0.18],
        edge: 0.0,
    },
    Look {
        name: "light",
        sheet: ["#fbfcff", "#eceff9", "#d9deee"],
        light: "#ffffff",
        lines: ["#f0a020", "#f08a1e", "#f0693c", "#e0508c"],
        arrow: ["#ffd27a", "#ffb648", "#ff9a42", "#fb7a4c", "#ea5c94"],
        sheen: &[(0.1, 0.0), (0.5, 0.7), (0.9, 0.0)],
        rim: [0.95, 0.35, 0.7],
        edge: 0.15,
    },
];

/// Beside words that take a line each it is as high as it is wide. On a phone they take more, and there it is high and narrow.
struct Shape {
    name: &'static str,
    wide: f64,
    high: f64,
    /// Where the middle of the arrow is, and how large that is.
    arrow: (f64, f64),
    large: f64,
    /// How far it is from one line to the next.
    apart: f64,
}

const SHAPES: [Shape; 2] = [
    Shape {
        name: "card",
        wide: 315.0,
        high: 304.0,
        arrow: (167.0, 152.0),
        large: 82.0,
        apart: 12.5,
    },
    Shape {
        name: "cardphone",
        wide: 136.0,
        high: 400.0,
        arrow: (70.7, 200.0),
        large: 52.0,
        apart: 9.0,
    },
];

/// The box that the arrow is drawn in.
const SIDE: f64 = 28.0;
const ROUND: f64 = 22.0;
/// So many places are on each line.
const PLACES: u32 = 180;
/// The light is at the next line after so many seconds, and begins anew after so many lines.
const BEAT: f64 = 0.08;
const WAVE: u32 = 32;

/// The files of it, each with its place.
pub fn files() -> impl Iterator<Item = (String, String)> {
    SHAPES.iter().flat_map(|shape| {
        LOOKS.iter().map(move |look| {
            let place = format!("assets/readme/{}-{}.svg", shape.name, look.name);
            (place, draw(shape, look))
        })
    })
}

fn draw(shape: &Shape, look: &Look) -> String {
    let Shape { wide, high, large, .. } = *shape;
    let (x, y) = (shape.arrow.0 - large / 2.0, shape.arrow.1 - large / 2.0);
    // The strip of light is smaller on a card that is.
    let grown = (wide / 340.0).min(1.0);
    let sheen = slanted(100.0, (90.0 * grown, high / 2.0), (240.0 * grown, 1.4 * high));
    let edge = |ink: &str, off: f64| {
        let (wide, high, round) = (wide - 2.0 * off, high - 2.0 * off, ROUND - off);
        format!(r#"<rect x="{off}" y="{off}" width="{wide}" height="{high}" rx="{round}" fill="none" {ink}/>"#)
    };
    let around = match look.edge {
        0.0 => edge(r#"stroke="url(#rim)""#, 0.5),
        ink => {
            edge(&format!(r##"stroke="#14151c" stroke-opacity="{ink}""##), 0.5) + &edge(r#"stroke="url(#rim)""#, 1.5)
        }
    };
    let rim: Vec<(f64, f64)> = [0.0, 0.5, 1.0].into_iter().zip(look.rim).collect();
    let light = [
        (0.0, 1.0),
        (0.1, 0.83),
        (0.2, 0.64),
        (0.3, 0.45),
        (0.4, 0.27),
        (0.5, 0.12),
        (0.6, 0.035),
        (0.7, 0.0),
    ];
    format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="{wide}" height="{high}" viewBox="0 0 {wide} {high}">
<!-- Made by `cargo run -p dardo-readme`, and drawn in docs/readme/src/card.rs. -->
<style>
#lines path {{ opacity: .5 }}
@media (prefers-reduced-motion: no-preference) {{
#lines path {{ animation: goes-out {lasts:.2}s step-end infinite }}
#arrow {{ animation: sways {lasts:.2}s step-end infinite }}
}}
@keyframes goes-out {{ {goes_out}}}
@keyframes sways {{ {sways}}}
</style>
<defs><clipPath id="round"><rect width="{wide}" height="{high}" rx="{ROUND}"/></clipPath>
<linearGradient id="sheet" {sheet_goes}>{sheet}</linearGradient>
<radialGradient id="light" cx="0" cy="0" r="1" gradientUnits="userSpaceOnUse" gradientTransform="translate({light_x:.1} {light_y:.1}) scale({light_wide:.1} {light_high:.1})">{light}</radialGradient>
<linearGradient id="gold" x1="{gold}" y1="0" x2="{tenths_wide}" y2="{tenths_high}" gradientUnits="userSpaceOnUse">{lines}</linearGradient>
<linearGradient id="sheen" {sheen}>{sheen_is}</linearGradient>
<linearGradient id="body" x1="2.8" y1="2.8" x2="23.8" y2="23.8" gradientUnits="userSpaceOnUse">{arrow}</linearGradient>
<linearGradient id="rim" x2="0" y2="1">{rim}</linearGradient></defs>
<g clip-path="url(#round)"><rect width="{wide}" height="{high}" fill="url(#sheet)"/><rect width="{wide}" height="{high}" fill="url(#light)"/>
<g id="lines" transform="scale(.1)" fill="none" stroke="url(#gold)" stroke-width="10">{echo}</g>
<rect width="{wide}" height="{high}" fill="url(#sheen)"/>
<g id="arrow"><g transform="translate({x:.1} {y:.1}) scale({times:.3})"><path d="{BODY}" fill="url(#body)"/><path d="{NEEDLE}" fill="#fff"/></g></g></g>
{around}
</svg>
"##,
        lasts = BEAT * f64::from(WAVE),
        goes_out = beats(|beat| format!("opacity:{:.2}", 0.24 + 0.76 * lit(beat))),
        sways = beats(|beat| {
            let by = 1.6 * large / 60.0 * (TAU * f64::from(beat) / f64::from(WAVE)).sin();
            format!("transform:translate({by:.1}px,{by:.1}px)")
        }),
        sheet_goes = slanted(158.0, (wide / 2.0, high / 2.0), (wide, high)),
        sheet = colours([0.0, 0.52, 1.0].into_iter().zip(look.sheet)),
        light_x = 0.08 * wide,
        light_y = -0.1 * high,
        light_wide = 0.9 * wide,
        light_high = 1.2 * high,
        light = fades(look.light, &light),
        gold = 2.0 * wide,
        tenths_wide = 10.0 * wide,
        tenths_high = 10.0 * high,
        lines = colours((0..).map(|n| f64::from(n) / 3.0).zip(look.lines)),
        sheen_is = fades("#fff", look.sheen),
        arrow = colours((0..).map(|n| f64::from(n) / 4.0).zip(look.arrow)),
        rim = fades("#fff", &rim),
        echo = lines(shape),
        times = large / SIDE,
    )
}

/// What moves is at another place on each beat, and in between nothing has to be drawn again.
fn beats(is: impl Fn(u32) -> String) -> String {
    (0..WAVE)
        .map(|beat| format!("{}%{{{}}}", 100.0 * f64::from(beat) / f64::from(WAVE), is(beat)))
        .collect()
}

/// How much of the light is on a line so many beats after it got there. On the last beat it is almost there again.
fn lit(beat: u32) -> f64 {
    match WAVE - beat {
        1 => (-(1.0f64 / 0.8).powi(2)).exp(),
        _ => (-f64::from(beat) / 5.5).exp(),
    }
}

/// A light that goes across a box at an angle, as in a style sheet: both its ends are level with a corner.
fn slanted(degrees: f64, (x, y): (f64, f64), (wide, high): (f64, f64)) -> String {
    let (sin, cos) = degrees.to_radians().sin_cos();
    let half = ((wide * sin).abs() + (high * cos).abs()) / 2.0;
    let [x1, y1, x2, y2] = [x - half * sin, y + half * cos, x + half * sin, y - half * cos];
    format!(r#"x1="{x1:.1}" y1="{y1:.1}" x2="{x2:.1}" y2="{y2:.1}" gradientUnits="userSpaceOnUse""#)
}

fn colours(all: impl Iterator<Item = (f64, &'static str)>) -> String {
    let stop = |(at, colour)| format!(r#"<stop offset="{at:.2}" stop-color="{colour}"/>"#);
    all.map(stop).collect()
}

fn fades(colour: &str, all: &[(f64, f64)]) -> String {
    let stop =
        |(at, much): &(f64, f64)| format!(r#"<stop offset="{at}" stop-color="{colour}" stop-opacity="{much}"/>"#);
    all.iter().map(stop).collect()
}

/// The lines around the arrow, as far out as one sees any of them: the farther out, the fainter, and the later the light is there.
fn lines(shape: &Shape) -> String {
    let arrow: Vec<(f64, f64)> = along(BODY)
        .map(|(x, y)| (x - SIDE / 2.0, y - SIDE / 2.0))
        .map(|(x, y)| (x * shape.large / SIDE, y * shape.large / SIDE))
        .collect();
    let is_on_it = |(x, y): &(f64, f64)| (0.0..=shape.wide).contains(x) && (0.0..=shape.high).contains(y);
    let line = |n: u32| {
        let places = around(&arrow, shape.apart * f64::from(n + 1));
        let line: Vec<(f64, f64)> = places.map(|(x, y)| (shape.arrow.0 + x, shape.arrow.1 + y)).collect();
        line.iter().any(is_on_it).then(|| {
            let (much, late) = (
                1.0 - 0.62 * f64::from(n) / 34.0,
                BEAT * (f64::from(n) - f64::from(WAVE)),
            );
            format!(
                r#"<path stroke-opacity="{much:.2}" style="animation-delay:{late:.2}s" d="{}"/>"#,
                path(&line)
            )
        })
    };
    (0..).map_while(line).collect()
}

/// Places all along a shape of curves, close together.
fn along(shape: &str) -> impl Iterator<Item = (f64, f64)> {
    let numbers = shape.split(|letter: char| letter.is_alphabetic() || letter == ' ');
    let numbers: Vec<f64> = numbers.filter_map(|number| number.parse().ok()).collect();
    let bends: Vec<(f64, f64)> = numbers.chunks_exact(2).map(|two| (two[0], two[1])).collect();
    (0..bends.len() / 3).flat_map(move |curve| {
        let four: [(f64, f64); 4] = std::array::from_fn(|n| bends[3 * curve + n]);
        (0..60).map(move |step| {
            let (t, left) = (f64::from(step) / 60.0, 1.0 - f64::from(step) / 60.0);
            let share = [left * left * left, 3.0 * left * left * t, 3.0 * left * t * t, t * t * t];
            four.iter().zip(share).fold((0.0, 0.0), |(x, y), (bend, share)| {
                (x + share * bend.0, y + share * bend.1)
            })
        })
    })
}

/// A line around a shape whose middle is at 0, 0: all of it is `out` from the shape.
fn around(shape: &[(f64, f64)], out: f64) -> impl Iterator<Item = (f64, f64)> {
    (0..PLACES).map(move |place| {
        let (sin, cos) = (TAU * f64::from(place) / f64::from(PLACES)).sin_cos();
        // On its way out from the middle one leaves the circles around them at the last of all.
        let leaves = shape.iter().filter_map(|(x, y)| {
            let aside = x * sin - y * cos;
            (aside.abs() <= out).then(|| x * cos + y * sin + (out * out - aside * aside).sqrt())
        });
        let far = leaves.fold(0.0, f64::max);
        (far * cos, far * sin)
    })
}

/// A line as the file has it, in tenths of a point: where it begins, and from each place the way to the next one.
fn path(line: &[(f64, f64)]) -> String {
    let tenths: Vec<[i64; 2]> = line
        .iter()
        .map(|(x, y)| [x, y].map(|at| (10.0 * at).round() as i64))
        .collect();
    let mut path = format!("M{} {}l", tenths[0][0], tenths[0][1]);
    for two in tenths.windows(2) {
        for way in [0, 1].map(|side| two[1][side] - two[0][side]) {
            // A minus tells two numbers apart by itself.
            if way >= 0 && !path.ends_with('l') {
                path.push(' ');
            }
            write!(path, "{way}").unwrap();
        }
    }
    path + "z"
}
