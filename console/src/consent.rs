//! Who gets to see the screen, whether Dardo uses the mouse and the keyboard,
//! whether it listens, and the user's yes to it. It is asked for once: again only
//! when somebody new would see or hear it, or when Dardo only looked until then, or
//! did not listen, or not all the time.

use std::path::PathBuf;

use dardo_kernel::config::Env;
use dardo_kernel::private;
use serde::{Deserialize, Serialize};

use crate::terminal::Terminal;
use crate::voice::Way;

/// What it uses in Drive mode, as the user reads it when that is new.
const HANDS: &str = "your mouse and keyboard";
/// The same when it listens.
const MICROPHONE: &str = "your microphone";

/// What the user has agreed to, on this computer: whom, [`HANDS`], [`MICROPHONE`] with when
/// that is, and to whom their voice goes.
#[derive(Debug, Default, Serialize, Deserialize)]
struct Agreed {
    accepted: Vec<String>,
}

pub struct Sharing {
    /// The part of the screen.
    pub what: String,
    /// Who sees it, also when they only type.
    pub whom: Vec<String>,
    /// How it hears them. `None`: they only type.
    pub voice: Option<Way>,
    /// It uses their mouse and keyboard.
    pub hands: bool,
}

impl Sharing {
    /// For the user: who sees it. Not every password is black in a picture.
    pub fn sees(&self) -> String {
        let what = &self.what;
        match and(&self.all()) {
            Some(whom) => format!(
                "While it works, Dardo sends {what} and what you ask for to {whom}. If a password can be read there, \
                 it may be sent too."
            ),
            None => format!("While it works, Dardo looks at {what}. Nothing leaves this computer."),
        }
    }

    /// First those who see it anyway, and then whoever only converses with them.
    fn all(&self) -> Vec<String> {
        let mut all = self.whom.clone();
        let with = self.voice.iter().flat_map(|way| &way.with);
        all.extend(with.filter(|name| !self.whom.contains(name)).cloned());
        all
    }

    /// For the user, too: when it listens, what becomes of what they say, and how it does not
    /// listen.
    pub fn hears(&self) -> Option<String> {
        let way = self.voice.as_ref()?;
        let microphone = microphone(way.converses);
        let goes = match (and(&way.to), and(&self.all())) {
            (Some(whom), _) => format!("Your voice goes to {whom}."),
            (None, Some(whom)) => format!(
                "What you say is written down on this computer: the words go to {whom}, and your voice to nobody."
            ),
            (None, None) => "What you say is written down on this computer.".into(),
        };
        let comes = |bytes| format!(" It fetches a speech model for that, once: {} MB.", bytes / 1_000_000);
        let comes = way.missing.map(comes).unwrap_or_default();
        let keys = way.keys;
        Some(format!(
            "It listens to {microphone}. {goes}{comes}\n{keys} To only type, start it with --stt off."
        ))
    }

    /// For the user, too: what it uses, if anything.
    pub fn uses(&self) -> Option<String> {
        self.hands
            .then(|| format!("It uses {HANDS}. Leave them to it while it works."))
    }

    /// `yes`: the user gave it with the command. That can stand in a shortcut from before
    /// Dardo listened, so it is none to the microphone. `false`: it may do all that it did
    /// before, and not listen.
    pub fn settle(&self, env: &Env, yes: bool, terminal: &mut dyn Terminal) -> Result<bool, String> {
        let file = file(env);
        let agreed = read(&file);
        let is_new = |name: &String| !agreed.as_ref().is_some_and(|agreed| agreed.accepted.contains(name));
        let hands = self.hands.then(|| HANDS.to_owned());
        let mut new: Vec<String> = self.whom.iter().cloned().chain(hands).filter(is_new).collect();
        let with = self.all().split_off(self.whom.len());
        let to = |way: &Way| way.to.iter().map(|whom| format!("your voice to {whom}")).collect();
        let voice: Vec<String> = self.voice.as_ref().map(to).unwrap_or_default();
        // Whoever agreed to all the time did to less, too.
        let is_more = |way: &&Way| way.converses || is_new(&microphone(true));
        let microphone = self.voice.as_ref().filter(is_more).map(|way| microphone(way.converses));
        let voice: Vec<String> = with.into_iter().chain(microphone).chain(voice).filter(is_new).collect();
        let is_voice_all = new.is_empty();
        if agreed.is_some() && is_voice_all && voice.is_empty() {
            return Ok(true);
        }
        let hears = match yes {
            true if voice.is_empty() => true,
            true => {
                let answer = terminal.ask("--yes alone opens no microphone. May Dardo listen to you? [y/N]");
                answer.is_some_and(|answer| is_a_yes(&answer))
            }
            false => {
                let since = and(&[&new[..], &voice[..]].concat()).filter(|_| agreed.is_some());
                let since = since.map_or(String::new(), |new| format!("New since you last agreed: {new}. "));
                let answer = terminal.ask(&format!("{since}Do you agree? [y/N]"));
                let answer = answer.ok_or("this needs your yes: start it in a terminal, or add --yes")?;
                if !is_a_yes(&answer) {
                    return match agreed.is_some() && is_voice_all {
                        true => Ok(false),
                        false => Err("you did not agree, so nothing of the screen was sent".into()),
                    };
                }
                true
            }
        };
        if hears {
            new.extend(voice);
        }
        let mut all = agreed.unwrap_or_default();
        all.accepted.extend(new);
        let bytes = serde_json::to_vec(&all).map_err(|why| why.to_string())?;
        private::replace(&file, &bytes)
            .map_err(|why| format!("could not remember your yes in {}: {why}", file.display()))?;
        Ok(hears)
    }
}

