//! The models of the user's ChatGPT plan that Dardo can use, as Codex lists them
//! (`model/list`), and which of them thinks while they have chosen none.
//!
//! That is not the one in Codex's own settings: the ChatGPT app writes there what it uses
//! for programming, the largest there is, and that it thinks for as long as it can.

use dardo_kernel::config::Chosen;
use dardo_kernel::{Config, ModelError};
use dardo_providers::{CHATGPT, Choice};
use serde_json::Value;

use super::ChatGpt;

/// How much one thinks that nobody has measured.
const EFFORT: &str = "low";

/// These say how Codex works and not how much it thinks: it gives parts of the work to
/// others, or goes on for hours.
const NO_EFFORT: [&str; 2] = ["ultra", "persistent"];

/// Those that take pictures, that Codex does not hide and that were not refused. The
/// first one is what `chatgpt:default` thinks with. `recommended` is for whoever asks:
/// that is in no list of Codex's.
pub async fn choices(config: &Config) -> Result<Vec<Choice>, ModelError> {
    let server = ChatGpt::new("default", config).server().await?;
    Ok(server.models().left(refused(&config.chosen)))
}

/// What a running Codex has to think with.
#[derive(Debug, Default)]
pub struct Models {
    /// As Codex lists them. None: it does not say.
    listed: Vec<Choice>,
    /// What Codex would take by itself.
    usual: String,
    /// The model in Codex's own settings, if they have somebody else there than OpenAI.
    /// They set that up, so it stays.
    theirs: Option<String>,
}

/// Who thinks in a thread, and how much. No model: the one that Codex's own settings say.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Mind {
    pub model: String,
    pub effort: String,
}

impl Models {
    /// `list` and `settings`: the answers to `model/list` and `config/read`.
    pub fn read(list: &Value, settings: &Value) -> Models {
        let listed = list["data"].as_array().into_iter().flatten();
        let listed: Vec<&Value> = listed.filter(|model| is_for_dardo(model)).collect();
        let usual = listed.iter().find(|model| model["isDefault"] == true);
        let usual = usual.map_or("", |model| id(model)).to_owned();
        let settings = &settings["config"];
        let runs_it = settings["model_provider"].as_str().unwrap_or("openai");
        let theirs = || settings["model"].as_str().unwrap_or(&usual).to_owned();
        Models {
            theirs: (runs_it != "openai").then(theirs),
            listed: listed.into_iter().map(choice).collect(),
            usual,
        }
    }

    /// Who can think. The first of them does for a user who chose none.
    fn left(&self, is_out: impl Fn(&str) -> bool) -> Vec<Choice> {
        let listed = self.listed.iter().filter(|choice| !is_out(&choice.id));
        let mut left: Vec<Choice> = listed.cloned().collect();
        let first = match &self.theirs {
            // Whoever runs that one for them need not have any other.
            Some(theirs) if is_out(theirs) => return vec![],
            Some(theirs) => theirs.clone(),
            None => first(&left, &self.usual).to_owned(),
        };
        match left.iter().position(|choice| choice.id == first) {
            Some(at) => left[..=at].rotate_right(1),
            None if first.is_empty() => {}
            None => left.insert(0, unlisted(&first)),
        }
        left
    }

    /// Who thinks for a user who chose this `model` and wants it to think so much. Each is
    /// empty while they have chosen none.
    pub fn mind(&self, model: &str, effort: &str, chosen: &Chosen) -> Mind {
        let is_out = refused(chosen);
        let left = self.left(&is_out);
        let model = match left.first() {
            Some(first) if model.is_empty() || is_out(model) => &first.id,
            _ => model,
        };
        // It says no to an effort that it does not know. What one takes that is in no list
        // nobody knows.
        let choice = left.iter().find(|choice| choice.id == model);
        let other = choice.filter(|choice| !choice.takes(effort));
        let other = other.and_then(|choice| choice.effort.as_deref());
        let effort = match other.unwrap_or(effort) {
            "" => EFFORT,
            effort => effort,
        };
        Mind {
            model: model.to_owned(),
            effort: effort.to_owned(),
        }
    }

