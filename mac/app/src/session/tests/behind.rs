//! Dardo works in an app behind the windows of the user, who goes on with theirs.

use super::*;

/// Of the chat, where the editor has one of its own.
const SEND: Rect = Rect::new(20.0, 20.0, 40.0, 20.0);
const WINDOW: u32 = 2;

impl World {
    /// The editor is in front and covers the chat. Each has a button at the same place, that of the user first.
    async fn with_a_chat(change: impl FnOnce(&mut Settings)) -> (World, [Arc<FakeElement>; 2]) {
        let mut world = World::new(|settings| {
            settings.mode = Mode::Background;
            change(settings);
        });
        let element = |role| FakeElement::new(role).of(CHAT);
        let send = element("AXButton").titled("Send").placed(SEND).doing(&["AXPress"]);
        let window = element("AXWindow").placed(SCREEN).around(std::slice::from_ref(&send));
        let chat = element("AXApplication").with("AXWindows", Attribute::Elements(vec![window]));
        world.desk.describe(CHAT, chat);
        world.desk.open_window(WINDOW, CHAT, SCREEN);
        let save = world.describe_editor();
        world
            .workspace
            .knows("chat", Place::App("/Applications/Chat.app".into()));
        world.workspace.opens_in(CHAT, "Chat");
        world.covers();
        world.seen().await;
        (world, [save, send])
    }

    /// The window of the user comes to lie over all others.
    fn covers(&self) {
        self.desk.close_window(1);
        self.desk.open_window(1, EDITOR, SCREEN);
        self.desk.bring_forward(EDITOR);
    }

    /// The eyes have turned to the chat, and the first picture of it is there.
    fn shows_the_chat(&self) {
        let chat = self.desk.apps().into_iter().find(|app| app.pid == CHAT).unwrap();
        let process = self.desk.process(CHAT).unwrap();
        assert!(self.eyes.send(Seen::Bound(chat, process)).is_ok());
        let shot = Shot {
            jpeg: b"the chat".into(),
            mapping: Mapping {
                width: 200,
                height: 100,
                display: 1,
                area: SCREEN,
            },
            windows: Some(1),
            changed: Some([0, 0, 200, 100]),
            captured: Instant::now(),
        };
        assert!(self.eyes.send(Seen::Shot(shot)).is_ok());
    }

    /// The number of the next picture that the brain gets, and the app that it is of.
    async fn pictured(&mut self) -> (u32, Option<String>) {
        self.until(|message| match event(message) {
            Some(ClientEvent::FrameMeta(picture)) => Some((picture.seq as u32, picture.app)),
            _ => None,
        })
        .await
    }

    async fn asks(&mut self, query: Value) -> Vec<Option<String>> {
        self.says(ev::AX_QUERY, query);
        let found = self.found().await.elements.into_iter();
        found.map(|element| element.title).collect()
    }
}

/// Until now the pictures were of all of the screen. There the chat was not, and a click for it pressed what lay over it.
#[tokio::test(flavor = "local")]
async fn what_their_window_covers_is_seen_and_gets_the_clicks() {
    let (mut world, [save, send]) = World::with_a_chat(|_| {}).await;
    world.line("c_1", "open \"Chat\"");
    assert_eq!(told!(world, Told::LooksInto(app) => app), CHAT);
    // One of the screen was on its way, and shows nothing of the chat.
    world.shows(b"from before");
    world.shows_the_chat();
    let (number, app) = world.pictured().await;
    assert_eq!((number, app.as_deref()), (2, Some("Chat")));
    let result = world.result().await;
    assert!(result.ok, "the picture comes first, and then what the line did");

    let place = json!({"x": 20, "y": 15, "frame_seq": number});
    let names = world.asks(json!({"query_id": "q_1"})).await;
    assert!(
        names.contains(&Some("Send".into())) && !names.contains(&Some("Save".into())),
        "{names:?}"
    );
    assert_eq!(
        world.asks(json!({"query_id": "q_2", "at": place})).await,
        [Some("Send".into())]
    );

    world.lines(json!([{"cmd_id": "c_2", "line": "click 20 15", "frame_seq": number}]));
    assert!(world.result().await.ok);
    assert_eq!((send.done(), save.done()), (vec!["AXPress".into()], vec![]));
    assert_eq!(world.sent.sent(), [], "nothing of the user's was touched");
    assert_eq!(
        world.desk.active().map(|app| app.pid),
        Some(EDITOR),
        "nor went to the back"
    );

    // A place in a picture of the screen is what lies there.
    world.line("c_3", "click 20 15");
    assert!(world.result().await.ok);
    assert_eq!((send.done().len(), save.done().len()), (1, 1));
}

