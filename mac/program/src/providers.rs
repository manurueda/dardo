//! Everybody whose models the user can name, and what each needs to work.

use dardo_app::{Missing, Provider};
use dardo_kernel::Config;
use dardo_kernel::config::split_spec;
use dardo_kernel::recipient::recipients;
use dardo_models::accounts::{Plan, Report};
use dardo_providers::{Found, Is, Offer, SignIn, Trouble, find};

/// What was found out about this Mac and its user.
pub struct Facts<'a> {
    pub config: &'a Config,
    pub accounts: &'a Report,
    pub ollama: &'a Found,
    /// It is closed, and whatever they ask opens it.
    pub is_opened_for_them: bool,
}

pub fn all(facts: &Facts) -> Vec<Provider> {
    let Facts {
        config,
        accounts,
        ollama,
        is_opened_for_them,
    } = facts;
    let plan = |vendor, plan: &Plan| Provider {
        account: plan.account.clone(),
        missing: match plan.sign_in {
            // The other one has no installer that is for everybody.
            SignIn::NotInstalled if vendor == "claude-code" => Some(Missing::Program),
            SignIn::No | SignIn::NoInItsApp => Some(Missing::SignIn),
            // Whoever gave no clear answer may be signed in.
            _ => None,
        },
        ..one(vendor, Is::Plan(plan.sign_in), config)
    };
    let claude = plan("claude-code", &accounts.claude);
    let chatgpt = plan("chatgpt", &accounts.chatgpt);
    let named = [&config.provider, &config.live_provider];
    let mut ollama = one("ollama", Is::Server((*ollama).clone()), config);
    // Whoever has nobody who thinks yet has to press it.
    let thinks = named.iter().any(|model| split_spec(model).0 == "ollama");
    ollama.problem.take_if(|_| *is_opened_for_them && thinks);
    let mut all = vec![claude, chatgpt, ollama, called("fake", "Demo", Some(Trouble::Scripted))];
    all.extend(named.into_iter().filter_map(|model| without_a_key(model, config)));
    // Mostly one of them does both.
    all.dedup();
    all
}

/// One of the table, by what was found of it.
fn one(id: &str, is: Is, config: &Config) -> Provider {
    let provider = find(id).expect("the table has it");
    let problem = Offer { provider, is }.trouble(config.choose_in);
    called(provider.id, provider.name, problem)
}

fn called(vendor: &str, name: &str, problem: Option<Trouble>) -> Provider {
    Provider {
        vendor: vendor.into(),
        name: name.into(),
        problem,
        missing: None,
        account: None,
    }
}

/// Whose model this is, if they ask for a key.
fn without_a_key(model: &str, config: &Config) -> Option<Provider> {
    let missing = config.missing_key(model)?;
    let (vendor, name) = (split_spec(model).0, recipients([model], config).concat());
    Some(called(&vendor, &name, Some(missing.trouble(config.choose_in))))
}

#[cfg(test)]
mod tests {
    use dardo_kernel::Account;
    use dardo_providers::{NoList, Offered, Where};

    use super::*;

    fn plan(sign_in: SignIn) -> Plan {
        Plan {
            sign_in,
            ..Plan::default()
        }
    }

    fn found(models: Result<&[&str], NoList>) -> Found {
        let offered = |name: &&str| Offered {
            id: name.to_string(),
            sees: None,
            ..Offered::default()
        };
        Found {
            address: String::new(),
            models: models.map(|names| names.iter().map(offered).collect()),
        }
    }

    /// Signed in to Claude Code only.
    fn providers(config: &Config, ollama: Result<&[&str], NoList>) -> Vec<Provider> {
        with_claude(plan(SignIn::Yes), config, ollama)
    }

    fn with_claude(claude: Plan, config: &Config, ollama: Result<&[&str], NoList>) -> Vec<Provider> {
        with_plans([claude, plan(SignIn::No)], config, ollama)
    }

    fn with_plans([claude, chatgpt]: [Plan; 2], config: &Config, ollama: Result<&[&str], NoList>) -> Vec<Provider> {
        all(&Facts {
            config,
            accounts: &Report {
                programs: Default::default(),
                chatgpt,
                claude,
            },
            ollama: &found(ollama),
            is_opened_for_them: false,
        })
    }

    /// As the user reads it.
    fn problem_of(vendor: &str, all: &[Provider]) -> Option<String> {
        let one = all.iter().find(|one| one.vendor == vendor).unwrap();
        one.problem.as_ref().map(Trouble::to_string)
    }

