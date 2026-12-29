//! What they say instead of typing it, to a brain that the test plays.

use std::cell::RefCell;
use std::thread::sleep;

use dardo_kernel::Config;
use dardo_voice::{Heard, Lost};

use super::asking::{answers, brought, line, over_the_terminal};
use super::*;
use crate::fakes::FAKE_TERMINAL;
use crate::runner::{Question, Words};
use crate::testing::{Room, Script};
use crate::voice::Way;
use crate::voice::conversation::Conversation;
use crate::voice::ears::Model;
use crate::voice::listening::Listening;

const DOWN: UserEventKind = UserEventKind::Control { down: true };
const UP: UserEventKind = UserEventKind::Control { down: false };
const KEY: UserEventKind = UserEventKind::KeyDown { escape: false };

/// What the microphone gives while nobody says anything.
const HUM: i16 = 9;

/// Somebody in a room with a microphone, which another thread listens to otherwise.
struct Talking {
    world: World,
    room: Room,
    listening: Rc<RefCell<Listening>>,
    hums: bool,
}

/// `converses`: the microphone is open all the time.
fn talking(mode: Mode, converses: bool) -> Talking {
    beside(world(mode, None), converses)
}

fn beside(world: World, converses: bool) -> Talking {
    let mut talking = in_a_room(world, Room::default(), converses);
    talking.goes_on();
    talking.world.client.words();
    talking
}

/// Nobody has looked yet.
fn in_a_room(mut world: World, room: Room, converses: bool) -> Talking {
    let user = mem::replace(&mut world.client.user, Box::new(|| Ok(vec![])));
    let now = world.client.link.now();
    let (listening, voice) = Listening::new(user, Box::new(room.clone()), &Config::default(), converses, now);
    let way = Way {
        converses,
        missing: room.inside().missing,
        muted: Words::USUAL.muted,
        ..Way::default()
    };
    world.client.talks(voice, way);
    world.brain.heard();
    Talking {
        world,
        room,
        listening: Rc::new(listening.into()),
        hums: false,
    }
}

impl Talking {
    /// Both have a look, once.
    fn goes_on(&mut self) {
        self.listens();
        self.world.client.pump(Duration::ZERO).unwrap();
    }

    fn listens(&mut self) {
        let now = self.world.client.link.now();
        assert!(self.listening.borrow_mut().look(now));
    }

    /// So much time goes by, as in the program.
    fn wait(&mut self, time: Duration) {
        let until = self.world.client.link.now() + time;
        loop {
            if self.hums {
                self.room.sounds(HUM);
            }
            self.goes_on();
            let left = until.saturating_duration_since(self.world.client.link.now());
            if left.is_zero() {
                return;
            }
            self.world.client.pump(left.min(Duration::from_millis(20))).unwrap();
        }
    }

    fn say(&mut self, kind: &str, data: Value) {
        self.world.brain.say(kind, data);
        self.goes_on();
    }

    /// The brain hears that they talk, or that they have finished.
    fn they_talk(&mut self, active: bool) {
        self.say(ev::LIVE_ACTIVITY, json!({"who": "user", "active": active}));
    }

    /// The microphone gives a sound, and with that a conversation has begun.
    fn converses(mut self) -> Talking {
        self.room.gives(Heard::Hears);
        self.room.sounds(1);
        self.goes_on();
        self.say(ev::LIVE_STATE, json!({"on": true}));
        self.world.brain.heard();
        self.world.client.words();
        self.hums = true;
        self
    }

    /// The names of all that the brain was told, but for the noise of the room.
    fn heard(&mut self) -> Vec<String> {
        let all = self.world.brain.heard().into_iter();
        let all = all.filter(|(kind, data)| kind != "sound" || *data != HUM);
        all.map(|(kind, _)| kind).collect()
    }

    /// Control twice, held for so long the second time.
    fn presses(&mut self, t: f64, held: f64) {
        self.holds(t);
        self.world.user_does(UP, t + 0.2 + held);
        self.goes_on();
    }

    fn holds(&mut self, t: f64) {
        for (kind, t) in [(DOWN, t), (UP, t + 0.1), (DOWN, t + 0.2)] {
            self.world.user_does(kind, t);
        }
        self.goes_on();
    }

    /// With the keys down, for two seconds.
    fn says_one_thing(&mut self, t: f64) {
        self.holds(t);
        self.room.sounds(1);
        self.goes_on();
        self.world.user_does(UP, t + 2.2);
        self.goes_on();
        self.closes();
    }

    /// The last of its sound has come.
    fn closes(&mut self) {
        self.room.is_through();
        self.goes_on();
    }
}

#[test]
fn a_conversation_begins_with_the_first_sound_and_the_brain_sees_the_screen() {
    let mut they = talking(Mode::Drive, true);
    they.wait(Duration::from_secs(5));
    assert_eq!(they.heard(), [""; 0], "nobody waits at a microphone that gives nothing");
    they.room.sounds(1);
    they.goes_on();
    they.room.sounds(2);
    they.goes_on();
    let heard = they.world.brain.heard();
    assert_eq!(
        kinds(&heard),
        ["picture", ev::FRAME_META, ev::LIVE_START, "sound", "sound"]
    );
    assert_eq!(heard[2].1, json!({"speak": false}));
}

/// On Windows a yellow border is around the screen as long as it looks.
#[test]
fn while_nobody_wants_anything_nothing_shows_them_that_it_looks() {
    let mut they = talking(Mode::Drive, true);
    let looks = they.world.fakes.looks.clone();
    assert!(!looks.get(), "nobody has said a word yet");
    they = they.converses();
    for _ in 0..2 {
        they.they_talk(true);
        they.wait(Duration::from_secs(30));
        assert!(looks.get(), "it is told what is on the screen while they talk");
        they.they_talk(false);
        they.say(ev::LIVE_TRANSCRIPT, json!({"role": "agent", "text": "", "final": true}));
        they.wait(Duration::from_secs(8));
        assert!(looks.get(), "they may go on");
        they.wait(Duration::from_secs(3));
        assert!(!looks.get());
    }
    // What they typed goes on without a word.
    they.world.client.types("tidy up my desktop").unwrap();
    they.world.is_at(Label::Working);
    they.wait(Duration::from_secs(30));
    assert!(looks.get());
}

/// However short ago it has seen it.
#[test]
fn it_sees_what_they_begin_to_talk_about() {
    let mut they = talking(Mode::Drive, true).converses();
    for _ in 0..2 {
        they.they_talk(true);
        they.goes_on();
        assert_eq!(they.heard()[0], "picture");
        they.they_talk(false);
        they.say(ev::LIVE_TRANSCRIPT, json!({"role": "agent", "text": "", "final": true}));
        they.heard();
    }
    let mut they = talking(Mode::Drive, false);
    for t in [1.0, 5.0] {
        they.says_one_thing(t);
        assert_eq!(they.heard()[0], "picture", "with the keys");
        they.they_talk(false);
    }
}

