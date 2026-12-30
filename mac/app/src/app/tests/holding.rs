//! They hold the keys to talk, and nobody hears them otherwise.

use dardo_protocol::Label;

use super::diary::control_twice;
use super::muting::at_work;
use super::orders::over;
use super::updating::{self, pass, words};
use super::*;

const HOW: &str = "Press Control twice and hold to talk";

/// As they left it the last time, and a session is open.
async fn at_rest() -> World {
    let mut world = World::new();
    world.settings.hold_to_talk(true);
    world.start();
    world.until(|view| view.doing.is_some()).await;
    world.brain().heard();
    world
}

/// They press them, and do not let go.
async fn holds(world: &World) {
    world.mac.touch(Takeover::Control(Twice::Down));
    settle().await;
}

async fn lets_go(world: &World) {
    sleep(Duration::from_millis(300)).await;
    world.mac.touch(Takeover::Control(Twice::Up));
    settle().await;
}

fn says(world: &World) -> Option<String> {
    world.scene().bubble
}

/// In the panel, and beside the pointer.
#[track_caller]
fn shows(world: &World, status: Status, pill: &str) {
    assert_eq!((world.view().status(), &*world.scene().pill), (status, pill));
}

/// The brain knows what they said, which is an order now.
async fn begins_with(world: &World, said: &str) {
    let talks = json!({"who": "user", "active": false});
    world.brain().say("live.activity", talks);
    world.say("order.began", json!({"at": 10.0, "said": said})).await;
}

/// Something is left that only they can do.
async fn leaves_to_them(world: &World) {
    world.label("Waiting for you").await;
    let theirs = json!({"confirm_id": "q1", "summary": "Tick the box", "countdown_s": 180.0, "theirs": true});
    world.say("confirm.request", theirs).await;
}

/// What they chose, as it is on the disk: that it hears them, and that they hold the
/// keys for it.
fn chosen(world: &World) -> (bool, bool) {
    let settings = Settings::load(&settings_file(&world.places()));
    (settings.live, settings.holds_to_talk)
}

#[tokio::test(flavor = "local", start_paused = true)]
async fn the_microphone_is_closed_until_they_hold_the_keys() {
    let world = at_rest().await;
    let view = world.view();
    assert_eq!((view.status(), view.talk), (Status::Ready, Talk::Off));
    assert_eq!((view.problem, view.live_waits), (None, None));
    pass(&world, 600).await;
    world.another_session().await;
    // The switch in the panel is not there, and nobody else has one.
    world.wish(Wish::Live(true)).await;
    pass(&world, 5).await;
    assert!(world.sound.opened.borrow().is_empty());
    assert_eq!(
        (says(&world), &*world.scene().pill),
        (None, "Hold to talk"),
        "nothing is wrong"
    );
    assert_eq!(chosen(&world), (false, true));
}

#[tokio::test(flavor = "local", start_paused = true)]
async fn what_they_say_meanwhile_is_heard_from_the_first_sound_and_ends_as_they_let_go() {
    let world = at_rest().await;
    for _ in 0..2 {
        holds(&world).await;
        world.speak(&[1]).await;
        assert_eq!((world.view().talk, &*world.scene().pill), (Talk::Held, "Listening"));
        world.sound.speak(&[2]);
        lets_go(&world).await;
        let heard = world.brain().heard();
        assert!(matches!(heard[..], [ClientEvent::InputAudioEnd(_)]), "{heard:?}");
        assert_eq!(world.brain().voice(), [1, 2], "nobody waits for a silence");
        assert_eq!((world.view().talk, world.sound.is_open()), (Talk::Off, false));
        assert_eq!((says(&world), chosen(&world)), (None, (false, true)));
    }
}

