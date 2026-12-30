//! What it says aloud, and what nobody hears.

use super::orders::over;
use super::updating::{talks, words};
use super::yielding::pass;
use super::*;

/// What it has said since it was asked last.
fn said(world: &World) -> Vec<String> {
    world.sound.read.take()
}

async fn answers_with(world: &World, text: &str) {
    world.say("say", json!({"text": text})).await;
}

/// The same at work, where it is a line of its own, too.
async fn says(world: &World, text: &str) {
    answers_with(world, text).await;
    assert!(world.line(&format!("say {text:?}")).await);
}

async fn asks(world: &World, id: &str) {
    let question = json!({"confirm_id": id, "summary": "Send it to Ana?", "countdown_s": 60.0});
    world.say("confirm.request", question).await;
}

#[tokio::test(flavor = "local", start_paused = true)]
async fn the_answer_is_said_and_nothing_of_the_way_to_it() {
    let world = World::aloud().await;
    world.see().await;
    world.label("Working").await;
    says(&world, "I look for it in Mail.").await;
    assert!(world.line("open \"Dardo steps\"").await);
    assert_eq!(said(&world), ["There are no steps to see now"], "that is for them");
    says(&world, "**Ada** has [answered](https://example.com): she comes at 9.").await;
    assert!(world.line("done \"answered\"").await);
    assert_eq!(said(&world), [""; 0], "it may go on");
    world.say("order.ended", over(20.0, "has Ada answered", "done")).await;
    assert_eq!(said(&world), ["Ada has answered: she comes at 9."]);
    world.say("order.ended", over(21.0, "thanks", "done")).await;
    assert_eq!(said(&world), [""; 0], "once is enough");
}

#[tokio::test(flavor = "local", start_paused = true)]
async fn an_answer_on_a_card_is_one_and_what_only_was_on_the_way_is_none() {
    let world = World::aloud().await;
    world.see().await;
    world.label("Working").await;
    says(&world, "I read it.").await;
    assert!(world.line("answer \"**Ada** comes on Monday.\"").await);
    world.say("order.ended", over(20.0, "when does Ada come", "done")).await;
    assert_eq!(said(&world), ["Ada comes on Monday."]);
    says(&world, "I look for it in Mail.").await;
    assert!(world.line("type \"milk\"").await);
    world.say("order.ended", over(21.0, "open Mail", "done")).await;
    assert_eq!(said(&world), [""; 0], "the arrow says that it is done");
}

#[tokio::test(flavor = "local", start_paused = true)]
async fn nobody_hears_what_a_program_asked_for() {
    let world = World::aloud().await;
    world.label("Working").await;
    answers_with(&world, "The budget is open.").await;
    let mut order = over(20.0, "open the budget", "done");
    order["who"] = json!("Claude Code");
    world.say("order.ended", order).await;
    assert_eq!(said(&world), [""; 0]);
}

#[tokio::test(flavor = "local", start_paused = true)]
async fn a_question_is_said_at_once_and_no_further_than_their_answer() {
    let world = World::aloud().await;
    world.label("Working").await;
    answers_with(&world, "It is written.").await;
    asks(&world, "q1").await;
    assert_eq!(said(&world), ["Send it to Ana?"]);
    world.touch(Touch::Yes).await;
    assert!(!world.sound.speaks.get());
    world.say("order.ended", over(20.0, "write to Ana", "done")).await;
    assert_eq!(said(&world), [""; 0], "that was before the question");
    world.mac.locked.set(true);
    asks(&world, "q2").await;
    assert_eq!(said(&world), [""; 0], "whoever is there now is somebody else");
}

#[tokio::test(flavor = "local", start_paused = true)]
async fn of_a_password_nobody_hears_a_word() {
    let world = World::aloud().await;
    answers_with(&world, "The password of the wifi is blue-cat.").await;
    assert_eq!(said(&world), [""; 0]);
    assert!(world.scene().bubble.is_some());
}

