//! `Accessibility` for a session of the whole screen: what a click at a place
//! would press, and what has the keys. Every question has a thread of its own, as
//! an app can be busy or hang, and nobody waits for one that is not about it.

use std::sync::mpsc::channel;
use std::sync::{Arc, LazyLock};
use std::thread;
use std::time::{Duration, Instant};

use dardo_console::backend::{Accessibility, Answer, Deed, NoAnswer, One, SAYS_SOON, SAYS_WITHIN};
use dardo_console::plan::Mapping;
use dardo_console::privacy::{AxNode, ProcessProbe, TargetBinding};
use dardo_protocol::brain::AxElement;

use crate::atspi::{Shown, Source, focus, target_apps, under};

/// Where the windows are, on a desktop that says it.
pub trait Windows {
    /// The one that a click there goes to.
    fn window_at(&mut self, place: [i32; 2]) -> Option<Shown>;
    /// The one that gets the keys.
    fn window_in_front(&mut self) -> Option<Shown>;
}

/// Who asks the apps one question.
pub struct Reader {
    pub src: Box<dyn Source>,
    /// `None`: the desktop does not say where a window is, and on Wayland not
    /// even its app knows it.
    pub windows: Option<Box<dyn Windows>>,
    pub probe: Box<dyn ProcessProbe>,
    /// The app that they share. While another one is in front, nobody asks that
    /// one what has the keys.
    pub only: Option<TargetBinding>,
}

#[derive(Debug, Clone, Copy)]
enum Question {
    /// What a click there would press.
    At([i32; 2]),
    /// What has the keys. `looks`: see [`focus`].
    Keys { looks: bool },
}

impl Reader {
    /// `end`: until when somebody waits for the answer. `first`: see [`under`].
    fn answer(
        &mut self,
        question: Question,
        picture: &Mapping,
        end: Instant,
        first: &dyn Fn(&AxNode),
    ) -> Result<Option<AxNode>, NoAnswer> {
        self.src.until(end);
        let found = match question {
            Question::At(place) => self.at(place, picture, first)?,
            Question::Keys { looks } => self.keys(looks, picture)?,
        };
        match found {
            // Somebody did not answer, so it does not say that nothing is there.
            None if self.src.is_cut() => Err(NoAnswer),
            found => Ok(found),
        }
    }

    fn at(&mut self, place: [i32; 2], picture: &Mapping, first: &dyn Fn(&AxNode)) -> Result<Option<AxNode>, NoAnswer> {
        let (src, probe) = (self.src.as_mut(), self.probe.as_ref());
        let window = self.windows.as_mut().and_then(|windows| windows.window_at(place));
        let Some(window) = window else { return Ok(None) };
        let apps = target_apps(src, window.owner, probe).unwrap_or_default();
        under(src, probe, &apps, &window, place, picture, first)
    }

    fn keys(&mut self, looks: bool, picture: &Mapping) -> Result<Option<AxNode>, NoAnswer> {
        let front = match &mut self.windows {
            None => None,
            Some(windows) => match windows.window_in_front() {
                None => return Ok(None),
                Some(front) if self.only.is_some_and(|only| only != front.owner) => return Ok(None),
                front => front,
            },
        };
        focus(self.src.as_mut(), self.probe.as_ref(), front.as_ref(), looks, picture)
    }
}

/// Gives each question its reader.
pub type Readers = Box<dyn Fn() -> Reader + Send + Sync>;

pub struct WholeScreen {
    /// `None`: nobody can say anything, and the session goes on.
    readers: Arc<LazyLock<Option<Readers>, Opens>>,
}

type Opens = Box<dyn FnOnce() -> Option<Readers> + Send>;

impl WholeScreen {
    /// `open` is done by a thread, as it takes a while, and at once: some apps tell
    /// nothing before.
    pub fn start(open: impl FnOnce() -> Result<Readers, String> + Send + 'static) -> WholeScreen {
        let opens: Opens = Box::new(|| open().ok());
        let readers = Arc::new(LazyLock::new(opens));
        let first = readers.clone();
        let _ = thread::Builder::new()
            .name("dardo-elements".into())
            .spawn(move || LazyLock::force(&first).is_some());
        WholeScreen { readers }
    }

