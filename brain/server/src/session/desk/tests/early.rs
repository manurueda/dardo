//! A desk whose lines are for the entries of a list: which of them run while they still talk, whose words an order is
//! in, and what the list hears.

use std::rc::Rc;

use dardo_gate::Looked;
use dardo_gate::early::Why;
use dardo_instant::Last;
use dardo_list::Did;
use dardo_live::{Before, Desk};
use dardo_protocol::Mode;
use futures_util::future::join;
use tokio::time::Instant;

use super::*;
use crate::session::asked::tests::{FakeWork, SAID, SILENT, TYPED, with_a_list};
use crate::session::desk::LiveDesk;
use crate::session::spoken::Spoken;
use crate::session::trace::Trace;

/// They write a text and have it sent, all in one order.
const WRITES_AND_SENDS: &str = "Escribe llego tarde y envíalo.";

/// A conversation that works from a list. They have finished with what is [`TYPED`] on it, and still talk of what is
/// [`SAID`].
struct Talk {
    world: World,
    desk: LiveDesk,
    list: Rc<FakeWork>,
}

impl Talk {
    /// In an app that says what has the keys, which is a message. It `can` do this, too.
    fn with(can: &[&str]) -> Talk {
        let can = [&["ax.focus"][..], can].concat();
        let (world, live) = world(json!({"mode": "drive", "capabilities": can}), judged_by_words());
        world.app.focused.replace(Some(named("AXTextArea", "Message")));
        world.app.says_yes.set(true);
        let (asked, list, _) = with_a_list();
        let desk = LiveDesk {
            place: world.place.clone(),
            planning: world.session.planning.clone(),
            turn: None,
            asked: asked.into(),
            spoken: Spoken::new(world.place.clone(), Trace::default()).into(),
            live: Rc::downgrade(&live),
        };
        Talk { world, desk, list }
    }

    fn without_a_list(self) -> Talk {
        let Talk { world, desk, list } = self;
        let desk = LiveDesk {
            place: desk.place.clone(),
            planning: desk.planning.clone(),
            turn: None,
            asked: Rc::default(),
            spoken: desk.spoken.clone(),
            live: desk.live.clone(),
        };
        Talk { world, desk, list }
    }

    async fn in_front(&self, app: &str) {
        let state = json!({
            "held": [], "pointer": {"x": 0, "y": 0}, "drive_consent": true, "frontmost_app": app,
        });
        self.world.say("client.state", state).await;
    }

    /// So often they were asked something.
    fn asks(&self) -> usize {
        self.world.app.heard("confirm.request").len()
    }
}

/// Its text would be typed now, and once more after their end.
#[tokio::test(flavor = "local", start_paused = true)]
async fn an_order_that_sends_runs_whole_once_they_have_finished_and_nothing_of_it_before() {
    for (words, lines) in [
        (WRITES_AND_SENDS, &["type \"llego tarde\"", "press return"][..]),
        ("Envíalo.", &["press return"]),
    ] {
        let talk = Talk::with(&["undo"]);
        let Talk { world, desk, list } = &talk;
        world.place.client.did(Last::wrote(world.place.clock.now()));
        desk.tell(heard(words, false));
        sleep(Duration::from_millis(1)).await;
        let until_now = world.app.events().len();
        desk.works_for(Some(SAID));
        let held = desk.order(words).unwrap().run.await;
        assert_eq!(held, Ordered::AfterTheEnd(Why::Sends), "{words}");
        sleep(Duration::from_millis(1)).await;
        assert_eq!(world.app.events().len(), until_now, "{words}: the app hears nothing");
        assert!(list.0.borrow().is_empty(), "{words}");

        desk.works_for(Some(TYPED));
        let sent = desk.order(words).unwrap().run.await;
        assert!(matches!(sent, Ordered::Done(_)), "{words}: {sent:?}");
        assert_eq!(world.app.lines(), lines);
        assert_eq!(talk.asks(), 0, "{words}: they said so themselves");
        let told: Vec<_> = list.0.borrow().iter().map(|(entry, did)| (*entry, did.line)).collect();
        let each: Vec<_> = (1..).take(lines.len()).map(|line| (TYPED, line)).collect();
        assert_eq!(told, each, "{words}");
    }
}

