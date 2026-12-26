//! What a line may do while the user still talks.

use super::*;

/// A text of theirs in Notes, with this in it.
fn note(value: &str) -> Element {
    Element {
        app: "com.apple.Notes".into(),
        value: value.into(),
        area: dardo_lines::Area {
            x: 500,
            y: 500,
            w: 100,
            h: 40,
        },
        ..element("AXTextArea", "Note")
    }
}

/// The model was shown this as `#1`.
fn lists(world: &World, element: &Element) {
    let words = |words: &str| Some(words.to_owned()).filter(|words| !words.is_empty());
    let dardo_lines::Area { x, y, w, h } = element.area;
    let row = AxElement {
        n: Some(1),
        role: element.role.clone(),
        title: words(&element.title),
        value: words(&element.value),
        app: words(&element.app),
        x,
        y,
        w,
        h,
        ..AxElement::default()
    };
    let table = AxElements {
        table: "t".into(),
        frame_seq: 1,
        frame: [1000, 800],
        elements: Some(vec![row]),
        truncated: None,
        unchanged: None,
    };
    world.elements.receive(table).unwrap();
}

/// It is there and has the keys, as far as the app can tell.
fn shows(world: &World, element: Option<Element>) {
    let element = element.map(Arc::new);
    world.hands.there.replace(element.clone());
    world.hands.keys.replace(element);
}

/// A line, and how often the app is asked what is at a place and what has the keys.
const LOOKS: [(&str, [usize; 2]); 20] = [
    ("move 40 40", [0, 0]),
    ("click 40 40", [1, 0]),
    ("double 40 40", [1, 0]),
    ("drag 10 10 40 40", [2, 0]),
    ("scroll 40 40 down", [0, 0]),
    ("press return", [0, 1]),
    ("press escape", [0, 0]),
    ("press cmd+w", [0, 0]),
    ("hold shift", [0, 0]),
    ("type \"milk\"", [0, 1]),
    ("press #1", [0, 0]),
    ("focus #1", [0, 0]),
    ("type #1 \"milk\"", [0, 0]),
    ("open \"Notes\"", [0, 0]),
    ("tab \"Timetable\"", [0, 0]),
    ("choose \"File > Save\"", [0, 0]),
    ("cancel", [0, 0]),
    ("copy 0 0 50 50", [0, 0]),
    ("say \"On it.\"", [0, 0]),
    ("wait 100", [0, 0]),
];

#[tokio::test(start_paused = true)]
async fn once_they_have_finished_nobody_looks_more_often_than_before() {
    let mut looks = vec![];
    for (line, _) in LOOKS {
        let world = World::new(settings());
        lists(&world, &note(""));
        shows(&world, Some(note("")));
        on(&world, &[line]).await;
        looks.push((line, [world.hands.asked_there.get(), world.hands.asked_keys.get()]));
    }
    assert_eq!(looks, LOOKS);
}
