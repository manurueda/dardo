//! The keys, the microphone and the others, on a clock that the test turns.

use std::f64::consts::TAU;
use std::slice::from_ref;
use std::sync::{Arc, Mutex};

use super::*;
use crate::safety::UserEventKind;
use crate::testing::Room;

const DOWN: UserEventKind = UserEventKind::Control { down: true };
const UP: UserEventKind = UserEventKind::Control { down: false };
const KEY: UserEventKind = UserEventKind::KeyDown { escape: false };

struct World {
    listening: Listening,
    voice: Voice,
    room: Room,
    /// What they do next.
    user: Arc<Mutex<Vec<UserEvent>>>,
    now: Instant,
}

/// `converses`: a model holds a conversation with them. The speech model is there.
fn world(converses: bool) -> World {
    with(converses, None)
}

fn with(converses: bool, missing: Option<u64>) -> World {
    let room = Room::default();
    room.inside().missing = missing;
    let user = Arc::new(Mutex::new(vec![]));
    let theirs = user.clone();
    let monitor: UserMonitor = Box::new(move || Ok(mem::take(&mut *theirs.lock().unwrap())));
    let now = Instant::now();
    let (listening, voice) = Listening::new(monitor, Box::new(room.clone()), &Config::default(), converses, now);
    World {
        listening,
        voice,
        room,
        user,
        now,
    }
}

impl World {
    /// So much later there is a look.
    fn wait(&mut self, ms: u64) -> &mut World {
        self.now += Duration::from_millis(ms);
        assert!(self.listening.look(self.now));
        self
    }

    /// The look at these comes only after all of them.
    fn does(&mut self, events: &[(UserEventKind, f64)]) -> &mut World {
        let events = events.iter().map(|&(kind, t)| UserEvent { kind, tag: 0, t });
        self.user.lock().unwrap().extend(events);
        self.wait(10)
    }

    /// They have not read it yet. What they did with the keys is not in it.
    fn news(&mut self) -> Vec<News> {
        let all = std::iter::from_fn(|| self.voice.news.try_recv().ok());
        all.filter(|news| !matches!(news, News::User(_))).collect()
    }

    /// It hears them, and they have read that.
    fn hears(mut self) -> World {
        self.wait(10).news();
        self.room.gives(Heard::Hears);
        self.wait(10);
        assert_eq!(self.news(), [News::Tells(Tells::Listens)]);
        self
    }
}

/// Pressed twice at that time, and held the second time for so long, in seconds.
fn twice(t: f64, held: f64) -> [(UserEventKind, f64); 4] {
    [(DOWN, t), (UP, t + 0.1), (DOWN, t + 0.2), (UP, t + 0.2 + held)]
}

/// The keys that the desktop has for it.
fn shortcut(t: f64, held: f64) -> [(UserEventKind, f64); 2] {
    [
        (UserEventKind::Talk { down: true }, t),
        (UserEventKind::Talk { down: false }, t + held),
    ]
}

fn sound(sample: i16) -> News {
    News::Sound(vec![sample; 960].into())
}

const MUTED: News = News::Tells(Tells::Muted);
const LISTENS: News = News::Tells(Tells::Listens);
const BY_THEM: News = News::Closed(Closed::ByThem);
const FOR_ANOTHER: News = News::Closed(Closed::ForAnother);
const HEAR: Wish = Wish::Hear(true);

/// What they read of a call.
fn taken() -> News {
    News::Tells(Tells::TakenBy(Whom::App("Zoom".into())))
}

#[test]
fn a_short_press_mutes_it_and_once_they_want_it_again_it_hears_them() {
    let press = |world: &mut World, is_ours, t| match is_ours {
        true => drop(world.does(&shortcut(t, 0.1))),
        false => drop(world.does(&twice(t, 0.1))),
    };
    for is_ours in [true, false] {
        let mut world = world(true).hears();
        press(&mut world, is_ours, 1.0);
        assert!(!world.room.is_open());
        // What they said before it is still on its way.
        world.room.sounds(7);
        world.room.is_through();
        world.wait(10);
        assert_eq!(world.news(), [MUTED, sound(7), BY_THEM]);
        match is_ours {
            true => press(&mut world, is_ours, 3.0),
            false => world.voice.wishes.send(HEAR).unwrap(),
        }
        world.wait(10);
        assert_eq!((world.room.is_open(), world.news()), (true, vec![]));
        world.room.gives(Heard::Hears);
        world.wait(10);
        assert_eq!(world.news(), [LISTENS]);
        // Nobody waits for ever for the last sound.
        press(&mut world, is_ours, 5.0);
        world.wait(990);
        assert_eq!(world.news(), [MUTED]);
        world.wait(10);
        assert_eq!(world.news(), [BY_THEM]);
    }
}