#[tokio::test(flavor = "local", start_paused = true)]
async fn it_is_silent_on_a_call_and_while_it_is_muted() {
    let world = World::aloud().await;
    answers_with(&world, "It is Tuesday.").await;
    assert!(world.sound.speaks.get());
    world.sound.others_are(&["Zoom"]);
    pass(&world, 600).await;
    assert!(!world.sound.speaks.get(), "it stops in the middle of a word");
    answers_with(&world, "It is Wednesday.").await;
    assert_eq!(said(&world), ["It is Tuesday."]);
    world.sound.others_are(&[]);
    pass(&world, 1100).await;
    answers_with(&world, "It is Thursday.").await;
    assert_eq!(said(&world), ["It is Thursday."]);
    world.change(|settings| settings.hold_to_talk(false)).await;
    world.wish(Wish::Live(false)).await;
    answers_with(&world, "It is Friday.").await;
    assert_eq!(said(&world), [""; 0]);
}

#[tokio::test(flavor = "local", start_paused = true)]
async fn as_soon_as_they_want_something_it_is_silent_and_its_voice_gets_ready() {
    let world = World::aloud().await;
    let begins = async |how: &str| match how {
        "keys" => world.wish(Wish::Talk(true)).await,
        "live" => talks(&world, true).await,
        _ => world.wish(Wish::Ask("¿qué día es mañana?".into())).await,
    };
    for how in ["keys", "live", "typed"] {
        answers_with(&world, "It is Tuesday.").await;
        assert!(world.sound.speaks.get(), "{how}");
        begins(how).await;
        assert!(!world.sound.speaks.get(), "{how}");
        assert_eq!(world.sound.reading.borrow().text, "", "{how}");
        world.let_go().await;
        talks(&world, false).await;
    }
    assert_eq!(
        world.sound.reading.borrow().language,
        "es",
        "they will be answered in it"
    );
}

/// Nothing of what they said is there then, only that it was somebody.
#[tokio::test(flavor = "local")]
async fn whoever_spoke_over_it_and_was_not_understood_is_asked_to_say_it_again() {
    for is_heard in [true, false] {
        let world = World::hearing().await;
        world.change(|settings| settings.speaks = true).await;
        answers_with(&world, "It is Tuesday.").await;
        world.sound.tell(Heard::Over { is_heard });
        settle().await;
        assert!(!world.sound.speaks.get());
        let listens = world.scene().bubble.as_deref() == Some(ENGLISH.notices.listening);
        assert_eq!(listens, !is_heard);
    }
}

/// It could be its own voice, and they had not heard the question to its end.
#[tokio::test(flavor = "local")]
async fn the_brain_knows_what_was_said_over_a_question_before_it_hears_it() {
    let over = |world: &World| world.brain().heard().contains(&ClientEvent::InputOverVoice);
    let world = World::hearing().await;
    world.change(|settings| settings.speaks = true).await;
    asks(&world, "q1").await;
    assert!(world.sound.speaks.get() && !over(&world));
    world.sound.tell(Heard::Over { is_heard: true });
    settle().await;
    assert!(!world.sound.speaks.get() && over(&world) && world.brain().voice().is_empty());
    world.speak(&[7]).await;
    assert_eq!(world.brain().voice(), [7]);
    // With the keys held nobody speaks over it: it was silent before that.
    let world = World::aloud().await;
    asks(&world, "q1").await;
    world.wish(Wish::Talk(true)).await;
    world.sound.tell(Heard::Over { is_heard: true });
    settle().await;
    assert!(!over(&world));
}

#[tokio::test(flavor = "local", start_paused = true)]
async fn it_is_said_in_their_language_with_the_voice_that_they_chose() {
    let world = World::aloud().await;
    let chosen = "com.apple.voice.compact.es-ES.Monica";
    world
        .change(move |settings| (settings.voice, settings.rate) = (Some(chosen.into()), 0.55))
        .await;
    words(&world, "user", "¿Qué día es mañana?").await;
    answers_with(&world, "Mañana es martes.").await;
    let reading = world.sound.reading.borrow();
    assert_eq!((&*reading.text, &*reading.language), ("Mañana es martes.", "es"));
    assert_eq!((reading.voice.as_deref(), reading.rate), (Some(chosen), 0.55));
}

/// It writes for the ear then, and goes on with what it does.
#[tokio::test(flavor = "local", start_paused = true)]
async fn a_brain_that_runs_knows_whether_they_hear_it() {
    let world = World::ready().await;
    let started = world.brains.started();
    for speaks in [false, true, false] {
        world.change(move |settings| settings.speaks = speaks).await;
        assert_eq!(*started[0].aloud.lock(), speaks);
    }
    assert_eq!((world.brains.started().len(), world.brain().sessions()), (1, 1));
}

