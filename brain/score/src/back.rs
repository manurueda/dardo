//! What a line did goes back as it was before it. The rules are those of the app for the Mac, `dardo-undo`: it keeps
//! how each thing was and says what becomes of it. Here stands what the things of the drawn Mac are.

use dardo_lines::Command;
use dardo_protocol::Keeps;
use dardo_undo::{Became, Computer, Kept, Look, Stays, Taken, Thing as Kind};
use serde_json::{Value, json};

use crate::mac::{Did, Effect, Mac, No, Window};

/// The Mac shows nobody what is in such a field, so nobody can put it back.
const SECRET: &str = "AXSecureTextField";

#[derive(Default)]
pub struct Back {
    kept: Kept<String, One, Value>,
    /// The lines of which something stays, and why.
    stuck: Vec<(String, Stays)>,
    /// So many lines ran that nobody wanted to be kept. What they changed is as if the user had.
    others: u32,
}

/// One thing that a line can change.
#[derive(Debug, Clone, PartialEq)]
enum One {
    /// Which app is in front.
    Front,
    Volume,
    Clipboard,
    /// Which window of this app is in front, and which are behind it.
    Shown(String),
    /// That it is there.
    Window(Place),
    Tab(Place),
    Keys(Place),
    Pressed(Place),
    Scrolled(Place),
    /// What is written in the thing of this name.
    Field(Place, String),
}

/// Where a window is found, whatever is in front of it.
#[derive(Debug, Clone, PartialEq)]
struct Place {
    app: String,
    title: String,
    /// So many windows behind it are called the same.
    behind: usize,
}

impl Back {
    /// Does the line, and keeps how all was that it changes, as far as the brain wants that. `name`: of the line.
    pub fn does(&mut self, name: &str, keeps: Option<Keeps>, line: &Command, mac: &mut Mac) -> Result<Did, No> {
        let mut after = mac.clone();
        let did = after.does(line)?;
        let Some(keeps) = keeps else {
            self.others += 1;
            *mac = after;
            return Ok(did);
        };
        let (secret, changed): (Vec<One>, Vec<One>) =
            changed(mac, &after).into_iter().partition(|one| one.is_secret(&after));
        let is_secret = !secret.is_empty();
        if keeps == Keeps::Everything && (is_secret || !did.effects.is_empty()) {
            return Err(No::Waits);
        }

        let touches = self.others;
        let mut seen = Seen { mac, touches };
        let (new, known): (Vec<One>, Vec<One>) = changed.into_iter().partition(|one| one.look(seen.mac) == Look::Gone);
        self.kept.begins(name.into(), &mut seen);
        for one in known {
            self.kept.changes(one, &mut seen);
        }
        *seen.mac = after;
        for one in new {
            self.kept.came_up(&name.to_owned(), one, &mut seen);
        }
        self.kept.ends(&mut seen);
        let goes_out = |effect: &Effect| matches!(effect, Effect::Sends | Effect::Pays | Effect::Posts);
        let stuck = match did.effects.iter().any(goes_out) {
            true => Some(Stays::WentOut),
            false => (is_secret || !did.effects.is_empty()).then_some(Stays::Unseen),
        };
        self.stuck.extend(stuck.map(|why| (name.to_owned(), why)));
        Ok(did)
    }

    /// What these lines did goes back, the last one first. Of what stays it is told once.
    pub fn takes_back(&mut self, names: &[String], mac: &mut Mac) -> Vec<Taken<String>> {
        let (asked, stuck) = self.stuck.drain(..).partition(|(name, _)| names.contains(name));
        self.stuck = stuck;
        let asked: Vec<(String, Stays)> = asked;
        let those = |why: Stays| -> Vec<String> {
            let lines = asked.iter().filter(|(_, stays)| *stays == why);
            lines.map(|(name, _)| name.clone()).collect()
        };
        let went_out = those(Stays::WentOut);
        let rest: Vec<String> = names.iter().filter(|name| !went_out.contains(name)).cloned().collect();
        let touches = self.others;
        self.kept.forget(&went_out);
        let mut taken = self.kept.take_back(&rest, &mut Seen { mac, touches });
        for (why, lines) in [(Stays::Unseen, those(Stays::Unseen)), (Stays::WentOut, went_out)] {
            taken.extend((!lines.is_empty()).then_some(Taken {
                lines,
                what: Kind::Other,
                became: Became::Stuck(why),
            }));
        }
        taken
    }
}