/// With Control twice they may have meant another program.
#[test]
fn what_other_programs_have_too_never_opens_the_microphone_for_longer_than_it_is_held() {
    let only_pressed = [News::Holds, News::OnlyPressed, MUTED, FOR_ANOTHER];
    let mut muted = world(true).hears();
    muted.does(&twice(1.0, 0.1));
    muted.room.is_through();
    muted.wait(10).news();
    let mut on_a_call = world(true).hears();
    on_a_call.room.is_used_by(&["Zoom"]);
    on_a_call.wait(10).wait(500);
    on_a_call.room.is_through();
    on_a_call.wait(10).news();
    for mut world in [muted, on_a_call] {
        let [first, up, second, end] = twice(3.0, 0.1);
        world.does(&[first, up, second]);
        world.room.sounds(1);
        world.does(&[end]);
        assert_eq!(world.news(), only_pressed, "what it heard meanwhile is nothing");
        world.room.is_used_by(&[]);
        world.wait(10).wait(60_000);
        assert_eq!((world.room.is_open(), world.news()), (false, vec![]), "it is muted");
    }
}

#[test]
fn held_while_it_is_muted_or_closed_for_a_call_they_say_one_thing() {
    for (is_muted, is_ours) in [(true, false), (false, false), (true, true), (false, true)] {
        let mut world = world(true).hears();
        match is_muted {
            true => drop(world.does(&twice(1.0, 0.1))),
            false => world.room.is_used_by(&["Zoom"]),
        }
        world.wait(10).wait(500);
        world.room.is_through();
        world.wait(10).news();
        let keys = match is_ours {
            true => shortcut(3.0, 2.0).to_vec(),
            false => twice(3.0, 2.0).to_vec(),
        };
        let [down @ .., end] = &keys[..] else { unreachable!() };
        world.does(down);
        assert!(world.room.is_open());
        world.room.gives(Heard::Hears);
        world.room.sounds(1);
        world.wait(2000);
        assert_eq!(world.news(), [News::Holds, sound(1)]);
        world.does(&[*end]);
        assert!(!world.room.is_open());
        world.room.sounds(2);
        world.room.is_through();
        world.wait(10);
        assert_eq!(world.news(), [sound(2), BY_THEM]);
        world.wait(5000);
        assert_eq!(world.room.inside().opened, 2, "it is closed still");
        // And it listens again after the call.
        world.room.is_used_by(&[]);
        world.wait(10).wait(1000);
        assert_eq!(world.room.is_open(), !is_muted);
    }
}

/// A desktop can tell late that the keys went up, with the time when they did.
#[test]
fn a_press_that_is_told_late_is_as_short_as_it_was() {
    let mut world = world(true).hears();
    world.does(&twice(1.0, 0.1));
    world.room.is_through();
    world.wait(10).news();
    world.does(&[(UserEventKind::Talk { down: true }, 0.0)]);
    world.room.sounds(1);
    world.wait(1000);
    assert_eq!(world.news(), [News::Holds, sound(1)]);
    world.does(&[(UserEventKind::Talk { down: false }, 0.1)]);
    assert_eq!(world.news(), [News::OnlyPressed]);
    world.room.sounds(2);
    world.wait(3000);
    assert_eq!(world.news(), [sound(2)]);
    assert_eq!((world.room.is_open(), world.room.inside().opened), (true, 2));
}

#[test]
fn the_beginning_of_a_shortcut_neither_mutes_it_nor_says_anything() {
    let mut world = world(true).hears();
    let [first, up, second, end] = twice(1.0, 0.2);
    world.does(&[first, up, second, (KEY, 1.3), end]);
    assert_eq!((world.room.is_open(), world.news()), (true, vec![]));
    world.does(&twice(5.0, 0.1));
    world.room.is_through();
    world.wait(10).news();
    world.does(&[(DOWN, 9.0), (UP, 9.1), (DOWN, 9.2)]);
    world.room.sounds(1);
    world.does(&[(KEY, 9.3), (UP, 9.4)]);
    assert_eq!(world.news(), [News::Holds, News::OnlyPressed, FOR_ANOTHER]);
    assert!(!world.room.is_open());
}

