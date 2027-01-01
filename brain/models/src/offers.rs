//! The models that somebody offers, as their own list says: a service, or a server
//! that the user runs. Nobody is charged for it, and it says whether a key is good.

use std::time::Duration;

use dardo_http::{Http, HttpError, Problem, json_body};
use dardo_kernel::Config;
use dardo_kernel::config::{Env, is_loopback_url};
use dardo_providers::{At, Found, NoList, Offered, Provider, Speaks, bare_model, find};
use serde_json::Value;
use tokio::time::Instant;

use crate::anthropic;
use crate::endpoint::{key_header, without_server};
use crate::meant::Meant;
pub use crate::ollama::opens_at;
use crate::program::Programs;

/// One on this computer answers at once, unless it is loading a model or reads which it has:
/// Ollama took more than two seconds for that on a Windows that had just got one.
const HERE: Duration = Duration::from_secs(5);
const ELSEWHERE: Duration = Duration::from_secs(10);

/// Each stands in the name of a model that hears, speaks, draws, sorts or only does one
/// thing, and with which nobody can talk in writing. Whole words: "Inkling" is no Kling.
const WRITES_NOTHING: &[&str] = &[
    "3d",
    "antigravity",
    "asr",
    "audio",
    "babbage",
    "banana",
    "bge",
    "clef",
    "computer use",
    "dall",
    "davinci",
    "decision",
    "diffusion",
    "embed",
    "embedding",
    "embeddings",
    "flux",
    "gemini omni",
    "i2v",
    "image",
    "jev",
    "kling",
    "live",
    "livetranslate",
    "lyria",
    "moderation",
    "mt",
    "mt2",
    "music",
    "ocr",
    "r2v",
    "realtime",
    "rerank",
    "reranker",
    "safeguard",
    "sam",
    "seedance",
    "seedream",
    "sora",
    "speech",
    "stt",
    "t2v",
    "transcribe",
    "tts",
    "veo",
    "video",
    "voice",
    "wan",
    "whisper",
];

/// Whether Ollama is on this computer as a command, as Homebrew brings it.
pub fn has_ollama(env: &Env) -> bool {
    Programs::new(env).find("ollama", None).is_some()
}

/// Everybody's words for how much a model thinks, the least first.
const BY_DEPTH: [&str; 7] = ["none", "minimal", "low", "medium", "high", "xhigh", "max"];

pub async fn look_at_ollama(config: &Config, http: &Http) -> Found {
    look(find("ollama").expect("it is in the table"), config, http).await
}

/// With the key that the settings have, if there is one: some lists are for
/// everybody.
pub async fn look(provider: &Provider, config: &Config, http: &Http) -> Found {
    let access = config.access(provider);
    let key = access
        .as_ref()
        .ok()
        .and_then(|access| access.key.clone().ok().flatten());
    look_with(key, provider, config, http).await
}

/// With this key, whichever the settings have.
pub async fn look_with(key: Option<&str>, provider: &Provider, config: &Config, http: &Http) -> Found {
    match config.address_of(provider) {
        Ok(address) => {
            let models = match list(provider, &address, key, http).await {
                // CompactifAI shows an empty one to whoever has no key.
                Ok(none) if none.is_empty() && key.is_none() && provider.needs_key() => Err(NoList::Key {
                    was_sent: false,
                    said: "an empty list".into(),
                }),
                said => said,
            };
            Found { address, models }
        }
        Err(why) => Found {
            address: String::new(),
            models: Err(NoList::Address(why)),
        },
    }
}

/// A list that says more is asked for first, where the table has one. The usual one follows
/// only if that alone does not tell whether one can talk there, and in the time that is
/// left: nobody waits longer for two than for one.
async fn list(provider: &Provider, address: &str, key: Option<&str>, http: &Http) -> Result<Vec<Offered>, NoList> {
    let limit = if is_loopback_url(address) { HERE } else { ELSEWHERE };
    let until = Instant::now() + limit;
    let ask = async |url: String| {
        let body = answer(provider, &url, key, until - Instant::now(), http).await?;
        listed(provider, address, &body)
    };
    // These two give a page of some, unless they are asked for more.
    let all = match provider.speaks {
        Speaks::Messages => "?limit=1000",
        Speaks::Gemini | Speaks::GeminiComputer => "?pageSize=1000",
        _ => "",
    };
    let usual = format!("{address}/models{all}");
    let Some(path) = provider.list else {
        return ask(usual).await;
    };
    let root = address.strip_suffix("/v1");
    let better = ask(format!("{}{path}", root.unwrap_or(address))).await;
    // Azure: the usual one has all that is for sale there, and not what the user has.
    if matches!(provider.at, At::Theirs(_)) {
        return better;
    }
    // Whoever speaks Chat Completions is asked everything where the usual list is, and the
    // better one may be somewhere else.
    let talks_there = matches!(provider.speaks, Speaks::Chat(_));
    match better {
        // Somebody is there, and may be older than that list.
        Err(NoList::Status(_) | NoList::Other) => ask(usual).await,
        // Something in between may let only what is below `/v1` through.
        Err(NoList::Key { .. }) if talks_there => ask(usual).await,
        // It was found by an address that lacks its `/v1`, and nobody would talk there.
        Ok(_) if talks_there && root.is_none() => ask(usual).await.and(better),
        said => said,
    }
}

/// What is there. `Null`: a page that is no JSON.
async fn answer(
    provider: &Provider,
    url: &str,
    key: Option<&str>,
    limit: Duration,
    http: &Http,
) -> Result<Value, NoList> {
    let mut request = http.get(url).timeout(limit);
    if let Some(key) = key {
        let (name, value) = key_header(provider, key);
        request = request.header(name, value);
    }
    if provider.speaks == Speaks::Messages {
        let (name, value) = anthropic::VERSION;
        request = request.header(name, value);
    }
    let answer = http.send(request).await;
    let is_here = provider.is_their_own() && is_loopback_url(url);
    let answer = answer.map_err(|why| instead(&why, is_here, key.is_some()))?;
    Ok(json_body(answer).await.unwrap_or_default())
}

/// `is_here`: a server of the user's was asked for, on this computer.
fn instead(why: &HttpError, is_here: bool, was_sent: bool) -> NoList {
    let said = why.to_string();
    let is_the_key = |code| Meant::of(Some(code), without_server(&said)) == Some(Meant::Key);
    match (why.code(), why.problem) {
        // On a Mac the system itself listens at port 5000, for AirPlay, and refuses everything
        // without a word. A server of models that wants a key says so.
        (Some(403), _) if why.says_nothing() && is_here => NoList::Nobody,
        (Some(code), _) if is_the_key(code) => NoList::Key { was_sent, said },
        (Some(code), _) => NoList::Status(code),
        (None, Problem::Unusable) => NoList::Other,
        (None, _) => NoList::Nobody,
    }
}

