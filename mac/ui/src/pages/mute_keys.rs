//! The keys that mute it and unmute it, or that they hold to talk: which they are, and
//! others in their place.

use dardo_app::{Settings, TalkKey};
use dardo_language::keys::Texts;

use crate::own::Own;
use crate::page::{Control, Item, Row, ToPress, button, choice, line, primary};

/// To choose them. While they press others they can go back.
pub fn keys(settings: &Settings, own: &Own, all: &dardo_language::Texts) -> Control {
    let texts = &all.keys;
    if own.is_recording {
        return button(texts.cancel, |own| own.record(false));
    }
    let now = settings.talk_key();
    let mut keys = vec![settings.usual_key(), now.clone()];
    keys.dedup();
    let keys = keys
        .into_iter()
        .map(|key| (Some(key.clone()), to_press(&key, own, all)));
    let others = (None, texts.others.to_owned().into());
    let keys = choice(keys.chain([others]).collect(), &Some(now), |key, own| match key {
        Some(TalkKey::ControlTwice | TalkKey::ControlHeld) => own.change(|settings| settings.talk = None),
        Some(TalkKey::Keys(keys)) => own.change(|settings| settings.talk = Some(keys)),
        None => own.record(true),
    });
    keys.named(match settings.holds_to_talk {
        true => texts.holds,
        false => texts.mutes,
    })
}

/// That something else has them, with the button for others. Or why the last ones
/// that they pressed cannot be them. The rest of it is under the pointer.
pub fn trouble(settings: &Settings, own: &Own, texts: &Texts) -> Option<Row> {
    if own.is_recording {
        let why = own.refusal.as_ref()?;
        return Some(line(why.in_a_line(texts)).hinted(why.words(texts)));
    }
    let why = own.keyboard.trouble(&settings.talk_key(), texts)?;
    let others = primary(texts.others, |own| own.record(true));
    Some(line(texts.not_free).with(others).hinted(why))
}

/// What the keys do. Nobody would guess that one can also hold those that mute it.
/// Nothing when they do not do that now.
pub fn how(settings: &Settings, own: &Own, texts: &Texts) -> String {
    let now = settings.talk_key();
    if own.is_recording || own.keyboard.trouble(&now, texts).is_some() {
        return String::new();
    }
    if settings.holds_to_talk {
        return now.how_to_hold(texts);
    }
    match now {
        TalkKey::ControlTwice | TalkKey::ControlHeld => texts.how_with_control.into(),
        TalkKey::Keys(keys) => texts.how(&keys.shown(&texts.names)),
    }
}

fn to_press(key: &TalkKey, own: &Own, all: &dardo_language::Texts) -> Item {
    let texts = &all.keys;
    Item {
        words: key.words(all),
        keys: Some(ToPress {
            keys: key.keys(all),
            how: texts.press,
            short: key.shown(texts),
            has_light: *key == TalkKey::ControlTwice && own.keyboard.trouble(key, texts).is_none(),
        }),
        ..Item::default()
    }
}

#[cfg(test)]
mod tests {
    use dardo_app::{Modifier, Shortcut};
    use dardo_language::{Written, texts};
    use dardo_stage::keys::{Cap, Keys};

    use super::*;
    use crate::page::{Page, bare};
    use crate::testing::samples::with_keys;

    const MUTE: &str = "Mute and unmute";
    const OTHERS: &str = "Other keys…";

    fn shown(settings: &Settings, own: &Own) -> Page {
        Page::from([bare(keys(settings, own, texts(None)))])
    }

    fn trouble(settings: &Settings, own: &Own) -> Option<String> {
        super::trouble(settings, own, &texts(None).keys).map(|row| row.words)
    }

    fn how(settings: &Settings, own: &Own) -> String {
        super::how(settings, own, &texts(None).keys)
    }

    fn usual(own: &Own) -> Page {
        shown(&Settings::default(), own)
    }

    fn shortcut(text: &str) -> Shortcut {
        text.parse().unwrap()
    }

    fn cap(sign: Option<char>, name: &str) -> Cap {
        Cap {
            sign,
            name: name.into(),
        }
    }