#[test]
fn it_sees_the_screen_as_long_as_they_talk_or_something_is_done() {
    let mut they = talking(Mode::Drive, true).converses();
    let pictures = |they: &mut Talking| {
        they.wait(Duration::from_millis(3100));
        let heard = they.heard();
        heard.iter().filter(|kind| *kind == "picture").count()
    };
    assert_eq!(pictures(&mut they), 0, "nobody does anything");
    they.they_talk(true);
    they.goes_on();
    assert_eq!(they.heard()[0], "picture", "at once");
    assert_eq!(pictures(&mut they), 3);
    they.they_talk(false);
    assert_eq!(pictures(&mut they), 3, "it may be for Dardo");
    let is_through = json!({"role": "agent", "text": "", "final": true});
    they.they_talk(true);
    they.say(ev::LIVE_TRANSCRIPT, is_through.clone());
    they.heard();
    assert_eq!(pictures(&mut they), 3, "that was about what they said before");
    they.they_talk(false);
    they.say(ev::LIVE_TRANSCRIPT, is_through);
    they.heard();
    assert_eq!(pictures(&mut they), 0, "it is through with it");
    they.world
        .brain
        .say("computer.label.updated", json!({"label": "Listening", "thinks": true}));
    assert_eq!(pictures(&mut they), 4);
    they.world.brain.label(Label::Working);
    assert_eq!(pictures(&mut they), 3);
    they.world.brain.label(Label::Listening);
    they.goes_on();
    they.heard();
    assert_eq!(pictures(&mut they), 0);
}

/// Some services never say that they are through with what they heard.
#[test]
fn it_waits_a_minute_for_what_comes_of_their_words_and_no_longer() {
    let mut they = talking(Mode::Drive, true).converses();
    let sees_it_after = |they: &mut Talking, seconds| {
        assert_eq!(they.world.client.link.hear(Duration::from_secs(seconds)), Ok(None));
        they.heard();
        they.wait(Duration::from_secs(2));
        they.heard().contains(&"picture".to_owned())
    };
    they.they_talk(true);
    they.they_talk(false);
    assert!(sees_it_after(&mut they, 50));
    let words = json!({"role": "user", "text": "Open the calendar.", "final": true});
    they.say(ev::LIVE_TRANSCRIPT, words);
    assert!(sees_it_after(&mut they, 50), "something came of it");
    assert!(!sees_it_after(&mut they, 10));
    // With the keys it is told when nobody could read them.
    let mut they = talking(Mode::Drive, false);
    they.says_one_thing(1.0);
    assert!(sees_it_after(&mut they, 50));
    they.say("error", json!({"code": "audio", "message": "Try again."}));
    assert!(!sees_it_after(&mut they, 0));
}

/// As while a long text is typed. The other thread goes on listening.
#[test]
fn what_they_say_while_the_session_stands_still_waits_and_comes_in_order() {
    let mut they = talking(Mode::Drive, true).converses();
    for n in 0..250 {
        they.room.sounds(n);
        assert_eq!(they.world.client.link.hear(Duration::from_millis(40)), Ok(None));
        they.listens();
    }
    assert_eq!(they.heard(), [""; 0]);
    they.goes_on();
    let heard = they.world.brain.heard();
    let sounds: Vec<&Value> = heard
        .iter()
        .filter(|(kind, _)| kind == "sound")
        .map(|(_, n)| n)
        .collect();
    assert_eq!(sounds, (0..250).collect::<Vec<i32>>());
    assert!(!they.heard().contains(&ev::LIVE_STOP.to_owned()));
}

/// Hands that type for so long that somebody says something meanwhile, and then uses the mouse.
struct Slow {
    room: Room,
    user: Arc<Mutex<Vec<UserEvent>>>,
    listening: Rc<RefCell<Listening>>,
    now: Instant,
    clicks: bool,
}

impl Input for Slow {
    fn post(&mut self, _: &[PlannedEvent], _: Mode, _: Option<TargetBinding>) -> Result<(), String> {
        self.room.sounds(1);
        self.listening.borrow_mut().look(self.now);
        let click = UserEvent {
            kind: UserEventKind::MouseDown,
            tag: 0,
            t: 1.0,
        };
        self.user.lock().unwrap().extend(self.clicks.then_some(click));
        self.listening.borrow_mut().look(self.now);
        Ok(())
    }

    fn post_while(
        &mut self,
        events: &[PlannedEvent],
        mode: Mode,
        target: Option<TargetBinding>,
        goes_on: GoesOn<'_>,
    ) -> Result<(), String> {
        self.post(events, mode, target)?;
        goes_on()
    }
}

/// Once the brain knows what became of it, it asks about the next line, and a yes from before is
/// none to that. A stop comes after it, or the text would be typed again.
#[test]
fn what_they_say_while_it_types_comes_before_what_became_of_the_text() {
    for (clicks, then) in [(false, vec![]), (true, vec![ev::INPUT_NACK])] {
        let mut they = talking(Mode::Drive, true).converses();
        they.world.client.label = Label::Working;
        they.world.client.backends.input = Box::new(Slow {
            room: they.room.clone(),
            user: they.world.user.clone(),
            listening: they.listening.clone(),
            now: they.world.client.link.now(),
            clicks,
        });
        they.world.brain.ask_for(&["type \"a long text\""], 1);
        they.goes_on();
        let mut heard = they.heard();
        heard.retain(|kind| ["sound", ev::COMMAND_RESULTS, ev::INPUT_NACK].contains(&&**kind));
        assert_eq!(heard, [vec!["sound", ev::COMMAND_RESULTS], then].concat());
    }
}

/// Hands that type a hundred letters, and a brain that stops them once it has heard somebody.
struct Typist {
    room: Room,
    user: Arc<Mutex<Vec<UserEvent>>>,
    listening: Rc<RefCell<Listening>>,
    brain: Rc<RefCell<FakeBrain>>,
    now: Instant,
    /// What it stops at: they talk, or they have let go of the keys.
    hears: &'static str,
    typed: Rc<RefCell<Vec<usize>>>,
}

impl Input for Typist {
    fn post(&mut self, _: &[PlannedEvent], _: Mode, _: Option<TargetBinding>) -> Result<(), String> {
        unreachable!("a line that takes a while asks whether it goes on")
    }

    fn post_while(
        &mut self,
        _: &[PlannedEvent],
        _: Mode,
        _: Option<TargetBinding>,
        goes_on: GoesOn<'_>,
    ) -> Result<(), String> {
        self.typed.borrow_mut().push(0);
        for letter in 1..=100 {
            let does = |kinds: &[(UserEventKind, f64)]| {
                let events = kinds.iter().map(|&(kind, t)| UserEvent { kind, tag: 0, t });
                self.user.lock().unwrap().extend(events);
            };
            match letter {
                10 => does(&[(DOWN, 1.0), (UP, 1.1), (DOWN, 1.2)]),
                20 => drop(self.room.sounds(1)),
                30 => {
                    does(&[(UP, 3.0)]);
                    self.room.is_through();
                }
                _ => {}
            }
            self.listening.borrow_mut().look(self.now);
            goes_on()?;
            let mut brain = self.brain.borrow_mut();
            if brain.heard().iter().any(|(kind, _)| kind == self.hears) {
                brain.label(Label::Paused);
            }
            *self.typed.borrow_mut().last_mut().unwrap() = letter;
        }
        Ok(())
    }
}

