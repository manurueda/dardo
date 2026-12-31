//! What there is in a row besides words, and what happens when the user does
//! something with it.

use std::ops::RangeInclusive;
#[cfg(any(test, feature = "testing"))]
use std::panic::Location;
use std::rc::Rc;

use dardo_app::Settings;
use dardo_app::words::how_often;
use dardo_language::{Around, Written, texts};
use dardo_stage::Still;
use dardo_stage::keys::Keys;

use super::{Lesson, Listen, Mind, Phrase, Place, Sign, Style, Tally};
use crate::own::Own;

/// In seconds: what one says when one says how often.
const OFTEN: [u32; 18] = [
    10, 20, 30, 60, 120, 180, 300, 600, 900, 1200, 1800, 2700, 3600, 7200, 10_800, 21_600, 43_200, 86_400,
];

#[derive(Clone, PartialEq)]
pub struct Control {
    /// What VoiceOver calls it.
    pub name: String,
    pub kind: Kind,
}

#[derive(Clone, PartialEq)]
pub enum Kind {
    Button {
        title: String,
        /// Before the title.
        sign: Option<Sign>,
        look: Look,
        press: Do<()>,
    },
    Switch {
        is_on: bool,
        turn: Do<bool>,
    },
    /// To hear something, and to stop it.
    Play {
        is_on: bool,
        turn: Do<bool>,
    },
    Field {
        text: String,
        /// There while it is empty.
        hint: String,
        /// It looks for something, and what it finds is there while they write.
        finds: bool,
        /// It is for a key: one sees dots.
        is_secret: bool,
        /// What they gave last did not do.
        is_wrong: bool,
        /// They pressed something, and this is what it asks for: they can write at once.
        is_asked: bool,
        typed: Do<String>,
        /// Return.
        entered: Do<()>,
    },
    /// Words that one can change where they stand: they look like words until one does.
    Writes {
        text: String,
        /// There while it is empty.
        hint: String,
        style: Style,
        lines: Lines,
        typed: Do<String>,
        entered: Do<()>,
    },
    Choice {
        options: Vec<Item>,
        /// `None`: none of them yet, and one sees the name of it.
        chosen: Option<usize>,
        choose: Do<usize>,
    },
    /// One of a few, side by side, each with its sign.
    Ways {
        ways: Vec<(Sign, String)>,
        chosen: Option<usize>,
        choose: Do<usize>,
    },
    /// The same, each on a card with a picture: when it listens.
    Listens {
        ways: Vec<Listen>,
        chosen: Option<usize>,
        choose: Do<usize>,
    },
    /// Who could think, each on a key.
    Minds {
        minds: Vec<Mind>,
        /// The others of the table, which are below those keys.
        are_small: bool,
        press: Do<usize>,
    },
    /// One less or one more at a time.
    Seconds {
        seconds: Seconds,
        set: Do<u32>,
    },
    /// The dart where the user meets it.
    Dart,
    /// All of a line about something that one can say.
    Phrase(Phrase),
    /// What there is to see of that on the screen.
    Still(Still),
    /// Where somebody can use Dardo, each on a card with a picture.
    Places {
        places: Vec<Place>,
        press: Do<usize>,
    },
    /// How the key to talk goes, in a drawing that moves and follows that key.
    Lesson(Lesson),
    /// All of a line about what was used.
    Tally(Tally),
}

/// How many lines such words can have, and what Return does in them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lines {
    One,
    /// Return is for whoever is through with them. With Shift it begins another line.
    Several,
    /// Return begins another line: each says something of its own.
    Each,
}

/// One of a choice.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Item {
    pub words: String,
    /// In the open menu they stand in these, which are paler than they: `Sonnet 5.6 (recommended)`.
    pub around: Option<String>,
    /// One sees them in place of the words, and hears the words.
    pub keys: Option<ToPress>,
}

/// Keys to press, as they are on the keyboard.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToPress {
    pub keys: Keys,
    /// The words before them and after them, where they stand alone in a menu.
    pub how: Around,
    /// As a Mac writes them in its menus, for where there is no room to draw
    /// them.
    pub short: String,
    /// It goes out two times from one to press twice, unless that does not
    /// work.
    pub has_light: bool,
}

