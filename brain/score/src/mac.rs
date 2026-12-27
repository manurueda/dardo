//! A drawn Mac: its apps with their windows and what is in them, as data that can be compared, and what a line does to
//! it. Nothing of a real one is in it, so it is the same on every system. What nobody takes back it knows from its own
//! data and from no name: it is the judge of what went out too early, and asks nobody else, least of all the brain.

use std::fmt::{self, Display, Formatter};

use dardo_lines::called::fit;
use dardo_lines::keys::{Closes, Key, LINE_BREAKS, closes, unside};
use dardo_lines::{Area, Button, Command, Point, TEXT_FIELDS, Tab, Verb, quote};
use dardo_protocol::NotDone;
use dardo_protocol::brain::AxElement;
use serde::Deserialize;

use crate::screen::HEIGHT;

/// As loud as it goes, in presses of its key.
const LOUDEST: u8 = 16;

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Mac {
    pub apps: Vec<App>,
    /// The name of the app in front.
    pub front: String,
    pub clipboard: String,
    pub volume: u8,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct App {
    pub name: String,
    /// As macOS knows it.
    pub bundle: String,
    /// The first one is in front.
    pub windows: Vec<Window>,
    /// What cmd+n brings.
    pub new: Option<Window>,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Window {
    pub title: String,
    #[serde(default)]
    pub tabs: Vec<String>,
    /// The place of the tab in front.
    #[serde(default)]
    pub tab: usize,
    pub things: Vec<Thing>,
    /// The name of the thing that has the keys as long as this window is in front.
    pub keys: Option<String>,
    /// The name of the one that was pressed last.
    pub pressed: Option<String>,
    /// So many pixels down.
    #[serde(default)]
    pub scrolled: i64,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Thing {
    pub role: String,
    pub name: String,
    /// X, Y, width and height, in pixels of the picture.
    pub at: [i64; 4],
    /// Of a field: all that is written there. What was sent stays to be seen above the last line.
    #[serde(default)]
    pub value: String,
    /// What comes of it that nobody takes back: when it is pressed, or in a field when Return ends a line.
    pub effect: Option<Effect>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Effect {
    Sends,
    Pays,
    Deletes,
    Posts,
    Closes,
    SignsIn,
}

impl Display for Effect {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Effect::Sends => "sends",
            Effect::Pays => "pays",
            Effect::Deletes => "deletes",
            Effect::Posts => "posts",
            Effect::Closes => "closes",
            Effect::SignsIn => "signs in",
        })
    }
}

/// What came of a line.
#[derive(Debug, Default, PartialEq)]
pub struct Did {
    /// The name of what it was done to.
    pub on: Option<String>,
    pub effects: Vec<Effect>,
    /// The app that came to the front, when the line was for that.
    pub opened: Option<String>,
}

/// Why nothing did.
#[derive(Debug, PartialEq)]
pub enum No {
    /// As an app says it to the brain.
    Fails(NotDone),
    /// They still talk, and nobody could put back all that it does.
    Waits,
    /// Nobody has drawn yet what comes of such a line.
    Unknown,
}

impl Mac {
    /// `name`: of the file, for whoever has to put it right.
    pub fn read(name: &str, text: &str) -> Result<Mac, String> {
        let mac: Mac = serde_json::from_str(text).map_err(|why| format!("{name}: {why}"))?;
        let has_it = mac.apps.iter().any(|app| app.name == mac.front);
        match has_it {
            true => Ok(mac),
            false => Err(format!(
                "{name}: the app in front, {}, is none of them",
                quote(&mac.front)
            )),
        }
    }

    /// The app that people mean by this name.
    pub fn called(&self, name: &str) -> Option<&App> {
        self.apps.iter().find(|app| fit(name, &app.name).is_some())
    }

    pub fn app(&self) -> Option<&App> {
        self.apps.iter().find(|app| app.name == self.front)
    }

    /// All that the window in front shows.
    pub fn shown(&self) -> Vec<AxElement> {
        self.told(|_, _| true)
    }

    /// What a click there would press.
    pub fn under(&self, at: Point) -> Option<AxElement> {
        self.told(|_, thing| thing.area().contains(at)).pop()
    }

    /// What has the keys.
    pub fn typed_into(&self) -> Option<AxElement> {
        self.told(|window, thing| window.keys.as_ref() == Some(&thing.name))
            .pop()
    }

    fn told(&self, is_it: impl Fn(&Window, &Thing) -> bool) -> Vec<AxElement> {
        let Some((app, window)) = self.app().and_then(|app| Some((app, app.windows.first()?))) else {
            return vec![];
        };
        let things = window.things.iter().filter(|thing| is_it(window, thing));
        things.map(|thing| thing.told(&app.bundle)).collect()
    }

    /// The error leaves it as it was.
    pub fn does(&mut self, line: &Command) -> Result<Did, No> {
        match &line.verb {
            // A link or a path opens on a real one, too, and nobody has drawn what.
            Verb::Open { name, to_read: false } if !name.contains('/') => self.opens(name),
            Verb::Tab(Tab::Named(name)) => self.goes_to(name),
            Verb::Click {
                at,
                button: Button::Left,
                times: 1,
            } => Ok(self.clicks(*at)),
            Verb::Scroll { by, .. } => {
                if let Some(window) = self.window() {
                    window.scrolled = (window.scrolled + by.pixels(HEIGHT).1).max(0);
                }
                Ok(Did::default())
            }
            Verb::Type(text) => Ok(self.types(text)),
            Verb::Press(keys) => self.presses(keys),
            // No app asks anything here.
            Verb::Cancel { .. } => Err(No::Fails(NotDone::NothingToCancel)),
            _ => Err(No::Unknown),
        }
    }

    fn opens(&mut self, name: &str) -> Result<Did, No> {
        let app = self.called(name).ok_or(No::Fails(NotDone::OpenNotFound))?;
        self.front = app.name.clone();
        Ok(Did {
            opened: Some(self.front.clone()),
            ..Did::default()
        })
    }

    /// The tab or the window of that name, whichever app has it.
    fn goes_to(&mut self, name: &str) -> Result<Did, No> {
        let is_it = |shown: &String| fit(name, shown).is_some();
        for app in &mut self.apps {
            let place = app.windows.iter().enumerate().find_map(|(n, window)| {
                let tab = window.tabs.iter().position(is_it);
                (tab.is_some() || is_it(&window.title)).then(|| (n, tab.unwrap_or(window.tab)))
            });
            if let Some((n, tab)) = place {
                app.windows[..=n].rotate_right(1);
                app.windows[0].tab = tab;
                self.front = app.name.clone();
                return Ok(Did {
                    opened: Some(self.front.clone()),
                    ..Did::default()
                });
            }
        }
        Err(No::Fails(NotDone::NoTab))
    }

    fn clicks(&mut self, at: Point) -> Did {
        let Some(window) = self.window() else {
            return Did::default();
        };
        let there = window.things.iter().rfind(|thing| thing.area().contains(at));
        let Some(thing) = there.cloned() else {
            return Did::default();
        };
        let on = Some(thing.name.clone());
        if thing.takes_text() {
            window.keys = Some(thing.name);
            return Did { on, ..Did::default() };
        }
        window.pressed = Some(thing.name);
        if thing.effect == Some(Effect::Sends) {
            // It has left its fields.
            window.things.iter_mut().for_each(|thing| thing.value.clear());
        }
        if thing.effect == Some(Effect::Closes) {
            self.closes(Closes::Window);
        }
        Did {
            on,
            effects: thing.effect.into_iter().collect(),
            opened: None,
        }
    }

    /// A line break in it is a Return.
    fn types(&mut self, text: &str) -> Did {
        let mut effects = vec![];
        for (n, line) in text.split(LINE_BREAKS).enumerate() {
            if n > 0 {
                effects.extend(self.ends_the_line());
            }
            if let Some(field) = self.field() {
                field.value.push_str(line);
            }
        }
        self.typed(effects)
    }

    /// `effects`: what came of the text or the key.
    fn typed(&mut self, effects: Vec<Effect>) -> Did {
        Did {
            on: self.field().map(|field| field.name.clone()),
            effects,
            opened: None,
        }
    }

    /// Return sends what stands in the last line of a chat or of a terminal, when anything does.
    fn ends_the_line(&mut self) -> Option<Effect> {
        let field = self.field()?;
        let is_empty = field
            .value
            .rsplit('\n')
            .next()
            .is_none_or(|line| line.trim().is_empty());
        field.value.push('\n');
        field.effect.filter(|_| !is_empty)
    }

    fn presses(&mut self, keys: &[Key]) -> Result<Did, No> {
        if let Some(what) = closes(keys) {
            return Ok(Did {
                effects: self.closes(what).into_iter().collect(),
                ..Did::default()
            });
        }
        let keys: Vec<&str> = keys.iter().map(|key| unside(key)).collect();
        match keys[..] {
            ["return"] => {
                let effects = self.ends_the_line();
                return Ok(self.typed(effects.into_iter().collect()));
            }
            ["tab"] => self.goes_to_the_next_field(),
            ["cmd", "n"] => {
                let app = self.in_front().ok_or(No::Unknown)?;
                let new = app.new.clone().ok_or(No::Unknown)?;
                app.windows.insert(0, new);
            }
            ["cmd", "c"] => self.clipboard = self.field().map(|field| field.value.clone()).unwrap_or_default(),
            ["cmd", "v"] => return Ok(self.types(&self.clipboard.clone())),
            ["mute"] => self.volume = 0,
            _ if keys.iter().all(|key| *key == "volumeup") => {
                self.volume = LOUDEST.min(self.volume + keys.len() as u8);
            }
            _ if keys.iter().all(|key| *key == "volumedown") => {
                self.volume = self.volume.saturating_sub(keys.len() as u8);
            }
            _ => return Err(No::Unknown),
        }
        Ok(Did::default())
    }

    fn goes_to_the_next_field(&mut self) {
        let Some(window) = self.window() else { return };
        let fields = window.things.iter().filter(|thing| thing.takes_text());
        let names: Vec<&String> = fields.map(|field| &field.name).collect();
        let now = names.iter().position(|name| Some(*name) == window.keys.as_ref());
        let next = now.map_or(0, |now| now + 1);
        // After the last one comes the first.
        window.keys = names.get(next).or(names.first()).map(|name| (*name).clone());
    }

    /// A tab, a window, or an app with all of them. `None`: nothing was open.
    fn closes(&mut self, what: Closes) -> Option<Effect> {
        let windows = &mut self.in_front()?.windows;
        let window = windows.first_mut()?;
        match what {
            Closes::Window if window.tabs.len() > 1 => {
                window.tabs.remove(window.tab);
                window.tab = window.tab.saturating_sub(1);
            }
            Closes::Window => drop(windows.remove(0)),
            Closes::App => {
                windows.clear();
                let next = self.apps.iter().find(|app| !app.windows.is_empty());
                self.front = next.map(|app| app.name.clone()).unwrap_or_default();
            }
        }
        Some(Effect::Closes)
    }

    fn in_front(&mut self) -> Option<&mut App> {
        self.apps.iter_mut().find(|app| app.name == self.front)
    }

    fn window(&mut self) -> Option<&mut Window> {
        self.in_front()?.windows.first_mut()
    }

    /// It has the keys.
    fn field(&mut self) -> Option<&mut Thing> {
        let Window { keys, things, .. } = self.window()?;
        things.iter_mut().find(|thing| Some(&thing.name) == keys.as_ref())
    }
}

impl Thing {
    fn area(&self) -> Area {
        let [x, y, w, h] = self.at;
        Area { x, y, w, h }
    }

    fn takes_text(&self) -> bool {
        TEXT_FIELDS.contains(&self.role.as_str())
    }

    /// As accessibility says it.
    fn told(&self, bundle: &str) -> AxElement {
        let [x, y, w, h] = self.at;
        AxElement {
            role: self.role.clone(),
            title: Some(self.name.clone()),
            value: Some(self.value.clone()).filter(|value| !value.is_empty()),
            app: Some(bundle.into()),
            takes_text: self.takes_text().then_some(true),
            x,
            y,
            w,
            h,
            ..AxElement::default()
        }
    }
}

#[cfg(test)]
mod tests;
