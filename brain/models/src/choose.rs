//! Whom the user wants to think from now on: what they wrote or picked, and the settings
//! that it takes.

use std::path::Path;

use dardo_http::Http;
use dardo_kernel::Config;
use dardo_kernel::config::{
    ConfigError, Setting, UNCHOSEN, has_its_own_talker, is_in, split_spec, typed_address, word_in, write_settings,
};
use dardo_kernel::egress::{gets_words, is_of_the_same, is_the_same_model};
use dardo_kernel::redact::looks_like_a_key;
use dardo_providers::{Found, Kept, NoList, Provider, Trouble, find};

use crate::make::{make, that_is_a_key};
use crate::offers::look;

#[derive(Debug, PartialEq, Eq)]
pub struct Chosen {
    /// `vendor:model`, by the names of the table.
    pub spec: String,
    /// If they gave one: the name of it in the settings, and where that is.
    pub address: Option<(&'static str, String)>,
}

impl Chosen {
    /// Into a file of settings, with every other line as it was. They are Dardo from then
    /// on, so they run Live as well, if they can and the user chose nobody for that alone.
    pub fn write(&self, file: &Path) -> Result<(), ConfigError> {
        let (talks, talker) = (gets_words(&self.spec) && !has_its_own_talker(file), talker(&self.spec));
        // For when they come back to whom they leave now, and to this one from another.
        let left = word_in(file, "provider").filter(|left| !is_of_the_same(left, &self.spec));
        let both = [left.as_deref(), Some(&*self.spec)];
        let models = both
            .into_iter()
            .flatten()
            .filter_map(model_in)
            .filter(|model| says_more(file, model));
        let address = self.address.as_ref().map(|(place, value)| Setting {
            name: "base_urls",
            of: Some(place),
            value,
        });
        // Each new line goes above the ones before it.
        let live = talks.then(|| does("live_provider", &talker));
        let thinks = [does("provider", written(&self.spec))];
        let settings: Vec<_> = models.chain(live).chain(thinks).chain(address).collect();
        write_settings(file, &settings)
    }
}

/// The setting that keeps the model of a spec for the AI that has it. `None`: it names none.
fn model_in(spec: &str) -> Option<Setting<'_>> {
    let (vendor, model) = split_spec(spec);
    let of = find(&vendor).filter(|_| !model.is_empty())?;
    Some(Setting {
        name: "models",
        of: Some(of.id),
        value: named(of, spec).unwrap_or_default(),
    })
}

/// Nothing chosen needs no line, unless there is one that says something else.
fn says_more(file: &Path, setting: &Setting) -> bool {
    !setting.value.is_empty() || is_in(file, setting)
}

/// Another model of `provider`, or another effort, into a file of settings. `config`: with that. They think as
/// before, or somebody else does.
pub fn keep(kept: &Kept, provider: &Provider, config: &Config, file: &Path) -> Result<(), ConfigError> {
    let is_theirs = |spec: &str| find(&split_spec(spec).0).is_some_and(|of| of.id == provider.id);
    let of = |name, value| Setting {
        name,
        of: Some(provider.id),
        value,
    };
    let thinks = is_theirs(&config.provider);
    let talker = talker(&config.live_provider);
    let live = does("live_provider", &talker);
    // Claude Code runs Live without such a line, and whoever is there for Live alone stays.
    let talks = thinks && is_the_same_model(&config.live_provider, &config.provider);
    let live = (talks && is_in(file, &live)).then_some(live);
    let thinks = thinks.then(|| does("provider", written(&config.provider)));
    // The names that an effort had before there was one for each AI.
    let has_older = ["codex_effort", "reasoning_effort"]
        .iter()
        .any(|name| word_in(file, name).is_some());
    let effort = Some(of("efforts", &kept.effort)).filter(|effort| has_older || says_more(file, effort));
    // Another one may think in place of theirs by now, or they chose somebody in a terminal.
    let Some(model) = &kept.model else {
        return write_settings(file, effort.as_slice());
    };
    let model = Some(of("models", model)).filter(|model| says_more(file, model));
    let settings: Vec<_> = effort.into_iter().chain(model).chain(live).chain(thinks).collect();
    write_settings(file, &settings)
}

