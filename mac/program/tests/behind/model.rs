//! A model that knows nothing but what its pictures show.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::{Duration, Instant};

use dardo_kernel::model::Turn;
use dardo_kernel::{Conversation, Frame, Model, ModelError, StreamTiming};
use dardo_picture::Picture;
use futures_util::StreamExt;
use futures_util::future::{LocalBoxFuture, ready};
use futures_util::stream::{self, LocalBoxStream};

/// So often it looks again for what it does not find. A picture is there after half a second at most.
const LOOKS: u32 = 12;
/// What it has to hear once no window of the app is left.
const GONE: &str = "shows no window on this desktop any more";

/// So many characters of what it was told say why it is stuck.
const HEARD: usize = 400;

/// Six that no screen mixes up, whatever its profile makes of them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Colour {
    Red,
    Yellow,
    Green,
    Cyan,
    Blue,
    Magenta,
}

impl Colour {
    const ALL: [Colour; 6] = [
        Colour::Red,
        Colour::Yellow,
        Colour::Green,
        Colour::Cyan,
        Colour::Blue,
        Colour::Magenta,
    ];

    /// The lamp of an app in which so many things have happened.
    pub fn after(events: usize) -> Colour {
        [Colour::Red, Colour::Green, Colour::Blue][events % 3]
    }

    pub fn rgb(self) -> [u8; 3] {
        match self {
            Colour::Red => [255, 0, 0],
            Colour::Yellow => [255, 255, 0],
            Colour::Green => [0, 255, 0],
            Colour::Cyan => [0, 255, 255],
            Colour::Blue => [0, 0, 255],
            Colour::Magenta => [255, 0, 255],
        }
    }

    fn is_a_lamp(self) -> bool {
        (0..3).any(|events| Colour::after(events) == self)
    }

    fn of(pixel: &[u8]) -> Option<Colour> {
        let [r, g, b] = [pixel[0], pixel[1], pixel[2]].map(i32::from);
        let (most, least) = (r.max(g).max(b), r.min(g).min(b));
        if most < 150 || most - least < 120 {
            return None;
        }
        // Each is there or not: in the middle between two of the six nobody can say.
        let middle = i32::midpoint(most, least);
        let is_clear = [r, g, b].iter().all(|level| (level - middle).abs() * 6 > most - least);
        let on: [u8; 3] = [r, g, b].map(|level| if level > middle { 255 } else { 0 });
        let named = Colour::ALL.into_iter().find(|colour| colour.rgb() == on);
        named.filter(|_| is_clear)
    }
}

/// One patch of a colour, in the pixels of the picture.
#[derive(Debug, Clone, Copy)]
pub struct Mark {
    pub colour: Colour,
    pub left: usize,
    pub top: usize,
    pub width: usize,
    pub height: usize,
    size: usize,
}

impl Mark {
    pub fn middle(&self) -> (usize, usize) {
        (self.left + self.width / 2, self.top + self.height / 2)
    }
}

/// What one picture shows of ours.
pub struct Marks(Vec<Mark>);

impl Marks {
    /// Every second pixel of every second row is enough.
    const STEP: usize = 2;
    /// Smaller ones are part of a letter or of a picture of somebody else.
    const SMALLEST: usize = 60;

    pub fn of(picture: &Picture) -> Marks {
        let (wide, high) = (picture.width / Self::STEP, picture.height / Self::STEP);
        let colour = |x: usize, y: usize| {
            let at = 3 * Self::STEP * (y * picture.width + x);
            Colour::of(&picture.rgb[at..at + 3])
        };
        let mut left: Vec<Option<Colour>> = (0..high)
            .flat_map(|y| (0..wide).map(move |x| (x, y)))
            .map(|(x, y)| colour(x, y))
            .collect();
        let mut marks = vec![];
        for first in 0..left.len() {
            let Some(colour) = left[first] else { continue };
            left[first] = None;
            let (mut open, mut size) = (vec![first], 0);
            let (mut from, mut to) = ((wide, high), (0, 0));
            while let Some(at) = open.pop() {
                let (x, y) = (at % wide, at / wide);
                size += 1;
                from = (from.0.min(x), from.1.min(y));
                to = (to.0.max(x), to.1.max(y));
                let beside = [
                    (x > 0).then(|| at - 1),
                    (x + 1 < wide).then_some(at + 1),
                    (y > 0).then(|| at - wide),
                    (y + 1 < high).then_some(at + wide),
                ];
                for next in beside.into_iter().flatten() {
                    if left[next] == Some(colour) {
                        left[next] = None;
                        open.push(next);
                    }
                }
            }
            if size >= Self::SMALLEST {
                marks.push(Mark {
                    colour,
                    left: from.0 * Self::STEP,
                    top: from.1 * Self::STEP,
                    width: (to.0 - from.0 + 1) * Self::STEP,
                    height: (to.1 - from.1 + 1) * Self::STEP,
                    size,
                });
            }
        }
        marks.sort_by_key(|mark| mark.left);
        Marks(marks)
    }

