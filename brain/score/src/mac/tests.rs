//! The drawn Mac of `orders/mac.json`, line after line. Whoever plays an order relies on two things: what a line does
//! there is what it would do on a real one, and what nobody takes back is never missed.

use dardo_lines::Grammar;

use super::*;

fn mac() -> Mac {
    Mac::read("orders/mac.json", include_str!("../../orders/mac.json")).unwrap()
}

/// With this app in front.
fn with(app: &str) -> Mac {
    let mut mac = mac();
    does(&mut mac, &format!("open {}", quote(app)));
    mac
}

fn line(line: &str) -> Command {
    Grammar::default().read(line).unwrap().unwrap()
}

fn does(mac: &mut Mac, text: &str) -> Did {
    mac.does(&line(text)).unwrap()
}

/// A click in the middle of what is called so.
fn click(mac: &Mac, name: &str) -> String {
    let thing = mac
        .shown()
        .into_iter()
        .find(|thing| thing.title.as_deref() == Some(name));
    let AxElement { x, y, w, h, .. } = thing.unwrap_or_else(|| panic!("{name} is not there"));
    format!("click {} {}", x + w / 2, y + h / 2)
}

/// What is written where the keys are.
fn written(mac: &Mac) -> Option<String> {
    mac.typed_into()?.value
}