    #[test]
    fn the_next_keys_they_press_are_the_ones_to_talk() {
        let mut own = Own::default();
        assert_eq!(
            usual(&own).options(MUTE),
            (vec!["Control twice", OTHERS], Some("Control twice"))
        );
        usual(&own).choose(MUTE, OTHERS, &mut own);
        own.pressed(shortcut("option+cmd+k"), &Settings::default());
        let settings = own.changed(&Settings::default());
        assert_eq!(settings.talk, Some(shortcut("option+cmd+k")));
        // Nobody asked for these.
        own.pressed(shortcut("option+cmd+j"), &Settings::default());
        assert!(own.todo.is_empty());

        let page = shown(&settings, &own);
        let theirs = "Option, Command and K";
        assert_eq!(
            page.options(MUTE),
            (vec!["Control twice", theirs, OTHERS], Some(theirs))
        );
        assert!(how(&settings, &own).starts_with("Press ⌥⌘K to mute"));
        page.choose(MUTE, theirs, &mut own);
        assert_eq!(own.changed(&settings).talk, settings.talk);
        page.choose(MUTE, "Control twice", &mut own);
        assert_eq!(own.changed(&settings).talk, None);
    }

    #[test]
    fn they_look_as_on_the_keyboard() {
        let how = texts(None).keys.press;
        let twice = |has_light| ToPress {
            keys: Keys::Twice(cap(Some('⌃'), "control")),
            how,
            short: "Control twice".into(),
            has_light,
        };
        let mut own = Own::default();
        assert_eq!(usual(&own).keys(MUTE), [Some(&twice(true)), None]);
        let theirs = ToPress {
            keys: Keys::Together(vec![cap(Some('⌥'), "option"), cap(None, "space")]),
            how,
            short: "⌥Space".into(),
            has_light: false,
        };
        own.keyboard.dictates = true;
        let page = shown(&with_keys("option+space").settings, &own);
        assert_eq!(page.keys(MUTE), [Some(&twice(false)), Some(&theirs), None]);
    }

    #[test]
    fn they_are_called_as_the_keyboard_of_who_reads_it_calls_them() {
        let all = texts(Written::of("es"));
        let spanish = &all.keys;
        let settings = with_keys("shift+cmd+space").settings;
        let mut own = Own::default();
        let page = |own: &Own| Page::from([bare(keys(&settings, own, all))]);
        let (twice, theirs) = ("Control dos veces", "Mayúsculas, Comando y Espacio");
        assert_eq!(
            page(&own).options("Silenciar y volver a oír"),
            (vec![twice, theirs, "Otras teclas…"], Some(theirs))
        );
        let how = super::how(&settings, &own, spanish);
        assert!(how.starts_with("Pulsa ⇧⌘Espacio para"), "{how}");
        // What was wrong with the last ones is not said in the language of then.
        own.record(true);
        own.pressed(shortcut("cmd+space"), &settings);
        let says = [&texts(None).keys, spanish].map(|texts| super::trouble(&settings, &own, texts).unwrap().words);
        assert_eq!(says, ["macOS uses ⌘Space", "macOS usa ⌘Espacio"]);

        assert!(page(&own).has("Cancelar"));
    }

    #[test]
    fn esc_or_cancel_leaves_them_as_they_were() {
        let mut own = Own::default();
        usual(&own).choose(MUTE, OTHERS, &mut own);
        own.pressed(shortcut("escape"), &Settings::default());
        assert!(usual(&own).has(MUTE));
        usual(&own).choose(MUTE, OTHERS, &mut own);
        assert!(!usual(&own).has(MUTE));
        usual(&own).press("Cancel", &mut own);
        assert!(usual(&own).has(MUTE));
        assert!(own.todo.is_empty());
    }

    #[test]
    fn keys_they_cannot_have_are_refused_and_it_waits_for_others() {
        let usual = Settings::default();
        let mut own = Own::default();
        shown(&usual, &own).choose(MUTE, OTHERS, &mut own);
        assert_eq!(trouble(&usual, &own), None);
        for (refused, why) in [
            ("cmd+space", "macOS uses ⌘Space"),
            ("shift+cmd+space", "Dardo uses ⇧⌘Space already"),
        ] {
            own.pressed(shortcut(refused), &usual);
            let says = trouble(&usual, &own).unwrap();
            assert!(says == why && own.is_recording, "{says}");
        }
        own.pressed(shortcut("option+cmd+k"), &usual);
        assert_eq!(own.changed(&usual).talk, Some(shortcut("option+cmd+k")));
        assert_eq!(trouble(&usual, &own), None);
    }