    /// From the left.
    pub fn all(&self, colour: Colour) -> impl DoubleEndedIterator<Item = &Mark> {
        self.0.iter().filter(move |mark| mark.colour == colour)
    }

    /// How many things have happened in the app, but for the threes.
    pub fn lamp(&self) -> Option<Colour> {
        let lamps = self.0.iter().filter(|mark| mark.colour.is_a_lamp());
        lamps.max_by_key(|mark| mark.size).map(|mark| mark.colour)
    }
}

/// The lines for what a picture shows. `None`: what they are about is not in it.
pub type Act = Box<dyn Fn(&Marks) -> Option<String>>;

/// One thing that Dardo is asked for, as the model does it.
pub struct Task {
    /// The first line, before there is anything of the app to see.
    pub opens: String,
    /// What it writes then, one reply after another.
    pub acts: Vec<Act>,
    /// The lamp says so when it is done.
    pub lamp: Colour,
    /// No window is left then, and no lamp.
    pub closes: bool,
}

/// What came of one, for the model.
#[derive(Debug, Clone, Default)]
pub struct Saw {
    /// How far it came: with the first line, with each act and with the look at the end.
    pub steps: usize,
    /// How often it looked again for what was not there yet.
    pub again: u32,
    /// What it wrote last, when something of it has to be seen first.
    wrote: String,
    /// So often Dardo did nothing of that: it saw nothing any more, or
    /// something else in that place.
    pub refused: u32,
    /// The longest time from a reply to the next question, and since when it
    /// is this one.
    pub waited: Duration,
    replied: Option<Instant>,
    /// The lamp of the app is in a picture that the model got.
    pub it_is_done: bool,
    /// The pictures were of the app alone.
    pub alone: bool,
    /// The last one, when it was of an app of ours alone.
    pub last: Option<Vec<u8>>,
    /// What it wrote each time, the app that the picture showed alone, and the end of what it was told.
    pub talk: Vec<String>,
}

impl Saw {
    /// What a model does without, and a person waits for.
    pub fn notes(&self) -> String {
        let times = |what: &str, times: u32| (times > 0).then(|| format!("{what} {times} times"));
        let waited = format!("waited {:.1} s", self.waited.as_secs_f64());
        let all = [
            times("looked again", self.again),
            times("refused", self.refused),
            Some(waited),
        ];
        all.into_iter().flatten().collect::<Vec<_>>().join(", ")
    }

    /// Nothing of what it wrote last was done, and a real model writes it again.
    fn is_refused(&self, told: &str) -> bool {
        let line = self.wrote.lines().next().unwrap_or_default();
        // The last time: a conversation has those from before as well.
        let came = told.rmatch_indices(line).find_map(|(at, _)| {
            let after = told[at + line.len()..].split(['\n', ';']).next()?;
            after.rfind(" (").map(|at| &after[at..])
        });
        let is_refused = |came: &str| {
            let whys = [" (error: held", " (error: stale_target"];
            whys.iter().any(|why| came.starts_with(why))
        };
        !line.is_empty() && came.is_some_and(is_refused)
    }
}

#[derive(Default)]
pub struct Sees {
    now: RefCell<Option<(Task, Saw)>>,
    /// It holds a conversation, and is asked nothing step by step.
    pub talks: Cell<bool>,
}