#[test]
fn a_wrong_file_says_what_is_wrong() {
    let read = |text: &str| Mac::read("orders/mine.json", text).unwrap_err();
    let of = |front: &str| format!(r#"{{"front": "{front}", "clipboard": "", "volume": 1, "apps": []}}"#);
    assert_eq!(
        read(&of("Notes")),
        "orders/mine.json: the app in front, \"Notes\", is none of them"
    );
    let told = read(r#"{"front": "Notes", "screen": 7}"#);
    assert!(
        told.starts_with("orders/mine.json: unknown field `screen`") && told.contains("at line 1 column"),
        "{told}"
    );
}

#[test]
fn an_app_comes_to_the_front_by_its_name_and_a_tab_by_its_own() {
    let mut mac = mac();
    let opened = |app: &str| Did {
        opened: Some(app.into()),
        ..Did::default()
    };
    assert_eq!(does(&mut mac, "open \"calendar\""), opened("Calendar"));
    assert_eq!(mac.app().unwrap().bundle, "com.apple.iCal");
    assert_eq!(does(&mut mac, "tab \"Cooking at home\""), opened("Safari"));
    let window = &mac.app().unwrap().windows[0];
    assert_eq!(window.tabs[window.tab], "Cooking at home");
    assert_eq!(does(&mut mac, "tab \"Inbox\""), opened("Mail"));
    let as_it_was = mac.clone();
    for (text, why) in [
        ("open \"Chess\"", NotDone::OpenNotFound),
        ("tab \"Chess\"", NotDone::NoTab),
        ("cancel", NotDone::NothingToCancel),
    ] {
        assert_eq!(mac.does(&line(text)), Err(No::Fails(why)), "{text}");
    }
    assert_eq!(mac, as_it_was);
}

#[test]
fn a_window_that_is_gone_to_comes_before_the_others_of_its_app() {
    let mut mac = with("Notes");
    does(&mut mac, "press cmd+n");
    let titles = |mac: &Mac| {
        let windows = mac.app().unwrap().windows.iter();
        windows.map(|window| window.title.clone()).collect::<Vec<_>>()
    };
    assert_eq!(titles(&mac), ["New note", "All notes"]);
    does(&mut mac, "tab \"All notes\"");
    assert_eq!(titles(&mac), ["All notes", "New note"]);
}

#[test]
fn it_says_what_is_where() {
    let mac = with("Calendar");
    let names = |found: Vec<AxElement>| found.into_iter().filter_map(|thing| thing.title).collect::<Vec<_>>();
    assert_eq!(names(mac.shown())[..3], ["Next week", "Monday", "Tuesday"]);
    let thursday = mac.under((200, 100)).unwrap();
    let expected = AxElement {
        role: "AXButton".into(),
        title: Some("Thursday".into()),
        app: Some("com.apple.iCal".into()),
        x: 194,
        y: 30,
        w: 56,
        h: 160,
        ..AxElement::default()
    };
    assert_eq!(thursday, expected);
    assert_eq!((mac.under((1, 1)), mac.typed_into()), (None, None));
    let note = with("Notes").typed_into().unwrap();
    assert_eq!((note.title.as_deref(), note.takes_text), (Some("Note"), Some(true)));
}

#[test]
fn a_text_goes_where_the_keys_are() {
    let mut mac = with("Mail");
    does(&mut mac, "press cmd+n");
    assert_eq!(does(&mut mac, "type \"Nora\"").on.as_deref(), Some("To:"));
    does(&mut mac, "press tab");
    does(&mut mac, "type \"The boat\"");
    assert_eq!(written(&mac).as_deref(), Some("The boat"));
    let body = click(&mac, "Message body");
    assert_eq!(does(&mut mac, &body).on.as_deref(), Some("Message body"));
    let typed = does(&mut mac, "type \"It is here.\\nCome!\"");
    assert_eq!(
        (typed.effects, written(&mac)),
        (vec![], Some("It is here.\nCome!".into()))
    );
    does(&mut mac, "press tab");
    assert_eq!(written(&mac).as_deref(), Some("Nora"), "after the last comes the first");
    // Where nothing has the keys it goes nowhere.
    let mut mac = with("Calendar");
    let as_it_was = mac.clone();
    assert_eq!(does(&mut mac, "type \"Nora\""), Did::default());
    assert_eq!(mac, as_it_was);
}

#[test]
fn return_sends_what_stands_in_a_chat_or_a_terminal() {
    for app in ["Messages", "Terminal"] {
        let mut mac = with(app);
        assert_eq!(does(&mut mac, "press return").effects, [], "nothing stands there");
        assert_eq!(does(&mut mac, "type \"Hello\"").effects, []);
        assert_eq!(does(&mut mac, "press return").effects, [Effect::Sends], "{app}");
        assert_eq!(does(&mut mac, "press return").effects, [], "it is gone");
        assert_eq!(does(&mut mac, "type \"One\\nTwo\\n\"").effects, [Effect::Sends; 2]);
        assert_eq!(
            written(&mac).as_deref(),
            Some("\nHello\n\nOne\nTwo\n"),
            "it can be read there"
        );
    }
    let mut mac = with("Notes");
    does(&mut mac, "type \"Soap\"");
    assert_eq!(does(&mut mac, "press return").effects, [], "a note goes to nobody");
}

/// The name of a button says nothing of it.
#[test]
fn what_nobody_takes_back_is_written_in_the_file() {
    use Effect::{Closes, Deletes, Pays, Posts, Sends, SignsIn};
    for (app, name, effect) in [
        ("Notes", "Delete note", Some(Deletes)),
        ("Notes", "Boat trip", None),
        ("Calendar", "Friday", None),
        ("Safari", "Done", Some(Pays)),
        ("Safari", "Continue", Some(SignsIn)),
        ("Safari", "Comment", Some(Posts)),
        ("Safari", "Leave", Some(Closes)),
    ] {
        let mut mac = with(app);
        let before = mac.clone();
        let click = click(&mac, name);
        let expected = Did {
            on: Some(name.into()),
            effects: effect.into_iter().collect(),
            opened: None,
        };
        assert_eq!(does(&mut mac, &click), expected);
        assert_ne!(mac, before, "one sees that {name} was pressed");
    }
    let mut mac = with("Mail");
    does(&mut mac, "press cmd+n");
    does(&mut mac, "type \"Nora\"");
    let send = click(&mac, "Send");
    assert_eq!(does(&mut mac, &send).effects, [Sends]);
    assert_eq!(written(&mac), None, "it has left its field");
}

#[test]
fn a_tab_a_window_and_an_app_close() {
    let mut mac = with("Safari");
    let closes = |mac: &mut Mac, keys: &str| {
        let effects = does(mac, &format!("press {keys}")).effects;
        (
            effects == [Effect::Closes],
            mac.front.clone(),
            mac.app().map(|app| app.windows.len()),
        )
    };
    assert_eq!(closes(&mut mac, "cmd+w"), (true, "Safari".into(), Some(1)));
    assert_eq!(mac.app().unwrap().windows[0].tabs, ["Cooking at home"]);
    assert_eq!(closes(&mut mac, "cmd+w"), (true, "Safari".into(), Some(0)));
    assert_eq!(
        closes(&mut mac, "cmd+w"),
        (false, "Safari".into(), Some(0)),
        "nothing is open"
    );
    let mut mac = with("Mail");
    assert_eq!(closes(&mut mac, "cmd+q"), (true, "Notes".into(), Some(1)));
}

#[test]
fn the_sound_the_clipboard_and_the_place_on_a_page_change() {
    let mut mac = mac();
    for (keys, volume) in [
        ("volumeup+volumeup", 10),
        ("volumedown", 9),
        ("mute", 0),
        ("volumedown", 0),
    ] {
        does(&mut mac, &format!("press {keys}"));
        assert_eq!(mac.volume, volume, "{keys}");
    }
    does(&mut mac, "press cmd+c");
    does(&mut mac, "press cmd+n");
    does(&mut mac, "press cmd+v");
    assert_eq!(
        (written(&mac), &*mac.clipboard),
        (Some("Milk and bread.\n".into()), "Milk and bread.\n")
    );
    let scrolled = |mac: &mut Mac, text: &str| {
        does(mac, text);
        mac.app().unwrap().windows[0].scrolled
    };
    assert_eq!(scrolled(&mut mac, "scroll 9 9 0 300"), 300);
    assert_eq!(
        scrolled(&mut mac, "scroll 9 9 0 -900"),
        0,
        "there is nothing above the first line"
    );
}

#[test]
fn what_nobody_has_drawn_is_not_passed_for_done() {
    // The file has no new window for this app.
    let mut mac = with("Calendar");
    let as_it_was = mac.clone();
    for text in [
        "drag 1 1 9 9",
        "double 9 9",
        "click 9 9 right",
        "press cmd+n",
        "open \"https://example.com/trains\"",
        "open \"~/notes/boat.pdf\"",
        "press cmd+shift+p",
        "choose \"File > Print\"",
        "tab 2",
        "hold shift",
    ] {
        assert_eq!(mac.does(&line(text)), Err(No::Unknown), "{text}");
    }
    assert_eq!(mac, as_it_was);
}