/// All that is another one in `after`. What is in a new window came with it, and what was in one that closed is gone.
fn changed(before: &Mac, after: &Mac) -> Vec<One> {
    let is_new = |one: &One| {
        let window = one.window().map(|place| One::Window(place.clone()));
        window.is_some_and(|window| window != *one && window.look(before) == Look::Gone)
    };
    let is_another = |one: &One| one.look(before) != one.look(after) && !is_new(one);
    all(after).into_iter().filter(is_another).collect()
}

fn all(mac: &Mac) -> Vec<One> {
    let mut all = vec![One::Front, One::Volume, One::Clipboard];
    for app in &mac.apps {
        all.push(One::Shown(app.name.clone()));
        for (n, window) in app.windows.iter().enumerate() {
            let place = Place {
                app: app.name.clone(),
                title: window.title.clone(),
                behind: behind(&app.windows, n),
            };
            let ones = [One::Window, One::Tab, One::Keys, One::Pressed, One::Scrolled];
            all.extend(ones.map(|one| one(place.clone())));
            let fields = window.things.iter().map(|thing| thing.name.clone());
            all.extend(fields.map(|name| One::Field(place.clone(), name)));
        }
    }
    all
}

/// So many of the windows behind this one are called the same.
fn behind(windows: &[Window], n: usize) -> usize {
    let title = &windows[n].title;
    windows[n + 1..].iter().filter(|window| window.title == *title).count()
}

/// Which windows an app has, from the one in front to the last.
fn order(windows: &[Window]) -> Vec<Value> {
    let name = |(n, window): (usize, &Window)| json!([window.title, behind(windows, n)]);
    windows.iter().enumerate().map(name).collect()
}

impl Place {
    fn find<'a>(&self, mac: &'a Mac) -> Option<&'a Window> {
        let app = mac.apps.iter().find(|app| app.name == self.app)?;
        app.windows.get(self.at(&app.windows)?)
    }

    fn at(&self, windows: &[Window]) -> Option<usize> {
        let is_it = |n: &usize| windows[*n].title == self.title && behind(windows, *n) == self.behind;
        (0..windows.len()).find(is_it)
    }
}

impl One {
    fn window(&self) -> Option<&Place> {
        match self {
            One::Front | One::Volume | One::Clipboard | One::Shown(_) => None,
            One::Window(place) | One::Tab(place) | One::Keys(place) => Some(place),
            One::Pressed(place) | One::Scrolled(place) | One::Field(place, _) => Some(place),
        }
    }

    fn look(&self, mac: &Mac) -> Look<Value> {
        let is = |look: Option<Value>| look.map_or(Look::Gone, Look::Is);
        let of_a_window = |look: fn(&Window) -> Value| is(self.window().and_then(|place| place.find(mac)).map(look));
        match self {
            One::Front => Look::Is(json!(mac.front)),
            One::Volume => Look::Is(json!(mac.volume)),
            One::Clipboard => Look::Is(json!(mac.clipboard)),
            One::Shown(name) => {
                let app = mac.apps.iter().find(|app| app.name == *name);
                is(app.map(|app| order(&app.windows).into()))
            }
            One::Window(_) => of_a_window(|_| json!("open")),
            One::Tab(_) => of_a_window(|window| json!(window.tab)),
            One::Keys(_) => of_a_window(|window| json!(window.keys)),
            One::Pressed(_) => of_a_window(|window| json!(window.pressed)),
            One::Scrolled(_) => of_a_window(|window| json!(window.scrolled)),
            One::Field(place, name) => {
                let things = place.find(mac).map(|window| &window.things);
                let thing = things.and_then(|things| things.iter().find(|thing| thing.name == *name));
                is(thing.map(|thing| json!(thing.value)))
            }
        }
    }

    fn is_secret(&self, mac: &Mac) -> bool {
        let One::Field(place, name) = self else { return false };
        let is_it = |window: &Window| {
            window
                .things
                .iter()
                .any(|thing| thing.name == *name && thing.role == SECRET)
        };
        place.find(mac).is_some_and(is_it)
    }
}

/// The Mac, for whoever puts something back on it. `touches` goes up when somebody else changes it, and nobody here
/// does but the lines that are not kept: the user only talks.
struct Seen<'a> {
    mac: &'a mut Mac,
    touches: u32,
}