fn does<'a>(job: &'a str, spec: &'a str) -> Setting<'a> {
    Setting {
        name: job,
        of: None,
        value: spec,
    }
}

/// The model of a spec, unless it is the one that they get without choosing any.
fn named<'a>(of: &Provider, spec: &'a str) -> Option<&'a str> {
    let model = split_spec(spec).1;
    (of.start != Some(model)).then_some(model)
}

/// Who thinks, as the settings say it: without a model where they have chosen none. They get another one then as
/// soon as another one is recommended.
fn written(spec: &str) -> &str {
    let of = find(&split_spec(spec).0).filter(|of| named(of, spec).is_none());
    of.map_or(spec, |of| of.id)
}

/// The same for Live. The name of a company with models that hear is one of those there.
fn talker(spec: &str) -> String {
    match written(spec) {
        name if name == spec || gets_words(name) => name.into(),
        name => format!("{name}:{UNCHOSEN}"),
    }
}

/// Why nobody can be chosen by that.
#[derive(Debug, PartialEq, Eq)]
pub enum Unclear {
    /// What they wrote, or what their settings say.
    Wrong(ConfigError),
    Not(Trouble),
}

impl From<ConfigError> for Unclear {
    fn from(why: ConfigError) -> Unclear {
        Unclear::Wrong(why)
    }
}

/// By what they wrote. `spec`: `vendor:model`, or a vendor alone. `address`: where it is, if
/// the settings do not know that. They know it afterwards.
pub async fn choose(spec: &str, address: Option<&str>, config: &mut Config, http: &Http) -> Result<Chosen, Unclear> {
    let (vendor, model) = split_spec(spec);
    let Some(provider) = find(&vendor) else {
        // The demo is one, too.
        make(spec, config, http)?;
        return Ok(Chosen {
            spec: spec.into(),
            address: None,
        });
    };
    // After `dardo key mistral` some type it here. Then it would be in the settings, and in all that
    // says who thinks. At an address of somebody's own a model may be called anything.
    if address.is_none() && looks_like_a_key(model) {
        return Err(that_is_a_key(provider.key_name().unwrap_or(provider.id)).into());
    }
    if address.is_some() && provider.is_a_plan() {
        return Err(ConfigError::new(format!("{} is at no address", provider.name)).into());
    }
    let chosen = choose_from(provider, model, address, config, http).await;
    chosen.map_err(|trouble| match trouble {
        // The settings know more ways out of that, for whoever writes them.
        Trouble::NoAddress { .. } => config
            .access(provider)
            .err()
            .map_or(Unclear::Not(trouble), Unclear::Wrong),
        _ => Unclear::Not(trouble),
    })
}

/// One of the table. `model`: empty for the one to start with.
pub(crate) async fn choose_from(
    provider: &'static Provider,
    model: &str,
    address: Option<&str>,
    config: &mut Config,
    http: &Http,
) -> Result<Chosen, Trouble> {
    let typed = address.unwrap_or_default();
    let mut address = address.map(|typed| moves(provider, typed, config));
    if !provider.is_a_plan() {
        let there = config.address_of(provider);
        there.map_err(|why| provider.no_address(why, config.choose_in))?;
    }
    if let Some((_, there)) = &mut address
        && let Some(root) = root_of(provider, typed, there)
        && is_at_its_root(provider, &root, config, http).await
    {
        *there = root;
    }
    // The one that they had of it the last time, or the one to start with.
    let usual = config.model_of(provider);
    let model = match (model, usual) {
        ("", Some(usual)) if !provider.is_their_own() => usual.into(),
        ("", usual) => first_of(provider, usual, config, http).await?,
        (model, _) => model.into(),
    };
    Ok(Chosen {
        spec: format!("{}:{model}", provider.id),
        address,
    })
}

