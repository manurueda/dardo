//! For tests: what is shown, as somebody who looks at the screen can tell it.

#[cfg(target_os = "macos")]
mod this_mac;

use std::borrow::Cow;
use std::time::{Duration, Instant};

use dardo_language::texts;
use dardo_protocol::brain::{PlanUpdated, StepWhy};
use dardo_system::Point;

use crate::answer::plain;
use crate::choices::TextSize;
use crate::colour::{self, Colour};
use crate::keys::{Cap, Keys};
use crate::list::{Kind, List, Part, Step};
use crate::notice::Stops;
use crate::payment::Came;
use crate::scene::Scene;
use crate::shape::Shape;
#[cfg(target_os = "macos")]
pub use crate::shot::Shot;
use crate::small::Sight;
#[cfg(all(target_os = "macos", feature = "testing"))]
pub use this_mac::{Film, FilmLooks};
#[cfg(target_os = "macos")]
pub use this_mac::{icon, logo};

/// A list as the brain sends it. `+`: the user asked for that part while the
/// agent was at something else. `-`: nobody does it.
pub fn to_do(steps: &[&str], done: usize) -> PlanUpdated {
    let begin_with = |mark| {
        let places = steps.iter().enumerate();
        places
            .filter(move |(_, step)| step.starts_with(mark))
            .map(|(place, _)| place)
    };
    let skipped = |step| StepWhy {
        step,
        ..StepWhy::default()
    };
    PlanUpdated {
        added: begin_with('+').collect(),
        skipped: begin_with('-').map(skipped).collect(),
        steps: steps
            .iter()
            .map(|step| step.trim_start_matches(['+', '-']).into())
            .collect(),
        done,
        ..PlanUpdated::default()
    }
}

/// How one stops what goes by itself.
pub const SAY_CANCEL: Stops = Stops {
    how: ["Say ", " to cancel"],
    by: Cow::Borrowed("“cancel”"),
    key: None,
    done: "Canceled",
};

/// The same while nobody hears them.
pub fn press_esc() -> Stops {
    Stops {
        how: ["Press ", " to cancel"],
        by: "Esc".into(),
        key: Some(Cap {
            sign: None,
            name: "esc".into(),
        }),
        ..SAY_CANCEL
    }
}

/// How well two colours can be told apart, from 1 to 21, as WCAG counts it.
pub fn contrast(this: u32, that: u32) -> f64 {
    colour::contrast(Colour::hex(this), Colour::hex(that))
}

/// What somebody who looks at the screen can tell, for tests.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Read {
    /// The user does not want the companion all the time, and nothing calls it.
    pub is_hidden: bool,
    /// What it is doing, in a word, or what the question is about. Empty:
    /// nothing.
    pub pill: String,
    /// All of it, also while its letters still come.
    pub bubble: Option<String>,
    /// The keys that are seen in it, in place of what they are called.
    pub keys: Option<Keys>,
    /// What the user can do next, also while something else is said.
    pub hint: Option<String>,
    /// What the question is about.
    pub asks: Option<String>,
    /// What its two buttons say: a no, and a yes.
    pub answers: Option<[&'static str; 2]>,
    /// What it does by itself after a while, and how to stop that.
    pub notice: Option<(String, String)>,
    /// What the card of a payment shows: "asks", "counts", "pays", "paid", "cancelled",
    /// "failed", or "goes" when nobody can tell. `None`: there is no card.
    pub payment: Option<&'static str>,
    /// How long the question or the notice waits still.
    pub left: Option<Duration>,
    /// There is a sign that there is no internet.
    pub is_offline: bool,
    /// The parts of what the agent does, and how many are done.
    pub plan: Option<(Vec<String>, usize)>,
    /// What the user has to do, on its card, and whether that is done.
    pub to_do: Option<Vec<(String, bool)>>,
    /// What is small in the corner while its card is not there.
    pub small: Option<String>,
    /// What somebody does first, and whether they have.
    pub first_steps: Option<Vec<(String, bool)>>,
    /// What the user can do to try what is new, and whether they have.
    pub whats_new: Option<Vec<(String, bool)>>,
    /// How they can talk to it, as it says there while nobody hears them.
    pub talk: Option<String>,
    /// The picture of the screen that went into the clipboard.
    pub copied: Option<Vec<u8>>,
    /// How many drawings there are.
    pub drawings: usize,
    /// What did not work, and what was tried for it, a line for each.
    pub failed: Option<String>,
    /// Where the companion was sent.
    pub goes_to: Option<Point>,
    /// How loud the user speaks.
    pub voice: f64,
    /// How large the letters are.
    pub text_size: TextSize,
}