#[test]
fn whoever_says_stop_while_it_types_does_not_wait_for_the_end_of_the_text() {
    for (converses, hears, typed) in [(true, "sound", 20), (false, ev::INPUT_AUDIO_END, 30)] {
        let mut they = match converses {
            true => talking(Mode::Drive, true).converses(),
            false => talking(Mode::Drive, false),
        };
        they.hums = false;
        they.world.client.label = Label::Working;
        they.world.brain.ask_for(&["type \"a long text\"", "press return"], 1);
        let brain = Rc::new(RefCell::new(they.world.brain.leaves()));
        let all = Rc::new(RefCell::new(vec![]));
        they.world.client.backends.input = Box::new(Typist {
            room: they.room.clone(),
            user: they.world.user.clone(),
            listening: they.listening.clone(),
            brain: brain.clone(),
            now: they.world.client.link.now(),
            hears,
            typed: all.clone(),
        });
        they.goes_on();
        assert_eq!(*all.borrow(), [typed], "and the next line is not begun");
        they.goes_on();
        // The brain has dropped both, and they know that they have said so.
        let mut brain = brain.borrow_mut();
        assert_eq!(brain.told(ev::COMMAND_RESULTS), [Value::Null; 0]);
        assert_eq!(they.world.client.words(), [""; 0]);
        assert!(they.world.client.queue.is_empty() && they.world.client.label == Label::Paused);
        // And it goes on with whatever they ask for next.
        brain.label(Label::Working);
        brain.ask_for(&["wait 1"], 1);
        they.wait(Duration::from_millis(20));
        assert_eq!(outcomes(&brain.told(ev::COMMAND_RESULTS)), ["ok"]);
    }
}

/// Hands that type for as long as nobody listens.
struct Patient {
    room: Room,
    user: Arc<Mutex<Vec<UserEvent>>>,
}

impl Input for Patient {
    fn post(&mut self, _: &[PlannedEvent], _: Mode, _: Option<TargetBinding>) -> Result<(), String> {
        let event = |(kind, t)| UserEvent { kind, tag: 0, t };
        self.user
            .lock()
            .unwrap()
            .extend([(DOWN, 1.0), (UP, 1.1), (DOWN, 1.2)].map(event));
        for _ in 0..20_000 {
            if self.room.is_open() {
                return Ok(());
            }
            sleep(Duration::from_millis(1));
        }
        Err("nobody listens".into())
    }
}

/// The one test with the thread and a real clock. It waits for up to 20 seconds.
#[test]
fn the_keys_open_the_microphone_while_a_line_is_being_typed() {
    let (room, user) = (Room::default(), Arc::new(Mutex::new(vec![])));
    let hands = Patient {
        room: room.clone(),
        user: user.clone(),
    };
    let mut world = with(Mode::Drive, None, Platform::Linux, |backends| {
        backends.input = Box::new(hands)
    })
    .at_work();
    world.client.user = Box::new(move || Ok(mem::take(&mut *user.lock().unwrap())));
    world
        .client
        .listen(Box::new(room.clone()), &Config::default(), Way::default())
        .unwrap();
    // The speech model is ready once they have read it.
    for _ in 0..20_000 {
        if !world.client.words().is_empty() {
            break;
        }
        sleep(Duration::from_millis(1));
        world.client.pump(Duration::ZERO).unwrap();
    }
    assert_eq!(world.does(&["type \"a long text\""]), ["ok"]);
    drop(world);
    assert!(!room.is_open(), "it closes with the session");
}

/// It goes on by itself otherwise, in the middle of a "no".
#[test]
fn a_question_waits_as_long_as_they_say_something_to_it() {
    let mut they = talking(Mode::Drive, true).converses();
    let question = json!({"confirm_id": "c", "summary": "Send it", "countdown_s": 5, "by_itself": true});
    they.say("confirm.request", question);
    they.wait(Duration::from_secs(3));
    let stands = line(&they.world);
    they.they_talk(true);
    they.wait(Duration::from_secs(30));
    assert_eq!(line(&they.world), stands);
    // It was a cough, and nobody tells.
    they.they_talk(false);
    they.wait(Duration::from_secs(5));
    assert!(answers(&mut they.world).is_empty());
    they.wait(Duration::from_millis(1100));
    assert_eq!(answers(&mut they.world), [true]);
}

#[test]
fn what_nobody_heard_is_no_yes() {
    // Where it needs a yes, they can say or type it once more.
    for (by_itself, answer) in [(true, vec![false]), (false, vec![])] {
        let mut they = talking(Mode::Drive, true).converses();
        let question = json!({"confirm_id": "c", "summary": "Send it", "countdown_s": 60, "by_itself": by_itself});
        they.say("confirm.request", question);
        they.they_talk(true);
        they.room.loses_it(Lost::Gone);
        they.goes_on();
        assert_eq!(answers(&mut they.world), answer);
        assert_eq!(line(&they.world).is_some(), !by_itself);
    }
}

/// "Yes" was the answer. What was none leaves the question where they read it.
#[test]
fn a_question_that_they_have_answered_is_not_shown_again() {
    let question = json!({"confirm_id": "c", "summary": "Send it?", "countdown_s": 60});
    let words = json!({"role": "user", "text": "Yes.", "final": true});
    for (is_it, shown) in [(true, 1), (false, 2)] {
        let mut they = talking(Mode::Drive, true).converses();
        they.world.brain.say("confirm.request", question.clone());
        they.world.brain.say(ev::LIVE_TRANSCRIPT, words.clone());
        if is_it {
            they.world.brain.label(Label::Working);
        }
        let mut terminal = Script::new([]).replying([]);
        terminal.is_over = true;
        let end = Conversation::default().next(&mut they.world.client, &mut terminal);
        assert_eq!((end, &terminal.told[..]), (Ok(None), &["\n> Yes.".to_owned()][..]));
        assert_eq!(terminal.shown, vec!["Send it? yes or no:"; shown]);
    }
}

/// What went well is over, and the next thing can be refused at once.
#[test]
fn what_became_of_one_order_says_nothing_of_the_next_one() {
    let mut they = talking(Mode::Drive, true).converses();
    for state in ["running", "done"] {
        let task = json!({"task_id": 1, "state": state, "title": "x", "origin": "user"});
        they.world.brain.say(ev::TASK_UPDATED, task);
    }
    let refused = json!({"code": "audio", "message": "I did not hear that."});
    they.world.brain.say(ev::ERROR, refused);
    let mut terminal = Script::new([]).replying([]);
    terminal.is_over = true;
    let mut conversation = Conversation::default();
    for _ in 0..3 {
        let end = conversation.next(&mut they.world.client, &mut terminal);
        assert_eq!(end, Ok(None), "nobody types");
    }
    assert_eq!(terminal.told, ["Done", "I did not hear that."]);
}

/// They can say yes and type it in the same moment. It would be the next thing to do.
#[test]
fn what_they_typed_for_a_question_goes_with_it_and_nothing_else() {
    for (is_said, typed, left) in [(true, &["yes"][..], 0), (false, &["no", "open the calendar"], 1)] {
        let mut they = talking(Mode::Drive, true).converses();
        let question = json!({"confirm_id": "c", "summary": "Send it?", "countdown_s": 60});
        they.say("confirm.request", question);
        let (mut stands, mut terminal) = (Question::default(), Script::new([]).replying([]));
        let mut heeds = |they: &mut Talking, terminal: &mut Script| {
            stands.heed(&mut they.world.client, terminal, false).unwrap();
        };
        heeds(&mut they, &mut terminal);
        if is_said {
            they.world.is_at(Label::Working);
        }
        terminal.waiting = typed.iter().map(|line| line.to_string()).collect();
        heeds(&mut they, &mut terminal);
        heeds(&mut they, &mut terminal);
        assert_eq!(terminal.waiting.len(), left, "{typed:?}");
    }
}