/// Most have it as OpenAI does, Google calls it `models`, and with some it is all
/// there is.
fn listed(provider: &Provider, address: &str, body: &Value) -> Result<Vec<Offered>, NoList> {
    let list = match body {
        Value::Array(_) => Some(body),
        _ => body.get("data").or_else(|| body.get("models")),
    };
    let models = match list {
        Some(Value::Array(models)) => &models[..],
        // Ollama without a model.
        Some(Value::Null) => &[],
        _ => return Err(NoList::Other),
    };
    let owners: Vec<_> = models.iter().map(|model| model["owned_by"].as_str()).collect();
    if !provider.answers_at(address, &owners) {
        return Err(NoList::Nobody);
    }
    // An older llama.cpp has both, of the same models, and only `models` says what they can.
    let beside = body.get("data").and(body["models"].as_array());
    let twin = |model| beside?.iter().find(|other| id_of(other) == id_of(model));
    let words = Words::of(provider, address, models);
    let offered = |model| offered(provider, &words, model, twin(model));
    let is_here = |model: &&Value| !is_elsewhere(provider, model) && !is_none(provider, model);
    let stay_here = models.iter().filter(is_here);
    let stay_here = stay_here.filter(|model| is_within_reach(provider, model));
    let (loaded, others): (Vec<_>, Vec<_>) = stay_here.partition(|model| !loaded_as(model).is_empty());
    // What is loaded answers at once.
    Ok(loaded.into_iter().chain(others).flat_map(offered).collect())
}

/// The names of what runs of a model. Whoever loads one in LM Studio can call it as they like,
/// and it answers to that name: asked for by its own, it would be loaded once more.
fn loaded_as(model: &Value) -> Vec<&str> {
    let instances = model["loaded_instances"].as_array().into_iter().flatten();
    instances.filter_map(|instance| instance["id"].as_str()).collect()
}

/// Jan lists the models of services, too, that the user connected there. What goes to one of
/// them leaves the computer, and Dardo says of Jan that nothing does. Whoever wants such a
/// service has a row for it.
fn is_elsewhere(provider: &Provider, model: &Value) -> bool {
    provider.id == "jan" && model["owned_by"] == "remote"
}

/// KoboldCpp without a model lists one of this name, and Jan one of its own, which only
/// sorts what people attach.
fn is_none(provider: &Provider, model: &Value) -> bool {
    let name = model["id"].as_str().unwrap_or_default();
    matches!(
        (provider.id, name),
        ("koboldcpp", "inactive") | ("jan", "sentence-transformer-mini")
    )
}

/// mlx-serve says of whatever it has not loaded yet that it only reads.
fn is_unsure(provider: &Provider, model: &Value) -> bool {
    provider.id == "mlx-serve" && model["loaded"] == false
}

/// Whether anybody answers for it to a question of Dardo's. OpenCode says of each model by which
/// of six ways it is asked, and what is free there is for its own program. NanoGPT lists those,
/// too, that nobody runs for now, ByteDance and Tencent those that they took back or soon will.
fn is_within_reach(provider: &Provider, model: &Value) -> bool {
    let is_for_anybody = || {
        let is_asked_so = model["api"]["chat-completions"].is_object();
        is_asked_so && model["cost"]["text"]["input"]["price"] != 0
    };
    let back = ["Shutdown", "Retiring", "discontinued", "offline", "pre-offline"];
    let is_taken_back = model["status"].as_str().is_some_and(|it| back.contains(&it));
    let runs = model["available"] != false && !is_taken_back;
    runs && (provider.id != "opencode" || is_for_anybody())
}

/// `twin`: what a second list says of it. Nothing: it has no name, or nobody can talk with it.
/// It is there once for each time that it runs.
fn offered(provider: &Provider, words: &Words, model: &Value, twin: Option<&Value>) -> Vec<Offered> {
    let said: Vec<_> = [model].into_iter().chain(twin).collect();
    if !said.iter().all(|model| talks(provider, words, model)) {
        return vec![];
    }
    // What one of them says counts, and a yes before a no.
    let sees = |model: &&Value| sees(model).or_else(|| its_words_tell(words, model));
    let sees = said.iter().filter_map(sees).max();
    let sees = sees.filter(|sees| *sees || !is_unsure(provider, model));
    let names = match loaded_as(model) {
        names if names.is_empty() => id_of(model).into_iter().collect(),
        names => names,
    };
    // The least first, as a menu has them.
    let rank = |effort: &String| BY_DEPTH.iter().position(|one| one == effort).unwrap_or(BY_DEPTH.len());
    let mut efforts: Vec<_> = said.iter().flat_map(|model| efforts(model)).collect();
    efforts.sort_by_key(rank);
    efforts.dedup();
    let offered = names.into_iter().map(|id| Offered {
        id: id.into(),
        sees,
        efforts: efforts.clone(),
    });
    offered.collect()
}

/// As OpenRouter says it of a model, and whoever writes a list as they do. LM Studio has names of its own for it,
/// and Ollama says only that a model can think.
fn efforts(model: &Value) -> Vec<String> {
    let can = &model["capabilities"];
    if can
        .as_array()
        .is_some_and(|can| can.iter().any(|one| one == "thinking"))
    {
        return ["none", "low", "medium", "high"].map(String::from).into();
    }
    let said = [
        &model["reasoning"]["supported_efforts"],
        &can["reasoning"]["allowed_options"],
    ];
    let said = said
        .into_iter()
        .filter_map(Value::as_array)
        .flatten()
        .filter_map(Value::as_str);
    let in_our_words = |effort| match effort {
        "off" => "none",
        "on" => "high",
        effort => effort,
    };
    said.map(in_our_words).map(String::from).collect()
}

fn id_of(model: &Value) -> Option<&str> {
    // The last one is Merge's.
    let names = [&model["id"], &model["name"], &model["key"], &model["model"]];
    names.into_iter().find_map(Value::as_str).map(bare_model)
}

/// Which words of a list also say what a model is not and cannot do: all those of a server of
/// the user's. A service on the web has others for that, and `openai-compatible` may be either.
/// Of one that is not on this computer they count if another model says in the same ones that
/// it sees.
struct Words<'a> {
    are_known: bool,
    of_those_that_see: Vec<&'a Value>,
    /// Featherless names only what each can, among it `image_input`.
    have_features: bool,
    /// One of its models has the type `chat`.
    have_chats: bool,
    /// Tencent says how much a model reads that answers in writing, and nothing of the others.
    have_lengths: bool,
}

