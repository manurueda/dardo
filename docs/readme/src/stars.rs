//! The chart at the end of the page: the stars of Dardo on GitHub since the first
//! one. In `docs/readme/stars.txt` each line is an hour, by the clock of the world,
//! and how many stars came in it. `docs/readme/stars.sh` asks GitHub for them. The
//! chart has numbers and days only, so that one is enough for all languages, and it
//! is an SVG: small, and the same to the last byte when nothing is new.

use std::fmt::Write;

/// Hours since the beginning of 1970, and how many stars came in each.
#[derive(Debug, PartialEq)]
pub struct Stars(Vec<(i64, u32)>);

/// What is not the same in the light and in the dark.
struct Look {
    ground: &'static str,
    /// The four lights of the ground, as the cards of the page have them.
    lights: [&'static str; 4],
    glass: &'static str,
    rim: &'static str,
    grid: &'static str,
    quiet: &'static str,
    said: &'static str,
    pill: &'static str,
    shadow: &'static str,
}

const LIGHT: Look = Look {
    ground: "#dfe6fb",
    lights: ["#a9c4ff", "#d5c4ff", "#f6c9ea", "#b5e6f5"],
    glass: "rgba(255,255,255,.78)",
    rim: "#fff",
    grid: "rgba(20,21,28,.10)",
    quiet: "#5b6172",
    said: "#14151c",
    pill: "#fff",
    shadow: "rgba(20,26,60,.20)",
};
const DARK: Look = Look {
    ground: "#10122a",
    lights: ["#1c49d8", "#5a2ad0", "#7a2d8f", "#0a6a8f"],
    glass: "rgba(18,19,28,.80)",
    rim: "rgba(255,255,255,.22)",
    grid: "rgba(255,255,255,.12)",
    quiet: "#a9aebd",
    said: "#f5f6fa",
    pill: "#262834",
    shadow: "rgba(0,0,0,.45)",
};

/// The picture, and where the lines of the chart are in it.
const WIDE: f64 = 830.0;
const HIGH: f64 = 350.0;
const LEFT: f64 = 112.0;
const RIGHT: f64 = 760.0;
const TOP: f64 = 64.0;
const BOTTOM: f64 = 268.0;
/// Beside the last star there is room for the arrow and for the number.
const END: f64 = 640.0;
/// More points than this nobody sees.
const POINTS: i64 = 320;

const BODY: &str = "M3 3C3.26 2.74 3.62 2.63 3.98 2.7C12.16 4.24 19.86 7.65 26.5 12.67C27.16 13.17 27.4 14.06 27.07 14.82C26.73 15.58 25.92 16.02 25.1 15.87C22.21 15.37 19.29 15.04 16.36 14.9C15.97 14.88 15.58 15.02 15.3 15.3C15.02 15.58 14.88 15.97 14.9 16.36C15.04 19.29 15.37 22.21 15.87 25.1C16.02 25.92 15.58 26.73 14.82 27.07C14.06 27.4 13.17 27.16 12.67 26.5C7.65 19.86 4.24 12.16 2.7 3.98C2.63 3.62 2.74 3.26 3 3Z";
const NEEDLE: &str = "M6.39 6.39C8.27 7.42 10.57 9.01 14.72 13.16C20.03 18.48 20.89 20.46 22.8 22.8C20.46 20.89 18.48 20.03 13.16 14.72C9.01 10.57 7.42 8.27 6.39 6.39Z";

impl Stars {
    pub fn read(written: &str) -> Result<Stars, String> {
        let hour = |line: &str| -> Option<(i64, u32)> {
            let (when, many) = line.split_once(' ')?;
            let (day, hour) = when.split_once('T')?;
            let mut parts = day.splitn(3, '-').map(|part| part.parse::<i64>().ok());
            let (year, month, day) = (parts.next()??, parts.next()??, parts.next()??);
            Some((
                24 * days(year, month, day) + hour.parse::<i64>().ok()?,
                many.parse().ok()?,
            ))
        };
        let read = |line: &str| hour(line).ok_or(format!("this is no hour with its stars: {line}"));
        let hours = written.lines().map(read).collect::<Result<Vec<_>, _>>()?;
        if hours.is_empty() || !hours.is_sorted_by(|one, next| one.0 < next.0) {
            return Err("the hours are not there, or not in their order".into());
        }
        Ok(Stars(hours))
    }