impl Sees {
    pub fn begin(&self, task: Task) {
        self.now.replace(Some((task, Saw::default())));
    }

    pub fn end(&self) -> Saw {
        self.now.take().map(|(_, saw)| saw).unwrap_or_default()
    }

    fn reply(&self, told: &str, frame: Option<&Frame>) -> String {
        let writes = self.writes(told, frame);
        if let Some((_, saw)) = &mut *self.now.borrow_mut() {
            let shows = frame.and_then(|frame| frame.details().as_ref()?.app.clone());
            let end = told.char_indices().rev().take(HEARD).last().map_or(0, |(at, _)| at);
            let waited = saw.replied.map_or(Duration::ZERO, |replied| replied.elapsed());
            saw.talk.push(format!(
                "{writes:?} after {waited:.1?} and {:?}, shown {shows:?}",
                &told[end..]
            ));
            saw.waited = saw.waited.max(waited);
            saw.replied = Some(Instant::now());
        }
        writes
    }

    fn writes(&self, told: &str, frame: Option<&Frame>) -> String {
        let done = |words: &str| match self.talks.get() {
            true => format!("DONE {words}\n"),
            false => format!("done \"{words}\"\n"),
        };
        let mut now = self.now.borrow_mut();
        let Some((task, saw)) = &mut *now else {
            return done("Nobody asked for anything.");
        };
        if saw.steps == 0 {
            saw.steps = 1;
            return task.opens.clone();
        }
        if saw.is_refused(told) {
            saw.steps -= 1;
            saw.refused += 1;
            saw.wrote.clear();
        }
        let is_alone = frame.is_some_and(|frame| frame.details().as_ref().is_some_and(|of| of.app.is_some()));
        // A picture of the screen shows nothing of ours: the user's window covers it. What has these colours there is
        // something of theirs, as in the Dock, and no click may go to it.
        let alone = frame.filter(|_| is_alone);
        let picture = alone.and_then(|frame| Picture::from_jpeg(&frame.jpeg).ok());
        let marks = picture.map_or(Marks(vec![]), |picture| Marks::of(&picture));
        saw.last = alone.map(|frame| frame.jpeg.to_vec());
        let act = task.acts.get(saw.steps - 1);
        let lines = match act {
            Some(act) => act(&marks),
            None => {
                let is_done = match task.closes {
                    true => !is_alone && told.contains(GONE),
                    false => marks.lamp() == Some(task.lamp),
                };
                is_done.then(|| done("It is there."))
            }
        };
        match lines {
            Some(lines) => {
                saw.alone = is_alone;
                saw.it_is_done = act.is_none();
                saw.steps += 1;
                saw.wrote.clone_from(&lines);
                lines
            }
            None if saw.again < LOOKS => {
                saw.again += 1;
                match self.talks.get() {
                    true => "LOOK\n".into(),
                    false => format!("wait {}\n", 300 + saw.again),
                }
            }
            None => done("I do not see it."),
        }
    }
}

impl Model for Sees {
    fn name(&self) -> &'static str {
        "fake:sees"
    }

    fn stream<'a>(&'a self, turn: Turn<'a>) -> LocalBoxStream<'a, Result<String, ModelError>> {
        let told = turn.messages.last().map_or("", |message| &message.content);
        let reply = self.reply(told, turn.shown());
        turn.timing.mark_headers();
        turn.timing.mark_token();
        stream::iter([Ok(reply)]).boxed_local()
    }
}

/// The same one in a conversation: it is told only what is new.
pub struct Talks(pub Rc<Sees>);

impl Conversation for Talks {
    fn name(&self) -> &str {
        "fake:sees"
    }

    fn ready(&mut self) -> LocalBoxFuture<'_, Result<bool, ModelError>> {
        Box::pin(ready(Ok(true)))
    }

    fn ask<'a>(
        &'a mut self,
        text: &'a str,
        images: &'a [Rc<Frame>],
        timing: &'a StreamTiming,
    ) -> LocalBoxStream<'a, Result<String, ModelError>> {
        let reply = self.0.reply(text, images.last().map(|frame| &**frame));
        timing.mark_headers();
        timing.mark_token();
        stream::iter([Ok(reply)]).boxed_local()
    }
}