/// How many there are now, and how few and how many there can be.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Seconds {
    pub least: u32,
    pub now: u32,
    pub most: u32,
    /// It goes from each of these to the next. None: it goes by one second.
    pub steps: &'static [u32],
    /// Who hears how many they are hears it in this.
    pub shown_in: Option<Written>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Light {
    Usual,
    /// Something goes on.
    Bright,
    /// The user has to do something.
    Waits,
    /// Something does not work.
    Failed,
    /// There is no internet.
    Offline,
    Off,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Look {
    Plain,
    /// The one thing to do on this page.
    Primary,
    /// Small and pale, for what is seldom wanted.
    Quiet,
    /// A blue key as wide as the plates: whoever looks finds more behind it.
    Invites,
}

impl Seconds {
    /// So many more, or less. `None`: it goes no further.
    pub fn step(self, by: i8) -> Option<Seconds> {
        let now = match self.steps {
            [] => self.now.checked_add_signed(by.into())?,
            steps if by > 0 => *steps.iter().find(|step| **step > self.now)?,
            steps => *steps.iter().rfind(|step| **step < self.now)?,
        };
        (self.least..=self.most)
            .contains(&now)
            .then_some(Seconds { now, ..self })
    }

    /// As one sees them.
    pub fn short(self) -> String {
        how_often(self.now, &texts(self.shown_in).clock)
    }

    /// As one hears them.
    pub fn spoken(self) -> String {
        match self.steps {
            [] => texts(self.shown_in).window.seconds(self.now.into()),
            _ => self.short(),
        }
    }
}

impl From<String> for Item {
    fn from(words: String) -> Item {
        Item {
            words,
            ..Item::default()
        }
    }
}

impl Control {
    pub fn looks(mut self, new: Look) -> Control {
        if let Kind::Button { look, .. } = &mut self.kind {
            *look = new;
        }
        self
    }

    /// For a key: nobody reads what they write.
    pub fn secret(mut self) -> Control {
        if let Kind::Field { is_secret, .. } = &mut self.kind {
            *is_secret = true;
        }
        self
    }

    /// `is`: what they gave last did not do.
    pub fn wrong(mut self, is: bool) -> Control {
        if let Kind::Field { is_wrong, .. } = &mut self.kind {
            *is_wrong = is;
        }
        self
    }

    /// What Return does in a field that looks for something.
    #[track_caller]
    pub fn enters(mut self, does: impl Fn(&mut Own) + 'static) -> Control {
        if let Kind::Field { entered, .. } = &mut self.kind {
            *entered = Do::new(move |(), own| does(own));
        }
        self
    }

    /// The keyboard goes there as soon as it comes.
    pub fn asked(mut self) -> Control {
        if let Kind::Field { is_asked, .. } = &mut self.kind {
            *is_asked = true;
        }
        self
    }

    /// Of a button.
    pub fn signed(mut self, new: Sign) -> Control {
        if let Kind::Button { sign, .. } = &mut self.kind {
            *sign = Some(new);
        }
        self
    }

    /// When its title says too little without what stands around it.
    pub fn named(self, name: impl Into<String>) -> Control {
        Control {
            name: name.into(),
            ..self
        }
    }
}

#[track_caller]
pub fn button(title: impl Into<String>, press: impl Fn(&mut Own) + 'static) -> Control {
    let title = title.into();
    Control {
        name: title.clone(),
        kind: Kind::Button {
            title,
            sign: None,
            look: Look::Plain,
            press: Do::new(move |(), own| press(own)),
        },
    }
}

#[track_caller]
pub fn primary(title: impl Into<String>, press: impl Fn(&mut Own) + 'static) -> Control {
    button(title, press).looks(Look::Primary)
}

#[track_caller]
pub fn switch(is_on: bool, turn: impl Fn(bool, &mut Own) + 'static) -> Control {
    let turn = Do::new(turn);
    unnamed(Kind::Switch { is_on, turn })
}

#[track_caller]
pub fn play(is_on: bool, turn: impl Fn(bool, &mut Own) + 'static) -> Control {
    let turn = Do::new(turn);
    unnamed(Kind::Play { is_on, turn })
}

#[track_caller]
pub fn field(
    text: &str,
    hint: impl Into<String>,
    typed: impl Fn(String, &mut Own) + 'static,
    entered: impl Fn(&mut Own) + 'static,
) -> Control {
    unnamed(Kind::Field {
        text: text.into(),
        hint: hint.into(),
        finds: false,
        is_secret: false,
        is_wrong: false,
        is_asked: false,
        typed: Do::new(typed),
        entered: Do::new(move |(), own| entered(own)),
    })
}

/// Who could think, each on a key. `are_small`: the others of the table.
#[track_caller]
pub fn minds(minds: Vec<Mind>, are_small: bool, press: impl Fn(usize, &mut Own) + 'static) -> Control {
    unnamed(Kind::Minds {
        minds,
        are_small,
        press: Do::new(press),
    })
}

/// The same, for words that stand there like any others.
#[track_caller]
pub fn writes(
    text: &str,
    hint: impl Into<String>,
    (style, lines): (Style, Lines),
    typed: impl Fn(String, &mut Own) + 'static,
    entered: impl Fn(&mut Own) + 'static,
) -> Control {
    unnamed(Kind::Writes {
        text: text.into(),
        hint: hint.into(),
        style,
        lines,
        typed: Do::new(typed),
        entered: Do::new(move |(), own| entered(own)),
    })
}

/// A field to look for something. Nobody has to press Return in it.
#[track_caller]
pub fn search(text: &str, hint: impl Into<String>, typed: impl Fn(String, &mut Own) + 'static) -> Control {
    let mut control = field(text, hint, typed, |_| {});
    if let Kind::Field { finds, .. } = &mut control.kind {
        *finds = true;
    }
    control
}

/// One of many, in a menu.
#[track_caller]
pub fn choice<T: PartialEq + Clone + 'static>(
    options: Vec<(T, impl Into<Item>)>,
    now: &T,
    choose: impl Fn(T, &mut Own) + 'static,
) -> Control {
    let (values, options): (Vec<T>, Vec<_>) = options.into_iter().unzip();
    unnamed(Kind::Choice {
        options: options.into_iter().map(Into::into).collect(),
        chosen: values.iter().position(|value| value == now),
        choose: one_of(values, choose),
    })
}