/// It takes a moment until somebody has written down what they said, and longer elsewhere than
/// on this Mac.
#[tokio::test(flavor = "local", start_paused = true)]
async fn it_thinks_from_the_moment_that_they_let_go_until_it_is_done() {
    let world = at_rest().await;
    shows(&world, Status::Ready, "Hold to talk");
    // They can say more before that is known.
    for _ in 0..2 {
        holds(&world).await;
        world.speak(&[1]).await;
        shows(&world, Status::Listening, "Listening");
        lets_go(&world).await;
        shows(&world, Status::Thinking, "Thinking");
        pass(&world, 5).await;
        shows(&world, Status::Thinking, "Thinking");
    }
    begins_with(&world, "next tab").await;
    assert_eq!(
        world.view().doing,
        Some(Label::Listening),
        "the brain says nothing of it yet"
    );
    shows(&world, Status::Thinking, "Thinking");
    world.label("Thinking").await;
    shows(&world, Status::Thinking, "Thinking");
    world.label("Working").await;
    shows(&world, Status::Working, "Working");
    world.label("Listening").await;
    shows(&world, Status::Ready, "Hold to talk");
    world.say("order.ended", over(10.0, "next tab", "done")).await;
    shows(&world, Status::Ready, "Hold to talk");
}

#[tokio::test(flavor = "local", start_paused = true)]
async fn it_is_ready_again_when_there_is_nothing_to_do() {
    let world = at_rest().await;
    let speaks = async || {
        holds(&world).await;
        world.speak(&[1]).await;
        lets_go(&world).await;
        shows(&world, Status::Thinking, "Thinking");
    };
    speaks().await;
    updating::talks(&world, false).await;
    shows(&world, Status::Ready, "Hold to talk");

    speaks().await;
    begins_with(&world, "next tab").await;
    shows(&world, Status::Thinking, "Thinking");
    world.say("order.ended", over(9.0, "find a train", "done")).await;
    shows(&world, Status::Thinking, "Thinking");
    world.say("order.ended", over(10.0, "next tab", "done")).await;
    shows(&world, Status::Ready, "Hold to talk");

    speaks().await;
    world.escape(None).await;
    world.escape(Some(Takeover::StopAll)).await;
    shows(&world, Status::Ready, "Hold to talk");
}

/// On a call it stops to listen by itself, and this is their own hand.
#[tokio::test(flavor = "local", start_paused = true)]
async fn on_a_call_they_are_heard_too() {
    let world = at_rest().await;
    world.sound.others_are(&["Zoom"]);
    pass(&world, 2).await;
    assert_eq!((world.view().talk, says(&world)), (Talk::Off, None));
    holds(&world).await;
    world.speak(&[1]).await;
    assert_eq!((world.brain().voice(), world.view().talk), (vec![1], Talk::Held));
}

#[tokio::test(flavor = "local", start_paused = true)]
async fn a_tap_changes_nothing_and_says_how_to_talk() {
    let world = at_rest().await;
    control_twice(&world).await;
    assert_eq!(says(&world).as_deref(), Some(HOW));
    assert_eq!(world.scene().keys, Some(TalkKey::ControlTwice.keys(ENGLISH)));
    let heard = world.brain().heard();
    assert!(
        matches!(heard[..], [ClientEvent::LiveStop]),
        "it forgets what it heard of the tap: {heard:?}"
    );
    assert_eq!((world.sound.is_open(), chosen(&world)), (false, (false, true)));

    let theirs = TalkKey::Keys("option+cmd+k".parse().unwrap());
    world.wish(Wish::TalkKeys(Ok(theirs.clone()))).await;
    world.tap().await;
    assert_eq!(says(&world).as_deref(), Some("Press ⌥⌘K and hold to talk"));
    assert_eq!(world.scene().keys, Some(theirs.keys(ENGLISH)));
}