/// The editors of JetBrains put a cursor on the next line with an arrow while Control is held
/// so, and whoever sits there may be talking to somebody else.
#[test]
fn what_was_heard_before_the_rest_of_a_shortcut_is_no_order_however_late_that_comes() {
    let heard = [News::Holds, sound(1), News::OnlyPressed];
    let told = News::Tells(Tells::Shortcut);
    for (converses, lasts, reads) in [
        (true, 0.5, vec![]),
        (true, 3.0, vec![told.clone()]),
        (false, 3.0, vec![told]),
    ] {
        let mut world = world(converses);
        world.wait(10);
        if converses {
            world.does(&twice(1.0, 0.1));
        }
        world.room.is_through();
        world.wait(10).news();
        let [first, up, second, _] = twice(5.0, 0.0);
        world.does(&[first, up, second]);
        world.room.sounds(1);
        world.wait(500);
        world.does(&[(KEY, 5.2 + lasts)]);
        world.room.sounds(2);
        world.does(&[(UP, 5.3 + lasts)]);
        let all: Vec<News> = heard.iter().chain(&reads).cloned().chain([FOR_ANOTHER]).collect();
        assert_eq!(
            (world.room.is_open(), world.news()),
            (false, all),
            "{converses} {lasts}"
        );
    }
}

#[test]
fn while_another_program_uses_a_microphone_this_one_is_closed() {
    let mut world = world(true).hears();
    world.room.is_used_by(&["Zoom"]);
    world.wait(10).wait(490);
    assert_eq!(
        (world.room.is_open(), world.news()),
        (true, vec![]),
        "it may only try it"
    );
    world.wait(10);
    assert!(!world.room.is_open());
    // That was for the other one.
    world.room.sounds(1);
    world.room.is_through();
    world.wait(10);
    assert_eq!(world.news(), [taken(), News::Closed(Closed::ForAnother)]);
    world.wait(60_000);
    world.room.is_used_by(&[]);
    world.wait(10).wait(990);
    assert_eq!((world.room.is_open(), world.news()), (false, vec![]));
    world.wait(10);
    world.room.gives(Heard::Hears);
    world.wait(10);
    assert_eq!((world.room.is_open(), world.news()), (true, vec![LISTENS]));
}

/// They may start it in the middle of a call.
#[test]
fn it_opens_once_it_is_known_who_else_uses_a_microphone() {
    for (users, opened) in [(&["Zoom"][..], 0), (&[], 1)] {
        let mut world = world(true);
        world.room.inside().is_slow = true;
        world.wait(10).wait(200);
        assert_eq!(world.room.inside().opened, 0);
        world.room.is_used_by(users);
        world.wait(10);
        assert_eq!(world.room.inside().opened, opened, "{users:?}");
    }
}

#[test]
fn whoever_wants_it_hears_them_on_a_call_all_the_same() {
    let mut world = world(true).hears();
    world.room.is_used_by(&["Zoom"]);
    world.wait(10).wait(500);
    world.room.is_through();
    world.wait(10).news();
    let [down, up] = shortcut(9.0, 0.1);
    world.does(&[down]);
    assert_eq!((world.room.is_open(), world.news()), (true, vec![News::Holds]));
    world.does(&[up]);
    world.room.gives(Heard::Hears);
    world.wait(10);
    assert_eq!(
        (world.room.is_open(), world.news()),
        (true, vec![News::OnlyPressed, LISTENS])
    );
    // And typed, it means the same.
    world.room.is_used_by(&[]);
    world.wait(10).wait(1000);
    world.room.is_used_by(&["Zoom"]);
    world.wait(10).wait(500);
    assert!(!world.room.is_open(), "that is the next call");
    world.voice.wishes.send(HEAR).unwrap();
    world.room.is_through();
    world.wait(10).wait(10);
    assert!(world.room.is_open());
}

/// They ask for it, and what became of the microphone while the keys were down changes nothing.
#[test]
fn a_short_press_on_a_call_never_mutes_it() {
    let lost = |world: &World| world.room.loses_it(Lost::NoMicrophone);
    let rests = |world: &World| {
        let soon = world.now + Duration::from_secs(1);
        world.voice.wishes.send(Wish::Rest(soon)).unwrap();
    };
    for ends in [lost, rests] {
        let mut world = world(true).hears();
        world.room.is_used_by(&["Zoom"]);
        world.wait(10).wait(500);
        world.room.is_through();
        world.wait(10).news();
        let [down, up] = shortcut(9.0, 0.1);
        world.does(&[down]);
        assert!(world.room.is_open());
        ends(&world);
        world.wait(10);
        world.room.is_through();
        world.does(&[up]);
        world.wait(1000);
        assert!(!world.news().contains(&MUTED));
        assert!(world.room.is_open(), "on the call, too");
    }
}

