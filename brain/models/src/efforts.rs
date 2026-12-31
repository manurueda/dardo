//! How much a model with a key can be asked to think, by the page of its maker. Of any other one nobody has said it
//! here, and then the user is not asked. Claude Code and Codex are asked themselves.

use dardo_providers::Provider;

use crate::gemini;
use crate::manners::ROOM;

/// Not at all.
pub const NONE: &str = "none";

/// The least first, and which one Dardo asks for by itself. `None`: that is not known, or there is nothing to choose.
pub fn of(provider: &Provider, model: &str) -> Option<(Vec<&'static str>, &'static str)> {
    let (efforts, usual) = match provider.id {
        // developers.openai.com/api/docs/guides/reasoning. Nothing is said to them, and they think at medium then.
        "openai" if model.starts_with("gpt-6") => ("low medium high xhigh max", "medium"),
        "anthropic" => claude(model)?,
        "gemini" => (google(model)?, gemini::by_itself(model)),
        // docs.grok.com/docs/guides/reasoning
        "xai" if ["grok-4.6", "grok-4.7"].contains(&model) => ("low medium high xhigh", "low"),
        "xai" if model == "grok-4.5" => ("low medium high", "low"),
        _ => return None,
    };
    Some((efforts.split(' ').collect(), usual))
}

/// platform.claude.com/docs/en/build-with-claude/effort. Sonnet and Opus 5.6 always think, and Dardo asks for as
/// little as they can.
fn claude(model: &str) -> Option<(&'static str, &'static str)> {
    let is = |names: &[&str]| names.iter().any(|name| model.starts_with(name));
    if is(&["claude-haiku-5-5"]) {
        Some(("none low medium high xhigh max", NONE))
    } else if is(&[
        "claude-sonnet-5-6",
        "claude-opus-5-6",
        "claude-opus-5-5",
        "claude-fable-5",
    ]) {
        Some(("low medium high xhigh max", "low"))
    } else {
        None
    }
}

/// aistudio.google.com/docs/thinking
fn google(model: &str) -> Option<&'static str> {
    Some(match model {
        "gemini-helium" => "minimal low medium high xhigh",
        "gemini-4-neon" => "low medium high xhigh",
        "gemini-3.8-flash" | "gemini-3.1-pro-preview" => "low medium high",
        "gemini-3.6-flash" | "gemini-3.5-flash-lite" | "gemini-3.1-flash-lite" => "minimal low medium high",
        "gemini-3-pro-preview" => "low high",
        _ => return None,
    })
}

/// Which of these Dardo asks for by itself where only a list says what there is: not to think at all, or little.
pub fn by_itself(efforts: &[String]) -> Option<&String> {
    let is = |name: &str| efforts.iter().find(|effort| *effort == name);
    is(NONE).or_else(|| is("low")).or(efforts.first())
}

/// What it thinks counts with its answer, so that needs so much more room, in tokens. Nobody has measured how much
/// it is for a step of Dardo's at more than low.
pub fn room(effort: &str) -> u32 {
    match effort {
        NONE => 0,
        "medium" => 2 * ROOM,
        "high" => 4 * ROOM,
        "xhigh" | "max" => 8 * ROOM,
        _ => ROOM,
    }
}

/// Whether one that is to think so much may need minutes before it says a word. The user has chosen that, and
/// a thought that is broken off was paid for nothing.
pub fn needs_minutes(effort: &str) -> bool {
    ["high", "xhigh", "max"].contains(&effort)
}

#[cfg(test)]
mod tests {
    use dardo_http::Http;
    use dardo_http::testing::StubServer;
    use dardo_kernel::{StreamTiming, split_spec};
    use dardo_providers::{all, find};
    use serde_json::json;

    use super::*;
    use crate::testing::{events, reply_to, sent, settings};

    #[test]
    fn what_dardo_asks_for_by_itself_is_one_of_those_that_there_are() {
        for (id, models) in [
            ("openai", vec!["gpt-6-luna", "gpt-6.1-terra", "gpt-6.3-astra"]),
            (
                "anthropic",
                vec!["claude-haiku-5-5", "claude-sonnet-5-6", "claude-opus-5-6"],
            ),
            (
                "gemini",
                vec![
                    "gemini-helium",
                    "gemini-4-neon",
                    "gemini-3.1-pro-preview",
                    "gemini-3.8-flash",
                ],
            ),
            ("xai", vec!["grok-4.7", "grok-4.5"]),
        ] {
            for model in models {
                let (efforts, usual) = of(find(id).unwrap(), model).expect(model);
                assert!(efforts.contains(&usual), "{model}: {usual} of {efforts:?}");
            }
        }
        for (id, model) in [
            ("openai", "gpt-5-mini"),
            ("gemini", "gemini-2.5-flash"),
            ("groq", "gpt-6-luna"),
        ] {
            assert_eq!(of(find(id).unwrap(), model), None, "{model}");
        }
    }

    /// Whoever begins with a maker can choose there how much it is to think.
    #[test]
    fn the_first_model_of_each_maker_that_is_known_here_has_some() {
        let known = ["openai", "anthropic", "gemini", "xai"];
        for provider in all().filter(|provider| known.contains(&provider.id)) {
            let start = provider.start.expect("one to start with");
            assert!(of(provider, start).is_some(), "{start}");
        }
    }

    /// The menu promises it, so it has to arrive.
    #[tokio::test]
    async fn what_they_chose_is_in_what_is_sent() {
        for (spec, key, effort, place) in [
            ("openai:gpt-6-luna", "OPENAI_API_KEY", "max", "/reasoning/effort"),
            (
                "anthropic:claude-sonnet-5-6",
                "ANTHROPIC_API_KEY",
                "high",
                "/output_config/effort",
            ),
            (
                "gemini:gemini-4-neon",
                "GEMINI_API_KEY",
                "xhigh",
                "/generationConfig/thinkingConfig/thinkingLevel",
            ),
            ("xai:grok-4.7", "XAI_API_KEY", "xhigh", "/reasoning/effort"),
            (
                "openrouter:openai/gpt-6-luna",
                "OPENROUTER_API_KEY",
                "max",
                "/reasoning/effort",
            ),
        ] {
            let sent_with = async |effort: Option<&str>| {
                let server = StubServer::start([events(&[])]);
                let mut config = settings(spec, server.url("/v1"), &[(key, "k")]);
                let vendor = split_spec(spec).0;
                config
                    .efforts
                    .extend(effort.map(|effort| (vendor.clone(), effort.to_owned())));
                let model = crate::make(spec, &config, &Http::new()).unwrap();
                // An empty answer is a failure, and that is all right here.
                let _ = reply_to(&*model, "go", &[], &StreamTiming::start()).await;
                sent(&server).swap_remove(0)
            };
            let chosen = sent_with(Some(effort)).await;
            assert_eq!(chosen.pointer(place), Some(&json!(effort)), "{spec}: {chosen}");
            // While they have chosen nothing it is as it was before anybody could.
            let by_itself = sent_with(None).await;
            assert_ne!(by_itself.pointer(place), Some(&json!(effort)), "{spec}");
        }
    }
}