/// They click into their own window while it works in one that they could see until then.
#[tokio::test(flavor = "local")]
async fn a_window_that_comes_to_lie_over_it_later_hides_nothing() {
    let (mut world, _) = World::with_a_chat(|_| {}).await;
    world.desk.close_window(1);
    world.line("c_1", "click 20 15");
    assert!(world.result().await.ok);
    let mut told = std::iter::from_fn(|| world.told.try_recv().ok());
    assert!(
        !told.any(|told| matches!(told, Told::LooksInto(_))),
        "nothing covers it"
    );
    world.covers();
    assert_eq!(told!(world, Told::LooksInto(app) => app), CHAT, "without another line");
}

/// The pictures can be led there between two lines too, and the next one finds them on their way. If it ended before the
/// first came, the model would go on with the window of the user.
#[tokio::test(flavor = "local")]
async fn a_line_ends_after_the_first_picture_of_there_whoever_led_them() {
    let (mut world, _) = World::with_a_chat(|_| {}).await;
    world.desk.close_window(1);
    world.line("c_1", "click 20 15");
    assert!(world.result().await.ok);
    world.covers();
    told!(world, Told::LooksInto(_) => ());
    world.line("c_2", "press cmd+a");
    sleep(Duration::from_millis(400)).await;
    world.shows_the_chat();
    assert_eq!(
        world.pictured().await.1.as_deref(),
        Some("Chat"),
        "before the line ends"
    );
    assert!(world.result().await.ok);
    world.line("c_3", "press cmd+c");
    assert!(world.result().await.ok, "that one waits for none");
}

/// The next thing that they ask is about what they have in front of them.
#[tokio::test(flavor = "local")]
async fn the_pictures_come_back_once_it_is_through() {
    let (mut world, _) = World::with_a_chat(|_| {}).await;
    world.line("c_1", "open \"Chat\"");
    told!(world, Told::LooksInto(_) => ());
    world.shows_the_chat();
    world.result().await;
    assert!(world.session.looks_behind());
    world.says(ev::LIVE_ACTIVITY, json!({"who": "agent", "active": false}));
    told!(world, Told::LooksBack => ());
    world.session.is_shown(Shows::Display(1));
    // The last one of the chat was on its way.
    world.shows_the_chat();
    world.shows(b"theirs");
    assert_eq!(world.pictured().await, (3, None));
}

/// Its last window has closed, or it has ended: there is nothing to tell the user, who sees their own.
#[tokio::test(flavor = "local")]
async fn when_there_is_nothing_left_of_it_they_see_the_screen_again() {
    let (mut world, _) = World::with_a_chat(|_| {}).await;
    world.line("c_1", "open \"Chat\"");
    told!(world, Told::LooksInto(_) => ());
    world.shows_the_chat();
    world.result().await;
    world.desk.close_window(WINDOW);
    let lost = Seen::Lost {
        why: Lost::NoWindow,
        again: true,
    };
    assert!(world.eyes.send(lost).is_ok());
    let is_back =
        told!(world, told @ (Told::LooksBack | Told::Sees(Sees::Lost { .. })) => matches!(told, Told::LooksBack));
    assert!(is_back, "they hear of nothing that is lost");
}

/// They ask for something, and are in another app by the time the first key comes.
#[tokio::test(flavor = "local")]
async fn the_first_keys_go_to_the_app_that_they_had_in_front_when_they_asked() {
    for is_task in [false, true] {
        let mut world = World::new(|settings| settings.mode = Mode::Background);
        world.seen().await;
        if is_task {
            world.task(1, "active");
            told!(world, Told::Task(_) => ());
        } else {
            world.says(ev::ORDER_BEGAN, json!({"at": 1.0, "said": "undo that"}));
            told!(world, Told::Began(_) => ());
        }
        world.desk.bring_forward(CHAT);
        assert_eq!(world.gets_keys().await, To::Process(EDITOR), "{is_task}");
    }
}

/// With their mouse everything comes to the front, and with one app only the pictures are of that one anyway.
#[tokio::test(flavor = "local")]
async fn only_what_works_behind_them_leads_the_pictures_away() {
    for (mode, only_app) in [(Mode::Drive, None), (Mode::Background, Some("Chat"))] {
        let (mut world, _) = World::with_a_chat(|settings| {
            settings.mode = mode;
            settings.only_app = only_app.map(Into::into);
        })
        .await;
        world.line("c_1", "click 20 15");
        world.result().await;
        sleep(Duration::from_millis(700)).await;
        let mut told = std::iter::from_fn(|| world.told.try_recv().ok());
        assert!(!told.any(|told| matches!(told, Told::LooksInto(_))), "{mode:?}");
    }
}