#[test]
fn of_a_call_they_read_once_somebody_could_hear_them() {
    let mut world = with(true, Some(481_000_000));
    world.room.is_used_by(&["Zoom"]);
    world.wait(10).wait(1000);
    assert_eq!(world.news(), []);
    world.room.model(Model::Ready);
    world.wait(10);
    let ready = News::Tells(Tells::Model(Model::Ready));
    assert_eq!((world.room.is_open(), world.news()), (false, vec![ready, taken()]));
    // Its end would never be told then.
    world.room.nobody_watches();
    world.wait(10).wait(1000);
    assert!(world.room.is_open());
}

/// That is what keeps it closed.
#[test]
fn as_long_as_it_is_muted_a_call_is_no_news() {
    let mut world = world(true).hears();
    world.does(&twice(1.0, 0.1));
    world.room.is_through();
    world.room.is_used_by(&["Zoom"]);
    world.wait(10).wait(1000);
    assert_eq!(world.news(), [MUTED, BY_THEM]);
    // One thing they can say to Dardo all the same.
    let [first, up, second, end] = twice(3.0, 1.0);
    world.does(&[first, up, second]);
    assert!(world.room.is_open());
    world.does(&[end]);
    world.room.is_through();
    world.wait(10);
    assert_eq!(world.news(), [News::Holds, BY_THEM]);
    world.voice.wishes.send(HEAR).unwrap();
    world.wait(10);
    assert_eq!((world.room.is_open(), world.news()), (false, vec![taken()]));
}

#[test]
fn a_lost_microphone_is_tried_again_and_only_the_second_time_is_news() {
    let mut world = world(true).hears();
    let closed = News::Closed(Closed::ForNobody);
    // It ends without a word.
    world.room.is_through();
    world.wait(10);
    assert_eq!((world.room.is_open(), world.news()), (false, vec![closed.clone()]));
    world.wait(990);
    assert!(!world.room.is_open());
    world.wait(10);
    assert!(world.room.is_open());
    world.room.loses_it(Lost::NoMicrophone);
    world.wait(10);
    let why = News::Tells(Tells::Lost(Lost::NoMicrophone));
    assert_eq!(world.news(), [closed.clone(), why]);
    for pause in [2000, 4000, 8000, 10_000, 10_000] {
        world.wait(pause - 10);
        assert!(!world.room.is_open(), "after {pause}");
        world.wait(10);
        assert!(world.room.is_open(), "after {pause}");
        world.room.loses_it(Lost::NoMicrophone);
        world.wait(0);
        assert_eq!(world.news(), from_ref(&closed), "they know why");
    }
    world.wait(10_000);
    world.room.gives(Heard::Hears);
    world.wait(10);
    assert_eq!(world.news(), [LISTENS]);
}

#[test]
fn whoever_holds_the_keys_without_a_microphone_reads_why_each_time() {
    let mut world = world(false);
    world.wait(10).news();
    for t in [1.0, 5.0] {
        let [first, up, second, end] = twice(t, 1.0);
        world.does(&[first, up, second]);
        world.room.loses_it(Lost::NoMicrophone);
        world.wait(10);
        let why = News::Tells(Tells::Lost(Lost::NoMicrophone));
        assert_eq!(world.news(), [News::Holds, News::Closed(Closed::ForNobody), why]);
        world.wait(4000).does(&[end]);
        assert_eq!((world.room.is_open(), world.news()), (false, vec![]));
    }
    // And whoever types for them.
    for _ in 0..2 {
        world.voice.wishes.send(Wish::Hear(true)).unwrap();
        world.wait(10);
        assert!(world.room.is_open(), "at once");
        world.room.loses_it(Lost::NoMicrophone);
        assert_eq!(world.wait(10).news().len(), 3);
    }
}

#[test]
fn a_microphone_without_a_sound_is_told_once_and_opened_again() {
    let mut world = world(true).hears();
    world.room.sounds(1);
    world.wait(10).wait(1990);
    assert_eq!(world.news(), [sound(1)]);
    world.wait(20);
    let silent = News::Tells(Tells::Lost(Lost::Silent));
    assert_eq!(world.news(), [News::Silent, silent.clone()]);
    world.room.sounds(2);
    world.wait(10);
    assert_eq!(world.news(), [sound(2), LISTENS]);
    world.wait(2010);
    assert_eq!(world.news(), [News::Silent, silent], "it is so again");
    world.wait(10_000);
    assert_eq!(world.news(), [News::Closed(Closed::ForNobody)]);
    world.wait(1000);
    assert_eq!((world.room.is_open(), world.room.inside().opened), (true, 2));
}