/// What they say after that may have been a no. Their yes is one to all of the entry.
#[tokio::test(flavor = "local", start_paused = true)]
async fn once_words_were_lost_they_are_asked_about_what_they_said_themselves() {
    let talk = Talk::with(&["undo"]);
    let Talk { world, desk, list } = &talk;
    world.place.client.did(Last::wrote(world.place.clock.now()));
    desk.tell(heard(WRITES_AND_SENDS, false));
    sleep(Duration::from_millis(1)).await;
    desk.works_for(Some(TYPED));
    list.1.set(true);
    let sent = desk.order(WRITES_AND_SENDS).unwrap().run.await;
    assert!(matches!(sent, Ordered::Done(_)), "{sent:?}");
    assert_eq!(world.app.lines(), ["type \"llego tarde\"", "press return"]);
    assert_eq!((talk.asks(), list.1.get()), (1, false));

    // The same of a list of messages, with everybody on it named.
    desk.tell(heard("tell Nora that I moved", false));
    for (is_lost, looked, asked) in [
        (false, Looked::Never, 1),
        (true, Looked::Never, 2),
        (false, Looked::Before, 2),
        (false, Looked::Last, 3),
    ] {
        list.1.set(is_lost);
        list.2.set(looked);
        let messages = Plan::of_messages(&["Nora: the new house".into()]).unwrap();
        assert_eq!(desk.agrees(messages, Before::Unasked).await, Ok(()));
        assert_eq!((talk.asks(), list.1.get()), (asked, false), "{is_lost}, {looked:?}");
    }
}

/// "Escribe llego tarde y envíalo, eh…" The rest of it can still come, and nobody has to ask for it.
#[tokio::test(flavor = "local", start_paused = true)]
async fn once_they_looked_for_a_word_what_goes_out_waits_until_they_are_silent() {
    for (looked, asked) in [(Looked::Never, 0), (Looked::Before, 0), (Looked::Last, 1)] {
        let talk = Talk::with(&["undo"]);
        let Talk { world, desk, list } = &talk;
        world.place.client.did(Last::wrote(world.place.clock.now()));
        desk.tell(heard(WRITES_AND_SENDS, false));
        sleep(Duration::from_millis(1)).await;
        desk.works_for(Some(TYPED));
        list.2.set(looked);
        let began = Instant::now();
        let sent = desk.order(WRITES_AND_SENDS).unwrap().run.await;
        assert!(matches!(sent, Ordered::Done(_)), "{sent:?}");
        assert_eq!(world.app.lines(), ["type \"llego tarde\"", "press return"]);
        assert_eq!(talk.asks(), asked, "{looked:?}");
        assert_eq!(began.elapsed() >= SILENT, looked != Looked::Never, "{looked:?}");
    }
}

/// "Escribe a Ana que llego tarde." The text is there at once, and goes out when nothing more comes, or when they say so.
/// They go on? Then nothing went out. Commands, what they typed and what they said to send wait for nobody.
#[tokio::test(flavor = "local", start_paused = true)]
async fn what_the_model_sends_for_them_waits_a_moment() {
    const WRITES: &str = "escribe a Ana que llego tarde";
    for (words, line, says_so, waits) in [
        (WRITES, "press return", false, true),
        (WRITES, "press return", true, true),
        ("escribe a Ana que llego tarde y envíalo", "press return", false, false),
        ("escribe a Ana que llego tarde", "press tab", false, false),
    ] {
        let talk = Talk::with(&[]).without_a_list();
        let Talk { world, desk, .. } = &talk;
        desk.tell(heard(words, false));
        sleep(Duration::from_millis(500)).await;
        let (turn, began) = (desk.take_turn().unwrap(), Instant::now());
        turn.act("type \"llego tarde\"").await.unwrap();
        assert!(began.elapsed() < Duration::from_millis(100));
        let they = async {
            sleep(Duration::from_secs(1)).await;
            assert_eq!(desk.may_go_on(), waits, "{words}: {line}");
            assert_eq!(world.app.lines().len(), if waits { 1 } else { 2 });
            if says_so {
                desk.goes_now();
            }
        };
        let took = async { (turn.act(line).await.unwrap().ran(), began.elapsed().as_millis() / 100) };
        let ((ran, took), ()) = join(took, they).await;
        let is_right = match (waits, says_so) {
            (true, false) => took == 25,
            (true, true) => took == 10,
            _ => took == 0,
        };
        assert!(ran && is_right && !desk.may_go_on(), "{words}: {line}, {took}");
        assert_eq!(talk.asks(), 0);
    }
    // They typed it, or go on: whoever runs the conversation drops the line then.
    let talk = Talk::with(&[]).without_a_list();
    talk.desk.tell(News::GoesOn(WRITES.into()));
    let turn = talk.desk.take_turn().unwrap();
    turn.act("type \"llego tarde\"").await.unwrap();
    let began = Instant::now();
    turn.act("press return").await.unwrap();
    assert!(began.elapsed() < Duration::from_millis(100));
    talk.desk.tell(heard(WRITES, false));
    turn.act("type \"llego tarde\"").await.unwrap();
    assert!(timeout(Duration::from_secs(1), turn.act("press return")).await.is_err());
    sleep(Duration::from_millis(1)).await;
    assert!(!talk.desk.may_go_on());
    assert_eq!(talk.world.app.lines().len(), 3);
}