    /// The plan of the user does not have `model`: another one thinks from now on, if there
    /// is any, and whoever shows it to the user knows that from `chosen`.
    pub fn refuse(&self, model: &str, chosen: &Chosen) -> bool {
        let is_refused = refused(chosen);
        let left = self.left(|id| id == model || is_refused(id));
        let instead = left.first();
        if let Some(instead) = instead {
            chosen.refuse(CHATGPT.id, model, instead);
        }
        instead.is_some()
    }
}

fn refused(chosen: &Chosen) -> impl Fn(&str) -> bool {
    move |model: &str| chosen.instead_of(CHATGPT.id, model).is_some()
}

/// It takes pictures, and Codex shows it to whoever chooses. One that does not say what it
/// takes is of a Codex that knew nothing else.
fn is_for_dardo(model: &Value) -> bool {
    let takes = model["inputModalities"].as_array();
    let sees = takes.is_none_or(|takes| takes.iter().any(|it| it == "image"));
    sees && model["hidden"] != true && !id(model).is_empty()
}

fn id(model: &Value) -> &str {
    model["model"].as_str().or(model["id"].as_str()).unwrap_or_default()
}

fn choice(model: &Value) -> Choice {
    let efforts = model["supportedReasoningEfforts"].as_array().into_iter().flatten();
    let efforts = efforts.filter_map(|one| one["reasoningEffort"].as_str());
    let efforts = efforts.filter(|one| !NO_EFFORT.contains(one));
    let efforts: Vec<String> = efforts.map(str::to_owned).collect();
    let usual = model["defaultReasoningEffort"].as_str();
    let measured = CHATGPT.recommended().find(|one| one.model == id(model));
    let measured = measured.and_then(|one| one.effort);
    let effort = [measured, Some(EFFORT), usual].into_iter().flatten();
    Choice {
        id: id(model).into(),
        name: name(model["displayName"].as_str().unwrap_or(id(model))),
        effort: effort.map(str::to_owned).find(|effort| efforts.contains(effort)),
        efforts,
        recommended: false,
    }
}

fn unlisted(model: &str) -> Choice {
    Choice {
        id: model.into(),
        name: name(model),
        efforts: vec![],
        effort: None,
        recommended: false,
    }
}

/// As people say it, "GPT-6 Luna". Codex writes "GPT-6-Luna", and `gpt-6-luna` where its
/// maker gave it no name.
fn name(written: &str) -> String {
    let Some(("gpt" | "GPT", rest)) = written.split_once('-') else {
        return written.into();
    };
    let words = rest.split('-').map(|word| {
        let (first, more) = word.split_at(word.chars().next().map_or(0, char::len_utf8));
        first.to_uppercase() + more
    });
    format!("GPT-{}", words.collect::<Vec<_>>().join(" "))
}

/// Who thinks while nobody was chosen: the first that was measured (docs/models.md), or a
/// newer one of its kind. If a plan has neither, an older one of the last kind, and else
/// `usual`, which is what Codex itself would take.
/// The list changes every few weeks, and no Dardo has to be told.
fn first<'a>(choices: &'a [Choice], usual: &'a str) -> &'a str {
    let ids = || choices.iter().map(|choice| &*choice.id);
    let newest = |measured: &str, is_any_age: bool| {
        let (name, since) = kind(measured).expect("a test reads it");
        let alike = ids().filter_map(|id| kind(id).zip(Some(id)));
        let alike = alike.filter(|((kind, _), _)| *kind == name);
        let alike = alike.filter(|((_, number), _)| is_any_age || *number >= since);
        alike.max_by(|a, b| a.0.cmp(&b.0)).map(|(_, id)| id)
    };
    let measured = || CHATGPT.recommended().map(|one| one.model);
    let is_there = |one: &str| ids().find(|id| *id == one);
    let first = measured().find_map(|one| is_there(one).or_else(|| newest(one, false)));
    let first = first.or_else(|| newest(measured().last()?, true));
    let first = first.or_else(|| is_there(usual));
    first.or_else(|| ids().next()).unwrap_or_default()
}