/// As one does that is muted at its switch, or in the settings of the system.
#[test]
fn a_microphone_that_gives_nothing_but_zeros_is_told_once() {
    let mut world = world(true).hears();
    let mut reads = |sample, seconds| {
        for _ in 0..seconds {
            world.room.sounds(sample);
            world.wait(1000);
        }
        let news = world.news().into_iter();
        news.filter(|news| !matches!(news, News::Sound(_))).collect::<Vec<_>>()
    };
    assert_eq!(reads(0, 9), []);
    assert_eq!(reads(0, 1), [News::Tells(Tells::HearsNothing)]);
    assert_eq!(reads(0, 60), []);
    assert_eq!(reads(9, 1), [LISTENS], "they have found the switch");
    assert_eq!(reads(0, 60), [], "some give zeros between two words");
}

/// Somebody talks for a second, that far below the loudest there is, and is silent for one: what they read of it.
fn talks(world: &mut World, db: f64) -> Vec<News> {
    let loudest = 2f64.sqrt() * 32_768.0 * 10f64.powf(db / 20.0);
    let tone = |i: i32| (loudest * (TAU * 200.0 * f64::from(i) / 24_000.0).sin()) as i16;
    let sound: Vec<i16> = (0..960 * 25).map(tone).collect();
    for samples in [sound, vec![1; 960 * 25]].concat().chunks(960) {
        world.room.gives(Heard::Sound {
            samples: samples.into(),
            level: 0.0,
        });
        world.wait(40);
    }
    let news = world.news().into_iter();
    news.filter(|news| !matches!(news, News::Sound(_))).collect()
}

/// As with a microphone that nobody has turned up. The brain takes what is so soft for the room, and says nothing of it.
#[test]
fn whoever_is_too_soft_for_the_brain_reads_it_once() {
    let mut world = world(true).hears();
    assert_eq!(talks(&mut world, -53.0), [News::Tells(Tells::TooSoft)]);
    assert_eq!(talks(&mut world, -53.0), [], "they know");
}

#[test]
fn whoever_was_heard_once_has_a_microphone_that_is_loud_enough() {
    let mut world = world(true).hears();
    assert_eq!(talks(&mut world, -28.0), []);
    assert_eq!(talks(&mut world, -53.0), [], "somebody else, far away");
    // Another one can be too quiet, and the same one that opens again is not.
    for (name, reads) in [("Headset", vec![News::Tells(Tells::TooSoft)]), ("Headset", vec![])] {
        world.room.gives(Heard::Opened(name.into()));
        assert_eq!(talks(&mut world, -53.0), reads);
    }
}

#[test]
fn the_sound_that_waits_while_nobody_looks_is_no_silence() {
    let mut world = world(true).hears();
    (0..250).for_each(|n| assert!(world.room.sounds(n)));
    world.wait(20_000);
    let all: Vec<News> = (0..250).map(sound).collect();
    assert_eq!(world.news(), all);
}

#[test]
fn before_the_model_is_there_nobody_listens_and_they_read_how_far_it_is() {
    let mut world = with(true, Some(481_000_000));
    let model = |model| News::Tells(Tells::Model(model));
    for (share, is_news) in [
        (0.0, true),
        (0.1, false),
        (0.26, true),
        (0.4, false),
        (0.8, true),
        (1.0, false),
    ] {
        world.room.model(Model::Comes(share));
        world.wait(10);
        let news = if is_news {
            vec![model(Model::Comes(share))]
        } else {
            vec![]
        };
        assert_eq!(world.news(), news, "{share}");
        if share == 0.4 {
            world.does(&twice(1.0, 0.1));
            assert_eq!(world.news(), [model(Model::Comes(0.4))], "they asked");
        }
    }
    assert!(!world.room.is_open());
    world.room.model(Model::Ready);
    world.wait(10);
    assert_eq!((world.room.is_open(), world.news()), (true, vec![model(Model::Ready)]));
}

#[test]
fn why_the_model_does_not_come_they_read_once() {
    let mut world = with(true, Some(481_000_000));
    let model = |model| News::Tells(Tells::Model(model));
    let failed = Model::Failed("nobody answers".into());
    let comes = [
        Model::Comes(0.0),
        Model::Comes(0.1),
        failed.clone(),
        Model::Comes(0.1),
        failed.clone(),
    ];
    comes.into_iter().for_each(|model| world.room.model(model));
    world.wait(10);
    assert_eq!(world.news(), [model(Model::Comes(0.0)), model(failed.clone())]);
    // It came further meanwhile, so that is news again.
    [Model::Comes(0.3), failed.clone()]
        .into_iter()
        .for_each(|model| world.room.model(model));
    world.wait(10);
    assert_eq!(world.news(), [model(Model::Comes(0.3)), model(failed)]);
}

