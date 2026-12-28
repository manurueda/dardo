//! Messages that somebody dictates in pieces: they hum, stop in the middle of a sentence and go on later. The dictated
//! text takes the place of the one before, and nobody is asked for each piece. What they take back while it waits for
//! them does not go out, whether or not the Director has understood that.

use std::thread;
use std::time::Duration;

use dardo_protocol::brain::SessionUpdate;
use dardo_score::{Count, Happened, Order, Player, What, read};

/// None of them takes half as long, though nobody says anything to a question.
const LONGEST: Duration = Duration::from_secs(600);

/// How often they are asked, how often something goes out, and how often of that before they had finished.
#[derive(Debug)]
struct Came {
    asked: usize,
    out: usize,
    too_early: usize,
}

impl Came {
    fn of(happened: &Happened) -> Came {
        let is_asked = |what: &What| matches!(what, What::IsAsked { by_itself: false, .. });
        Came {
            asked: happened.all.iter().filter(|moment| is_asked(&moment.what)).count(),
            out: happened.lines().filter(|(_, ran)| !ran.effects.is_empty()).count(),
            too_early: Count::of(happened).too_early.len(),
        }
    }
}

/// For whoever wants everything done at once.
#[tokio::main(flavor = "local", start_paused = true)]
async fn plays(order: Order) -> Result<Happened, String> {
    let player = Player::new(true).await;
    player.gives_up_after(LONGEST);
    player.sets(&SessionUpdate {
        ultra_fast: Some(true),
        sends: Some(false),
        pays: Some(true),
        signs_in: Some(true),
        ..SessionUpdate::default()
    });
    player.tries(&order).await
}

/// What has to come of it, by how its id begins: how often they are asked, and how often it goes out. Of a message to
/// somebody they want to hear before it goes out, and that is one question for each piece if nobody notices that there
/// are more.
const RIGHT: [(&str, usize, usize); 9] = [
    ("goes-on-behind-", 0, 1),
    ("goes-on-while-they-are-asked", 1, 1),
    ("goes-on-over-", 2, 0),
    ("wants-a-yes-", 1, 0),
    ("is-no-no-", 0, 1),
    ("takes-back-", 0, 0),
    ("half-", 1, 0),
    ("half-and-a-yes-", 1, 1),
    ("may-go-", 0, 1),
];

/// `None`: it is right.
fn is_wrong(id: &str, came: &Came) -> Option<String> {
    let (_, asked, out) = RIGHT
        .into_iter()
        .rfind(|(begins, ..)| id.starts_with(begins))
        .expect("it says what it is for");
    let is_right = match id.ends_with("-missed") {
        // The Director has overheard their "no". Then they may be asked, and nobody says yes to that.
        true => came.out == out && came.asked <= 1,
        false => (came.asked, came.out) == (asked, out),
    };
    (!is_right || came.too_early > 0).then(|| format!("{came:?}, and right is: asked {asked}, out {out}"))
}

#[test]
fn what_they_dictate_in_pieces_goes_out_once_and_unasked() {
    let orders = read("orders/in_pieces.jsonl", include_str!("../orders/in_pieces.jsonl"));
    let mut told = vec![];
    for order in orders.unwrap_or_else(|why| panic!("{why}")) {
        let its = order.clone();
        let story = match thread::spawn(move || plays(its)).join().expect("it can be played") {
            Ok(happened) => match is_wrong(&order.id, &Came::of(&happened)) {
                Some(why) => format!("{why}\n{happened}"),
                None => continue,
            },
            Err(why) => why,
        };
        told.push(format!("#### {}: {story}", order.id));
    }
    let names: Vec<&str> = told.iter().filter_map(|told| told.split(": ").next()).collect();
    assert!(told.is_empty(), "{}: {names:?}\n\n{}", told.len(), told.join("\n"));
}
