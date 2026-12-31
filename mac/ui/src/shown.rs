//! What the user sees, and what somebody has to find out for it first.

use dardo_app::View;
use dardo_language::texts;
use dardo_language::window::Texts;

use crate::own::Own;
use crate::page::{Cards, Control, Do, Entry, Group, Kind, Page, Plate, Row, Sign, Tiles, head, search};
use crate::pages::{
    before_it_acts, first_steps, general, history, knows, menu_box, news, privacy, repeats, say, version, voice,
};

/// A page that the user looks at.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shown {
    Box,
    /// What goes on by itself.
    Repeats,
    Window(Window),
}

/// What opens by its name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Window {
    // The pages of one window, in the order that they have in its list. Each is found
    // by its number.
    General,
    Voice,
    BeforeItActs,
    Privacy,
    Knows,
    History,
    Say,
    News,
    /// A window of its own.
    FirstSteps,
    /// Of the pages of the settings the one that they looked at last.
    Settings,
}

type Name = fn(&Texts) -> &'static str;

/// Its sign in the list, its name, and what is on it.
type Listed = (Sign, Name, On);

#[derive(Clone, Copy)]
enum On {
    One(fn(&View, &Own) -> Page),
    /// It is more than one page.
    More(fn(&View, &Own) -> Body),
}

/// The list of the pages: those that belong together, under a name.
pub const LIST: [(Name, &[Window]); 3] = [
    (
        |texts| texts.settings,
        &[Window::General, Window::Voice, Window::BeforeItActs, Window::Privacy],
    ),
    (|texts| texts.yours, &[Window::Knows, Window::History]),
    (|texts| texts.learn, &[Window::Say, Window::News]),
];

impl Window {
    /// So many of them are in the list.
    pub const LISTED: usize = Window::FirstSteps as usize;

    /// Another page is another line here, and its place in `LIST`.
    fn listed(self) -> Option<Listed> {
        let listed: Listed = match self {
            Window::General => (Sign::Gear, |texts| texts.general, On::One(general::page)),
            Window::Voice => (Sign::Microphone, |texts| texts.voice, On::One(voice::page)),
            Window::BeforeItActs => (Sign::Timer, |texts| texts.before_it_acts, On::One(before_it_acts::page)),
            Window::Privacy => (Sign::Shield, |texts| texts.privacy, On::One(privacy::page)),
            Window::Knows => (Sign::Words, |texts| texts.knows, On::More(knows::body)),
            Window::History => (Sign::History, |texts| texts.history, On::More(history::body)),
            Window::Say => (Sign::Spark, |texts| texts.say, On::More(say::body)),
            Window::News => (Sign::Gift, |texts| texts.news, On::More(news::body)),
            Window::FirstSteps | Window::Settings => return None,
        };
        Some(listed)
    }

    /// At the other end of its title.
    fn beside(self, view: &View, own: &Own) -> Vec<Control> {
        let texts = &texts(view.shown_in).window;
        match self {
            Window::Say => {
                let typed = |text, own: &mut Own| own.say = text;
                vec![search(&own.say, texts.search, typed).named(texts.search_say)]
            }
            Window::Knows => knows::beside(view, own),
            Window::History => history::beside(view, own).into_iter().collect(),
            _ => vec![],
        }
    }

    /// Before its title: from what they have opened there to all of it.
    fn back(self, view: &View, own: &Own) -> Option<Control> {
        match self {
            Window::Say => say::back(view, own),
            Window::Knows => knows::back(view, own),
            Window::History => history::back(view, own),
            Window::Privacy => privacy::back(view, own),
            _ => None,
        }
    }

    /// What they look for there goes, if there is anything.
    fn clears(self, own: &Own) -> Option<Do<()>> {
        match self {
            Window::Say if !own.say.is_empty() => Some(Do::new(|(), own| own.say.clear())),
            Window::Knows => knows::leave(own),
            Window::History if !own.search.is_empty() => Some(Do::new(|(), own| own.search.clear())),
            _ => None,
        }
    }