#[tokio::test(flavor = "local", start_paused = true)]
async fn they_hear_how_a_voice_sounds_for_as_long_as_they_want() {
    // Also before they want to hear any answer.
    let world = World::ready().await;
    let sample = ENGLISH.window.voice_sample;
    let sounds = || (world.view().is_sample, world.sound.speaks.get());
    world.wish(Wish::Sample(true)).await;
    assert_eq!((sounds(), said(&world)), ((true, true), vec![sample.into()]));
    pass(&world, 1000).await;
    assert_eq!(sounds(), (true, true));
    world.wish(Wish::Sample(false)).await;
    assert_eq!(sounds(), (false, false));
    world.wish(Wish::Sample(true)).await;
    world.sound.speaks.set(false);
    pass(&world, 250).await;
    assert_eq!(sounds(), (false, false), "it was over by itself");
}

/// Both would talk at once. And what the app keeps to itself, as on a call, nobody would say.
#[tokio::test(flavor = "local", start_paused = true)]
async fn with_voiceover_that_says_all_of_it_and_the_app_nothing() {
    let world = World::aloud().await;
    let is_ours = || world.scene().is_read_aloud;
    assert!(is_ours());
    world.mac.voice_over.set(true);
    answers_with(&world, "It is Tuesday.").await;
    asks(&world, "q1").await;
    assert_eq!((said(&world), is_ours()), (vec![], false));
    world.touch(Touch::No).await;
    world.sound.others_are(&["Zoom"]);
    pass(&world, 600).await;
    answers_with(&world, "It is Wednesday.").await;
    assert_eq!(
        (said(&world), is_ours()),
        (vec![], false),
        "it says that on a call, too"
    );
    world.sound.others_are(&[]);
    pass(&world, 1100).await;
    world.mac.voice_over.set(false);
    answers_with(&world, "It is Thursday.").await;
    assert_eq!((said(&world), is_ours()), (vec!["It is Thursday.".into()], true));
}

/// Nothing else happens then.
#[tokio::test(flavor = "local", start_paused = true)]
async fn whoever_turns_voiceover_on_in_the_middle_hears_one_of_them() {
    for how in ["it answers", "it asks", "it has asked"] {
        let world = World::aloud().await;
        match how {
            "it answers" => answers_with(&world, "It is Tuesday.").await,
            _ => asks(&world, "q1").await,
        }
        assert!(world.sound.speaks.get(), "{how}");
        world.sound.speaks.set(how != "it has asked");
        pass(&world, 1000).await;
        assert!(world.scene().is_read_aloud, "{how}");
        world.mac.voice_over.set(true);
        pass(&world, 300).await;
        assert_eq!(
            (world.sound.speaks.get(), world.scene().is_read_aloud),
            (false, false),
            "{how}"
        );
    }
}

/// The microphone is open, and would take it for a part of what they say. What they said until then is not known yet.
#[tokio::test(flavor = "local", start_paused = true)]
async fn what_it_says_by_itself_waits_until_they_are_through() {
    let finds = async |world: &World| {
        let found = json!({"id": "r_3", "what": "Ada has written", "app": "Messages"});
        world.say("repeat.found", found).await;
    };
    let world = World::aloud().await;
    world.wish(Wish::Talk(true)).await;
    said(&world);
    finds(&world).await;
    asks(&world, "q1").await;
    pass(&world, 3000).await;
    assert_eq!(said(&world), [""; 0], "it talks into what they say");
    world.sound.speak(&[1]);
    world.let_go().await;
    assert_eq!(said(&world), [""; 0], "nobody knows yet what they said");
    talks(&world, false).await;
    assert_eq!(said(&world), ["Ada has written", "Send it to Ana?"]);
    // With Live they hold nothing.
    let world = World::hearing().await;
    world.change(|settings| settings.speaks = true).await;
    talks(&world, true).await;
    finds(&world).await;
    assert_eq!(said(&world), [""; 0]);
    talks(&world, false).await;
    assert_eq!(said(&world), ["Ada has written"]);
    // They saw the question, and what they said was a yes.
    talks(&world, true).await;
    asks(&world, "q2").await;
    world.label("Working").await;
    talks(&world, false).await;
    assert_eq!(said(&world), [""; 0]);
    // It is a no to all that waits.
    talks(&world, true).await;
    finds(&world).await;
    world.wish(Wish::Stop).await;
    talks(&world, false).await;
    assert_eq!(said(&world), [""; 0]);
}