    #[test]
    fn each_says_what_stops_it() {
        let all = providers(&Config::default(), Err(NoList::Nobody));
        let names: Vec<_> = all.iter().map(|one| &*one.name).collect();
        assert_eq!(names, ["Claude Code", "ChatGPT", "Ollama", "Demo"]);
        let works: Vec<_> = all
            .iter()
            .filter(|one| one.problem.is_none())
            .map(|one| &*one.vendor)
            .collect();
        assert_eq!(works, ["claude-code"]);
        assert_eq!(
            problem_of("chatgpt", &all).as_deref(),
            Some("Nobody is signed in to ChatGPT. Type “codex login” in a terminal and sign in.")
        );
    }

    #[test]
    fn whoever_they_name_and_who_needs_a_key_is_said_with_what_to_do() {
        let named = |provider: &str, live: &str| Config {
            provider: provider.into(),
            live_provider: live.into(),
            choose_in: Where::Settings("dardo"),
            ..Config::default()
        };
        for (provider, live, vendor, name) in [
            ("openai:gpt-6-luna", "off", "openai", "OpenAI"),
            ("openai:gpt-6-luna", "openai:gpt-6-luna", "openai", "OpenAI"),
            ("vercel:some/model", "off", "vercel", "Vercel AI Gateway"),
            (
                "ollama:qwen3-vl:4b",
                "gemini-live:gemini-live-1",
                "gemini-live",
                "Gemini",
            ),
        ] {
            let all = providers(&named(provider, live), Err(NoList::Nobody));
            let what = format!("{name} needs a key. Give it one in the settings, under General.");
            assert_eq!(problem_of(vendor, &all), Some(what));
            assert_eq!(all.len(), 5, "{all:?}");
        }
        let mut with_a_key = named("openai:gpt-6-luna", "off");
        with_a_key.env = [("OPENAI_API_KEY".to_owned(), "k".to_owned())].into_iter().collect();
        assert_eq!(providers(&with_a_key, Err(NoList::Nobody)).len(), 4, "it is there");
    }

    #[test]
    fn of_the_plans_the_app_can_bring_what_is_surely_missing() {
        for (sign_in, of_claude, of_chatgpt) in [
            (SignIn::NotInstalled, Some(Missing::Program), None),
            (SignIn::No, Some(Missing::SignIn), Some(Missing::SignIn)),
            (SignIn::NoInItsApp, Some(Missing::SignIn), Some(Missing::SignIn)),
            (SignIn::NoAnswer, None, None),
            (SignIn::Unknown, None, None),
            (SignIn::Yes, None, None),
        ] {
            let plans = [sign_in; 2].map(plan);
            let all = with_plans(plans, &Config::default(), Err(NoList::Nobody));
            let found: Vec<_> = all
                .iter()
                .filter_map(|one| Some((&*one.vendor, one.missing?)))
                .collect();
            let missing = [("claude-code", of_claude), ("chatgpt", of_chatgpt)];
            let missing = missing.into_iter().filter_map(|(who, what)| Some((who, what?)));
            assert_eq!(found, Vec::from_iter(missing));
        }
    }

    #[test]
    fn whoever_is_signed_in_to_claude_code_pays_for_that_alone() {
        let ana = Account::new("ana@example.com", "");
        let claude = Plan {
            account: ana.clone(),
            ..plan(SignIn::Yes)
        };
        let all = with_claude(claude, &Config::default(), Err(NoList::Nobody));
        let accounts: Vec<_> = all.iter().map(|one| (&*one.vendor, one.account.clone())).collect();
        assert_eq!(
            accounts,
            [
                ("claude-code", ana),
                ("chatgpt", None),
                ("ollama", None),
                ("fake", None)
            ]
        );
    }

    #[test]
    fn ollama_needs_a_model_that_sees() {
        for (pulled, problem) in [
            (Err(NoList::Nobody), "Ollama does not answer at "),
            (Ok(&["llama3:8b"][..]), "Ollama has no model that takes pictures, "),
            (Ok(&["llama3:8b", "gemma3:4b"]), ""),
        ] {
            let all = providers(&Config::default(), pulled);
            let said = problem_of("ollama", &all).unwrap_or_default();
            assert!(
                said.starts_with(problem) && said.is_empty() == problem.is_empty(),
                "{said}"
            );
        }
    }
}