/// Windows plays a chime for it, two seconds long. The clock stood still for that as for
/// somebody who talks, and at times it was a word of theirs: "Oh."
#[test]
fn no_bell_rings_beside_a_microphone_that_is_open() {
    let question = json!({"confirm_id": "c", "summary": "Send it", "countdown_s": 5, "by_itself": true});
    for is_open in [true, false] {
        let mut they = talking(Mode::Drive, true).converses();
        if !is_open {
            they.world.client.types("mute").unwrap();
            they.closes();
        }
        they.say("confirm.request", question.clone());
        let mut terminal = Script::new([]).replying([]);
        Question::default()
            .heed(&mut they.world.client, &mut terminal, false)
            .unwrap();
        assert_eq!((terminal.shown.len(), terminal.rang), (1, !is_open));
    }
}

/// They talk on in the window that they were in. Whoever types stays in the terminal.
#[test]
fn after_a_spoken_answer_their_window_is_in_front_again() {
    let question = json!({"confirm_id": "c", "cmd_id": "0", "summary": "Send it?", "countdown_s": 60});
    for esc in [false, true] {
        let world = over_the_terminal(Mode::Drive);
        world.fakes.desk.borrow_mut().terminal = Some(FAKE_TERMINAL);
        let mut they = beside(world, true).converses();
        they.say("confirm.request", question.clone());
        assert_eq!(brought(&they.world), [FAKE_TERMINAL]);
        match esc {
            true => they.world.escape_twice(),
            // They said no.
            false => they.world.brain.label(Label::Listening),
        }
        they.goes_on();
        assert_eq!((line(&they.world), brought(&they.world)), (None, vec![7]), "Esc: {esc}");
    }
    let mut typing = over_the_terminal(Mode::Drive);
    typing.brain.say("confirm.request", question);
    typing.client.pump(Duration::ZERO).unwrap();
    typing.is_at(Label::Listening);
    assert_eq!(brought(&typing), [FAKE_TERMINAL]);
}

/// They have changed their mind, and their window comes back all the same.
#[test]
fn a_yes_that_waits_for_the_window_is_none_any_more_after_a_stop() {
    let world = over_the_terminal(Mode::Drive);
    world.fakes.desk.borrow_mut().stuck.push(7);
    let mut they = beside(world, true).converses();
    they.world.client.terminal = Some(FAKE_TERMINAL);
    let question = json!({"confirm_id": "c", "cmd_id": "0", "summary": "Send it?", "countdown_s": 60});
    they.say("confirm.request", question);
    they.world.client.answer("yes").unwrap();
    they.world.escape_twice();
    they.goes_on();
    they.world.fakes.desk.borrow_mut().windows.as_mut().unwrap().front = Some(7);
    they.wait(Duration::from_secs(2));
    assert!(answers(&mut they.world).is_empty());
    assert_eq!(brought(&they.world), [FAKE_TERMINAL, 7]);
}

/// The brain says no word when there was nothing to stop.
#[test]
fn esc_twice_at_rest_stops_nothing_that_they_ask_for_afterwards() {
    let mut they = talking(Mode::Drive, true).converses();
    they.world.escape_twice();
    they.goes_on();
    let late = "bad_command: stopped by the user";
    assert_eq!(they.world.does(&["press a"]), [late], "it was on its way");
    they.wait(STOPS);
    they.world.is_at(Label::Working);
    assert_eq!(they.world.does(&["press a"]), ["ok"]);
}

/// They think aloud and write in another window.
#[test]
fn as_long_as_it_only_thinks_their_hands_are_in_nobodys_way() {
    let mut they = talking(Mode::Drive, true).converses();
    let stops = |they: &mut Talking| {
        they.world.user_does(KEY, 9.0);
        they.world.user_does(UserEventKind::MouseDown, 9.1);
        they.goes_on();
        let told = they.world.client.words();
        (they.heard().contains(&ev::INPUT_NACK.to_owned()), told.len())
    };
    they.they_talk(true);
    assert_eq!(stops(&mut they), (false, 0));
    they.they_talk(false);
    they.say("computer.label.updated", json!({"label": "Listening", "thinks": true}));
    assert_eq!(stops(&mut they), (false, 0));
    they.say("computer.label.updated", json!({"label": "Working"}));
    assert_eq!(stops(&mut they), (true, 1));
}

#[test]
fn muted_it_does_what_it_is_at_and_then_the_conversation_ends() {
    let mut they = talking(Mode::Drive, true).converses();
    they.world.brain.label(Label::Working);
    they.goes_on();
    they.presses(1.0, 0.1);
    they.closes();
    let heard = they.world.brain.heard();
    let silence: Vec<&Value> = heard
        .iter()
        .filter(|(kind, _)| kind == "sound")
        .map(|(_, n)| n)
        .collect();
    assert_eq!(silence, [0; 150], "the brain counts time by the sound");
    assert!(!kinds(&heard).contains(&ev::LIVE_STOP));
    assert_eq!(they.world.does(&["press a"]), ["ok"]);
    they.wait(Duration::from_secs(5));
    assert!(!they.heard().contains(&ev::LIVE_STOP.to_owned()));
    they.world.brain.label(Label::Listening);
    they.wait(Duration::from_secs(2));
    assert_eq!(they.heard().last().unwrap(), ev::LIVE_STOP);
}

/// It would wait for the end of a sentence for ever.
#[test]
fn a_microphone_that_gives_no_sound_is_a_quiet_room_for_the_brain() {
    let mut they = talking(Mode::Drive, true).converses();
    they.they_talk(true);
    they.heard();
    they.hums = false;
    they.wait(Duration::from_secs(3));
    let silence = they.heard().iter().filter(|kind| *kind == "sound").count();
    assert_eq!(silence, 150);
    let says = "The microphone stopped: no sound comes from it. You can type meanwhile.";
    assert_eq!(they.world.client.words(), [says]);
}

/// The answer to what began it is still on its way then.
#[test]
fn a_conversation_that_nobody_wants_any_more_does_not_begin() {
    let mut they = talking(Mode::Drive, true);
    they.room.sounds(1);
    they.goes_on();
    they.presses(1.0, 0.1);
    they.closes();
    they.goes_on();
    assert_eq!(they.heard().last().unwrap(), ev::LIVE_STOP);
    they.say(ev::LIVE_STATE, json!({"on": true}));
    assert_eq!(they.heard(), [ev::LIVE_STOP]);
    they.say(ev::LIVE_STATE, json!({"on": false}));
    assert_eq!(they.heard(), [""; 0]);
}

#[test]
fn what_is_still_on_its_way_after_a_spoken_mute_begins_nothing() {
    let mut they = talking(Mode::Drive, true).converses();
    they.room.sounds(1);
    they.say(ev::LIVE_STATE, json!({"on": false, "muted": true}));
    they.heard();
    they.room.sounds(2);
    they.goes_on();
    they.closes();
    assert!(!they.room.is_open());
    assert_eq!(they.heard(), [""; 0]);
    assert_eq!(they.world.client.words(), [Words::USUAL.muted]);
    // Unmuted, all begins again.
    they.world.client.types("unmute").unwrap();
    they.goes_on();
    they.room.sounds(3);
    they.goes_on();
    assert_eq!(they.heard().last().unwrap(), "sound");
    assert!(they.room.is_open());
}