    /// What stands over it. It is its name, unless something else is there in its place.
    fn title(self, name: Name, texts: &Texts, own: &Own) -> &'static str {
        match self == Window::Privacy && own.sees_sent {
            true => texts.sent,
            false => name(texts),
        }
    }

    pub fn is_of_the_settings(self) -> bool {
        matches!(
            self,
            Window::General | Window::Voice | Window::BeforeItActs | Window::Privacy
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Need {
    /// What macOS allows. It changes while they look, and nobody tells.
    Permissions,
    /// Whether macOS dictates with the keys that mute it.
    Keyboard,
    Microphones,
    Voices,
    /// Whether the app opens when they log in.
    Login,
    /// Whether there is a newer version.
    Version,
    /// Who pays for the model. They sign in with another account elsewhere.
    Account,
    /// Who could think, and what each of them lacks.
    Offers,
}

/// What is in it, as values.
pub struct Content {
    pub pages: Pages,
    /// One reads all of it from there.
    pub is_from_right: bool,
}

pub enum Pages {
    Box(Page),
    Repeats(Page),
    FirstSteps(Page),
    Looked(Box<Looked>),
}

/// The window with the list, and the page of it that they look at.
pub struct Looked {
    pub window: Window,
    pub title: &'static str,
    /// And what VoiceOver calls it.
    pub list: (&'static str, Vec<Group>),
    /// Under the list.
    pub foot: Page,
    /// The title, and what stands at its other end.
    pub head: Page,
    /// The button before the title, while something of the page is open.
    pub back: Option<Control>,
    /// What Esc does. `None`: it closes the window.
    pub leave: Option<Do<()>>,
    pub body: Body,
}

pub enum Body {
    /// One scrolls it when it is long.
    Page(Page),
    Plate(Plate),
    Tiles(Tiles),
    Cards(Cards),
    /// So many rows that only those one sees are made, and what stays in sight under
    /// them.
    Long {
        /// What VoiceOver calls them.
        name: &'static str,
        rows: Page,
        under: Page,
    },
}

impl Looked {
    fn of(window: Window, (_, name, on): Listed, view: &View, own: &Own) -> Looked {
        let texts = &texts(view.shown_in).window;
        let title = window.title(name, texts, own);
        let row = window.beside(view, own).into_iter().fold(head(title), Row::with);
        let back = window.back(view, own);
        let goes_back = back.as_ref().and_then(|back| match &back.kind {
            Kind::Button { press, .. } => Some(press.clone()),
            _ => None,
        });
        Looked {
            window,
            title,
            list: (texts.pages, groups(texts, window)),
            foot: version::foot(view),
            head: Page::from([row]),
            back,
            leave: window.clears(own).or(goes_back),
            body: match on {
                On::One(page) => Body::Page(page(view, own)),
                On::More(body) => body(view, own),
            },
        }
    }
}

/// `at`: the page that they look at.
fn groups(texts: &Texts, at: Window) -> Vec<Group> {
    let entry = |window: &Window| {
        let window = *window;
        let (sign, name, _) = window.listed()?;
        Some(Entry {
            name: name(texts),
            sign,
            is_chosen: window == at,
            open: Do::new(move |(), own: &mut Own| own.open(window)),
        })
    };
    let groups = LIST.iter().map(|(name, pages)| Group {
        name: name(texts),
        pages: pages.iter().filter_map(entry).collect(),
    });
    groups.collect()
}

impl Shown {
    pub fn content(self, view: &View, own: &Own) -> Content {
        Content {
            pages: self.pages(view, own),
            is_from_right: texts(view.shown_in).writing.is_from_right,
        }
    }

    fn pages(self, view: &View, own: &Own) -> Pages {
        let window = match self {
            Shown::Box => return Pages::Box(menu_box::page(view, own)),
            Shown::Repeats => return Pages::Repeats(repeats::page(view, own)),
            Shown::Window(window) => window,
        };
        match window.listed() {
            Some(listed) => Pages::Looked(Box::new(Looked::of(window, listed, view, own))),
            None => Pages::FirstSteps(first_steps::page(view, own)),
        }
    }

    pub fn needs(self) -> &'static [Need] {
        match self {
            Shown::Box => &[Need::Keyboard, Need::Account, Need::Microphones],
            Shown::Repeats => &[],
            Shown::Window(Window::FirstSteps) => &[Need::Permissions, Need::Offers],
            Shown::Window(Window::General) => &[Need::Version, Need::Login, Need::Offers],
            Shown::Window(Window::Voice) => &[Need::Version, Need::Microphones, Need::Voices],
            // The version is under the list, whatever they look at.
            Shown::Window(_) => &[Need::Version],
        }
    }
}

#[cfg(test)]
mod tests {
    use dardo_language::Written;

    use super::*;
    use crate::own::Todo;
    use crate::page::Kind;
    use crate::testing::samples::{ready, with_cards};

    fn listed() -> Vec<Window> {
        LIST.iter().flat_map(|(_, pages)| pages.to_vec()).collect()
    }

    fn looked(window: Window, view: &View, own: &Own) -> Looked {
        match Shown::Window(window).pages(view, own) {
            Pages::Looked(looked) => *looked,
            _ => panic!("{window:?} is in the list"),
        }
    }

    #[test]
    fn every_page_is_found_by_its_number_and_stands_there_in_the_list() {
        let numbers = listed().into_iter().map(|window| window as usize);
        assert_eq!(numbers.collect::<Vec<_>>(), (0..Window::LISTED).collect::<Vec<_>>());
        assert!(listed().into_iter().all(|window| window.listed().is_some()));
        for window in [Window::FirstSteps, Window::Settings] {
            assert!(window.listed().is_none());
        }
    }

    #[test]
    fn a_click_in_the_list_opens_the_page_and_one_sees_which_it_is() {
        for language in Written::all() {
            let view = View {
                shown_in: Some(language),
                ..ready()
            };
            for window in listed() {
                let mut own = Own {
                    order: Some(1.0),
                    ..Own::default()
                };
                let looked = looked(window, &view, &own);
                let (_, groups) = looked.list;
                let entries = groups.iter().flat_map(|group| &group.pages);
                let chosen: Vec<&Entry> = entries.filter(|entry| entry.is_chosen).collect();
                assert_eq!(chosen.len(), 1);
                assert_eq!(chosen[0].name, looked.title);
                assert_eq!(looked.head.words()[0], looked.title);
                chosen[0].open.run((), &mut own);
                assert!(matches!(own.todo[..], [Todo::Open(opened)] if opened == window));
                assert_eq!(own.order, None, "all of them, and not one from before");
            }
            let looked = looked(Window::Say, &view, &Own::default());
            let names: Vec<&str> = looked.list.1.iter().map(|group| group.name).collect();
            let texts = &language.texts().window;
            assert_eq!(names, [texts.settings, texts.yours, texts.learn]);
        }
    }

    #[test]
    fn three_pages_have_a_field_to_look_for_something_beside_their_title() {
        let view = with_cards(&[["Marta", "", "", "My partner"]], 0);
        let mut own = Own::default();
        for window in listed() {
            let head = looked(window, &view, &own).head;
            let fields = head.0[0]
                .controls
                .iter()
                .filter(|one| matches!(one.kind, Kind::Field { .. }));
            let has_one = matches!(window, Window::Say | Window::Knows | Window::History);
            assert_eq!(fields.count(), usize::from(has_one), "{window:?}");
        }
        let head = looked(Window::Say, &view, &own).head;
        head.write("Search what you can say", "the volume", &mut own);
        assert_eq!((&*own.say, &*own.search), ("the volume", ""));
    }

    #[test]
    fn a_page_that_shows_it_finds_it_out() {
        let pages: Vec<Shown> = listed().into_iter().map(Shown::Window).collect();
        let first_steps = Shown::Window(Window::FirstSteps);
        let who = |need: Need| {
            let all = [Shown::Box, first_steps].into_iter().chain(pages.clone());
            all.filter(move |shown| shown.needs().contains(&need))
                .collect::<Vec<_>>()
        };
        let [general, voice] = [Window::General, Window::Voice].map(Shown::Window);
        assert_eq!(who(Need::Permissions), [first_steps]);
        assert_eq!(who(Need::Keyboard), [Shown::Box]);
        assert_eq!(who(Need::Account), [Shown::Box]);
        assert_eq!(who(Need::Microphones), [Shown::Box, voice]);
        assert_eq!(who(Need::Voices), [voice]);
        assert_eq!(who(Need::Login), [general]);
        assert_eq!(who(Need::Offers), [first_steps, general]);
        assert_eq!(who(Need::Version), pages, "it stands under the list");
    }
}