    #[test]
    fn modifiers_that_they_press_and_let_go_are_the_ones_too() {
        let usual = Settings::default();
        let mut own = Own::default();
        shown(&usual, &own).choose(MUTE, OTHERS, &mut own);
        let all = [Modifier::Option, Modifier::Shift, Modifier::Command];
        for down in [&all[2..], &all[1..], &all, &all[..2], &all[..1]] {
            own.hold(down.iter().copied().collect());
            assert!(own.is_recording && own.todo.is_empty(), "another key may still come");
        }
        own.let_go(&usual);
        let settings = own.changed(&usual);
        assert_eq!(settings.talk, Some(shortcut("option+shift+cmd")));

        assert_eq!(trouble(&settings, &own), None);
        assert!(how(&settings, &own).starts_with("Press ⌥⇧⌘ to mute, and once more"));
        let (page, theirs) = (shown(&settings, &own), "Option, Shift and Command");
        assert_eq!(page.options(MUTE).1, Some(theirs));
        let caps = [
            cap(Some('⌥'), "option"),
            cap(Some('⇧'), "shift"),
            cap(Some('⌘'), "command"),
        ];
        let theirs = ToPress {
            keys: Keys::Together(caps.into()),
            how: texts(None).keys.press,
            short: "⌥⇧⌘".into(),
            has_light: false,
        };
        assert_eq!(page.keys(MUTE)[1], Some(&theirs));
    }

    #[test]
    fn one_modifier_alone_is_told_to_come_with_another_key() {
        let usual = Settings::default();
        let mut own = Own::default();
        shown(&usual, &own).choose(MUTE, OTHERS, &mut own);
        let down = |modifiers: &[Modifier]| modifiers.iter().copied().collect();
        // The fn key is none of ours.
        for one in [&[Modifier::Command][..], &[]] {
            own.refusal = None;
            own.hold(down(one));
            own.hold(down(one));
            assert_eq!(trouble(&usual, &own), None, "the other key may still come");
            own.let_go(&usual);
            let why = trouble(&usual, &own).unwrap();
            assert!(
                why.starts_with("Press another key with them") && own.is_recording,
                "{why}"
            );
        }

        // The last of them goes up after the other key.
        own.hold(down(&[Modifier::Command]));
        own.pressed(shortcut("cmd+space"), &usual);
        own.hold(down(&[Modifier::Option, Modifier::Command]));
        own.let_go(&usual);
        assert_eq!(trouble(&usual, &own).as_deref(), Some("macOS uses ⌘Space"));

        own.hold(down(&[Modifier::Option, Modifier::Command]));
        own.pressed(shortcut("option+cmd+k"), &usual);
        own.let_go(&usual);
        assert_eq!(own.changed(&usual).talk, Some(shortcut("option+cmd+k")));
        assert_eq!(trouble(&usual, &own), None);
    }

    #[test]
    fn who_holds_them_to_talk_chooses_them_here_too() {
        let (mut settings, mut own) = (Settings::default(), Own::default());
        settings.hold_to_talk(true);
        let page = shown(&settings, &own);
        assert!(!page.has(MUTE));
        assert_eq!(page.options("Hold to talk"), (vec!["Control", OTHERS], Some("Control")));
        let once = ToPress {
            keys: Keys::Together(vec![cap(Some('⌃'), "control")]),
            how: texts(None).keys.press,
            short: "Control".into(),
            has_light: false,
        };
        assert_eq!(page.keys("Hold to talk"), [Some(&once), None]);
        own.keyboard.dictates = true;
        assert_eq!(trouble(&settings, &own), None, "macOS does that with Control twice");
        assert_eq!(how(&settings, &own), "Hold Control to talk.");
        page.choose("Hold to talk", OTHERS, &mut own);
        assert_eq!(how(&settings, &own), "");
        own.pressed(shortcut("option+cmd+k"), &settings);
        let settings = own.changed(&settings);
        assert!(settings.holds_to_talk, "that stays as they want it");
        assert_eq!(how(&settings, &own), "Hold ⌥⌘K to talk.");
        let page = shown(&settings, &own);
        page.choose("Hold to talk", "Control", &mut own);
        assert_eq!(own.changed(&settings).talk, None);
        own.keyboard.taken = vec![shortcut("option+cmd+k")];
        assert_eq!(how(&settings, &own), "", "nobody would hear them");
    }

    #[test]
    fn it_says_when_somebody_else_has_them() {
        let (usual, mut own) = (Settings::default(), Own::default());
        assert_eq!(trouble(&usual, &own), None);
        assert!(how(&usual, &own).starts_with("Press Control twice to mute, and twice again"));
        own.keyboard.dictates = true;
        let says = super::trouble(&usual, &own, &texts(None).keys).unwrap();
        assert_eq!(says.words, "These keys are taken");
        assert!(says.tip.starts_with("macOS starts its own dictation"), "{}", says.tip);
        assert_eq!(how(&usual, &own), "");
        Page::from([says]).press(OTHERS, &mut own);
        assert!(own.is_recording);
        own.record(false);
        own.keyboard.taken = vec![shortcut("option+cmd+k")];
        let theirs = with_keys("option+cmd+k").settings;
        let says = super::trouble(&theirs, &own, &texts(None).keys).unwrap();
        assert_eq!(says.tip, "Another app uses ⌥⌘K. Pick other keys.");
    }
}
