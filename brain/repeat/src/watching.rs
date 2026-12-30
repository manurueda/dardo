//! One that waits until something is over, by what the app says of it: a
//! download, a command, an agent at work. No clock runs for it, and nobody
//! looks before there is something to see.

use dardo_protocol::ends::{RepeatSign, Sign};
use serde::{Deserialize, Serialize};

use super::{Repeat, Repeats};

/// What it waits for.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct On {
    /// As the app finds it again, also after a restart.
    pub thing: String,
    /// As the user knows it. No model hears it.
    pub name: String,
}

/// What the app said of that, for as long as it holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Said {
    pub sign: Sign,
    /// Another tab hides it, so a look would see something else.
    pub behind: bool,
}

impl Said {
    /// Whether that is what they wait for, only a look can tell.
    pub fn needs_a_look(self) -> bool {
        matches!(self.sign, Sign::Over | Sign::Rests) && !self.behind
    }
}

impl Repeat {
    /// The last word of the app, while it holds.
    pub fn said(&self) -> Option<Said> {
        self.said
    }

    /// The app follows what it waits for, and has said nothing of it yet.
    pub(crate) fn rests(&self) -> bool {
        self.wish.on.is_some() && self.said.is_none() && !self.at_once
    }

    /// They only have to be told: nobody has to look first, and nothing is to
    /// be done.
    pub(crate) fn is_said(&self) -> bool {
        let does_more = |said: Said| said.sign == Sign::Well && self.wish.then.is_some();
        self.said.is_some_and(|said| !said.needs_a_look() && !does_more(said))
    }
}