/// Each time can cost them all of it, so nobody else asks for it.
#[test]
fn whoever_wants_to_be_heard_has_the_model_fetched_again() {
    let model = |model| News::Tells(Tells::Model(model));
    let why = || "what came was not the model".to_owned();
    for gone in [Model::Failed(why()), Model::Stopped(why())] {
        let mut world = with(true, Some(481_000_000));
        world.room.model(gone.clone());
        world.wait(10).wait(60_000);
        assert_eq!(
            (world.news(), world.room.inside().asked_again),
            (vec![model(gone.clone())], 0)
        );
        for (t, nth, typed) in [(1.0, 1, false), (9.0, 2, true)] {
            // Twice, before anything came of it.
            for _ in 0..2 {
                match typed {
                    true => world.voice.wishes.send(HEAR).unwrap(),
                    false => drop(world.does(&shortcut(t, 0.1))),
                }
                world.wait(10);
                let comes = vec![model(Model::Comes(0.0))];
                assert_eq!((world.news(), world.room.inside().asked_again), (comes, nth));
            }
            world.room.model(gone.clone());
            world.wait(10);
            assert_eq!(world.news(), [model(gone.clone())], "they read it once more");
        }
    }
}

/// The editors of JetBrains have Control twice, too.
#[test]
fn control_twice_costs_nobody_a_model_that_comes_wrong() {
    let why = || "what came was not the model".to_owned();
    for (gone, asked) in [(Model::Failed(why()), 1), (Model::Stopped(why()), 0)] {
        let mut world = with(true, Some(481_000_000));
        world.room.model(gone.clone());
        world.wait(10).news();
        world.does(&twice(1.0, 0.1));
        assert_eq!(world.room.inside().asked_again, asked, "{gone:?}");
        let reads = if asked == 0 { gone } else { Model::Comes(0.0) };
        assert_eq!(world.news(), [News::Tells(Tells::Model(reads))]);
    }
}

#[test]
fn with_a_model_that_cannot_run_the_microphone_never_opens() {
    let mut world = with(true, Some(1));
    let useless = Model::Useless("The files for the voice are not there.".into());
    world.room.model(useless.clone());
    world.wait(10).wait(60_000);
    let model = News::Tells(Tells::Model(useless));
    assert_eq!(world.news(), std::slice::from_ref(&model));
    // Whoever asks reads it again.
    world.does(&twice(1.0, 1.0));
    world.voice.wishes.send(Wish::Hear(true)).unwrap();
    world.wait(10);
    assert_eq!(
        (world.news(), world.room.inside().opened),
        (vec![model.clone(), model], 0)
    );
}

#[test]
fn without_a_conversation_it_hears_them_only_with_the_keys_down() {
    let mut world = world(false);
    world.wait(10).wait(5000);
    assert_eq!(world.news(), [News::Tells(Tells::Model(Model::Ready))]);
    assert!(!world.room.is_open());
    // A call does not matter: they press something for it.
    world.room.is_used_by(&["Zoom"]);
    world.wait(10).wait(1000);
    let [first, up, second, end] = twice(1.0, 1.0);
    world.does(&[first, up, second]);
    world.room.sounds(1);
    world.wait(1000);
    assert_eq!(
        (world.room.is_open(), world.news()),
        (true, vec![News::Holds, sound(1)])
    );
    world.does(&[end]);
    world.room.is_through();
    world.wait(10);
    assert_eq!((world.room.is_open(), world.news()), (false, vec![BY_THEM]));
    world.does(&twice(5.0, 0.1));
    assert_eq!(world.news(), [News::Tells(Tells::HoldThem)]);
}

/// It would open minutes later, when they do not think of it any more.
#[test]
fn what_they_asked_for_before_the_model_was_there_opens_nothing_afterwards() {
    let mut world = with(false, Some(481_000_000));
    world.room.model(Model::Comes(0.0));
    world.wait(10);
    world.voice.wishes.send(Wish::Hear(true)).unwrap();
    world.wait(10);
    world.room.model(Model::Ready);
    world.wait(10).wait(10);
    assert!(!world.room.is_open());
}

