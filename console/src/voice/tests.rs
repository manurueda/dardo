//! Who is listened to, and how.

use dardo_speech::{MODELS, SpeechModel, early_enabled};

use super::*;
use crate::testing::{KEY, Room, Script, env};

/// Whether it listens to somebody who starts it like that, and what they read.
fn starts(given: &str, vars: &[(&str, &str)], change: impl FnOnce(&mut Script)) -> (bool, Vec<String>) {
    let home = tempfile::tempdir().unwrap();
    let mut user = Script::new([]).replying([]);
    user.room = Some(Room::default());
    change(&mut user);
    let given: Vec<String> = given.split_whitespace().map(String::from).collect();
    let listens = ears(&Args::read(&given).unwrap(), &env(home.path(), vars), &mut user).is_some();
    (listens, user.told)
}

#[test]
fn whoever_only_types_is_not_listened_to() {
    let as_it_is = |_: &mut Script| {};
    assert_eq!(starts("", &[], as_it_is), (true, vec![]));
    assert_eq!(starts("--mode dry-run", &[], as_it_is), (true, vec![]));
    for given in ["--text zoom", "--fake", "--stt off"] {
        assert_eq!(starts(given, &[], as_it_is), (false, vec![]), "{given}");
    }
    assert_eq!(starts("", &[("DARDO_STT", "off")], as_it_is), (false, vec![]));
    // This Dardo has no speech models.
    assert_eq!(starts("", &[], |user| user.room = None), (false, vec![]));
    let nobody = |user: &mut Script| {
        let room = user.room.take();
        *user = Script::new([]);
        user.room = room;
    };
    assert_eq!(starts("", &[], nobody), (false, vec![]));
}

/// They are not asked about a microphone then, and nothing is fetched.
#[test]
fn whoever_can_never_be_heard_reads_why_and_types() {
    let why = "The files for the voice are not beside dardo.exe. Unpack all of Dardo-for-Windows.zip again.";
    let told = starts("", &[], |user| {
        let room = user.room.as_ref().unwrap();
        room.inside().trouble = Some(why.into());
    });
    assert_eq!(told, (false, vec![format!("{why} You can type meanwhile.")]));
}

/// The settings that somebody has given.
fn settings(given: &[(&str, &str)]) -> Config {
    let home = tempfile::tempdir().unwrap();
    let vars = [("OPENAI_API_KEY", KEY), ("GROQ_API_KEY", KEY)];
    let vars: Vec<(&str, &str)> = vars.iter().chain(given).copied().collect();
    let args = Args::read(&[]).unwrap();
    args.settings.load(env(home.path(), &vars)).unwrap()
}

const CLAUDE: (&str, &str) = ("DARDO_LIVE_PROVIDER", "claude-code:m");
const REALTIME: (&str, &str) = ("DARDO_LIVE_PROVIDER", "openai-realtime:m");

#[test]
fn the_microphone_is_open_all_the_time_where_a_model_can_converse() {
    let way = |given: &[(&str, &str)]| {
        let way = Way::new(&settings(given), &Room::default(), &Words::USUAL);
        (way.converses, way.keys, way.to)
    };
    let (mute, talk) = (Words::USUAL.how_to_mute, Words::USUAL.how_to_talk);
    let nobody = Vec::<String>::new;
    assert_eq!(way(&[CLAUDE]), (true, mute, nobody()));
    assert_eq!(way(&[("DARDO_LIVE_PROVIDER", "off")]), (false, talk, nobody()));
    // Their voice goes where they said, and nowhere else.
    assert_eq!(way(&[REALTIME]), (true, mute, vec!["OpenAI".into()]));
    let here = ("DARDO_STT", "cohere:transcribe-2-nano");
    assert_eq!(way(&[REALTIME, here]), (false, talk, nobody()));
    let groq = ("DARDO_STT", "groq:whisper-large-v3");
    assert_eq!(way(&[CLAUDE, groq]), (true, mute, vec!["Groq".into()]));
}

#[test]
fn the_brain_gets_their_voice_only_as_they_have_read() {
    let way = |converses| Way {
        converses,
        ..Way::default()
    };
    let brain = |given: &[(&str, &str)], way: Option<Way>| {
        let its = for_the_brain(&settings(given), way.as_ref());
        [its.live_provider, its.stt, its.local_stt]
    };
    let nano = "cohere:transcribe-2-nano";
    // It looks for that model again each time, and does not say that it is not there yet.
    assert_eq!(brain(&[CLAUDE], Some(way(true))), ["claude-code:m", "off", nano]);
    assert_eq!(brain(&[REALTIME], Some(way(false))), ["off", "off", nano]);
    let groq = ("DARDO_STT", "groq:whisper-large-v3");
    assert_eq!(brain(&[CLAUDE, groq], Some(way(true))), ["claude-code:m", groq.1, ""]);
    // They said no to the microphone.
    assert_eq!(brain(&[CLAUDE, groq], None), ["off", "off", ""]);
    // Only a service would cost them twice, if it began before they have finished.
    let early = |given: &[(&str, &str)]| early_enabled(&for_the_brain(&settings(given), Some(&way(true))));
    assert_eq!((early(&[CLAUDE]), early(&[groq])), (true, false));
}

/// They read how large it is before their yes. A Dardo that cannot run any has none.
#[test]
fn the_model_that_comes_is_the_one_that_they_name_or_the_best() {
    let comes = |given: &[(&str, &str)]| ears::here().and_then(|ears| ears.missing(&settings(given)));
    let best = MODELS.first().map(SpeechModel::bytes);
    let off = ("DARDO_LIVE_PROVIDER", "off");
    let groq = ("DARDO_STT", "groq:whisper-large-v3");
    assert_eq!(comes(&[CLAUDE, groq]), best, "Claude Code hears nobody by itself");
    assert_eq!(comes(&[off, groq]), None);
    for model in MODELS {
        assert_eq!(comes(&[off, ("DARDO_STT", model.spec)]), Some(model.bytes()));
    }
}
