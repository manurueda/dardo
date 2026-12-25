//! Somebody else thinks from now on. They are asked for a word first, and of whoever
//! does not answer nothing is kept.

use std::fmt::Display;
use std::time::Duration;

use dardo_http::Http;
use dardo_kernel::config::{Env, base_of, user_file};
use dardo_kernel::job::off_thread;
use dardo_kernel::{Config, Model, split_spec};
use dardo_providers::{Found, NoList, NotTaken, Pick, Provider, Trouble, find};
use tokio::time::timeout;

use crate::choose::{Chosen, Unclear, choose};
use crate::offers::look;
use crate::ping::ping;
use crate::{make, unknown};

/// A server of the user's may have to read a large model from its disk first.
const PATIENCE: Duration = Duration::from_secs(180);

/// The key goes into the safe place of the system, and who it is into the settings file
/// of the user.
pub async fn take(pick: &Pick, config: &Config, http: &Http) -> Result<(), NotTaken> {
    let provider = whose(pick)?;
    let mut settings = with_key(pick, provider, config)?;
    let chosen = choose(&pick.spec, pick.address(), &mut settings, http).await;
    let chosen = chosen.map_err(unclear)?;
    if let Some(missing) = settings.missing_key(&chosen.spec) {
        let why = missing.kept.unwrap_or(format!("{} needs a key.", missing.of));
        return Err(because(Trouble::Key, why));
    }
    let model = make(&chosen.spec, &settings, http).map_err(plainly)?;
    answers(&*model).await?;
    let key = provider.key_name().zip(pick.key().ok().flatten());
    let key = key.map(|(name, key)| (name, key.to_owned()));
    let env = config.env.clone();
    let kept = off_thread(move || keep(&chosen, key, &env)).await;
    kept.map_err(plainly)
}

async fn answers(model: &dyn Model) -> Result<(), NotTaken> {
    match timeout(PATIENCE, ping(model)).await {
        Ok(Ok(_)) => Ok(()),
        Ok(Err(why)) => Err(NotTaken {
            trouble: why.trouble,
            ..plainly(why)
        }),
        Err(_) => {
            let why = format!("It did not answer within {} minutes.", PATIENCE.as_secs() / 60);
            Err(because(Trouble::Away, why))
        }
    }
}

/// The one that is saved for this vendor. An error is why it does not go.
pub fn forget_key(vendor: &str, env: &Env) -> Result<(), String> {
    let name = find(vendor).and_then(Provider::key_name);
    match name.zip(env.vault()) {
        Some((name, vault)) => vault.forget(name),
        None => Ok(()),
    }
}

/// The models that they have, asked with what the user typed of them so far.
pub async fn models_of(pick: &Pick, config: &Config, http: &Http) -> Result<Found, NotTaken> {
    let provider = whose(pick)?;
    let mut settings = with_key(pick, provider, config)?;
    if let Some(address) = pick.address() {
        let place = provider.place().to_owned();
        settings.base_urls.insert(place, base_of(address).to_owned());
    }
    let found = look(provider, &settings, http).await;
    match found.models {
        Err(NoList::Address(why)) => Err(plainly(why)),
        _ => Ok(found),
    }
}

fn whose(pick: &Pick) -> Result<&'static Provider, NotTaken> {
    let (vendor, _) = split_spec(&pick.spec);
    find(&vendor).ok_or_else(|| plainly(unknown(&vendor)))
}

/// The settings with the key that was typed. Otherwise with those that are saved now:
/// there may be one more than when the settings were read.
fn with_key(pick: &Pick, provider: &Provider, config: &Config) -> Result<Config, NotTaken> {
    let typed = pick
        .key()
        .map_err(|why| because(Trouble::Key, format!("Sorry, {why}.")))?;
    Ok(match provider.key_name().zip(typed) {
        Some((name, key)) => config.with_key(name, key),
        None => config.with_keys_of_now(),
    })
}