#[test]
fn what_the_keys_do_can_be_typed_too() {
    let wish = |world: &mut World, on| {
        world.voice.wishes.send(Wish::Hear(on)).unwrap();
        world.wait(10);
        world.room.is_through();
        world.wait(10);
    };
    let mut talks = world(true).hears();
    wish(&mut talks, false);
    assert_eq!((talks.room.is_open(), talks.news()), (false, vec![MUTED, BY_THEM]));
    talks.voice.wishes.send(Wish::Hear(true)).unwrap();
    talks.wait(10);
    assert!(talks.room.is_open());
    // Where they have to hold something, it is as if they did.
    let mut holds = world(false);
    holds.wait(10).news();
    holds.voice.wishes.send(Wish::Hear(true)).unwrap();
    holds.wait(10);
    holds.room.gives(Heard::Hears);
    holds.wait(10);
    assert_eq!((holds.room.is_open(), holds.news()), (true, vec![News::Holds, LISTENS]));
    wish(&mut holds, false);
    assert_eq!((holds.room.is_open(), holds.news()), (false, vec![BY_THEM]));
}

/// A desktop can keep to itself that they went up, and nobody types with them down.
#[test]
fn what_they_type_counts_more_than_the_keys() {
    for hears in [false, true] {
        let mut world = world(true).hears();
        world.does(&twice(1.0, 0.1));
        world.room.is_through();
        world.wait(10).news();
        world.does(&shortcut(3.0, 1.0)[..1]);
        world.room.gives(Heard::Hears);
        world.room.sounds(1);
        world.wait(5000);
        assert_eq!(world.news(), [News::Holds, sound(1)]);
        world.voice.wishes.send(Wish::Hear(hears)).unwrap();
        world.wait(10);
        let read = match hears {
            true => vec![News::OnlyPressed, LISTENS],
            false => vec![News::OnlyPressed, MUTED, FOR_ANOTHER],
        };
        assert_eq!((world.room.is_open(), world.news()), (hears, read));
        // The next time that they hold them it hears them.
        world.voice.wishes.send(Wish::Hear(false)).unwrap();
        world.wait(10);
        world.room.is_through();
        world.wait(10).news();
        world.does(&shortcut(20.0, 1.0)[..1]);
        assert_eq!((world.room.is_open(), world.news()), (true, vec![News::Holds]));
    }
}

/// The same, and they type nothing.
#[test]
fn keys_that_never_go_up_have_an_end_of_their_own() {
    for (converses, typed) in [(true, false), (false, false), (false, true)] {
        let mut world = world(converses);
        world.wait(10).wait(10);
        if converses {
            world.does(&twice(1.0, 0.1));
            world.room.is_through();
        }
        world.wait(10).news();
        match typed {
            true => world.voice.wishes.send(HEAR).unwrap(),
            false => drop(world.does(&shortcut(3.0, 1.0)[..1])),
        }
        world.wait(10);
        world.room.gives(Heard::Hears);
        for second in 1..=119 {
            world.room.sounds(1);
            world.wait(1000);
            assert!(world.room.is_open(), "after {second} s they may still talk");
        }
        world.news();
        world.wait(1000);
        let ends = vec![News::OnlyPressed, News::Tells(Tells::TooLong), FOR_ANOTHER];
        let case = format!("converses: {converses}, typed: {typed}");
        assert_eq!((world.room.is_open(), world.news()), (false, ends), "{case}");
        world.does(&shortcut(200.0, 1.0)[..1]);
        assert_eq!(
            (world.room.is_open(), world.news()),
            (true, vec![News::Holds]),
            "{case}"
        );
    }
}

/// A desktop can keep to itself that they went up. It would go on hearing whoever wants to mute it.
#[test]
fn the_next_press_mutes_it_also_when_nobody_told_the_end_of_the_first() {
    let mut talks = world(true).hears();
    talks.does(&shortcut(1.0, 0.1)[..1]);
    talks.room.sounds(1);
    talks.wait(10);
    assert_eq!(talks.news(), [sound(1)]);
    talks.does(&shortcut(9.0, 0.1));
    talks.room.is_through();
    talks.wait(10);
    assert_eq!((talks.room.is_open(), talks.news()), (false, vec![MUTED, BY_THEM]));
    // Where they have to hold them, all that they have said since the first counts.
    let mut holds = world(false);
    holds.wait(10).news();
    holds.does(&shortcut(1.0, 1.0)[..1]);
    holds.room.sounds(1);
    holds.wait(10);
    assert_eq!(holds.news(), [News::Holds, sound(1)]);
    holds.does(&shortcut(9.0, 0.1));
    holds.room.is_through();
    holds.wait(10);
    assert_eq!((holds.room.is_open(), holds.news()), (false, vec![BY_THEM]));
}

/// Control says again and again that it is down.
#[test]
fn whoever_still_holds_them_then_is_not_heard_anew() {
    let mut world = world(false);
    world.wait(10).wait(10).news();
    let [first, up, second, end] = twice(1.0, 130.0);
    world.does(&[first, up, second]);
    world.room.gives(Heard::Hears);
    for _ in 1..=121 {
        world.room.sounds(1);
        world.wait(1000);
    }
    world.news();
    world.does(&[(DOWN, 122.0), (DOWN, 122.03), end]);
    assert_eq!((world.room.is_open(), world.news()), (false, vec![]));
}