/// Whether they have ever agreed here, and be it to a model on this computer.
pub fn was_given(env: &Env) -> bool {
    read(&file(env)).is_some()
}

fn is_a_yes(answer: &str) -> bool {
    matches!(answer.to_lowercase().as_str(), "y" | "yes" | "s" | "si" | "sí")
}

/// As the user reads it. `converses`: see [`Way`].
fn microphone(converses: bool) -> String {
    let when = match converses {
        true => "while this window is open",
        false => "only while you hold the keys for it",
    };
    format!("{MICROPHONE} {when}")
}

fn file(env: &Env) -> PathBuf {
    env.home().join(".dardo").join("client-consent.json")
}

/// `None`: the user never agreed, or nobody can tell to what.
fn read(file: &PathBuf) -> Option<Agreed> {
    serde_json::from_slice(&std::fs::read(file).ok()?).ok()
}

/// `A`, `A and B`, `A, B and C`.
fn and(names: &[String]) -> Option<String> {
    let (last, before) = names.split_last()?;
    Some(match before {
        [] => last.clone(),
        before => format!("{} and {last}", before.join(", ")),
    })
}

#[cfg(test)]
mod tests {
    use tempfile::TempDir;

    use super::*;
    use crate::testing::{Script, env};

    fn sharing(whom: &[&str]) -> Sharing {
        Sharing {
            what: "your screen".into(),
            whom: whom.iter().map(|name| name.to_string()).collect(),
            voice: None,
            hands: false,
        }
    }

    /// Whether it went on, and what was asked. `answer`: of somebody, if
    /// there is somebody.
    fn settled(home: &TempDir, whom: &[&str], answer: Option<&str>) -> (bool, Vec<String>) {
        let mut terminal = Script::new(answer);
        let done = sharing(whom).settle(&env(home.path(), &[]), false, &mut terminal);
        (done.is_ok(), terminal.asked)
    }

    #[test]
    fn it_says_who_sees_what() {
        assert_eq!(
            sharing(&["Anthropic", "OpenAI", "Google"]).sees(),
            "While it works, Dardo sends your screen and what you ask for to Anthropic, OpenAI and Google. If a \
             password can be read there, it may be sent too."
        );
        assert!(
            sharing(&[])
                .sees()
                .ends_with("looks at your screen. Nothing leaves this computer.")
        );
    }

    #[test]
    fn it_says_what_it_uses() {
        assert_eq!(sharing(&[]).uses(), None);
        let hands = Sharing {
            hands: true,
            ..sharing(&[])
        };
        assert_eq!(
            hands.uses().as_deref(),
            Some("It uses your mouse and keyboard. Leave them to it while it works.")
        );
    }

    /// Somebody who is heard all the time, and written down here.
    fn listens() -> Way {
        Way {
            converses: true,
            keys: "Press Control twice to mute it.",
            ..Way::default()
        }
    }