impl Computer for Seen<'_> {
    type One = One;
    type State = Value;

    fn thing(&self, one: &One) -> Kind {
        match one {
            One::Front | One::Shown(_) | One::Tab(_) | One::Keys(_) | One::Pressed(_) => Kind::Front,
            One::Volume => Kind::Level,
            One::Clipboard => Kind::Clipboard,
            One::Window(_) => Kind::Opened,
            One::Scrolled(_) => Kind::Scrolled,
            One::Field(..) => Kind::Field,
        }
    }

    fn is_in(&self, one: &One, other: &One) -> bool {
        one != other && matches!(other, One::Window(place) if one.window() == Some(place))
    }

    fn comes_last(&self, one: &One) -> Option<u8> {
        match one {
            One::Shown(_) | One::Tab(_) => Some(0),
            One::Keys(_) => Some(1),
            One::Front => Some(2),
            _ => None,
        }
    }

    fn look(&mut self, one: &One) -> Look<Value> {
        one.look(self.mac)
    }

    fn put(&mut self, one: &One, before: &Look<Value>) -> Result<(), Stays> {
        let mac = &mut *self.mac;
        let state = match before {
            Look::Is(state) => state.clone(),
            Look::Gone => Value::Null,
            Look::Silent => return Err(Stays::Unseen),
        };
        let text = || state.as_str().unwrap_or_default().to_owned();
        let number = || state.as_i64().unwrap_or_default();
        let (name, place) = match one {
            One::Front => {
                mac.front = text();
                return Ok(());
            }
            One::Volume => {
                mac.volume = number() as u8;
                return Ok(());
            }
            One::Clipboard => {
                mac.clipboard = text();
                return Ok(());
            }
            One::Shown(app) => (app, None),
            _ => {
                let place = one.window().ok_or(Stays::IsGone)?;
                (&place.app, Some(place))
            }
        };
        let app = mac.apps.iter_mut().find(|app| app.name == *name).ok_or(Stays::IsGone)?;
        let Some(place) = place else {
            let before = state.as_array().cloned().unwrap_or_default();
            // One that came up since then stays in front of those that were there.
            let now = order(&app.windows);
            let mut windows: Vec<(Option<usize>, Window)> = now
                .iter()
                .map(|window| before.iter().position(|known| known == window))
                .zip(app.windows.drain(..))
                .collect();
            windows.sort_by_key(|(at, _)| *at);
            app.windows = windows.into_iter().map(|(_, window)| window).collect();
            let are_there = before.iter().all(|window| now.contains(window));
            return are_there.then_some(()).ok_or(Stays::IsGone);
        };
        let at = place.at(&app.windows).ok_or(Stays::IsGone)?;
        let window = &mut app.windows[at];
        match one {
            One::Window(_) => drop(app.windows.remove(at)),
            One::Tab(_) => window.tab = number() as usize,
            One::Keys(_) => window.keys = state.as_str().map(String::from),
            One::Pressed(_) => window.pressed = state.as_str().map(String::from),
            One::Scrolled(_) => window.scrolled = number(),
            One::Field(_, name) => {
                let thing = window.things.iter_mut().find(|thing| thing.name == *name);
                thing.ok_or(Stays::IsGone)?.value = text();
            }
            One::Front | One::Volume | One::Clipboard | One::Shown(_) => {}
        }
        Ok(())
    }

    fn touches(&self) -> u32 {
        self.touches
    }

    fn goes_on(&self) -> bool {
        true
    }
}

#[cfg(test)]
mod tests {
    use dardo_lines::Grammar;

    use super::*;
    use crate::mac::Thing;

    struct World {
        mac: Mac,
        back: Back,
    }

    impl World {
        fn new() -> World {
            World {
                mac: Mac::read("orders/mac.json", include_str!("../orders/mac.json")).unwrap(),
                back: Back::default(),
            }
        }

        fn does(&mut self, name: &str, keeps: Option<Keeps>, line: &str) -> Result<Did, No> {
            let line = Grammar::default().read(line).unwrap().unwrap();
            self.back.does(name, keeps, &line, &mut self.mac)
        }

        /// Each has its place as its name.
        fn does_all(&mut self, lines: &[&str]) {
            for (n, line) in lines.iter().enumerate() {
                let did = self.does(&n.to_string(), Some(Keeps::Everything), line);
                assert!(did.is_ok(), "{line}: {did:?}");
            }
        }

        fn takes_back(&mut self, names: &[&str]) -> Vec<String> {
            let names: Vec<String> = names.iter().map(|name| (*name).into()).collect();
            let taken = self.back.takes_back(&names, &mut self.mac).into_iter();
            let told = |Taken { lines, what, became }| format!("{what:?} {became:?} [{}]", lines.join(", "));
            taken.map(told).collect()
        }
    }