/// In those seconds they bring another window to the front, click somewhere else or press Return themselves. The text goes
/// out where it was written or not at all, and the model hears why.
#[tokio::test(flavor = "local", start_paused = true)]
async fn what_waits_goes_to_no_other_window() {
    let field = |app: &str, title: &str| {
        let mut field = named("AXTextArea", title);
        field["app"] = json!(app);
        field
    };
    let (note, shell) = (
        field("com.apple.MobileSMS", "Message"),
        field("com.apple.Terminal", "shell"),
    );
    for (words, text, is_in, other) in [
        ("escribe a Ana que llego tarde", "Llego tarde.", &note, &shell),
        (
            "dile a Claude que mire la página",
            "Mira la página otra vez.",
            &shell,
            &note,
        ),
    ] {
        for (opens, acts) in [(false, false), (true, false), (false, true), (true, true)] {
            let talk = Talk::with(&[]).without_a_list();
            let Talk { world, desk, .. } = &talk;
            world.app.focused.replace(Some(is_in.clone()));
            desk.tell(heard(words, false));
            let turn = desk.take_turn().unwrap();
            turn.act(&format!("type \"{text}\"")).await.unwrap();
            let they = async {
                sleep(Duration::from_secs(1)).await;
                if opens {
                    world.app.focused.replace(Some(other.clone()));
                }
                if acts {
                    let state = json!({"held": [], "pointer": {"x": 0, "y": 0}, "drive_consent": true, "acts": true});
                    world.say("client.state", state).await;
                }
            };
            let (sent, ()) = join(turn.act("press return"), they).await;
            let (goes, sent) = (!opens && !acts, sent.unwrap());
            let is_told = sent.to_string().contains("the user was at something else");
            let what = format!("{words}, {opens} {acts}: {sent}");
            assert_eq!((sent.ran(), is_told), (goes, !goes), "{what}");
            assert_eq!(world.app.lines().len(), if goes { 2 } else { 1 }, "{what}");
        }
    }
}

/// They see the words in the box of a program in a terminal, and then they are asked whether they may go.
#[tokio::test(flavor = "local", start_paused = true)]
async fn what_stays_in_a_box_is_written_before_they_are_asked() {
    for has_a_box in [true, false] {
        let talk = Talk::with(&["undo"]);
        let Talk { world, desk, list } = &talk;
        let mut terminal = named("AXTextArea", "shell");
        terminal["app"] = "com.apple.Terminal".into();
        world.app.focused.replace(Some(terminal));
        world.app.has_a_box.set(has_a_box);
        world.place.client.did(Last::wrote(world.place.clock.now()));
        desk.tell(heard(WRITES_AND_SENDS, false));
        sleep(Duration::from_millis(1)).await;
        desk.works_for(Some(TYPED));
        list.2.set(Looked::Last);
        let sent = desk.order(WRITES_AND_SENDS).unwrap().run.await;
        assert!(matches!(sent, Ordered::Done(_)), "{sent:?}");
        assert_eq!(world.app.lines(), ["type \"llego tarde\"", "press return"]);
        let [asked, ran] = ["confirm.request", "computer.commands"].map(|kind| world.app.heard(kind));
        let about = |at: usize| asked[0]["cmd_id"] == ran[at]["cmds"][0]["cmd_id"];
        assert_eq!((asked.len(), about(0), about(1)), (1, !has_a_box, has_a_box));
    }
}

#[tokio::test(flavor = "local", start_paused = true)]
async fn nothing_is_typed_when_they_go_on_while_the_app_looks_for_the_field() {
    let Talk { world, desk, list } = Talk::with(&["undo"]);
    world.app.tells_in.set(Duration::from_millis(500));
    desk.tell(heard(WRITES_AND_SENDS, false));
    desk.works_for(Some(TYPED));
    let they_go_on = async {
        sleep(Duration::from_millis(200)).await;
        desk.works_for(Some(SAID));
    };
    let (came, ()) = join(desk.order(WRITES_AND_SENDS).unwrap().run, they_go_on).await;
    assert_eq!(came, Ordered::AfterTheEnd(Why::Sends));
    assert_eq!(world.app.heard("ax.query").len(), 1);
    assert!(world.app.lines().is_empty() && list.0.borrow().is_empty());
}

