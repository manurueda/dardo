//! The app without a brain. The tests say what one would say to it, and hear what it answers and when: that is all that
//! a brain ever knows of the Mac.

use dardo_kernel::Job;
use dardo_kernel::connection::Connection;
use dardo_protocol::Mode;
use dardo_protocol::brain::{ClientEvent, Incoming, Platform, encode_brain};
use serde_json::Value;
use tokio::time::Instant;

use super::*;

struct World {
    app: Rc<App>,
    diary: Rc<Diary>,
    brain: Connection,
    start: Instant,
    _work: Job<()>,
}

impl World {
    /// An order goes on, and this is what it says.
    fn new(order: Order) -> World {
        let mac = Mac::read("orders/mac.json", include_str!("../../orders/mac.json")).unwrap();
        let (brain, app) = Connection::pair();
        let diary = Rc::<Diary>::default();
        let theirs = App::open(mac, diary.clone(), app.told);
        theirs.begins(Rc::new(order)).unwrap();
        World {
            _work: Job::spawn(theirs.clone().work(app.heard)),
            app: theirs,
            diary,
            brain,
            start: Instant::now(),
        }
    }

    fn tells(&self, kind: &str, data: Value) {
        let event = encode_brain(kind, "evt_1", "s_1", 0.0, &data).unwrap();
        self.brain.told.send(Message::Text(event)).unwrap();
    }

    fn sends(&self, id: &str, line: &str) {
        self.tells(ev::COMMANDS, json!({"cmds": [{"cmd_id": id, "line": line}]}));
    }

    /// What the app says next that `reads` wants to hear of, and after how many milliseconds.
    async fn hears<T>(&mut self, reads: impl Fn(ClientEvent) -> Option<T>) -> (u128, T) {
        loop {
            let message = self.brain.heard.recv().await.expect("the app is there");
            let Message::Text(text) = message else { continue };
            if let Some(told) = reads(Incoming::parse(&text).unwrap().event) {
                return (self.start.elapsed().as_millis(), told);
            }
        }
    }

    /// How the next line ends.
    async fn ends(&mut self) -> (u128, (String, Option<String>)) {
        let result = |event| match event {
            ClientEvent::CommandResults(mut ran) => ran.results.pop(),
            _ => None,
        };
        let (at, result) = self.hears(result).await;
        assert_eq!(result.ok, result.error.is_none());
        (at, (result.cmd_id, result.error))
    }

    /// What it finds for a question, by their names.
    async fn finds(&mut self, query: Value) -> Vec<String> {
        let mut asked = json!({"query_id": "ax_1"});
        asked
            .as_object_mut()
            .unwrap()
            .extend(query.as_object().unwrap().clone());
        self.tells(ev::AX_QUERY, asked);
        let found = |event| match event {
            ClientEvent::AxResult(found) => Some(found.elements),
            _ => None,
        };
        let found = self.hears(found).await.1;
        found.into_iter().filter_map(|element| element.title).collect()
    }

    fn told(&self) -> Vec<String> {
        let told = self.diary.tells("").to_string();
        told.lines().skip(1).map(|line| line.trim_start().into()).collect()
    }
}

fn in_calendar() -> Order {
    Order {
        front: "Calendar".into(),
        ..Order::default()
    }
}

#[tokio::test(flavor = "local", start_paused = true)]
async fn it_opens_a_session_tells_its_state_and_shows_its_screen() {
    let mut world = World::new(Order::default());
    let asked = |event| match event {
        ClientEvent::SessionCreate(asked) => Some(asked),
        _ => None,
    };
    let asked = world.hears(asked).await.1;
    assert_eq!((asked.mode, asked.platform), (Mode::Drive, Some(Platform::Macos)));
    let can = asked.capabilities.unwrap();
    for what in ["ax.query", "countdown", "undo"] {
        assert!(can.iter().any(|it| it == what), "{what}");
    }
    let picture = |event| match event {
        ClientEvent::FrameMeta(details) => Some(details.seq),
        _ => None,
    };
    assert_eq!(world.hears(picture).await, (0, 1));
    let state = |event| match event {
        ClientEvent::ClientState(state) => Some((state.frontmost_app, state.ax_focus.map(|focus| focus.title))),
        _ => None,
    };
    let notes = (Some("Notes".to_owned()), Some("Note".to_owned()));
    assert_eq!(world.hears(state).await, (0, notes.clone()));
    assert_eq!(world.hears(state).await, (500, notes));
}

