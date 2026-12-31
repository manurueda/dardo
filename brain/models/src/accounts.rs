//! Whose plan can be used here: what `dardo doctor` says about the agent
//! programs the user signed in to.
//!
//! Each program is asked through its own status command. What it prints can
//! hold part of a key, so only a category is kept, and whose plan it is for the
//! eyes of the user ([`Account`]).

use std::process::Output;
use std::time::Duration;

use dardo_kernel::{Account, Config};
use dardo_providers::{Provider, SignIn, Speaks};
use futures_util::future::join;

use crate::claude_process::{self, ClaudeCode, SetupError, signs_in};
use crate::codex;
use crate::first_model::Plans;
use crate::json::json_in;
use crate::program::Program;

const LIMIT: Duration = Duration::from_secs(5);

#[derive(Default)]
pub struct Report {
    /// One line for each program.
    pub programs: [String; 2],
    pub chatgpt: Plan,
    pub claude: Plan,
}

/// A plan of the user's that can run the model, through their own program.
#[derive(Debug, Clone, Default)]
pub struct Plan {
    /// Where the program is and whether they are signed in.
    pub state: String,
    /// What they have to do first. `None`: it works.
    pub fix: Option<String>,
    pub sign_in: SignIn,
    /// Who pays for the next request. `None`: nobody is signed in, or the program does not say who.
    pub account: Option<Account>,
}

impl Report {
    /// `provider`: a plan of the table.
    pub fn sign_in(&self, provider: &Provider) -> SignIn {
        match provider.speaks {
            Speaks::Codex => self.chatgpt.sign_in,
            _ => self.claude.sign_in,
        }
    }

    pub fn plans(&self) -> Plans {
        Plans {
            chatgpt: self.chatgpt.fix.is_none(),
            claude: self.claude.fix.is_none(),
        }
    }
}

/// Asks both at once.
pub async fn check(config: &Config) -> Report {
    let codex = codex::find(&config.env, &config.codex_bin).await;
    let codex = codex.ok_or(codex::MISSING.to_owned());
    let claude = ClaudeCode::new(&config.env).find().map_err(|e| e.to_string());
    // A login that only their settings know of, such as a key, is none here: it runs without them.
    let of_the_run = ["--setting-sources", "", "auth", "status"];
    let ((with_codex, _), (with_claude, account)) = join(
        status(codex.as_ref().ok(), &["login", "status"], of_codex),
        status(claude.as_ref().ok(), &of_the_run, of_claude),
    )
    .await;
    Report {
        programs: [
            line("ChatGPT (codex)", with_codex, "provider chatgpt: (no API key)"),
            line(
                "Claude (claude)",
                with_claude,
                "provider claude-code: (runs your own Claude Code CLI, no API key)",
            ),
        ],
        chatgpt: plan("Codex CLI", codex, with_codex, codex::sign_in_hint(with_codex)),
        claude: Plan {
            account,
            ..plan("Claude Code", claude, with_claude, claude_process::SIGN_IN_HINT)
        },
    }
}

/// Their browser opens, and this waits until they are done there. `provider`: a plan of the table.
pub async fn sign_in(provider: &Provider, config: &Config) -> Result<(), SetupError> {
    match provider.speaks {
        Speaks::ClaudeCode => ClaudeCode::new(&config.env).sign_in().await,
        Speaks::Codex => {
            let codex = codex::find(&config.env, &config.codex_bin).await;
            let codex = codex.ok_or(SetupError::NotFound)?;
            signs_in(&codex, &["login"]).await
        }
        _ => Err(SetupError::NotFound),
    }
}

/// Whether somebody is, and who.
type Found = (SignIn, Option<Account>);

/// `read` tells it from the output of a command that succeeded. Both fail when
/// nobody is signed in.
async fn status(program: Option<&Program>, args: &[&str], read: fn(&str) -> Found) -> Found {
    let Some(program) = program else {
        return (SignIn::NotInstalled, None);
    };
    // Claude Code may renew their login first. Stopped in the middle of that, it would sign
    // them out.
    let found = match program.run_to_its_end(args, LIMIT).await {
        Ok(output) if output.status.success() => read(&text_of(&output)),
        // Somebody ended it before it could say so.
        Ok(output) if output.status.code().is_none() => (SignIn::Unknown, None),
        Ok(_) => (SignIn::No, None),
        Err(_) => (SignIn::NoAnswer, None),
    };
    match found {
        (SignIn::No, _) => (program.signed_out(), None),
        found => found,
    }
}