/// Why another one waits is for the list, and nobody shows it to them.
#[tokio::test(flavor = "local", start_paused = true)]
async fn an_order_runs_while_they_talk_when_it_can_be_taken_back() {
    let opens = "open \"Notes\"";
    for (can, refuses, lines, came) in [
        (
            &["undo"][..],
            None,
            &[opens][..],
            Ordered::Done(format!("{opens} (ok)")),
        ),
        // The app sees that it could not put this one back.
        (
            &["undo"],
            Some("only_after_the_end: overwrites"),
            &[opens],
            Ordered::AfterTheEnd(Why::Overwrites),
        ),
        // It never puts anything back.
        (&[], None, &[], Ordered::AfterTheEnd(Why::Unknown)),
    ] {
        let Talk { world, desk, list } = Talk::with(can);
        world.app.fails.borrow_mut().extend(refuses);
        desk.tell(heard("open Notes", false));
        desk.works_for(Some(SAID));
        assert_eq!(desk.order("open Notes").unwrap().run.await, came);
        sleep(Duration::from_millis(1)).await;
        assert_eq!(world.app.lines(), lines, "{came:?}");
        assert_eq!(list.0.borrow().len(), lines.len(), "{came:?}");
        for kind in ["say", "error", "confirm.request"] {
            assert!(world.app.heard(kind).is_empty(), "{came:?}: {kind}");
        }
    }
}

/// By the time the app has done one, the hand can be at the next entry, or gone.
#[tokio::test(flavor = "local", start_paused = true)]
async fn the_list_hears_of_each_line_for_the_entry_that_it_began_for() {
    let talk = Talk::with(&["undo", "cancel"]);
    talk.in_front("Mail").await;
    let Talk { world, desk, list } = &talk;
    world.app.takes.set(Duration::from_secs(1));
    desk.works_for(Some(SAID));
    let turn = desk.take_turn().unwrap();
    let the_hand_goes_on = async {
        sleep(Duration::from_millis(500)).await;
        desk.works_for(Some(TYPED));
    };
    let (opened, ()) = join(turn.act("open \"Notes\""), the_hand_goes_on).await;
    assert!(opened.unwrap().ran());
    let broken_off = timeout(Duration::from_millis(50), turn.act("press tab"));
    assert!(broken_off.await.is_err());
    drop(turn);
    sleep(Duration::from_secs(2)).await;
    // Their "cancel" is one, too.
    desk.cancel("cancel", false).unwrap().run.await;
    assert_eq!(world.app.lines(), ["open \"Notes\"", "press tab", "cancel any"]);
    let did = |line, on: Option<&str>| Did {
        line,
        on: on.map(Into::into),
    };
    let told = [
        (SAID, did(1, Some("Mail"))),
        (TYPED, did(2, None)),
        (TYPED, did(3, Some("Mail"))),
    ];
    assert_eq!(*list.0.borrow(), told);
}

/// A model wrote the step. It can have heard them wrong, or read that on a page.
#[tokio::test(flavor = "local", start_paused = true)]
async fn a_step_that_they_did_not_ask_for_themselves_is_asked_about() {
    for (said, made_for, asks) in [
        ("look for a train", Some(TYPED), 1),
        ("look for a train and close the tab", Some(TYPED), 0),
        // This order is in their own words. It stands on the list only by the time it runs.
        ("look for a train", None, 0),
    ] {
        let talk = Talk::with(&["undo"]);
        talk.in_front("Safari").await;
        let desk = &talk.desk;
        desk.tell(heard(said, false));
        desk.works_for(made_for);
        let closes = desk.order("close the tab").unwrap();
        desk.works_for(Some(TYPED));
        let came = closes.run.await;
        assert!(matches!(came, Ordered::Done(_)), "{said}, {made_for:?}: {came:?}");
        assert_eq!(talk.asks(), asks, "{said}, {made_for:?}");
        assert_eq!(talk.world.app.lines(), ["press cmd+w"]);
    }
}

#[tokio::test(flavor = "local", start_paused = true)]
async fn only_they_teach_it_a_shortcut() {
    let talk = Talk::with(&[]);
    for (entry, is_taught) in [(None, true), (Some(TYPED), false)] {
        talk.desk.works_for(entry);
        let order = talk.desk.order("Cuando diga correo, abre Gmail.");
        // Any other order does something on the computer.
        assert_eq!(order.is_some_and(|order| !order.acts), is_taught, "{entry:?}");
    }
}

