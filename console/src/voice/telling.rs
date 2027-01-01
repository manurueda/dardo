//! What they read of the microphone and of the speech model.

use dardo::as_started;
use dardo_language::{ENGLISH, Texts, notices};
use dardo_voice::{Lost, Whom};

use super::Way;
use super::ears::Model;
use super::listening::Tells;

/// Whatever is wrong with the voice.
pub const MEANWHILE: &str = "You can type meanwhile.";
const AGAIN: &str = "Type unmute to try again.";

/// Where PulseAudio has the devices, as in Ubuntu 22.04, PipeWire runs beside it for the
/// screen, and has none of them.
const NO_MICROPHONE: &str = match cfg!(target_os = "linux") {
    true => "I find no microphone in PipeWire",
    false => "I find no microphone",
};

/// `None`: they read it elsewhere. `knows_how`: they have read before what to do once it
/// listens.
pub fn told(what: &Tells, way: &Way, knows_how: bool, texts: &Texts) -> Option<String> {
    let says = &texts.notices;
    Some(match what {
        // They have typed `unmute`, as if the keys went down.
        Tells::Listens if !way.converses => "I am listening. Type mute when you have said it.".into(),
        Tells::Listens if knows_how => format!("{}.", says.listening),
        Tells::Listens => "I am listening. Say what to do, or type it.".into(),
        Tells::Muted => way.muted.into(),
        Tells::HoldThem => way.keys.into(),
        Tells::Shortcut => "Another key or a click came with it, so I did not hear that.".into(),
        Tells::TooLong => "I listened for two minutes, the most at one time, and stopped. I did nothing with \
             what I heard. If it was for me, say it in parts."
            .into(),
        Tells::TakenBy(who) => {
            let says = says.hears_after_the_call(called(who, says));
            format!("{says} To be heard now, type unmute.")
        }
        Tells::Lost(why) => lost(why, says),
        Tells::HearsNothing => "I hear nothing at all, not even the room. Is the microphone muted?".into(),
        Tells::TooSoft => {
            "I hear somebody, but too softly. Come closer to the microphone, or turn it up in the sound settings."
                .into()
        }
        Tells::Model(Model::Comes(share)) if *share > 0.0 => format!("The speech model: {:.0} %", share * 100.0),
        Tells::Model(Model::Comes(_)) => {
            let size = way.missing.unwrap_or_default() / 1_000_000;
            format!("I am fetching the speech model ({size} MB). {MEANWHILE}")
        }
        Tells::Model(Model::Failed(why)) => says.speech_model_failed(why),
        Tells::Model(Model::Stopped(why)) => {
            format!("{} {AGAIN}", says.speech_model_stopped.full(why))
        }
        // It may say what to type.
        Tells::Model(Model::Useless(why)) => format!("{} {MEANWHILE}", as_started(why)),
        // They read it when the microphone opens.
        Tells::Model(Model::Ready) if way.converses => return None,
        Tells::Model(Model::Ready) => "I can hear you now.".into(),
    })
}

/// That nobody converses with them any more. The English words of the notices name a switch
/// in the window for the Mac, and here is none.
pub fn no_longer(says: &notices::Texts) -> &str {
    match says.live_stopped == ENGLISH.notices.live_stopped {
        true => "I stopped listening",
        false => says.live_stopped,
    }
}

fn lost(why: &Lost, says: &notices::Texts) -> String {
    let why = match why {
        Lost::NoMicrophone => return format!("{NO_MICROPHONE}: plug one in, or type."),
        // The system says what to do about it.
        Lost::Shut(why) => why,
        Lost::Gone => says.microphone_is_gone,
        Lost::Strange => says.microphone_is_strange,
        Lost::Silent => says.microphone_is_silent,
    };
    format!("{} {MEANWHILE}", says.microphone_stopped.full(why))
}

/// The same before anything was opened, or fetched for it.
pub fn is_not_there(why: &Lost, says: &notices::Texts) -> String {
    match why {
        Lost::NoMicrophone => format!("{NO_MICROPHONE}: plug one in, and start Dardo again."),
        Lost::Shut(why) => format!("{why}."),
        _ => says.microphone_stopped.full(says.microphone_is_gone),
    }
}

/// As a sentence calls them.
fn called<'a>(who: &'a Whom, says: &notices::Texts) -> &'a str {
    match who {
        Whom::App(name) => name,
        Whom::SomeApp => says.another_app,
        Whom::Call => says.a_call,
    }
}

