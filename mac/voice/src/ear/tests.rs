//! Its own voice in rooms, out of loudspeakers and at every loudness: nobody may ever take it for theirs.

use super::testing::{Moves, Noise, Outcome, Scene, loudness, play, samples, voice};
use super::*;

/// Quieter than this, the brain takes it for the room.
const ROOM: f32 = -45.0;

fn its_own() -> Vec<f32> {
    voice(120.0, 4.0, 11)
}

fn theirs(seconds: f32) -> Vec<f32> {
    voice(190.0, seconds, 42)
}

/// It said all, and nobody was given anything of that.
fn assert_unheard(is: &Outcome, scene: &Scene, name: &str) {
    assert!(is.over.is_none(), "{name}: taken for somebody. {:?}", is.steps);
    assert!(
        is.leaks < ROOM,
        "{name}: {} dB of it were given. {:?}",
        is.leaks,
        is.steps
    );
    assert_eq!(
        is.said,
        scene.own.iter().filter(|sample| **sample != 0.0).count(),
        "{name}: {:?}",
        is.steps
    );
}

/// Whether this voice is in the sound: so many decibels above all else in it, or [`UNHEARD`].
fn stands_out(voice: &[f32], sound: &[f32]) -> f32 {
    let mut echo = Echo::new();
    let most = samples(4.0);
    let after = |silence: usize| [&vec![0.0; silence][..], voice].concat();
    let (late, sure) = echo.lateness(&after(most / 2), sound, most);
    if sure < SURE {
        return UNHEARD;
    }
    // The sound begins in the middle of the voice, or before it.
    let begins = (most + LEAD + EARLY).saturating_sub(late);
    let mut own = after(most / 2 + 2 * LEAD);
    own.resize(begins + LEAD + sound.len(), 0.0);
    let (others, known) = echo.others(&own[begins..], sound, ALL, usize::MAX);
    loudness(&echo.sound(&known, sound.len())) - loudness(&echo.sound(&others, sound.len()))
}

#[test]
fn while_it_is_silent_all_goes_on_as_it_came() {
    let (mut ear, mut noise) = (Ear::new(Arc::default()), Noise::new(3));
    for at in 0..250 {
        // Somebody whispers, talks and shouts.
        let loud = [200.0, 6_000.0, 32_000.0][at / 10 % 3];
        let samples: Samples = (0..CHUNK).map(|_| (loud * noise.next()) as i16).collect();
        assert_eq!(ear.turn(samples.clone(), Instant::now()), Goes::On(samples));
    }
    assert!(ear.ends().is_empty());
}

#[test]
fn its_own_voice_is_nobodys_at_any_loudness() {
    let own = its_own();
    for (loud, echoes, bends) in [
        (-8.0, 0.35, 0.8),
        (-22.0, 0.2, 0.0),
        (-22.0, 0.8, 0.4),
        (-38.0, 0.35, 0.2),
    ] {
        let scene = Scene {
            loud,
            echoes,
            bends,
            ..Scene::new(&own)
        };
        assert_unheard(
            &play(&scene),
            &scene,
            &format!("{loud} dB, {echoes} s of echoes, bends {bends}"),
        );
    }
}

/// Out of the Mac, a headset, a television, and over the network.
#[test]
fn nor_however_late_it_is_heard() {
    let own = its_own();
    for (late, way) in [(0.004, 0.0), (0.18, 0.15), (0.3, 0.02), (2.1, 2.0)] {
        let scene = Scene {
            late,
            way,
            ..Scene::new(&own)
        };
        assert_unheard(&play(&scene), &scene, &format!("{late} s late, and the Mac says {way}"));
    }
}

#[test]
fn a_microphone_that_opens_while_it_speaks_hears_none_of_it() {
    let own = its_own();
    for opens in [0.3, 1.5, 3.9] {
        let scene = Scene {
            opens: Some(opens),
            ..Scene::new(&own)
        };
        assert_unheard(&play(&scene), &scene, &format!("it opens at {opens} s"));
    }
}

#[test]
fn nor_when_the_computer_has_no_time_for_it() {
    let own = its_own();
    for busy in [4, 12] {
        let scene = Scene {
            busy,
            ..Scene::new(&own)
        };
        assert_unheard(&play(&scene), &scene, &format!("{busy} pieces at once"));
    }
}

#[test]
fn with_headphones_there_is_nothing_of_it() {
    let own = its_own();
    let scene = Scene {
        loud: -90.0,
        ..Scene::new(&own)
    };
    assert_unheard(&play(&scene), &scene, "headphones");
}

/// They put their headphones away, or come to a display. Nobody has heard it out of that yet, and a voice
/// that nobody knows is somebody's.
#[test]
fn it_knows_itself_when_it_comes_out_of_something_else_in_the_middle() {
    let own = its_own();
    for before in [None, Some((0.045, -22.0)), Some((0.3, -12.0))] {
        for (after, way) in [(0.7, 0.18), (1.3, 0.02), (2.0, 0.18), (2.7, 0.02)] {
            for loud in [-8.0, -16.0] {
                let scene = Scene {
                    moves: Some(Moves {
                        after,
                        known: 0.1,
                        before,
                    }),
                    loud,
                    way,
                    late: 0.03,
                    ..Scene::new(&own)
                };
                let is = play(&scene);
                let name = format!("from {before:?} after {after} s, {loud} dB: {:?}", is.steps);
                assert!(is.over.is_none(), "{name}, taken for somebody");
                assert!(is.leaks < ROOM, "{name}, {} dB of it were given", is.leaks);
            }
        }
    }
}

