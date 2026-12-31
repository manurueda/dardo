//! Whom the user wants to think from now on: what they wrote or picked, and the settings
//! that it takes.

use std::path::Path;

use dardo_http::Http;
use dardo_kernel::Config;
use dardo_kernel::config::{ConfigError, Setting, has_its_own_talker, split_spec, typed_address, write_settings};
use dardo_kernel::egress::gets_words;
use dardo_kernel::redact::looks_like_a_key;
use dardo_providers::{Found, NoList, Provider, Trouble, find};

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
        let does = |job| Setting {
            name: job,
            of: None,
            value: &self.spec,
        };
        let talks = gets_words(&self.spec) && !has_its_own_talker(file);
        let address = self.address.as_ref().map(|(place, value)| Setting {
            name: "base_urls",
            of: Some(place),
            value,
        });
        // Each new line goes above the ones before it.
        let live = talks.then(|| does("live_provider"));
        let settings: Vec<_> = live.into_iter().chain([does("provider")]).chain(address).collect();
        write_settings(file, &settings)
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
    let model = match model {
        "" => first_of(provider, config, http).await?,
        model => model.into(),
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

/// The one to start with. Of a server of the user's, one that it has.
async fn first_of(provider: &'static Provider, config: &Config, http: &Http) -> Result<String, Trouble> {
    if let Some(start) = provider.start {
        return Ok(start.into());
    }
    let found = look(provider, config, http).await;
    if let Some(trouble) = found.trouble(provider, config.choose_in) {
        return Err(trouble);
    }
    match &found.that_see(provider)[..] {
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
        let both = |spec: &str| format!("provider = \"{spec}\"\nlive_provider = \"{spec}\"\n");
        let (openai, claude) = ("openai:gpt-6-luna", "claude-code:claude-sonnet-5-6");
        assert_eq!(after("", openai), both(openai));
        assert_eq!(after(&both(openai), claude), both(claude), "and back");
        // The usual one does the rest, so that was nobody for Live alone.
        let usual = format!("live_provider = '{claude}'\n");
        assert_eq!(after(&usual, openai), both(openai));
        // It answers with clicks, and nobody can talk with it.
        let clicks = "gemini-computer-use:x";
        assert_eq!(after("", clicks), format!("provider = \"{clicks}\"\n"));
        assert_eq!(after("", "fake:demo"), "provider = \"fake:demo\"\n");
    }

    /// Whom they want for Live alone stays, and so does nobody.
    #[test]
    fn whom_the_user_chose_for_live_stays() {
        for live in ["off", "gemini-live:x", "openai:another", "claude-code:claude-opus-5-6"] {
            for plans in ["", "provider = \"openai:m\"\n"] {
                let live = format!("live_provider = \"{live}\"\n");
                let written = after(&format!("{plans}{live}"), "xai:m");
                assert_eq!(written, format!("provider = \"xai:m\"\n{live}"));
            }
        }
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
