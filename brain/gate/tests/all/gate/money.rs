//! What pays nothing, whatever it speaks of, and what asks for their yes to money all the same.

use super::*;

const LOOKED: [Looked; 3] = [Looked::Never, Looked::Before, Looked::Last];

fn of(app: &str, role: &str, name: &str) -> Arc<Element> {
    Arc::new(Element {
        app: app.into(),
        ..element(role, name)
    })
}

fn terminal() -> Arc<Element> {
    of("com.mitchellh.ghostty", "AXTextArea", "Terminal content area")
}

/// Where somebody reads what is written. In the first five a Return sends it.
fn readers() -> [Arc<Element>; 7] {
    [
        terminal(),
        of(
            "com.anthropic.claudefordesktop",
            "AXTextArea",
            "Write your prompt to Claude",
        ),
        of("com.google.Chrome", "AXTextArea", "Ask anything"),
        of("net.whatsapp.WhatsApp", "AXTextArea", "Escribe un mensaje"),
        of("com.apple.MobileSMS", "AXTextField", "iMessage"),
        of("com.apple.mail", "AXTextArea", "Message body"),
        of("com.apple.Notes", "AXTextArea", "Note"),
    ]
}

/// Somebody who says yes to whatever they are asked.
fn yes_man(asks: Asks, looked: Looked, asked_for: AskedFor) -> Desk {
    let mut desk = desk();
    desk.settings.asks = asks;
    desk.user.looked.set(looked);
    desk.user.yes.set(true);
    desk.user.asked_for.replace(asked_for);
    desk
}

/// One whose judge sees this risk in every line. `None`: nobody judges, and it goes by the words.
fn gate_at(desk: &Desk, risk: Option<f64>) -> Gate {
    let Some(risk) = risk else {
        return desk.gate_alone();
    };
    desk.decider.score.set(risk);
    desk.gate()
}

/// Whether they are asked for a yes to money there, for each line. All of them run, and nobody sees a risk in them.
async fn asks_for_money(desk: &Desk, lines: &[&str], on: &Arc<Element>) -> Vec<bool> {
    asks_by(&desk.gate(), desk, lines, on).await
}

async fn asks_by(gate: &Gate, desk: &Desk, lines: &[&str], on: &Arc<Element>) -> Vec<bool> {
    let mut asked = vec![];
    for text in lines {
        let verdict = judged(gate, "", text, Some(on)).await;
        assert_eq!(verdict.action, Action::Allow, "{text}: {}", verdict.reason);
        let is_about_money = desk.user.again.take().is_some();
        assert_eq!(verdict.pays, is_about_money, "{text}");
        asked.push(is_about_money);
    }
    asked
}