    fn ask(&self, question: Question, picture: &Mapping, within: Duration) -> Answer {
        let (tell, answer) = channel();
        let (readers, picture, end) = (self.readers.clone(), *picture, Instant::now() + within);
        let asks = move || {
            let first = |node: &AxNode| drop(tell.send(Some(node.clone())));
            let last = match &**readers {
                Some(readers) => readers().answer(question, &picture, end, &first),
                None => Ok(None),
            };
            // Without an answer not a word: it may be anything.
            if let Ok(last) = last {
                let _ = tell.send(last);
            }
        };
        let _ = thread::Builder::new().name("dardo-element".into()).spawn(asks);
        answer
    }
}

impl Accessibility for WholeScreen {
    /// Of the whole screen nobody lists the elements.
    fn tree(&mut self, _: TargetBinding, _: &Mapping) -> Result<Vec<AxNode>, String> {
        Ok(vec![])
    }

    fn act(&mut self, _: TargetBinding, _: &AxElement, _: &Deed) -> Result<(), String> {
        Err("no_target_app".into())
    }

    fn focus(&mut self, picture: &Mapping) -> Result<Option<AxNode>, String> {
        // For each picture: no app has to look for it, and none is woken.
        let answer = self.ask(Question::Keys { looks: false }, picture, SAYS_SOON);
        Ok(answer.recv_timeout(SAYS_SOON).ok().flatten())
    }

