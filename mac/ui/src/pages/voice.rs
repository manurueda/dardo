//! How it hears them, and in which voice they hear it.

use dardo_app::{Modifier, Settings, TalkKey, View};
use dardo_language::window::Texts;
use dardo_language::{Texts as All, texts};
use dardo_stage::keys::{Cap, Keys};

use super::{aloud, apart};
use crate::own::Own;
use crate::page::{Listen, Page, Row, Scene, Sign, bare, choice, line, listens, sets, switch};

pub fn page(view: &View, own: &Own) -> Page {
    let settings = &view.settings;
    let all = texts(view.shown_in);
    let texts = &all.window;
    let mut hears = vec![microphone(settings, own, texts), numbers(settings, texts)];
    hears.extend(aloud::rows(view, own, texts));
    let mut rows = vec![when_it_listens(settings, all)];
    rows.extend(apart(hears));
    Page(rows)
}

/// In the words of the first window, that asks for the same.
fn when_it_listens(settings: &Settings, all: &All) -> Row {
    let texts = &all.first_steps;
    let keys = settings.talk.clone().map_or(TalkKey::ControlHeld, TalkKey::Keys);
    let always = Listen {
        scene: Scene::Home,
        does: [texts.hears_always.into(), String::new()],
        keys: None,
        heard: texts.hears_always.into(),
    };
    let held = Listen {
        scene: Scene::People,
        does: texts.hears_held.map(|part| part.trim().into()),
        keys: Some(in_signs(keys.keys(all))),
        heard: texts.hold_to_talk(&keys.words(all)),
    };
    let ways = vec![(false, always), (true, held)];
    let ways = listens(ways, &settings.holds_to_talk, sets(Settings::hold_to_talk));
    bare(ways.named(all.window.when_it_listens)).loose()
}

/// A key that has one is its sign alone: they stand in a line.
fn in_signs(keys: Keys) -> Keys {
    let sign = |cap: Cap| match cap.sign {
        Some(sign) => Cap {
            sign: None,
            name: sign.into(),
        },
        None => cap,
    };
    match keys {
        Keys::Twice(cap) => Keys::Twice(sign(cap)),
        Keys::Together(caps) => Keys::Together(caps.into_iter().map(sign).collect()),
    }
}

fn microphone(settings: &Settings, own: &Own, texts: &Texts) -> Row {
    let here = own
        .microphones
        .iter()
        .map(|one| (Some(one.id.clone()), one.name.clone()));
    let usual = (None, texts.system_default.to_owned());
    let mut options: Vec<_> = [usual].into_iter().chain(here).collect();
    if !options.iter().any(|(id, _)| *id == settings.microphone) {
        options.push((settings.microphone.clone(), texts.not_connected.to_owned()));
    }
    let choose = sets(|settings, id| settings.microphone = id);
    let choice = choice(options, &settings.microphone, choose);
    line(texts.microphone).signed(Sign::Microphone).with(choice)
}

/// Nobody has to teach it these.
fn numbers(settings: &Settings, texts: &Texts) -> Row {
    let are_heard = switch(settings.numbers, sets(|settings, on| settings.numbers = on));
    let row = line(texts.numbers).noted(texts.that_tab).signed(Sign::Tabs);
    row.with(are_heard)
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use dardo_voice::Input;

    use super::*;
    use crate::page::Kind;
    use crate::testing::samples::{holds, ready, with_keys};

    const WHEN: &str = "When it listens";
    const ALWAYS: &str = "Always listening";
    const HELD: &str = "Hold Control to talk";
    const MICROPHONE: &str = "Microphone";
    const NUMBERS: &str = "“One”, “two”, “three” …";
    const ALOUD: &str = "Speak out loud";

    fn with(settings: Settings) -> View {
        View {
            settings: Arc::new(settings),
            ..View::default()
        }
    }

    #[test]
    fn there_is_only_this() {
        let page = page(&ready(), &Own::default());
        assert!(page.has(WHEN));
        let words = [MICROPHONE, NUMBERS, "That tab of the terminal", ALOUD];
        assert_eq!(page.words(), words);
    }

    #[test]
    fn it_listens_all_the_time_or_while_they_hold_the_keys() {
        let muted = Settings {
            live: false,
            ..Settings::default()
        };
        for (before, way, live, holds_to_talk) in [
            (Settings::default(), HELD, false, true),
            (muted, HELD, false, true),
            (Settings::clone(&holds().settings), ALWAYS, true, false),
        ] {
            let (page, mut own) = (page(&with(before.clone()), &Own::default()), Own::default());
            let (ways, chosen) = page.options(WHEN);
            assert_eq!(ways, [ALWAYS, HELD]);
            assert_ne!(chosen, Some(way));
            page.choose(WHEN, way, &mut own);
            let expected = Settings {
                live,
                holds_to_talk,
                ..before.clone()
            };
            assert_eq!(own.changed(&before), expected);
        }
    }

    #[test]
    fn a_card_has_the_keys_that_they_hold() {
        let held = |view: &View| {
            let page = page(view, &Own::default());
            let Kind::Listens { ways, .. } = &page.0[0].controls[0].kind else {
                panic!("no cards");
            };
            let [always, held] = &ways[..] else {
                panic!("{ways:?}");
            };
            assert_eq!(
                (&always.keys, &always.does[..]),
                (&None, &[ALWAYS.into(), String::new()][..])
            );
            assert_eq!(held.does, ["Hold", "to talk"]);
            let Some(Keys::Together(caps)) = &held.keys else {
                panic!("{held:?}");
            };
            let caps: Vec<_> = caps.iter().map(|cap| (cap.sign, cap.name.clone())).collect();
            (held.heard.clone(), caps)
        };
        let of = |names: &[&str]| -> Vec<_> { names.iter().map(|name| (None, String::from(*name))).collect() };
        // Also while it hears them all the time: it says what they would hold.
        for view in [ready(), holds()] {
            assert_eq!(held(&view), (HELD.into(), of(&["⌃"])));
        }
        let own = held(&with_keys("control+shift+space"));
        assert_eq!(
            own,
            ("Hold Control, Shift and Space to talk".into(), of(&["⌃", "⇧", "space"]))
        );
    }

    #[test]
    fn a_control_changes_its_own_setting_and_no_other() {
        let mut own = Own {
            microphones: vec![Input {
                id: "2".into(),
                name: "AirPods".into(),
                is_shut: false,
            }],
            ..Own::default()
        };
        let usual = Settings::default();
        let shown = page(&ready(), &own);
        assert!(shown.is_on(NUMBERS), "until they do not");
        shown.turn(NUMBERS, !usual.numbers, &mut own);
        shown.choose(MICROPHONE, "AirPods", &mut own);
        let expected = Settings {
            numbers: !usual.numbers,
            microphone: Some("2".into()),
            ..usual.clone()
        };
        assert_eq!(own.changed(&usual), expected);
    }

    #[test]
    fn a_microphone_that_is_gone_stays_the_one() {
        let settings = Settings {
            microphone: Some("2".into()),
            ..Settings::default()
        };
        let page = page(&with(settings), &Own::default());
        assert_eq!(
            page.options(MICROPHONE),
            (
                vec!["System default", "One that is not connected"],
                Some("One that is not connected")
            )
        );
    }
}
