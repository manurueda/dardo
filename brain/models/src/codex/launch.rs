//! The command line of a Codex that can only talk. Every tool, app, plugin
//! and MCP server it could turn on is off, or it is not run.

use std::collections::HashSet;
use std::time::Duration;

use dardo_kernel::ModelError;
use dardo_providers::{CHATGPT, Newer, Trouble};
use dardo_text::text::squash;
use futures_util::future::join;
use serde_json::{Value, json};

use super::newest::{Version, version};
use super::problem::{HAS_TOOLS, last_words, not_started, odd, stopped};
use crate::program::Program;

const LIMIT: Duration = Duration::from_secs(15);

/// The models of today bring a tool to start other agents, which no
/// `--disable` turns off. A Codex older than 0.145, of July 2026, does not know
/// this setting and is not run: what a ChatGPT plan has today needs a newer one.
const NO_AGENTS: [&str; 2] = ["-c", "agents.enabled=false"];
/// Turned off when this version has them: Codex does not start with a
/// `--disable` it does not know.
const FEATURES: [&str; 25] = [
    SHELL,
    "unified_exec",
    "apps",
    "plugins",
    "browser_use",
    "browser_use_external",
    "computer_use",
    "in_app_browser",
    "image_generation",
    "view_image",
    "multi_agent",
    "multi_agent_v2",
    "memories",
    "config_tools",
    "multi_env_copy_file",
    "hooks",
    "goals",
    "sleep_tool",
    "tool_suggest",
    "web_search_request",
    "web_search_cached",
    "standalone_web_search",
    "skill_mcp_dependency_install",
    "request_permissions_tool",
    // No tool: whoever has no connection waits with it until our own limit, and hears
    // nothing before that. Without it Codex says so after a few tries.
    "unbounded_connection_retries",
];
/// A Codex that cannot turn this off is not run.
const SHELL: &str = "shell_tool";

/// From this one on a thread can be started with nothing of Codex's own in it. The models of
/// an older one have tools that nothing turns off.
const ALONE_SINCE: &str = "0.179.0";
/// The oldest that Dardo runs. One before it keeps what was said and the picture of the screen in
/// a log of its own, for ten days.
const OLDEST: &str = "0.162.0";
/// From this one on it has `codex update`. The one before it at npm is 0.125.
const UPDATES_SINCE: &str = "0.128.0";

#[derive(Debug, Clone, PartialEq)]
pub struct Launch {
    pub args: Vec<String>,
    /// The user's MCP servers, all turned off.
    pub servers_off: Vec<String>,
    /// The app puts a newer one at the same path while Dardo runs.
    pub version: Version,
}

impl Launch {
    pub async fn locked_down(codex: &Program) -> Result<Launch, ModelError> {
        let (known, version) = join(features(codex), version(codex, LIMIT)).await;
        let version = version.map_err(not_started)?;
        if is_before(&version, OLDEST) {
            let why = format!("Dardo runs no Codex older than {OLDEST}");
            return Err(too_old(&why, codex, &version));
        }
        let known = known?;
        if !known.contains(SHELL) {
            let why = "this Codex CLI cannot turn off all its tools, so Dardo will not run it";
            return Err(too_old(why, codex, &version));
        }
        let switches = FEATURES.iter().filter(|f| known.contains(**f));
        let switches = switches.flat_map(|f| ["--disable", *f]);
        let off: Vec<&str> = NO_AGENTS.into_iter().chain(switches).collect();
        let servers_off = mcp_servers(codex, &off).await.ok_or_else(|| {
            odd(
                "could not list Codex MCP servers, so Dardo cannot turn them off",
                HAS_TOOLS,
            )
        })?;
        let mut args = vec!["app-server".to_owned()];
        args.extend(off.iter().map(|&a| a.to_owned()));
        args.extend(["-c".into(), "web_search=\"disabled\"".into()]);
        // The program that the user has Codex start after a turn is for turns of their own.
        args.extend(["-c".into(), "notify=[]".into()]);
        // So is the telemetry that they collect themselves: its events hold what was said and done.
        args.extend(["-c".into(), "otel.exporter=\"none\"".into()]);
        // Each version puts its own skills in the place of those of another that they are at work with.
        args.extend(["-c".into(), "skills.bundled.enabled=false".into()]);
        if !servers_off.is_empty() {
            args.extend(["-c".into(), turned_off(&servers_off)]);
        }
        Ok(Launch {
            args,
            servers_off,
            version,
        })
    }

