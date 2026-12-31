//! A mailbox that goes on while the model answers.

use dardo_gate::Asks;
use dardo_picture::Picture;
use dardo_protocol::NotDone;
use futures_util::future::join;
use tokio::task::LocalSet;
use tokio::time::sleep;

use super::*;
use crate::testing::{HEIGHT, WIDTH, World, element, settings};

const THEN: [&str; 4] = ["Ada: lunch", "Grace: the bridge", "Nora: tickets", "Omar: a boat"];
const LATER: [&str; 5] = ["Theo: hello", THEN[0], THEN[1], THEN[2], THEN[3]];
/// Where the bins of the second row and of the third one are.
const SECOND: &str = "click 950 90";
const THIRD: &str = "click 950 150";

/// The newest mail on top, each 60 pixels high. `log`: how far a program is that
/// writes line after line beside them, on the same ground.
fn mailbox(world: &World, mails: &[&str], log: Option<usize>) -> Rc<Frame> {
    let (width, height) = (WIDTH as usize, HEIGHT as usize);
    let mut boxes = vec![];
    // Each letter has strokes of its own.
    let strokes = |x: usize, y: usize, words: &str| -> Vec<[usize; 4]> {
        let of_a_letter = |(n, letter): (usize, u8)| {
            let strokes = (0..5).filter(move |stroke| letter >> stroke & 1 == 1);
            strokes.map(move |stroke| [x + n * 12 + stroke * 2, y, 1, 10])
        };
        words.bytes().enumerate().flat_map(of_a_letter).collect()
    };
    if let Some(log) = log {
        let says = ["make", "main", "window", "2 warnings", "a boat", "ok", "done"];
        boxes.extend((0..20).flat_map(|line| strokes(500, line * 20 + 5, says[(line * 5 + log * 3) % says.len()])));
    }
    for (row, mail) in mails.iter().enumerate() {
        let y = row * 60 + 30;
        boxes.extend(strokes(20, y - 5, mail));
        boxes.extend([
            [943, y - 6, 14, 2],
            [945, y - 2, 2, 12],
            [953, y - 2, 2, 12],
            [945, y + 10, 10, 2],
        ]);
    }
    let mut rgb = vec![255; width * height * 3];
    for [x, y, w, h] in boxes {
        for line in y..y + h {
            rgb[(line * width + x) * 3..][..w * 3].fill(40);
        }
    }

    let jpeg = Picture { width, height, rgb }.to_jpeg(91);
    let mut frame = Frame::new(jpeg, WIDTH, HEIGHT, world.clock.now());
    frame.seq = world.ring.newest().map_or(0, |last| last.seq) + 1;
    world.ring.push(frame)
}

/// Under every place is this button.
fn world(button: &str, asks: Asks) -> World {
    let world = World {
        asks,
        ..World::new(settings())
    };
    world.hands.reacts.set(false);
    world.hands.there.replace(Some(element("AXButton", button).into()));
    world
}

/// The lines that ran of a reply, while something else happens.
async fn runs(world: &World, lines: &[&str], meanwhile: impl Future<Output = ()>) -> Vec<String> {
    let before = world.hands.ran().len();
    let (log, ()) = LocalSet::new().run_until(join(world.act(lines), meanwhile)).await;
    let ran = world.hands.ran().split_off(before);
    if ran.len() < lines.len() {
        let why = NotDone::StaleTarget.saying(ANOTHER_ROW);
        assert!(log[ran.len()].contains(&why), "{log:?}");
    }
    ran
}

async fn nothing() {}

#[tokio::test(start_paused = true)]
async fn what_cannot_be_taken_back_goes_to_the_row_that_the_model_saw() {
    let cases = [
        // Ada's is by now where Grace's was.
        ("Delete", Some(&THEN[..]), &LATER[..], false),
        ("Send", Some(&THEN), &LATER, false),
        ("Delete", Some(&THEN), &THEN, true),
        // To open another one costs nothing, and waits for nothing.
        ("Open", Some(&THEN), &LATER, true),
        // A rule wrote the line, or they did.
        ("Delete", None, &LATER, true),
    ];
    for (button, seen, now, does_run) in cases {
        let world = world(button, Asks::Never);
        let seen = seen.map(|mails| mailbox(&world, mails, None));
        world.rows.begin(seen.as_ref());
        mailbox(&world, now, None);
        let ran = runs(&world, &[SECOND], nothing()).await;
        assert_eq!(!ran.is_empty(), does_run, "{button} {now:?}");
    }
}

/// It ticks the box of a mail, and the bin that is for all that have a tick is
/// further up, where nothing changes.
#[tokio::test(start_paused = true)]
async fn all_places_of_a_reply_are_those_that_the_model_saw() {
    for (now, ran) in [(&LATER[..], 1), (&THEN, 2)] {
        let world = world("Mail", Asks::Never);
        world.rows.begin(Some(&mailbox(&world, &THEN, None)));
        mailbox(&world, now, None);
        let ticked = async {
            sleep(Duration::from_millis(2)).await;
            world.hands.there.replace(Some(element("AXButton", "Delete").into()));
        };
        let lines = ["click 40 90", "click 950 780"];
        assert_eq!(runs(&world, &lines, ticked).await, lines[..ran], "{now:?}");
    }
}