#[tokio::test(flavor = "local", start_paused = true)]
async fn lines_that_nobody_wants_any_more_go_back() {
    let mut world = World::new(Order::default());
    let line = |id: &str, line: &str| json!({"cmds": [{"cmd_id": id, "line": line, "keeps": "everything"}]});
    world.tells(ev::COMMANDS, line("c_1", "open \"Mail\""));
    world.tells(ev::COMMANDS, line("c_2", "press cmd+w"));
    world.tells(ev::COMMANDS, line("c_3", "press volumeup"));
    let undoes = json!({"cmds": [{"cmd_id": "c_4", "line": "", "undoes": ["c_1", "c_3"], "untouched": true}]});
    world.tells(ev::COMMANDS, undoes);
    let only_after = Some("only_after_the_end: unknown".to_owned());
    assert_eq!(world.ends().await, (100, ("c_1".into(), None)));
    assert_eq!(
        world.ends().await,
        (100, ("c_2".into(), only_after)),
        "it refuses at once"
    );
    assert_eq!(world.ends().await, (200, ("c_3".into(), None)));
    let taken = |event| match event {
        ClientEvent::CommandResults(ran) => ran.results[0].observed.clone(),
        _ => None,
    };
    let (at, observed) = world.hears(taken).await;
    let went_back = |line: &str, what: &str| json!({"lines": [line], "what": what, "became": "back"});
    let expected = json!([went_back("c_3", "level"), went_back("c_1", "front")]);
    assert_eq!((at, &observed["taken"]), (300, &expected));
    assert_eq!((&*world.app.mac().front, world.app.mac().volume), ("Notes", 8));
    assert_eq!(
        world.told()[1..],
        [
            "100 runs press cmd+w: only_after_the_end: unknown",
            "100 runs press volumeup: ok",
            "200 puts back open \"Mail\" and press volumeup: level back, front back"
        ]
    );
}

#[tokio::test(flavor = "local", start_paused = true)]
async fn a_line_is_done_then_answered_and_then_seen() {
    let mut world = World::new(in_calendar());
    let new_one = |event| match event {
        ClientEvent::FrameMeta(details) => details.changed_rect.filter(|area| !area.is_empty()),
        _ => None,
    };
    world.hears(new_one).await;
    world.sends("c_1", "click 220 100");
    world.sends("c_2", "press volumeup");
    assert_eq!(world.ends().await, (100, ("c_1".into(), None)));
    assert_eq!(world.ends().await, (200, ("c_2".into(), None)));
    assert_eq!((world.hears(new_one).await.0, world.hears(new_one).await.0), (350, 450));
    assert_eq!(
        world.told(),
        [
            "0 runs click 220 100 on \"Thursday\": ok",
            "100 runs press volumeup: ok"
        ]
    );
    assert_eq!((world.app.mac().volume, world.app.is_busy()), (9, false));
}

#[tokio::test(flavor = "local", start_paused = true)]
async fn one_that_does_not_work_says_why() {
    let mut world = World::new(Order {
        fails: Some(2),
        ..in_calendar()
    });
    for (line, why) in [
        ("click 220 100", None),
        ("press cmd+q", Some("it did not work")),
        ("open \"Chess\"", Some("open_not_found")),
        ("press volumeup", None),
    ] {
        world.sends("c_1", line);
        assert_eq!(world.ends().await.1.1.as_deref(), why, "{line}");
    }
    assert!(
        world.app.mac().app().is_some_and(|app| app.windows.len() == 1),
        "nothing has closed"
    );
    assert_eq!(world.app.failed(), None);
    world.sends("c_1", "drag 1 1 9 9");
    assert!(world.ends().await.1.1.is_some());
    let why = "nobody has drawn what comes of this line: drag 1 1 9 9";
    assert_eq!(world.app.failed().as_deref(), Some(why));
}

/// The brain waits for none of the answers.
#[tokio::test(flavor = "local", start_paused = true)]
async fn a_label_at_rest_ends_the_line_that_runs_and_those_after_it() {
    let mut world = World::new(in_calendar());
    world.sends("c_1", "click 220 100");
    world.sends("c_2", "press volumeup");
    sleep(Duration::from_millis(50)).await;
    world.tells(ev::LABEL_UPDATED, json!({"label": "Listening"}));
    sleep(Duration::from_millis(500)).await;
    world.sends("c_3", "press volumeup");
    assert_eq!(world.ends().await, (650, ("c_3".into(), None)));
    assert_eq!(world.told()[0], "0 runs click 220 100 on \"Thursday\": broken off");
}

