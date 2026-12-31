//! `dardo key`: a key of the user's goes into the safe place of their system, or
//! away from there. It is asked for and never shown, and it is no argument: a
//! terminal keeps a history of those.

use std::io;

use dardo_http::Http;
use dardo_kernel::Config;
use dardo_kernel::config::{Env, KeyPlace, split_spec, user_file, whose_key};
use dardo_kernel::redact;
use dardo_kernel::vault::Vault;
use dardo_models::offers::look_with;
use dardo_models::unknown;
use dardo_providers::{NoList, NotOpen, Provider, Where, find, key_in};

use crate::args::Key;
use crate::{Failure, hidden, runtime, tell};

pub fn run(args: Key, env: Env) -> Result<(), Failure> {
    done(args, env, hidden::line)?.into_iter().for_each(tell);
    Ok(())
}

/// What the user reads of it. `types`: what they type to a question; `None`: they gave up.
fn done(args: Key, env: Env, types: impl FnOnce(&str) -> io::Result<Option<String>>) -> Result<Vec<String>, Failure> {
    let config = args.settings.load(env)?;
    let whose = whose(&args.name, &config).map_err(Failure::Usage)?;
    let vault = config.env.vault().expect("the program brings the one of the system");
    if args.forget {
        return Ok(vec![forget(&whose, &**vault)?]);
    }
    // Nobody types a key for a place that keeps none, nor one that can go nowhere.
    let names = vault.names();
    names.map_err(|why| Failure::Other(not_kept(&whose, &why, &config)))?;
    if let Some(provider) = whose.provider {
        let there = config.address_of(provider);
        there.map_err(|why| Failure::Other(provider.no_address(why, Where::default()).to_string()))?;
    }
    let Some(typed) = types(&whose.asked(&config))? else {
        return Ok(vec![]);
    };
    let key = typed_key(&typed).map_err(Failure::Usage)?;
    // Before anything can say it in an error.
    redact::remember([key.to_owned()]);
    let Some(kept) = runtime::run(keep(&whose, key, &config))? else {
        return Ok(vec![]);
    };
    Ok(saved(&whose, kept?, &config, vault.name()))
}

/// Saves a key for the address that the settings have, unless whoever is there does not
/// take it. A sentence: nobody could say whether they do.
pub async fn keep(whose: &Whose, key: &str, config: &Config) -> Result<Option<String>, Failure> {
    let untried = tried(whose, key, config).await.map_err(Failure::Other)?;
    config.save_key(&whose.name, whose.place(), key)?;
    Ok(untried)
}

/// That the key they saved does not go to the address that the settings have now. `None`:
/// it does, or there is none.
pub fn left_behind(provider: &Provider, config: &Config) -> Option<String> {
    let its = config.key_is_for(provider)?;
    let there = config.base_url_unchecked(provider.place());
    Some(stays(config.place_of_key(provider)?, &its, &there))
}

pub fn stays(place: KeyPlace<'_>, its: &str, there: &str) -> String {
    // Only the adapter knows that one.
    let there = if there.is_empty() { "the usual address" } else { there };
    format!("The key in {place} is for {its}, and does not go to {there}.")
}

/// Why no key can be saved here, and where it can go where that will not change soon.
pub fn not_kept(whose: &Whose, why: &NotOpen, config: &Config) -> String {
    let name = &whose.name;
    let instead = match (why, whose.variable(config)) {
        // It opens again, and there the key is safer.
        (NotOpen::NoAnswer | NotOpen::Says(_), _) => String::new(),
        (NotOpen::NoKeyring | NotOpen::NoDesktop, Some(variable)) => {
            format!(" Set {variable} in your environment instead.")
        }
        (NotOpen::NoKeyring | NotOpen::NoDesktop, None) => {
            let file = user_file(&config.env);
            format!(
                " Name a variable that has it instead: {name} = \"NAME\" under [keys] in {}.",
                file.display()
            )
        }
    };
    format!("{why}{instead}")
}

fn typed_key(typed: &str) -> Result<&str, String> {
    match key_in(typed) {
        Ok(Some(key)) => Ok(key),
        Ok(None) => Err("there was no key. Nothing is saved".into()),
        Err(why) => Err(format!("{why} Nothing is saved.")),
    }
}

#[derive(Debug, PartialEq)]
pub struct Whose {
    /// The key is kept under this.
    name: String,
    /// As people write it.
    of: String,
    /// `None`: it is of a service that does not think.
    provider: Option<&'static Provider>,
}