#[test]
fn when_nobody_answers_they_read_why_and_it_is_tried_again() {
    let mut they = talking(Mode::Drive, true).converses();
    let fails = |they: &mut Talking| {
        they.say(ev::LIVE_STATE, json!({"on": false, "error": "sign in to Claude Code"}));
        they.room.sounds(1);
        they.goes_on();
        they.closes();
        they.world.client.words()
    };
    assert_eq!(fails(&mut they), ["I stopped listening: sign in to Claude Code"]);
    assert_eq!(they.heard(), [ev::LIVE_STOP], "nothing begins at once");
    for pause in [1, 2, 4] {
        assert!(!they.room.is_open());
        they.wait(Duration::from_secs(pause));
        they.room.sounds(1);
        they.goes_on();
        assert!(they.heard().contains(&ev::LIVE_START.to_owned()), "after {pause}");
        assert_eq!(fails(&mut they), [""; 0], "they know it");
    }
    they.wait(Duration::from_secs(8));
    they.room.sounds(1);
    they.goes_on();
    they.say(ev::LIVE_STATE, json!({"on": true}));
    assert_eq!(they.world.client.words(), ["Listening."]);
    // Whoever presses the keys for it reads what comes of that, also when it is the same.
    fails(&mut they);
    they.presses(1.0, 0.1);
    they.room.gives(Heard::Hears);
    they.room.sounds(1);
    they.goes_on();
    assert_eq!(they.world.client.words(), ["Listening."]);
    assert_eq!(fails(&mut they), ["I stopped listening: sign in to Claude Code"]);
}

/// A screen that shows nothing for a while, as when they lock it.
struct Dark {
    screen: Box<dyn Capture>,
    is_locked: Rc<Cell<bool>>,
}

impl Capture for Dark {
    fn displays(&self) -> Vec<[f64; 4]> {
        self.screen.displays()
    }
    fn windows(&self) -> Vec<WindowInfo> {
        self.screen.windows()
    }
    fn grab(&mut self, display: u32, plan: &CapturePlan) -> Result<Option<Frame>, String> {
        match self.is_locked.get() {
            true => Err("no frame".into()),
            false => self.screen.grab(display, plan),
        }
    }
}

const SEES_NOTHING: &str = "I no longer see the screen, so I stopped. (no frame)";

fn at_a_screen_that_locks(app: Option<&str>, converses: bool) -> (Talking, Rc<Cell<bool>>) {
    let is_locked = Rc::new(Cell::new(false));
    let world = with(Mode::Drive, app, Platform::Windows, |backends| {
        let screen = mem::replace(&mut backends.capture, Box::new(FakeCapture::new()));
        backends.capture = Box::new(Dark {
            screen,
            is_locked: is_locked.clone(),
        });
    });
    (beside(world, converses), is_locked)
}

/// Whoever walks past a locked computer and talks does not end Dardo with that.
#[test]
fn at_a_locked_screen_it_hears_nobody_and_looks_again_by_itself() {
    let (they, is_locked) = at_a_screen_that_locks(None, true);
    let mut they = they.converses();
    is_locked.set(true);
    they.wait(Duration::from_secs(60));
    assert!(
        they.room.is_open() && they.world.client.words().is_empty(),
        "nobody talks"
    );
    they.they_talk(true);
    they.goes_on();
    they.closes();
    assert_eq!(they.world.client.words(), [SEES_NOTHING]);
    let heard = they.heard();
    assert!(heard.contains(&ev::LIVE_STOP.to_owned()));
    assert!(!heard.contains(&ev::INPUT_NACK.to_owned()), "there was nothing to stop");
    // Soon at first, and then every ten seconds: they may be back.
    they.hums = false;
    for pause in [1, 2, 4, 8, 10, 10] {
        assert!(!they.room.is_open());
        they.wait(Duration::from_secs(pause));
        assert!(they.room.sounds(1), "after {pause}");
        they.goes_on();
        they.goes_on();
        they.closes();
        assert_eq!(they.world.client.words(), [""; 0], "they know it");
        assert!(!they.heard().contains(&ev::LIVE_START.to_owned()));
    }
    is_locked.set(false);
    they.wait(Duration::from_secs(10));
    they.room.sounds(1);
    they.goes_on();
    assert_eq!(
        they.heard()[..3],
        ["picture", ev::FRAME_META, ev::LIVE_START].map(String::from)
    );
    they.say(ev::LIVE_STATE, json!({"on": true}));
    assert_eq!(they.world.client.words(), ["Listening."]);
    // That nobody converses with them is another trouble.
    is_locked.set(true);
    they.they_talk(true);
    they.goes_on();
    assert_eq!(they.world.client.words(), [SEES_NOTHING]);
    is_locked.set(false);
    they.goes_on();
    they.closes();
    they.wait(Duration::from_secs(10));
    they.room.sounds(1);
    they.goes_on();
    they.say(ev::LIVE_STATE, json!({"on": false, "error": "sign in to Claude Code"}));
    assert_eq!(
        they.world.client.words(),
        ["I stopped listening: sign in to Claude Code"]
    );
}

#[test]
fn what_goes_on_while_they_lock_the_screen_ends_and_dardo_does_not() {
    for converses in [true, false] {
        let (mut they, is_locked) = at_a_screen_that_locks(None, converses);
        if converses {
            they = they.converses();
        }
        they.world.client.types("tidy up my desktop").unwrap();
        they.world.is_at(Label::Working);
        they.heard();
        is_locked.set(true);
        they.wait(Duration::from_secs(1));
        assert_eq!(they.world.client.words().last().unwrap(), SEES_NOTHING);
        let nack = they.world.brain.told(ev::INPUT_NACK);
        assert_eq!(nack.len(), 1);
        assert_eq!(nack[0]["scope"], "permission");
        they.world.brain.label(Label::Paused);
        they.wait(Duration::from_secs(20));
        assert_eq!(they.world.client.words(), [""; 0]);
        // Whoever types is there, and reads why nothing comes of it.
        assert_eq!(they.world.client.types("go on"), Err("no frame".into()));
    }
}

#[test]
fn with_the_keys_down_they_read_each_time_that_it_sees_nothing() {
    let (mut they, is_locked) = at_a_screen_that_locks(None, false);
    is_locked.set(true);
    for t in [1.0, 5.0] {
        they.says_one_thing(t);
        assert_eq!(they.world.client.words(), [SEES_NOTHING]);
        assert_eq!(they.heard(), [ev::LIVE_STOP], "nobody hears what they say then");
    }
    is_locked.set(false);
    they.says_one_thing(9.0);
    assert_eq!(they.world.client.words(), [""; 0]);
    let all = ["picture", ev::FRAME_META, "sound", ev::INPUT_AUDIO_END];
    assert_eq!(they.heard(), all);
}

/// Nobody tells them that it sees again, and hours can lie between two times.
#[test]
fn whoever_has_muted_it_reads_each_time_that_something_of_theirs_ends_with_the_screen() {
    let (they, is_locked) = at_a_screen_that_locks(None, true);
    let mut they = they.converses();
    they.hums = false;
    they.world.client.types("mute").unwrap();
    they.goes_on();
    they.closes();
    they.goes_on();
    they.world.client.words();
    for t in [10.0, 20.0] {
        they.world.client.types("tidy up my desktop").unwrap();
        they.world.is_at(Label::Working);
        is_locked.set(true);
        they.wait(Duration::from_secs(1));
        assert_eq!(they.world.client.words(), [SEES_NOTHING], "{t}");
        they.wait(Duration::from_secs(5));
        assert_eq!(they.world.client.words(), [""; 0], "the brain only takes long to stop");
        they.says_one_thing(t);
        assert_eq!(they.world.client.words(), [SEES_NOTHING], "with the keys down, {t}");
        they.world.is_at(Label::Paused);
        is_locked.set(false);
    }
}

