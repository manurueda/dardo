//! One word from a model: whether it answers, how soon, whether it sees the pictures
//! that Dardo cannot do without, and whether it has room for all that Dardo tells it.

use std::rc::Rc;
use std::time::Duration;

use dardo_kernel::{Frame, Message, Model, ModelError, Role, StreamTiming, Turn, split_spec};
use dardo_picture::Picture;
use dardo_providers::{Provider, Trouble, Where, find};
use dardo_text::text::quoted;
use futures_util::TryStreamExt;
use tokio::time::Instant;

use crate::manners::ROOM;

/// Some take none that is much smaller.
const SIDE: u16 = 256;
const BLACK: [u8; 3] = [0; 3];
const ASKS: &str = "Reply with the single word: ok";
/// Instead of that, for a server of the user's: some take a picture for a model that
/// sees none, and say nothing of it. Whoever guesses says another colour first.
const YELLOW: [u8; 3] = [255, 255, 0];
const LOOKS: &str = "Which colour is this picture? Reply with one English word.";
const SEEN: &str = "yellow";
/// Before that, for the same: many give a model room for 4,096 tokens, and this is
/// more, as are the instructions of Dardo with a screenshot.
const FILLS: &str = "This line only shows how much you can read. ";
const LINES: usize = 450;
/// In tokens: each of those lines has nine words. Whoever read fewer left some out.
const LEAST: u64 = 8 * LINES as u64;
/// What is wrong with a server of theirs that gives half of a thought. Only they can start it another way.
const THINKS_ALOUD: &str = "what the model thinks stands in its reply, and only </think> at the end of that. Start it \
                            so that it keeps the two apart (vLLM and SGLang: --reasoning-parser), or take a model that \
                            does not think.";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Word {
    /// Empty: it began to think, and had no room left for a word.
    pub text: String,
    /// Until it began, and until it was over.
    pub first: Duration,
    pub total: Duration,
}

/// It costs next to nothing, and tells them nothing of the user: the picture has one
/// colour. `choose_in`: where the user takes another model.
pub async fn ping(model: &dyn Model, choose_in: Where) -> Result<Word, ModelError> {
    let timing = StreamTiming::start();
    let (vendor, name) = split_spec(model.name());
    let provider = find(&vendor);
    let theirs = provider.filter(|provider| provider.is_their_own());
    let messages = match theirs {
        Some(_) => vec![
            Message::new(Role::System, FILLS.repeat(LINES)),
            Message::new(Role::User, LOOKS).showing(&[plain(YELLOW)]),
        ],
        None => vec![Message::new(Role::User, ASKS).showing(&[plain(BLACK)])],
    };
    let turn = Turn {
        messages: &messages,
        // Nobody knows whether a model of theirs thinks first, and that takes more than a word.
        max_tokens: 20 + theirs.map_or(0, |_| ROOM),
        timing: &timing,
    };
    let said: String = model.stream(turn).try_collect().await?;
    if let (Some(Provider { name: of, .. }), true) = (theirs, timing.thought_aloud.get()) {
        let said = THINKS_ALOUD.into();
        return Err(ModelError::other(THINKS_ALOUD).means(Trouble::Odd { of, said }));
    }
    if let (Some(Provider { id, .. }), Some(read)) = (theirs, all_read(&timing))
        && read < LEAST
    {
        let cut = ModelError::other(format!("it read only {read} tokens of what it was told"));
        return Err(cut.means(Trouble::NoRoom {
            id,
            model: name.into(),
            choose_in,
        }));
    }
    let text: String = said.trim().chars().take(20).collect();
    // Whoever thinks before they write may use up all of it for that. They are there, take the
    // picture and have room for the text.
    let is_whole = !timing.truncated.get();
    if text.is_empty() && is_whole {
        let nothing = ModelError::other("the reply had no text");
        return Err(match provider {
            Some(provider) => nothing.means(Trouble::NoWords { of: provider.name }),
            None => nothing,
        });
    }
    if let Some(Provider { id, .. }) = theirs
        && is_whole
        && !said.to_lowercase().contains(SEEN)
    {
        let wrong = ModelError::other(format!("it was shown {SEEN} and said {}", quoted(&text)));
        return Err(wrong.means(Trouble::Blind {
            id,
            model: name.into(),
            choose_in,
        }));
    }
    let until = |at: Option<Instant>| at.unwrap_or_else(Instant::now) - timing.started;
    Ok(Word {
        text,
        first: until(timing.first_token().or(timing.done())),
        total: until(timing.done()),
    })
}