    pub fn all(&self) -> u32 {
        self.0.iter().map(|(_, many)| many).sum()
    }

    /// The day of the last one, such as 2026-12-27.
    pub fn until(&self) -> String {
        let (year, month, day) = date(self.end().div_euclid(24));
        format!("{year}-{month:02}-{day:02}")
    }

    /// It begins with the day of the first star.
    fn start(&self) -> i64 {
        self.0[0].0.div_euclid(24) * 24
    }

    fn end(&self) -> i64 {
        self.0[self.0.len() - 1].0
    }

    /// How many there were once an hour was over.
    fn after(&self, hour: i64) -> u32 {
        self.0
            .iter()
            .take_while(|(at, _)| *at <= hour)
            .map(|(_, many)| many)
            .sum()
    }

    pub fn draw(&self, dark: bool) -> String {
        let look = if dark { DARK } else { LIGHT };
        let (start, end) = (self.start(), self.end() + 1);
        let step = round_step(f64::from(self.all()) / 4.0);
        let top = (f64::from(self.all()) / step).ceil() * step;
        let across = |hour: i64| LEFT + (END - LEFT) * (hour - start) as f64 / (end - start) as f64;
        let up = |many: f64| BOTTOM - (BOTTOM - TOP) * many / top;

        let mut marks = String::new();
        let mut many = 0.0;
        while many <= top {
            let y = up(many);
            write!(marks, "<path d=\"M{LEFT} {y:.1}H{RIGHT}\" stroke=\"{}\"/>", look.grid).unwrap();
            write!(
                marks,
                "<text x=\"{:.0}\" y=\"{:.1}\" text-anchor=\"end\">{many}</text>",
                LEFT - 14.0,
                y + 5.0
            )
            .unwrap();
            many += step;
        }
        // No day has its name so close to the next one that they touch.
        let whole = (end - start + 23) / 24;
        let every = (whole + 5) / 6;
        for day in (0..whole).step_by(every as usize) {
            let (_, month, number) = date(start / 24 + day);
            let name = [
                "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
            ][month as usize - 1];
            let x = across(start + 24 * day);
            write!(
                marks,
                "<text x=\"{x:.1}\" y=\"{:.0}\">{number} {name}</text>",
                BOTTOM + 30.0
            )
            .unwrap();
        }

        let mut line = format!("M{LEFT} {BOTTOM}");
        let points = POINTS.min(end - start);
        for point in 1..=points {
            let hour = start + (end - start) * point / points;
            write!(line, "L{:.1} {:.1}", across(hour), up(f64::from(self.after(hour - 1)))).unwrap();
        }
        let (x, y) = (END, up(f64::from(self.all())));
        let number = self.all().to_string();
        let pill = 58.0 + 10.5 * number.len() as f64;
        let light = |i: usize, [x, y, wide, high]: [f64; 4]| {
            format!(
                "<radialGradient id=\"l{i}\" cx=\"0\" cy=\"0\" r=\"1\" gradientUnits=\"userSpaceOnUse\" gradientTransform=\"translate({x} {y}) scale({wide} {high})\"><stop stop-color=\"{colour}\"/><stop offset=\".7\" stop-color=\"{colour}\" stop-opacity=\"0\"/></radialGradient>",
                colour = look.lights[i]
            )
        };
        let lights = [
            [166.0, 0.0, 498.0, 315.0],
            [705.0, 17.0, 415.0, 280.0],
            [124.0, 367.0, 498.0, 280.0],
            [622.0, 367.0, 498.0, 280.0],
        ];
        let lights: String = lights.into_iter().enumerate().map(|(i, at)| light(i, at)).collect();
        let colours: String = ["#E6FBFF", "#58D3FF", "#3F7BFF", "#7C54FF", "#E874D2"]
            .iter()
            .enumerate()
            .map(|(i, colour)| format!("<stop offset=\"{}\" stop-color=\"{colour}\"/>", i as f64 / 4.0))
            .collect();
        format!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" width="{WIDE}" height="{HIGH}" viewBox="0 0 {WIDE} {HIGH}" font-family="-apple-system, BlinkMacSystemFont, 'Segoe UI', 'Noto Sans', Helvetica, Arial, sans-serif">
<!-- Made by `cargo run -p dardo-readme` from docs/readme/stars.txt. -->
<defs>{lights}<linearGradient id="line" x1="{LEFT}" y1="0" x2="{END}" y2="0" gradientUnits="userSpaceOnUse"><stop stop-color="#37b6f6"/><stop offset=".5" stop-color="#3f7bff"/><stop offset="1" stop-color="#7c54ff"/></linearGradient><linearGradient id="under" x1="0" y1="{TOP}" x2="0" y2="{BOTTOM}" gradientUnits="userSpaceOnUse"><stop stop-color="#5a6bff" stop-opacity=".30"/><stop offset="1" stop-color="#5a6bff" stop-opacity=".03"/></linearGradient><linearGradient id="arrow" x1="2.8" y1="2.8" x2="23.8" y2="23.8" gradientUnits="userSpaceOnUse">{colours}</linearGradient><radialGradient id="glow"><stop stop-color="#58d3ff" stop-opacity=".55"/><stop offset=".5" stop-color="#3f7bff" stop-opacity=".16"/><stop offset="1" stop-color="#3f7bff" stop-opacity="0"/></radialGradient><filter id="soft" x="-50%" y="-100%" width="200%" height="400%"><feDropShadow dx="0" dy="10" stdDeviation="12" flood-color="{shadow}"/></filter><clipPath id="round"><rect width="{WIDE}" height="{HIGH}" rx="31"/></clipPath></defs>
<g clip-path="url(#round)"><rect width="{WIDE}" height="{HIGH}" fill="{ground}"/><rect width="{WIDE}" height="{HIGH}" fill="url(#l0)"/><rect width="{WIDE}" height="{HIGH}" fill="url(#l1)"/><rect width="{WIDE}" height="{HIGH}" fill="url(#l2)"/><rect width="{WIDE}" height="{HIGH}" fill="url(#l3)"/></g>
<rect x="36" y="30" width="758" height="290" rx="28" fill="{glass}" stroke="{rim}" stroke-width="1.5" filter="url(#soft)"/>
<g font-size="15" fill="{quiet}">{marks}</g>
<path d="{line}V{BOTTOM}Z" fill="url(#under)"/><path d="{line}" fill="none" stroke="url(#line)" stroke-width="3.2" stroke-linejoin="round" stroke-linecap="round"/>
<circle cx="{glow_x:.1}" cy="{glow_y:.1}" r="46" fill="url(#glow)"/><g transform="translate({x:.1} {y:.1}) scale(1.35)"><path d="{BODY}" fill="url(#arrow)" stroke="#fff" stroke-opacity=".6" stroke-width=".75" stroke-linejoin="round"/><path d="{NEEDLE}" fill="#fff"/></g>
<g transform="translate({pill_x:.1} {pill_y:.1})"><rect width="{pill}" height="42" rx="21" fill="{pill_ground}" stroke="{rim}" stroke-width="1.5" filter="url(#soft)"/><path d="M26 11.2l2.9 6.2 6.8.8-5 4.7 1.3 6.7-6-3.3-6 3.3 1.3-6.7-5-4.7 6.8-.8z" fill="#f7b52c"/><text x="43" y="27.5" font-size="19" font-weight="600" fill="{said}">{number}</text></g>
</svg>
"##,
            shadow = look.shadow,
            ground = look.ground,
            glass = look.glass,
            rim = look.rim,
            quiet = look.quiet,
            said = look.said,
            pill_ground = look.pill,
            glow_x = x + 20.0,
            glow_y = y + 20.0,
            pill_x = x + 34.0,
            pill_y = y + 34.0,
        )
    }
}