/// Nobody hears what they say then, however long it stays open. They have typed `unmute`, so no
/// key goes up that closes it.
#[test]
fn what_opened_for_one_thing_closes_when_it_sees_nothing_and_the_next_time_they_are_heard() {
    let (mut they, is_locked) = at_a_screen_that_locks(None, false);
    is_locked.set(true);
    they.world.client.types("unmute").unwrap();
    they.listens();
    they.room.gives(Heard::Hears);
    they.goes_on();
    assert_eq!(they.world.client.words(), [SEES_NOTHING], "and not that it listens");
    they.goes_on();
    assert!(!they.room.is_open());
    they.closes();
    is_locked.set(false);
    they.heard();
    they.world.client.types("unmute").unwrap();
    they.goes_on();
    they.room.gives(Heard::Hears);
    they.room.sounds(1);
    they.goes_on();
    let says = "I am listening. Type mute when you have said it.";
    assert_eq!(they.world.client.words(), [says]);
    they.world.client.types("mute").unwrap();
    they.goes_on();
    they.closes();
    let all = ["picture", ev::FRAME_META, "sound", ev::INPUT_AUDIO_END];
    assert_eq!(they.heard(), all);
}

/// With the keys that the desktop has for it, a short press unmutes it, and it opens before
/// anybody knows how short that is.
#[test]
fn whoever_unmutes_it_while_it_sees_nothing_is_heard_once_it_does() {
    let talk = |down| UserEventKind::Talk { down };
    let (they, is_locked) = at_a_screen_that_locks(None, true);
    let mut they = they.converses();
    they.hums = false;
    they.world.client.types("mute").unwrap();
    they.goes_on();
    they.closes();
    is_locked.set(true);
    they.world.user_does(talk(true), 5.0);
    they.goes_on();
    assert_eq!(they.world.client.words().last().unwrap(), SEES_NOTHING);
    they.listens();
    they.world.user_does(talk(false), 5.1);
    they.goes_on();
    is_locked.set(false);
    they.heard();
    they.wait(Duration::from_secs(1));
    they.room.sounds(1);
    they.goes_on();
    let all = ["picture", ev::FRAME_META, ev::LIVE_START, "sound"];
    assert_eq!(they.heard(), all);
}

/// It does not come back, and without a voice nobody would look again.
#[test]
fn a_closed_app_ends_the_session_of_whoever_talks_too() {
    for (is_closed, converses, ends) in [
        (true, true, Err("Notes was closed".into())),
        (false, true, Ok(None)),
        (false, false, Ok(None)),
    ] {
        let (mut they, is_locked) = at_a_screen_that_locks(Some("Notes"), converses);
        they.world.is_at(Label::Working);
        is_locked.set(true);
        if is_closed {
            they.world.fakes.alive.borrow_mut().clear();
        }
        they.world.client.due = they.world.client.link.now();
        assert_eq!(they.world.client.pump(Duration::ZERO), ends);
    }
    let (mut they, is_locked) = at_a_screen_that_locks(None, true);
    they.world.client.talk = None;
    is_locked.set(true);
    assert_eq!(they.world.client.pump(Duration::ZERO), Err("no frame".into()));
}

/// A screen that they shared until now.
struct NoLongerShared;

impl Capture for NoLongerShared {
    fn displays(&self) -> Vec<[f64; 4]> {
        FakeCapture::new().displays()
    }
    fn windows(&self) -> Vec<WindowInfo> {
        vec![]
    }
    fn grab(&mut self, _: u32, _: &CapturePlan) -> Result<Option<Frame>, String> {
        Err("the sharing has ended".into())
    }
    fn is_over(&self) -> bool {
        true
    }
}

/// On Wayland they read that this ends Dardo, and GNOME does it when they lock the computer.
/// Whoever looked again and again would have the microphone and never see anything.
#[test]
fn whoever_ends_the_sharing_of_the_screen_ends_the_session_also_when_they_talk() {
    for converses in [true, false] {
        let mut they = talking(Mode::Drive, converses);
        they.world.client.backends.capture = Box::new(NoLongerShared);
        if !converses {
            they.world.user_does(DOWN, 1.0);
            they.world.user_does(UP, 1.1);
            they.world.user_does(DOWN, 1.2);
        }
        they.listens();
        they.room.sounds(1);
        they.listens();
        let end = they.world.client.pump(Duration::ZERO);
        assert_eq!(end, Err("the sharing has ended".into()), "converses: {converses}");
    }
}

/// It tells it a moment after they have begun, and nobody reads that before a line is over. Nobody
/// would ever tell then that they have finished.
#[test]
fn that_they_talk_shows_the_brain_nothing_once_nobody_hears_them_any_more() {
    let closes: [fn(&mut Talking); 2] = [
        |they| they.world.client.types("mute").unwrap(),
        |they| {
            they.world.is_at(Label::Working);
            they.room.is_used_by(&["Zoom"]);
            they.wait(Duration::from_millis(600));
        },
    ];
    for closes in closes {
        let mut they = talking(Mode::Drive, true).converses();
        they.hums = false;
        closes(&mut they);
        they.closes();
        they.they_talk(true);
        they.world.is_at(Label::Listening);
        they.goes_on();
        assert!(they.heard().contains(&ev::LIVE_STOP.to_owned()));
        they.wait(Duration::from_secs(10));
        assert_eq!(they.heard(), [""; 0]);
    }
}

/// Muted, it can still be at what they have asked for, and what it hears then is said to the same
/// conversation. That would take it for the next order.
#[test]
fn what_came_with_a_shortcut_is_no_order_to_a_conversation_that_goes_on() {
    let unheard = "Another key or a click came with it, so I did not hear that.";
    for (held, reads) in [(0.6, vec![]), (3.0, vec![unheard])] {
        let mut they = talking(Mode::Guide, true).converses();
        they.hums = false;
        they.world.is_at(Label::Working);
        they.world.client.types("mute").unwrap();
        they.goes_on();
        they.closes();
        they.world.client.words();
        they.holds(5.0);
        they.room.sounds(1);
        they.goes_on();
        they.they_talk(true);
        they.heard();
        they.world.user_does(KEY, 5.2 + held);
        they.goes_on();
        they.closes();
        let mut heard = they.heard();
        heard.retain(|kind| kind == "sound" || kind == ev::LIVE_STOP);
        assert_eq!(heard, [ev::LIVE_STOP], "held for {held}");
        assert_eq!(they.world.client.words(), reads);
    }
}

#[test]
fn on_a_call_what_was_half_heard_is_for_nobody_and_the_work_goes_on() {
    for (talks, ends) in [(true, true), (false, false)] {
        let mut they = talking(Mode::Drive, true).converses();
        they.world.brain.label(Label::Working);
        they.goes_on();
        if talks {
            they.they_talk(true);
        }
        they.room.is_used_by(&["Zoom"]);
        they.wait(Duration::from_millis(600));
        they.closes();
        assert!(!they.room.is_open());
        assert_eq!(they.heard().contains(&ev::LIVE_STOP.to_owned()), ends, "talks: {talks}");
        let says = "Zoom uses the microphone. I'll listen again after that. To be heard now, type unmute.";
        assert_eq!(they.world.client.words(), [says]);
    }
}