#[test]
fn it_rests_as_long_as_nobody_could_hear_them() {
    let mut world = world(true).hears();
    world
        .voice
        .wishes
        .send(Wish::Rest(world.now + Duration::from_secs(4)))
        .unwrap();
    world.wait(10);
    // What still comes is for nobody.
    world.room.sounds(1);
    world.room.is_through();
    world.wait(10);
    assert_eq!(world.news(), [News::Closed(Closed::ForNobody)]);
    world.wait(3900);
    assert!(!world.room.is_open());
    world.wait(100);
    assert!(world.room.is_open());
}

/// They have plugged it in, allowed it or signed in, and do not wait for the next try.
#[test]
fn whoever_presses_the_keys_while_nobody_hears_them_does_not_mute_it() {
    let closed = News::Closed(Closed::ForNobody);
    let why = |why| News::Tells(Tells::Lost(why));
    let mut lost = world(true).hears();
    lost.room.loses_it(Lost::NoMicrophone);
    lost.wait(10).news();
    for t in [1.0, 3.0] {
        assert!(!lost.room.is_open());
        lost.does(&twice(t, 0.1));
        assert!(lost.room.is_open(), "at once");
        lost.room.loses_it(Lost::NoMicrophone);
        lost.wait(10);
        assert_eq!(lost.news(), [closed.clone(), why(Lost::NoMicrophone)], "each time");
    }
    lost.does(&twice(5.0, 0.1));
    lost.room.gives(Heard::Hears);
    lost.wait(10);
    assert_eq!((lost.room.is_open(), lost.news()), (true, vec![LISTENS]));
    // It hears them, so now that mutes it.
    lost.does(&twice(7.0, 0.1));
    assert_eq!((lost.room.is_open(), lost.news()), (false, vec![MUTED]));

    let mut silent = world(true).hears();
    silent.wait(2010).news();
    silent.does(&twice(1.0, 0.1));
    assert_eq!((silent.room.is_open(), silent.news()), (true, vec![closed]));
    silent.wait(2010);
    assert_eq!(silent.news(), [News::Silent, why(Lost::Silent)]);

    for typed in [false, true] {
        let mut rests = world(true).hears();
        let minute = rests.now + Duration::from_secs(60);
        rests.voice.wishes.send(Wish::Rest(minute)).unwrap();
        rests.wait(10);
        rests.room.is_through();
        rests.wait(10).news();
        match typed {
            true => drop(rests.voice.wishes.send(Wish::Hear(true))),
            false => drop(rests.does(&twice(1.0, 0.1))),
        }
        rests.wait(10);
        rests.room.gives(Heard::Hears);
        rests.wait(10);
        assert_eq!((rests.room.is_open(), rests.news()), (true, vec![LISTENS]), "{typed}");
    }
}

#[test]
fn it_ends_with_the_session_and_with_whoever_sees_the_keys() {
    let mut world = world(true).hears();
    world.listening.user = Box::new(|| Err("nobody sees them".into()));
    assert!(!world.listening.look(world.now));
    let last = world.voice.news.try_recv().unwrap();
    assert_eq!(last, News::User(Err("nobody sees them".into())));
    let World {
        mut listening,
        voice,
        room,
        now,
        ..
    } = self::world(true).hears();
    drop(voice);
    assert!(!listening.look(now));
    drop(listening);
    assert!(!room.is_open());
}

/// They may read a key aloud, or talk about it with somebody.
#[test]
fn nobody_hears_them_while_they_are_asked_something_else() {
    let mut world = world(true).hears();
    let wish = |world: &World, stands| world.voice.wishes.send(Wish::Stand(stands)).unwrap();
    wish(&world, true);
    world.wait(10);
    assert!(!world.room.is_open());
    world.room.sounds(7);
    world.room.is_through();
    world.wait(10);
    assert_eq!(world.news(), [News::Closed(Closed::ForNobody)]);
    world.wait(60_000);
    assert_eq!((world.room.is_open(), world.news()), (false, vec![]));
    wish(&world, false);
    world.wait(10);
    assert_eq!((world.room.is_open(), world.news()), (true, vec![]));
    // What they have muted stays so.
    world.does(&twice(80.0, 0.1));
    world.room.is_through();
    world.wait(10).news();
    for stands in [true, false] {
        wish(&world, stands);
        world.wait(10);
        assert_eq!((world.room.is_open(), world.news()), (false, vec![]));
    }
}
