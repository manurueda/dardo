//! Dardo works in an app behind the windows of the user, who goes on with theirs.

use std::pin::pin;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::task::{Context, Wake, Waker};

use super::*;

/// Of the chat, where the editor has one of its own.
const SEND: Rect = Rect::new(20.0, 20.0, 40.0, 20.0);
const WINDOW: u32 = 2;
const MAIL: i32 = 13;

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

    /// What the brain hears until a line is over, in its order: in which app it works that they do not see, why the
    /// newest picture shows nothing of it, what each picture is of, and what came of the line.
    async fn hears(&mut self) -> Vec<String> {
        let (mut heard, mut works_in) = (vec![], None);
        loop {
            match self.until(event).await {
                // It says the same again twice a second.
                ClientEvent::ClientState(state) if state.works_in != works_in => {
                    works_in = state.works_in;
                    let now = works_in.as_ref().map_or("in front".into(), |there| {
                        let why = there.unseen.map(|why| format!(" {why:?}"));
                        format!("in {}{}", there.app, why.unwrap_or_default())
                    });
                    // One of those comes in the middle of a line now and then, before the app has looked for a window.
                    if heard.last().is_some_and(|last| now.starts_with(&format!("{last} "))) {
                        heard.pop();
                    }
                    heard.push(now);
                }
                ClientEvent::FrameMeta(picture) => {
                    heard.push(format!("sees {}", picture.app.as_deref().unwrap_or("the screen")));
                }
                ClientEvent::CommandResults(mut results) => {
                    let result = results.results.pop().unwrap();
                    heard.push(result.error.unwrap_or("ok".into()));
                    return heard;
                }
                _ => {}
            }
        }
    }

    /// It works in the chat, and the brain sees that. The number of that picture.
    async fn works_in_the_chat(&mut self) -> u32 {
        self.line("c_0", "open \"Chat\"");
        told!(self, Told::LooksInto(_) => ());
        self.shows_the_chat();
        let (number, _) = self.pictured().await;
        assert!(self.result().await.ok);
        number
    }

    /// They ask for something, which begins a task or not.
    async fn asks_for(&mut self, is_task: bool) {
        if is_task {
            self.task(1, "active");
            told!(self, Told::Task(_) => ());
        } else {
            self.says(ev::ORDER_BEGAN, json!({"at": 1.0, "said": "undo that"}));
            told!(self, Told::Began(_) => ());
        }
    }

    /// Where the pictures are sent in the time of some looks.
    async fn pictures_go(&mut self) -> Vec<String> {
        sleep(Duration::from_millis(1200)).await;
        let told = std::iter::from_fn(|| self.told.try_recv().ok());
        let goes = told.filter_map(|told| match told {
            Told::LooksAt(display) => Some(format!("to display {display}")),
            Told::LooksInto(app) => Some(format!("into app {app}")),
            Told::LooksBack => Some("back".into()),
            _ => None,
        });
        goes.collect()
    }

    /// The eyes have turned to the screen, and the first picture of it is there.
    fn shows_theirs(&self) {
        self.session.is_shown(Shows::Display(1));
        self.shows(b"theirs");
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
    told!(world, Told::LooksAt(_) => ());
    world.shows_theirs();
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

/// A message is sent, and its window closes with that. The eyes say nothing then, and what the user looks at is no
/// answer: who takes it for one sends the message again, or presses what is theirs.
#[tokio::test(flavor = "local")]
async fn once_its_last_window_has_closed_the_brain_knows_and_presses_nothing_of_theirs() {
    let (mut world, [save, send]) = World::with_a_chat(|_| {}).await;
    world.works_in_the_chat().await;
    let desk = world.desk.clone();
    world.sent.after(1, move || desk.close_window(WINDOW));
    world.line("c_1", "press return");
    told!(world, Told::LooksBack => ());
    world.shows_theirs();
    assert_eq!(world.hears().await, ["in Chat Gone", "sees the screen", "ok"]);
    assert_eq!(world.pictures_go().await, Vec::<String>::new(), "told once");
    world.lines(json!([{"cmd_id": "c_2", "line": "click 20 15", "frame_seq": 3}]));
    let refused = world.result().await.error.unwrap();
    assert!(refused.starts_with("stale_target: "), "{refused}");
    assert_eq!((save.done().len(), send.done().len()), (0, 0));
    world.sent.sent();
    world.line("c_3", "press cmd+n");
    assert!(world.result().await.ok, "the keys are for the chat still");
    assert!(world.sent.sent().iter().all(|(_, to)| *to == To::Process(CHAT)));
    // It has another one, and theirs lies over that, too.
    world.desk.open_window(WINDOW, CHAT, SCREEN);
    world.covers();
    told!(world, Told::LooksInto(_) => ());
    world.shows_the_chat();
    world.line("c_4", "press cmd+a");
    let heard = world.hears().await;
    assert_eq!(heard[heard.len() - 3..], ["in Chat", "sees Chat", "ok"], "{heard:?}");
}

/// Before the eyes have found it.
#[tokio::test(flavor = "local")]
async fn a_window_that_closes_at_once_is_gone_as_well() {
    let (mut world, _) = World::with_a_chat(|_| {}).await;
    world.line("c_1", "open \"Chat\"");
    told!(world, Told::LooksInto(_) => ());
    world.desk.close_window(WINDOW);
    told!(world, Told::LooksBack => ());
    world.shows_theirs();
    let heard = world.hears().await;
    assert_eq!(heard, ["in Chat NoFrame", "in Chat Gone", "sees the screen", "ok"]);
}

/// What it opens is on another desktop when an app of theirs has this one to itself.
#[tokio::test(flavor = "local")]
async fn while_it_shows_no_window_here_nothing_of_theirs_is_pressed() {
    let (mut world, [save, _]) = World::with_a_chat(|_| {}).await;
    world.desk.close_window(WINDOW);
    world.line("c_1", "open \"Chat\"");
    assert_eq!(world.hears().await, ["in Chat NoWindow", "ok"]);
    world.line("c_2", "click 20 15");
    let refused = world.result().await.error.unwrap();
    assert!(refused.starts_with("stale_target: "), "{refused}");
    // A control that is listed is as much theirs as its place.
    let listed = world.asks(json!({"query_id": "q_1"})).await;
    assert!(listed.contains(&Some("Save".into())), "{listed:?}");
    assert_eq!(world.pictures_go().await, Vec::<String>::new());
    assert!(save.done().is_empty());
    // To work in theirs it says so.
    let editor = Place::App("/Applications/Editor.app".into());
    world.workspace.knows("editor", editor);
    world.workspace.opens_in(EDITOR, "Editor");
    world.line("c_3", "open \"Editor\"");
    assert!(world.result().await.ok);
    world.line("c_4", "click 20 15");
    assert!(world.result().await.ok);
    assert_eq!(save.done(), ["AXPress"]);
}

/// The menu of an icon, or an icon on the desktop: it is no window, and they see it where it was pressed.
#[tokio::test(flavor = "local")]
async fn what_is_on_the_screen_without_a_window_goes_on_there() {
    let (mut world, _) = World::with_a_chat(|_| {}).await;
    const CLOCK: i32 = 40;
    world.desk.open_app(CLOCK, "Clock", "org.example.clock");
    world.desk.float_window(9, CLOCK, Rect::new(0.0, 0.0, 60.0, 60.0));
    world.desk.bring_forward(EDITOR);
    for id in ["c_1", "c_2"] {
        world.line(id, "click 5 5");
        assert_eq!(world.hears().await, ["in Clock", "ok"], "{id}");
    }
    let sent = world.sent.sent();
    assert!(sent.iter().all(|(_, to)| *to == To::Process(CLOCK)), "{sent:?}");
}

/// macOS takes its time now and then, and so does an app until it has said where its password fields are.
#[tokio::test(flavor = "local")]
async fn while_its_first_picture_is_on_its_way_the_brain_knows_that() {
    let (mut world, [save, _]) = World::with_a_chat(|_| {}).await;
    world.line("c_1", "open \"Chat\"");
    told!(world, Told::LooksInto(_) => ());
    // Now and then it says where it works before it has looked for a window there.
    let has_looked = |state: &ClientState| state.works_in.as_ref().is_some_and(|there| there.unseen.is_some());
    let state = world.state(has_looked).await;
    assert_eq!(state.works_in.unwrap().unseen, Some(Unseen::NoFrame));
    sleep(Duration::from_millis(1500)).await;
    world.shows_the_chat();
    let heard = world.hears().await;
    assert_eq!(heard[heard.len() - 3..], ["in Chat", "sees Chat", "ok"], "{heard:?}");
    assert!(save.done().is_empty());
}

/// macOS lists a window, and shows it to nobody. Without this they would look for it again and again, and see nothing
/// else.
#[tokio::test(flavor = "local")]
async fn one_that_the_eyes_do_not_find_is_not_looked_for_again() {
    let (mut world, _) = World::with_a_chat(|_| {}).await;
    world.line("c_1", "open \"Chat\"");
    told!(world, Told::LooksInto(_) => ());
    let lost = Seen::Lost {
        why: Lost::NoWindow,
        again: true,
    };
    assert!(world.eyes.send(lost).is_ok());
    let is_back =
        told!(world, told @ (Told::LooksBack | Told::Sees(Sees::Lost { .. })) => matches!(told, Told::LooksBack));
    assert!(is_back, "they hear of nothing that is lost");
    world.shows_theirs();
    assert_eq!(world.hears().await, ["in Chat NoFrame", "sees the screen", "ok"]);
    assert_eq!(world.pictures_go().await, Vec::<String>::new());
    world.line("c_2", "click 20 15");
    assert!(!world.result().await.ok, "it has none of it still");
}

/// Two displays: they read the chat on the second one, with the pointer there, and the editor on the first has the keys. No
/// line has gone anywhere.
#[tokio::test(flavor = "local")]
async fn a_question_leaves_the_pictures_on_the_display_that_they_look_at() {
    for is_task in [false, true] {
        let mut world = with_two_displays(Mode::Background).await;
        world.desk.point(Point::new(500.0, 50.0));
        world.session.is_shown(Shows::Display(2));
        world.shows_of(2, BESIDE, b"the chat");
        world.pictured().await;
        world.asks_for(is_task).await;
        assert_eq!(world.pictures_go().await, Vec::<String>::new(), "a task: {is_task}");
        // The first keys go to the editor all the same. They do not see it there, so the pictures are of that alone.
        world.line("c_1", "press cmd+a");
        assert_eq!(told!(world, Told::LooksInto(app) => app), EDITOR);
    }
}

/// The pictures were of the other display, and they have moved the pointer since.
#[tokio::test(flavor = "local")]
async fn what_they_have_before_them_is_seen_with_all_of_their_display() {
    let mut world = with_two_displays(Mode::Background).await;
    world.desk.point(Point::new(100.0, 50.0));
    world.session.is_shown(Shows::Display(2));
    world.shows_of(2, BESIDE, b"the chat");
    world.pictured().await;
    world.line("c_1", "press cmd+a");
    assert_eq!(told!(world, Told::LooksAt(display) => display), 1);
}

/// The app that has the keys shows its window under that of another one, as after a click on the desktop. Nobody named it.
#[tokio::test(flavor = "local")]
async fn a_question_opens_no_window_that_they_have_covered() {
    for is_task in [false, true] {
        let (mut world, _) = World::with_a_chat(|_| {}).await;
        world.desk.bring_forward(CHAT);
        world.asks_for(is_task).await;
        assert_eq!(world.pictures_go().await, Vec::<String>::new(), "a task: {is_task}");
    }
}

/// Where the chat has something they see a window of their own.
#[tokio::test(flavor = "local")]
async fn no_arrow_and_no_drawing_shows_over_their_window_for_what_lies_behind_it() {
    let (mut world, [_, send]) = World::with_a_chat(|_| {}).await;
    let number = world.works_in_the_chat().await;
    let check = |seq: u32| json!({"cmd_id": "c_1", "target": {"x": 20, "y": 15}, "frame_seq": seq});
    world.says(ev::SAFETY_STARTED, check(number));
    let looked = json!({"shape": "rect", "x": 10, "y": 20, "w": 30, "h": 40, "ttl_ms": 1200});
    world.says(ev::INK_DRAW, looked);
    world.lines(json!([
        {"cmd_id": "c_1", "line": "click 20 15", "frame_seq": number},
        {"cmd_id": "c_2", "line": "circle 20 15 10", "frame_seq": number},
    ]));
    assert!(world.result().await.ok);
    let refused = world.result().await.error.unwrap();
    assert!(refused.starts_with("not_in_background: "), "{refused}");
    assert_eq!(send.done(), ["AXPress"]);
    // In the one of the screen they see what it is about.
    world.says(ev::SAFETY_STARTED, check(1));
    let shown = told!(world, told @ (Told::Plans(_) | Told::Acts(_) | Told::Looked(..) | Told::Shows(_)) => told);
    assert!(matches!(shown, Told::Plans(_)), "the first that shows is that");
}

/// macOS copies all of the screen, and the last picture is of the chat, also right after it was at work there.
#[tokio::test(flavor = "local")]
async fn a_copy_of_the_screen_shows_no_picture_of_what_lies_behind() {
    let (mut world, _) = World::with_a_chat(|_| {}).await;
    world.works_in_the_chat().await;
    for is_through in [false, true] {
        if is_through {
            world.says(ev::LIVE_ACTIVITY, json!({"who": "agent", "active": false}));
            told!(world, Told::LooksBack => ());
        }
        let copied = world.workspace.clone();
        world.sent.after(8, move || copied.copies());
        world.line("c_1", "press cmd+ctrl+shift+3");
        assert!(world.result().await.ok);
        let shown = told!(world, told @ (Told::Copied(_) | Told::Ran(_)) => told);
        assert!(matches!(shown, Told::Ran(_)), "it is through: {is_through}");
    }
}

/// They ask for something, and are in another app by the time the first key comes.
#[tokio::test(flavor = "local")]
async fn the_first_keys_go_to_the_app_that_they_had_in_front_when_they_asked() {
    for is_task in [false, true] {
        let mut world = World::new(|settings| settings.mode = Mode::Background);
        world.seen().await;
        world.asks_for(is_task).await;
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

/// It has worked there, and is through. The brain does not know that yet, and has a picture of the chat.
#[tokio::test(flavor = "local")]
async fn a_place_in_an_old_picture_of_the_chat_is_pressed_nowhere() {
    let (mut world, [save, send]) = World::with_a_chat(|_| {}).await;
    let number = world.works_in_the_chat().await;
    world.says(ev::LIVE_ACTIVITY, json!({"who": "agent", "active": false}));
    told!(world, Told::LooksBack => ());
    world.lines(json!([{"cmd_id": "c_1", "line": "click 20 15", "frame_seq": number}]));
    let refused = world.result().await.error.unwrap();
    assert!(refused.starts_with("stale_target: "), "{refused}");
    assert!(save.done().is_empty() && send.done().is_empty());
    // It says there how it goes on in the chat, for whoever wants that.
    world.shows_theirs();
    assert_eq!(world.pictured().await.1, None);
    world.line("c_2", "open \"Chat\"");
    told!(world, Told::LooksInto(_) => ());
    world.shows_the_chat();
    let (number, _) = world.pictured().await;
    assert!(world.result().await.ok);
    world.lines(json!([{"cmd_id": "c_3", "line": "click 20 15", "frame_seq": number}]));
    assert!(world.result().await.ok);
    assert_eq!((save.done().len(), send.done().len()), (0, 1));
}

/// Two programs of one browser have one name, so a model takes the last picture
/// of the one for the other, whose first picture is late.
#[tokio::test(flavor = "local")]
async fn a_place_in_a_picture_of_the_app_before_is_pressed_nowhere() {
    let (mut world, [save, send]) = World::with_a_chat(|_| {}).await;
    let number = world.works_in_the_chat().await;
    world.desk.open_app(MAIL, "Mail", "org.example.mail");
    world.desk.describe(MAIL, FakeElement::new("AXApplication").of(MAIL));
    world.desk.open_window(9, MAIL, SCREEN);
    world
        .workspace
        .knows("mail", Place::App("/Applications/Mail.app".into()));
    world.workspace.opens_in(MAIL, "Mail");
    world.covers();
    world.line("c_1", "open \"Mail\"");
    assert_eq!(told!(world, Told::LooksInto(app) => app), MAIL);
    assert!(world.eyes.send(Seen::Held(Hold::PageUnknown)).is_ok());
    assert!(world.result().await.ok);
    world.lines(json!([{"cmd_id": "c_2", "line": "click 20 15", "frame_seq": number}]));
    let refused = world.result().await.error.unwrap_or_default();
    assert!(refused.starts_with("stale_target: "), "{refused:?}");
    assert!(save.done().is_empty() && send.done().is_empty());
}

/// An app of the menu bar shows no window when it is opened, and a launcher only one that floats over all others. They see
/// both, and the model does, too: to open it once more leads nowhere.
#[tokio::test(flavor = "local")]
async fn what_the_opened_app_shows_without_a_window_can_be_pressed() {
    let (mut world, [save, _]) = World::with_a_chat(|_| {}).await;
    world.desk.close_window(WINDOW);
    let element = |role| FakeElement::new(role).of(CHAT);
    let (bar, there) = (Rect::new(0.0, 0.0, 400.0, 12.0), Rect::new(360.0, 0.0, 20.0, 12.0));
    let icon = element("AXMenuBarItem")
        .titled("Chat")
        .placed(there)
        .doing(&["AXPress"]);
    let extras = element("AXMenuBar").placed(bar).around(std::slice::from_ref(&icon));
    let app = element("AXApplication").with("AXExtrasMenuBar", Attribute::Element(extras));
    world.desk.describe(CHAT, app);
    world.desk.show_menu_bar(9, bar);
    world.line("c_1", "open \"Chat\"");
    assert_eq!(world.hears().await, ["in Chat NoWindow", "ok"]);
    // What lies beside it is theirs.
    world.line("c_2", "click 20 15");
    let refused = world.result().await.error.unwrap();
    assert!(refused.starts_with("stale_target: "), "{refused}");
    world.sent.sent();
    world.line("c_3", "click 185 3");
    let pressed = world.result().await;
    assert!(pressed.ok, "{pressed:?}");
    let sent = world.sent.sent();
    assert!(
        !sent.is_empty() && sent.iter().all(|(_, to)| *to == To::Process(CHAT)),
        "{sent:?}"
    );

    let (mut world, [its_save, send]) = World::with_a_chat(|_| {}).await;
    world.desk.close_window(WINDOW);
    world.desk.float_window(9, CHAT, Rect::new(0.0, 0.0, 100.0, 60.0));
    world.desk.bring_forward(EDITOR);
    world.line("c_1", "open \"Chat\"");
    assert_eq!(world.hears().await, ["in Chat NoWindow", "ok"]);
    world.line("c_2", "click 20 15");
    let pressed = world.result().await;
    assert!(pressed.ok, "{pressed:?}");
    assert_eq!(send.done(), ["AXPress"]);
    assert!(save.done().is_empty() && its_save.done().is_empty());
}

/// How often whoever waits was woken.
#[derive(Default)]
struct Wakes(AtomicUsize);

impl Wake for Wakes {
    fn wake(self: Arc<Self>) {
        self.0.fetch_add(1, Ordering::Relaxed);
    }
}

/// To look four times a second would keep the Mac awake all day for nothing. `mode`: with the switch off, and with it on.
#[tokio::test(flavor = "local")]
async fn nobody_looks_behind_their_windows_until_something_works_there() {
    for mode in [Mode::Drive, Mode::Background] {
        let (world, _) = World::with_a_chat(|settings| settings.mode = mode).await;
        let (worker, wakes, tells) = (&world.session.worker, Arc::<Wakes>::default(), || {});
        let waker = Waker::from(wakes.clone());
        let mut follows = pin!(worker.follow_behind(&tells));
        // It goes on until it waits. How often it is woken in the time of some looks.
        let mut woken = async || {
            let before = wakes.0.load(Ordering::Relaxed);
            assert!(follows.as_mut().poll(&mut Context::from_waker(&waker)).is_pending());
            sleep(Duration::from_millis(700)).await;
            wakes.0.load(Ordering::Relaxed) - before
        };
        assert_eq!(woken().await, 0, "{mode:?}, nothing works");
        world.line("c_1", "wait 9000");
        while worker.is_idle() {
            yield_now().await;
        }
        if mode == Mode::Drive {
            assert_eq!(woken().await, 0, "it works in front of them");
            world.wants(Mode::Background);
            assert_eq!(woken().await, 1, "they turn it on in the middle");
        }
        assert_eq!(woken().await, 1, "{mode:?}, a line works");
    }
}