#[tokio::test(flavor = "local", start_paused = true)]
async fn they_say_yes_in_their_time_and_what_goes_by_itself_goes_without_them() {
    let asks = |by_itself: bool| {
        let id = "ask_1";
        json!({"confirm_id": id, "summary": "Send it?", "countdown_s": 60.0, "by_itself": by_itself})
    };
    let yes = |event| match event {
        ClientEvent::ConfirmReply(reply) => Some(reply.approved),
        _ => None,
    };
    for (says, by_itself, at) in [(Some(1500), false, 1500), (None, true, 3000), (Some(500), true, 500)] {
        let mut world = World::new(Order {
            yes: says,
            ..Order::default()
        });
        world.tells(ev::CONFIRM_REQUEST, asks(by_itself));
        assert_eq!(world.hears(yes).await, (at, true));
    }
    // While they talk nobody counts, and once it is over nobody answers.
    let mut world = World::new(Order::default());
    world.tells(ev::CONFIRM_REQUEST, asks(true));
    world.tells(ev::LIVE_ACTIVITY, json!({"who": "user", "active": true}));
    // It counts every 20 ms, and this is between two of them.
    sleep(Duration::from_millis(10_010)).await;
    world.tells(ev::LIVE_ACTIVITY, json!({"who": "user", "active": false}));
    assert_eq!(world.hears(yes).await, (13_000, true));
    world.tells(ev::CONFIRM_REQUEST, asks(false));
    sleep(Duration::from_secs(60)).await;
    assert!(world.app.is_busy(), "nobody answers");
    world.tells(ev::LABEL_UPDATED, json!({"label": "Working"}));
    sleep(Duration::from_millis(1)).await;
    world.tells(ev::LABEL_UPDATED, json!({"label": "Listening"}));
    sleep(Duration::from_millis(1)).await;
    world.tells(ev::LIVE_TRANSCRIPT, json!({"role": "agent", "text": "", "final": true}));
    sleep(Duration::from_millis(1)).await;
    assert!(!world.app.is_busy());
}

#[tokio::test(flavor = "local", start_paused = true)]
async fn it_finds_what_the_brain_looks_for() {
    let mut world = World::new(in_calendar());
    assert_eq!(world.finds(json!({"front": true})).await.len(), 6);
    assert_eq!(
        world.finds(json!({"at": {"x": 220, "y": 100, "frame_seq": 1}})).await,
        ["Thursday"]
    );
    assert_eq!(world.finds(json!({"opens": "terminal"})).await, ["Terminal"]);
    for (nothing, why) in [
        (json!({"focus": true}), "nothing has the keys"),
        (json!({"opens": "Chess"}), "there is no such app"),
        (json!({"menus": true}), "no app has menus"),
        (json!({"chooses": "File > Save"}), "nor what is in one"),
        (json!({"unread": true}), "no program keeps a text waiting"),
    ] {
        assert!(world.finds(nothing).await.is_empty(), "{why}");
    }
}

#[tokio::test(flavor = "local", start_paused = true)]
async fn it_writes_down_what_they_are_told() {
    let world = World::new(Order::default());
    world.tells(ev::SAY, json!({"text": "On it."}));
    world.tells(ev::ERROR, json!({"code": "failed", "message": "It is not there."}));
    let plan = json!({
        "steps": ["Find it", "Send it", "Archive it"], "done": 1, "skipped": [{"step": 2, "why": "no"}],
    });
    world.tells(ev::PLAN_UPDATED, plan);
    world.tells(
        ev::LIVE_TRANSCRIPT,
        json!({"role": "agent", "text": "Hello.", "final": true}),
    );
    let over = json!({"at": 1.0, "said": "Send it", "by": "voice", "did": [], "ended": "went on", "took_ms": 5});
    world.tells(ev::ORDER_ENDED, over);
    sleep(Duration::from_millis(1)).await;
    let expected = [
        "0 they are told \"On it.\"",
        "0 they are told \"It is not there.\"",
        "0 they are told \"Find it (done), Send it (now), Archive it (skipped)\"",
        "0 they are told \"Hello.\"",
        "0 over, went on: \"Send it\"",
    ];
    assert_eq!(world.told(), expected);
    // What the brain could not read, the test has to know.
    world.tells(ev::ERROR, json!({"code": "bad_event", "message": "unknown event"}));
    sleep(Duration::from_millis(1)).await;
    assert_eq!(world.app.failed().as_deref(), Some("unknown event"));
}