/// What it says that it read, and what it still had of that. `None`: nobody says it.
fn all_read(timing: &StreamTiming) -> Option<u64> {
    let read = timing.input_tokens.get().filter(|&read| read > 0)?;
    Some(read + timing.cached_tokens.get().unwrap_or(0))
}

fn plain(colour: [u8; 3]) -> Rc<Frame> {
    let mut picture = Picture::black(SIDE.into(), SIDE.into());
    picture.rgb.as_chunks_mut().0.fill(colour);
    Rc::new(Frame::new(picture.to_jpeg(80), SIDE.into(), SIDE.into(), 0.0))
}

#[cfg(test)]
mod tests {
    use dardo_http::testing::{Answer, StubServer};
    use dardo_kernel::testing::{Reply, ScriptedModel};
    use serde_json::json;

    use super::*;
    use crate::testing::{events, made, made_anew};

    #[tokio::test(start_paused = true)]
    async fn it_needs_a_word_back() {
        let ms = Duration::from_millis;
        let ok = Reply {
            deltas: vec!["o".into(), "k\n".into()],
            before_first: ms(300),
            between: ms(10),
            ..Reply::default()
        };
        let word = |text: &str, first, total| Word {
            text: text.into(),
            first: ms(first),
            total: ms(total),
        };
        // It thought for so long, and was cut short there.
        let thinks = Reply {
            deltas: vec!["\n".into()],
            before_first: ms(300),
            truncated: true,
            ..Reply::default()
        };
        let nothing = || Err(ModelError::other("the reply had no text"));
        let gone = ModelError::other("model unavailable");
        for (reply, expected) in [
            (ok, Ok(word("ok", 300, 310))),
            (thinks, Ok(word("", 300, 300))),
            (Reply::from("  "), nothing()),
            (Reply::default(), nothing()),
            (Reply::from(gone.clone()), Err(gone)),
        ] {
            let model = ScriptedModel::new([reply]);
            assert_eq!(ping(&*model, Where::default()).await, expected);
            assert_eq!(model.prompt(0), ASKS);
        }
    }

    #[tokio::test]
    async fn a_server_of_the_users_that_gives_it_too_little_room_is_found_out() {
        let said = r#"{"error": "The model is loaded with context length of only 4096 tokens, which is not enough."}"#;
        let refuses = || StubServer::start([Answer::status(400, said)]);
        for (spec, asks, is_long) in [("lmstudio:m", LOOKS, true), ("groq:m", ASKS, false)] {
            let server = refuses();
            let model = made(spec, server.url("/v1"), &[("GROQ_API_KEY", "k")]);
            let e = ping(&*model, Where::default()).await.unwrap_err();
            assert!(matches!(e.trouble(), Some(Trouble::NoRoom { .. })), "{e:?}");
            let sent = server.requests()[0].json();
            let messages = sent["messages"].as_array().unwrap();
            assert_eq!(messages.last().unwrap()["content"][1]["text"], asks);
            let is_told = messages[0]["content"].as_str().is_some_and(|told| told.len() > 19_000);
            assert_eq!(is_told, is_long, "{spec}");
        }
    }

    /// KoboldCpp leaves out the beginning, answers the rest, and says how much it read.
    #[tokio::test]
    async fn a_server_that_leaves_out_half_of_it_is_found_out() {
        for (spec, usage, is_all) in [
            ("koboldcpp:m", json!({"prompt_tokens": 1433}), false),
            ("koboldcpp:m", json!({"prompt_tokens": 4538}), true),
            // It counts apart what it still had, or not at all.
            (
                "vllm:m",
                json!({"prompt_tokens": 12, "prompt_tokens_details": {"cached_tokens": 4580}}),
                true,
            ),
            ("vllm:m", json!({"prompt_tokens": 0}), true),
            // Nobody sends a service so much.
            ("groq:m", json!({"prompt_tokens": 90}), true),
        ] {
            let reply = [
                json!({"choices": [{"delta": {"content": "Yellow"}, "finish_reason": "stop"}]}),
                json!({"choices": [], "usage": usage}),
            ];
            let server = StubServer::start([events(&reply)]);
            let model = made(spec, server.url("/v1"), &[("GROQ_API_KEY", "k")]);
            let trouble = ping(&*model, Where::Here).await.err().map(|why| why.trouble().cloned());
            let is_cut = matches!(trouble, Some(Some(Trouble::NoRoom { .. })));
            assert_eq!((is_cut, trouble.is_none()), (!is_all, is_all), "{spec}: {reply:?}");
        }
    }

