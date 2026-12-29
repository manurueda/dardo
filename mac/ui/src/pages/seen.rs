//! What there is to see on the screen of something that one can say, for a picture of that.

use dardo_app::{View, asks, pay_words, stops};
use dardo_language::learn::{Seen, Thing};
use dardo_language::texts;
use dardo_protocol::Payment;
use dardo_stage::{Act, Still, WhatsNew};
use dardo_text::tongue::Tongue;

/// So many parts of a long job are done.
const DONE: usize = 2;

pub fn still(thing: &Thing, view: &View) -> Option<Still> {
    let all = texts(view.shown_in);
    // Who reads the window in this language says it in this one.
    let speaks = view.shown_in.map(|shown| Tongue::chosen(shown.code(), &[]));
    let tongue = speaks.unwrap_or(Tongue::ENGLISH);
    let parts = |text: &str| text.split(" / ").map(str::to_owned).collect::<Vec<_>>();
    let act = match thing.seen? {
        Seen::Hears(words) => Act::Hears(words.into()),
        Seen::Answers(words) => Act::Says(words.into()),
        Seen::Types(words) => Act::Types(words.into()),
        Seen::Announces(about) => Act::Announces(about.into(), stops(tongue, true)),
        Seen::Asks(about) => Act::Asks(asks(tongue, all.asks.asked(about))),
        Seen::Pays(what) => {
            let mut parts = parts(what).into_iter();
            let payment = Payment {
                amount: parts.next(),
                to: parts.next(),
                what: parts.next(),
            };
            Act::Pays(payment, pay_words(tongue))
        }
        Seen::ToDo(what) => Act::HasToDo(parts(what)),
        Seen::Steps(what) => Act::Lists(parts(what), DONE),
        Seen::Done => Act::Done,
        Seen::News => {
            let new = &all.whats_new;
            let tries = [new.remember, new.press_in_a_menu, new.steps_of_a_note];
            Act::Brings(WhatsNew {
                title: new.title.into(),
                tries: tries.map(|new| (new.to_owned(), false)).into(),
                talk: None,
            })
        }
    };
    Some(Still {
        act,
        shown_in: view.shown_in,
    })
}

#[cfg(test)]
mod tests {
    use dardo_language::Written;

    use super::super::say::tests::in_language;
    use super::*;

    fn shown(language: Written) -> Vec<(&'static str, Option<Act>)> {
        let groups = language.texts().learn.groups.iter();
        let first = groups.map(|group| (group.name, still(&group.things[0], &in_language(language))));
        first
            .map(|(name, still)| (name, still.map(|still| still.act)))
            .collect()
    }

    #[test]
    fn the_first_thing_of_every_kind_has_its_picture() {
        for language in Written::all() {
            for (name, act) in shown(language) {
                assert!(act.is_some(), "{language:?}: {name}");
            }
        }
    }

    #[test]
    fn a_picture_shows_what_comes_of_it() {
        let all = shown(Written::of("es").unwrap());
        let of = |name: &str| {
            all.iter()
                .find(|(other, _)| *other == name)
                .and_then(|(_, act)| act.clone())
        };
        assert_eq!(of("talk"), Some(Act::Hears("Para".into())));
        assert_eq!(of("apps"), Some(Act::Done));
        assert!(matches!(of("list"), Some(Act::HasToDo(all)) if all.len() == 3));
        assert!(matches!(of("long"), Some(Act::Lists(steps, DONE)) if steps.len() == 4));
        let Some(Act::Pays(Payment { amount, to, what: None }, words)) = of("payments") else {
            panic!("the card of a payment");
        };
        assert_eq!((amount.as_deref(), to.as_deref()), (Some("14,90 €"), Some("Café Nora")));
        assert_eq!(words.yes, "sí, confirma el pago");
        assert!(matches!(of("dardo"), Some(Act::Brings(new)) if new.title == "Novedades"));
    }
}
