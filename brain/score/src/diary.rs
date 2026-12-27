//! Where whoever plays something in an order writes down what came of it, and when: the voice, Claude and the Mac. Once
//! the order is over, all of it is told as one [`Happened`].

use std::cell::{Cell, RefCell};

use tokio::time::Instant;

use crate::happened::{Happened, Moment, Ran, What};

#[derive(Default)]
pub struct Diary {
    /// `None`: nothing has happened yet. The first thing that does is the first sound of the order, or that it is
    /// typed.
    began: Cell<Option<Instant>>,
    all: RefCell<Vec<Moment>>,
}

impl Diary {
    /// What comes from now on is of another order.
    pub fn begins(&self) {
        self.began.take();
        self.all.take();
    }

    /// Something comes now. The answer is its place.
    pub fn notes(&self, what: What) -> usize {
        self.notes_at(Instant::now(), what)
    }

    /// The same of something that came a moment ago.
    pub fn notes_at(&self, at: Instant, what: What) -> usize {
        if self.began.get().is_none() {
            self.began.set(Some(at));
        }
        let mut all = self.all.borrow_mut();
        all.push(Moment {
            at: self.since(at),
            what,
        });
        all.len() - 1
    }

    /// The line at this place is over now, and that is what the app says of it.
    pub fn is_done(&self, place: usize, came: Result<(), String>) {
        let ended = self.since(Instant::now());
        if let Some(Moment {
            what: What::Runs(Ran { came: known, .. }),
            ..
        }) = self.all.borrow_mut().get_mut(place)
        {
            *known = Some((ended, came));
        }
    }

    /// Something was done for this order.
    pub fn has_run(&self) -> bool {
        let is_done = |moment: &Moment| {
            matches!(
                &moment.what,
                What::Runs(Ran {
                    came: Some((_, Ok(()))),
                    ..
                })
            )
        };
        self.all.borrow().iter().any(is_done)
    }

    /// The lines that did something for this order, as an order writes them. One that was broken off has done it, too:
    /// here a line does all of it when it begins.
    pub fn ran(&self) -> Vec<String> {
        let all = self.all.borrow();
        let ran = all.iter().filter_map(|moment| match &moment.what {
            What::Runs(ran) if matches!(ran.came, None | Some((_, Ok(())))) => Some(ran.as_written()),
            _ => None,
        });
        ran.collect()
    }

    /// So many things have happened until now.
    pub fn so_far(&self) -> usize {
        self.all.borrow().len()
    }

    pub fn tells(&self, id: &str) -> Happened {
        let mut all = self.all.borrow().clone();
        // That they began to talk is known a moment later than it was.
        all.sort_by_key(|moment| moment.at);
        Happened { id: id.into(), all }
    }

    /// In milliseconds since the order began.
    fn since(&self, at: Instant) -> u64 {
        let began = self.began.get().unwrap_or(at);
        at.saturating_duration_since(began).as_millis() as u64
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use tokio::time::sleep;

    use super::*;

    #[tokio::test(start_paused = true)]
    async fn all_of_it_counts_from_the_first_thing_of_the_order() {
        let diary = Diary::default();
        diary.notes(What::Quiet);
        sleep(Duration::from_millis(300)).await;
        diary.begins();
        let start = Instant::now();
        diary.notes(What::Says("Go on".into()));
        sleep(Duration::from_millis(50)).await;
        let line = diary.notes(What::Runs(Ran::of("press tab")));
        assert!(!diary.has_run(), "it is still on it");
        diary.notes_at(start + Duration::from_millis(40), What::Quiet);
        sleep(Duration::from_millis(100)).await;
        diary.is_done(line, Ok(()));
        let ran = Ran {
            came: Some((150, Ok(()))),
            ..Ran::of("press tab")
        };
        let all = [
            (0, What::Says("Go on".into())),
            (40, What::Quiet),
            (50, What::Runs(ran)),
        ];
        let all = all.map(|(at, what)| Moment { at, what });
        assert!(diary.has_run());
        assert_eq!(diary.ran(), ["press tab"]);
        assert_eq!(diary.so_far(), 3);
        assert_eq!(
            diary.tells("a"),
            Happened {
                id: "a".into(),
                all: all.into()
            }
        );
    }
}