/// `gpt-6.1-luna`: a Luna, and how new it is.
fn kind(id: &str) -> Option<(&str, Vec<u32>)> {
    let (number, kind) = id.strip_prefix("gpt-")?.split_once('-')?;
    let number: Result<_, _> = number.split('.').map(str::parse).collect();
    Some((kind, number.ok()?))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    const ALL: &[&str] = &["low", "medium", "high", "xhigh", "max", "ultra", "persistent"];

    /// As Codex 0.180 writes one.
    fn model(id: &str, efforts: &[&str]) -> Value {
        let efforts: Vec<_> = efforts
            .iter()
            .map(|effort| json!({"reasoningEffort": effort, "description": "…"}))
            .collect();
        json!({
            "id": id,
            "model": id,
            "displayName": id,
            "hidden": false,
            "supportedReasoningEfforts": efforts,
            "defaultReasoningEffort": "medium",
            "inputModalities": ["text", "image"],
            "isDefault": false,
        })
    }

    /// The first of them is Codex's own choice.
    fn list(ids: &[&str]) -> Value {
        let mut models: Vec<_> = ids.iter().map(|id| model(id, ALL)).collect();
        if let Some(first) = models.first_mut() {
            first["isDefault"] = true.into();
        }
        json!({"data": models, "nextCursor": null})
    }

    fn models(list: &Value) -> Models {
        Models::read(
            list,
            &json!({"config": {"model": "gpt-6.3-astra", "model_provider": null}}),
        )
    }

    /// Who does, by its id.
    fn thinks(models: &Models, model: &str, chosen: &Chosen) -> String {
        models.mind(model, "low", chosen).model
    }

    fn all(models: &Models) -> Vec<Choice> {
        models.left(|_| false)
    }

    #[test]
    fn whoever_chose_none_gets_the_one_that_dardo_was_measured_with() {
        // What a plan had on 31 December 2026 with the Codex of the ChatGPT app, what the
        // free one has, one with a Codex of September, and what they may have in a year.
        let today = [
            "gpt-6.3-astra",
            "gpt-6.2-sol",
            "gpt-6.1-terra",
            "gpt-6-luna",
            "gpt-5.6-luna",
        ];
        let old = ["gpt-6-astra", "gpt-5.6-terra", "gpt-5.6-luna"];
        let next_year = ["gpt-7.10-nova", "gpt-7.2-terra", "gpt-7.10-terra", "gpt-7.9-terra"];
        let without = ["gpt-8-nova", "gpt-8-nova-mini"];
        for (list_of, first) in [
            (&today[..], "gpt-6.1-terra"),
            (&["gpt-6-luna"], "gpt-6-luna"),
            (&old, "gpt-5.6-luna"),
            (&next_year, "gpt-7.10-terra"),
            (&["gpt-6-luna", "gpt-6.2-terra"], "gpt-6.2-terra"),
            (&["gpt-7.2-luna", "gpt-7.10-luna", "gpt-7.9-luna"], "gpt-7.10-luna"),
            (&without, "gpt-8-nova"),
            (&["o9", "gpt-luna", "gpt-new-luna"], "o9"),
            (&[], ""),
        ] {
            let models = models(&list(list_of));
            assert_eq!(thinks(&models, "", &Chosen::default()), first, "{list_of:?}");
        }
    }

    #[test]
    fn nobody_thinks_who_is_hidden_or_does_not_see() {
        let mut said = list(&["gpt-8-nova", "gpt-6-luna", "gpt-6.1-luna", "gpt-8-sol", "gpt-6-sol"]);
        said["data"][0]["inputModalities"] = json!(["text"]);
        said["data"][1]["hidden"] = true.into();
        said["data"][2]["inputModalities"] = json!([]);
        let ids = all(&models(&said)).into_iter().map(|choice| choice.id);
        assert_eq!(ids.collect::<Vec<_>>(), ["gpt-8-sol", "gpt-6-sol"]);
        // A Codex that does not say what they take.
        said["data"][0].as_object_mut().unwrap().remove("inputModalities");
        assert_eq!(thinks(&models(&said), "", &Chosen::default()), "gpt-8-nova");
    }

    #[test]
    fn there_is_a_name_for_each_and_how_much_it_can_think() {
        let mut said = list(&["gpt-6.3-astra", "gpt-6-luna", "gpt-5.4-mini", "o9"]);
        said["data"][0]["displayName"] = "GPT-6.3-Astra".into();
        said["data"][2] = model("gpt-5.4-mini", &["medium", "high"]);
        said["data"][3] = model("o9", &[]);
        let choices = all(&models(&said));
        let told = |one: &Choice| (one.name.clone(), one.efforts.len(), one.effort.clone());
        let told: Vec<_> = choices.iter().map(told).collect();
        let expected = [
            ("GPT-6 Luna", 5, Some("low")),
            ("GPT-6.3 Astra", 5, Some("low")),
            ("GPT-5.4 Mini", 2, Some("medium")),
            ("o9", 0, None),
        ];
        let expected = expected.map(|(name, n, effort)| (name.into(), n, effort.map(String::from)));
        assert_eq!(told, expected, "the others stand as Codex has them");
        assert_eq!(choices[0].efforts, ALL[..5]);
    }

    #[test]
    fn one_is_asked_to_think_only_as_it_can() {
        let mut said = list(&["gpt-6-luna", "gpt-6-sol"]);
        said["data"][1] = model("gpt-6-sol", &["medium", "high"]);
        let (models, chosen) = (models(&said), Chosen::default());
        for (model, wanted, asked) in [
            ("", "high", "high"),
            ("", "a lot", "low"),
            ("gpt-6-sol", "high", "high"),
            ("gpt-6-sol", "low", "medium"),
            // It is in no list, and they named it.
            ("gpt-5.3-codex-spark", "ultra", "ultra"),
            // They chose none.
            ("", "", "low"),
            ("gpt-6-sol", "", "medium"),
            ("gpt-5.3-codex-spark", "", "low"),
        ] {
            let mind = models.mind(model, wanted, &chosen);
            assert_eq!(mind.effort, asked, "{model} {wanted}");
            assert!(model.is_empty() || mind.model == model);
        }
        let silent = Models::default().mind("", "", &chosen);
        assert_eq!((&*silent.model, &*silent.effort), ("", "low"), "it names none");
    }

    #[test]
    fn another_one_thinks_once_one_was_refused() {
        let chosen = Chosen::default();
        let today = ["gpt-6.3-astra", "gpt-6.1-terra", "gpt-6-luna", "gpt-5.6-luna"];
        let models = models(&list(&today));
        for (refused, instead) in [
            ("gpt-5.6-sol", "gpt-6.1-terra"),
            ("gpt-6.1-terra", "gpt-6-luna"),
            ("gpt-6-luna", "gpt-5.6-luna"),
            ("gpt-5.6-luna", "gpt-6.3-astra"),
        ] {
            assert_eq!(thinks(&models, refused, &chosen), refused);
            assert!(models.refuse(refused, &chosen));
            assert_eq!(chosen.instead_of("chatgpt", refused).unwrap().id, instead);
            for model in [refused, ""] {
                assert_eq!(thinks(&models, model, &chosen), instead, "{refused} {model}");
            }
        }
        assert!(!models.refuse("gpt-6.3-astra", &chosen), "nobody is left");
        assert_eq!(thinks(&models, "", &chosen), "gpt-6.3-astra", "whose no they hear");
    }

    /// Their company runs its own, and wrote so into Codex's settings.
    #[test]
    fn whoever_set_somebody_else_up_in_codex_keeps_them() {
        let (said, chosen) = (list(&["gpt-6.3-astra", "gpt-6-luna"]), Chosen::default());
        let of = |theirs: Value| {
            let theirs = json!({"config": {"model": theirs, "model_provider": "ours"}});
            Models::read(&said, &theirs)
        };
        for (theirs, first, choices) in [
            (json!("our-model"), "our-model", 3),
            (json!("gpt-6-luna"), "gpt-6-luna", 2),
            (json!(null), "gpt-6.3-astra", 2),
        ] {
            let models = of(theirs);
            assert_eq!(thinks(&models, "", &chosen), first);
            assert_eq!(all(&models).len(), choices, "{first}");
        }
        // One that they chose here is not there, and neither is any other of OpenAI's.
        let models = of(json!("our-model"));
        assert!(models.refuse("gpt-6-luna", &chosen) && !models.refuse("our-model", &chosen));
        assert_eq!(thinks(&models, "gpt-6-luna", &chosen), "our-model");
    }
}