impl Repeats {
    /// What the app says of the thing that this one waits for. What this
    /// answers is to be told to the user, and goes on.
    pub fn hears(&mut self, heard: &RepeatSign, now: f64) -> Option<Repeat> {
        let at = self.position(&heard.id)?;
        let one = &mut self.all[at];
        // It may have been given up already.
        let on = one.wish.on.as_mut()?;
        if let Some(name) = &heard.name {
            on.name.clone_from(name);
        }
        match heard.sign {
            Sign::Still | Sign::Silent => return Some(one.clone()),
            Sign::Moves => one.said = None,
            // From now on somebody looks every so often, and first at once.
            Sign::Lost => (one.wish.on, one.said, one.next) = (None, None, now),
            sign => {
                let behind = heard.behind;
                (one.said, one.next) = (Some(Said { sign, behind }), now);
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use dardo_protocol::brain::{RepeatKind, RepeatState, RepeatTo, RepeatUntil};
    use serde_json::json;

    use super::*;
    use crate::{Came, Over, Wish};

    const NOW: f64 = 1_800_000_000.0;

    fn wish(what: &str) -> Wish {
        serde_json::from_value(json!({
            "what": what, "kind": "watches", "every": 600, "is": "The download is over",
        }))
        .unwrap()
    }

    fn on(thing: &str) -> Wish {
        Wish {
            on: Some(On {
                thing: thing.into(),
                name: "film.mp4".into(),
            }),
            ..wish("I tell you when the download is over")
        }
    }

    fn then(wish: Wish) -> Wish {
        Wish {
            then: Some("Open it".into()),
            ..wish
        }
    }

    fn waits(wish: Wish) -> Repeats {
        let mut repeats = Repeats::default();
        repeats.begin(wish, NOW).unwrap();
        repeats
    }

    fn sign(sign: Sign) -> RepeatSign {
        RepeatSign {
            id: "r_1".into(),
            sign,
            behind: false,
            name: None,
        }
    }

    fn behind(sign: Sign) -> RepeatSign {
        RepeatSign {
            behind: true,
            ..self::sign(sign)
        }
    }

    /// Whether somebody has to look or to do something now, and whether the
    /// user has something to hear.
    fn now(repeats: &Repeats, now: f64) -> (bool, bool) {
        (
            repeats.due(now).is_some(),
            repeats.speaks(now).is_some_and(|at| at <= now),
        )
    }

    const NOTHING: (bool, bool) = (false, false);
    const LOOKS: (bool, bool) = (true, false);
    const SAYS: (bool, bool) = (false, true);

    #[test]
    fn no_clock_runs_for_it() {
        let repeats = waits(on("file 7"));
        for later in [0.0, 600.0, 86_400.0] {
            assert_eq!(now(&repeats, NOW + later), NOTHING);
            assert_eq!(repeats.wakes(NOW + later), None);
        }
        let shown = &repeats.shown(true, NOW + 700.0).all[0];
        assert_eq!((shown.kind, shown.state), (RepeatKind::Watches, RepeatState::Waits));
        assert_eq!(shown.thing.as_deref(), Some("file 7"));
        assert!(shown.next.is_finite());
    }

    #[test]
    fn where_no_app_can_tell_somebody_looks() {
        let mut repeats = waits(wish("I tell you when it is over"));
        assert_eq!(now(&repeats, NOW), LOOKS, "they see that it works");
        repeats.start("r_1", NOW);
        repeats.came("r_1", Came::NotYet(None), NOW + 5.0);
        assert_eq!(repeats.wakes(NOW + 5.0), Some(NOW + 600.0));
        assert_eq!(repeats.hears(&sign(Sign::Well), NOW + 6.0), None);
        assert_eq!(now(&repeats, NOW + 6.0), NOTHING, "nobody follows anything for it");
    }

    #[test]
    fn what_the_app_says_is_told_or_looked_at() {
        for (heard, expected) in [
            (sign(Sign::Well), SAYS),
            (sign(Sign::Badly), SAYS),
            (sign(Sign::Stopped), SAYS),
            (sign(Sign::Over), LOOKS),
            (sign(Sign::Rests), LOOKS),
            (behind(Sign::Over), SAYS),
            (behind(Sign::Rests), SAYS),
            (sign(Sign::Moves), NOTHING),
        ] {
            let mut repeats = waits(on("file 7"));
            assert_eq!(repeats.hears(&heard, NOW + 9.0), None, "{heard:?}");
            assert_eq!(now(&repeats, NOW + 9.0), expected, "{heard:?}");
        }
        // Something is to be done once it is over, and only then.
        let mut repeats = waits(then(on("file 7")));
        repeats.hears(&sign(Sign::Well), NOW + 9.0);
        assert_eq!(now(&repeats, NOW + 9.0), LOOKS);
        let mut repeats = waits(then(on("file 7")));
        repeats.hears(&sign(Sign::Stopped), NOW + 9.0);
        assert_eq!(now(&repeats, NOW + 9.0), SAYS);
    }

    #[test]
    fn what_is_told_is_told_once() {
        let mut repeats = waits(on("file 7"));
        repeats.begin(on("file 8"), NOW).unwrap();
        repeats.hears(&sign(Sign::Well), NOW + 9.0);
        let said = repeats.says(NOW + 9.0, 0.0);
        assert_eq!(said.len(), 1);
        let (one, again) = &said[0];
        assert_eq!((one.said().map(|said| said.sign), *again), (Some(Sign::Well), false));
        assert!(!repeats.has("r_1") && repeats.has("r_2"));
        // They say "stop" to what they have just heard, and to none of the others.
        assert_eq!(repeats.stop_said(NOW + 10.0, true), []);
    }

    #[test]
    fn a_rest_that_passes_was_no_end() {
        let mut repeats = waits(on("tab 7"));
        repeats.hears(&sign(Sign::Rests), NOW + 9.0);
        repeats.hears(&sign(Sign::Moves), NOW + 10.0);
        assert_eq!(now(&repeats, NOW + 10.0), NOTHING);
        // Somebody looks already when it goes on.
        repeats.hears(&sign(Sign::Rests), NOW + 20.0);
        repeats.start("r_1", NOW + 20.0);
        repeats.hears(&sign(Sign::Moves), NOW + 21.0);
        assert_eq!(repeats.get("r_1").unwrap().said(), None);
        assert_eq!(repeats.came("r_1", Came::NotYet(None), NOW + 22.0), None);
        assert_eq!(now(&repeats, NOW + 2000.0), NOTHING);
        // And it rests once more.
        repeats.hears(&sign(Sign::Rests), NOW + 2001.0);
        assert_eq!(now(&repeats, NOW + 2001.0), LOOKS);
    }

    #[test]
    fn after_a_look_that_could_not_tell_it_is_over_all_the_same() {
        let mut repeats = waits(on("tab 7"));
        repeats.hears(&sign(Sign::Rests), NOW + 9.0);
        repeats.start("r_1", NOW + 9.0);
        let (one, over) = repeats.came("r_1", Came::Ended, NOW + 12.0).unwrap();
        assert_eq!(
            (one.said().map(|said| said.sign), over),
            (Some(Sign::Rests), Over::Ended)
        );
        assert!(repeats.all().is_empty());
    }

    /// Chrome says what a file is called only at its end.
    #[test]
    fn what_it_is_called_can_come_with_its_end() {
        let mut repeats = waits(on("file 7"));
        let name = |repeats: &Repeats| repeats.get("r_1").unwrap().wish.on.clone().unwrap().name;
        repeats.hears(&sign(Sign::Still), NOW + 6.0);
        assert_eq!(name(&repeats), "film.mp4");
        let named = RepeatSign {
            name: Some("The moon.mov".into()),
            ..sign(Sign::Well)
        };
        repeats.hears(&named, NOW + 9.0);
        assert_eq!(name(&repeats), "The moon.mov");
    }

    #[test]
    fn what_stands_still_is_told_and_goes_on() {
        let mut repeats = waits(on("file 7"));
        for of in [Sign::Still, Sign::Silent] {
            let told = repeats.hears(&sign(of), NOW + 700.0).unwrap();
            assert_eq!(told.wish.on.unwrap().name, "film.mp4");
        }
        assert_eq!(now(&repeats, NOW + 700.0), NOTHING);
        assert!(repeats.has("r_1"));
    }

    #[test]
    fn what_no_app_can_follow_any_more_is_looked_at() {
        let mut repeats = waits(on("tab 7"));
        repeats.hears(&sign(Sign::Lost), NOW + 9.0);
        assert_eq!(now(&repeats, NOW + 9.0), LOOKS);
        assert_eq!(repeats.shown(false, NOW + 9.0).all[0].thing, None);
        repeats.start("r_1", NOW + 9.0);
        repeats.came("r_1", Came::NotYet(None), NOW + 10.0);
        assert_eq!(repeats.wakes(NOW + 10.0), Some(NOW + 609.0));
    }

    #[test]
    fn it_goes_on_after_a_restart_and_what_was_said_is_said_again() {
        let mut before = waits(on("file 7"));
        before.hears(&sign(Sign::Well), NOW + 9.0);
        let kept = serde_json::to_value(before.all()).unwrap();
        let mut repeats = Repeats::read(kept.as_array().unwrap().clone());
        repeats.woke(NOW + 60.0);
        assert_eq!(now(&repeats, NOW + 60.0), NOTHING, "the app looks what became of it");
        repeats.hears(&sign(Sign::Well), NOW + 61.0);
        assert_eq!(now(&repeats, NOW + 61.0), SAYS);
    }

    #[test]
    fn two_things_are_two_and_the_same_one_is_one() {
        let mut repeats = waits(on("file 7"));
        assert_eq!(repeats.begin(on("file 8"), NOW).unwrap().id, "r_2");
        let other_words = Wish {
            what: "I say when film.mp4 is here".into(),
            ..on("file 7")
        };
        assert_eq!(repeats.begin(other_words, NOW).unwrap().id, "r_1");
        assert_eq!(repeats.all().len(), 2);
    }

    #[test]
    fn a_look_now_is_one_look() {
        let mut repeats = waits(on("file 7"));
        repeats.change("r_1", &RepeatTo::Now, NOW + 9.0).unwrap();
        assert_eq!(now(&repeats, NOW + 9.0), LOOKS);
        repeats.start("r_1", NOW + 9.0);
        repeats.came("r_1", Came::NotYet(None), NOW + 12.0);
        assert_eq!(repeats.wakes(NOW + 12.0), None);
    }

    #[test]
    fn it_can_end_by_the_clock_too() {
        let mut repeats = waits(on("file 7"));
        let at = NOW + 3600.0;
        repeats
            .change("r_1", &RepeatTo::Until(Some(RepeatUntil::At(at))), NOW)
            .unwrap();
        assert_eq!(repeats.wakes(NOW), Some(at));
        let ended = repeats.ended(at);
        assert_eq!(ended.len(), 1);
        assert!(
            !ended[0].is_long_ago(at),
            "the app saw all the time that it was not over"
        );
    }

    /// What has a time of its own comes first: one sees when.
    #[test]
    fn those_with_no_time_come_last() {
        let mut repeats = waits(on("file 7"));
        repeats.begin(wish("another"), NOW).unwrap();
        repeats.start("r_2", NOW);
        repeats.came("r_2", Came::NotYet(None), NOW + 1.0);
        let shown = repeats.shown(false, NOW + 2.0).all;
        let ids: Vec<&str> = shown.iter().map(|one| &*one.id).collect();
        assert_eq!(ids, ["r_2", "r_1"]);
    }

    /// Whoever opens the film that has come would stop what waited for it, and say so.
    #[test]
    fn no_model_hears_of_one_whose_end_has_come() {
        let looks = Wish {
            kind: RepeatKind::Looks,
            ..then(wish("See whether it is there"))
        };
        let always = Wish {
            always: true,
            ..looks.clone()
        };
        for (wish, goes_on) in [(then(on("file 7")), 0), (looks, 0), (always, 1)] {
            let mut repeats = waits(wish);
            assert_eq!(repeats.told().len(), 1);
            repeats.acts(Some("r_1"));
            assert_eq!(repeats.told().len(), goes_on);
        }
    }

    /// The name of a file and the title of a tab are nobody else's.
    #[test]
    fn a_model_hears_no_name_of_it() {
        let repeats = waits(on("file 7"));
        let told = repeats.told();
        assert_eq!(told, [r#"r_1 waits until "The download is over""#]);
    }
}