/// Control, and then Control and C, is no word for it.
#[tokio::test(flavor = "local", start_paused = true)]
async fn a_shortcut_that_begins_as_a_tap_is_none() {
    for holds_to_talk in [true, false] {
        let mut world = World::new();
        world.settings.holds_to_talk = holds_to_talk;
        world.start();
        world.until(|view| view.doing.is_some()).await;
        world.brain().heard();
        world.mac.touch(Takeover::Control(Twice::Down));
        world.mac.touch(Takeover::Control(Twice::Lost));
        settle().await;
        let heard = world.brain().heard();
        assert!(matches!(heard[..], [ClientEvent::LiveStop]), "{heard:?}");
        assert_eq!((world.sound.is_open(), says(&world)), (false, None));
    }
}

#[tokio::test(flavor = "local", start_paused = true)]
async fn esc_twice_stops_and_changes_nothing_else() {
    use Takeover::{Interrupt, StopAll};
    let world = at_rest().await;
    world.escape(None).await;
    world.escape(Some(StopAll)).await;
    assert_eq!((says(&world), chosen(&world)), (None, (false, true)), "nothing went on");

    world.label("Working").await;
    holds(&world).await;
    world.speak(&[1]).await;
    world.brain().heard();
    world.escape(Some(Interrupt)).await;
    world.label("Paused").await;
    world.escape(Some(StopAll)).await;
    assert_eq!(&*world.scene().pill, "Stopped");
    assert!(!world.sound.is_open(), "what they were saying is for nobody");
    lets_go(&world).await;
    let heard = world.brain().heard();
    let ends = |event: &ClientEvent| matches!(event, ClientEvent::InputAudioEnd(_));
    assert!(!heard.iter().any(ends), "{heard:?}");
    assert_eq!(world.view().status(), Status::Ready, "they can say what to do instead");
    assert_eq!((says(&world), chosen(&world)), (None, (false, true)));
}

/// What they are saying may be a no.
#[tokio::test(flavor = "local", start_paused = true)]
async fn what_counts_down_names_a_key_and_waits_while_they_talk() {
    let world = at_rest().await;
    announce(&world, "q1").await;
    let shown = Some(("Press Send".to_owned(), "Press Esc to cancel".to_owned()));
    assert_eq!(world.scene().notice, shown, "it cannot hear a word against it");
    holds(&world).await;
    pass(&world, 20).await;
    lets_go(&world).await;
    pass(&world, 20).await;
    assert_eq!(answers(&world), [], "nobody knows yet what that was");
    updating::talks(&world, false).await;
    pass(&world, 4).await;
    assert_eq!(answers(&world), [("q1".into(), true)], "it was about something else");
}

/// Nobody hears "done" while the keys are up, so what they can do at once is on its two buttons.
#[tokio::test(flavor = "local", start_paused = true)]
async fn what_only_they_can_do_waits_for_a_button_or_for_the_keys() {
    let world = at_rest().await;
    let waits = |why: &str| {
        let scene = world.scene();
        let card = (scene.asks.as_deref(), scene.answers, scene.left);
        assert_eq!(card, (Some("Tick the box"), Some(["Leave it", "Done"]), None), "{why}");
        assert_eq!(world.view().status(), Status::Asking, "{why}");
    };
    for (touch, done) in [(Touch::Yes, true), (Touch::No, false)] {
        leaves_to_them(&world).await;
        pass(&world, 100).await;
        waits("nothing counts down");
        world.touch(touch).await;
        assert_eq!((answers(&world), world.scene().asks), (vec![("q1".into(), done)], None));
    }
    assert!(
        world.sound.opened.borrow().is_empty(),
        "nobody has to hear them for that"
    );

    leaves_to_them(&world).await;
    holds(&world).await;
    world.speak(&[1]).await;
    waits("they are saying something");
    lets_go(&world).await;
    waits("nobody knows yet what that was");
    assert_eq!(answers(&world), []);
    world.label("Working").await;
    assert_eq!(world.scene().asks, None, "it was that");
    shows(&world, Status::Working, "Working");
}