    #[test]
    fn it_says_when_it_listens_and_where_what_they_say_goes() {
        let hears = |whom: &[&str], way: Way| {
            let sharing = Sharing {
                voice: Some(way),
                ..sharing(whom)
            };
            sharing.hears().unwrap()
        };
        assert_eq!(sharing(&["Anthropic"]).hears(), None);
        assert_eq!(
            hears(
                &["Anthropic"],
                Way {
                    missing: Some(481_290_000),
                    ..listens()
                }
            ),
            "It listens to your microphone while this window is open. What you say is written down on this computer: \
             the words go to Anthropic, and your voice to nobody. It fetches a speech model for that, once: 481 MB.\n\
             Press Control twice to mute it. To only type, start it with --stt off."
        );
        let held = Way {
            converses: false,
            keys: "Hold Control.",
            ..listens()
        };
        assert_eq!(
            hears(&[], held),
            "It listens to your microphone only while you hold the keys for it. What you say is written down on this \
             computer.\nHold Control. To only type, start it with --stt off."
        );
        // They have named a service for it.
        let to = Way {
            to: vec!["Groq".into()],
            ..listens()
        };
        assert!(hears(&["Anthropic"], to).contains("open. Your voice goes to Groq.\n"));
    }

    /// They said yes when it did not listen.
    #[test]
    fn whoever_agreed_before_is_asked_about_their_microphone_and_can_go_on_typing() {
        let home = tempfile::tempdir().unwrap();
        settled(&home, &["Anthropic"], Some("y"));
        let asks = |whom: &[&str], to: &[&str], answer: Option<&str>| {
            let mut terminal = Script::new(answer);
            let way = Way {
                to: to.iter().map(|name| name.to_string()).collect(),
                ..listens()
            };
            let sharing = Sharing {
                voice: Some(way),
                ..sharing(whom)
            };
            let done = sharing.settle(&env(home.path(), &[]), false, &mut terminal);
            (done.ok(), terminal.asked)
        };
        let new = |what: &str| vec![format!("New since you last agreed: {what}. Do you agree? [y/N]")];
        let microphone = new("your microphone while this window is open");
        assert_eq!(asks(&["Anthropic"], &[], Some("n")), (Some(false), microphone.clone()));
        // Somebody else would see the screen, too.
        assert_eq!(
            asks(&["Google"], &[], Some("n")),
            (None, new("Google and your microphone while this window is open"))
        );
        assert_eq!(asks(&["Anthropic"], &[], Some("y")), (Some(true), microphone));
        assert_eq!(asks(&["Anthropic"], &[], None), (Some(true), vec![]));
        assert_eq!(
            asks(&["Anthropic"], &["Groq"], Some("y")),
            (Some(true), new("your voice to Groq"))
        );
        assert_eq!(asks(&["Anthropic"], &["Groq"], None), (Some(true), vec![]));
        assert_eq!(settled(&home, &["Anthropic"], None), (true, vec![]));
    }

    /// They can change who thinks at any time, and only some can converse.
    #[test]
    fn a_yes_to_the_microphone_with_the_keys_down_is_none_to_it_all_the_time() {
        let asks = |home: &TempDir, converses: bool, answer: Option<&str>| {
            let mut terminal = Script::new(answer);
            let sharing = Sharing {
                voice: Some(Way { converses, ..listens() }),
                ..sharing(&["Anthropic"])
            };
            let done = sharing.settle(&env(home.path(), &[]), false, &mut terminal);
            (done.ok(), terminal.asked)
        };
        let new = |when: &str| {
            let question = format!("New since you last agreed: your microphone {when}. Do you agree? [y/N]");
            (Some(true), vec![question])
        };
        let nothing = (Some(true), vec![]);
        let home = tempfile::tempdir().unwrap();
        settled(&home, &["Anthropic"], Some("y"));
        assert_eq!(
            asks(&home, false, Some("y")),
            new("only while you hold the keys for it")
        );
        assert_eq!(asks(&home, true, Some("y")), new("while this window is open"));
        assert_eq!(
            [asks(&home, false, None), asks(&home, true, None)],
            [nothing.clone(), nothing.clone()]
        );
        // The other one is less.
        let home = tempfile::tempdir().unwrap();
        assert!(asks(&home, true, Some("y")).0.is_some());
        assert_eq!(asks(&home, false, None), nothing);
    }