pub fn whose(name: &str, config: &Config) -> Result<Whose, String> {
    let (vendor, _) = split_spec(name);
    let Some(provider) = find(&vendor) else {
        return match config.key_envs.contains_key(&vendor) {
            true => Ok(Whose {
                of: whose_key(&vendor).into(),
                name: vendor,
                provider: None,
            }),
            false => Err(unknown(&vendor).to_string()),
        };
    };
    let Some(name) = provider.key_name() else {
        let Provider { id, name, .. } = provider;
        return Err(format!(
            "{name} takes no key: it uses the plan that you have. To think with it: dardo use {id}"
        ));
    };
    let of = match provider.is_their_own() {
        true => provider.name,
        false => whose_key(name),
    };
    Ok(Whose {
        name: name.into(),
        of: of.into(),
        provider: Some(provider),
    })
}

impl Whose {
    /// The first one that may hold it. For a server of the user's the one of all such servers
    /// does it, too.
    fn variable<'a>(&self, config: &'a Config) -> Option<&'a String> {
        let of_all = self.provider.and_then(|provider| provider.key).map(|key| key.id);
        let names = [Some(&*self.name), of_all].into_iter().flatten();
        names.filter_map(|name| config.key_envs.get(name)).flatten().next()
    }

    /// To stand behind "Type dardo key groq".
    pub fn or_set(&self, config: &Config) -> String {
        let set = |name| format!(", or set {name} in your environment");
        self.variable(config).map(set).unwrap_or_default()
    }

    /// The name that the address goes by, which its key is for.
    fn place(&self) -> &str {
        self.provider.map_or(&*self.name, |provider| provider.place())
    }

    /// Before they type it they read where it goes, unless that is where everybody has them. Then it is no key that
    /// one makes at the company's own page.
    pub fn asked(&self, config: &Config) -> String {
        let page = self.provider.and_then(|provider| provider.key?.page);
        let made = page.map(|page| format!(" (made at {page})")).unwrap_or_default();
        let whose = match config.moved_to(self.place()) {
            Some(there) => format!("Dardo has {} at {there}, and the key goes there.", self.of),
            None => format!("The key of {}{made}.", self.of),
        };
        format!("{whose} Nothing shows while you type or paste it:")
    }
}

/// Asks the service itself, which costs nothing. An error: it does not take the key.
/// A sentence: nobody could say it.
async fn tried(whose: &Whose, key: &str, config: &Config) -> Result<Option<String>, String> {
    let Some(provider) = whose.provider else {
        return Ok(None);
    };
    let found = look_with(Some(key), provider, config, &Http::new()).await;
    match found.models {
        Err(NoList::Key { said, .. }) => Err(format!(
            "{} does not take this key, so it is not saved ({said})",
            whose.of
        )),
        Err(NoList::Nobody | NoList::Closed { .. }) => Ok(Some(format!(
            "Nobody has tried it: nothing answers at {}.",
            found.address
        ))),
        Ok(_) | Err(NoList::Address(_) | NoList::Status(_) | NoList::Other) => Ok(None),
    }
}

fn saved(whose: &Whose, untried: Option<String>, config: &Config, place: &str) -> Vec<String> {
    let there = config.moved_to(whose.place());
    let alone = there.map(|there| format!(", and goes to {there} alone"));
    let mut lines = vec![format!(
        "The key of {} is in {place} now{}.",
        whose.of,
        alone.unwrap_or_default()
    )];
    lines.extend(untried);
    if let Some(KeyPlace::Variable(name)) = config.key_place(&whose.name) {
        lines.push(format!("But {name} is set in your environment, and it counts first."));
    }
    let thinks = find(&split_spec(&config.provider).0);
    if let Some(provider) = whose.provider.filter(|_| thinks != whose.provider) {
        lines.push(format!("To think with it: dardo use {}", provider.id));
    }
    lines
}