#[test]
fn with_the_keys_down_they_say_what_they_would_type() {
    let mut they = talking(Mode::Drive, false);
    they.holds(1.0);
    they.room.sounds(1);
    they.goes_on();
    assert_eq!(they.heard(), ["picture", ev::FRAME_META, "sound"]);
    they.world.user_does(UP, 3.0);
    they.goes_on();
    they.room.sounds(2);
    they.closes();
    assert_eq!(they.heard(), ["sound", ev::INPUT_AUDIO_END]);
    let began = |said| json!({"at": 1.0, "said": said});
    they.they_talk(false);
    they.say(ev::ORDER_BEGAN, began("open the calendar"));
    assert_eq!(they.world.client.words(), ["\n> open the calendar"]);
    // What they type they have read already.
    they.says_one_thing(5.0);
    they.world.client.types("close it").unwrap();
    they.say(ev::ORDER_BEGAN, began("close it"));
    assert_eq!(they.world.client.words(), [""; 0]);
}

/// They have muted it, and it still works for them.
#[test]
fn with_the_keys_down_they_can_say_something_to_what_goes_on() {
    let mut they = talking(Mode::Drive, true).converses();
    they.world.brain.label(Label::Working);
    they.goes_on();
    they.presses(1.0, 0.1);
    they.closes();
    they.heard();
    they.says_one_thing(3.0);
    let heard = they.heard();
    let sounds = heard.iter().filter(|kind| *kind == "sound").count();
    assert_eq!(
        (sounds, heard.len()),
        (1 + 150, 1 + 150),
        "it ends as in a conversation"
    );
}

#[test]
fn of_a_press_of_the_keys_the_brain_forgets_what_it_heard() {
    let mut they = talking(Mode::Drive, false);
    they.holds(1.0);
    they.room.sounds(1);
    they.goes_on();
    they.heard();
    they.world.user_does(UP, 1.3);
    they.goes_on();
    they.closes();
    assert_eq!(they.heard(), [ev::LIVE_STOP]);
}

/// The brain writes it down, however long that takes, and says when it knows it.
#[test]
fn a_question_waits_until_it_is_known_what_they_said_with_the_keys_down() {
    let mut they = talking(Mode::Drive, false);
    let question = json!({"confirm_id": "c", "summary": "Send it", "countdown_s": 5, "by_itself": true});
    they.say("confirm.request", question);
    they.holds(1.0);
    they.wait(Duration::from_secs(20));
    they.world.user_does(UP, 21.0);
    they.goes_on();
    they.closes();
    they.wait(Duration::from_secs(20));
    assert!(answers(&mut they.world).is_empty());
    they.they_talk(false);
    they.wait(Duration::from_secs(6));
    assert_eq!(answers(&mut they.world), [true]);
}

#[test]
fn mute_and_unmute_can_be_typed() {
    let mut they = talking(Mode::Drive, true).converses();
    they.world.client.types("mute").unwrap();
    they.goes_on();
    they.closes();
    assert!(!they.room.is_open());
    they.world.client.types("Unmute").unwrap();
    they.goes_on();
    assert!(they.room.is_open());
    assert!(!they.heard().contains(&ev::INPUT_TEXT_APPEND.to_owned()));
    they.world.client.types("open the calendar").unwrap();
    assert_eq!(they.heard(), ["picture", ev::FRAME_META, ev::INPUT_TEXT_APPEND]);
}

/// It is no answer, and the question stands on.
#[test]
fn whoever_types_mute_at_a_question_has_not_answered_it() {
    let mut they = talking(Mode::Drive, true).converses();
    let question = json!({"confirm_id": "c", "summary": "Send it", "countdown_s": 5, "by_itself": true});
    they.say("confirm.request", question);
    they.wait(Duration::from_secs(4));
    they.world.client.answer("mute").unwrap();
    they.goes_on();
    they.closes();
    assert!(!they.room.is_open());
    assert!(!they.heard().contains(&ev::INPUT_TEXT_APPEND.to_owned()));
    they.wait(Duration::from_secs(4));
    assert_eq!(line(&they.world).unwrap(), "Send it in 1 s. Type no to stop it.");
}

/// It would do what it has written itself, as if they had typed it.
#[test]
fn what_the_agent_types_into_the_terminal_is_no_order_of_theirs() {
    for (front, may_be) in [(Some(FAKE_TERMINAL), true), (Some(7), false), (None, true)] {
        let mut they = talking(Mode::Drive, true).converses();
        let mut desk = they.world.fakes.desk.borrow_mut();
        match front {
            Some(front) => desk.windows.as_mut().unwrap().front = Some(front),
            None => desk.windows = None,
        }
        drop(desk);
        they.world.brain.label(Label::Working);
        they.goes_on();
        // What stands in the terminal then, and is taken for what they want.
        let order = |they: &mut Talking| {
            let mut terminal = Script::new([]).replying([]);
            terminal.waiting = ["rm x".into()].into();
            terminal.is_over = true;
            Conversation::default().next(&mut they.world.client, &mut terminal)
        };
        let theirs = || Ok(Some("rm x".to_owned()));
        assert_eq!(they.world.does(&["click 100 60"]), ["ok"]);
        assert_eq!(order(&mut they), theirs(), "a click writes nothing");
        let lines = ["type \"rm x\"", "press return"];
        let expected = if may_be { Ok(None) } else { theirs() };
        assert_eq!(they.world.does(&lines), ["ok", "ok"]);
        // However long nobody looked.
        they.world.wait(Duration::from_secs(1));
        assert_eq!(order(&mut they), expected, "{front:?}");
        assert_eq!(order(&mut they), theirs());
        // It can take a moment until it is there.
        assert_eq!(they.world.does(&lines), ["ok", "ok"]);
        they.world.client.may_have_typed_there();
        assert_eq!(order(&mut they), expected, "{front:?}");
    }
}

#[test]
fn whoever_took_over_does_not_read_that_it_stopped_as_well() {
    let mut they = talking(Mode::Drive, true).converses();
    they.say(ev::ORDER_BEGAN, json!({"at": 1.0, "said": "x"}));
    they.world.brain.label(Label::Working);
    they.goes_on();
    they.world.user_does(UserEventKind::MouseDown, 5.0);
    they.goes_on();
    let order = json!({"at": 1.0, "said": "x", "by": "voice", "did": [], "ended": "stopped by hand", "took_ms": 9});
    they.say(ev::ORDER_ENDED, order);
    let why = "It stopped because you used the mouse or the keyboard.";
    assert_eq!(they.world.client.words(), [why]);
}

/// The last key of a line comes when the brain thinks about it already.
#[test]
fn the_keys_that_they_typed_a_line_with_do_not_stop_what_it_asks_for() {
    let mut they = talking(Mode::Drive, true).converses();
    they.wait(SEEN_LATE);
    they.world.client.types("open the calendar").unwrap();
    they.world.is_at(Label::Thinking);
    they.world.user_does(KEY, 1.1);
    they.goes_on();
    assert!(!they.heard().contains(&ev::INPUT_NACK.to_owned()));
}