/// With a list each sentence comes by itself. Without one the last four hundred letters count, as ever.
#[tokio::test(flavor = "local", start_paused = true)]
async fn the_first_sentence_of_a_long_order_counts_for_its_last_line() {
    for (talk, asks) in [(Talk::with(&[]), 0), (Talk::with(&[]).without_a_list(), 1)] {
        // Nobody knows what it deletes there.
        talk.world.app.focused.take();
        talk.desk.tell(heard("delete the old drafts", false));
        for _ in 0..20 {
            let more = "and look for a train to the coast that leaves before nine";
            talk.desk.tell(heard(more, true));
        }
        let turn = talk.desk.take_turn().unwrap();
        let deletes = turn.act("press cmd+delete").await.unwrap();
        assert!(deletes.ran(), "{deletes}");
        assert_eq!(talk.asks(), asks);
    }
}

/// Also when it could put things back.
#[tokio::test(flavor = "local", start_paused = true)]
async fn without_a_list_the_app_hears_what_it_always_did() {
    let talk = Talk::with(&["undo", "ax.at"]).without_a_list();
    let Talk { world, desk, .. } = &talk;
    world.app.there.replace(Some(named("AXLink", "Trains")));
    desk.works_for(Some(SAID));
    let song = desk.order("next song").unwrap().run.await;
    assert_eq!(song, Ordered::Done("press nexttrack (ok)".into()));
    // It shows the screen after that. Right after a key it would be asked twice.
    sleep(Duration::from_secs(1)).await;
    assert!(desk.take_turn().unwrap().act("click 10 10").await.unwrap().ran());
    let line = |cmd_id: &str, line: &str, frame_seq: u32| {
        let cmd = json!({"cmd_id": cmd_id, "line": line, "frame_seq": frame_seq, "mode": "drive"});
        ("computer.commands".to_owned(), json!({ "cmds": [cmd] }))
    };
    let asks = json!({"query_id": "ax_1", "at": {"x": 10, "y": 10, "frame_seq": 2}});
    let as_ever = [
        line("c_000000000001", "press nexttrack", 1),
        ("ax.query".to_owned(), asks),
        line("c_000000000002", "click 10 10", 2),
    ];
    let events = world.app.events().into_iter();
    let told = events.filter(|(kind, _)| ["ax.query", "computer.commands"].contains(&&**kind));
    assert_eq!(told.collect::<Vec<_>>(), as_ever);
}

/// Of the second reader: nine seconds are long. They turn it off and go on with their own work, or look something up.
#[tokio::test(flavor = "local", start_paused = true)]
async fn what_waited_goes_out_only_where_it_was_meant_to() {
    let field = |app: &str, name: &str| {
        let mut field = named("AXTextArea", name);
        field["app"] = app.into();
        field
    };
    let acts = |acts: bool| json!({"held": [], "pointer": {"x": 0, "y": 0}, "drive_consent": true, "acts": acts});
    for (words, lines) in [
        (WRITES_AND_SENDS, &["type \"llego tarde\"", "press return"][..]),
        ("Envíalo.", &["press return"]),
    ] {
        for looked in [Looked::Before, Looked::Last] {
            for (mode, is_elsewhere, acted, goes) in [
                (Mode::Drive, false, false, true),
                // Without a hand on anything: a swipe to another space, or an app that comes up by itself.
                (Mode::Drive, true, false, false),
                // They click on another chat, whose field looks the same.
                (Mode::Drive, false, true, false),
                // It works in an app of its own, and they go on in theirs.
                (Mode::Background, false, true, true),
            ] {
                let talk = Talk::with(&["undo"]);
                let Talk { world, desk, list } = &talk;
                world.place.terms.switch(mode).unwrap();
                world.say("client.state", acts(false)).await;
                world.app.focused.replace(Some(field("com.apple.MobileSMS", "Message")));
                world.place.client.did(Last::wrote(world.place.clock.now()));
                desk.tell(heard(words, false));
                sleep(Duration::from_millis(1)).await;
                desk.works_for(Some(TYPED));
                list.2.set(looked);
                let meanwhile = async {
                    sleep(Duration::from_secs(4)).await;
                    if is_elsewhere {
                        world.app.focused.replace(Some(field("com.apple.Terminal", "shell")));
                    }
                    world.say("client.state", acts(acted)).await;
                };
                let (came, ()) = join(desk.order(words).unwrap().run, meanwhile).await;
                let went = if goes { lines } else { &[] };
                let why = format!("{words} {looked:?} {mode:?}, elsewhere {is_elsewhere}, {acted}: {came:?}");
                assert_eq!(world.app.lines(), went, "{why}");
                assert!(goes || talk.asks() == 0, "{why}");
            }
        }
    }
}