impl<'a> Words<'a> {
    fn of(provider: &Provider, address: &str, models: &'a [Value]) -> Words<'a> {
        let may_be_anybody = provider.id == "openai-compatible" && !is_loopback_url(address);
        let see = models.iter().filter(|model| may_be_anybody && says_that_it_sees(model));
        Words {
            are_known: (provider.is_their_own() || is_ollama(provider)) && !may_be_anybody,
            of_those_that_see: see.collect(),
            have_features: models.iter().any(|model| model["features"]["image_input"] == true),
            have_chats: models.iter().any(|model| model["type"] == "chat"),
            have_lengths: provider.id == "tencent" && models.iter().any(has_length),
        }
    }

    /// A type: `vlm`, `llm` or something else.
    fn say_what_it_is(&self) -> bool {
        let has_one = |model: &&Value| is_a(model, "vlm") || is_a(model, "llm");
        self.are_known || self.of_those_that_see.iter().any(has_one)
    }

    /// A word for each thing. Lists that share none of them are not of the same kind.
    fn say_all_that_it_can(&self, can: &[Value]) -> bool {
        let is_alike = |model: &&Value| list_of(model).is_some_and(|other| other.iter().any(|word| can.contains(word)));
        self.are_known || self.of_those_that_see.iter().any(is_alike)
    }
}

/// On this computer, or in their cloud, which has the list of the program.
fn is_ollama(provider: &Provider) -> bool {
    matches!(provider.id, "ollama" | "ollama-cloud")
}

fn has_length(model: &Value) -> bool {
    model["context_length"].is_number()
}

/// Whether one can hold a conversation with it. A server of the user's may list others, too,
/// which embed, judge or hear.
fn talks(provider: &Provider, words: &Words, model: &Value) -> bool {
    let embeds = is_a(model, "embedding") || is_a(model, "embeddings");
    // Tinfoil and OpenCode have a type for what hears, judges or draws, too.
    let is_no_chat = words.have_chats && model["type"].is_string() && !is_a(model, "chat");
    let reads_nothing = words.have_lengths && !has_length(model);
    if embeds || is_no_chat || reads_nothing || !writes(provider, model) {
        return false;
    }
    let writes_nothing = is_a(model, "decision");
    // oMLX and Xinference have a type for each, and these two write.
    let is_else = model["model_type"].is_string() && !is_a(model, "vlm") && !is_a(model, "llm");
    match model["capabilities"].as_array() {
        // The others have another word for it, such as `chat`.
        Some(can) if is_ollama(provider) => can.iter().any(|word| word == "completion"),
        _ => !words.say_what_it_is() || !writes_nothing && !is_else,
    }
}

/// Whether text comes out of it. Where a service does not say what does, its name tells:
/// `text-embedding-3-small`. A model on a computer of theirs may have any name.
fn writes(provider: &Provider, model: &Value) -> bool {
    if let Some(kinds) = kinds(model, "output") {
        return kinds.contains(&"text");
    }
    // AI/ML API has a row for each way to ask the same model, as `openai/chat-completions`.
    if let Some((_, way)) = model["type"].as_str().and_then(|it| it.split_once('/')) {
        return way == "chat-completions";
    }
    // Mistral's list has those that read documents and voices, too.
    if model["capabilities"]["completion_chat"] == false {
        return false;
    }
    // Google says how each can be asked. A voice and a painter can be asked so, too.
    let ways = model["supportedGenerationMethods"].as_array();
    if ways.is_some_and(|ways| !ways.iter().any(|way| way == "generateContent")) {
        return false;
    }
    if !matches!(provider.at, At::Web(_) | At::Theirs(_) | At::With(_)) {
        return true;
    }
    // At Azure the user names it, and `model` says what it is.
    let is = model["model"].as_str().unwrap_or_default();
    let name = format!(" {} {is} ", id_of(model).unwrap_or_default()).to_lowercase();
    let words = name.replace(|c: char| !c.is_alphanumeric(), " ");
    !WRITES_NOTHING.iter().any(|kind| words.contains(&format!(" {kind} ")))
}

/// By a word for each thing that it can, or for what it is. A yes counts before a no: a `vlm`
/// of LM Studio may have a list that only says that it uses tools.
fn its_words_tell(words: &Words, model: &Value) -> Option<bool> {
    if says_that_it_sees(model) {
        return Some(true);
    }
    let lacks_the_word = list_of(model).is_some_and(|can| words.say_all_that_it_can(can));
    let only_reads = is_a(model, "llm") && words.say_what_it_is();
    let lacks_the_feature = words.have_features && model["features"].is_object();
    (lacks_the_word || lacks_the_feature || only_reads).then_some(false)
}

fn says_that_it_sees(model: &Value) -> bool {
    // `image` is none of them: such a model of Ollama makes pictures.
    let is_to_see = |word: &Value| word == "vision" || word == "multimodal";
    is_a(model, "vlm") || list_of(model).is_some_and(|can| can.iter().any(is_to_see))
}

/// What it can, in a word for each.
fn list_of(model: &Value) -> Option<&Vec<Value>> {
    let lists = [&model["capabilities"], &model["labels"], &model["model_ability"]];
    lists.into_iter().find_map(Value::as_array)
}

/// Xinference writes it in capitals.
fn is_a(model: &Value, kind: &str) -> bool {
    let kinds = [&model["type"], &model["model_type"]];
    let mut kinds = kinds.into_iter().filter_map(Value::as_str);
    kinds.any(|it| it.eq_ignore_ascii_case(kind))
}

/// No two of them say it in the same way, and some do not say it at all.
fn sees(model: &Value) -> Option<bool> {
    let flags = [
        &model["supports_image_input"],
        &model["model_spec"]["capabilities"]["supportsVision"],
        &model["capabilities"]["vision"],
        &model["capabilities"]["image_input"]["supported"],
        &model["supports_image_in"],
        &model["supports_image"],
        &model["supports_vision"],
        &model["vision"],
        &model["features"]["image_input"],
        &model["multimodal"],
    ];
    let flag = flags.into_iter().find_map(Value::as_bool);
    // A format of one, such as `image/png`, is one, too.
    let is_picture = |kind: &&str| kind.split('/').next() == Some("image");
    let takes_pictures = || Some(kinds(model, "input")?.iter().any(is_picture));
    // DeepInfra has a tag for each thing that a model can.
    let has_the_tag = || Some(model["metadata"]["tags"].as_array()?.iter().any(|it| it == "vision"));
    flag.or_else(takes_pictures).or_else(has_the_tag)
}

/// What goes into a model (`input`), or comes out of it (`output`), as far as the list says it.
fn kinds<'a>(model: &'a Value, way: &str) -> Option<Vec<&'a str>> {
    let name = &*format!("{way}_modalities");
    let lists = [
        &model[name],
        &model["architecture"][name],
        &model["capabilities"][name],
        &model["modalities"][way],
        // ByteDance.
        &model["modalities"][name],
    ];
    // Merge says it of each that runs the model, and hands on to one that can.
    let runners = model["vendors"].as_object().into_iter().flatten();
    let of_runners = runners.filter_map(|(_, runner)| runner["capabilities"][way].as_array());
    let said: Vec<_> = match lists.into_iter().find_map(Value::as_array) {
        Some(list) => vec![list],
        None => of_runners.collect(),
    };
    // Vultr has more to say of each, and its name in `type`.
    let word = |kind: &'a Value| kind.as_str().or_else(|| kind["type"].as_str());
    let kinds: Vec<_> = said.into_iter().flatten().filter_map(word).collect();
    (!kinds.is_empty()).then_some(kinds)
}

