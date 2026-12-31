//! A thing that one can say, as a sentence: where its words stand, and the button that is there only
//! while the pointer is.

use std::rc::Rc;

use dardo_stage::Text;
use objc2_foundation::{NSPoint, NSRect, NSSize};

use super::faces::{Face, GAP, On, State};
use super::look::{ANSWER, PALE, STRESSED, TOUCHED, Theme};
use super::shapes::{area, fill, plate};
use super::signs;
use super::words::Setting;
use crate::page::{First, Phrase, Sign, Style};

/// So much more lights up at its sides, and over and under its words. And the corners of that.
pub const PAD: f64 = 8.0;
pub const OVER: f64 = 5.0;
const ROUND: f64 = 12.0;
/// What stands before the words, and where they begin, whether anything does or not.
const SIGN: f64 = 18.0;
const WORDS: f64 = SIGN + GAP;
/// How high its button is.
const BUTTON: f64 = 26.0;

/// What of it is large, and the sentence.
struct Set {
    large: Option<Rc<Text>>,
    told: Text,
}

impl Set {
    /// `room`: from what stands before the words to the end of the row.
    fn new(phrase: &Phrase, room: f64, theme: Theme) -> Set {
        let room = room - WORDS;
        // The button never lies on words.
        let beside = button(phrase).map_or(room, |(_, size)| room - size.width - GAP);
        let large = phrase.is_large.then(|| {
            let setting = Setting::of(Style::Head).inked(STRESSED).wrapped(true);
            setting.text(&phrase.says, beside, theme)
        });
        let room = if phrase.is_large { room } else { beside };
        let told = told(&phrase.parts(), room, theme);
        Set { large, told }
    }

    fn height(&self) -> f64 {
        self.over() + self.told.size().height
    }

    fn over(&self) -> f64 {
        self.large.as_ref().map_or(0.0, |large| large.size().height)
    }
}

/// How high it is in a row with so much room.
pub fn height(phrase: &Phrase, room: f64) -> f64 {
    Set::new(phrase, room, Theme::default()).height()
}

/// A sentence that needs two lines goes on after its colon in the second one, if that makes no more of
/// them.
fn told(parts: &[(&str, bool)], room: f64, theme: Theme) -> Text {
    let setting = Setting::of(Style::Body).inked(ANSWER).wrapped(true);
    let set = |parts: &[(&str, bool)]| setting.told(parts, room, theme);
    let usual = set(parts);
    let high = usual.size().height;
    if high <= setting.pitch() {
        return usual;
    }
    let Some(parts) = in_two(parts) else { return usual };
    let two = set(&parts);
    if two.size().height > high { usual } else { two }
}