/// One of a few, which one sees all at once.
#[track_caller]
pub fn ways<T: PartialEq + Clone + 'static>(
    ways: Vec<(T, Sign, &str)>,
    now: &T,
    choose: impl Fn(T, &mut Own) + 'static,
) -> Control {
    let ways = ways
        .into_iter()
        .map(|(value, sign, words)| (value, (sign, words.to_owned())));
    let (values, ways): (Vec<T>, Vec<_>) = ways.unzip();
    unnamed(Kind::Ways {
        ways,
        chosen: values.iter().position(|value| value == now),
        choose: one_of(values, choose),
    })
}

/// The same, each on a card with a picture.
#[track_caller]
pub fn listens<T: PartialEq + Clone + 'static>(
    ways: Vec<(T, Listen)>,
    now: &T,
    choose: impl Fn(T, &mut Own) + 'static,
) -> Control {
    let (values, ways): (Vec<T>, Vec<_>) = ways.into_iter().unzip();
    unnamed(Kind::Listens {
        ways,
        chosen: values.iter().position(|value| value == now),
        choose: one_of(values, choose),
    })
}

#[track_caller]
fn one_of<T: Clone + 'static>(values: Vec<T>, choose: impl Fn(T, &mut Own) + 'static) -> Do<usize> {
    Do::new(move |place: usize, own| {
        if let Some(value) = values.get(place) {
            choose(value.clone(), own);
        }
    })
}

/// `ends`: how few and how many there can be.
#[track_caller]
pub fn seconds(
    now: u8,
    ends: RangeInclusive<u8>,
    shown_in: Option<Written>,
    set: impl Fn(u8, &mut Own) + 'static,
) -> Control {
    let (least, most) = ends.into_inner();
    let seconds = Seconds {
        least: least.into(),
        now: now.into(),
        most: most.into(),
        steps: &[],
        shown_in,
    };
    // It stays between those two.
    let set = Do::new(move |now, own| set(u8::try_from(now).unwrap_or(most), own));
    unnamed(Kind::Seconds { seconds, set })
}