/// 1, 2 or 5 and as many zeros as it takes, and at least so much.
fn round_step(least: f64) -> f64 {
    let ten = 10f64.powf(least.max(1.0).log10().floor());
    let steps = [1.0, 2.0, 5.0, 10.0].map(|step| step * ten);
    *steps.iter().find(|step| **step >= least).unwrap_or(&steps[3])
}

/// Days since the beginning of 1970, and back: the calendar begins in March here,
/// so that the day more of a leap year is the last one.
fn days(year: i64, month: i64, day: i64) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let (era, of_era) = (year.div_euclid(400), year.rem_euclid(400));
    let of_year = (153 * ((month + 9) % 12) + 2) / 5 + day - 1;
    era * 146_097 + of_era * 365 + of_era / 4 - of_era / 100 + of_year - 719_468
}

fn date(days: i64) -> (i64, i64, i64) {
    let days = days + 719_468;
    let (era, of_era) = (days.div_euclid(146_097), days.rem_euclid(146_097));
    let year = (of_era - of_era / 1_460 + of_era / 36_524 - of_era / 146_096) / 365;
    let of_year = of_era - (365 * year + year / 4 - year / 100);
    let month = (5 * of_year + 2) / 153;
    let day = of_year - (153 * month + 2) / 5 + 1;
    let month = if month < 10 { month + 3 } else { month - 9 };
    (year + era * 400 + i64::from(month <= 2), month, day)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_is_an_hour_and_its_stars() {
        let stars = Stars::read("2026-12-23T19 15\n2026-12-23T20 26\n2026-12-27T05 1\n").unwrap();
        assert_eq!((stars.all(), stars.until().as_str()), (42, "2026-12-27"));
        assert_eq!(stars.after(stars.0[1].0), 41);
        for wrong in [
            "",
            "2026-12-23 15",
            "2026-12-23T19 many",
            "2026-12-24T01 1\n2026-12-23T19 1",
        ] {
            assert!(Stars::read(wrong).is_err(), "{wrong:?}");
        }
    }

    #[test]
    fn the_calendar_goes_there_and_back() {
        assert_eq!((days(1970, 1, 1), days(2026, 12, 23)), (0, 20_810));
        for day in days(2026, 12, 1)..days(2029, 3, 5) {
            let (year, month, number) = date(day);
            assert_eq!(days(year, month, number), day);
        }
        assert_eq!(date(days(2028, 2, 28) + 1), (2028, 2, 29));
        assert_eq!(date(days(2026, 12, 31) + 1), (2027, 1, 1));
    }

    #[test]
    fn the_lines_of_the_chart_have_round_numbers() {
        let steps = [1.0, 3.0, 41.0, 48.0, 51.0, 250.0, 700.0, 2_600.0].map(round_step);
        assert_eq!(steps, [1.0, 5.0, 50.0, 50.0, 100.0, 500.0, 1_000.0, 5_000.0]);
    }

    #[test]
    fn a_chart_of_a_year_is_as_small_as_one_of_a_week() {
        let of = |hours: i64| {
            let start = 24 * days(2026, 12, 23);
            Stars((0..hours).map(|hour| (start + hour, 3)).collect()).draw(false)
        };
        assert!(of(365 * 24).len() < of(7 * 24).len() * 2);
        for hours in [1, 30, 24 * 40, 24 * 365] {
            let days = of(hours).matches("\">").count();
            assert!(days > 0 && !of(hours).contains("NaN"), "{hours}");
        }
    }
}