/// They have no pitch.
#[test]
fn keys_and_coughs_do_not_stop_it() {
    let own = its_own();
    let (mut noise, mut besides) = (Noise::new(5), vec![0.0; samples(5.0)]);
    for (at, length) in [(1.9, 0.02), (2.05, 0.02), (2.2, 0.03), (2.9, 0.25), (3.6, 0.02)] {
        let some = &mut besides[samples(at)..samples(at + length)];
        some.fill_with(|| 0.3 * noise.next());
    }
    let is = play(&Scene {
        besides: &besides,
        ..Scene::new(&own)
    });
    assert!(is.over.is_none(), "{:?}", is.steps);
}

#[test]
fn who_speaks_over_it_is_heard_from_their_first_word() {
    let (own, theirs) = (its_own(), theirs(2.0));
    // As loud as it, louder out of a small loudspeaker, and with headphones.
    for (loud, their_loud, bends) in [(-28.0, -28.0, 0.2), (-32.0, -24.0, 0.7), (-90.0, -30.0, 0.0)] {
        let scene = Scene {
            loud,
            their_loud,
            bends,
            theirs: Some((&theirs, 1.4)),
            ..Scene::new(&own)
        };
        let is = play(&scene);
        let name = format!("{loud} against {their_loud}: {:?}", is.steps);
        assert!(is.silent.is_some_and(|at| at < 1.4 + 0.4), "{name}");
        let (phrase, _) = is.over.expect(&name);
        let all = [&phrase[..], &is.still].concat();
        let (they, itself) = (stands_out(&theirs, &all), stands_out(&own, &all));
        assert!(they > 10.0 && itself == UNHEARD, "{name}: they {they}, itself {itself}");
        assert!(
            stands_out(&theirs[..samples(0.4)], &phrase) != UNHEARD,
            "{name}: without their first word"
        );
    }
}

/// "Stop": nobody needs to know what it was.
#[test]
fn a_short_word_only_makes_it_silent() {
    let (own, theirs) = (its_own(), theirs(0.3));
    let is = play(&Scene {
        their_loud: -20.0,
        theirs: Some((&theirs, 1.4)),
        ..Scene::new(&own)
    });
    assert!(is.silent.is_some_and(|at| at < 1.8), "{:?}", is.steps);
    assert!(is.over.is_some_and(|(phrase, _)| phrase.is_empty()), "{:?}", is.steps);
}

/// "Don't send it" without its beginning would be "send it".
#[test]
fn what_is_not_clear_is_given_to_nobody() {
    let (own, theirs) = (its_own(), theirs(2.0));
    // Out of a loudspeaker turned up too far, and somebody who began before it was known how that sounds.
    for (loud, their_loud, bends, at) in [(-20.0, -26.0, 1.0, 1.4), (-28.0, -26.0, 0.3, 0.3)] {
        let is = play(&Scene {
            loud,
            their_loud,
            bends,
            theirs: Some((&theirs, at)),
            ..Scene::new(&own)
        });
        let (phrase, _) = is.over.expect("it is silent");
        assert!(phrase.is_empty(), "{:?}", is.steps);
        assert!(
            is.leaks < ROOM && loudness(&is.still) < ROOM,
            "all of it, until they pause: {:?}",
            is.steps
        );
    }
}

#[test]
fn a_quick_answer_after_its_end_is_not_over_it() {
    let (own, theirs) = (its_own(), theirs(1.5));
    for after in [0.05, 0.3, 1.0] {
        let is = play(&Scene {
            their_loud: -26.0,
            theirs: Some((&theirs, 4.0 + after)),
            ..Scene::new(&own)
        });
        assert!(is.over.is_none(), "{after}: {:?}", is.steps);
        let (they, itself) = (stands_out(&theirs, &is.given), stands_out(&own, &is.given));
        assert!(they > 6.0 && itself == UNHEARD, "{after}: they {they}, itself {itself}");
    }
}

/// Whether it says something while the microphone hears this.
fn says_over(heard: &[f32]) -> Vec<bool> {
    let mouth = Arc::new(Mouth::default());
    mouth.opens();
    mouth.next.write([0.1; 960]);
    let mut ear = Ear::new(mouth.clone());
    let turn = |heard: &[f32]| {
        ear.turn(whole(heard).into(), Instant::now());
        let mut out = [0.0; CHUNK / 4];
        mouth.say(&mut out, Instant::now());
        out[0] != 0.0
    };
    heard.chunks(CHUNK).map(turn).collect()
}

#[test]
fn it_lets_them_finish_before_it_begins() {
    let they_talk = [theirs(2.0), vec![0.0; samples(1.0)]].concat();
    let begins = says_over(&they_talk).iter().position(|says| *says);
    assert!(
        begins.is_some_and(|at| (50..70).contains(&at)),
        "{begins:?}, and they were silent from 50 on"
    );
}

#[test]
fn it_does_not_wait_for_a_television() {
    let begins = says_over(&theirs(8.0)).iter().position(|says| *says);
    assert!(begins.is_some_and(|at| at < 150), "{begins:?}");
}
