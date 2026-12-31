//! The row of who thinks, in each way that it can stand: each has a picture, and the tests go through them all.

use dardo_app::{Missing, View};
use dardo_providers::{Provider, Trouble, Where, find};

use super::samples::{general, lacking, own, ready, refused_by, wants, with_closed, with_thinker};
use crate::own::Own;

pub const THEIR_SERVER: &str = "http://ada.example:8080/v1";
/// Those that a cloud gives are so long.
pub const LONG_SERVER: &str = "https://iad01-da243-7f3b2c1d.models.studio.example:8443/v1";

fn of(id: &str) -> &'static Provider {
    find(id).expect("somebody of the table")
}

/// They have pressed the key of this one, and write this there.
fn gives(whom: &str, field: &str, words: &str) -> Own {
    let mut own = wants(whom, &ready());
    general(&ready(), &own).write(field, words, &mut own);
    own
}

/// By name: what the app says, and what they have done.
pub fn states() -> Vec<(&'static str, View, Own)> {
    let nobody = View {
        thinker: None,
        ..ready()
    };
    let key = || gives("Gemini", "Paste your Gemini key", "an-invented-key");
    let server = || gives("Your server", "Address of your server", THEIR_SERVER);
    let refused = |trouble, own| refused_by(trouble, &ready(), own);
    let (bad, away) = (of("gemini").bad_key(), of("openai-compatible").away(THEIR_SERVER));
    let long = || gives("Your server", "Address of your server", LONG_SERVER);
    let theirs = of("openai-compatible");
    let no_key = theirs.no_key(Where::Settings("dardo"));
    let busy = Trouble::Busy { of: theirs.name };
    let which = Trouble::WhichModel {
        of: "llama.cpp",
        models: ["gemma4:e4b", "llama-4-scout", "qwen3-vl"].map(String::from).into(),
    };
    let no_money = Trouble::NoMoney { of: "Google" };
    let shut = Own {
        unopened: of("gemini").key.and_then(|key| key.page).map(String::from),
        ..wants("Gemini", &ready())
    };
    // Another one thinks meanwhile.
    let lacks = |id, missing, comes| View {
        thinker: with_thinker("mistral", "", ready()).thinker,
        ..lacking(id, Some(missing), comes, ready())
    };
    let presses = |name: &'static str, view: View| (wants(name, &view), view);
    let (installs, comes) = presses("Claude Code", lacks("claude-code", Missing::Program, false));
    let (gets, no_codex) = presses("ChatGPT", lacks("chatgpt", Missing::Program, false));
    let mut closed = with_closed("ollama", true, with_thinker("ollama", "gemma3:4b", ready()));
    closed.thinker.as_mut().expect("Ollama thinks").can = false;
    vec![
        ("nobody", nobody, own()),
        ("other", with_thinker("mistral", "mistral-large", ready()), own()),
        ("sign-in", ready(), wants("ChatGPT", &ready())),
        ("key", ready(), wants("Gemini", &ready())),
        ("key-wrong", ready(), refused(bad, key())),
        ("tried", ready(), key()),
        ("ollama", ready(), wants("This Mac", &ready())),
        ("address", ready(), wants("Your server", &ready())),
        ("away", ready(), refused(away, server())),
        ("model", ready(), refused(which, server())),
        ("others", ready(), wants("Others", &ready())),
        ("found", ready(), gives("Others", "Find another", "ai")),
        ("not-found", ready(), gives("Others", "Find another", "xyzxyz")),
        // What the drawing does not have.
        ("no-browser", ready(), shut),
        ("no-program", no_codex, gets),
        ("installs", comes, installs),
        ("refused", ready(), refused(no_money, key())),
        (
            "signed-out",
            lacking("chatgpt", Some(Missing::SignIn), false, ready()),
            own(),
        ),
        ("closed", closed, own()),
        ("server-key", ready(), refused(no_key, long())),
        ("server-busy", ready(), refused(busy, long())),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::page::How::{Lit, Pressed, Rests, Tried};
    use crate::page::{How, Kind};

    /// How the keys stand, from Claude Code to the others, and all that is read under them.
    fn seen(view: &View, own: &Own) -> ([How; 6], String) {
        let rows = crate::pages::minds::rows(view, own);
        let Kind::Minds { minds, .. } = &rows[0].controls[0].kind else {
            panic!("the first row has them");
        };
        let how: Vec<_> = minds.iter().map(|mind| mind.how).collect();
        let under = crate::page::Page(rows[1..].to_vec());
        let hints = under
            .0
            .iter()
            .flat_map(|row| &row.controls)
            .filter_map(|control| match &control.kind {
                Kind::Field { text, hint, .. } if text.is_empty() => Some(hint.clone()),
                Kind::Field { text, .. } => Some(text.clone()),
                _ => None,
            });
        let hints: Vec<_> = hints.collect();
        let words = under.words().into_iter().map(String::from);
        (
            how.try_into().expect("six keys"),
            hints.into_iter().chain(words).collect::<Vec<_>>().join(". "),
        )
    }

    #[test]
    fn in_each_state_one_key_says_who_thinks_and_one_thing_is_asked() {
        let all = states();
        let expected = [
            ("nobody", [Rests; 6], ""),
            ("other", [Rests, Rests, Rests, Rests, Rests, Lit], ""),
            (
                "sign-in",
                [Lit, Pressed, Rests, Rests, Rests, Rests],
                "With your ChatGPT plan",
            ),
            (
                "key",
                [Lit, Rests, Pressed, Rests, Rests, Rests],
                "Paste your Gemini key",
            ),
            (
                "key-wrong",
                [Lit, Rests, Pressed, Rests, Rests, Rests],
                "That key does not work. Paste another",
            ),
            ("tried", [Lit, Rests, Tried, Rests, Rests, Rests], ""),
            ("ollama", [Lit, Rests, Rests, Pressed, Rests, Rests], "Needs Ollama"),
            (
                "address",
                [Lit, Rests, Rests, Rests, Pressed, Rests],
                "Address of your server",
            ),
            (
                "away",
                [Lit, Rests, Rests, Rests, Pressed, Rests],
                "http://ada.example:8080/v1. No answer. Check the address",
            ),
            ("model", [Lit, Rests, Rests, Rests, Pressed, Rests], "Which model?"),
            ("others", [Lit, Rests, Rests, Rests, Rests, Pressed], "Find another"),
            ("found", [Lit, Rests, Rests, Rests, Rests, Pressed], "ai"),
            (
                "not-found",
                [Lit, Rests, Rests, Rests, Rests, Pressed],
                "xyzxyz. None is called that",
            ),
            (
                "no-browser",
                [Lit, Rests, Pressed, Rests, Rests, Rests],
                "Paste your Gemini key. Your browser did not open. The page is aistudio.google.com/apikey",
            ),
            (
                "no-program",
                [Rests, Pressed, Rests, Rests, Rests, Lit],
                "Needs Codex, from OpenAI",
            ),
            (
                "installs",
                [Pressed, Rests, Rests, Rests, Rests, Lit],
                "Needs a paid Claude plan",
            ),
            (
                "refused",
                [Lit, Rests, Pressed, Rests, Rests, Rests],
                "Nothing is left to pay Google with. Top up your account there, or take another model.",
            ),
            (
                "signed-out",
                [Rests, Pressed, Rests, Rests, Rests, Rests],
                "With your ChatGPT plan",
            ),
            (
                "closed",
                [Rests, Rests, Rests, Pressed, Rests, Rests],
                "Ollama does not answer at http://localhost:11434/v1. Is it running?",
            ),
            (
                "server-key",
                [Lit, Rests, Rests, Rests, Pressed, Rests],
                "Paste your iad01-da24…dio.example key",
            ),
            (
                "server-busy",
                [Lit, Rests, Rests, Rests, Pressed, Rests],
                "iad01-da243-7f3b2c1d.models.studio.example is busy, or has a problem of its own. Try again in a minute.",
            ),
        ];
        let seen: Vec<_> = all.iter().map(|(name, view, own)| (*name, seen(view, own))).collect();
        for ((name, (how, words)), (expects, keys, says)) in seen.iter().zip(expected) {
            assert_eq!((*name, how, &**words), (expects, &keys, says));
        }
        assert_eq!(seen.len(), expected.len());
    }
}