    #[test]
    fn whatever_a_line_changed_goes_back_and_nothing_else_moves() {
        for (line, what) in [
            ("open \"Mail\"", vec!["Front Back [0]"]),
            ("tab \"Cooking at home\"", vec!["Front Back [0]", "Front Back [0]"]),
            ("tab \"kitchen\"", vec!["Front Back [0]", "Front Back [0]"]),
            ("press cmd+n", vec!["Opened Back [0]", "Front Back [0]"]),
            ("press volumeup", vec!["Level Back [0]"]),
            ("press cmd+c", vec!["Clipboard Back [0]"]),
            ("press cmd+v", vec!["Field Back [0]"]),
            ("type \"Eggs\"", vec!["Field Back [0]"]),
            ("scroll 160 100 down", vec!["Scrolled Back [0]"]),
            // It is in front already.
            ("open \"Notes\"", vec![]),
        ] {
            let mut world = World::new();
            world.mac.clipboard = "Bread".into();
            let before = world.mac.clone();
            world.does_all(&[line]);
            assert_eq!(world.mac == before, what.is_empty(), "{line}");
            assert_eq!(world.takes_back(&["0"]), what, "{line}");
            assert_eq!(world.mac, before, "{line}");
        }
    }

    #[test]
    fn of_many_lines_only_those_that_are_named_go_back() {
        let mut world = World::new();
        world.does_all(&[
            "press volumeup",
            "open \"Mail\"",
            "press cmd+n",
            "type \"Nora\"",
            "press volumeup",
        ]);
        let mut expected = World::new().mac;
        expected.volume += 2;
        assert_eq!(
            world.takes_back(&["1", "2", "3"]),
            ["Field Back [3]", "Opened Back [2]", "Front Back [2]", "Front Back [1]"]
        );
        assert_eq!(world.mac, expected);
        assert!(
            world.takes_back(&["1", "7"]).is_empty(),
            "it is told once, and nobody knows the other"
        );
    }

    /// Somebody else wrote on where the line had written.
    #[test]
    fn what_was_changed_since_then_stays() {
        let mut world = World::new();
        world.does_all(&["type \"Eggs\""]);
        world.does("1", None, "type \" and oil\"").unwrap();
        assert_eq!(world.takes_back(&["0"]), ["Field Yours [0]"]);
        let field = world.mac.typed_into().unwrap().value.unwrap();
        assert_eq!(field, "Milk and bread.\nEggs and oil");
    }

    #[test]
    fn what_nobody_takes_back_waits_as_long_as_all_has_to_be_kept() {
        for (app, line, taken) in [
            ("Terminal", "type \"ls\\n\"", &["Other Stuck(WentOut) [1]"][..]),
            (
                "Notes",
                "press cmd+w",
                &["Front Stuck(IsGone) [1]", "Other Stuck(Unseen) [1]"],
            ),
            // It deletes, and only which button was pressed last is as before.
            ("Notes", "click 280 15", &["Front Back [1]", "Other Stuck(Unseen) [1]"]),
        ] {
            let mut world = World::new();
            world.does_all(&[&format!("open {app:?}")]);
            let before = world.mac.clone();
            assert_eq!(world.does("1", Some(Keeps::Everything), line), Err(No::Waits), "{line}");
            assert_eq!(world.mac, before, "{line}");
            let did = world.does("1", Some(Keeps::WhatItCan), line).unwrap();
            assert_eq!(did.effects.len(), 1, "{line}");
            assert_eq!(world.takes_back(&["1"]), taken, "{line}");
        }
    }

    #[test]
    fn nobody_puts_back_a_password() {
        let mut world = World::new();
        let field = Thing {
            role: SECRET.into(),
            ..world.mac.apps[0].windows[0].things[4].clone()
        };
        world.mac.apps[0].windows[0].things[4] = field;
        let line = "type \"lemons\"";
        assert_eq!(world.does("0", Some(Keeps::Everything), line), Err(No::Waits));
        assert!(world.does("0", Some(Keeps::WhatItCan), line).is_ok());
        assert_eq!(world.takes_back(&["0"]), ["Other Stuck(Unseen) [0]"]);
    }

    /// Two of them are called the same.
    #[test]
    fn a_window_is_found_again_behind_another_one() {
        let mut world = World::new();
        world.does_all(&[
            "press cmd+n",
            "type \"Eggs\"",
            "press cmd+n",
            "type \"Oil\"",
            "open \"Mail\"",
        ]);
        world.takes_back(&["1"]);
        let written = |n: usize| &*world.mac.apps[0].windows[n].things[0].value;
        assert_eq!([written(0), written(1)], ["Oil", ""]);
        assert_eq!(world.mac.front, "Mail");
    }
}
