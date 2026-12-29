//! What one can say to it, and what comes of it: a tile for each kind of that, and all of the
//! one that they open.

use dardo_app::{TalkKey, View, Wish};
use dardo_language::learn::{How, Thing};
use dardo_language::texts;
use dardo_text::unicode::lower_without_marks;

use crate::own::Own;
use crate::page::{Badge, Control, Do, Page, Phrase, Row, Sign, Tile, Tiles, Under, button, heading, label, phrase};
use crate::shown::Body;

/// Of the kinds, in the order of the texts.
const SIGNS: [Sign; 10] = [
    Sign::Voice,
    Sign::Tabs,
    Sign::Find,
    Sign::Pencil,
    Sign::Terminal,
    Sign::Mac,
    Sign::List,
    Sign::Route,
    Sign::Shield,
    Sign::Arrow,
];

/// What they look for, or the kinds: the field for that is beside the title.
pub fn body(view: &View, own: &Own) -> Body {
    if looks_for_something(own) {
        return Body::Page(found(view, own));
    }
    let kinds = kinds(view, "");
    let tile = |((title, things), sign): (&(&str, Vec<&'static Thing>), Sign)| {
        let said = things.iter().find(|thing| !thing.says.is_empty());
        let first = said.or(things.first()).map(|thing| line_of(thing, view));
        let first = first.unwrap_or_default();
        Tile {
            badge: Badge::Sign(sign),
            name: (*title).to_owned(),
            under: match first.says.is_empty() {
                true => Under::About(first.does),
                false => Under::Said(first.says),
            },
        }
    };
    let all_of = |place: usize| {
        let (_, things) = kinds.get(place)?;
        let rows = things.iter().map(|thing| Row::from(line_of(thing, view)).loose());
        Some((place, Page(rows.collect())))
    };
    Body::Tiles(Tiles {
        name: texts(view.shown_in).window.say,
        tiles: kinds.iter().zip(SIGNS).map(tile).collect(),
        open: own.topic.and_then(all_of),
        press: Do::new(|place, own: &mut Own| own.topic = Some(place)),
    })
}

/// From the kind that is open to all of them.
pub fn back(view: &View, own: &Own) -> Option<Control> {
    let is_open = own.topic.is_some() && !looks_for_something(own);
    is_open.then(|| button(texts(view.shown_in).window.back, |own| own.topic = None))
}

fn looks_for_something(own: &Own) -> bool {
    !own.say.trim().is_empty()
}

/// Each with what there is in it for them.
fn kinds(view: &View, search: &str) -> Vec<(&'static str, Vec<&'static Thing>)> {
    let texts = &texts(view.shown_in).learn;
    texts.found(search, view.settings.holds_to_talk, lower_without_marks)
}

/// A card for each group that has something of what they look for.
fn found(view: &View, own: &Own) -> Page {
    let mut rows = vec![];
    for (title, things) in kinds(view, &own.say) {
        rows.push(heading(title));
        rows.extend(things.into_iter().map(|thing| Row::from(line_of(thing, view))));
    }
    if rows.is_empty() {
        rows.push(label(texts(view.shown_in).learn.none_found).loose());
    }
    Page(rows)
}

/// With a button that asks for it, where these words alone do it.
pub(super) fn line_of(thing: &'static Thing, view: &View) -> Phrase {
    let all = texts(view.shown_in);
    let texts = &all.learn;
    let says = match (thing.how, view.settings.talk_key()) {
        (How::Tried | How::Needs(_), _) => thing.quoted(&all.writing),
        (How::Mutes, TalkKey::Keys(theirs)) => theirs.shown(&all.keys.names),
        _ => thing.says.to_owned(),
    };
    let line = phrase(says, thing.does);
    match thing.how {
        How::Tried => line.tried(texts.try_it, move |own| own.wish(Wish::Ask(thing.says.into()))),
        How::Needs(first) => line.needing(first),
        How::Mutes | How::Pressed | How::Always => line,
    }
}

#[cfg(test)]
pub mod tests {
    use dardo_app::{Settings, Shortcut};
    use dardo_language::Written;

    use super::*;
    use crate::page::{Kind, Near, bare};
    use crate::testing::samples;

    pub fn in_language(language: Written) -> View {
        View {
            shown_in: Some(language),
            ..View::default()
        }
    }

    /// All that one can say, one kind after the other, or what they look for.
    pub fn page(view: &View, own: &Own) -> Page {
        let tiles = match body(view, own) {
            Body::Page(page) => return page,
            Body::Tiles(tiles) => tiles.tiles,
            Body::Long { .. } => panic!("all of it is on the screen"),
        };
        let rows = (0..tiles.len()).flat_map(|topic| {
            let own = Own {
                topic: Some(topic),
                ..Own::default()
            };
            let Body::Tiles(Tiles {
                open: Some((at, page)), ..
            }) = body(view, &own)
            else {
                panic!("{topic} opens");
            };
            assert_eq!(at, topic);
            page.0
        });
        Page(rows.collect())
    }

    pub fn lines(page: &Page) -> Vec<&Phrase> {
        let controls = page.0.iter().flat_map(|row| &row.controls);
        let lines = controls.filter_map(|control| match &control.kind {
            Kind::Phrase(line) => Some(line),
            _ => None,
        });
        lines.collect()
    }

    pub fn in_spanish() -> View {
        in_language(Written::of("es").unwrap())
    }

    fn found(search: &str, view: &View) -> Vec<String> {
        let own = Own {
            say: search.into(),
            ..Own::default()
        };
        let page = page(view, &own);
        let says = lines(&page).into_iter().map(|line| line.says.clone());
        says.collect()
    }

    #[test]
    fn all_that_one_can_say_is_there_by_its_kinds() {
        for language in Written::all() {
            let view = in_language(language);
            let Body::Tiles(all) = body(&view, &Own::default()) else {
                panic!("{language:?}: nobody looks for anything");
            };
            assert!(all.open.is_none(), "they have not chosen one");
            let groups = language.texts().learn.groups;
            let titles = groups.iter().map(|group| group.title);
            assert!(all.tiles.iter().map(|tile| &*tile.name).eq(titles), "{language:?}");
            let things = groups.iter().flat_map(|group| group.things);
            let things = things.filter(|thing| thing.holds != Some(true)).count();
            assert_eq!(lines(&page(&view, &Own::default())).len(), things);
        }
    }

    #[test]
    fn one_opens_and_there_is_a_way_back() {
        let view = in_spanish();
        let mut own = Own::default();
        let open = |own: &Own| match body(&view, own) {
            Body::Tiles(Tiles { open, press, .. }) => (open.map(|(at, _)| at), Some(press)),
            _ => (None, None),
        };
        assert!(back(&view, &own).is_none());
        open(&own).1.unwrap().run(3, &mut own);
        assert_eq!(open(&own).0, Some(3));
        let way_back = |own: &Own| back(&view, own).map(|back| Page::from([bare(back)]));
        own.say = "leche".into();
        assert!(way_back(&own).is_none(), "they look for something among all");
        own.say.clear();
        way_back(&own).unwrap().press("Volver", &mut own);
        assert_eq!(open(&own).0, None);
    }

    #[test]
    fn who_holds_the_keys_to_talk_reads_that_first() {
        let first = |view: &View| {
            let page = page(view, &Own::default());
            let line = lines(&page)[0];
            (line.says.clone(), line.does.clone())
        };
        let view = in_language(Written::ENGLISH);
        assert_eq!(first(&view).1, "Just talk: it listens from the start");
        let holds = |settings: &mut Settings| settings.hold_to_talk(true);
        let says = "Hold while you talk: it hears nothing else".to_owned();
        assert_eq!(
            first(&samples::with(view.clone(), holds)),
            ("Control twice".into(), says.clone())
        );
        let theirs = samples::with(view, |settings| {
            holds(settings);
            settings.talk = Some("control+option+m".parse().unwrap());
        });
        assert_eq!(first(&theirs), ("⌃⌥M".into(), says));
    }

    #[test]
    fn a_search_finds_words_in_either_language_and_without_their_accents() {
        let nothing: [&str; 0] = [];
        let (english, spanish) = (in_language(Written::ENGLISH), in_spanish());
        assert_eq!(found("PESTAÑA siguiente", &spanish), ["«Siguiente pestaña»"]);
        assert_eq!(found("pestana siguiente", &english), ["“Next tab”"]);
        assert_eq!(found("next tab", &spanish), ["«Siguiente pestaña»"]);
        assert_eq!(found("a trombone", &english), nothing);
        let own = Own {
            say: "a trombone".into(),
            ..Own::default()
        };
        let none = page(&spanish, &own);
        assert_eq!(none.words(), ["No hay nada con esas palabras"]);
    }

    #[test]
    fn what_can_be_tried_is_asked_for_in_these_words() {
        for language in Written::all() {
            let (page, texts) = (page(&in_language(language), &Own::default()), language.texts());
            let things = texts.learn.groups.iter().flat_map(|group| group.things);
            let mut tried = things.filter(|thing| thing.how == How::Tried);
            for line in lines(&page) {
                let Near::Button(title, press) = &line.near else {
                    continue;
                };
                assert_eq!(title, texts.learn.try_it);
                let mut own = Own::default();
                press.run((), &mut own);
                let wishes = own.wishes();
                let [Wish::Ask(words)] = &wishes[..] else {
                    panic!("{} asks for nothing", line.says);
                };
                let thing = tried.next().unwrap();
                assert_eq!(
                    (words.as_str(), &line.says),
                    (thing.says, &thing.quoted(&texts.writing))
                );
            }
            assert_eq!(tried.next(), None);
        }
    }

    #[test]
    fn who_has_chosen_keys_to_mute_it_reads_these() {
        let says = |view: &View| {
            let page = page(view, &Own::default());
            let first = lines(&page).into_iter().find(|line| line.says.contains("Control"));
            first.map(|line| line.says.clone())
        };
        let view = in_spanish();
        assert_eq!(says(&view).as_deref(), Some("Control dos veces"));
        let keys: Shortcut = "control+option+m".parse().unwrap();
        let theirs = samples::with(view, |settings| settings.talk = Some(keys));
        assert_eq!(says(&theirs), None);
        let page = page(&theirs, &Own::default());
        assert!(lines(&page).iter().any(|line| line.says == "⌃⌥M"));
    }
}