/// With a line that ends after the first colon that is not among the words that somebody says.
fn in_two<'a>(parts: &[(&'a str, bool)]) -> Option<Vec<(&'a str, bool)>> {
    let colon = |(place, (part, is_said)): (usize, &(&'a str, bool))| {
        let at = [": ", "："]
            .into_iter()
            .filter_map(|colon| Some(part.find(colon)? + colon.len()));
        at.min().filter(|_| !is_said).map(|at| (place, part.split_at(at)))
    };
    let (place, (before, after)) = parts.iter().enumerate().find_map(colon)?;
    let begins = [(before.trim_end(), false), ("\u{2028}", false), (after, false)];
    let all = [&parts[..place], &begins, &parts[place + 1..]].concat();
    Some(all.into_iter().filter(|(part, _)| !part.is_empty()).collect())
}

pub fn draw(phrase: &Phrase, whole: NSRect, state: State) {
    let theme = state.theme;
    let button = place(phrase, whole).filter(|_| state.is_near);
    if button.is_some() {
        fill(&plate(whole, ROUND), TOUCHED);
    }
    let [left, top] = [whole.origin.x + PAD, whole.origin.y + OVER];
    let sign = match phrase.first {
        First::Nothing => None,
        First::Ring => Some((Sign::Ring, PALE)),
        First::Tick(_) => Some((Sign::Tick, ANSWER)),
        First::Sign(sign, _) => Some((sign, PALE)),
    };
    if let Some((sign, ink)) = sign {
        signs::draw(sign, area(left, top, SIGN, first_line(phrase)), SIGN, ink);
    }
    let set = Set::new(phrase, whole.size.width - 2.0 * PAD, theme);
    if let Some(large) = &set.large {
        large.paint(NSPoint::new(left + WORDS, top));
    }
    set.told.paint(NSPoint::new(left + WORDS, top + set.over()));
    if let Some((on, place)) = button {
        // All of the row is lit already.
        let state = State {
            is_near: false,
            ..state
        };
        Face::Plain.draw(place, &on, state);
    }
}

fn first_line(phrase: &Phrase) -> f64 {
    let style = if phrase.is_large { Style::Head } else { Style::Body };
    Setting::of(style).pitch()
}

/// What is on the button, and how large that is.
fn button(phrase: &Phrase) -> Option<(On, NSSize)> {
    let (title, _) = phrase.tries.as_ref()?;
    let on = On {
        words: title.clone(),
        ..On::default()
    };
    let width = Face::Plain.size(&on).width;
    Some((on, NSSize::new(width, BUTTON)))
}

/// Where the one is that is there while the pointer is: at the end of the first line.
pub fn place(phrase: &Phrase, whole: NSRect) -> Option<(On, NSRect)> {
    let (on, NSSize { width, height }) = button(phrase)?;
    let middle = whole.origin.y + OVER + first_line(phrase) / 2.0;
    let place = area(whole.max().x - PAD - width, middle - height / 2.0, width, height);
    Some((on, place))
}

#[cfg(test)]
mod tests {
    use dardo_language::Written;

    use super::*;
    use crate::own::Own;
    use crate::page::{Tiles, phrase};
    use crate::pages::say;
    use crate::shown::Body;

    /// From what stands before the words to the end of the row, where a kind is open. Beside the day of a
    /// version there is a little more.
    const ROOM: f64 = 468.0;

    /// Of all kinds in that language.
    fn each(language: Written, tell: &mut dyn FnMut(&Phrase)) {
        let view = say::tests::in_language(language);
        for topic in 0..language.texts().learn.groups.len() {
            let own = Own {
                topic: Some(topic),
                ..Own::default()
            };
            let Body::Tiles(Tiles {
                open: Some((_, page)), ..
            }) = say::body(&view, &own)
            else {
                panic!("{topic} opens");
            };
            say::tests::lines(&page).into_iter().for_each(&mut *tell);
        }
    }

    #[test]
    fn a_sentence_has_two_lines_at_most_in_every_language() {
        let [large, usual] = [Style::Head, Style::Body].map(|style| Setting::of(style).pitch());
        let mut long = vec![];
        for language in Written::all() {
            each(language, &mut |phrase| {
                let set = Set::new(phrase, ROOM, Theme::default());
                if set.told.size().height > 2.0 * usual || set.over() > large {
                    long.push(format!("{}: {}", language.code(), phrase.heard()));
                }
            });
        }
        assert!(long.is_empty(), "{long:#?}");
    }

    #[test]
    fn a_sentence_goes_on_after_its_colon() {
        let broken = |says: &str, told: &str| {
            let phrase = phrase(says, told);
            let parts = in_two(&phrase.parts())?;
            Some(parts.into_iter().map(|(part, _)| part).collect::<String>())
        };
        let answer = "“Answer Bruno: at six”";
        let told = format!("{answer} with his message in front: writes it there");
        assert_eq!(
            broken(answer, &told).unwrap(),
            format!("{answer} with his message in front:\u{2028}writes it there")
        );
        let chinese = "「停下」工作时：放下正在做的事";
        assert_eq!(
            broken("「停下」", chinese).unwrap(),
            "「停下」工作时：\u{2028}放下正在做的事"
        );
        assert_eq!(
            broken("", "It learns: at 10:30, too").unwrap(),
            "It learns:\u{2028}at 10:30, too"
        );
        assert_eq!(broken("“Undo”", "“Undo” in a text"), None);
    }

    /// It is there only while the pointer is, and nothing moves for it.
    #[test]
    fn no_word_is_under_the_button() {
        let mut tried = 0;
        each(Written::ENGLISH, &mut |phrase| {
            let whole = area(0.0, 0.0, ROOM + 2.0 * PAD, 60.0);
            let Some((_, button)) = place(phrase, whole) else {
                return;
            };
            let set = Set::new(phrase, ROOM, Theme::default());
            let first = set.large.as_deref().unwrap_or(&set.told);
            let ends = PAD + WORDS + first.size().width;
            assert!(ends < button.min().x, "{}: {ends} {button:?}", phrase.told);
            assert_eq!(button.max().x, whole.max().x - PAD);
            tried += 1;
        });
        assert!(tried > 5);
    }
}