    #[tokio::test]
    async fn one_that_takes_no_pictures_is_found_out() {
        let said = r#"{"error": {"message": "This model does not support image input."}}"#;
        let server = StubServer::start([Answer::status(400, said)]);
        let model = made("vllm:reads-only", server.url("/v1"), &[]);
        let blind = Trouble::Blind {
            id: "vllm",
            model: "reads-only".into(),
            choose_in: Where::default(),
        };
        assert_eq!(
            ping(&*model, Where::default()).await.unwrap_err().trouble(),
            Some(&blind)
        );
        let sent = server.requests()[0].json();
        let picture = &sent["messages"][1]["content"][0]["image_url"]["url"];
        assert!(
            picture.as_str().unwrap().starts_with("data:image/jpeg;base64,/9j/"),
            "{sent}"
        );
    }

    /// Some take it, and hand their model the words alone.
    #[tokio::test]
    async fn one_that_never_saw_its_picture_is_found_out() {
        for (spec, said, end, sees) in [
            ("vllm:m", "Yellow.", "stop", true),
            ("vllm:m", "The colour of this picture is yellow.", "stop", true),
            ("vllm:m", "Blue", "stop", false),
            ("vllm:m", "I cannot see pictures.", "stop", false),
            // It had not come to that yet.
            ("vllm:m", "The picture shows a", "length", true),
            // Nobody asks a service for it: that says itself what its model cannot do.
            ("groq:m", "ok", "stop", true),
        ] {
            let reply = json!({"choices": [{"delta": {"content": said}, "finish_reason": end}]});
            let server = StubServer::start([events(&[reply])]);
            let model = made(spec, server.url("/v1"), &[("GROQ_API_KEY", "k")]);
            let trouble = ping(&*model, Where::Here).await.err().map(|why| why.trouble().cloned());
            let blind = Trouble::Blind {
                id: "vllm",
                model: "m".into(),
                choose_in: Where::Here,
            };
            assert_eq!(trouble, (!sees).then_some(Some(blind)), "{said}");
        }
    }

    /// Each thought of it would have to be told from its lines while it writes.
    #[tokio::test]
    async fn a_server_that_leaves_half_of_a_thought_in_the_reply_is_found_out() {
        let thinks = [json!({"choices": [{"delta": {"content": "Yellow, I think.\n</think>\n\nYellow"}}]})];
        for (spec, says) in [
            (
                "vllm:m",
                Some(
                    "vLLM did not answer as it should: what the model thinks stands in its reply, and only </think> at \
                     the end of that. Start it so that it keeps the two apart (vLLM and SGLang: --reasoning-parser), or \
                     take a model that does not think.",
                ),
            ),
            // They cannot change that at a service, and it is taken out all the same.
            ("groq:m", None),
        ] {
            let server = StubServer::start([events(&thinks)]);
            let model = made_anew(spec, server.url("/v1"), &[("GROQ_API_KEY", "k")]);
            let came = ping(&*model, Where::Here).await;
            let trouble = came
                .as_ref()
                .err()
                .and_then(|why| why.trouble())
                .map(ToString::to_string);
            assert_eq!((trouble.as_deref(), came.is_ok()), (says, says.is_none()), "{spec}");
        }
    }

    /// Cut in its thought, it would be taken, and nobody would know that it never gets to a word.
    #[tokio::test]
    async fn a_model_of_the_users_has_the_room_to_think_first() {
        for (spec, most) in [("vllm:m", 2068), ("groq:m", 20)] {
            let reply = json!({"choices": [{"delta": {"content": "Yellow"}, "finish_reason": "stop"}]});
            let server = StubServer::start([events(&[reply])]);
            let model = made(spec, server.url("/v1"), &[("GROQ_API_KEY", "k")]);
            ping(&*model, Where::Here).await.unwrap();
            let sent = server.requests()[0].json();
            let asked = [&sent["max_tokens"], &sent["max_completion_tokens"]];
            assert!(asked.contains(&&json!(most)), "{spec}: {asked:?}");
        }
    }
}