#[tokio::test(flavor = "local", start_paused = true)]
async fn what_answers_them_is_in_the_language_of_what_they_said() {
    let world = at_rest().await;
    let buttons = async || {
        leaves_to_them(&world).await;
        let say = world.scene().answers;
        world.touch(Touch::No).await;
        say
    };
    assert_eq!(buttons().await, Some(["Leave it", "Done"]), "nobody knows it yet");
    holds(&world).await;
    world.speak(&[1]).await;
    lets_go(&world).await;
    begins_with(&world, "Abre las notas de la reunión").await;
    assert_eq!(buttons().await, Some(["Déjalo", "Ya está"]));
    announce(&world, "q2").await;
    assert_eq!(world.scene().notice.unwrap().1, "Pulsa Esc para cancelar");
}

#[tokio::test(flavor = "local", start_paused = true)]
async fn who_chooses_it_while_it_works_loses_nothing_of_that() {
    let world = at_work().await;
    world.change(|settings| settings.hold_to_talk(true)).await;
    assert!(!world.sound.is_open(), "nobody hears them from that moment on");
    assert_eq!(says(&world).as_deref(), Some(HOW), "they have to know");
    world.thinks(true).await;
    shows(&world, Status::Thinking, "Thinking");
    assert!(world.brain().heard().is_empty(), "it goes on");
    world.thinks(false).await;
    words(&world, "agent", "").await;
    assert!(
        matches!(world.brain().heard()[..], [ClientEvent::LiveStop]),
        "it is through"
    );
    assert_eq!(chosen(&world), (false, true));
}

#[tokio::test(flavor = "local", start_paused = true)]
async fn who_wants_it_to_listen_all_the_time_again_is_heard_and_can_mute_it() {
    let world = at_rest().await;
    world.change(|settings| settings.hold_to_talk(false)).await;
    world.speak(&[1]).await;
    assert_eq!((begins(&world), says(&world).as_deref()), (1, Some("Listening")));
    lives(&world).await;
    assert_eq!(chosen(&world), (true, false));
    control_twice(&world).await;
    assert_eq!(says(&world).as_deref(), Some("Muted. Press Control twice to unmute."));
    assert_eq!(chosen(&world), (false, false));
}

#[tokio::test(flavor = "local", start_paused = true)]
async fn who_has_no_keys_or_no_microphone_for_it_learns_that() {
    let world = World::hearing().await;
    let why = "Another app uses ⌃Space.";
    world.wish(Wish::TalkKeys(Err(why.into()))).await;
    world.change(|settings| settings.hold_to_talk(true)).await;
    assert_eq!(says(&world).as_deref(), Some(why));

    for holds_to_talk in [true, false] {
        let mut world = World::new();
        world.settings.holds_to_talk = holds_to_talk;
        world.lack(Permission::Microphone, Access::Denied);
        world.start();
        let view = world.until(|view| view.doing.is_some()).await;
        let fix = view.problem.map(|problem| problem.fix);
        let needs = holds_to_talk.then_some(Fix::Allow(Lack::Microphone));
        assert_eq!(fix, needs, "who has muted it does without");
    }
}

/// The first window shows it to them, and nothing comes over that.
#[tokio::test(flavor = "local", start_paused = true)]
async fn somebody_new_is_shown_the_key_and_told_nothing_beside_the_pointer() {
    let mut world = World::new();
    (world.settings.agreed, world.settings.live) = (None, true);
    world.start();
    world.until(|view| view.sharing.is_some()).await;
    world.change(|settings| settings.use_it(true)).await;
    assert_eq!((says(&world), chosen(&world)), (None, (false, true)));
    let agreed = || Some(["Anthropic".to_owned()].into());
    world.change(move |settings| settings.agreed = agreed()).await;
    for holds in [false, true] {
        world.change(move |settings| settings.hold_to_talk(holds)).await;
    }
    assert_eq!(
        says(&world).as_deref(),
        Some(HOW),
        "who changes it later reads it there"
    );
}