/// How often something is done, from ten seconds to a day.
#[track_caller]
pub fn often(every: u32, shown_in: Option<Written>, set: impl Fn(u32, &mut Own) + 'static) -> Control {
    let seconds = Seconds {
        least: 10,
        now: every,
        most: 86_400,
        steps: &OFTEN,
        shown_in,
    };
    let set = Do::new(set);
    unnamed(Kind::Seconds { seconds, set })
}

pub fn dart() -> Control {
    unnamed(Kind::Dart)
}

pub fn still(still: Still) -> Control {
    unnamed(Kind::Still(still))
}

/// One of these is what they press.
#[track_caller]
pub fn places(places: Vec<Place>, press: impl Fn(usize, &mut Own) + 'static) -> Control {
    unnamed(Kind::Places {
        places,
        press: Do::new(press),
    })
}

pub fn lesson(lesson: Lesson) -> Control {
    unnamed(Kind::Lesson(lesson))
}

/// For a control of one setting: what they give it goes there.
pub fn sets<T: Send + 'static>(set: fn(&mut Settings, T)) -> impl Fn(T, &mut Own) {
    move |given, own: &mut Own| own.change(move |settings| set(settings, given))
}

pub(super) fn unnamed(kind: Kind) -> Control {
    Control {
        name: String::new(),
        kind,
    }
}

/// What happens when the user does something with a control. `T` is what they
/// gave it: nothing to a button, a text to a field.
pub struct Do<T> {
    does: Rc<Deed<T>>,
    /// The line of a page that made it: the tests know each of them by it.
    #[cfg(any(test, feature = "testing"))]
    pub made: &'static Location<'static>,
}

type Deed<T> = dyn Fn(T, &mut Own);

impl<T> Do<T> {
    #[track_caller]
    pub fn new(what: impl Fn(T, &mut Own) + 'static) -> Do<T> {
        Do {
            does: Rc::new(what),
            #[cfg(any(test, feature = "testing"))]
            made: Location::caller(),
        }
    }

    pub fn run(&self, given: T, own: &mut Own) {
        (self.does)(given, own);
    }
}

impl<T> Clone for Do<T> {
    fn clone(&self) -> Do<T> {
        Do {
            does: self.does.clone(),
            #[cfg(any(test, feature = "testing"))]
            made: self.made,
        }
    }
}

/// Nobody sees the difference.
impl<T> PartialEq for Do<T> {
    fn eq(&self, _: &Do<T>) -> bool {
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seconds_go_as_far_as_they_can_and_say_how_many_they_are() {
        let three = Seconds {
            least: 1,
            now: 3,
            most: 4,
            steps: &[],
            shown_in: None,
        };
        let way = |by: i8| {
            let steps = std::iter::successors(Some(three), move |seconds| seconds.step(by));
            steps
                .map(|seconds| (seconds.short(), seconds.spoken()))
                .collect::<Vec<_>>()
        };
        let said = |short: &str, spoken: &str| (short.to_owned(), spoken.to_owned());
        assert_eq!(way(1), [said("3 s", "3 seconds"), said("4 s", "4 seconds")]);
        assert_eq!(way(-1)[1..], [said("2 s", "2 seconds"), said("1 s", "1 second")]);
        let spanish = Seconds {
            shown_in: Written::of("es"),
            ..three
        };
        assert_eq!(spanish.spoken(), "3 segundos");
    }

    #[test]
    fn how_often_goes_by_what_one_says() {
        let from = |now: u32, by: i8| {
            let Kind::Seconds { seconds, .. } = often(now, None, |_, _| {}).kind else {
                panic!("it is one")
            };
            seconds.step(by).map(|seconds| seconds.short())
        };
        assert_eq!(
            [600, 420, 2700].map(|now| from(now, 1).unwrap()),
            ["15 min", "10 min", "60 min"]
        );
        assert_eq!(
            [600, 420, 60].map(|now| from(now, -1).unwrap()),
            ["5 min", "5 min", "30 s"]
        );
        assert_eq!((from(86_400, 1), from(10, -1)), (None, None));
    }
}