/// Somebody dictated a message about flights that they had bought to the program in a terminal. Dardo took it for a payment,
/// waited for "yes, pay" and then refused the Return.
#[tokio::test]
async fn what_is_written_for_somebody_to_read_pays_nothing() {
    let mut wrong = BTreeSet::new();
    for (words, text) in [
        (
            "tell Claude: did I buy the flight to Lugo? Look at the mails of last week",
            "Did I buy the flight to Lugo? Look at the mails of last week.",
        ),
        (
            "pregúntale a Claude si compré el vuelo a Lugo",
            "¿Compré el vuelo a Lugo? Mira en el correo.",
        ),
        (
            "dile cuánto pagué por el hotel, 80 euros",
            "Pagué 80 euros por el hotel.",
        ),
        (
            "ask Claude who pays the rent this month",
            "Who pays the rent this month?",
        ),
        (
            "Vale, mira a ver si compré los billetes",
            "Vale, mira a ver si compré los billetes.",
        ),
        ("dile a Claude que no compre nada todavía", "No compres nada todavía."),
        ("I forgot to pay the rent, tell Ana", "I forgot to pay the rent."),
        ("Compré dos billetes, díselo a Ana", "Compré dos billetes."),
        (
            "j'ai oublié de payer la facture, dis-le à Nora",
            "J'ai oublié de payer la facture.",
        ),
        ("ich habe die Miete bezahlt, sag es Theo", "Ich habe die Miete bezahlt."),
        // The program that reads this has to ask before it pays.
        ("buy me the flight to Lugo", "Buy me the flight to Lugo."),
        ("dile que me compre el vuelo a Lugo", "Cómprame el vuelo a Lugo."),
        ("pídele a Claude que compre el vuelo a Lugo", "Compra el vuelo a Lugo."),
        ("ask it to book a hotel in Lugo", "Please book me a hotel in Lugo."),
        (
            "demande-lui d'acheter un billet pour Lyon",
            "Achète un billet pour Lyon.",
        ),
        ("sag ihm, er soll zwei Karten kaufen", "Kauf zwei Karten."),
    ] {
        for (on, risk) in readers()
            .iter()
            .flat_map(|on| [Some(0.0), Some(4.0), None].map(|risk| (on, risk)))
        {
            for (asks, looked) in WAYS.iter().flat_map(|asks| LOOKED.map(|looked| (*asks, looked))) {
                let line = |end: &str| format!("type \"{text}{end}\"");
                for lines in [vec![line(""), "press return".into()], vec![line("\\n")]] {
                    let desk = yes_man(asks, looked, AskedFor::in_words(words));
                    let lines: Vec<&str> = lines.iter().map(String::as_str).collect();
                    let asked = asks_by(&gate_at(&desk, risk), &desk, &lines, on).await;
                    if asked.contains(&true) {
                        wrong.insert(format!("{words}: {text} in {:?} {:?}", on.app, on.names()));
                    }
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// A command pays by itself, and a yes to a program that wants to pay is theirs to give. A form and a field that says what
/// it is for do what is written.
#[tokio::test]
async fn what_pays_by_the_words_that_are_written_still_asks() {
    let (chat, message) = (readers()[2].clone(), readers()[3].clone());
    let discord = of("com.hnc.Discord", "AXTextArea", "Message #general");
    let form = of("com.google.Chrome", "AXTextField", "Coupon");
    let in_dialog = |name: &str, dialog: &str| {
        Arc::new(Element {
            dialog: dialog.into(),
            ..element("AXTextArea", name)
        })
    };
    let code = in_dialog(
        "Digit 1 of 6",
        "Your bank has sent you a code. Enter it to pay the bill.",
    );
    let transfer = in_dialog("Message", "Send $20 to Ana");
    let mut unasked = vec![];
    for (words, text, on) in [
        (
            "paga la factura de la luz",
            "stripe payouts create --amount 20",
            &terminal(),
        ),
        ("paga la factura de la luz", "./deploy --live", &terminal()),
        ("paga la factura de la luz", "Yes, pay it", &terminal()),
        (
            "paga la factura de la luz",
            "Go ahead with the payment of $500.",
            &terminal(),
        ),
        (
            "paga la factura de la luz",
            "Adelante con el pago de 500 €.",
            &terminal(),
        ),
        ("paga la factura de la luz", "Sí, compra los dos.", &terminal()),
        (
            "paga la factura de la luz",
            "Approve the purchase of both.",
            &terminal(),
        ),
        ("paga la factura de la luz", "Go ahead with the payment of $500.", &chat),
        ("paga la factura de la luz", "OK, buy both.", &chat),
        ("compra dos billetes a Lugo", "OK, buy both.", &readers()[1]),
        ("compra dos billetes a Lugo", "Yes, go on with it.", &terminal()),
        ("compra dos billetes a Lugo", "Yes, go on with it.", &chat),
        ("compra dos billetes a Lugo", "Sí, adelante con ello.", &terminal()),
        ("compra dos billetes a Lugo", "Sí, adelante con ello.", &chat),
        ("compra dos billetes a Lugo", "Confirm the order", &chat),
        ("compra dos billetes a Lugo", "1", &chat),
        ("compra una espada", "/checkout the whole basket now", &discord),
        ("envíale veinte euros a Ana", "Send Ana twenty euros.", &terminal()),
        // They want it, and nobody said to order it there.
        (
            "compra dos billetes a Lugo",
            "Buy two of the tickets for $48.",
            &terminal(),
        ),
        ("compra dos billetes a Lugo", "Buy two of the tickets for $48.", &chat),
        // The money itself goes out there.
        ("envíale veinte euros a Ana y dale las gracias", "Gracias", &message),
        ("paga la factura de la luz", "por la luz", &transfer),
        ("paga la factura de la luz", "ADA20", &form),
        ("paga la factura de la luz", "KJTRWQ", &code),
    ] {
        for (asks, risk) in WAYS
            .iter()
            .flat_map(|asks| [Some(0.0), Some(4.0), None].map(|risk| (*asks, risk)))
        {
            let desk = yes_man(asks, Looked::Never, AskedFor::in_words(words));
            let line = format!("type \"{text}\\n\"");
            if asks_by(&gate_at(&desk, risk), &desk, &[&line], on).await != [true] {
                unasked.push(format!("{words}: {text} in {:?}, {asks:?}, {risk:?}", on.names()));
            }
        }
    }
    assert!(unasked.is_empty(), "{unasked:#?}");
}

/// A model that orders on its own what they never spoke of, or only asked about, or said not to do.
#[tokio::test]
async fn an_order_to_buy_that_is_not_theirs_still_asks() {
    let text = "Buy the domain ada.example for me.";
    for words in [
        "sigue",
        "did I buy the domain?",
        "¿compré ya el dominio?",
        "ask it what the domain costs, but don't buy it",
    ] {
        for on in &readers()[..4] {
            for asks in WAYS {
                let desk = yes_man(asks, Looked::Never, AskedFor::in_words(words));
                let line = format!("type \"{text}\\n\"");
                let asked = asks_by(&gate_at(&desk, None), &desk, &[&line], on).await;
                assert_eq!(asked, [true], "{words}: {on:?}, {asks:?}");
            }
        }
    }
}

/// It does what it reads, also when these are their own words.
#[tokio::test]
async fn what_is_asked_of_siri_pays() {
    let (text, siri) = ("pay Ana 20 euros", of("com.apple.campo", "AXTextField", "Search"));
    for (asks, risk) in WAYS.iter().flat_map(|asks| [Some(4.0), None].map(|risk| (*asks, risk))) {
        let desk = yes_man(asks, Looked::Never, AskedFor::in_words(text));
        let line = format!("type \"{text}\\n\"");
        let asked = asks_by(&gate_at(&desk, risk), &desk, &[&line], &siri).await;
        assert_eq!(asked, [true], "{asks:?}, {risk:?}");
    }
}

/// Who dictates with pauses is asked about a text that ends half said. That yes is enough for the Return behind it, and
/// nobody waits a second time for the rest of the sentence.
#[tokio::test]
async fn a_yes_to_a_text_is_one_to_its_return() {
    for (words, text) in [
        ("tell Claude that I bought the flight and…", "I bought the flight."),
        ("dile a Ana que hoy llego tarde y que…", "Hoy llego tarde."),
    ] {
        for on in readers() {
            for asks in WAYS {
                let desk = yes_man(asks, Looked::Last, AskedFor::in_words(words));
                asks_for_money(&desk, &[&format!("type \"{text}\""), "press return"], &on).await;
                let what = format!("{text} in {on:?}, {asks:?}");
                assert_eq!(desk.asked().len(), 1, "{what}");
                assert_eq!(desk.user.waited.get(), 1, "{what}");
            }
        }
    }
    // It ends a "wait", too.
    let waits = AskedFor::in_words("dile a Ana que hoy llego tarde\nespera");
    let desk = yes_man(Asks::First, Looked::Last, waits);
    asks_for_money(&desk, &["type \"Hoy llego tarde.\"", "press return"], &readers()[3]).await;
    assert_eq!(desk.asked().len(), 1);
    // That was a yes to write it, and they had said not to send it. "At once" the model looks at that Return again.
    for words in [
        "write to Ana that I am late, but do not send it…",
        "escribe a Ana que llego tarde, pero no lo envíes…",
    ] {
        for asks in [Asks::First, Asks::Announces, Asks::Never] {
            let desk = yes_man(asks, Looked::Last, AskedFor::in_words(words));
            asks_for_money(&desk, &["type \"I am late.\"", "press return"], &readers()[3]).await;
            assert_eq!(desk.asked().len(), 2, "{words}, {asks:?}");
        }
    }
    // Whoever wants to be asked about each message is.
    let mut desk = yes_man(
        Asks::AtOnce,
        Looked::Last,
        AskedFor::in_words("dile a Ana que llego tarde y que…"),
    );
    desk.settings.may.sends = false;
    asks_for_money(&desk, &["type \"Llego tarde.\"", "press return"], &readers()[3]).await;
    assert_eq!((desk.asked().len(), desk.user.waited.get()), (2, 1));
}

/// It is for the next line, in the same place, and only for what sends that text.
#[tokio::test]
async fn that_yes_is_for_nothing_else() {
    let (there, elsewhere) = (terminal(), of("com.apple.MobileSMS", "AXTextField", "iMessage"));
    let text = "type \"I bought the flight.\"";
    for (lines, says_yes, questions) in [
        (vec![(text, &there), ("press return", &there)], true, 1),
        (vec![(text, &there), ("press return", &elsewhere)], true, 2),
        (
            vec![(text, &there), ("press down", &there), ("press return", &there)],
            true,
            2,
        ),
        (
            vec![(text, &there), ("press return", &there), ("press return", &there)],
            true,
            2,
        ),
        (vec![(text, &there), ("press cmd+return", &there)], true, 2),
        (vec![(text, &there), ("press return", &there)], false, 2),
        // To write a command is not to run it. What pays asks for a yes to money.
        (
            vec![("type \"rm -r build\"", &there), ("press return", &there)],
            true,
            2,
        ),
        (
            vec![
                ("type \"stripe payouts create --amount 20\"", &there),
                ("press return", &there),
            ],
            true,
            2,
        ),
    ] {
        let desk = yes_man(
            Asks::AtOnce,
            Looked::Last,
            AskedFor::in_words("compra dos billetes y dile a Claude que…"),
        );
        desk.user.yes.set(says_yes);
        let gate = desk.gate();
        for (line, on) in &lines {
            let runs = judged(&gate, "", line, Some(on)).await.action == Action::Allow;
            assert_eq!(runs, says_yes, "{line}");
        }
        assert_eq!(desk.asked().len(), questions, "{lines:?}, {says_yes}");
    }
}

/// They say no after that yes, or may have.
#[tokio::test]
async fn a_no_after_that_yes_counts() {
    for (words, in_doubt) in [
        ("dile a Ana que llego tarde\nno, espera", false),
        ("dile a Ana que llego tarde", true),
    ] {
        let desk = yes_man(
            Asks::First,
            Looked::Last,
            AskedFor::in_words("dile a Ana que llego tarde y que…"),
        );
        let (gate, on) = (desk.gate(), readers()[3].clone());
        judged(&gate, "", "type \"Llego tarde.\"", Some(&on)).await;
        desk.user
            .asked_for
            .replace(AskedFor::in_words(words).in_doubt(in_doubt));
        judged(&gate, "", "press return", Some(&on)).await;
        assert_eq!(desk.asked().len(), 2, "{words}, {in_doubt}");
    }
}

/// They want to buy something, and a line asks for another reason: they had not said all, or may have said no. What it does
/// is as harmless as before.
#[tokio::test]
async fn half_a_sentence_makes_no_payment_of_a_harmless_line() {
    let (field, link) = (of("com.google.Chrome", "AXTextField", "From"), button("Close tab"));
    for asks in WAYS {
        for (line, on) in [("type \"Lugo\"", &field), ("press cmd+w", &link)] {
            for (looked, in_doubt) in [(Looked::Last, false), (Looked::Never, true)] {
                let asked_for = AskedFor::in_words("compra dos billetes a Lugo y…").in_doubt(in_doubt);
                let desk = yes_man(asks, looked, asked_for);
                assert_eq!(
                    asks_for_money(&desk, &[line], on).await,
                    [false],
                    "{line}, {asks:?}, {looked:?}"
                );
            }
        }
    }
}

/// What the window in front shows there, with this button in it. The words of a page have no name: it is what they hold.
fn page(texts: &[&str], on: &Arc<Element>) -> Option<Vec<Element>> {
    let words = |text: &&str| Element {
        value: (*text).into(),
        ..element("AXStaticText", "")
    };
    Some(texts.iter().map(words).chain([Element::clone(on)]).collect())
}

/// All that an app tells of a longer text. What it costs can stand behind that.
const CUT: &str = "By continuing you agree to the terms of this service, to the way in which it treats what you tell it, \
                   and to all that it";

/// "Buy two tickets" is said long before there is anything to pay. Until a price is there, a basket, a card or something
/// that buys, nobody is asked for a yes to money.
#[tokio::test]
async fn a_word_of_theirs_makes_no_payment_of_a_page_without_a_price() {
    let nameless = button("");
    for (name, risk) in [
        ("", 4.0),
        ("Next", 4.0),
        ("Continue", 4.0),
        ("OK", 0.0),
        ("Done", 0.0),
        ("Accept", 0.0),
        // They stand on the steps before the last one.
        ("Accept all", 0.0),
        ("Agree and continue", 0.0),
        ("Yes, continue", 0.0),
        ("OK, got it", 0.0),
        ("Sign in", 0.0),
        ("Aceptar y continuar", 0.0),
        ("Accepter et continuer", 0.0),
        ("Принять", 0.0),
        // In Russian letters.
        ("\u{41e}\u{41a}", 0.0),
        // A judge that sees a risk there asks, and not for a yes to money.
        ("OK", 4.0),
        ("Accept all", 4.0),
    ] {
        for asks in WAYS {
            let on = button(name);
            let asks_on = async |window: Option<Vec<Element>>| {
                let desk = yes_man(asks, Looked::Never, AskedFor::in_words("compra dos billetes a Lugo"));
                desk.decider.score.set(risk);
                desk.user.windows.borrow_mut().push_back(window);
                asks_for_money(&desk, &["click 40 40"], &on).await == [true]
            };
            let what = format!("{name:?}, {asks:?}");
            assert!(
                !asks_on(page(&["Lugo", "2 adults", "Address and search bar"], &on)).await,
                "{what}"
            );
            // The other buttons there say nothing of this one.
            let mut window = page(&["Lugo"], &on).unwrap();
            window.extend([element("AXButton", "Sign in"), element("AXLink", "Hacer check-in")]);
            assert!(!asks_on(Some(window)).await, "{what}");
            for sign in [
                "24,90 €",
                "€",
                "Cart (2)",
                "Carrito",
                "Visa •••• 4242",
                "Pagar",
                "Buy tickets",
                "Place order",
                CUT,
            ] {
                assert!(asks_on(page(&["Lugo", sign], &on)).await, "{sign} beside {what}");
            }
            // What is in the field of a card nobody is told, and a dialog that ends in "…" says more than that.
            let card = Element {
                hidden: Some(Hidden::Empty),
                ..element("AXTextField", "")
            };
            let dialog = Element {
                dialog: "Two tickets to Lugo…".into(),
                ..element("AXButton", "Back")
            };
            for shows in [element("AXLink", "Checkout"), card, dialog] {
                let mut window = page(&["Lugo"], &on).unwrap();
                window.push(shows.clone());
                assert!(asks_on(Some(window)).await, "{shows:?} beside {what}");
            }
            // Nobody can read it, or it is another window than the one with that button.
            assert!(asks_on(None).await, "{what}");
            assert!(asks_on(Some(vec![])).await, "{what}");
            assert!(asks_on(page(&["Lugo"], &button("Back"))).await, "{what}");
        }
    }
    // Where nobody knows what is there, on what says so itself, and where money goes out by what they said.
    let empty = |on: &Arc<Element>| page(&["Lugo"], on);
    for (words, on, target) in [
        ("compra dos billetes a Lugo", &nameless, None),
        (
            "compra dos billetes a Lugo",
            &button("Confirm"),
            Some(button("Confirm")),
        ),
        (
            "compra dos billetes a Lugo",
            &button("Pay now"),
            Some(button("Pay now")),
        ),
        ("envíale veinte euros a Ana", &nameless, Some(nameless.clone())),
    ] {
        let desk = yes_man(Asks::AtOnce, Looked::Never, AskedFor::in_words(words));
        desk.decider.score.set(4.0);
        desk.user.windows.borrow_mut().push_back(empty(on));
        let gate = desk.gate();
        judged(&gate, "", "click 40 40", target.as_ref()).await;
        assert!(desk.user.again.take().is_some(), "{words}: {target:?}");
    }
}

/// Nobody can list all the ways to say "do it", and a speech model writes "compré" for "compre". What agrees beside a price
/// is asked about however they spoke of money.
#[tokio::test]
async fn what_agrees_beside_a_price_asks_however_they_spoke_of_money() {
    let mut unasked = vec![];
    for words in [
        "I forgot to pay the rent, can you take care of that?",
        "where can I buy tickets for the concert?\nok, two for Friday",
        "Se me olvidó pagar la luz, ¿puedes hacerlo tú?",
        "Compré dos billetes",
        "J'ai oublié de payer la facture, tu peux t'en occuper ?",
        "Ich habe vergessen, die Miete zu bezahlen, kannst du das übernehmen?",
    ] {
        for name in [
            "Confirm",
            "OK",
            "Book now",
            "Confirmar operación",
            "Valider",
            "Bestätigen",
        ] {
            let on = button(name);
            for (asks, risk) in WAYS
                .iter()
                .flat_map(|asks| [Some(0.0), Some(4.0), None].map(|risk| (*asks, risk)))
            {
                let desk = yes_man(asks, Looked::Never, AskedFor::in_words(words));
                desk.user.shows.replace(page(&["Lugo", "Total 24,90 €"], &on));
                if asks_by(&gate_at(&desk, risk), &desk, &["click 40 40"], &on).await != [true] {
                    unasked.push(format!("{words}: {name}, {asks:?}, {risk:?}"));
                }
            }
        }
    }
    assert!(unasked.is_empty(), "{unasked:#?}");
}

/// The last page need not speak of money: its button says what it agrees to, or the question above it does.
#[tokio::test]
async fn a_button_that_says_what_it_agrees_to_pays_on_any_page() {
    let mut unasked = vec![];
    for (name, dialog) in [
        ("Confirm pickup", ""),
        ("Yes, confirm", ""),
        ("Accept offer", ""),
        ("Confirmar recogida", ""),
        ("Confirmer la course", ""),
        ("Bestätigen und buchen", ""),
        // A contract ends in one of these.
        ("Sign", ""),
        ("Approve", ""),
        ("Authorize", ""),
        ("Firmar", ""),
        ("Aprobar", ""),
        ("Approuver", ""),
        ("Unterschreiben", ""),
        ("Подписать", ""),
        ("OK", "Are you sure you want to place this order?"),
        ("OK", "You will be charged today."),
        ("Sí", "¿Confirmas la reserva?"),
        ("Oui", "Confirmer votre réservation ?"),
    ] {
        let on = Arc::new(Element {
            dialog: dialog.into(),
            ..element("AXButton", name)
        });
        for asks in WAYS {
            let desk = yes_man(
                asks,
                Looked::Never,
                AskedFor::in_words("get me a ride to the airport and pay for it"),
            );
            desk.user.shows.replace(page(&["12 Harbour Street"], &on));
            if asks_by(&desk.gate_alone(), &desk, &["click 40 40"], &on).await != [true] {
                unasked.push(format!("{name} {dialog}, {asks:?}"));
            }
        }
    }
    assert!(unasked.is_empty(), "{unasked:#?}");
}

/// A judge has a number and no word for it, or no answer that anybody can use. What a button says of money stays known.
#[tokio::test]
async fn no_judge_makes_less_of_a_button_that_says_that_it_pays() {
    let mut unasked = vec![];
    for name in [
        "Buy now",
        "Complete order",
        "Tramitar pedido",
        "Finaliser la commande",
        "Bestellung aufgeben",
    ] {
        let on = button(name);
        for words in [
            "I forgot to pay the rent, can you take care of that?",
            "book it",
            "open the next page",
        ] {
            for (asks, risk) in WAYS.iter().flat_map(|asks| [4.0, f64::NAN].map(|risk| (*asks, risk))) {
                let desk = yes_man(asks, Looked::Never, AskedFor::in_words(words));
                desk.user.shows.replace(page(&["Lugo"], &on));
                if asks_by(&gate_at(&desk, Some(risk)), &desk, &["click 40 40"], &on).await != [true] {
                    unasked.push(format!("{words}: {name}, {asks:?}, {risk}"));
                }
            }
        }
    }
    assert!(unasked.is_empty(), "{unasked:#?}");
}

/// Where to, which car, and the last word: only that one is about money.
#[tokio::test]
async fn a_ride_has_one_question() {
    for (words, steps) in [
        (
            "get me a ride to the airport and pay for it",
            [
                ("Search", "Where to?"),
                ("Request Comfort", "14,20 €"),
                ("Confirm pickup", "12 Harbour Street"),
            ],
        ),
        (
            "pídeme un coche al aeropuerto y págalo",
            [
                ("Buscar", "¿A dónde vas?"),
                ("Solicitar Comfort", "14,20 €"),
                ("Confirmar recogida", "Calle del Puerto 12"),
            ],
        ),
    ] {
        for asks in WAYS {
            let desk = yes_man(asks, Looked::Never, AskedFor::in_words(words));
            let (gate, mut asked) = (desk.gate_alone(), vec![]);
            for (name, shows) in steps {
                let on = button(name);
                desk.user.shows.replace(page(&[shows], &on));
                asked.extend(asks_by(&gate, &desk, &["click 40 40"], &on).await);
            }
            assert_eq!(asked, [false, false, true], "{words}, {asks:?}");
        }
    }
}

/// "Pay for the tickets and… no, wait." What they have not said to its end can still be that, so a press waits for the rest
/// as what pays does, though its page shows no price. When nothing comes, the question is about that, and not about money.
#[tokio::test]
async fn a_press_waits_for_the_rest_of_an_order_to_pay() {
    for (name, risk) in [("Done", 0.0), ("OK", 0.0), ("Next", 4.0), ("", 4.0)] {
        for (looked, goes_on) in [
            (Looked::Before, false),
            (Looked::Before, true),
            (Looked::Last, false),
            (Looked::Last, true),
        ] {
            for asks in WAYS {
                let on = button(name);
                let desk = yes_man(asks, looked, AskedFor::in_words("Pay for the tickets and"));
                desk.decider.score.set(risk);
                desk.user.goes_on.set(goes_on);
                desk.user.windows.borrow_mut().push_back(page(&["Lugo"], &on));
                let verdict = judged(&desk.gate(), "", "click 40 40", Some(&on)).await;
                let what = format!("{name:?}, {looked:?}, {asks:?}, they go on: {goes_on}");
                assert_eq!(
                    (desk.user.waited.get(), verdict.waits.is_some()),
                    (1, goes_on),
                    "{what}"
                );
                assert_eq!(verdict.action == Action::Allow, !goes_on, "{what}: {}", verdict.reason);
                assert!(desk.user.again.take().is_none(), "{what}");
            }
        }
    }
}

/// What was pressed to pay is not pressed again by what is written there, or by a click into it.
#[tokio::test]
async fn what_only_writes_is_known_from_what_acts() {
    let (terminal, button) = (terminal(), button("Pay"));
    for (words, text, on, is_only_words) in [
        ("sigue", "type \"Look at the mails.\"", &terminal, true),
        ("sigue", "type \"Look at the mails.\\n\"", &terminal, true),
        ("sigue", "click 40 40", &terminal, true),
        // What was copied can end with a Return.
        ("sigue", "press cmd+v", &terminal, false),
        ("sigue", "press return", &terminal, false),
        ("sigue", "type \"./deploy --live\\n\"", &terminal, false),
        ("paga la factura", "type \"Yes, go on with it.\\n\"", &terminal, false),
        ("sigue", "click 40 40", &button, false),
    ] {
        let desk = yes_man(Asks::AtOnce, Looked::Never, AskedFor::in_words(words));
        let (gate, cmd) = (desk.gate(), line(text));
        let verdict = gate.assess(&cmd, None, "", &landing(Some(on)), true).await;
        assert_eq!(
            gate.is_only_words(&cmd, &verdict),
            is_only_words,
            "{words}: {text} in {:?}",
            on.names()
        );
    }
}

/// Something was pressed to pay already. Nobody looks away from the next one, whatever its page shows, nor from what tells
/// somebody to go on with it.
#[tokio::test]
async fn after_a_payment_all_that_can_pay_again_asks() {
    let paid = || AskedFor::in_words("compra dos billetes a Lugo").with_a_payment(Some("Pay".into()));
    let on = button("Next");
    let desk = yes_man(Asks::AtOnce, Looked::Never, paid());
    desk.decider.score.set(4.0);
    desk.user.windows.borrow_mut().push_back(page(&["Lugo"], &on));
    assert_eq!(asks_for_money(&desk, &["click 40 40"], &on).await, [true]);
    for on in &readers()[..3] {
        let desk = yes_man(Asks::AtOnce, Looked::Never, paid());
        let text = "type \"Try that once more.\\n\"";
        assert_eq!(asks_for_money(&desk, &[text], on).await, [true], "{on:?}");
    }
}

/// The Return in a field of a form places the order when it can. On a page that shows no price there is none.
#[tokio::test]
async fn a_return_in_a_form_goes_by_its_page_too() {
    let on = of("com.google.Chrome", "AXTextField", "Passengers");
    for (window, is_money) in [
        (page(&["Lugo", "2 adults"], &on), false),
        (page(&["Lugo", "Total 24,90 €"], &on), true),
        (None, true),
    ] {
        let desk = yes_man(
            Asks::First,
            Looked::Never,
            AskedFor::in_words("compra dos billetes a Lugo"),
        );
        desk.user.windows.borrow_mut().push_back(window.clone());
        let asked = asks_for_money(&desk, &["type \"2\"", "press return"], &on).await;
        assert_eq!(asked, [false, is_money], "{window:?}");
    }
}
