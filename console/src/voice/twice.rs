//! The keys for the voice, as on the Mac: Control pressed twice in a row and nothing
//! else with it. Or the ones that the desktop has for it.

use crate::safety::{EVENT_TAG, UserEvent, UserEventKind};

/// From when it goes down until it does so again, in seconds: as for a double click.
const WITHIN: f64 = 0.5;

/// What became of the second time, or of the keys that the desktop has for it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Twice {
    Down,
    Up,
    /// Something else came with it: it was the beginning of a shortcut.
    Lost,
}

#[derive(Debug, Default)]
pub struct ControlTwice {
    is_down: bool,
    /// When it went down, and nothing else has happened since.
    first: Option<f64>,
    /// It is down for the second time.
    is_held: bool,
}

impl ControlTwice {
    pub fn observe(&mut self, event: UserEvent) -> Option<Twice> {
        if event.tag == EVENT_TAG {
            return None;
        }
        match event.kind {
            UserEventKind::Control { down } => self.control(down, event.t),
            // A desktop says again and again that they are down, but its monitor tells it once. So when it comes a
            // second time, they have pressed them again, and nobody told that they had gone up.
            UserEventKind::Talk { down: true } => {
                (self.first, self.is_held) = (None, true);
                Some(Twice::Down)
            }
            UserEventKind::Talk { down: false } => std::mem::take(&mut self.is_held).then_some(Twice::Up),
            // A hand on its way to the keyboard bumps the mouse, and what goes up was
            // down before.
            UserEventKind::MouseMove | UserEventKind::KeyUp | UserEventKind::MouseUp => None,
            UserEventKind::KeyDown { .. } | UserEventKind::MouseDown | UserEventKind::Scroll => self.lost(),
        }
    }

    fn control(&mut self, down: bool, at: f64) -> Option<Twice> {
        // One that is held says so again and again.
        if std::mem::replace(&mut self.is_down, down) == down {
            return None;
        }
        if !down {
            return std::mem::take(&mut self.is_held).then_some(Twice::Up);
        }
        let first = self.first.take();
        self.is_held = first.is_some_and(|first| at - first <= WITHIN);
        if !self.is_held {
            self.first = Some(at);
        }
        self.is_held.then_some(Twice::Down)
    }

    fn lost(&mut self) -> Option<Twice> {
        self.first = None;
        std::mem::take(&mut self.is_held).then_some(Twice::Lost)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DOWN: UserEventKind = UserEventKind::Control { down: true };
    const UP: UserEventKind = UserEventKind::Control { down: false };
    const KEY: UserEventKind = UserEventKind::KeyDown { escape: false };

    fn event(kind: UserEventKind, t: f64) -> UserEvent {
        UserEvent { kind, tag: 0, t }
    }

    /// What comes of these, a tenth of a second apart.
    fn told(kinds: &[UserEventKind]) -> Vec<Twice> {
        let mut control = ControlTwice::default();
        let told = kinds.iter().zip(1..);
        told.filter_map(|(kind, nth)| control.observe(event(*kind, f64::from(nth) / 10.0)))
            .collect()
    }

    #[test]
    fn the_second_time_is_told_when_it_goes_down_and_up() {
        assert_eq!(told(&[DOWN, UP]), []);
        assert_eq!(told(&[DOWN, UP, DOWN]), [Twice::Down]);
        assert_eq!(told(&[DOWN, UP, DOWN, UP]), [Twice::Down, Twice::Up]);
        let third = [DOWN, UP, DOWN, UP, DOWN, UP];
        assert_eq!(told(&third), [Twice::Down, Twice::Up], "the third is a first again");
        // Held, a keyboard says it again and again.
        assert_eq!(told(&[DOWN, DOWN, DOWN, UP]), []);
        assert_eq!(told(&[DOWN, UP, DOWN, DOWN, DOWN, UP]), [Twice::Down, Twice::Up]);
    }

    #[test]
    fn the_second_comes_soon() {
        let mut control = ControlTwice::default();
        for (kind, at, says) in [
            (DOWN, 1.0, None),
            (UP, 1.1, None),
            (DOWN, 1.6, None),
            (UP, 1.7, None),
            (DOWN, 2.1, Some(Twice::Down)),
            // For as long as they talk.
            (UP, 9.0, Some(Twice::Up)),
        ] {
            assert_eq!(control.observe(event(kind, at)), says, "at {at}");
        }
    }

    #[test]
    fn with_anything_else_it_is_a_shortcut() {
        for other in [KEY, UserEventKind::MouseDown, UserEventKind::Scroll] {
            assert_eq!(told(&[DOWN, other, UP, DOWN, UP]), [], "{other:?}");
            assert_eq!(told(&[DOWN, UP, other, DOWN, UP]), [], "{other:?}");
            let lost = [Twice::Down, Twice::Lost];
            assert_eq!(told(&[DOWN, UP, DOWN, other, UP]), lost, "{other:?}");
        }
        // AltGr is Control and Alt for Windows.
        assert_eq!(told(&[DOWN, KEY, UserEventKind::KeyUp, UP, DOWN, KEY]), []);
    }

    #[test]
    fn a_nudge_of_the_mouse_and_a_key_that_goes_up_say_nothing() {
        let all = [
            DOWN,
            UserEventKind::MouseMove,
            UP,
            UserEventKind::KeyUp,
            DOWN,
            UserEventKind::MouseUp,
            UP,
        ];
        assert_eq!(told(&all), [Twice::Down, Twice::Up]);
    }

    #[test]
    fn what_the_agent_presses_is_not_theirs() {
        let mut control = ControlTwice::default();
        for (nth, kind) in [DOWN, UP, DOWN, UP].into_iter().enumerate() {
            let agents = UserEvent {
                tag: EVENT_TAG,
                ..event(kind, nth as f64 / 10.0)
            };
            assert_eq!(control.observe(agents), None);
        }
    }

    #[test]
    fn the_keys_of_the_desktop_mean_the_same_at_once() {
        let (down, up) = (UserEventKind::Talk { down: true }, UserEventKind::Talk { down: false });
        assert_eq!(told(&[down, up]), [Twice::Down, Twice::Up]);
        assert_eq!(told(&[down, down, up, up]), [Twice::Down, Twice::Down, Twice::Up]);
    }
}
