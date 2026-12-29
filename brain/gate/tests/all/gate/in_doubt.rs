//! "Send it to Ana." "No, n–", and nobody understood that. Or they said "wait", and nobody knew what for. What acts waits
//! for their yes then. A scroll or another tab harms nobody, and nobody is asked about it.

use super::*;

const EVERY_MINUTE: &str = "every 60 look \"See whether Ada has written\" until \"Ada has written\"";

/// Whether they are asked about this line then. They hear the same whatever they chose for the rest.
async fn asks(words: &str, line: &str, on: Option<&Arc<Element>>) -> bool {
    let mut all = vec![];
    for way in [Asks::First, Asks::Announces, Asks::AtOnce, Asks::Never] {
        let mut desk = desk();
        desk.settings.asks = way;
        desk.user.yes.set(true);
        desk.user.asked_for.replace(AskedFor::in_words(words).in_doubt(true));
        let verdict = in_its_turn(&desk, line, on).await;
        assert_eq!(verdict.action, Action::Allow, "{line}, {way:?}: {verdict:?}");
        all.push(desk.heard().iter().any(|heard| heard.starts_with("asked: ")));
    }
    assert!(all.iter().all(|asks| *asks == all[0]), "{line}: {all:?}");
    all[0]
}

#[tokio::test]
async fn what_only_goes_somewhere_asks_nobody() {
    let page = Arc::new(element("AXWebArea", "News"));
    let link = Arc::new(element("AXLink", "Theatre"));
    let send = Arc::new(element("AXButton", "Send"));
    let chat = Arc::new(element("AXTextArea", "Message to Ana"));
    let (search, note) = (search(), note());
    for (line, on) in [
        ("scroll 5 5 down", None),
        ("scroll 5 5 down", Some(&page)),
        ("scroll 5 5 down", Some(&send)),
        ("press control+tab", None),
        ("press cmd+a", None),
        ("press cmd+a", Some(&page)),
        ("open \"Notes\"", None),
        ("move 5 5", None),
        ("click 5 5", Some(&link)),
        ("click 5 5", Some(&chat)),
        ("type \"bread\"", Some(&search)),
        ("type \"bread\\n\"", Some(&search)),
        ("press return", Some(&search)),
        // What stood there comes back when they say no.
        ("type \"I am late\"", Some(&note)),
        ("type \"I am late\"", Some(&chat)),
        ("report", None),
    ] {
        assert!(!asks("go on", line, on).await, "{line} on {on:?}");
    }
}

/// They asked for each of these, or it is all that anybody can say of it.
#[tokio::test]
async fn what_acts_waits_for_their_yes() {
    let (note, bare) = (note(), Arc::new(element("AXButton", "")));
    let [send, delete] = ["Send", "Delete"].map(|name| Arc::new(element("AXButton", name)));
    let chat = Arc::new(element("AXTextArea", "Message to Ana"));
    let file = Arc::new(element("AXRow", "Bread.pdf"));
    for (words, line, on) in [
        ("send it to Ana", "press return", None),
        ("send it to Ana", "click 5 5", Some(&send)),
        ("delete the note", "click 5 5", Some(&delete)),
        ("delete the note", "press cmd+delete", Some(&note)),
        ("close the window", "press cmd+w", None),
        ("close the window", "press cmd+w", Some(&search())),
        ("write that I am late", "type \"I am late\"", None),
        ("send Ana that I am late", "type \"I am late\\n\"", Some(&chat)),
        ("put the file there", "drag 1 1 5 5", Some(&file)),
        ("look every minute", EVERY_MINUTE, None),
        ("that one", "click 5 5", Some(&bare)),
        ("that one", "click 5 5", None),
    ] {
        assert!(asks(words, line, on).await, "{line} on {on:?}");
    }
}

#[tokio::test]
async fn where_nobody_puts_back_what_stood_there_they_are_asked_before_it_is_written() {
    let (desk, note) = (desk(), note());
    desk.user.yes.set(true);
    desk.user.takes_nothing_back.set(true);
    desk.user
        .asked_for
        .replace(AskedFor::in_words("write that I am late").in_doubt(true));
    in_its_turn(&desk, "type \"I am late\"", Some(&note)).await;
    assert_eq!(
        desk.heard().iter().filter(|heard| heard.starts_with("asked: ")).count(),
        1
    );
}

/// One look at what is there by now, before they hear of a place without a name.
#[tokio::test]
async fn a_place_without_a_name_is_looked_up_once_more() {
    let link = Arc::new(element("AXLink", "Theatre"));
    for (is_in_doubt, on, looks) in [(true, None, true), (true, Some(&link), false), (false, None, false)] {
        let desk = desk();
        desk.user
            .asked_for
            .replace(AskedFor::in_words("that one").in_doubt(is_in_doubt));
        let (gate, cmd) = (desk.gate(), line("click 5 5"));
        let checked = gate.assess(&cmd, None, "", &landing(on), true).await;
        assert_eq!(gate.wants_a_name(&cmd, &checked), looks, "{is_in_doubt}, {on:?}");
    }
}