#[test]
fn they_read_that_it_thinks_about_what_they_typed() {
    let mut they = talking(Mode::Drive, true).converses();
    they.world.client.types("open the calendar").unwrap();
    for label in [Label::Thinking, Label::Working, Label::Thinking] {
        they.world.brain.label(label);
        they.goes_on();
        they.goes_on();
    }
    assert_eq!(they.world.client.words(), ["Thinking…"]);
}

#[test]
fn they_read_what_was_understood_and_what_came_of_it() {
    let mut they = talking(Mode::Drive, true).converses();
    let ends = |they: &mut Talking, by, ended| {
        let order = json!({"at": 1.0, "said": "x", "by": by, "did": [], "ended": ended, "took_ms": 9});
        they.say(ev::ORDER_ENDED, order);
        they.world.client.words()
    };
    let begins = |they: &mut Talking| they.say(ev::ORDER_BEGAN, json!({"at": 1.0, "said": "x"}));
    let says = |they: &mut Talking, complete: bool| {
        let words = json!({"role": "user", "text": "Open the calendar.", "final": complete});
        they.say(ev::LIVE_TRANSCRIPT, words);
        they.world.client.words()
    };
    begins(&mut they);
    assert_eq!(says(&mut they, false), [""; 0], "they talk on");
    assert_eq!(says(&mut they, true), ["\n> Open the calendar."]);
    assert_eq!(ends(&mut they, "voice", "done"), ["Done"]);
    begins(&mut they);
    they.say(ev::SAY, json!({"text": "It is open."}));
    they.world.client.words();
    assert_eq!(ends(&mut they, "voice", "done"), [""; 0], "it has said so");
    begins(&mut they);
    assert_eq!(ends(&mut they, "voice", "stopped by voice"), ["Stopped"]);
    begins(&mut they);
    assert_eq!(ends(&mut they, "voice", "silent"), [""; 0], "that was not for Dardo");
    begins(&mut they);
    assert_eq!(ends(&mut they, "typed", "done"), [""; 0], "that is a task");
    // It is done all the same.
    begins(&mut they);
    they.room.loses_it(Lost::Gone);
    they.goes_on();
    assert_eq!(they.heard().last().unwrap(), ev::LIVE_STOP);
    assert_eq!(ends(&mut they, "voice", "done"), ["Done"]);
}

/// The model puts stars around what matters most. The card of a Mac has it bold, and a terminal has only the words.
#[test]
fn of_an_answer_they_read_the_words_and_no_stars() {
    let mut they = talking(Mode::Drive, true).converses();
    for (text, reads) in [
        ("**Yes**, it is paid.", "Yes, it is paid."),
        ("- **10:00** Lunch\n- **11:00** Mail", "- 10:00 Lunch\n- 11:00 Mail"),
        ("Type ls **/*.rs, or 2 ** 3 ** 2.", "Type ls **/*.rs, or 2 ** 3 ** 2."),
    ] {
        // Who hears them itself tells it in another way.
        let transcript = json!({"role": "agent", "text": text, "final": true});
        for (kind, data) in [(ev::SAY, json!({ "text": text })), (ev::LIVE_TRANSCRIPT, transcript)] {
            they.say(kind, data);
            assert_eq!(they.world.client.words(), [reads]);
        }
    }
}

/// Nobody could stop it any more.
#[test]
fn a_session_that_does_not_see_their_keys_any_more_ends() {
    let mut world = world(Mode::Drive, None);
    world.client.user = Box::new(|| Err(UNSEEN.into()));
    let mut they = in_a_room(world, Room::default(), true);
    let now = they.world.client.link.now();
    assert!(!they.listening.borrow_mut().look(now));
    assert_eq!(they.world.client.pump(Duration::ZERO), Err(UNSEEN.to_owned()));
    // Nor without the thread that tells of them.
    let mut they = talking(Mode::Drive, true);
    drop(they.listening);
    assert_eq!(they.world.client.pump(Duration::ZERO), Err(UNSEEN.to_owned()));
}

#[test]
fn only_who_can_talk_wants_to_know_of_orders() {
    let mut greeting = |talks| {
        let world = world(Mode::Drive, None);
        let terms = Terms {
            talks,
            ..world.client.terms.clone()
        };
        terms.greeting().capabilities.unwrap().contains(&"orders".to_owned())
    };
    assert_eq!([true, false].map(&mut greeting), [true, false]);
}

#[test]
fn what_is_wrong_with_the_voice_they_read_and_go_on_typing() {
    let room = Room::default();
    room.inside().missing = Some(481_000_000);
    let mut they = in_a_room(world(Mode::Drive, None), room, true);
    they.room.model(Model::Comes(0.0));
    they.room.model(Model::Useless(
        "The files for the voice are not beside dardo.exe.".into(),
    ));
    they.goes_on();
    let told = [
        "I am fetching the speech model (481 MB). You can type meanwhile.",
        "The files for the voice are not beside dardo.exe. You can type meanwhile.",
    ];
    assert_eq!(they.world.client.words(), told);
    they.wait(Duration::from_secs(60));
    assert_eq!(they.room.inside().opened, 0);
    they.heard();
    they.world.client.types("open the calendar").unwrap();
    assert_eq!(they.heard(), ["picture", ev::FRAME_META, ev::INPUT_TEXT_APPEND]);
}

/// As to who thinks for them.
#[test]
fn while_they_are_asked_something_else_nothing_goes_on_and_afterwards_they_can_talk() {
    let mut they = talking(Mode::Drive, true).converses();
    they.hums = false;
    they.world.is_at(Label::Working);
    they.world.brain.ask_for(&["hold cmd", "wait 1000", "click 10 10"], 1);
    they.goes_on();
    assert!(!they.world.client.backends.input.held().is_empty());
    they.heard();
    they.world.client.stands_still().unwrap();
    assert!(they.world.client.backends.input.held().is_empty());
    assert_eq!(they.heard()[..2], [ev::LIVE_STOP, ev::INPUT_NACK]);
    they.listens();
    assert!(!they.room.is_open());
    they.closes();
    // They press these for their answer, and not to stop anything.
    they.world.escape_twice();
    they.listens();
    they.world.client.goes_on().unwrap();
    they.wait(Duration::from_secs(1));
    assert!(they.room.is_open());
    assert!(!they.heard().iter().any(|kind| kind == ev::INPUT_NACK));
    they.room.sounds(1);
    they.goes_on();
    assert!(they.heard().contains(&ev::LIVE_START.to_owned()));
}

/// It was about to begin with something, and by the time that they have answered it has said so.
#[test]
fn what_it_only_thought_about_is_over_when_they_are_asked_something_else() {
    let mut they = talking(Mode::Drive, true).converses();
    they.hums = false;
    they.say(
        "computer.label.updated",
        json!({"label": Label::Listening.as_str(), "thinks": true}),
    );
    they.heard();
    they.world.client.stands_still().unwrap();
    assert_eq!(they.heard()[..2], [ev::LIVE_STOP, ev::INPUT_NACK]);
    they.world.client.link.hear(Duration::from_secs(5)).unwrap();
    they.world.brain.label(Label::Working);
    they.world.brain.ask_for(&["click 10 10"], 1);
    they.world.client.goes_on().unwrap();
    they.wait(Duration::from_secs(1));
    assert!(they.world.posted().is_empty());
}
