//! What somebody new is asked before all else: where they use Dardo. Whoever has people around holds a key to talk, and
//! sees here how that goes.

use dardo_app::{Modifier, View};
use dardo_language::Texts;
use dardo_stage::keys::{Cap, Keys};

use crate::own::Own;
use crate::page::{Control, Lesson, Page, Place, Scene, bare, button, lesson, places, primary, title};

/// The pages of the first window, one after the other.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum At {
    /// Where they use it.
    Where,
    /// How the key goes, if there are people around.
    Key,
    /// What it needs, and all that comes after that.
    Needs,
}

/// Whoever has agreed to something is not new here, and is never asked.
pub fn at(view: &View, own: &Own) -> At {
    match own.at {
        _ if view.settings.agreed.is_some() => At::Needs,
        Some(at) => at,
        None if view.settings.said_where => At::Needs,
        None => At::Where,
    }
}

/// To the question again. `false`: they are there, or were never asked.
pub fn back(view: &View, own: &mut Own) -> bool {
    let goes = view.settings.agreed.is_none() && at(view, own) != At::Where;
    if goes {
        own.at = Some(At::Where);
    }
    goes
}

/// On what comes after it, for as long as they can say something else.
pub fn way_back(view: &View, all: &Texts) -> Option<Control> {
    let is_new = view.settings.agreed.is_none();
    is_new.then(|| button(all.window.back, |own| own.at = Some(At::Where)))
}

pub fn question(all: &Texts) -> Page {
    let texts = &all.first_steps;
    let name = all.keys.names.control;
    let card = |scene, name: &str, does: [&str; 2], key, heard: &str| Place {
        scene,
        name: name.into(),
        does: does.map(|part| part.trim().into()),
        key,
        heard: format!("{name}, {heard}"),
    };
    let control = Cap {
        sign: None,
        name: Modifier::Control.sign().to_string(),
    };
    let around = Keys::Together(vec![control]);
    let cards = vec![
        card(
            Scene::Home,
            texts.at_home,
            [texts.hears_always, ""],
            None,
            texts.hears_always,
        ),
        card(
            Scene::People,
            texts.around_people,
            texts.hears_held,
            Some(around),
            &texts.hold_to_talk(name),
        ),
    ];
    let choose = |place: usize, own: &mut Own| {
        let around_people = place > 0;
        own.at = Some(if around_people { At::Key } else { At::Needs });
        own.change(move |settings| settings.use_it(around_people));
    };
    [
        title(texts.where_used).roomy(),
        bare(places(cards, choose).named(texts.where_used)).loose(),
    ]
    .into()
}

pub fn key(view: &View, all: &Texts) -> Page {
    let texts = &all.first_steps;
    let control = all.keys.names.control;
    let modifiers = [Modifier::Shift, Modifier::Control, Modifier::Option, Modifier::Command];
    let drawn = Lesson {
        caps: modifiers.map(|modifier| modifier.cap(all)),
        // Those of most keyboards, where this one has none of ours.
        letters: view
            .after_shift
            .unwrap_or(['z', 'x'])
            .map(|letter| letter.to_uppercase().collect()),
        says: opens_notes(all),
        opens: [texts.notes, texts.note_shopping, texts.note_call].map(String::from),
        steps: [texts.hold, texts.speak, texts.let_go].map(String::from),
    };
    [
        title(texts.hold_to_talk(control)).roomy(),
        bare(lesson(drawn).named(texts.how_to_hold(control))).loose(),
        bare(primary(texts.go_on, |own| own.at = Some(At::Needs)))
            .loose()
            .close(),
    ]
    .into()
}

/// What one says to go to an app is the first of its kind, and there it is Notes.
fn opens_notes(all: &Texts) -> String {
    let apps = all.learn.groups.iter().find(|group| group.name == "apps");
    let first = apps.and_then(|apps| apps.things.first());
    first.map_or_else(String::new, |thing| thing.quoted(&all.writing))
}

#[cfg(test)]
mod tests {
    use dardo_language::{ENGLISH, Written};

    use super::*;
    use crate::page::Kind;
    use crate::pages::first_steps::page;
    use crate::testing::samples::{installed, new_here, with};

    const WHERE: &str = "Where are you using Dardo?";
    const HOME: &str = "At home";
    const PEOPLE: &str = "Around people";
    const NEEDS: &str = "Tell your Mac what to do";

    /// What the app says once it has done what they wanted.
    fn after(view: View, own: &mut Own) -> View {
        let settings = own.changed(&view.settings).into();
        View { settings, ..view }
    }