    fn one(&mut self, which: One, picture: &Mapping) -> Answer {
        let question = match which {
            One::At(place) => {
                let [x, y] = place.map(|side| side.floor() as i64);
                let (x, y) = picture.to_global((x, y));
                Question::At([x.floor() as i32, y.floor() as i32])
            }
            One::Keys => Question::Keys { looks: true },
        };
        self.ask(question, picture, SAYS_WITHIN)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;
    use std::sync::mpsc::{Receiver, TryRecvError};

    use super::*;
    use crate::atspi::testing::{APP, FakeBus, alive, obj};
    use crate::ax::{AtspiAx, OneApp};

    const OTHER: TargetBinding = TargetBinding { pid: 20, start_time: 9 };
    const PICTURE: Mapping = Mapping {
        region: [0.0, 0.0, 800.0, 600.0],
        frame: [400, 300],
    };

    /// The window of the fixture, and one of another app to the right of it that
    /// has the keys.
    struct TwoWindows;

    impl Windows for TwoWindows {
        fn window_at(&mut self, [x, _]: [i32; 2]) -> Option<Shown> {
            let shown = |owner, area| Shown {
                owner,
                inside: area,
                whole: area,
            };
            match x {
                100..500 => Some(shown(APP, [100, 100, 400, 300])),
                500..700 => Some(shown(OTHER, [500, 100, 200, 300])),
                _ => None,
            }
        }

        fn window_in_front(&mut self) -> Option<Shown> {
            self.window_at([500, 100])
        }
    }

    fn reader(windows: Option<Box<dyn Windows>>) -> Reader {
        let mut bus = FakeBus::fixture();
        bus.set("/name", 12);
        bus.keys = Some(obj(":1.5", "/name"));
        Reader {
            src: Box::new(bus),
            windows,
            probe: Box::new(alive()),
            only: None,
        }
    }

    fn answer(reader: &mut Reader, question: Question) -> Option<String> {
        let found = reader.answer(question, &PICTURE, Instant::now(), &|_| ());
        found.unwrap()?.title
    }

    #[test]
    fn the_app_whose_window_is_there_is_asked() {
        let mut reader = reader(Some(Box::new(TwoWindows)));
        let mut at = |place| answer(&mut reader, Question::At(place));
        assert_eq!(at([120, 180]).as_deref(), Some("Go"));
        assert_eq!(at([510, 180]), None, "it has a window of another app there");
        assert_eq!(at([20, 180]), None, "no window");
        assert_eq!(
            answer(&mut reader, Question::Keys { looks: true }),
            None,
            "another app is in front"
        );
    }

    #[test]
    fn where_nobody_says_where_a_window_is_nobody_knows_what_a_click_presses() {
        assert_eq!(answer(&mut reader(None), Question::At([120, 180])), None);
    }

    /// Firefox gave no answer about a "Pay 40 €", which went as a place with nothing in it.
    #[test]
    fn who_stops_answering_has_not_said_that_nothing_is_there() {
        for (tires, said) in [(false, Ok(None)), (true, Err(NoAnswer))] {
            let mut bus = FakeBus::fixture();
            bus.put("/report", 29, "Report 12", [300, 200, 80, 20], &[]);
            bus.show("/report");
            bus.tires = tires;
            let mut reader = Reader {
                src: Box::new(bus),
                ..reader(Some(Box::new(TwoWindows)))
            };
            let at = Question::At([310, 210]);
            assert_eq!(reader.answer(at, &PICTURE, Instant::now(), &|_| ()), said, "{tires}");
        }
    }

    #[test]
    fn one_app_has_its_list_and_says_what_lies_at_a_place() {
        let readers: Readers = Box::new(|| reader(Some(Box::new(TwoWindows))));
        let mut app = OneApp {
            list: AtspiAx::new(FakeBus::fixture(), Box::new(alive())),
            places: WholeScreen::start(|| Ok(readers)),
        };
        assert_ne!(app.tree(APP, &PICTURE).unwrap(), []);
        let go = app.one(One::At([60.5, 90.5]), &PICTURE).recv().unwrap();
        assert_eq!(go.unwrap().title.as_deref(), Some("Go"));
    }

    /// The window of the fixture is in front.
    struct InFront;

    impl Windows for InFront {
        fn window_at(&mut self, place: [i32; 2]) -> Option<Shown> {
            TwoWindows.window_at(place)
        }

        fn window_in_front(&mut self) -> Option<Shown> {
            self.window_at([100, 100])
        }
    }

    /// With one app that they share a Return paid on a "Pay 40 €" of it.
    #[test]
    fn the_app_that_they_share_alone_says_what_has_the_keys() {
        for (only, name) in [(None, Some("Name")), (Some(APP), Some("Name")), (Some(OTHER), None)] {
            let reader = reader(Some(Box::new(InFront)));
            let found = answer(&mut Reader { only, ..reader }, Question::Keys { looks: true });
            assert_eq!(found.as_deref(), name, "{only:?}");
        }
    }

    /// The other app says nothing before the test lets it.
    struct Hangs(Arc<Mutex<Receiver<()>>>);

    impl Windows for Hangs {
        fn window_at(&mut self, place: [i32; 2]) -> Option<Shown> {
            let window = TwoWindows.window_at(place)?;
            if window.owner == OTHER {
                let _ = self.0.lock().unwrap().recv();
            }
            Some(window)
        }

        fn window_in_front(&mut self) -> Option<Shown> {
            self.window_at([500, 100])
        }
    }

    #[test]
    fn an_app_that_hangs_keeps_nobody_else_waiting() {
        let (goes_on, hangs) = channel();
        let hangs = Arc::new(Mutex::new(hangs));
        let readers: Readers = Box::new(move || reader(Some(Box::new(Hangs(hangs.clone())))));
        let mut screen = WholeScreen::start(|| Ok(readers));
        // The middle of a pixel, as the session gives it.
        let hung = screen.one(One::At([255.5, 90.5]), &PICTURE);
        let go = screen.one(One::At([60.5, 90.5]), &PICTURE).recv().unwrap();
        assert_eq!(go.unwrap().title.as_deref(), Some("Go"));
        assert_eq!(
            screen.focus(&PICTURE),
            Ok(None),
            "it has the keys, and the picture goes without it"
        );
        assert_eq!(hung.try_recv(), Err(TryRecvError::Empty));
        goes_on.send(()).unwrap();
        assert_eq!(hung.recv(), Ok(None));
    }

    #[test]
    fn without_accessibility_nobody_can_say_and_nothing_ends() {
        let mut screen = WholeScreen::start(|| Err("no bus".into()));
        assert_eq!(screen.one(One::At([60.5, 90.5]), &PICTURE).recv(), Ok(None));
        assert_eq!(screen.focus(&PICTURE), Ok(None));
    }
}