    /// They said yes when it only looked.
    #[test]
    fn whoever_agreed_before_is_asked_about_their_mouse_and_keyboard() {
        let home = tempfile::tempdir().unwrap();
        settled(&home, &["Anthropic"], Some("y"));
        let asks = |answer: Option<&str>| {
            let mut terminal = Script::new(answer);
            let hands = Sharing {
                hands: true,
                ..sharing(&["Anthropic"])
            };
            let done = hands.settle(&env(home.path(), &[]), false, &mut terminal);
            (done.is_ok(), terminal.asked)
        };
        let question = "New since you last agreed: your mouse and keyboard. Do you agree? [y/N]".to_owned();
        assert_eq!(asks(Some("n")), (false, vec![question.clone()]));
        assert_eq!(asks(Some("y")), (true, vec![question]));
        assert_eq!(asks(None), (true, vec![]));
        assert_eq!(settled(&home, &["Anthropic"], None), (true, vec![]));
    }

    #[test]
    fn everybody_is_asked_for_once() {
        let home = tempfile::tempdir().unwrap();
        let (went_on, asked) = settled(&home, &["Anthropic"], Some("y"));
        assert_eq!((went_on, &asked[..]), (true, &["Do you agree? [y/N]".to_owned()][..]));
        assert_eq!(settled(&home, &["Anthropic"], None), (true, vec![]));
        // Fewer than before, and nobody at all.
        assert_eq!(settled(&home, &[], None), (true, vec![]));

        let (went_on, asked) = settled(&home, &["Anthropic", "Google"], Some("Yes"));
        assert!(
            went_on && asked[0].starts_with("New since you last agreed: Google. "),
            "{asked:?}"
        );
        assert_eq!(settled(&home, &["Google", "Anthropic"], None), (true, vec![]));
    }

    #[test]
    fn the_first_yes_is_also_asked_for_when_everything_stays_here() {
        let home = tempfile::tempdir().unwrap();
        assert_eq!(settled(&home, &[], Some("y")).1.len(), 1);
        assert_eq!(settled(&home, &[], None), (true, vec![]));
    }

    #[test]
    fn a_yes_in_spanish_is_one() {
        for yes in ["sí", "S", "si"] {
            let home = tempfile::tempdir().unwrap();
            assert!(settled(&home, &["Anthropic"], Some(yes)).0, "{yes}");
        }
    }

    #[test]
    fn without_a_yes_nothing_is_remembered() {
        let home = tempfile::tempdir().unwrap();
        for answer in [Some("no"), Some(""), Some("yes please"), None] {
            assert_eq!(settled(&home, &["Anthropic"], answer).1.len(), 1, "{answer:?}");
            assert!(!settled(&home, &["Anthropic"], answer).0, "{answer:?}");
        }
        assert!(!file(&env(home.path(), &[])).exists());
    }

    #[test]
    fn a_yes_can_come_with_the_command() {
        let home = tempfile::tempdir().unwrap();
        let mut nobody = Script::new([]);
        let env = env(home.path(), &[]);
        assert_eq!(sharing(&["Anthropic"]).settle(&env, true, &mut nobody), Ok(true));
        assert!(nobody.asked.is_empty());
        assert_eq!(settled(&home, &["Anthropic"], None), (true, vec![]));
    }

    /// Whoever has it in a shortcut wrote that before Dardo listened.
    #[test]
    fn a_yes_that_comes_with_the_command_opens_no_microphone() {
        let starts = |home: &TempDir, yes: bool, answer: Option<&str>| {
            let mut terminal = Script::new(answer);
            let listens = Sharing {
                voice: Some(listens()),
                ..sharing(&["Anthropic"])
            };
            let done = listens.settle(&env(home.path(), &[]), yes, &mut terminal);
            (done, terminal.asked)
        };
        let asks = vec!["--yes alone opens no microphone. May Dardo listen to you? [y/N]".to_owned()];
        let home = tempfile::tempdir().unwrap();
        for nobody in [Some("n"), None] {
            assert_eq!(starts(&home, true, nobody), (Ok(false), asks.clone()), "{nobody:?}");
        }
        // To all else it was one.
        assert_eq!(settled(&home, &["Anthropic"], None), (true, vec![]));
        assert_eq!(starts(&home, true, Some("y")), (Ok(true), asks));
        assert_eq!(starts(&home, true, None), (Ok(true), vec![]));
        assert_eq!(starts(&home, false, None), (Ok(true), vec![]));
    }

    #[test]
    fn a_file_nobody_can_read_counts_for_nothing() {
        let home = tempfile::tempdir().unwrap();
        settled(&home, &["Anthropic"], Some("y"));
        std::fs::write(file(&env(home.path(), &[])), "{").unwrap();
        assert_eq!(settled(&home, &["Anthropic"], None).1.len(), 1);
    }
}
