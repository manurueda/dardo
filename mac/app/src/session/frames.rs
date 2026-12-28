//! The pictures the brain got, by their numbers: a line names pixels of one.

use std::collections::VecDeque;

use dardo_eyes::Shot;
use dardo_hands::Target;
use dardo_kernel::SessionClock;
use dardo_protocol::brain::FrameMeta;
use dardo_system::Mapping;

/// More than come while a model writes its lines, 30 a second at most. The
/// brain keeps fewer.
const KEPT: usize = 512;

#[derive(Default)]
pub struct Frames(VecDeque<Kept>);

struct Kept {
    number: u32,
    mapping: Mapping,
    behind: Option<Target>,
}

impl Frames {
    /// The next one, with its number and what the brain is told about it. `behind`: the app that it shows, alone and
    /// behind the user's windows.
    pub fn add(&mut self, shot: &Shot, behind: Option<Target>, clock: SessionClock) -> (u32, FrameMeta) {
        let number = self.0.back().map_or(1, |last| last.number + 1);
        let app = behind.as_ref().map(|app| app.name.clone());
        self.0.push_back(Kept {
            number,
            mapping: shot.mapping,
            behind,
        });
        if self.0.len() > KEPT {
            self.0.pop_front();
        }
        let Mapping { display, area, .. } = shot.mapping;
        let details = FrameMeta {
            seq: number.into(),
            display: Some(display),
            region: Some([area.x, area.y, area.w, area.h]),
            changed_rect: Some(shot.changed.map_or(vec![], |changed| changed.to_vec())),
            windows: shot.windows,
            app,
            captured: Some(clock.at(shot.captured.into())),
        };
        (number, details)
    }

    /// Where the pixels of that one are on the screens; of the last one when
    /// it has no number or is too old.
    pub fn mapping(&self, number: Option<u32>) -> Option<Mapping> {
        self.find(number).map(|kept| kept.mapping)
    }

    /// The app behind the user's windows that it shows. What is in the picture is there, whatever lies over it.
    pub fn behind(&self, number: Option<u32>) -> Option<Target> {
        self.find(number)?.behind.clone()
    }

    fn find(&self, number: Option<u32>) -> Option<&Kept> {
        let named = self.0.iter().find(|kept| Some(kept.number) == number);
        named.or(self.0.back())
    }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use dardo_system::Rect;

    use super::*;

    fn shot(width: u32) -> Shot {
        Shot {
            jpeg: vec![],
            mapping: Mapping {
                width,
                height: 100,
                display: 7,
                area: Rect::new(10.0, 20.0, 300.0, 200.0),
            },
            windows: None,
            changed: Some([1, 2, 3, 4]),
            captured: Instant::now(),
        }
    }

    #[test]
    fn a_line_finds_the_picture_it_was_written_for() {
        let (mut frames, clock) = (Frames::default(), SessionClock::start());
        assert_eq!(frames.mapping(Some(1)), None);
        let last = KEPT as u32 + 36;
        let numbers: Vec<_> = (1..=last)
            .map(|width| frames.add(&shot(width), None, clock).0)
            .collect();
        assert_eq!(numbers, (1..=last).collect::<Vec<_>>());
        let width = |number| frames.mapping(number).unwrap().width;
        assert_eq!((width(Some(99)), width(Some(37))), (99, 37));
        assert_eq!((width(Some(36)), width(None)), (last, last), "too old, and none");
    }

    #[tokio::test]
    async fn the_brain_knows_what_a_picture_shows() {
        let (mut frames, clock) = (Frames::default(), SessionClock::start());
        let whole = Shot {
            captured: Instant::now() + Duration::from_secs(2),
            ..shot(200)
        };
        let (_, details) = frames.add(&whole, None, clock);
        assert_eq!((details.seq, details.display), (1, Some(7)));
        assert_eq!(details.region, Some([10.0, 20.0, 300.0, 200.0]));
        assert_eq!(details.changed_rect, Some(vec![1, 2, 3, 4]));
        assert!((details.captured.unwrap() - 2.0).abs() < 0.1);
        let same_app = Shot {
            windows: Some(3),
            changed: None,
            ..shot(200)
        };
        let (_, details) = frames.add(&same_app, None, clock);
        assert_eq!((details.windows, details.changed_rect), (Some(3), Some(vec![])));
        assert_eq!(details.app, None);
        let chat = Target {
            name: "Chat".into(),
            shared: None,
        };
        let (third, details) = frames.add(&same_app, Some(chat.clone()), clock);
        assert_eq!(details.app.as_deref(), Some("Chat"));
        frames.add(&whole, None, clock);
        assert_eq!((frames.behind(Some(third)), frames.behind(None)), (Some(chat), None));
    }
}
