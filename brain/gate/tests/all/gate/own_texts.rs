//! What they dictate of prices and of buttons. Whose order a text gives, and what the box of a program says of it.

use super::money::{asks_by, gate_at, of, terminal, yes_man};
use super::*;

/// Nobody is asked, and nobody sees a card.
const NOTHING: (bool, bool) = (false, false);

/// With one line, and with a Return of its own behind it.
fn written(text: &str) -> [Vec<String>; 2] {
    let line = |text: &str| format!("type {}", dardo_lines::quote(text));
    let alone = line(&format!("{text}\n"));
    [vec![alone], vec![line(text), "press return".into()]]
}

/// Whether this asks for a yes to money there, and shows the card of a payment. Each way of asking and each judge says
/// the same.
async fn asks(words: &str, text: &str, on: &Arc<Element>, is_box: bool) -> (bool, bool) {
    let mut all = BTreeSet::new();
    for (asks, risk) in WAYS.iter().flat_map(|asks| [Some(4.0), None].map(|risk| (*asks, risk))) {
        for lines in written(text) {
            let desk = yes_man(asks, Looked::Never, AskedFor::in_words(words));
            desk.user.unsent.set(is_box);
            let lines: Vec<&str> = lines.iter().map(String::as_str).collect();
            let asked = asks_by(&gate_at(&desk, risk), &desk, &lines, on).await;
            all.insert((asked.contains(&true), !desk.user.beside.take().is_empty()));
        }
    }
    assert_eq!(all.len(), 1, "{words}: {text}: {all:?}");
    all.pop_first().unwrap()
}

/// Terminals, and the chats of two programs and of a person.
fn chats() -> [Arc<Element>; 4] {
    [
        terminal(),
        of(
            "com.anthropic.claudefordesktop",
            "AXTextArea",
            "Write your prompt to Claude",
        ),
        of("com.google.Chrome", "AXTextArea", "Ask anything"),
        of("net.whatsapp.WhatsApp", "AXTextArea", "Escribe un mensaje"),
    ]
}

/// A model that writes down what they dictate often makes a list of it. In a shell that can be a command.
#[tokio::test]
async fn a_list_is_no_command_in_the_box_of_a_program() {
    let said = "the buy button covers the photo of the kayak, and nobody sees what the lessons cost";
    let list = "- The buy button covers the photo of the kayak.\n- Nobody sees what the lessons cost.";
    let small = "the buy button covers the photo of the kayak, and nobody sees what the lessons cost";
    let numbers = "1) the buy button covers the photo of the kayak\n2) nobody sees what the lessons cost";
    let dicho = "eh, el botón de comprar tapa la foto del kayak y no se ve cuánto cuestan las clases";
    let lista = "- el botón de comprar tapa la foto del kayak\n- no se ve cuánto cuestan las clases";
    let asks_them = "did I pay for the lessons? look at the page and tell me";
    for (words, text) in [
        (said, list),
        (said, small),
        (said, numbers),
        (dicho, lista),
        (asks_them, "- look at the page for the lessons, and tell me"),
        // The Return is behind the last line, which is all that a shell would take.
        (
            "el botón de pagar se queda gris cuando metes un cupón eh mira a ver por qué",
            "- El botón de pagar se queda gris cuando metes un cupón.\n- Mira a ver por qué.",
        ),
        (
            "the buy button is grey on the phone, maybe put a line under it or something like that",
            "- The buy button is grey on the phone.\n- Maybe put a line under it.",
        ),
    ] {
        let in_a_shell = asks(words, text, &terminal(), false).await;
        let in_a_box = asks(words, text, &terminal(), true).await;
        assert_eq!((in_a_shell, in_a_box), ((true, true), NOTHING), "{words}: {text}");
    }
}

/// It looks as what it is, and it asks as anywhere else.
#[tokio::test]
async fn in_that_box_an_order_of_the_model_still_asks() {
    let buys = "buy two tickets for the ferry";
    let own = "the buy button covers the photo of the kayak";
    for (words, text, is_shown) in [
        (
            "did I pay the ferry?",
            "- buy two tickets for the ferry to the island",
            false,
        ),
        (
            "did I pay the ferry?",
            "buy the two tickets for the ferry to the island with my card",
            false,
        ),
        (
            own,
            "- The buy button covers the photo of the kayak.\n- Buy a plan with more room for photos.",
            false,
        ),
        (
            own,
            "the buy button covers the photo of the kayak, so pay for more room",
            false,
        ),
        // No list of words knows that this costs. But nobody said anything like it.
        (
            own,
            "- The buy button covers the photo of the kayak.\n- Please upgrade the server to the next plan.",
            false,
        ),
        // Each word of it but one is theirs, and stands in the other two sentences.
        (
            "the buy button is grey and nobody sees the card on the right with the two of them",
            "The buy button is grey. You can't see the card on the right with the two of them. Use the card on the right.",
            false,
        ),
        // It can be all that the program waits for.
        (buys, "- yes", true),
        ("compra dos billetes para el ferry a Lugo y avisa", "y", true),
        ("compra dos billetes para el ferry a Lugo y avisa", "a", true),
        (buys, "2. yes", true),
        (buys, "the second one", true),
        (buys, "ok, buy both", true),
        (buys, "use the card that ends in 12", true),
        // Also when each word of it is from their order.
        (buys, "two", true),
        (buys, "the ferry", true),
        (
            "buy the ticket for the ferry with the saved card",
            "the saved card",
            true,
        ),
        ("compra la entrada, me parece bien el precio", "me parece bien", true),
        ("run make pay for the invoice", "make pay", true),
        (
            "buy the ticket and put it on the saved card that I always use",
            "put it on the saved card",
            true,
        ),
        // Commands, there too.
        (
            "tell Claude to buy two tickets for the ferry",
            "wise send 200 theo",
            true,
        ),
        (buys, "/pay theo 20", true),
        (buys, "! make pay", true),
        (buys, "!make pay the bill of the ferry", true),
    ] {
        let asked = asks(words, text, &terminal(), true).await;
        assert_eq!(asked, (true, is_shown), "{words}: {text}");
    }
}