fn text_of(output: &Output) -> String {
    [&output.stdout, &output.stderr]
        .map(|bytes| String::from_utf8_lossy(bytes))
        .join("\n")
}

fn of_codex(text: &str) -> Found {
    let text = text.to_lowercase();
    let state = if text.contains("not logged in") {
        SignIn::No
    } else if text.contains("chatgpt") {
        SignIn::Yes
    } else if text.contains("api key") {
        SignIn::WithApiKey
    } else {
        SignIn::Unknown
    };
    // It says no more than that.
    (state, None)
}

fn of_claude(text: &str) -> Found {
    let status = json_in(text).map(|(_, status)| status).unwrap_or_default();
    let word = |name: &str| status[name].as_str();
    // With a key it has no address.
    let account = || Account::new(word("email")?, word("orgId").unwrap_or_default());
    match status["loggedIn"].as_bool() {
        Some(true) => (SignIn::Yes, account()),
        Some(false) => (SignIn::No, None),
        None => (SignIn::Unknown, None),
    }
}

/// `route`: what the account is good for here.
fn line(account: &str, state: SignIn, route: &str) -> String {
    match state {
        SignIn::Yes => format!("{account}: signed in; use {route}"),
        SignIn::NoAnswer => format!("{account}: no answer within {} s", LIMIT.as_secs()),
        _ => format!("{account}: {}", state.words()),
    }
}