    /// It said its version, and that is one that gives its models tools of its own.
    pub fn is_old(&self) -> bool {
        is_before(&self.version, ALONE_SINCE)
    }
}

/// Whether it said its version, and that is an older one.
fn is_before(version: &Version, since: &str) -> bool {
    let since = Version::of(since).expect("a test reads it");
    *version != Version::default() && *version < since
}

/// `why` is for the diary. The app brings a new Codex by itself. Any other, such as the one of npm or of Homebrew,
/// does so by its own command, if this version has it.
pub fn too_old(why: &str, codex: &Program, version: &Version) -> ModelError {
    let since = Version::of(UPDATES_SINCE).expect("a test reads it");
    let trouble = match codex.is_from_an_app() || *version < since {
        true => CHATGPT.too_old(),
        false => Trouble::TooOld {
            of: "Codex",
            newer: Newer::Command("codex update"),
        },
    };
    ModelError::other(format!("{why}. Update Codex (`codex --version`) and try again.")).means(trouble)
}

/// What this version can turn off. One that ends with an error says why itself, such as a
/// mistake in the user's settings, which no update would mend. But one that ends only with
/// `NO_AGENTS` does not know that yet, and counts as one that can turn off nothing.
async fn features(codex: &Program) -> Result<HashSet<String>, ModelError> {
    let list = async |off: &[&str]| codex.run(&[off, &["features", "list"]].concat(), LIMIT).await;
    let output = list(&NO_AGENTS).await.map_err(not_started)?;
    if !output.status.success() {
        if list(&[]).await.is_ok_and(|output| output.status.success()) {
            return Ok(HashSet::new());
        }
        let said = squash(&String::from_utf8_lossy(&output.stderr));
        return Err(stopped("", &last_words(&said), false));
    }
    let text = String::from_utf8_lossy(&output.stdout);
    let names = text.lines().filter_map(|l| l.split_whitespace().next());
    Ok(names.map(str::to_owned).collect())
}

/// Every server in the user's settings, those that are off too: only our own
/// override proves it. `None` when the list cannot be read in full. It is
/// asked with the same tools off, since the servers of a plugin are gone
/// then, and Codex does not start with an override for one it does not have.
async fn mcp_servers(codex: &Program, off: &[&str]) -> Option<Vec<String>> {
    let args = [off, &["mcp", "list", "--json"]].concat();
    let output = codex.run(&args, LIMIT).await.ok().filter(|o| o.status.success())?;
    names(&output.stdout)
}

fn names(json: &[u8]) -> Option<Vec<String>> {
    let servers: Vec<Value> = serde_json::from_slice(json).ok()?;
    servers
        .iter()
        .map(|s| s["name"].as_str().filter(|n| !n.is_empty()).map(str::to_owned))
        .collect()
}

/// All of them in one table: only there a name can have a dot or a space in it.
fn turned_off(servers: &[String]) -> String {
    let off = servers.iter().map(|name| format!("{}={{enabled=false}}", json!(name)));
    format!("mcp_servers={{{}}}", off.collect::<Vec<_>>().join(","))
}

#[cfg(all(test, unix))]
mod tests {
    use dardo_language::ENGLISH;

    use super::*;
    use crate::testing::{Stub, env, stand_still, until};