    #[track_caller]
    fn begins(view: &View, own: &Own, title: &str) {
        assert_eq!(page(view, own).words()[0], title);
    }

    #[test]
    fn at_home_it_goes_on_to_what_it_needs() {
        let (view, mut own) = (new_here(), Own::default());
        let first = page(&view, &own);
        assert_eq!(
            (first.words(), first.options(WHERE)),
            (vec![WHERE], (vec![HOME, PEOPLE], None))
        );
        first.choose(WHERE, HOME, &mut own);
        begins(&view, &own, NEEDS);
        let view = after(view, &mut own);
        assert!(view.settings.said_where && view.settings.live && !view.settings.holds_to_talk);
        begins(&view, &own, NEEDS);
        // And when the app starts anew before they agree.
        begins(&view, &Own::default(), NEEDS);
    }

    #[test]
    fn around_people_it_shows_the_key_first() {
        let (view, mut own) = (new_here(), Own::default());
        page(&view, &own).choose(WHERE, PEOPLE, &mut own);
        begins(&view, &own, "Hold Control to talk");
        let view = after(view, &mut own);
        assert!(view.settings.said_where && view.settings.holds_to_talk && !view.settings.live);
        begins(&view, &own, "Hold Control to talk");
        page(&view, &own).press("Continue", &mut own);
        begins(&view, &own, NEEDS);
        let sent = page(&view, &own).words()[1].to_owned();
        assert!(
            sent.starts_with("Dardo listens only while you hold Control. It sends"),
            "{sent}"
        );
    }

    #[test]
    fn one_can_go_back_to_the_question_from_both() {
        let (view, mut own) = (new_here(), Own::default());
        assert!(!back(&view, &mut own), "they are there");
        for (name, goes) in [(PEOPLE, At::Key), (HOME, At::Needs)] {
            page(&view, &own).choose(WHERE, name, &mut own);
            assert_eq!(at(&view, &own), goes);
            assert!(back(&view, &mut own));
            begins(&view, &own, WHERE);
        }
        let (view, mut own) = (installed(), Own::default());
        page(&view, &own).press("Back", &mut own);
        begins(&view, &own, WHERE);
    }

    #[test]
    fn whoever_has_agreed_is_never_asked() {
        let agreed = Some(["Anthropic".to_owned()].into());
        // They had it before anybody was asked, and somebody new would get something.
        let view = with(new_here(), |settings| settings.agreed = agreed);
        let mut own = Own::default();
        for went in [None, Some(At::Where), Some(At::Key)] {
            own.at = went;
            begins(&view, &own, NEEDS);
            assert!(!page(&view, &own).has("Back") && !back(&view, &mut own));
        }
    }

    #[test]
    fn each_of_them_is_heard_whole() {
        let Kind::Places { places, .. } = &question(ENGLISH).0[1].controls[0].kind else {
            panic!("there are two cards");
        };
        let heard: Vec<_> = places.iter().map(|place| &*place.heard).collect();
        assert_eq!(
            heard,
            ["At home, Always listening", "Around people, Hold Control to talk"]
        );
        assert_eq!(places[1].does, ["Hold", "to talk"]);
        assert_eq!(
            key(&View::default(), ENGLISH).0[1].controls[0].name,
            "Hold Control, speak, let go"
        );
    }

    #[test]
    fn what_they_say_opens_the_window_that_comes() {
        let english = ["shift", "control", "option", "command"];
        let spanish = ["mayúsculas", "control", "opción", "comando"];
        for (code, says, opens, caps) in [
            ("en", "“Open Notes”", "Notes", english),
            ("es", "«Abre Notas»", "Notas", spanish),
        ] {
            let page = key(&View::default(), Written::of(code).unwrap().texts());
            let Kind::Lesson(lesson) = &page.0[1].controls[0].kind else {
                panic!("there is a drawing");
            };
            assert_eq!((&*lesson.says, &*lesson.opens[0]), (says, opens));
            assert_eq!(lesson.caps.each_ref().map(|cap| &*cap.name), caps);
        }
    }

    #[test]
    fn the_keys_after_shift_are_those_of_this_mac() {
        let letters = |after_shift: Option<[char; 2]>| {
            let view = View {
                after_shift,
                ..View::default()
            };
            let Kind::Lesson(lesson) = &key(&view, ENGLISH).0[1].controls[0].kind else {
                panic!("there is a drawing");
            };
            lesson.letters.clone()
        };
        assert_eq!(letters(Some(['y', 'x'])), ["Y", "X"]);
        assert_eq!(letters(Some(['j', 'ö'])), ["J", "Ö"]);
        assert_eq!(letters(None), ["Z", "X"]);
    }
}