/// What it typed itself is no other row.
#[tokio::test(start_paused = true)]
async fn its_own_work_does_not_count() {
    let world = world("Send", Asks::Never);
    world
        .rows
        .begin(Some(&mailbox(&world, &["Ada: are you there?", "To: Ada"], None)));
    let typed = async {
        sleep(Duration::from_millis(2)).await;
        mailbox(&world, &["Ada: are you there?", "I am at the bar by now"], None);
    };
    let lines = ["type \"I am at the bar by now\"", SECOND];
    assert_eq!(runs(&world, &lines, typed).await, lines);
}

/// The list closes the gap of the first one.
#[tokio::test(start_paused = true)]
async fn the_second_of_a_reply_is_compared_with_what_the_first_left() {
    let world = world("Delete", Asks::Never);
    world.rows.begin(Some(&mailbox(&world, &THEN, None)));
    let gone = async {
        sleep(Duration::from_millis(2)).await;
        mailbox(&world, &[THEN[0], THEN[2], THEN[3]], None);
    };
    assert_eq!(runs(&world, &[SECOND, THIRD], gone).await, [SECOND]);
}

/// A mail comes in while they are asked. The line may be the first of its reply,
/// or have one before it.
#[tokio::test(start_paused = true)]
async fn their_yes_is_for_the_row_that_the_model_saw() {
    for (now, does_run) in [(&LATER[..], false), (&THEN, true)] {
        for first in [None, Some("press down")] {
            let world = world("Delete", Asks::First);
            world.user.thinks.set(Duration::from_secs(5));
            world.rows.begin(Some(&mailbox(&world, &THEN, None)));
            let comes = async {
                // One comes each second, also when nothing has changed.
                sleep(Duration::from_secs(1)).await;
                mailbox(&world, &THEN, None);
                sleep(Duration::from_secs(2)).await;
                mailbox(&world, now, None);
            };
            let lines: Vec<_> = first.into_iter().chain([SECOND]).collect();
            let ran = runs(&world, &lines, comes).await;
            assert_eq!(ran.len() == lines.len(), does_run, "{first:?} {now:?}");
            assert_eq!(world.user.asked.borrow().len(), 1);
        }
    }
}

/// A terminal lies over the list while it asks, and no picture comes. The next one
/// shows what the line before did.
#[tokio::test(start_paused = true)]
async fn an_answer_in_a_terminal_makes_no_other_row() {
    let world = world("Delete", Asks::First);
    world.user.thinks.set(Duration::from_secs(5));
    world.rows.begin(Some(&mailbox(&world, &THEN, None)));
    let answers = async {
        sleep(Duration::from_millis(4900)).await;
        mailbox(&world, &LATER, None);
    };
    let lines = ["press down", SECOND];
    assert_eq!(runs(&world, &lines, answers).await, lines);
}

#[tokio::test(start_paused = true)]
async fn what_moves_beside_a_row_costs_one_look() {
    let world = world("Delete", Asks::Never);
    let tries = [
        ((&THEN[..], 0), (&THEN[..], 1), false),
        ((&THEN, 1), (&THEN, 2), true),
        // It ran, and from here on all is as new.
        ((&THEN, 0), (&THEN, 1), false),
        ((&THEN, 1), (&LATER, 2), false),
        // Of these names none has stood still, and then one look more.
        ((&LATER, 2), (&LATER, 3), false),
        ((&LATER, 3), (&LATER, 4), true),
    ];

    for (n, (seen, now, does_run)) in tries.into_iter().enumerate() {
        world.rows.begin(Some(&mailbox(&world, seen.0, Some(seen.1))));
        mailbox(&world, now.0, Some(now.1));
        let ran = runs(&world, &[SECOND], nothing()).await;
        assert_eq!(!ran.is_empty(), does_run, "{n}");
        sleep(Duration::from_secs(2)).await;
    }
}

/// A tick in one row and the button of another: else each of them is a new one in turn.
#[tokio::test(start_paused = true)]
async fn two_rows_beside_what_moves_cost_a_look_each() {
    let mut came = vec![];
    let world = world("Mail", Asks::Never);
    for n in 0..4 {
        world.rows.begin(Some(&mailbox(&world, &THEN, Some(2 * n))));
        mailbox(&world, &THEN, Some(2 * n + 1));
        world.hands.there.replace(Some(element("AXButton", "Mail").into()));
        let ticked = async {
            sleep(Duration::from_millis(2)).await;
            world.hands.there.replace(Some(element("AXButton", "Delete").into()));
        };
        let lines = ["click 40 30", SECOND];
        came.push(runs(&world, &lines, ticked).await.len() == lines.len());
        sleep(Duration::from_secs(2)).await;
    }
    assert_eq!(
        came,
        [false, false, true, false],
        "it ran, and from here on all is as new"
    );
}