/// Dardo said `/v1` itself, behind the name of a server that they typed. A few have their
/// models right there.
fn root_of(provider: &Provider, typed: &str, there: &str) -> Option<String> {
    let is_ours = provider.is_their_own() && !typed.contains("/v1");
    there.strip_suffix("/v1").filter(|_| is_ours).map(str::to_owned)
}

/// Whether a list is only there. Then the settings have that address.
async fn is_at_its_root(provider: &Provider, root: &str, config: &mut Config, http: &Http) -> bool {
    let is_none = |found: &Found| matches!(found.models, Err(NoList::Status(_) | NoList::Other));
    if !is_none(&look(provider, config, http).await) {
        return false;
    }
    let mut there = config.clone();
    there.base_urls.insert(provider.place().into(), root.into());
    let is_there = !is_none(&look(provider, &there, http).await);
    if is_there {
        *config = there;
    }
    is_there
}

/// The settings have this address from now on. By its name there.
pub(crate) fn moves(provider: &Provider, address: &str, config: &mut Config) -> (&'static str, String) {
    let (place, address) = (provider.place(), typed_address(address, provider));
    config.base_urls.insert(place.into(), address.clone());
    (place, address)
}

/// Of a server of the user's, one that it has: the `usual` one, if that is still there.
async fn first_of(
    provider: &'static Provider,
    usual: Option<&str>,
    config: &Config,
    http: &Http,
) -> Result<String, Trouble> {
    let found = look(provider, config, http).await;
    if let Some(trouble) = found.trouble(provider, config.choose_in) {
        return Err(trouble);
    }
    let see = found.that_see(provider);
    if let Some(usual) = usual.filter(|usual| see.contains(usual)) {
        return Ok(usual.into());
    }
    match &see[..] {
        [only] if provider.is_their_own() => Ok(only.to_string()),
        [first, ..] if provider.id == "ollama" => Ok(first.to_string()),
        models => Err(Trouble::WhichModel {
            of: provider.name,
            models: models.iter().map(|model| model.to_string()).collect(),
        }),
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use dardo_http::testing::{Answer, StubServer};
    use dardo_kernel::config::Sources;
    use serde_json::json;

    use super::*;

    async fn chosen(spec: &str, address: Option<&str>) -> Result<Chosen, Unclear> {
        choose(spec, address, &mut Config::default(), &Http::new()).await
    }

    /// Where a server with these models is.
    fn serving(models: &[&str]) -> String {
        let models: Vec<_> = models.iter().map(|id| json!({"id": id})).collect();
        StubServer::start([Answer::ok(json!({"data": models}).to_string())]).url("/v1")
    }

    fn at(spec: &str, place: &'static str, address: &str) -> Chosen {
        Chosen {
            spec: spec.into(),
            address: Some((place, address.into())),
        }
    }

    #[tokio::test]
    async fn a_name_is_enough_where_somebody_knows_the_model_to_start_with() {
        for (written, spec) in [
            ("openai", "openai:gpt-6-luna"),
            ("Grok:grok-x", "xai:grok-x"),
            ("claude-code", "claude-code:claude-sonnet-5-6"),
            ("fake:demo", "fake:demo"),
        ] {
            let expected = Chosen {
                spec: spec.into(),
                address: None,
            };
            assert_eq!(chosen(written, None).await, Ok(expected));
        }
    }

    #[tokio::test]
    async fn a_server_of_the_users_is_asked_which_it_has() {
        let one = serving(&["my/model"]);
        // As they copied it, with the end of one request.
        let copied = format!("{one}/chat/completions/");
        assert_eq!(
            chosen("vllm", Some(&copied)).await,
            Ok(at("vllm:my/model", "vllm", &one))
        );
        let ollama = serving(&["llama3:8b", "qwen3-vl:4b", "gemma3:4b"]);
        assert_eq!(
            chosen("ollama", Some(&ollama)).await,
            Ok(at("ollama:qwen3-vl:4b", "ollama", &ollama))
        );
        let several = serving(&["a", "b", "c"]);
        let which = Trouble::WhichModel {
            of: "LM Studio",
            models: ["a", "b", "c"].map(String::from).into(),
        };
        assert_eq!(chosen("lmstudio", Some(&several)).await, Err(Unclear::Not(which)));
        let nobody = StubServer::start([]).url("/v1");
        let away = find("lmstudio").unwrap().away(&nobody);
        assert_eq!(chosen("lmstudio", Some(&nobody)).await, Err(Unclear::Not(away)));
    }

    /// Most have their models under `/v1`, and nobody has to know that. A few have none there.
    #[tokio::test]
    async fn the_name_of_a_server_is_enough() {
        let (list, none) = (|| Answer::models(&["m"]), || Answer::status(404, "not found"));
        for (answers, end, asked) in [
            (vec![list(), list()], "/v1", vec!["/v1/models"; 2]),
            (
                vec![none(), list(), list()],
                "",
                vec!["/v1/models", "/models", "/models"],
            ),
        ] {
            let server = StubServer::start(answers);
            let typed = server.url("").replace("http://", "");
            let expected = at("vllm:m", "vllm", &server.url(end));
            assert_eq!(chosen("vllm", Some(&typed)).await, Ok(expected));
            let paths: Vec<_> = server.requests().into_iter().map(|one| one.path).collect();
            assert_eq!(paths, asked);
        }
        // Whoever typed all of it is asked once.
        let server = StubServer::start([none(), list()]);
        assert!(chosen("vllm", Some(&server.url("/v1"))).await.is_err());
        assert_eq!(server.requests().len(), 1);
    }

    /// What a file says once this one was taken.
    fn after(file: &str, spec: &str) -> String {
        let folder = tempfile::tempdir().unwrap();
        let place = folder.path().join("config.toml");
        fs::write(&place, file).unwrap();
        let chosen = Chosen {
            spec: spec.into(),
            address: None,
        };
        chosen.write(&place).unwrap();
        fs::read_to_string(&place).unwrap()
    }

    #[test]
    fn whoever_is_taken_runs_live_as_well() {
        let two = |thinks: &str, talks: &str| format!("provider = \"{thinks}\"\nlive_provider = \"{talks}\"\n");
        let (openai, claude) = ("openai:gpt-6-luna", "claude-code:claude-sonnet-5-6");
        // Alone that name would be the one of OpenAI's that hears.
        let of_openai = two("openai", "openai:default");
        assert_eq!(after("", openai), of_openai);
        let of_claude = two("claude-code", "claude-code");
        assert_eq!(after(&of_openai, claude), of_claude, "and back");
        assert_eq!(after(&of_claude, openai), of_openai);
        // The usual one does the rest, so that was nobody for Live alone.
        for usual in [claude, "claude-code"] {
            assert_eq!(after(&format!("live_provider = '{usual}'\n"), openai), of_openai);
        }
        // It answers with clicks, and nobody can talk with it.
        let clicks = "gemini-computer-use:x";
        let model = "models.gemini-computer-use = \"x\"\n";
        assert_eq!(after("", clicks), format!("provider = \"{clicks}\"\n{model}"));
        assert_eq!(after("", "fake:demo"), "provider = \"fake:demo\"\n");
    }

    /// Whom they want for Live alone stays, and so does nobody.
    #[test]
    fn whom_the_user_chose_for_live_stays() {
        for live in ["off", "gemini-live:x", "openai:another", "claude-code:claude-opus-5-6"] {
            for plans in ["", "provider = \"openai:m\"\n"] {
                let live = format!("live_provider = \"{live}\"\n");
                let written = after(&format!("{plans}{live}"), "xai:m");
                assert!(written.contains("provider = \"xai:m\"\n"), "{written}");
                assert!(written.ends_with(&live), "{written}");
            }
        }
    }

    /// Whoever goes to another AI and comes back has the model that they had.
    #[test]
    fn the_model_of_each_ai_is_kept_for_when_they_come_back() {
        let written = after(
            "provider = 'claude-code:claude-opus-5-6' # by hand\n",
            "openai:gpt-6.1-terra",
        );
        let expected = [
            "live_provider = \"openai:gpt-6.1-terra\"",
            "models.openai = \"gpt-6.1-terra\"",
            "models.claude-code = \"claude-opus-5-6\"",
            "provider = \"openai:gpt-6.1-terra\" # by hand",
        ];
        assert_eq!(written, expected.join("\n") + "\n");
        let back = after(&written, "claude-code:claude-opus-5-6");
        assert!(back.contains("models.openai = \"gpt-6.1-terra\""), "{back}");
        assert!(back.contains("models.claude-code = \"claude-opus-5-6\""), "{back}");
        // The one to start with is nothing chosen.
        let start = after(&back, "claude-code:claude-sonnet-5-6");
        assert!(start.contains("models.claude-code = \"\""), "{start}");
        assert!(start.contains("provider = \"claude-code\" # by hand"), "{start}");
    }

    /// What a file says once they have chosen this of an AI that thinks for them or not.
    fn once_kept(file: &str, of: &str, model: &str, effort: &str) -> String {
        let kept = Kept {
            model: Some(model.into()),
            effort: effort.into(),
        };
        with(file, of, &kept)
    }

    fn with(file: &str, of: &str, kept: &Kept) -> String {
        let folder = tempfile::tempdir().unwrap();
        let place = folder.path().join("config.toml");
        fs::write(&place, file).unwrap();
        let sources = Sources {
            file: Some(place.clone()),
            ..Sources::default()
        };
        let mut config = Config::load(sources).unwrap();
        let provider = find(of).unwrap();
        config.choose(provider, kept);
        keep(kept, provider, &config, &place).unwrap();
        fs::read_to_string(&place).unwrap()
    }

    /// In Live the name of OpenAI alone would be one of its models that hears.
    #[test]
    fn whoever_talks_goes_with_who_thinks() {
        let nobody = "provider = \"openai\"\nlive_provider = \"openai:default\"\n";
        let terra = once_kept(nobody, "openai", "gpt-6.1-terra", "");
        assert!(terra.contains("live_provider = \"openai:gpt-6.1-terra\"\n"), "{terra}");
        let back = once_kept(&terra, "openai", "", "");
        assert!(back.contains("live_provider = \"openai:default\"\n"), "{back}");
    }

    #[test]
    fn a_model_and_an_effort_are_kept_with_the_ai_that_has_them() {
        let opus = "claude-opus-5-6";
        let chosen = format!("provider = \"claude-code:{opus}\"\nmodels.claude-code = \"{opus}\"\n");
        assert_eq!(once_kept("", "claude-code", opus, ""), chosen);
        let high = once_kept(&chosen, "claude-code", opus, "high");
        assert_eq!(high, format!("efforts.claude-code = \"high\"\n{chosen}"));
        // What is recommended is nothing chosen: they get another one as soon as that is recommended.
        let empty = "efforts.claude-code = \"\"\nprovider = \"claude-code\"\nmodels.claude-code = \"\"\n";
        assert_eq!(once_kept(&high, "claude-code", "", ""), empty);
        // Somebody else thinks: that stays.
        let gemini = once_kept("provider = 'gemini'\n", "claude-code", opus, "");
        assert_eq!(
            gemini,
            format!("models.claude-code = \"{opus}\"\nprovider = 'gemini'\n")
        );
    }

    #[test]
    fn an_effort_alone_touches_no_other_line() {
        let alone = |effort: &str| Kept {
            model: None,
            effort: effort.into(),
        };
        let opus = "claude-code:claude-opus-5-6";
        for file in [
            String::new(),
            format!("provider = '{opus}' # by hand\n"),
            format!("provider = 'claude-code'\nlive_provider = '{opus}'\nmodels.claude-code = 'claude-opus-5-6'\n"),
            // In a terminal, since the app began.
            "provider = 'openai:gpt-6-luna'\n".into(),
        ] {
            let high = with(&file, "claude-code", &alone("high"));
            assert_eq!(high, format!("efforts.claude-code = \"high\"\n{file}"));
            assert_eq!(with(&file, "claude-code", &alone("")), file);
        }
    }

    /// So Dardo wrote it before there was a choice of it.
    #[test]
    fn an_older_file_goes_on() {
        // Whoever talks is the one who thinks, and stays so.
        let (sonnet, opus) = ("claude-code:claude-sonnet-5-6", "claude-code:claude-opus-5-6");
        let kept = once_kept(
            &format!("live_provider = '{sonnet}'\n"),
            "claude-code",
            "claude-opus-5-6",
            "",
        );
        for line in [format!("provider = \"{opus}\""), format!("live_provider = \"{opus}\"")] {
            assert!(kept.lines().any(|one| one == line), "{kept}");
        }
        // And whoever talks alone does, also one of the AI that thinks.
        let live = "live_provider = 'claude-code:claude-haiku-5-5'\n";
        for (of, model) in [("chatgpt", "gpt-6.1-terra"), ("claude-code", "claude-opus-5-6")] {
            let alone = format!("provider = '{of}'\n{live}");
            assert!(once_kept(&alone, of, model, "").ends_with(live), "{of}");
        }
        // An effort of the older name gives way to what is recommended, too.
        let kept = once_kept("provider = 'chatgpt'\ncodex_effort = 'high'\n", "chatgpt", "", "");
        assert!(kept.contains("efforts.chatgpt = \"\"\n"), "{kept}");
        assert!(kept.contains("codex_effort = 'high'\n"), "{kept}");
    }

    #[tokio::test]
    async fn a_key_is_not_taken_for_a_model() {
        let uuid = "123e4567-e89b-12d3-a456-426614174000";
        for (vendor, key, whose) in [
            ("mistral", "a1B2".repeat(8), "mistral"),
            ("Grok", "a1B2".repeat(8), "xai"),
            ("groq", format!("gsk_{}", "a1B2".repeat(10)), "groq"),
            ("scaleway", uuid.into(), "scaleway"),
            ("vllm", uuid.into(), "vllm"),
            ("gemini-computer-use", "a1B2".repeat(8), "gemini"),
        ] {
            let nobody_asks = StubServer::start([Answer::ok("{}")]);
            let mut config = Config::default();
            let place = find(&vendor.to_lowercase()).unwrap().place();
            config.base_urls.insert(place.into(), nobody_asks.url("/v1"));
            let why = choose(&format!("{vendor}:{key}"), None, &mut config, &Http::new()).await;
            let said = format!("that looks like a key and not like a model. To give Dardo a key: dardo key {whose}");
            assert_eq!(why, Err(Unclear::Wrong(ConfigError::new(said))));
            assert!(nobody_asks.requests().is_empty(), "{vendor}");
        }
        // Whoever has a server of their own calls a model as they like.
        let address = "https://models.example/v1";
        let spec = format!("vllm:{uuid}");
        assert_eq!(chosen(&spec, Some(address)).await, Ok(at(&spec, "vllm", address)));
    }

    #[tokio::test]
    async fn the_address_is_that_of_the_service_whose_key_it_takes() {
        let proxy = "https://proxy.example/v1beta";
        let mut config = Config::default();
        let chosen = choose("gemini-computer-use:m", Some(proxy), &mut config, &Http::new()).await;
        assert_eq!(chosen, Ok(at("gemini-computer-use:m", "gemini", proxy)));
        assert_eq!(config.base_urls["gemini"], proxy);
    }

    #[tokio::test]
    async fn who_cannot_be_chosen_is_told_why() {
        for (spec, address, why) in [
            ("azure", None, "Microsoft Foundry needs an address, such as "),
            (
                "vllm:m",
                Some("http://far.example/v1"),
                "base URL for \"vllm\" uses cleartext http://",
            ),
            (
                "claude-code",
                Some("https://far.example"),
                "Claude Code is at no address",
            ),
            (
                "nobody",
                Some("https://far.example"),
                "unknown provider vendor 'nobody' (dardo models lists them all)",
            ),
            (
                "supergrok",
                None,
                "It is not clear yet whether other programs may use SuperGrok, X Premium and Cursor. ",
            ),
        ] {
            let Err(Unclear::Wrong(said)) = chosen(spec, address).await else {
                panic!("{spec}")
            };
            assert!(said.to_string().starts_with(why), "{said}");
        }
    }
}