    async fn launch(settings: &str) -> (Result<Launch, String>, Stub) {
        let stub = Stub::codex("");
        stub.set(settings);
        let codex = super::super::find(&stub.env(), "").await.unwrap();
        (Launch::locked_down(&codex).await.map_err(|e| e.to_string()), stub)
    }

    #[tokio::test]
    async fn turns_off_every_tool_and_server_it_has() {
        let (launch, stub) = launch("").await;
        let launch = launch.unwrap();
        // "fast_mode" is no tool, and the plugin's server is gone with the plugins.
        let expected = "app-server -c agents.enabled=false --disable shell_tool --disable plugins \
                        --disable web_search_request --disable unbounded_connection_retries -c web_search=\"disabled\" \
                        -c notify=[] -c otel.exporter=\"none\" -c skills.bundled.enabled=false \
                        -c mcp_servers={\"demo-server\"={enabled=false},\"already_off\"={enabled=false}}";
        assert_eq!(launch.args.join(" "), expected);
        assert_eq!(launch.servers_off, ["demo-server", "already_off"]);
        let list = "-c agents.enabled=false --disable shell_tool --disable plugins --disable web_search_request \
                    --disable unbounded_connection_retries mcp list --json";
        assert_eq!(stub.seen("runs"), ["-c agents.enabled=false features list", list]);
    }

    #[tokio::test]
    async fn a_codex_that_cannot_be_locked_down_is_refused() {
        let unreadable = "could not list Codex MCP servers, so Dardo cannot turn them off";
        let old = "this Codex CLI cannot turn off all its tools, so Dardo will not run it. Update Codex";
        // As one of July 2026 says it.
        let knows_no_agents = "case \"$*\" in *agents.enabled*) echo 'Error: invalid type: boolean `false`, expected \
                               struct AgentRoleToml in `agents`' >&2; exit 1 ;; esac";
        for (settings, expected) in [
            ("features='plugins stable true'", old),
            (knows_no_agents, old),
            ("servers='Name  Command'", unreadable),
            ("servers_fail=1", unreadable),
        ] {
            let error = launch(settings).await.0.unwrap_err();
            assert!(error.starts_with(expected), "{settings}: {error}");
        }
    }

    #[tokio::test]
    async fn one_that_ends_with_an_error_says_why_itself() {
        for (said, told) in [
            ("", ""),
            (
                "Error: config.toml:3:1\\n  unknown field `modle`\\n",
                ": Error: config.toml:3:1 unknown field `modle`",
            ),
            (
                "Error: q8Zr2Lx9Wm4Tb7Vn3Kc6Yd1 is no key",
                ": Error: [redacted] is no key",
            ),
        ] {
            let settings = format!("case \"$*\" in *'features list') printf '{said}' >&2; exit 1 ;; esac");
            let error = launch(&settings).await.0.unwrap_err();
            assert_eq!(error, format!("the Codex CLI stopped{told}"));
        }
    }

    #[tokio::test(start_paused = true)]
    async fn one_that_does_not_run_is_not_told_that_it_is_old() {
        let stub = Stub::codex("");
        stub.set("sleep 60");
        let bin = stub.env().get("DARDO_CODEX_BIN").unwrap().to_owned();
        // It runs in the home folder, and this one has none.
        let homeless = env(&[("HOME", "/nowhere"), ("DARDO_CODEX_BIN", &bin)]);
        for (env, why) in [
            (stub.env(), "timed out"),
            (homeless, "No such file or directory (os error 2)"),
        ] {
            let codex = super::super::find(&env, "").await.unwrap();
            let error = Launch::locked_down(&codex).await.unwrap_err();
            assert_eq!(error.to_string(), format!("could not start the Codex CLI ({why})"));
        }
    }