/// The key first: whoever reads the settings after that has it.
fn keep(chosen: &Chosen, key: Option<(&str, String)>, env: &Env) -> Result<(), String> {
    if let Some((name, key)) = key {
        let vault = env.vault().ok_or("There is no safe place for a key here.")?;
        vault.save(name, &key)?;
    }
    chosen.write(&user_file(env)).map_err(|why| why.to_string())
}

fn unclear(unclear: Unclear) -> NotTaken {
    match unclear {
        Unclear::Wrong(why) => plainly(why),
        Unclear::Which { models, .. } => NotTaken {
            models,
            ..plainly("Say which model it is.")
        },
    }
}

fn because(trouble: Trouble, why: String) -> NotTaken {
    NotTaken {
        trouble: Some(trouble),
        ..plainly(why)
    }
}

fn plainly(why: impl Display) -> NotTaken {
    NotTaken {
        why: why.to_string(),
        ..NotTaken::default()
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::sync::Arc;

    use dardo_http::testing::{Answer, StubServer};
    use dardo_kernel::testing::{MemoryVault, Reply, ScriptedModel};
    use dardo_kernel::vault::Vault;
    use serde_json::json;
    use tempfile::TempDir;

    use super::*;
    use crate::testing::{env, events};

    /// Somebody new, with these keys in the safe place of their computer.
    struct User {
        home: TempDir,
        vault: Arc<MemoryVault>,
        config: Config,
    }

    impl User {
        fn with(keys: &[(&str, &str)]) -> User {
            let home = tempfile::tempdir().unwrap();
            let vault = Arc::new(MemoryVault::with(keys));
            let place = home.path().to_str().unwrap();
            let env = env(&[("HOME", place), ("USERPROFILE", place)]).with_vault(vault.clone());
            let config = Config {
                env,
                ..Config::default()
            };
            User { home, vault, config }
        }

        async fn takes(&self, spec: &str, address: &str, key: &str) -> Result<(), NotTaken> {
            take(&pick(spec, address, key), &self.config, &Http::new()).await
        }

        /// What their settings say then, and the keys that they have.
        fn has(&self) -> (String, Vec<(String, String)>) {
            let file = fs::read_to_string(self.home.path().join(".config/dardo/config.toml"));
            (file.unwrap_or_default(), self.vault.keys().into_iter().collect())
        }
    }

    fn pick(spec: &str, address: &str, key: &str) -> Pick {
        Pick {
            spec: spec.into(),
            address: address.into(),
            key: key.into(),
        }
    }

    fn ok() -> Answer {
        events(&[json!({"choices": [{"delta": {"content": "ok"}}]})])
    }

    fn one(name: &str, key: &str) -> Vec<(String, String)> {
        vec![(name.into(), key.into())]
    }

    #[tokio::test]
    async fn whoever_answers_is_kept_with_the_key_that_was_typed() {
        let server = StubServer::start([ok()]);
        let at = server.url("/v1");
        let user = User::with(&[]);
        assert_eq!(user.takes("vllm:my/model", &at, " k-typed\n").await, Ok(()));
        let asked = &server.requests()[0];
        assert_eq!(asked.header("authorization"), Some("Bearer k-typed"));
        let file = format!("base_urls.vllm = \"{at}\"\nprovider = \"vllm:my/model\"\n");
        assert_eq!(user.has(), (file, one("vllm", "k-typed")));
    }

    #[tokio::test]
    async fn a_key_that_they_saved_a_moment_ago_counts() {
        let server = StubServer::start([ok()]);
        let mut user = User::with(&[]);
        user.config.base_urls.insert("groq".into(), server.url("/v1"));
        assert_eq!(user.config.api_key("groq"), None, "nobody had one");
        user.vault.save("groq", "k-saved").unwrap();
        assert_eq!(user.takes("groq:m", "", "").await, Ok(()));
        assert_eq!(server.requests()[0].header("authorization"), Some("Bearer k-saved"));
        assert_eq!(user.has().0, "provider = \"groq:m\"\n");
    }

    #[tokio::test]
    async fn of_whoever_does_not_answer_nothing_is_kept() {
        let refusal = |code, said: &str| Some(Answer::status(code, &json!({"error": {"message": said}}).to_string()));
        for (answer, trouble, why) in [
            (
                refusal(401, "Invalid API Key"),
                Some(Trouble::Key),
                "Groq does not accept this key.",
            ),
            (
                refusal(402, "Insufficient credits"),
                Some(Trouble::Money),
                "Nothing is left to pay Groq with.",
            ),
            (
                refusal(400, "this model does not support image input"),
                Some(Trouble::Pictures),
                "“m” takes no pictures,",
            ),
            (Some(events(&[])), None, "no text returned"),
        ] {
            let server = StubServer::start(answer);
            let mut user = User::with(&[("groq", "k-before")]);
            user.config.base_urls.insert("groq".into(), server.url("/v1"));
            let refused = user.takes("groq:m", "", "k-typed").await.unwrap_err();
            assert_eq!(refused.trouble, trouble);
            assert!(refused.why.starts_with(why), "{}", refused.why);
            assert_eq!(user.has(), (String::new(), one("groq", "k-before")));
        }
    }

    #[tokio::test]
    async fn what_is_missing_is_said_before_anybody_is_asked() {
        let user = User::with(&[]);
        for (pick, trouble, why) in [
            (["openai", "", ""], Some(Trouble::Key), "OpenAI needs a key."),
            (["openai", "", "sk a"], Some(Trouble::Key), "Sorry, that is no key, "),
            (["azure:m", "", "k"], None, "Microsoft Foundry needs an address, "),
            (["nobody", "", ""], None, "unknown provider vendor 'nobody'"),
        ] {
            let [spec, address, key] = pick;
            let refused = user.takes(spec, address, key).await.unwrap_err();
            assert_eq!(refused.trouble, trouble);
            assert!(refused.why.starts_with(why), "{}", refused.why);
        }
        assert_eq!(user.has(), (String::new(), vec![]));
    }

    #[test]
    fn a_key_goes_by_the_name_that_it_was_saved_under() {
        let user = User::with(&[("gemini", "k-google"), ("vllm", "k-vllm")]);
        for vendor in ["gemini-computer-use", "claude-code", "nobody"] {
            assert_eq!(forget_key(vendor, &user.config.env), Ok(()));
        }
        assert_eq!(user.has().1, one("vllm", "k-vllm"));
    }

    #[tokio::test]
    async fn the_models_of_one_are_there_before_it_is_taken() {
        let list = || Answer::ok(json!({"data": [{"id": "a"}, {"id": "b"}]}).to_string());
        let server = StubServer::start([list(), list()]);
        let (at, user) = (server.url("/v1"), User::with(&[]));
        let typed = pick("vllm", &format!("{at}/models"), "k-typed");
        let found = models_of(&typed, &user.config, &Http::new()).await.unwrap();
        assert_eq!(found.names().collect::<Vec<_>>(), ["a", "b"]);
        assert_eq!(server.requests()[0].header("authorization"), Some("Bearer k-typed"));
        // Only the user knows which.
        let refused = user.takes("vllm", &at, "k-typed").await.unwrap_err();
        assert_eq!(
            (&*refused.why, refused.models),
            ("Say which model it is.", vec!["a".into(), "b".into()])
        );
        assert_eq!(user.has(), (String::new(), vec![]));
        let nowhere = models_of(&pick("azure", "", "k"), &user.config, &Http::new()).await;
        assert!(
            nowhere
                .unwrap_err()
                .why
                .starts_with("Microsoft Foundry needs an address, ")
        );
    }

    #[tokio::test(start_paused = true)]
    async fn nobody_waits_for_ever() {
        let after = |before_first| {
            ScriptedModel::new([Reply {
                before_first,
                ..Reply::from("ok")
            }])
        };
        assert_eq!(answers(&*after(PATIENCE - Duration::from_secs(1))).await, Ok(()));
        let refused = answers(&*after(PATIENCE + Duration::from_secs(1))).await.unwrap_err();
        assert_eq!(refused.why, "It did not answer within 3 minutes.");
        assert_eq!(refused.trouble, Some(Trouble::Away));
    }
}