#[cfg(test)]
mod tests {
    use dardo_http::testing::{Answer, StubServer};
    use dardo_providers::NoAddress;

    use super::*;
    use crate::testing::env;

    const MODELS: &str = r#"{"object": "list", "data": [{"id": "m"}]}"#;
    /// As a service on the web writes it, which has words of its own for what a model is and can.
    const OF_THE_WEB: &str = r#"{"data": [
        {"id": "sees", "capabilities": ["vision"]},
        {"id": "unknown", "capabilities": ["chat"], "model_type": "chat"},
        {"id": "embeds", "type": "embedding"}]}"#;

    /// What is found where nothing else is than these answers.
    async fn found(
        vendor: &str,
        answers: impl IntoIterator<Item = Answer>,
        vars: &[(&str, &str)],
    ) -> (Found, StubServer) {
        let server = StubServer::start(answers);
        let name = format!("DARDO_{}_BASE_URL", vendor.to_uppercase().replace('-', "_"));
        let at = server.url("/v1");
        let config = Config {
            env: env(&[vars, &[(&name, &at)]].concat()),
            ..Config::default()
        };
        (look(find(vendor).unwrap(), &config, &Http::new()).await, server)
    }

    fn model(id: &str, sees: Option<bool>) -> Offered {
        Offered {
            id: id.into(),
            sees,
            ..Offered::default()
        }
    }

    fn asked(server: &StubServer) -> Vec<String> {
        server.requests().into_iter().map(|request| request.path).collect()
    }

    /// A second question goes out only to somebody who is there and gives no such list.
    /// As Ollama 0.40.26 and llmster 0.1.6 of LM Studio wrote it on 31 December 2026.
    #[tokio::test]
    async fn a_server_that_says_which_models_think_is_heard() {
        let ollama = r#"{"models": [
            {"name": "qwen3:0.6b", "capabilities": ["completion", "tools", "thinking"]},
            {"name": "qwen3-vl:4b-instruct", "capabilities": ["completion", "vision", "tools"]}]}"#;
        let lm_studio = r#"{"models": [
            {"type": "llm", "key": "qwen/qwen3-0.6b", "capabilities": {"vision": false, "trained_for_tool_use": true,
                "reasoning": {"allowed_options": ["off", "on"], "default": "on"}}},
            {"type": "llm", "key": "qwen/qwen3-vl-4b", "capabilities": {"vision": true, "trained_for_tool_use": true}}]}"#;
        for (vendor, list, efforts) in [
            ("ollama", ollama, "none low medium high"),
            ("lmstudio", lm_studio, "none high"),
        ] {
            let (found, _) = found(vendor, [Answer::ok(list)], &[]).await;
            let said = found.models.unwrap().into_iter().map(|one| one.efforts.join(" "));
            assert_eq!(said.collect::<Vec<_>>(), [efforts, ""], "{vendor}");
        }
    }

    #[tokio::test]
    async fn the_list_that_says_more_is_asked_for_first() {
        let keys = [("OLLAMA_API_KEY", "k"), ("OPENAI_COMPATIBLE_API_KEY", "k")];
        let better = r#"{"models": [{"name": "better", "capabilities": ["completion", "vision"]}]}"#;
        let refused = NoList::Key {
            was_sent: true,
            said: "HTTP 401 from 127.0.0.1: no".into(),
        };
        let usual = || Ok(vec![model("m", None)]);
        for (vendor, path) in [
            ("ollama", "/api/tags"),
            ("lmstudio", "/api/v1/models"),
            ("localai", "/v1/models/capabilities"),
            ("fastflowlm", "/v1/models?installed=true"),
        ] {
            let both = &[path, "/v1/models"][..];
            // A proxy may let only what is below `/v1` through, where one talks with these two.
            let without_the_better = match vendor {
                "ollama" => (Err(refused.clone()), &both[..1]),
                _ => (usual(), both),
            };
            for (first, models, paths) in [
                (Answer::ok(better), Ok(vec![model("better", Some(true))]), &both[..1]),
                (Answer::ok(r#"{"models": []}"#), Ok(vec![]), &both[..1]),
                (Answer::status(401, "no"), without_the_better.0, without_the_better.1),
                (Answer::status(404, "404 page not found"), usual(), both),
                (Answer::status(500, "went wrong"), usual(), both),
                (Answer::ok("<html>not a list</html>"), usual(), both),
                (Answer::ok(r#"{"error": "Unexpected endpoint"}"#), usual(), both),
            ] {
                let (found, server) = found(vendor, [first, Answer::ok(MODELS)], &keys).await;
                assert_eq!(found.models, models, "{vendor}");
                assert_eq!(asked(&server), paths, "{vendor}");
                for request in server.requests() {
                    assert_eq!(request.header("authorization"), Some("Bearer k"), "{}", request.path);
                }
            }
        }
        let (away, _) = found("ollama", None, &keys).await;
        assert_eq!(away.models, Err(NoList::Nobody));
    }

    #[tokio::test]
    async fn that_list_is_at_the_root_of_the_server() {
        for (at, path) in [
            ("/v1", "/api/tags"),
            ("", "/api/tags"),
            ("/mine/v1", "/mine/api/tags"),
            ("/v1/mine", "/v1/mine/api/tags"),
        ] {
            let server = StubServer::start([Answer::ok(MODELS)]);
            let config = Config {
                env: env(&[("DARDO_OLLAMA_BASE_URL", &server.url(at))]),
                ..Config::default()
            };
            look_at_ollama(&config, &Http::new()).await;
            assert_eq!(asked(&server), [path]);
        }
    }

    /// Each question goes below the address as it is, so there the usual list has to be, too.
    #[tokio::test]
    async fn an_address_that_lacks_its_v1_is_not_good_because_the_better_list_is_there() {
        let better = r#"{"models": [{"key": "better", "type": "llm"}]}"#;
        let unexpected = r#"{"error": "Unexpected endpoint"}"#;
        for (at, usual, models) in [
            ("", Answer::ok(unexpected), Err(NoList::Other)),
            ("", Answer::status(404, "no"), Err(NoList::Status(404))),
            ("/mine", Answer::ok(MODELS), Ok(vec![model("better", Some(false))])),
        ] {
            let server = StubServer::start([Answer::ok(better), usual]);
            let config = Config {
                env: env(&[("DARDO_LMSTUDIO_BASE_URL", &server.url(at))]),
                ..Config::default()
            };
            let found = look(find("lmstudio").unwrap(), &config, &Http::new()).await;
            assert_eq!(found.models, models);
            assert_eq!(
                asked(&server),
                ["/api/v1/models", "/models"].map(|path| format!("{at}{path}"))
            );
        }
    }

    /// Whoever takes the question is there. It has only not read yet what it has.
    #[cfg(unix)]
    #[tokio::test(start_paused = true)]
    async fn one_that_looks_for_its_models_first_is_there() {
        use futures_util::future::join;
        use tokio::time::advance;

        use crate::testing::{stand_still, until};

        let server = StubServer::start([Answer::ok(MODELS).after(Duration::from_millis(100))]);
        let config = Config {
            env: env(&[("DARDO_OLLAMA_BASE_URL", &server.url("/v1"))]),
            ..Config::default()
        };
        let (http, clock) = (Http::new(), stand_still());
        let time_passes = async {
            until("it is asked", || server.requests().len() == 1).await;
            advance(Duration::from_secs(4)).await;
        };
        let (found, ()) = join(look_at_ollama(&config, &http), time_passes).await;
        drop(clock);
        assert!(found.can_think(), "{found:?}");
    }

    /// The first one takes half of the time, and nobody answers the second one.
    #[cfg(unix)]
    #[tokio::test(start_paused = true)]
    async fn two_questions_take_no_longer_than_one() {
        use futures_util::future::join;
        use tokio::time::advance;

        use crate::testing::{stand_still, until};

        let late = Answer::ok(MODELS).after(Duration::from_secs(60));
        let server = StubServer::start([Answer::status(404, ""), late]);
        let config = Config {
            env: env(&[("DARDO_OLLAMA_BASE_URL", &server.url("/v1"))]),
            ..Config::default()
        };
        let (http, start, clock) = (Http::new(), Instant::now(), stand_still());
        let time_passes = async {
            advance(HERE / 2).await;
            until("it is asked twice", || server.requests().len() == 2).await;
            drop(clock);
        };
        let (found, ()) = join(look_at_ollama(&config, &http), time_passes).await;
        assert_eq!((found.models, start.elapsed()), (Err(NoList::Nobody), HERE));
    }

    #[tokio::test]
    async fn one_that_lists_a_model_can_think() {
        let ok = |body: &str| Some(Answer::ok(body));
        for (answer, models, can_think) in [
            (ok(MODELS), Ok(vec![model("m", None)]), true),
            (ok(r#"[{"id": "m"}]"#), Ok(vec![model("m", None)]), true),
            (ok(r#"{"data": []}"#), Ok(vec![]), false),
            (ok(r#"{"data": null}"#), Ok(vec![]), false),
            (ok("<html>not a model server</html>"), Err(NoList::Other), false),
            (ok(r#"{"object": "list"}"#), Err(NoList::Other), false),
            (
                Some(Answer::status(503, "Service Unavailable")),
                Err(NoList::Status(503)),
                false,
            ),
            // A network in between.
            (
                Some(Answer::status(403, "proxy denied")),
                Err(NoList::Status(403)),
                false,
            ),
            // AirPlay, and no server of models.
            (Some(Answer::status(403, "")), Err(NoList::Nobody), false),
            (None, Err(NoList::Nobody), false),
        ] {
            for vendor in ["vllm", "jan"] {
                let (found, server) = found(vendor, answer.clone(), &[]).await;
                assert_eq!(found.models, models);
                assert_eq!(
                    (found.address.clone(), found.can_think()),
                    (server.url("/v1"), can_think)
                );
                assert!(server.requests().iter().all(|r| r.path == "/v1/models"));
            }
        }
    }

    #[tokio::test]
    async fn an_address_that_is_not_safe_is_not_asked() {
        let config = Config {
            env: env(&[("DARDO_VLLM_BASE_URL", "http://far.example/v1")]),
            ..Config::default()
        };
        let found = look(find("vllm").unwrap(), &config, &Http::new()).await;
        assert_eq!(found.models, Err(NoList::Address(NoAddress::IsOpen)));
    }

    #[tokio::test]
    async fn a_key_goes_to_its_own_server_only() {
        let keys = [("OLLAMA_API_KEY", "k-ollama"), ("OPENAI_API_KEY", "k-openai")];
        for (vendor, sent) in [("ollama", Some("Bearer k-ollama")), ("vllm", None)] {
            let (_, server) = found(vendor, Some(Answer::ok(MODELS)), &keys).await;
            assert_eq!(server.requests()[0].header("authorization"), sent, "{vendor}");
        }
    }

    /// The usual list of Azure has all that Microsoft sells, and only what the user put there
    /// answers. No list is better than that one.
    #[tokio::test]
    async fn what_azure_sells_is_not_what_the_user_has() {
        let theirs = r#"{"data": [{"id": "ours", "model": "gpt-6-luna", "object": "deployment"}]}"#;
        for (answer, models) in [
            (Answer::ok(theirs), Ok(vec![model("ours", None)])),
            (Answer::status(404, ""), Err(NoList::Status(404))),
        ] {
            let keys = [("AZURE_OPENAI_API_KEY", "k")];
            let (found, server) = found("azure", [answer, Answer::ok(MODELS)], &keys).await;
            assert_eq!(found.models, models);
            assert_eq!(asked(&server), ["/deployments?api-version=2022-12-01"]);
        }
    }

    /// In the way of each: the header of the key, and the page of all of them.
    #[tokio::test]
    async fn a_service_is_asked_as_it_wants_to_be() {
        let keys = [("ANTHROPIC_API_KEY", "k-a"), ("GEMINI_API_KEY", "k-g")];
        let answer = |body: &str| Some(Answer::ok(body));
        let claude = r#"{"data": [{"id": "claude-x", "capabilities": {"image_input": {"supported": true}}}]}"#;
        let (claude, server) = found("anthropic", answer(claude), &keys).await;
        assert_eq!(claude.models, Ok(vec![model("claude-x", Some(true))]));
        let asked = &server.requests()[0];
        assert_eq!(asked.path, "/v1/models?limit=1000");
        assert_eq!(asked.header("x-api-key"), Some("k-a"));
        assert!(asked.header("anthropic-version").is_some());
        let gemini = r#"{"models": [{"name": "models/gemini-x"}]}"#;
        let (gemini, server) = found("gemini", answer(gemini), &keys).await;
        assert_eq!(gemini.models, Ok(vec![model("gemini-x", None)]));
        let asked = &server.requests()[0];
        assert_eq!(asked.path, "/v1/models?pageSize=1000");
        assert_eq!(asked.header("x-goog-api-key"), Some("k-g"));
        // It gives 50 a page to whoever says nothing.
        let (_, merge) = found("merge-gateway", answer(MODELS), &keys).await;
        assert_eq!(merge.requests()[0].path, "/v1/models?limit=500");
    }

    #[tokio::test]
    async fn a_key_that_they_refuse_is_told_from_everything_else() {
        for (code, said, refused) in [
            (401, r#"{"error": {"message": "Unauthorized"}}"#, true),
            (400, r#"{"error": "Incorrect API key provided"}"#, true),
            (403, r#"{"error": "Country not supported"}"#, false),
            (403, "", true),
            (404, "", false),
        ] {
            for keys in [&[("XAI_API_KEY", "k")][..], &[]] {
                let (found, _) = found("xai", Some(Answer::status(code, said)), keys).await;
                let told = match found.models {
                    Err(NoList::Key { was_sent, .. }) => Some(was_sent),
                    _ => None,
                };
                assert_eq!(told, refused.then_some(!keys.is_empty()), "{code} {said}");
            }
        }
    }

    #[test]
    fn whether_a_model_sees_is_written_in_many_ways() {
        for (said, sees) in [
            // Fireworks, Venice and DeepInfra.
            (r#"{"supports_chat": true, "supports_image_input": true}"#, Some(true)),
            (r#"{"supports_chat": true, "supports_image_input": false}"#, Some(false)),
            (
                r#"{"model_spec": {"capabilities": {"supportsVision": true}}}"#,
                Some(true),
            ),
            (
                r#"{"model_spec": {"capabilities": {"supportsVision": false}}}"#,
                Some(false),
            ),
            (r#"{"metadata": {"tags": ["chat", "vlm", "vision"]}}"#, Some(true)),
            (r#"{"metadata": {"tags": ["chat", "reasoning"]}}"#, Some(false)),
            (r#"{"metadata": null}"#, None),
            (r#"{"capabilities": {"vision": true}}"#, Some(true)),
            (r#"{"supports_image_in": false}"#, Some(false)),
            (r#"{"supports_image": true}"#, Some(true)),
            (r#"{"modalities": {"input_modalities": ["text"]}}"#, Some(false)),
            (
                r#"{"architecture": {"input_modalities": ["text", "image"]}}"#,
                Some(true),
            ),
            (r#"{"input_modalities": ["text"]}"#, Some(false)),
            (r#"{"object": "model"}"#, None),
            // Vultr has more to say of each kind, OpenCode names each format.
            (
                r#"{"input_modalities": [{"type": "text"}, {"type": "image", "formats": []}]}"#,
                Some(true),
            ),
            (r#"{"input_modalities": [{"type": "text"}]}"#, Some(false)),
            (r#"{"modalities": {"input": ["text", "image/png"]}}"#, Some(true)),
            (r#"{"modalities": {"input": ["text", "audio/wav"]}}"#, Some(false)),
            // Eden AI.
            (
                r#"{"capabilities": {"input_modalities": ["text", "image"]}}"#,
                Some(true),
            ),
            (r#"{"capabilities": {"input_modalities": ["text"]}}"#, Some(false)),
            // Featherless names only what a model can, and Tinfoil this in any case.
            (r#"{"features": {"tool_use": true, "image_input": true}}"#, Some(true)),
            (r#"{"features": {"tool_use": true}}"#, None),
            (r#"{"features": null}"#, None),
            (r#"{"features": ["tools"]}"#, None),
            (r#"{"type": "chat", "multimodal": true}"#, Some(true)),
            (r#"{"type": "chat", "multimodal": false}"#, Some(false)),
            // Merge says it of each that runs the model: one that sees is enough.
            (
                r#"{"vendors": {"a": {"capabilities": {"input": ["text"]}},
                    "b": {"capabilities": {"input": ["text", "image"]}}}}"#,
                Some(true),
            ),
            (
                r#"{"vendors": {"a": {"capabilities": {"input": ["text"]}}}}"#,
                Some(false),
            ),
            (r#"{"vendors": {}}"#, None),
            // Nothing goes into no model: this one says nothing of it.
            (r#"{"input_modalities": []}"#, None),
        ] {
            assert_eq!(super::sees(&serde_json::from_str(said).unwrap()), sees, "{said}");
        }
    }

    /// Featherless names only what each can. Where nobody has the word, nobody knows.
    #[test]
    fn a_word_that_others_have_and_one_lacks_is_a_no() {
        let list = |sees: &str| {
            let said = format!(
                r#"{{"data": [
{{"id": "first", "features": {{"tool_use": true{sees}}}}},
{{"id": "second", "features": {{"tool_use": true}}}},
{{"id": "third", "features": null}}
]}}"#
            );
            listed(find("featherless").unwrap(), "", &serde_json::from_str(&said).unwrap())
        };
        let expected = |first, second| {
            Ok(vec![
                model("first", first),
                model("second", second),
                model("third", None),
            ])
        };
        assert_eq!(list(r#", "image_input": true"#), expected(Some(true), Some(false)));
        assert_eq!(list(""), expected(None, None));
    }

    /// Whoever takes one that draws or speaks gets no line from it. A list that says nothing of it
    /// is believed as it is.
    #[test]
    fn what_writes_no_text_is_not_offered() {
        let (yes, no) = (Some(true), Some(false));
        for (id, said, expected) in [
            // It says of each how it can be asked. What is free there is for its own program.
            (
                "opencode",
                r#"{"data": [
                    {"id": "chats", "api": {"chat-completions": {}}, "cost": {"text": {"input": {"price": 0.1}}}},
                    {"id": "claude", "api": {"messages": {}}, "cost": {"text": {"input": {"price": 0.1}}}},
                    {"id": "free", "api": {"chat-completions": {}}, "cost": {"text": {"input": {"price": 0}}}}]}"#,
                &[("chats", None)][..],
            ),
            // The user named it there, and `model` says what it is.
            (
                "azure",
                r#"{"data": [
                    {"id": "ours", "model": "gpt-6-luna", "object": "deployment"},
                    {"id": "finds", "model": "text-embedding-3-small", "object": "deployment"}]}"#,
                &[("ours", None)],
            ),
            // It stands in the list while nobody runs it.
            (
                "nanogpt",
                r#"{"data": [
                    {"id": "sees", "capabilities": {"vision": true}},
                    {"id": "paused", "capabilities": {"vision": true}, "available": false}]}"#,
                &[("sees", yes)],
            ),
            (
                "vultr",
                r#"{"data": [
                    {"id": "sees", "input_modalities": [{"type": "text"}, {"type": "image"}],
                        "output_modalities": [{"type": "text", "streaming": true}]},
                    {"id": "reads", "input_modalities": [{"type": "text"}],
                        "output_modalities": [{"type": "text"}]},
                    {"id": "speaks", "input_modalities": [{"type": "text"}],
                        "output_modalities": [{"type": "speech"}]},
                    {"id": "draws", "input_modalities": [{"type": "text"}, {"type": "image"}],
                        "output_modalities": [{"type": "image"}]}
                ]}"#,
                &[("sees", yes), ("reads", no)][..],
            ),
            (
                "llmgateway",
                r#"{"data": [
                    {"id": "sees", "architecture": {"input_modalities": ["text", "image"],
                        "output_modalities": ["text"]}},
                    {"id": "draws", "architecture": {"input_modalities": ["text", "image"],
                        "output_modalities": ["image"]}},
                    {"id": "both", "architecture": {"input_modalities": ["text", "image"],
                        "output_modalities": ["text", "image"]}}
                ]}"#,
                &[("sees", yes), ("both", yes)],
            ),
            // Only its name says what a model is.
            (
                "poe",
                r#"{"data": [{"id": "ada/chats"}, {"id": "ada/speech-2.8-hd"}, {"id": "ada/voice-3"},
                    {"id": "ada/music-v2"}, {"id": "ada/stt-1"}, {"id": "ada/hy-mt2-7b"}, {"id": "ada/trellis-3d"}]}"#,
                &[("ada/chats", None)],
            ),
            // What is `offline` is gone. None of them says how much it reads, so nothing follows
            // from that.
            (
                "tencent",
                r#"{"data": [{"id": "hy4", "status": "online"}, {"id": "hy3", "status": "offline"}]}"#,
                &[("hy4", None)],
            ),
            // Without an `id`, and with what it is called.
            (
                "merge-gateway",
                r#"{"object": "list", "data": [
                    {"model": "ada/sees", "provider": "ada", "display_name": "Ada Sees",
                        "vendors": {"ada": {"capabilities": {"input": ["text", "image"],
                            "output": ["text", "tool_use"]}}}},
                    {"model": "ada/draws", "provider": "ada", "display_name": "Ada Draws",
                        "vendors": {"ada": {"capabilities": {"input": ["text"],
                            "output": ["image"]}}}}
                ], "has_more": false}"#,
                &[("ada/sees", yes)],
            ),
            // A row for each way to ask the same model, and Dardo has one of them.
            (
                "aimlapi",
                r#"{"data": [
                    {"id": "ada/chats", "type": "openai/responses/submit"},
                    {"id": "ada/chats", "type": "openai/chat-completions"},
                    {"id": "ada/chats", "type": "anthropic/messages"},
                    {"id": "ada/films", "type": "internal/video-generations/submit"}
                ]}"#,
                &[("ada/chats", None)],
            ),
            // Beside a chat, another type is none.
            (
                "tinfoil",
                r#"{"data": [
                    {"id": "sees", "type": "chat", "multimodal": true},
                    {"id": "reads", "type": "chat", "multimodal": false},
                    {"id": "uploads", "type": "document", "multimodal": true}
                ]}"#,
                &[("sees", yes), ("reads", no)],
            ),
        ] {
            let found = listed(find(id).unwrap(), "", &serde_json::from_str(said).unwrap());
            let expected = expected.iter().map(|(id, sees)| model(id, *sees)).collect();
            assert_eq!(found, Ok(expected), "{id}");
        }
    }

    /// As each of them writes it. What nobody can talk with is left out.
    #[test]
    fn a_server_says_in_its_own_words_which_of_its_models_see() {
        let (yes, no) = (Some(true), Some(false));
        for (id, said, expected) in [
            // Since 0.30. Whoever judges may see as well.
            (
                "ollama",
                r#"{"models": [
                    {"name": "qwen3-vl:4b", "model": "qwen3-vl:4b", "capabilities": ["completion", "tools", "vision"]},
                    {"name": "draws", "capabilities": ["completion", "image"]},
                    {"name": "judges", "capabilities": ["vision"]},
                    {"name": "embeds", "capabilities": ["embedding"]},
                    {"name": "unread"}]}"#,
                &[("qwen3-vl:4b", yes), ("draws", no), ("unread", None)][..],
            ),
            // Since 0.4, and before.
            (
                "lmstudio",
                r#"{"models": [
                    {"type": "llm", "key": "qwen/qwen3-vl-4b", "capabilities": {"vision": true}},
                    {"type": "llm", "key": "reads", "capabilities": {"vision": false}},
                    {"type": "embedding", "key": "text-embedding-x"}]}"#,
                &[("qwen/qwen3-vl-4b", yes), ("reads", no)],
            ),
            // What runs, by the names that it runs under, and then what does not.
            (
                "lmstudio",
                r#"{"models": [
                    {"type": "llm", "key": "waits", "loaded_instances": [], "capabilities": {"vision": true}},
                    {"type": "llm", "key": "qwen/qwen3-vl-4b", "loaded_instances": [{"id": "my-vl"}],
                        "capabilities": {"vision": true}},
                    {"type": "llm", "key": "twice", "loaded_instances": [{"id": "twice"}, {"id": "twice:2"}],
                        "capabilities": {"vision": false}},
                    {"type": "decision", "key": "judges", "loaded_instances": [{"id": "judges"}]}]}"#,
                &[("my-vl", yes), ("twice", no), ("twice:2", no), ("waits", yes)],
            ),
            (
                "lmstudio",
                r#"{"data": [
                    {"id": "sees", "type": "vlm", "capabilities": ["tool_use"]},
                    {"id": "reads", "type": "llm"},
                    {"id": "embeds", "type": "embeddings"}]}"#,
                &[("sees", yes), ("reads", no)],
            ),
            (
                "localai",
                r#"{"data": [
                    {"id": "sees", "capabilities": ["chat", "vision"]},
                    {"id": "reads", "capabilities": ["chat"]},
                    {"id": "unknown"}]}"#,
                &[("sees", yes), ("reads", no), ("unknown", None)],
            ),
            (
                "llama-cpp",
                r#"{"models": [{"model": "m", "name": "m", "capabilities": ["completion", "multimodal"]}],
                    "data": [{"id": "m", "owned_by": "llamacpp"}]}"#,
                &[("m", yes)],
            ),
            (
                "lemonade",
                r#"{"data": [
                    {"id": "sees", "labels": ["vision", "reasoning"]},
                    {"id": "reads", "labels": ["reasoning"]}]}"#,
                &[("sees", yes), ("reads", no)],
            ),
            // oMLX, and Xinference.
            (
                "openai-compatible",
                r#"{"data": [
                    {"id": "sees", "model_type": "vlm"},
                    {"id": "reads", "model_type": "llm"},
                    {"id": "judges", "model_type": "reranker"}]}"#,
                &[("sees", yes), ("reads", no)],
            ),
            (
                "openai-compatible",
                r#"{"data": [
                    {"id": "sees", "model_type": "LLM", "model_ability": ["chat", "vision"]},
                    {"id": "reads", "model_type": "LLM", "model_ability": ["chat"]},
                    {"id": "hears", "model_type": "audio"}]}"#,
                &[("sees", yes), ("reads", no)],
            ),
            // What goes to the second one leaves the computer.
            (
                "jan",
                r#"{"data": [
                    {"id": "stays", "owned_by": "llama.cpp"},
                    {"id": "gpt-6-luna", "owned_by": "remote"}]}"#,
                &[("stays", None)],
            ),
            // Of its own, for what people attach.
            (
                "jan",
                r#"{"data": [{"id": "theirs", "owned_by": "llama.cpp"},
                    {"id": "sentence-transformer-mini", "owned_by": "llama.cpp"}]}"#,
                &[("theirs", None)],
            ),
            // It knows only of what it has loaded whether that sees.
            (
                "mlx-serve",
                r#"{"data": [{"id": "sees", "loaded": true, "input_modalities": ["text", "image"]},
                    {"id": "reads", "loaded": true, "input_modalities": ["text"]},
                    {"id": "waits", "loaded": false, "input_modalities": ["text"]},
                    {"id": "waits and sees", "loaded": false, "input_modalities": ["text", "image"]}]}"#,
                &[("sees", yes), ("reads", no), ("waits", None), ("waits and sees", yes)],
            ),
            // Without a model.
            (
                "koboldcpp",
                r#"{"object": "list", "data": [{"id": "inactive", "owned_by": "koboldcpp", "root": "koboldcpp"}]}"#,
                &[],
            ),
            // On the web such a list says other things.
            ("groq", OF_THE_WEB, &[("sees", yes), ("unknown", None)]),
            // Nobody says there what comes out of them.
            (
                "openai",
                r#"{"data": [
                    {"id": "gpt-6-luna"},
                    {"id": "gpt-image-2.6-flare"},
                    {"id": "text-embedding-3-small"}]}"#,
                &[("gpt-6-luna", None)],
            ),
            (
                "vultr",
                r#"{"data": [
                    {"id": "sees", "input_modalities": [{"type": "image"}], "output_modalities": [{"type": "text"}]},
                    {"id": "sings", "input_modalities": [{"type": "text"}], "output_modalities": [{"type": "audio"}]}]}"#,
                &[("sees", yes)],
            ),
        ] {
            let found = listed(find(id).unwrap(), "", &serde_json::from_str(said).unwrap());
            let expected = expected.iter().map(|(id, sees)| model(id, *sees)).collect();
            assert_eq!(found, Ok(expected), "{said}");
        }
    }

    /// A server on their desk, or a service that Dardo does not know.
    #[test]
    fn whoever_may_be_anybody_means_seeing_where_another_model_says_it_in_the_same_words() {
        let (yes, no) = (Some(true), Some(false));
        let (web, here) = ("https://ai.example/v1", "http://localhost:8000/v1");
        let words = r#"{"data": [
            {"id": "sees", "capabilities": ["chat", "vision"], "model_type": "chat"},
            {"id": "reads", "capabilities": ["chat", "tools"], "model_type": "chat"},
            {"id": "unknown", "capabilities": ["code"], "model_type": "code"}]}"#;
        let types = r#"{"data": [
            {"id": "sees", "model_type": "vlm"},
            {"id": "reads", "model_type": "llm"},
            {"id": "unknown", "capabilities": ["chat"]},
            {"id": "judges", "model_type": "reranker"}]}"#;
        let nobody_sees = r#"{"data": [{"id": "a", "type": "llm"}, {"id": "b", "model_type": "chat"}]}"#;
        for (address, said, expected) in [
            (web, OF_THE_WEB, &[("sees", yes), ("unknown", None)][..]),
            (here, OF_THE_WEB, &[("sees", yes)]),
            (web, words, &[("sees", yes), ("reads", no), ("unknown", None)]),
            (here, words, &[]),
            (web, types, &[("sees", yes), ("reads", no), ("unknown", None)]),
            (here, types, &[("sees", yes), ("reads", no), ("unknown", no)]),
            (web, nobody_sees, &[("a", None), ("b", None)]),
            (here, nobody_sees, &[("a", no)]),
        ] {
            let anybody = find("openai-compatible").unwrap();
            let found = listed(anybody, address, &serde_json::from_str(said).unwrap());
            let expected = expected.iter().map(|(id, sees)| model(id, *sees)).collect();
            assert_eq!(found, Ok(expected), "{address} {said}");
        }
    }

    /// vLLM is asked, and somebody else listens where it does by itself.
    #[test]
    fn a_server_without_its_own_sign_is_nobody() {
        let vllm = find("vllm").unwrap();
        for said in [
            r#"{"data": [{"id": "m", "owned_by": "llamacpp"}]}"#,
            r#"{"data": [{"id": "m"}]}"#,
        ] {
            let found = |address| listed(vllm, address, &serde_json::from_str(said).unwrap());
            assert_eq!(found(vllm.address().unwrap()), Err(NoList::Nobody), "{said}");
            // Here the user says that it is.
            assert_eq!(found("http://localhost:9999/v1"), Ok(vec![model("m", None)]), "{said}");
        }
    }

    #[cfg(unix)]
    #[test]
    fn ollama_may_be_there_as_a_command() {
        let home = tempfile::tempdir().unwrap();
        crate::testing::script(&home.path().join(".local/bin"), "ollama", "exit 1");
        assert!(has_ollama(&env(&[
            ("HOME", home.path().to_str().unwrap()),
            ("PATH", "")
        ])));
    }
}