/// `program`: it, or how to get it. Whoever gives no clear answer may be signed
/// in: a busy computer is late with it, and nothing may wait for that. If they
/// are not, the first request says so.
fn plan(name: &str, program: Result<Program, String>, state: SignIn, sign_in: &str) -> Plan {
    let words = state.words();
    match program {
        Ok(program) => Plan {
            state: format!("{name} at {}, {words}", program.path().display()),
            fix: match state {
                SignIn::No | SignIn::NoInItsApp => Some(format!("{name}: {words}. {sign_in}")),
                _ => None,
            },
            sign_in: state,
            account: None,
        },
        Err(how_to_get_it) => Plan {
            state: format!("{name} {words}"),
            fix: Some(how_to_get_it),
            sign_in: state,
            account: None,
        },
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use crate::testing::{Stub, env, script, stand_still, until};
    use dardo_providers::find;
    use futures_util::FutureExt;
    use tempfile::TempDir;

    const ANA: &str = r#"echo '{"loggedIn": true, "email": "ana@example.com", "orgId": "1"}'"#;

    /// A home with these programs in it, chosen so that a real one is never
    /// found.
    fn home(programs: &[(&str, &str)]) -> (TempDir, Config) {
        let home = tempfile::tempdir().unwrap();
        let bin = home.path().join(".local/bin");
        for (name, body) in programs {
            script(&bin, name, body);
        }
        let path = |name| bin.join(name).to_str().unwrap().to_owned();
        let env = env(&[
            ("HOME", home.path().to_str().unwrap()),
            ("PATH", ""),
            ("DARDO_CODEX_BIN", &path("codex")),
            ("DARDO_CLAUDE_BIN", &path("claude")),
            ("ANTHROPIC_API_KEY", "sk-ant-test-not-real"),
        ]);
        (
            home,
            Config {
                env,
                ..Config::default()
            },
        )
    }

    #[tokio::test]
    async fn tells_who_is_signed_in_and_what_it_is_good_for() {
        let (home, config) = home(&[
            (
                "codex",
                r#"[ "$*" = "login status" ] && echo "Logged in using ChatGPT" >&2"#,
            ),
            (
                "claude",
                r#"[ "$*$ANTHROPIC_API_KEY" = "--setting-sources  auth status" ] || exit 9
                   echo 'a note'; echo '{"loggedIn": true, "subscriptionType": "max", "email": "ana@example.com"}'"#,
            ),
        ]);
        let report = check(&config).await;
        let expected = [
            "ChatGPT (codex): signed in; use provider chatgpt: (no API key)",
            "Claude (claude): signed in; use provider claude-code: (runs your own Claude Code CLI, no API key)",
        ];
        assert_eq!(report.programs, expected);
        let bin = home.path().join(".local/bin");
        let codex = format!("Codex CLI at {}, signed in", bin.join("codex").display());
        assert_eq!((report.chatgpt.state, report.chatgpt.fix), (codex, None));
        let claude = format!("Claude Code at {}, signed in", bin.join("claude").display());
        assert_eq!((report.claude.state, report.claude.fix), (claude, None));
        assert_eq!(report.claude.account, Account::new("ana@example.com", ""));
    }

    /// Each opens the browser by itself.
    #[tokio::test]
    async fn each_plan_has_its_own_way_to_sign_in() {
        let [chatgpt, claude, openai] = ["chatgpt", "claude-code", "openai"].map(|id| find(id).unwrap());
        let (_home, there) = home(&[
            ("codex", r#"[ "$*" = "login" ] || exit 9"#),
            ("claude", r#"[ "$*" = "auth login" ] || exit 9"#),
        ]);
        // They closed the page, or said no there.
        let (_other, nobody) = home(&[("codex", "echo ana@example.com; exit 1"), ("claude", "exit 1")]);
        let (_empty, none) = home(&[]);
        for plan in [chatgpt, claude] {
            assert_eq!(sign_in(plan, &there).await, Ok(()), "{}", plan.id);
            assert_eq!(
                sign_in(plan, &nobody).await,
                Err(SetupError::NobodySignedIn),
                "{}",
                plan.id
            );
            assert_eq!(sign_in(plan, &none).await, Err(SetupError::NotFound), "{}", plan.id);
        }
        // That one wants a key.
        assert_eq!(sign_in(openai, &there).await, Err(SetupError::NotFound));
    }

    /// What `dardo doctor` prints and what a page of the app says of it are these words.
    #[tokio::test]
    async fn only_the_one_who_shows_it_gets_the_address() {
        let (_home, config) = home(&[("claude", ANA)]);
        let report = check(&config).await;
        assert_eq!(report.claude.account.as_ref().unwrap().address(), "ana@example.com");
        let printed = format!("{:?} {:?} {config:?}", report.programs, report.claude);
        assert!(!printed.contains("example.com"), "{printed}");
    }

    #[tokio::test]
    async fn who_pays_is_known_only_when_the_program_says_so() {
        let bodies = [
            r#"echo '{"loggedIn": false, "email": "ana@example.com"}'; exit 1"#,
            r#"echo '{"loggedIn": true, "authMethod": "api_key"}'"#,
            r#"echo '{"loggedIn": true, "email": null}'"#,
            r#"echo '{"email": "ana@example.com"}'"#,
            "echo \"error: unknown command 'auth' for ana@example.com\" >&2; exit 1",
            "echo 'Logged in as ana@example.com'",
            "",
        ];
        for body in bodies {
            let (_home, config) = home(&[("claude", body)]);
            assert_eq!(check(&config).await.claude.account, None, "{body}");
        }
    }

    #[test]
    fn one_address_can_be_that_of_two_plans() {
        let whose = |company: &str| {
            of_claude(&format!(
                r#"{{"loggedIn": true, "email": "ana@example.com", "orgId": "{company}"}}"#
            ))
            .1
        };
        assert_eq!(whose("1"), whose("1"));
        assert_ne!(whose("1"), whose("2"));
    }

    #[tokio::test]
    async fn a_plan_that_cannot_work_says_what_to_do() {
        for (codex, words, fix) in [
            (
                Some("echo 'Logged in using ChatGPT'; exit 1"),
                ", not signed in",
                "Codex CLI: not signed in. Run `codex login`",
            ),
            (
                Some("echo 'Logged in using an API key - sk-***'"),
                "(not a ChatGPT plan)",
                "",
            ),
            (None, "Codex CLI not found", "Dardo found no Codex that it can trust."),
        ] {
            let programs: Vec<_> = codex.map(|body| ("codex", body)).into_iter().collect();
            let (_home, config) = home(&programs);
            let Plan { state, fix: found, .. } = check(&config).await.chatgpt;
            assert!(state.ends_with(words), "{state}");
            assert_eq!(found.is_some(), !fix.is_empty(), "{state}");
            assert!(found.unwrap_or_default().starts_with(fix));
        }
        let signs_in =
            "Claude Code: not signed in. Run `claude` once in Terminal and sign in with your Claude account.";
        for (claude, words, fix, sign_in) in [
            (
                Some(r#"echo '{"loggedIn": false}'"#),
                ", not signed in",
                signs_in,
                SignIn::No,
            ),
            // One that its settings sign in.
            (
                Some(r#"[ "$1$2" = --setting-sources ] && exit 1; echo '{"loggedIn": true}'"#),
                ", not signed in",
                signs_in,
                SignIn::No,
            ),
            (
                None,
                "Claude Code not found",
                "Dardo could not find a trusted Claude Code CLI.",
                SignIn::NotInstalled,
            ),
        ] {
            let programs: Vec<_> = claude.map(|body| ("claude", body)).into_iter().collect();
            let (_home, config) = home(&programs);
            let claude = check(&config).await.claude;
            assert!(claude.state.ends_with(words), "{}", claude.state);
            assert!(claude.fix.unwrap().starts_with(fix));
            assert_eq!(claude.sign_in, sign_in);
        }
    }

    #[tokio::test(start_paused = true)]
    async fn whoever_gives_no_clear_answer_may_be_signed_in() {
        for body in ["exec sleep 60", "echo hm", "kill -9 $$"] {
            let (_home, config) = home(&[("codex", body), ("claude", body)]);
            let report = check(&config).await;
            for plan in [&report.chatgpt, &report.claude] {
                assert!(plan.state.ends_with(", sign-in state unknown"), "{}", plan.state);
                assert_eq!(plan.fix, None, "{body}");
            }
            let both = Plans {
                chatgpt: true,
                claude: true,
            };
            assert_eq!(report.plans(), both, "{body}");
        }
    }

    #[tokio::test(start_paused = true)]
    async fn one_that_hangs_does_not_hold_up_the_others() {
        // It leaves a child that holds the pipe.
        let (_home, config) = home(&[("codex", "sleep 60 & wait"), ("claude", "exec sleep 60")]);
        let start = tokio::time::Instant::now();
        let report = check(&config).await;
        let lines = [
            "ChatGPT (codex): no answer within 5 s",
            "Claude (claude): no answer within 5 s",
        ];
        assert_eq!(report.programs[..2], lines);
        assert!(start.elapsed() < LIMIT * 2);
    }

    /// Claude Code may renew their login while it looks. Killed before it has written the
    /// new one down, it signed them out.
    #[tokio::test(start_paused = true)]
    async fn whoever_looks_comes_to_its_end() {
        let renews = "until [ -e renewed ]; do sleep 0.01; done; echo > saved";
        for waits_for_it in [true, false] {
            let (home, config) = home(&[("claude", renews)]);
            let looks = check(&config);
            if waits_for_it {
                assert_eq!(looks.await.claude.sign_in, SignIn::NoAnswer);
            } else {
                assert!(looks.now_or_never().is_none());
            }
            let _clock = stand_still();
            std::fs::write(home.path().join("renewed"), "").unwrap();
            until("it is saved", || home.path().join("saved").exists()).await;
        }
    }

    /// Theirs is inside the ChatGPT app, and `codex login` is no word for their terminal.
    #[tokio::test]
    async fn whoever_has_only_the_app_is_sent_to_it() {
        let stub = Stub::codex("");
        let codex = stub.in_the_app();
        let terminal = "Codex CLI: not signed in. Run `codex login` in Terminal and choose Sign in with ChatGPT.";
        for settings in ["login='Not logged in'; login_fail=1", "login='Not logged in'"] {
            stub.set(settings);
            let of = async |codex: Program| {
                let (sign_in, _) = status(Some(&codex), &["login", "status"], of_codex).await;
                let hint = codex::sign_in_hint(sign_in);
                plan("Codex CLI", Ok(codex), sign_in, hint).fix.unwrap()
            };
            let alone = codex::find(&stub.env(), "").await.unwrap();
            assert_eq!(of(alone).await, terminal);
            let app = "Codex CLI: not signed in. Open the ChatGPT app and sign in.";
            assert_eq!(of(codex.clone()).await, app);
        }
    }

    #[test]
    fn keeps_only_a_category_of_the_output() {
        for (text, expected) in [
            (r#"{"loggedIn": true}"#, SignIn::Yes),
            (r#"{"loggedIn": false}"#, SignIn::No),
            (r#"{"loggedIn": "yes"}"#, SignIn::Unknown),
            ("not json", SignIn::Unknown),
        ] {
            assert_eq!(of_claude(text), (expected, None), "{text}");
        }
        assert_eq!(of_codex("Not logged in to ChatGPT"), (SignIn::No, None));
        assert_eq!(line("X", SignIn::NotInstalled, "it"), "X: not found");
    }
}