impl Scene {
    pub fn read(&self, now: Instant) -> Read {
        let is_hidden = !self.choices.companion && !self.is_called(now);
        Read {
            is_hidden,
            pill: match &self.question {
                Some(question) => question.asks.about.clone(),
                None if is_hidden => String::new(),
                None => self.moods.at(now).says(texts(self.choices.shown_in)).to_owned(),
            },
            bubble: self.speech(now).map(|bubble| bubble.text.clone()),
            keys: (self.speech(now))
                .and_then(|bubble| bubble.named.as_ref())
                .map(|named| named.keys.clone()),
            hint: self.hint.as_ref().map(|hint| hint.text.clone()),
            asks: self.question.as_ref().map(|question| question.asks.about.clone()),
            answers: (self.question.as_ref()).map(|question| [question.asks.no, question.asks.yes]),
            notice: (self.notice.as_ref()).map(|notice| (notice.about.clone(), notice.stops.in_words())),
            payment: self.paying(now).map(|paying| match paying.end(now) {
                Some((Came::Paid, _)) => "paid",
                Some((Came::Cancelled, _)) => "cancelled",
                Some((Came::Failed, _)) => "failed",
                Some((Came::Unknown, _)) => "goes",
                None if !paying.is_asked(now) => "pays",
                None if paying.stops.is_some() => "counts",
                None => "asks",
            }),
            left: self.wait().and_then(|wait| wait.left(now)),
            is_offline: self.offline().is_some(),
            plan: self.plan.as_ref().and_then(|plan| plan.list(now)).map(|list| {
                let lines = lines(&list);
                let done = lines.iter().filter(|(_, is_done)| *is_done).count();
                (lines.into_iter().map(|(says, _)| says).collect(), done)
            }),
            to_do: self.to_do(now).map(|list| lines(&list)),
            small: self.small(Sight::default(), now).map(|small| {
                let count = small.count.map(|count| format!(" {count}"));
                format!("{}{}", small.says, count.unwrap_or_default())
            }),
            first_steps: (self.first_steps.as_ref())
                .and_then(|first| first.list(now))
                .map(|list| lines(&list)),
            whats_new: self.news(now).map(|list| lines(&list)),
            talk: self.news(now).and_then(|list| match list.kind {
                Kind::News { talk, .. } => talk.map(|talk| talk.text.concat()),
                _ => None,
            }),
            copied: (self.copied.as_ref())
                .filter(|copied| !copied.life.is_gone(now))
                .map(|copied| copied.picture.to_vec()),
            drawings: self.marks.iter().filter(|mark| !mark.life.is_gone(now)).count(),
            failed: (self.card(now).filter(|mark| mark.drawing.shape == Shape::Failure))
                .map(|mark| plain(&mark.drawing.words)),
            goes_to: self.trip.as_ref().and_then(|trip| trip.to),
            voice: self.voice,
            text_size: self.choices.text_size,
        }
    }
}

/// Each line of it, and whether that is done.
fn lines(list: &List) -> Vec<(String, bool)> {
    let line = |step: &Step| (step.says.to_owned(), step.part == Part::Done);
    list.steps.iter().map(line).collect()
}

#[cfg(test)]
pub(crate) use lines::{drawing, drawn, line};

/// Lines of the agent, as the brain sends them.
#[cfg(test)]
mod lines {
    use std::time::Instant;