#[cfg(test)]
mod tests {
    use dardo_language::Written;

    use super::*;

    /// What somebody reads whose microphone is open all the time, or only with the keys.
    fn reads(what: Tells, converses: bool, knows_how: bool) -> String {
        let way = Way {
            converses,
            missing: Some(481_290_000),
            keys: "To talk, hold them.",
            ..Way::default()
        };
        told(&what, &way, knows_how, ENGLISH).unwrap_or_default()
    }

    #[test]
    fn they_read_what_to_do_the_first_time_and_then_that_it_listens() {
        let listens = |converses, knows_how| reads(Tells::Listens, converses, knows_how);
        assert_eq!(listens(true, false), "I am listening. Say what to do, or type it.");
        assert_eq!(listens(true, true), "Listening.");
        let typed = "I am listening. Type mute when you have said it.";
        assert_eq!([listens(false, false), listens(false, true)], [typed; 2]);
        assert_eq!(reads(Tells::HoldThem, false, true), "To talk, hold them.");
    }

    #[test]
    fn on_a_call_they_read_who_has_the_microphone_and_how_to_be_heard_all_the_same() {
        let reads = |who| reads(Tells::TakenBy(who), true, true);
        assert_eq!(
            reads(Whom::App("Zoom".into())),
            "Zoom uses the microphone. I'll listen again after that. To be heard now, type unmute."
        );
        assert!(reads(Whom::Call).starts_with(ENGLISH.notices.a_call));
    }

    #[test]
    fn that_it_stopped_listening_they_read_in_words_that_they_know() {
        assert_eq!(no_longer(&ENGLISH.notices), "I stopped listening");
        let spanish = &Written::of("es").unwrap().texts().notices;
        assert_eq!(no_longer(spanish), spanish.live_stopped);
    }

    #[test]
    fn they_read_how_far_the_speech_model_is() {
        let model = |model| reads(Tells::Model(model), true, false);
        let begins = "I am fetching the speech model (481 MB). You can type meanwhile.";
        assert_eq!(model(Model::Comes(0.0)), begins);
        assert_eq!(model(Model::Comes(0.258)), "The speech model: 26 %");
        let stopped = "The speech model did not come: what came was not the model. I stopped trying, \
                       so that I do not download it again and again. Type unmute to try again.";
        assert_eq!(model(Model::Stopped("what came was not the model".into())), stopped);
        assert_eq!(
            model(Model::Failed("no connection".into())),
            ENGLISH.notices.speech_model_failed("no connection")
        );
        let broken = "This computer cannot run it. You can type meanwhile.";
        assert_eq!(model(Model::Useless("This computer cannot run it.".into())), broken);
        assert_eq!(model(Model::Ready), "", "the microphone says so in a moment");
        assert_eq!(reads(Tells::Model(Model::Ready), false, false), "I can hear you now.");
    }

    #[test]
    fn they_read_why_nobody_hears_them_and_that_they_can_type() {
        let allow = "Windows lets no desktop app hear: allow it in Settings > Privacy & security > Microphone";
        for (why, says) in [
            (Lost::NoMicrophone, format!("{NO_MICROPHONE}: plug one in, or type.")),
            (
                Lost::Shut(allow.into()),
                format!("The microphone stopped: {allow}. You can type meanwhile."),
            ),
        ] {
            assert_eq!(reads(Tells::Lost(why), true, true), says);
        }
        // What the Mac says, too, is in their language.
        let notices = &ENGLISH.notices;
        for (why, says) in [
            (Lost::Gone, notices.microphone_is_gone),
            (Lost::Strange, notices.microphone_is_strange),
            (Lost::Silent, notices.microphone_is_silent),
        ] {
            let says = format!("{} You can type meanwhile.", notices.microphone_stopped.full(says));
            assert_eq!(reads(Tells::Lost(why), true, true), says);
        }
    }

    #[test]
    fn where_nobody_can_hear_them_they_read_that_before_anything_comes_for_it() {
        let says = |why| is_not_there(&why, &ENGLISH.notices);
        assert_eq!(
            says(Lost::NoMicrophone),
            format!("{NO_MICROPHONE}: plug one in, and start Dardo again.")
        );
        let none = "Dardo hears through PipeWire, and that does not run here";
        assert_eq!(says(Lost::Shut(none.into())), format!("{none}."));
    }
}