fn forget(whose: &Whose, vault: &dyn Vault) -> Result<String, NotOpen> {
    let (of, place) = (&whose.of, vault.name());
    if !vault.names()?.contains(&whose.name) {
        return Ok(format!("There is no key of {of} in {place}."));
    }
    vault.forget(&whose.name)?;
    Ok(format!("The key of {of} is no longer in {place}."))
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use dardo_http::testing::{Answer, StubServer};
    use dardo_kernel::testing::MemoryVault;

    use super::*;
    use crate::Settings;
    use crate::access::testing::config;

    fn found(name: &str) -> Whose {
        whose(name, &Config::default()).unwrap()
    }

    #[test]
    fn a_key_is_kept_by_the_name_that_it_is_read_by() {
        for (typed, name, of) in [
            ("openai", "openai", "OpenAI"),
            ("Grok", "xai", "xAI"),
            ("google", "gemini", "Gemini"),
            ("openrouter:some/model", "openrouter", "OpenRouter"),
            // One of the user's servers may have another than the next.
            ("vllm", "vllm", "vLLM"),
            ("ollama", "ollama", "Ollama"),
            ("typesafe", "typesafe", "TypeSafe"),
        ] {
            let whose = found(typed);
            assert_eq!((&*whose.name, &*whose.of), (name, of), "{typed}");
        }
        for (typed, why) in [
            (
                "claude-code",
                "Claude Code takes no key: it uses the plan that you have.",
            ),
            (
                "supergrok",
                "It is not clear yet whether other programs may use SuperGrok, X Premium and Cursor. ",
            ),
            (
                "nobody",
                "unknown provider vendor 'nobody' (dardo models lists them all)",
            ),
        ] {
            let said = whose(typed, &Config::default()).unwrap_err();
            assert!(said.starts_with(why), "{said}");
        }
    }

    #[test]
    fn what_is_no_key_is_not_saved() {
        for (typed, key) in [
            (" sk-abc\n", Ok("sk-abc")),
            ("\n", Err("there was no key. Nothing is saved")),
            (
                "sk abc",
                Err("That is no key: it has a space in it, or a sign that no key has. Nothing is saved."),
            ),
        ] {
            assert_eq!(typed_key(typed), key.map_err(String::from));
        }
    }

    /// The whole of `dardo key groq`, for whoever types this where these keys are saved.
    fn typed(
        types: impl FnOnce(&str) -> io::Result<Option<String>>,
        vars: &[(&str, &str)],
        vault: &Arc<MemoryVault>,
    ) -> Result<Vec<String>, Failure> {
        typed_for("groq", types, vars, vault)
    }

    fn typed_for(
        name: &str,
        types: impl FnOnce(&str) -> io::Result<Option<String>>,
        vars: &[(&str, &str)],
        vault: &Arc<MemoryVault>,
    ) -> Result<Vec<String>, Failure> {
        let args = Key {
            settings: Settings::default(),
            name: name.into(),
            forget: false,
        };
        done(args, config(vars).env.with_vault(vault.clone()), types)
    }

    #[test]
    fn a_key_is_kept_once_they_take_it_and_is_said_by_nobody() {
        let key = "gsk-typed-1234";
        let refuses = Answer::status(401, format!(r#"{{"error": "{key} is no key"}}"#));
        for (answer, kept) in [(Answer::ok(r#"{"data": []}"#), Some(key)), (refuses, None)] {
            let (server, vault) = (StubServer::start([answer]), Arc::new(MemoryVault::default()));
            let address = server.url("/v1");
            let said = typed(|_| Ok(Some(key.into())), &[("DARDO_GROQ_BASE_URL", &address)], &vault);
            assert!(!format!("{said:?}").contains("gsk-typed"), "{said:?}");
            // Where it may go is part of it.
            let kept = kept.map(|key| format!("{key} {address}"));
            let there = format!("The key of Groq is in the test's memory now, and goes to {address} alone.");
            assert_eq!(said.ok().map(|said| said[0].clone()), kept.is_some().then_some(there));
            assert_eq!(vault.keys().get("groq"), kept.as_ref());
        }
        // They gave up.
        assert_eq!(typed(|_| Ok(None), &[], &Arc::default()), Ok(vec![]));
    }

    #[test]
    fn where_no_key_can_be_kept_nobody_is_asked_for_one() {
        let refused = typed(|asked| panic!("{asked}"), &[], &Arc::new(MemoryVault::missing()));
        let no_keyring = "There is no keyring here. GNOME Keyring, KWallet and KeePassXC are one.";
        let instead = "Set GROQ_API_KEY in your environment instead.";
        assert_eq!(refused, Err(Failure::Other(format!("{no_keyring} {instead}"))));
    }

    #[test]
    fn a_key_that_could_go_nowhere_is_not_asked_for() {
        let said = typed_for("azure", |asked| panic!("{asked}"), &[], &Arc::default());
        let Err(Failure::Other(why)) = said else {
            panic!("{said:?}");
        };
        assert!(why.starts_with("Microsoft Foundry needs an address, "), "{why}");
        assert!(why.contains("dardo use azure:MODEL --at ADDRESS"), "{why}");
    }

    #[test]
    fn whoever_has_no_place_for_a_key_reads_where_it_can_go() {
        let instead = "Set GROQ_API_KEY in your environment instead.";
        let no_desktop = "Nobody is signed in to a desktop here, and only that has a keyring.";
        let locked = NotOpen::Says("It is locked.".into());
        let file = user_file(&Env::default());
        for (name, variables, why, said) in [
            (
                "groq",
                &["GROQ_API_KEY"][..],
                NotOpen::NoDesktop,
                format!("{no_desktop} {instead}"),
            ),
            (
                "vllm",
                &["OPENAI_COMPATIBLE_API_KEY"],
                NotOpen::NoDesktop,
                format!("{no_desktop} Set OPENAI_COMPATIBLE_API_KEY in your environment instead."),
            ),
            (
                "llmgateway",
                &[],
                NotOpen::NoDesktop,
                format!(
                    "{no_desktop} Name a variable that has it instead: llmgateway = \"NAME\" under [keys] in {}.",
                    file.display()
                ),
            ),
            ("groq", &["GROQ_API_KEY"], locked, "It is locked.".into()),
        ] {
            let mut config = Config::default();
            for names in config.key_envs.values_mut() {
                names.retain(|name| variables.contains(&&**name));
            }
            assert_eq!(not_kept(&found(name), &why, &config), said);
        }
    }

    #[test]
    fn the_question_says_where_a_key_is_made() {
        let asked = |name, vars: &[(&str, &str)]| found(name).asked(&config(vars));
        assert!(asked("groq", &[]).starts_with("The key of Groq (made at https://"));
        let own = "The key of vLLM. Nothing shows while you type or paste it:";
        assert_eq!(asked("vllm", &[]), own);
        // The key of the company itself does not belong there.
        assert_eq!(
            asked("groq", &[("DARDO_GROQ_BASE_URL", "https://far.example/v1")]),
            "Dardo has Groq at https://far.example/v1, and the key goes there. Nothing shows while you type or paste it:"
        );
        // Part of its usual address is the user's own.
        let mine = ("DARDO_AZURE_BASE_URL", "https://mine.openai.azure.com/openai/v1");
        assert!(asked("azure", &[mine]).starts_with("The key of Azure OpenAI (made at https://"));
    }

    #[tokio::test]
    async fn a_key_that_the_service_refuses_is_not_saved() {
        let said = async |answer: Option<Answer>| {
            let server = StubServer::start(answer);
            let config = config(&[("DARDO_GROQ_BASE_URL", &server.url("/v1"))]);
            let said = tried(&found("groq"), "gsk-typed", &config).await;
            let sent = server
                .requests()
                .first()
                .and_then(|r| r.header("authorization").map(str::to_owned));
            (said, sent)
        };
        let (refused, sent) = said(Some(Answer::status(
            401,
            r#"{"error": {"message": "Invalid API Key"}}"#,
        )))
        .await;
        let why = refused.unwrap_err();
        assert!(
            why.starts_with("Groq does not take this key, so it is not saved ("),
            "{why}"
        );
        assert_eq!(sent.as_deref(), Some("Bearer gsk-typed"));
        assert_eq!(said(Some(Answer::ok(r#"{"data": []}"#))).await.0, Ok(None));
        let (away, _) = said(None).await;
        assert!(
            away.unwrap()
                .unwrap()
                .starts_with("Nobody has tried it: nothing answers at http")
        );
    }

    #[test]
    fn it_says_where_the_key_is_and_what_counts_before_it() {
        let lines = |name, vars: &[(&str, &str)]| saved(&found(name), None, &config(vars), "your Keychain");
        assert_eq!(
            lines("groq", &[("GROQ_API_KEY", "other")]),
            [
                "The key of Groq is in your Keychain now.",
                "But GROQ_API_KEY is set in your environment, and it counts first.",
                "To think with it: dardo use groq",
            ]
        );
        assert_eq!(lines("typesafe", &[]), ["The key of TypeSafe is in your Keychain now."]);
    }

    #[test]
    fn a_key_can_be_forgotten() {
        let vault = MemoryVault::with(&[("xai", "k")]);
        let said = || forget(&found("grok"), &vault).unwrap();
        assert_eq!(said(), "The key of xAI is no longer in the test's memory.");
        assert_eq!(said(), "There is no key of xAI in the test's memory.");
    }
}
