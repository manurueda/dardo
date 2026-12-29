//! What one can say to it, and what comes of it: a tile for each kind of that, and all of the
//! one that they open.

use dardo_app::{TalkKey, View, Wish};
use dardo_language::learn::{Group, How, Thing};
use dardo_language::texts;
use dardo_text::text::capital;
use dardo_text::unicode::lower_without_marks;

use super::seen::still;
use crate::own::Own;
use crate::page::{
    self, Control, Do, First, Front, Page, Phrase, Plate, Row, Sign, Tile, Tiles, Under, bare, button, label, phrase,
};
use crate::shown::Body;

/// What they look for, or the kinds: the field for that is beside the title.
pub fn body(view: &View, own: &Own) -> Body {
    if looks_for_something(own) {
        return Body::Plate(Plate {
            page: found(view, own),
            of: own.say.trim().to_owned(),
        });
    }
    let kinds = kinds(view, "");
    let tile = |(group, things): &(&'static Group, Vec<&'static Thing>)| Tile {
        front: Front::Sign(sign(group.name)),
        name: group.title.to_owned(),
        under: things.first().map_or(Under::Said(String::new()), |thing| {
            let says = said(thing, view);
            match still(thing, view) {
                Some(still) => Under::Seen(says, still),
                None => Under::Said(says),
            }
        }),
    };
    let all_of = |place: usize| Some((place, all(&kinds.get(place)?.1, view, own)));
    Body::Tiles(Tiles {
        name: texts(view.shown_in).window.say,
        tiles: kinds.iter().map(tile).collect(),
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
fn kinds(view: &View, search: &str) -> Vec<(&'static Group, Vec<&'static Thing>)> {
    let texts = &texts(view.shown_in).learn;
    texts.found(search, view.settings.holds_to_talk, lower_without_marks)
}

/// By the names in `texts/en.toml`.
fn sign(group: &str) -> Sign {
    match group {
        "talk" => Sign::Voice,
        "apps" => Sign::Tabs,
        "messages" => Sign::Send,
        "write" => Sign::Pencil,
        "read" => Sign::Find,
        "mac" => Sign::Mac,
        "files" => Sign::Folder,
        "list" => Sign::List,
        "remember" => Sign::Bookmark,
        "payments" => Sign::Pay,
        "long" => Sign::Route,
        "claude" => Sign::Terminal,
        _ => Sign::Arrow,
    }
}

/// First what one can say, the first of it in large words and with its picture, and then what is
/// so by itself.
fn all(things: &[&'static Thing], view: &View, own: &Own) -> Page {
    let texts = &texts(view.shown_in).learn;
    let (facts, said): (Vec<&'static Thing>, Vec<&'static Thing>) =
        things.iter().partition(|thing| thing.how == How::Always);
    let line = |(place, thing): (usize, &&'static Thing)| {
        let line = line_of(thing, view, own);
        if place > 0 {
            return Row::from(line);
        }
        Row::from(Phrase {
            is_large: true,
            told: capital(&texts.told("", thing)),
            ..line
        })
    };
    let seen = said.first().and_then(|thing| still(thing, view));
    let mut rows: Vec<Row> = seen.map(|still| bare(page::still(still)).loose()).into_iter().collect();
    rows.extend(said.iter().enumerate().map(line));
    if !facts.is_empty() {
        rows.push(label(texts.facts).loose().under());
        rows.extend(facts.iter().map(|thing| Row::from(phrase("", thing.does))));
    }
    Page(rows)
}

/// Whatever has the words that they look for, each with the sign of its kind.
fn found(view: &View, own: &Own) -> Page {
    let line = |group: &Group, thing| line_of(thing, view, own).after(First::Sign(sign(group.name), group.title));
    let lines = kinds(view, &own.say).into_iter().flat_map(|(group, things)| {
        let lines = things.into_iter().map(move |thing| Row::from(line(group, thing)));
        lines.collect::<Vec<_>>()
    });
    let mut rows: Vec<Row> = lines.collect();
    if rows.is_empty() {
        rows.push(label(texts(view.shown_in).learn.none_found).loose());
    }
    Page(rows)
}

/// As one says it, or presses it.
fn said(thing: &Thing, view: &View) -> String {
    let all = texts(view.shown_in);
    match (thing.how, view.settings.talk_key()) {
        (How::Tried | How::Said, _) => thing.quoted(&all.writing),
        (How::Mutes, TalkKey::Keys(theirs)) => theirs.shown(&all.keys.names),
        _ => thing.says.to_owned(),
    }
}

/// With a button that asks for it, where these words alone do it.
pub(super) fn line_of(thing: &'static Thing, view: &View, own: &Own) -> Phrase {
    let all = texts(view.shown_in);
    let says = said(thing, view);
    let told = all.learn.told(&says, thing);
    let line = phrase(says, told).after(match own.tried.contains(thing.says) {
        true => First::Tick(all.spoken.marked_done),
        false => First::Ring,
    });
    match thing.how {
        How::Tried => line.tried(all.learn.try_it, move |own| {
            own.tried.insert(thing.says);
            own.wish(Wish::Ask(thing.says.into()));
        }),
        How::Said | How::Mutes | How::Pressed | How::Always => line,
    }
}

#[cfg(test)]
pub mod tests {
    use dardo_app::{Settings, Shortcut};
    use dardo_language::Written;

    use super::*;
    use crate::page::{Kind, bare};
    use crate::testing::samples;

    pub fn in_language(language: Written) -> View {
        View {
            shown_in: Some(language),
            ..View::default()
        }
    }

    fn open(topic: usize) -> Own {
        Own {
            topic: Some(topic),
            ..Own::default()
        }
    }

    /// All that one can say, one kind after the other, or what they look for.
    fn page(view: &View, own: &Own) -> Page {
        let tiles = match body(view, own) {
            Body::Plate(plate) => return plate.page,
            Body::Tiles(tiles) => tiles.tiles,
            Body::Page(_) | Body::Long { .. } | Body::Cards(_) => panic!("all of it is on the screen"),
        };
        let rows = (0..tiles.len()).flat_map(|topic| {
            let own = Own {
                tried: own.tried.clone(),
                ..open(topic)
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
    fn each_kind_has_a_sign_of_its_own() {
        let groups = Written::ENGLISH.texts().learn.groups;
        let signs = groups.iter().map(|group| format!("{:?}", sign(group.name)));
        let signs: std::collections::BTreeSet<_> = signs.collect();
        assert_eq!(signs.len(), groups.len(), "{signs:?}");
    }

    #[test]
    fn the_first_of_a_kind_is_large_and_what_is_so_by_itself_comes_last() {
        let Body::Tiles(Tiles {
            open: Some((_, page)), ..
        }) = body(&in_language(Written::ENGLISH), &open(9))
        else {
            panic!("it opens");
        };
        let all = lines(&page);
        let (first, rest) = all.split_first().unwrap();
        assert!(first.is_large && !rest.iter().any(|line| line.is_large));
        assert_eq!(first.says, "“Buy the coffee”");
        assert_eq!(
            first.told,
            "On the page of a shop: tells you how much and to whom, and waits"
        );
        assert_eq!(
            rest[2].told,
            "“Cancel” when it asks whether to pay: pays nothing, and stops there"
        );
        let facts = rest.iter().skip_while(|line| line.first == First::Ring);
        assert!(facts.clone().count() > 3);
        for fact in facts {
            assert!(fact.first == First::Nothing && fact.says.is_empty() && fact.is_only_read());
        }
        let picture = |row: &Row| {
            matches!(
                row.controls[..],
                [Control {
                    kind: Kind::Still(_),
                    ..
                }]
            )
        };
        assert!(
            picture(&page.0[0]) && !page.0[1..].iter().any(picture),
            "over all of it"
        );
        let name = page.0.iter().position(|row| row.words == "Good to know");
        assert_eq!(name, Some(5), "over those");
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
    fn who_holds_the_keys_to_talk_reads_that() {
        let keys = |view: &View| {
            let page = page(view, &Own::default());
            let keys = lines(&page)
                .into_iter()
                .find(|line| line.told.contains("microphone") || line.told.contains("hold"));
            keys.map(|line| (line.says.clone(), line.told.clone())).unwrap()
        };
        let view = in_language(Written::ENGLISH);
        let holds = |settings: &mut Settings| settings.hold_to_talk(true);
        let told = "Control twice and hold while you talk: it hears nothing else";
        assert_eq!(
            keys(&samples::with(view.clone(), holds)),
            ("Control twice".into(), told.into())
        );
        let theirs = samples::with(view, |settings| {
            holds(settings);
            settings.talk = Some("control+option+m".parse().unwrap());
        });
        assert_eq!(keys(&theirs), ("⌃⌥M".into(), told.replace("Control twice", "⌃⌥M")));
    }

    #[test]
    fn a_search_finds_words_in_either_language_and_without_their_accents() {
        let nothing: [&str; 0] = [];
        let (english, spanish) = (in_language(Written::ENGLISH), in_spanish());
        let of_spanish = ["«Siguiente pestaña»", "«Ve a la siguiente»"];
        assert_eq!(found("PESTAÑA siguiente", &spanish), of_spanish);
        assert_eq!(found("next tab", &spanish), of_spanish);
        assert_eq!(
            found("pestana siguiente", &english),
            ["“Next tab”", "“Go to the next one”"]
        );
        assert_eq!(found("a trombone", &english), nothing);
        let own = Own {
            say: "a trombone".into(),
            ..Own::default()
        };
        let none = page(&spanish, &own);
        assert_eq!(none.words(), ["No hay nada con esas palabras"]);
    }

    #[test]
    fn what_is_found_has_the_sign_of_its_kind() {
        let own = Own {
            say: "milk".into(),
            ..Own::default()
        };
        let page = page(&in_language(Written::ENGLISH), &own);
        let signs: Vec<_> = lines(&page).into_iter().map(|line| line.first.clone()).collect();
        let list = First::Sign(Sign::List, "Your list");
        assert_eq!(signs, [list.clone(), list, First::Sign(Sign::Route, "Long jobs")]);
    }

    #[test]
    fn what_can_be_tried_is_asked_for_in_these_words() {
        for language in Written::all() {
            let (page, texts) = (page(&in_language(language), &Own::default()), language.texts());
            let things = texts.learn.groups.iter().flat_map(|group| group.things);
            let mut tried = things.filter(|thing| thing.how == How::Tried);
            for line in lines(&page) {
                let Some((title, press)) = &line.tries else {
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

    /// Wherever it stands: one sees what one has not tried yet.
    #[test]
    fn what_they_have_tried_has_a_tick() {
        let view = in_language(Written::ENGLISH);
        let mut own = Own::default();
        let ticked = |own: &Own| {
            let page = page(&view, own);
            let ticked = lines(&page)
                .into_iter()
                .filter(|line| line.first == First::Tick("Done"));
            ticked.map(|line| line.says.clone()).collect::<Vec<_>>()
        };
        assert!(ticked(&own).is_empty());
        let first = page(&view, &own);
        let (_, press) = lines(&first).into_iter().find_map(|line| line.tries.clone()).unwrap();
        press.run((), &mut own);
        assert_eq!(ticked(&own), ["“Open Notes”"]);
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