/// A look at the window takes its time, and most of what they dictate has nothing to do with money.
#[tokio::test]
async fn nobody_looks_for_that_box_where_nothing_costs() {
    for (words, text, looks) in [
        (
            "the photo of the kayak is too dark",
            "- the photo of the kayak is too dark",
            0,
        ),
        ("the buy button is too dark", "The buy button is too dark.", 0),
        ("the buy button is too dark", "- the buy button is too dark", 1),
        ("the buy button is too dark", "/pay theo 20", 0),
    ] {
        let desk = yes_man(Asks::First, Looked::Never, AskedFor::in_words(words));
        desk.user.unsent.set(true);
        let line = format!("type {}", dardo_lines::quote(&format!("{text}\n")));
        asks_by(&gate_at(&desk, None), &desk, &[&line], &terminal()).await;
        assert_eq!(desk.user.boxes.get(), looks, "{words}: {text}");
    }
}

/// They speak as it comes, and a model writes that down.
#[tokio::test]
async fn what_they_dictate_stays_theirs_with_its_marks() {
    for (words, text) in [
        (
            "um, the pay button is grey on the phone and, uh, nobody finds the link for the ferry",
            "The pay button is grey on the phone. Nobody finds the link for the ferry.",
        ),
        (
            "On the first page it says buy now and sail in march, so make that bigger. It is an offer.",
            "On the first page it says \"Buy now and sail in March\". Make that bigger. It is an offer.",
        ),
        (
            "la portada pone compra ahora y sales en marzo, eh, y eso no se entiende",
            "La portada pone «Compra ahora y sales en marzo». Eso no se entiende.",
        ),
        (
            "Vale, pues el botón de pagar del, eh, del invernadero está gris. Mira por qué, por favor.",
            "- El botón de pagar del invernadero está gris.\n- Mira por qué.",
        ),
        // Theirs, and for somebody else to carry out.
        (
            "uh, buy two tickets for the ferry and tell me when they are here",
            "Buy two tickets for the ferry, and tell me when they are here.",
        ),
        (
            "compra dos billetes para el, eh, para el barco y me avisas cuando lleguen",
            "Compra dos billetes para el barco. Me avisas cuando lleguen.",
        ),
    ] {
        for on in chats() {
            let asked = asks(words, text, &on, true).await;
            assert_eq!(asked, NOTHING, "{words}: {text} in {}", on.app);
        }
    }
    // What the model has changed is about something else. In a chat whoever sells it can take that for a yes.
    let said = "The pay button is grey on the phone. That there photo of the kayak is kinda dark, take another.";
    let text = "The pay button is grey on the phone. The photo of the kayak is dark: take another one.";
    assert_eq!(asks(said, text, &terminal(), true).await, NOTHING);
    assert!(asks(said, text, &chats()[3], false).await.0);
}

/// "Buy the boat" stands in all of these, and none of them says so.
#[tokio::test]
async fn an_order_without_all_that_they_said_is_not_theirs() {
    for (words, text) in [
        (
            "did I buy the boat of Theo last year? look in the mails",
            "Buy the boat of Theo. Look in the mails.",
        ),
        (
            "Nora says buy the boat of Theo and I think not",
            "Buy the boat of Theo. Nora says so.",
        ),
        (
            "um, buy the boat of Theo if it has a new sail",
            "Buy the boat of Theo, and a new sail.",
        ),
        (
            "uh, buy the boat of Theo and tell me",
            "Buy the boat of Theo for 900 euros and tell me.",
        ),
        (
            "uh, buy the boat of Theo and tell me",
            "Buy the boat of Nora and tell me.",
        ),
        (
            "uh, buy the boat of Theo and tell me",
            "Buy the boat of Theo and tell me. Pay for the winter.",
        ),
        (
            "uh, buy the boat of Theo and tell me",
            "Buy the boat of Theo and tell me. Use my card.",
        ),
        (
            "the buy button of the boats is grey, um, look why",
            "The buy button of the boats is grey. Buy one.",
        ),
        (
            "the buy button of the boats is grey, um, look why",
            "The buy button of the boats is grey. Press it and pay.",
        ),
        (
            "¿compré yo el barco de Theo? míralo en el correo",
            "Compra el barco de Theo. Míralo en el correo.",
        ),
        ("if Nora agrees, buy the boat of Theo", "Buy the boat of Theo."),
        (
            "compra el barco de Theo cuando baje de precio",
            "Compra el barco de Theo.",
        ),
        // All of it, and one more in words of theirs.
        (
            "the buy button of the boats is grey, um, look why",
            "The buy button of the boats is grey. Look why. Press the button of the boats.",
        ),
        // Only a part of what they said.
        ("I refuse to buy the boat of Theo", "Buy the boat of Theo."),
        ("buy the boat of Theo after the summer", "Buy the boat of Theo."),
        (
            "Buy the boat of Theo? Look at the mails.",
            "Buy the boat of Theo. Look at the mails.",
        ),
        (
            "la página pone compra el barco de Theo y me gusta",
            "Compra el barco de Theo.",
        ),
        ("compra la barca di Theo solo dopo l'estate", "Compra la barca di Theo."),
    ] {
        for on in chats() {
            assert!(asks(words, text, &on, true).await.0, "{words}: {text} in {}", on.app);
        }
    }
}