    /// Else a busy computer would run one that is too old.
    #[tokio::test(start_paused = true)]
    async fn one_that_does_not_say_its_version_in_time_is_not_run() {
        let stub = Stub::codex("");
        stub.set("[ \"$*\" = --version ] && sleep 60");
        let codex = super::super::find(&stub.env(), "").await.unwrap();
        let clock = stand_still();
        let says_the_rest = async {
            until("it lists its tools", || !stub.seen("runs").is_empty()).await;
            // Until Dardo has read them.
            let pause = || std::thread::sleep(Duration::from_millis(200));
            tokio::task::spawn_blocking(pause).await.unwrap();
            drop(clock);
        };
        let (launch, ()) = join(Launch::locked_down(&codex), says_the_rest).await;
        assert_eq!(
            launch.unwrap_err().to_string(),
            "could not start the Codex CLI (timed out)"
        );
    }

    #[tokio::test]
    async fn the_oldest_that_is_run_is_known_by_its_version() {
        for (version, is_run) in [
            ("codex-cli 0.161.0", false),
            ("codex-cli 0.162.0-alpha.9", false),
            ("codex-cli 0.162.0", true),
            // Nobody is sent for a new one because of what is not known.
            ("no such option", true),
        ] {
            let launch = launch(&format!("version='{version}'")).await.0;
            let is_too_old = launch.is_err_and(|why| why.starts_with("Dardo runs no Codex older than 0.162.0. Update"));
            assert_eq!(is_too_old, !is_run, "{version}");
        }
    }

    /// Only the user knows where theirs is from, and Dardo names the one way that is theirs.
    #[tokio::test]
    async fn who_has_an_old_one_reads_how_they_get_the_new_one() {
        let page = "ChatGPT on this computer is too old for Dardo. Get the new one here: https://";
        let command = "Codex on this computer is too old for Dardo. Type “codex update” in a terminal.";
        let lacks_the_switches = "features='plugins stable true'";
        for (version, settings, alone) in [
            ("codex-cli 0.125.0", "", page),
            ("codex-cli 0.128.0", "", command),
            ("codex-cli 0.161.0", "", command),
            ("codex-cli 0.180.0", lacks_the_switches, command),
            // Nobody knows whether this one has the command.
            ("no such option", lacks_the_switches, page),
        ] {
            let stub = Stub::codex("");
            stub.set(&format!("version='{version}'\n{settings}"));
            let found = super::super::find(&stub.env(), "").await.unwrap();
            for (codex, expected) in [(found, alone), (stub.in_the_app(), page)] {
                let error = Launch::locked_down(&codex).await.unwrap_err();
                let told = error.told(ENGLISH);
                assert!(told.starts_with(expected), "{version}: {told}");
            }
        }
    }

    #[tokio::test]
    async fn an_old_one_is_known_by_its_version() {
        for (version, is_old) in [
            ("codex-cli 0.178.0", true),
            ("codex-cli 0.179.0-alpha.2", true),
            ("codex-cli 0.179.0", false),
            ("codex-cli 0.180.0-alpha.5.1", false),
            // Nobody is sent for a new one because of what is not known.
            ("no such option", false),
        ] {
            let launch = launch(&format!("version='{version}'")).await.0.unwrap();
            assert_eq!(launch.is_old(), is_old, "{version}");
        }
    }

    /// As people name them in the settings of Codex.
    #[test]
    fn a_server_of_any_name_is_turned_off() {
        let names = ["plain", "my.server", "with \"quotes\""].map(String::from);
        let off =
            r#"mcp_servers={"plain"={enabled=false},"my.server"={enabled=false},"with \"quotes\""={enabled=false}}"#;
        assert_eq!(turned_off(&names), off);
    }

    #[test]
    fn a_server_without_a_name_makes_the_list_unreadable() {
        for json in [
            "",
            "{}",
            r#"{"name": "x"}"#,
            r#"[{"enabled": true}]"#,
            r#"[{"name": 3}]"#,
            r#"["x"]"#,
        ] {
            assert_eq!(names(json.as_bytes()), None, "{json}");
        }
        assert_eq!(names(b"[]"), Some(vec![]));
    }
}