    use dardo_lines::testing::{element, line_on};
    use dardo_lines::{Command, Verb, drawing};
    use dardo_system::testing::FakeDesk;
    use dardo_system::{Desk, Display, Mapping};

    use crate::choices::Choices;
    use crate::landing::Landing;
    use crate::scene::Scene;
    use crate::stage::Stage;

    /// A line in the numbers of a picture, or about `#1`, which is a button.
    pub fn line(text: &str) -> Command {
        line_on(text, &element("AXButton", "Save"))
    }

    pub fn drawing(text: &str) -> drawing::Drawing {
        match line(text).verb {
            Verb::Draw(drawing) => drawing,
            other => panic!("{text} draws nothing: {other:?}"),
        }
    }

    /// All of them drawn at once on the first display, in its points.
    pub fn drawn(lines: &[&str], now: Instant) -> (Scene, Display) {
        let desk = FakeDesk::new();
        let display = desk.displays()[0];
        let picture = Mapping {
            width: display.area.w as u32,
            height: display.area.h as u32,
            display: display.id,
            area: display.area,
        };
        let (mut stage, scene) = Stage::new(Choices::default(), now);
        for text in lines {
            let landing = Landing::find(&desk, &line(text), Some(picture), None, None, |_| Vec::new());
            stage.draw(landing, now).unwrap();
        }
        let scene = scene.borrow().clone();
        (scene, display)
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use dardo_protocol::Label;

    use super::*;
    use crate::choices::Choices;
    use crate::stage::Stage;

    #[test]
    fn it_tells_what_is_on_the_screen() {
        let start = Instant::now();
        let at = |seconds: u64| start + Duration::from_secs(seconds);
        let (mut stage, scene) = Stage::new(Choices::default(), start);
        let read = |seconds: u64| scene.borrow().read(at(seconds));
        assert_eq!(read(0), Read::default());

        stage.label(Label::Working, at(0));
        stage.say("Opening it.", at(0));
        stage.fly(Point::new(3.0, 4.0), at(0));
        stage.level(0.5);
        let working = Read {
            pill: "Working".into(),
            bubble: Some("Opening it.".into()),
            goes_to: Some(Point::new(3.0, 4.0)),
            voice: 0.5,
            ..Read::default()
        };
        assert_eq!(read(0), working);
        assert_eq!(read(60).bubble, None, "it is gone by then");

        stage.ask("Press Send", Duration::from_secs(5), at(1));
        let asked = read(1);
        assert_eq!(
            (asked.pill.as_str(), asked.asks.as_deref()),
            ("Press Send", Some("Press Send"))
        );
        stage.notice("Send “Hi” to Ana", SAY_CANCEL, Duration::from_secs(3), at(2));
        let told = Some(("Send “Hi” to Ana".to_owned(), "Say “cancel” to cancel".to_owned()));
        assert_eq!((read(2).asks, read(2).notice), (None, told));
        assert_eq!(read(4).left, Some(Duration::from_secs(1)));
        stage.answered(true, at(2));
        let answered = read(2);
        assert_eq!((answered.pill.as_str(), answered.notice), ("Working", None));
    }

    #[test]
    fn who_does_not_want_the_companion_all_the_time_misses_nothing() {
        let start = Instant::now();
        let read = |companion: bool| {
            let choices = Choices {
                companion,
                ..Choices::default()
            };
            let (mut stage, scene) = Stage::new(choices, start);
            let mut read = vec![scene.borrow().read(start)];
            stage.label(Label::Working, start);
            stage.say("Opening it.", start);
            read.push(scene.borrow().read(start));
            stage.offline(Some("No internet"), start);
            stage.ask("Press Send", Duration::from_secs(5), start);
            read.push(scene.borrow().read(start));
            read
        };
        let (with, without) = (read(true), read(false));
        assert_eq!(with[1..], without[1..]);
        assert_eq!([&with[0], &without[0]].map(|read| read.is_hidden), [false, true]);
    }
}
