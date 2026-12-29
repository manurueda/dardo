//! What somebody wants those who make this program to know, in the words in which they say it.

use dardo_instant::{Intent, Situation, recognize};

use crate::spoken::{LIVE, assert_for_the_model};

/// With the microphone open, and while they hold a key to talk.
fn tells(situation: &Situation, said: &str) -> Option<String> {
    match recognize(said, situation)? {
        Intent::Tell(words) => Some(words),
        other => panic!("{said}: {other:?}"),
    }
}

const ASKED: Situation = Situation {
    overheard: false,
    ..LIVE
};

#[test]
fn their_words_are_what_stands_behind_whom_it_is_for() {
    for (said, words) in [
        (
            "Diles a los de Dardo que la flecha es muy pequeña.",
            "La flecha es muy pequeña",
        ),
        (
            "Tell the makers of Dardo that the arrow is too small.",
            "The arrow is too small",
        ),
        (
            "Oye Dardo, diles a los de Dardo que a veces no me oye.",
            "A veces no me oye",
        ),
        (
            "¿Puedes decirles a los de Dardo que la lista se queda abierta?",
            "La lista se queda abierta",
        ),
        (
            "Can you tell the Dardo team that the list stays open?",
            "The list stays open",
        ),
        (
            "I'd like to tell the people who make Dardo that it is great",
            "It is great",
        ),
        ("Let the team behind Dardo know: it is great", "It is great"),
        ("Tell the makers of Dardo to make it bigger.", "Make it bigger"),
        ("Avisa a los de Dardo de que Ada no me oye.", "Ada no me oye"),
        ("Avisa de un fallo de Dardo: la lista se queda.", "La lista se queda"),
        ("Diles a los de Dardo una cosa: la lista se queda.", "La lista se queda"),
        // Two sentences, and what stands in quotation marks.
        (
            "Tell the makers of Dardo that it is slow. It was fast before.",
            "It is slow. It was fast before.",
        ),
        (
            "Diles a los de Dardo que el botón «Enviar» no se ve.",
            "El botón «Enviar» no se ve",
        ),
        ("Tell the makers of Dardo: \"The arrow is gone.\"", "The arrow is gone."),
        ("Diles a los de Dardo que gracias.", "Gracias"),
        ("Diles a los de Dardo que ¿por qué no me oye?", "¿por qué no me oye?"),
    ] {
        for situation in [LIVE, ASKED] {
            assert_eq!(tells(&situation, said).as_deref(), Some(words), "{said}");
        }
    }
}

#[test]
fn where_others_hear_it_they_call_dardo_by_its_name() {
    let ways = &[
        "Report a bug. The list stays when I close it.",
        "Avisa de un fallo: la lista se queda.",
        "Reporta un error, la lista se queda.",
    ];
    assert_for_the_model(LIVE, ways);
    for said in ways {
        assert!(tells(&ASKED, said).is_some(), "{said}");
        assert!(tells(&LIVE, &format!("Dardo, {said}")).is_some(), "{said}");
    }
}

#[test]
fn all_else_is_for_the_model() {
    let more = &[
        // To Dardo itself, to others, about others.
        "Tell Dardo that the arrow is too small.",
        "Dile a Dardo que pare.",
        "Diles a los de contabilidad que ya está.",
        "Tell the makers of the film that I liked it.",
        "Report a bug in the invoices to Ada.",
        "Report a bug, and close Safari.",
        "Report a problem to Ada: the list stays.",
        "Avisa de un fallo a Ana.",
        "Avisa de un fallo que hay en la factura.",
        "Esto no funciona.",
        "This does not work.",
        // A text to write, with somebody in it.
        "Escribe: diles a los de Dardo que gracias.",
        // Nobody knows yet what.
        "Tell the makers of Dardo.",
        "Diles a los de Dardo que",
        "Quiero decirles algo a los de Dardo.",
        "I want to tell the makers of Dardo something.",
        "Report a bug.",
        "Avisa de un fallo.",
    ];
    for situation in [LIVE, ASKED] {
        assert_for_the_model(situation, more);
    }
}

#[test]
fn where_nothing_can_be_sent_a_model_reads_it_as_before() {
    let nowhere = Situation { tells: false, ..LIVE };
    let said = "Diles a los de Dardo que la flecha es muy pequeña.";
    assert_for_the_model(nowhere, &[said, "Dardo, report a bug: the list stays."]);
}
