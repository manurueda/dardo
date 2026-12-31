//! `chatgpt:` thinks on the user's ChatGPT plan, through their own Codex CLI.
//!
//! Codex runs as an app-server that is locked down (`launch`), and what thinks in it has
//! nothing of Codex's own: it can only write, and hand command lines to the one tool Dardo
//! offers it. They go through the same parser and safety gate as those of any other model.
//! In a conversation (`kept`) one thread takes many turns. For the planner, who sends the
//! whole prompt and context every time, each turn is a thread of its own. Codex saves none
//! of them.

mod choices;
mod kept;
mod launch;
mod newest;
mod problem;
#[cfg(test)]
mod real;
mod server;
mod thread;

use std::borrow::Cow;
use std::path::PathBuf;
use std::rc::Rc;

use async_stream::try_stream;
use dardo_kernel::config::{Chosen, Env};
use dardo_kernel::{Config, LimitsNow, Message, Model, ModelError, StreamTiming, Turn};
use dardo_providers::{CHATGPT, SignIn, Trouble, Where};
use dardo_text::text::strip;
use futures_util::future::LocalBoxFuture;
use futures_util::stream::LocalBoxStream;
use serde_json::{Value, json};
use tokio::sync::OnceCell;

use self::choices::Mind;
pub use self::choices::choices;
pub use self::kept::KeptChatGpt;
use self::launch::Launch;
use self::newest::newest;
use self::problem::{not_ready, odd};
use self::server::Server;
use self::thread::{Input, MAX_LINES, Said, TOOL, Thread};
use crate::program::{Program, Programs};
use crate::prompt::{images, said, system, transcript};

const SIGN_IN_HINT: &str = "Run `codex login` in Terminal and choose Sign in with ChatGPT.";
const SIGN_IN_APP: &str = "Open the ChatGPT app and sign in.";
pub const MISSING: &str = "Dardo found no Codex that it can trust. The ChatGPT app brings one (chatgpt.com/download): \
    get it and sign in there. Or install the Codex CLI (learn.chatgpt.com/docs/codex/cli) and run `codex login`. \
    For one in another place, set codex_bin / DARDO_CODEX_BIN to its absolute path.";

/// Where nobody is signed in: what they do in a terminal or, without one, in the app.
pub fn sign_in_hint(is: SignIn) -> &'static str {
    match is {
        SignIn::NoInItsApp => SIGN_IN_APP,
        _ => SIGN_IN_HINT,
    }
}

/// The user's Codex: the path they chose in the settings or in `DARDO_CODEX_BIN`,
/// otherwise the newest there is.
pub async fn find(env: &Env, codex_bin: &str) -> Option<Program> {
    let chosen = Some(codex_bin)
        .filter(|c| !c.is_empty())
        .or_else(|| env.get("DARDO_CODEX_BIN"));
    newest(&Programs::new(env), chosen).await
}

pub struct ChatGpt {
    name: String,
    /// Empty: the one that Dardo takes by itself.
    model: String,
    effort: String,
    choose_in: Where,
    env: Env,
    /// Their path to it, if they chose one.
    codex_bin: String,
    /// Empty and private. Codex works here and not in a project of the user.
    folder: PathBuf,
    found: OnceCell<(Program, Launch)>,
    limits: LimitsNow,
    chosen: Chosen,
}

impl ChatGpt {
    pub fn new(model: &str, config: &Config) -> ChatGpt {
        let model = if model == "default" { "" } else { model };
        ChatGpt {
            name: format!("chatgpt:{}", if model.is_empty() { "default" } else { model }),
            model: model.into(),
            effort: config.effort_of(&CHATGPT).unwrap_or_default().into(),
            choose_in: config.choose_in,
            env: config.env.clone(),
            codex_bin: config.codex_bin.clone(),
            folder: config.data_dir.join("chatgpt-workdir"),
            found: OnceCell::new(),
            limits: config.limits.clone(),
            chosen: config.chosen.clone(),
        }
    }

    async fn server(&self) -> Result<Rc<Server>, ModelError> {
        let (codex, launch) = self.found.get_or_try_init(|| self.find()).await?;
        private_folder(&self.folder).map_err(|e| {
            odd(
                &format!("could not create {}: {e}", self.folder.display()),
                &e.to_string(),
            )
        })?;
        Server::shared(codex, launch, &self.folder).await
    }

    async fn find(&self) -> Result<(Program, Launch), ModelError> {
        let codex = find(&self.env, &self.codex_bin).await;
        let codex = codex.ok_or_else(|| not_ready(MISSING, SignIn::NotInstalled))?;
        let launch = Launch::locked_down(&codex).await?;
        Ok((codex, launch))
    }

    /// `preamble` says where it is, and `instructions` what it is there for.
    async fn start(&self, preamble: &str, instructions: &str, tool: Option<Value>) -> Result<Thread, ModelError> {
        let server = self.server().await?;
        let mind = server.models().mind(&self.model, &self.effort, &self.chosen);
        let how = self.thread(preamble, instructions, tool, &mind);
        Thread::start(server, &how, mind).await
    }

    /// What a thread is started with.
    fn thread(&self, preamble: &str, instructions: &str, tool: Option<Value>, mind: &Mind) -> Value {
        let mut thread = json!({
            // Nothing of Codex's own, nor what the user set up in it for programming: no tool, no
            // skill, no word of their AGENTS.md. A Codex that does not know this goes on as if
            // nobody had said it (`Launch::is_old`).
            "isolatedDynamicTools": true,
            // It then wants both of these, and says the first one twice where there is no tool.
            "baseInstructions": preamble,
            "developerInstructions": instructions,
            "sandbox": "read-only",
            "approvalPolicy": "never",
            "ephemeral": true,
            // Its tool for files is always there, and without a place to work in it writes nothing.
            "environments": [],
            // The ChatGPT app writes there how long it thinks about programs.
            "config": {"web_search": "disabled", "model_reasoning_effort": mind.effort},
            "serviceName": "dardo",
            "cwd": self.folder,
        });
        if let Some(tool) = tool {
            thread["dynamicTools"] = json!([tool]);
        }
        if !mind.model.is_empty() {
            thread["model"] = mind.model.as_str().into();
        }
        thread
    }

    /// What comes next in the turn of that thread.
    async fn next(&self, thread: &mut Thread, timing: &StreamTiming) -> Result<Said, ModelError> {
        let said = thread.next(self.choose_in, timing).await;
        // What Codex asks again is not over.
        if !matches!(said, Ok(Said::Again(_))) {
            self.limits.another(&said);
        }
        said
    }

    /// Whether the plan of the user does not have the model of `thread`, and another one
    /// thinks from now on.
    fn takes_another(&self, thread: &Thread, why: &ModelError) -> bool {
        let is_refused = matches!(why.trouble(), Some(Trouble::NoModel { .. }));
        is_refused && thread.server.models().refuse(&thread.mind.model, &self.chosen)
    }
}

impl Model for ChatGpt {
    fn name(&self) -> &str {
        &self.name
    }

    /// Starts the app-server. Nothing of the user goes to it.
    fn warm(&self) -> LocalBoxFuture<'_, Result<(), ModelError>> {
        Box::pin(async { self.server().await.map(drop) })
    }

    fn stream<'a>(&'a self, turn: Turn<'a>) -> LocalBoxStream<'a, Result<String, ModelError>> {
        Box::pin(try_stream! {
            let begin = async || {
                let instructions = system(turn.messages);
                let mut thread = self.start(&preamble(), &instructions, Some(tool())).await?;
                thread.ask(input(turn.messages)).await?;
                Ok::<_, ModelError>(thread)
            };
            let mut thread = begin().await?;
            turn.timing.mark_headers();
            let (mut chat, mut called, mut is_other) = (String::new(), false, false);
            loop {
                let said = match self.next(&mut thread, turn.timing).await {
                    // Once: with a plan that has none of them it would go on for long.
                    Err(why) if !is_other && !called && self.takes_another(&thread, &why) => {
                        thread = begin().await?;
                        is_other = true;
                        continue;
                    }
                    said => said?,
                };
                match said {
                    Said::Lines(lines) => {
                        for line in lines {
                            turn.timing.mark_token();
                            called = true;
                            yield line + "\n";
                        }
                    }
                    Said::Text(text) => chat += &text,
                    Said::Again(_) => chat.clear(),
                    // The model may write its lines as text instead. After a
                    // call the text is only talk.
                    Said::End if !called && !strip(&chat).is_empty() => {
                        turn.timing.mark_token();
                        yield format!("{}\n", strip(&chat));
                        break;
                    }
                    Said::End if !called && thread.server.is_old() => Err(thread.no_words())?,
                    Said::End => break,
                }
            }
            turn.timing.mark_done();
        })
    }
}

fn private_folder(path: &PathBuf) -> std::io::Result<()> {
    let mut folder = std::fs::DirBuilder::new();
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut folder, 0o700);
    folder.recursive(true).create(path)
}

fn preamble() -> String {
    format!(
        "You are running inside Dardo through the Codex CLI. You have exactly one tool, {TOOL}. Deliver this turn's \
         command lines by calling {TOOL} once with all of them, then end your turn. Do not write the commands as chat \
         text and do not use any other tool."
    )
}

fn tool() -> Value {
    json!({
        "type": "function",
        "name": TOOL,
        "description": "Hand Dardo the next command lines to run on the user's Mac. Each string is one command in the \
            Dardo grammar from your instructions (for example: press cmd+t, click 412 230, type \"hello\", done \
            \"summary\"). Dardo checks every line with its safety gate before anything happens.",
        "inputSchema": {
            "type": "object",
            "properties": {
                "lines": {
                    "type": "array",
                    "items": {"type": "string"},
                    "minItems": 1,
                    "maxItems": MAX_LINES,
                    "description": "Command lines, in order, one command per string.",
                }
            },
            "required": ["lines"],
            "additionalProperties": false,
        },
    })
}

fn input(messages: &[Message]) -> Vec<Input<'_>> {
    let said: Vec<&Message> = said(messages).filter(|m| !m.content.is_empty()).collect();
    let text: Cow<str> = match said.as_slice() {
        [] => "Look at the screen and choose the next commands.".into(),
        [one] => one.content.as_str().into(),
        several => transcript(several.iter().copied()).into(),
    };
    Input::of(images(messages), text)
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use crate::codex::problem::HAS_TOOLS;
    use crate::testing::{Stub, counted, frame, reply_to, stand_still, text_of, until};
    use dardo_kernel::Role::{System, User};
    use dardo_kernel::model::Cause;
    use dardo_providers::{At, Kept, Trouble, find as row};
    use futures_util::future::join;
    use futures_util::{FutureExt, StreamExt};
    use std::time::Duration;

    const DONE: &str = r#"lines 7 c1 '["press cmd+t","done \"ok\""]'; chat 'All queued.'; finish"#;

    pub fn config(stub: &Stub) -> Config {
        let env = stub.env();
        Config {
            data_dir: env.home().join("data"),
            env,
            ..Config::default()
        }
    }

    pub fn model(stub: &Stub, model: &str) -> ChatGpt {
        ChatGpt::new(model, &config(stub))
    }

    /// The methods it was sent. That nobody reads a thread any more comes whenever it
    /// does.
    pub fn asked(stub: &Stub) -> Vec<String> {
        let messages = stub.messages();
        let methods = messages.iter().filter_map(|m| m["method"].as_str());
        methods
            .filter(|method| *method != "thread/unsubscribe")
            .map(str::to_owned)
            .collect()
    }

    pub fn sent(stub: &Stub, method: &str) -> Value {
        stub.messages().iter().find(|m| m["method"] == method).unwrap()["params"].clone()
    }

    async fn error(stub: &Stub, model: &ChatGpt) -> String {
        let error = reply_to(model, "go", &[], &StreamTiming::start()).await.unwrap_err();
        assert!(!error.to_string().is_empty(), "{:?}", stub.messages());
        error.to_string()
    }

    #[tokio::test(flavor = "local")]
    async fn plans_one_step_with_the_screenshot() {
        let usage = r#"{"inputTokens":1200,"cachedInputTokens":900,"outputTokens":30}"#;
        let usage = format!(r#"note thread/tokenUsage/updated '{{"tokenUsage":{{"last":{usage}}}}}'"#);
        let reasoning = r#"note item/started '{"item":{"type":"reasoning"}}'"#;
        let stub = Stub::codex(&format!("{reasoning}; {usage}; {DONE}"));
        let (codex, timing) = (model(&stub, ""), StreamTiming::start());
        assert_eq!(codex.name(), "chatgpt:default");
        let pieces = reply_to(&codex, "go", &[frame(64, 40)], &timing).await.unwrap();
        // The chat text after a call is not a command.
        assert_eq!(pieces, ["press cmd+t\n", "done \"ok\"\n"]);
        assert_eq!(counted(&timing), (Some(1200), Some(900), Some(30)));
        assert!(timing.headers() <= timing.first_token() && timing.first_token() <= timing.done());

        let start = [
            "initialize",
            "initialized",
            "account/read",
            "mcpServerStatus/list",
            "model/list",
            "config/read",
            "mcpServerStatus/list",
        ];
        assert_eq!(
            asked(&stub),
            [start.as_slice(), &["thread/start", "turn/start"]].concat()
        );
        let thread = sent(&stub, "thread/start");
        for (key, value) in [
            ("sandbox", json!("read-only")),
            ("approvalPolicy", json!("never")),
            ("ephemeral", json!(true)),
            ("environments", json!([])),
            ("isolatedDynamicTools", json!(true)),
            (
                "config",
                json!({"web_search": "disabled", "model_reasoning_effort": "low"}),
            ),
            ("dynamicTools", json!([tool()])),
            ("model", json!("gpt-6-luna")),
        ] {
            assert_eq!(thread[key], value, "{key}");
        }
        assert_eq!(thread["baseInstructions"], preamble());
        assert_eq!(thread["developerInstructions"], "SYS");
        assert_eq!(
            sent(&stub, "turn/start"),
            json!({
                "threadId": "thr_1",
                "input": [
                    {"type": "image", "url": "data:image/jpeg;base64,/9hqcGVn"},
                    {"type": "text", "text": "go", "text_elements": []},
                ],
                "effort": "low",
            })
        );
        let answers = stub
            .messages()
            .into_iter()
            .filter(|m| m["id"] == 7 && m["result"]["success"] == true);
        assert_eq!(answers.count(), 1);
    }

    /// The models that a thread was started with.
    pub fn minds(stub: &Stub) -> Vec<Value> {
        let threads = stub.messages().into_iter().filter(|m| m["method"] == "thread/start");
        threads.map(|thread| thread["params"]["model"].clone()).collect()
    }

    #[tokio::test(flavor = "local")]
    async fn whom_they_chose_thinks_and_as_much_as_they_want() {
        let stub = Stub::codex(DONE);
        for (chosen, effort, model, thinks) in [
            ("default", "high", "gpt-6-luna", "high"),
            ("gpt-6.3-astra", "low", "gpt-6.3-astra", "low"),
            // This one does not know that much.
            ("gpt-6.3-astra", "ultra", "gpt-6.3-astra", "low"),
        ] {
            let config = Config {
                codex_effort: effort.into(),
                ..config(&stub)
            };
            assert!(text_of(&ChatGpt::new(chosen, &config), &[]).await.contains("done"));
            let last = |method: &str| {
                let mut sent = stub.messages().into_iter().rev();
                sent.find(|m| m["method"] == method).unwrap()["params"].clone()
            };
            let (thread, turn) = (last("thread/start"), last("turn/start"));
            assert_eq!(thread["model"], model, "{chosen}");
            assert_eq!(thread["config"]["model_reasoning_effort"], thinks, "{chosen} {effort}");
            assert_eq!(turn["effort"], thinks, "{chosen} {effort}");
        }
        assert_eq!(asked(&stub).iter().filter(|it| *it == "model/list").count(), 1);
    }

    /// The judge of what is risky has little time, whatever they chose.
    #[tokio::test(flavor = "local")]
    async fn a_small_job_beside_it_thinks_little() {
        let stub = Stub::codex(DONE);
        // As the settings of 0.6.1 have it, and as the menu writes it since.
        let older = Config {
            codex_effort: "high".into(),
            ..config(&stub)
        };
        let mut chosen = config(&stub);
        let high = Kept {
            model: Some(String::new()),
            effort: "high".into(),
        };
        chosen.choose(&CHATGPT, &high);
        for mut config in [older, chosen] {
            for (is_quick, effort) in [(false, "high"), (true, "low")] {
                config.is_quick = is_quick;
                text_of(&ChatGpt::new("default", &config), &[]).await;
                let turn = stub.messages().into_iter().rfind(|m| m["method"] == "turn/start");
                assert_eq!(turn.unwrap()["params"]["effort"], effort);
            }
        }
    }

    /// OpenAI takes models away, and a plan does not have them all.
    #[tokio::test(flavor = "local")]
    async fn a_model_that_the_plan_does_not_have_gives_way_to_another() {
        let stub = Stub::codex(&format!("case $model in *sol) refused ;; *) {DONE} ;; esac"));
        let config = config(&stub);
        for threads in [&["gpt-5.6-sol", "gpt-6-luna"][..], &["gpt-6-luna"]] {
            let before = minds(&stub).len();
            let codex = ChatGpt::new("gpt-5.6-sol", &config);
            assert_eq!(text_of(&codex, &[]).await, "press cmd+t\ndone \"ok\"\n");
            assert_eq!(minds(&stub)[before..], *threads);
        }
        // Whoever shows it to them knows, and the list goes by it.
        let instead = config.chosen.instead_of("chatgpt", "gpt-5.6-sol").unwrap();
        assert_eq!(instead.name, "GPT-6 Luna");
        let ids = choices(&config).await.unwrap().into_iter().map(|choice| choice.id);
        assert_eq!(ids.collect::<Vec<_>>(), ["gpt-6-luna", "gpt-6.3-astra"]);
        assert_eq!(stub.seen("pids").len(), 1);
    }

    #[tokio::test(flavor = "local")]
    async fn it_gives_way_once_in_a_turn() {
        let stub = Stub::codex("refused");
        let config = config(&stub);
        let codex = ChatGpt::new("default", &config);
        let why = reply_to(&codex, "go", &[], &StreamTiming::start()).await.unwrap_err();
        assert!(matches!(why.trouble(), Some(Trouble::NoModel { .. })), "{why}");
        assert_eq!(minds(&stub), ["gpt-6-luna", "gpt-6.3-astra"]);
        // Nobody is left who was not asked, so the last one says it again.
        assert!(reply_to(&codex, "go", &[], &StreamTiming::start()).await.is_err());
        assert_eq!(minds(&stub)[2..], ["gpt-6.3-astra"]);
    }

    /// Their company runs its own, as Codex's settings say. It is asked as before.
    #[tokio::test(flavor = "local")]
    async fn whoever_has_somebody_else_in_codex_keeps_them() {
        let stub = Stub::codex(DONE);
        stub.set(r#"own='{"result":{"config":{"model":"ours","model_provider":"us"}}}'"#);
        assert!(text_of(&model(&stub, ""), &[]).await.contains("done"));
        assert_eq!(minds(&stub), ["ours"]);
        // A Codex that knows neither question.
        let stub = Stub::codex(DONE);
        stub.set(r#"models='{"error":{"code":-32601}}' own=$models"#);
        assert!(text_of(&model(&stub, ""), &[]).await.contains("done"));
        assert_eq!(minds(&stub), [Value::Null]);
    }

    #[tokio::test(flavor = "local")]
    async fn codex_works_in_an_empty_private_folder_without_keys() {
        use std::os::unix::fs::PermissionsExt;
        let stub = Stub::codex(DONE);
        text_of(&model(&stub, ""), &[]).await;
        let folder = PathBuf::from(&stub.seen("folder")[0]);
        assert!(folder.ends_with("data/chatgpt-workdir"), "{folder:?}");
        assert_eq!(folder.metadata().unwrap().permissions().mode() & 0o777, 0o700);
        assert_eq!(folder.read_dir().unwrap().count(), 0);
        assert!(
            !stub
                .seen("env")
                .iter()
                .any(|v| v.contains("sk-ant") || v.starts_with("DARDO"))
        );
    }

    #[tokio::test(flavor = "local")]
    async fn it_starts_ahead_and_one_process_serves_every_turn() {
        let stub = Stub::codex(DONE);
        model(&stub, "").warm().await.unwrap();
        assert!(!asked(&stub).contains(&"thread/start".into()));
        // A new model finds the one that runs.
        for _ in 0..3 {
            assert_eq!(text_of(&model(&stub, ""), &[]).await, "press cmd+t\ndone \"ok\"\n");
        }
        assert_eq!(stub.seen("pids").len(), 1);
    }

    #[tokio::test(flavor = "local", start_paused = true)]
    async fn another_command_line_gets_a_process_of_its_own() {
        let _clock = stand_still();
        let stub = Stub::codex(DONE);
        model(&stub, "").warm().await.unwrap();
        // Meanwhile the user added an MCP server.
        stub.set(r#"servers='[{"name":"new-server"}]' page='{"result":{"data":[]}}'"#);
        assert!(text_of(&model(&stub, ""), &[]).await.contains("done"));
        assert_eq!(stub.seen("pids").len(), 2);
        // The first one gets the time to end by itself.
        stub.wait_seen("ended", 1).await;
        stub.wait_gone(0).await;
    }

    /// The ChatGPT app has put a newer one in its place since. Its models are not those of
    /// the one that runs, and neither are the files beside it.
    #[tokio::test(flavor = "local", start_paused = true)]
    async fn one_that_was_brought_up_to_date_runs_from_the_next_conversation_on() {
        let _clock = stand_still();
        let stub = Stub::codex(DONE);
        for (version, processes) in [("0.180.0", 1), ("0.180.0", 1), ("0.181.0", 2)] {
            stub.set(&format!("version='codex-cli {version}'"));
            assert!(text_of(&model(&stub, ""), &[]).await.contains("done"));
            assert_eq!(stub.seen("pids").len(), processes, "{version}");
        }
        stub.wait_gone(0).await;
    }

    /// As it renews the sign-in of the user: its input has ended by then, and the new one is still to come.
    const RENEWS: &str = r#"is_at='echo > "$seen/renews"; wait_for renewed; echo > "$seen/saved"'"#;

    /// Killed then, it would sign them out of every Codex.
    #[tokio::test(flavor = "local", start_paused = true)]
    async fn one_that_gives_way_finishes_what_it_is_at() {
        let clock = stand_still();
        let stub = Stub::codex(DONE);
        stub.set(RENEWS);
        model(&stub, "").warm().await.unwrap();
        // Meanwhile the user added an MCP server.
        stub.set(r#"servers='[{"name":"new-server"}]' page='{"result":{"data":[]}}'"#);
        model(&stub, "").warm().await.unwrap();
        stub.wait_seen("renews", 1).await;
        drop(clock);
        // As long as Codex gives itself.
        tokio::time::sleep(Duration::from_secs(45)).await;
        let _clock = stand_still();
        stub.tell("renewed");
        stub.wait_seen("saved", 1).await;
        stub.wait_gone(0).await;
    }

    /// Dardo may be closed just then.
    #[test]
    fn it_finishes_when_this_program_ends_first_too() {
        let stub = Stub::codex(DONE);
        stub.set(RENEWS);
        let runtime = || {
            let mut runtime = tokio::runtime::Builder::new_current_thread();
            runtime
                .enable_all()
                .build_local(tokio::runtime::LocalOptions::default())
                .unwrap()
        };
        // The one that runs belongs to its thread, and is let go when that ends.
        std::thread::scope(|scope| {
            let dardo = scope.spawn(|| runtime().block_on(model(&stub, "").warm()).unwrap());
            dardo.join().unwrap();
        });
        stub.tell("renewed");
        runtime().block_on(stub.wait_seen("saved", 1));
    }

    #[tokio::test(flavor = "local")]
    async fn a_turn_during_the_start_waits_for_it() {
        let stub = Stub::codex(DONE);
        let (warming, planning) = (model(&stub, ""), model(&stub, ""));
        let (warm, text) = join(warming.warm(), text_of(&planning, &[])).await;
        assert!(warm.is_ok() && text.contains("done"));
        assert_eq!(stub.seen("pids").len(), 1);
    }

    #[tokio::test(flavor = "local", start_paused = true)]
    async fn a_start_that_is_given_up_leaves_no_process() {
        // The second one does not stop when its input ends, and has all the time that one gets.
        for program in ["cat > /dev/null", "sleep 60"] {
            let clock = stand_still();
            let stub = Stub::codex(DONE);
            stub.set(&format!(
                r#"case "$*" in app-server*) echo $$ >> "$seen/pids"; exec {program} ;; esac"#
            ));
            let codex = model(&stub, "");
            let mut warm = codex.warm();
            until("it starts", || {
                assert!((&mut warm).now_or_never().is_none());
                !stub.seen("pids").is_empty()
            })
            .await;
            drop((warm, clock));
            tokio::time::sleep(server::END_LIMIT + Duration::from_secs(1)).await;
            stub.wait_gone(0).await;
        }
    }

    #[tokio::test(flavor = "local")]
    async fn one_that_ends_during_the_start_says_why() {
        let stub = Stub::codex(DONE);
        stub.set(r#"case "$*" in app-server*) read -r line; echo broken >&2; exit 1 ;; esac"#);
        assert_eq!(error(&stub, &model(&stub, "")).await, "the Codex CLI stopped: broken");
    }

    #[tokio::test(flavor = "local")]
    async fn a_sign_in_works_without_restarting_the_brain() {
        let stub = Stub::codex(DONE);
        stub.set("account=null");
        let codex = model(&stub, "");
        for _ in 0..2 {
            assert_eq!(
                error(&stub, &codex).await,
                format!("the Codex CLI is not signed in. {SIGN_IN_HINT}")
            );
        }
        stub.set("");
        assert!(text_of(&codex, &[]).await.contains("done"));
        assert_eq!(stub.seen("pids").len(), 3, "a signed-out one is not kept");
        stub.wait_gone(0).await;
    }

    #[tokio::test(flavor = "local")]
    async fn a_codex_that_may_have_other_tools_gets_no_thread() {
        for (settings, expected) in [
            (
                r#"page='{"result":{"data":[{"name":"other","tools":{}}]}}'"#,
                r#"the Codex MCP server "other" is still on"#,
            ),
            (
                r#"page='{"result":{"data":[{"name":"demo-server","tools":{"send":{}}}]}}'"#,
                r#"the Codex MCP server "demo-server" is still on"#,
            ),
            (
                r#"page='{"error":{"code":-32601,"message":"unknown method"}}'"#,
                "could not confirm that Codex MCP servers are off (Codex mcpServerStatus/list failed: unknown method)",
            ),
            (
                "page='{\"result\":{}}'",
                "could not confirm that Codex MCP servers are off (unexpected answer)",
            ),
            (
                "last_page=$page",
                "could not confirm that Codex MCP servers are off (too many pages)",
            ),
        ] {
            let stub = Stub::codex(DONE);
            stub.set(settings);
            let codex = model(&stub, "");
            let error = reply_to(&codex, "go", &[], &StreamTiming::start()).await.unwrap_err();
            assert!(error.to_string().starts_with(expected), "{error}");
            let odd = Trouble::Odd {
                of: "ChatGPT",
                said: HAS_TOOLS.into(),
            };
            assert_eq!(error.trouble(), Some(&odd));
            assert!(!asked(&stub).contains(&"thread/start".into()));
        }
    }

    #[tokio::test(flavor = "local", start_paused = true)]
    async fn one_that_does_not_even_say_hello_is_slow() {
        let clock = stand_still();
        let stub = Stub::codex(DONE);
        // It hears all of it, and its output stays open.
        stub.set(r#"case "$*" in app-server*) echo $$ >> "$seen/pids"; while read -r line; do :; done; exit ;; esac"#);
        let (codex, timing) = (model(&stub, ""), StreamTiming::start());
        let time_passes = async {
            stub.wait_seen("pids", 1).await;
            drop(clock);
        };
        let (reply, ()) = join(reply_to(&codex, "go", &[], &timing), time_passes).await;
        let error = reply.unwrap_err();
        assert_eq!(error.to_string(), "the Codex CLI did not answer initialize in 30 s");
        let slow = Trouble::Slow {
            of: "ChatGPT",
            minutes: 1,
        };
        assert_eq!(error.trouble(), Some(&slow));
    }

    #[tokio::test(flavor = "local")]
    async fn any_other_tool_stops_the_step_and_codex() {
        let started = |item: &str| format!("note item/started '{{\"item\":{item}}}'");
        for (turn, what, answer) in [
            (
                started(r#"{"type":"commandExecution","command":"ls"}"#),
                "started a commandExecution step",
                None,
            ),
            (started(r#"{"type":"webSearch"}"#), "started a webSearch step", None),
            (
                started(r#"{"type":"dynamicToolCall","tool":"other"}"#),
                "started a dynamicToolCall step",
                None,
            ),
            (
                r#"ask 9 item/commandExecution/requestApproval '{"command":"rm"}'"#.into(),
                "asked for item/commandExecution/requestApproval",
                Some(json!({"result": {"decision": "cancel"}})),
            ),
            (
                r#"ask 9 execCommandApproval '{"command":"rm"}'"#.into(),
                "asked for execCommandApproval",
                Some(json!({"result": {"decision": "abort"}})),
            ),
            (
                r#"ask 9 item/tool/call '{"tool":"other","arguments":{"lines":["wait 1"]}}'"#.into(),
                "asked for item/tool/call",
                Some(json!({"error": {"code": -32601, "message": "not supported by Dardo"}})),
            ),
            (
                r#"ask 9 item/tool/call '{"tool":"dardo_commands","namespace":"mcp","arguments":{"lines":["wait 1"]}}'"#.into(),
                "asked for item/tool/call",
                Some(json!({"error": {"code": -32601, "message": "not supported by Dardo"}})),
            ),
        ] {
            let stub = Stub::codex(&turn);
            let error = error(&stub, &model(&stub, "")).await;
            assert_eq!(
                error,
                format!("Codex {what}, which Dardo does not allow; the step was stopped")
            );
            stub.wait_seen("messages", 10 + usize::from(answer.is_some())).await;
            assert_eq!(
                sent(&stub, "turn/interrupt"),
                json!({"threadId": "thr_1", "turnId": "U"})
            );
            if let Some(mut answer) = answer {
                answer["id"] = 9.into();
                assert!(stub.messages().contains(&answer), "{answer}");
            }
        }
    }

    #[tokio::test(flavor = "local")]
    async fn a_request_outside_the_turn_is_refused() {
        // For another thread, and after the turn.
        let ask = |id| {
            let call = r#"{"tool":"dardo_commands","arguments":{"lines":["press cmd+q"]}}"#;
            format!("ask {id} item/tool/call '{call}'")
        };
        let turn = format!(
            "thread=other; {}; thread=thr_1; {DONE}; wait_for end; {}",
            ask(8),
            ask(9)
        );
        let stub = Stub::codex(&turn);
        assert_eq!(text_of(&model(&stub, ""), &[]).await, "press cmd+t\ndone \"ok\"\n");
        stub.tell("end");
        // The start (7), the thread, the turn, the answer to the call, both refusals, and
        // that nobody reads the thread any more.
        stub.wait_seen("messages", 13).await;
        let left = stub
            .messages()
            .into_iter()
            .filter(|m| m["method"] == "thread/unsubscribe");
        let left: Vec<Value> = left.map(|m| m["params"].clone()).collect();
        assert_eq!(left, [json!({"threadId": "thr_1"})]);
        for id in [8, 9] {
            let refused = json!({"id": id, "error": {"code": -32601, "message": "not supported by Dardo"}});
            assert!(stub.messages().contains(&refused), "{id}");
        }
    }

    #[tokio::test(flavor = "local")]
    async fn text_counts_only_when_the_tool_was_not_called() {
        let retried = "error '{\"willRetry\":true,\"error\":{}}'";
        for (turn, expected) in [
            (
                r"chat 'press cmd'; chat '+t\n'; chat 'wait 5'; finish".into(),
                "press cmd+t\nwait 5\n",
            ),
            (
                format!("chat 'click 1'; note {retried}; chat 'wait 5'; finish"),
                "wait 5\n",
            ),
            ("chat ' '; finish".into(), ""),
            // Delivered twice, it runs once. A second call runs, also with the same line.
            (
                format!(
                    r#"lines 7 c1 '["press tab"]'; note {retried}; lines 8 c1 '["press tab"]'; lines 9 c2 '["press tab"]'; finish"#
                ),
                "press tab\npress tab\n",
            ),
        ] {
            let stub = Stub::codex(&turn);
            assert_eq!(text_of(&model(&stub, ""), &[]).await, expected, "{turn}");
        }
    }

    #[tokio::test(flavor = "local")]
    async fn a_failed_turn_says_why() {
        let failed = r#"'{"turn":{"status":"failed","error":{"message":"it broke off"}}}'"#;
        for (turn, expected) in [
            (
                r#"note error '{"error":{"message":"rate limited"}}'"#,
                "Codex error: rate limited",
            ),
            (
                &format!("note turn/completed {failed}"),
                "Codex turn failed: it broke off",
            ),
            (
                "for line in one two three four; do echo $line >&2; done; exit 1",
                "the Codex CLI stopped mid-turn: two | three | four",
            ),
            (
                "printf '%0500d' 7 >&2; exit 1",
                &format!("the Codex CLI stopped mid-turn: {:0400}", 7),
            ),
        ] {
            let stub = Stub::codex(turn);
            let error = error(&stub, &model(&stub, "")).await;
            assert!(error.starts_with(expected), "{error}");
        }
    }

    /// Its words count where it has some, however far it had come.
    #[tokio::test(flavor = "local")]
    async fn whoever_ends_before_the_first_word_has_not_broken_off_in_the_middle() {
        let ended = Trouble::Closed { of: "ChatGPT" };
        let no_room = Trouble::Odd {
            of: "ChatGPT",
            said: "no room on the disk".into(),
        };
        let says = "echo 'no room on the disk' >&2; exit 1";
        let line = r#"lines 7 c1 '["press cmd+t"]'"#;
        for (turn, trouble) in [
            ("exit 1", &ended),
            (&format!("{line}; exit 1"), &Trouble::BrokeOff { of: "ChatGPT" }),
            (says, &no_room),
            (&format!("{line}; {says}"), &no_room),
        ] {
            let stub = Stub::codex(turn);
            let reply = reply_to(&model(&stub, ""), "go", &[], &StreamTiming::start()).await;
            assert_eq!(reply.unwrap_err().trouble(), Some(trouble), "{turn}");
        }
        // The system stops it before it has said hello.
        let stub = Stub::codex(DONE);
        stub.set(r#"case "$*" in app-server*) exit 1 ;; esac"#);
        let error = model(&stub, "").warm().await.unwrap_err();
        assert_eq!(error.trouble(), Some(&ended));
    }

    #[tokio::test(flavor = "local")]
    async fn a_codex_that_stopped_is_started_again() {
        let stub = Stub::codex(&format!("[ $threads = 2 ] && exit 1; {DONE}"));
        let codex = model(&stub, "");
        assert!(text_of(&codex, &[]).await.contains("done"));
        assert_eq!(error(&stub, &codex).await, "the Codex CLI stopped mid-turn");
        assert!(text_of(&codex, &[]).await.contains("done"));
        assert_eq!(stub.seen("pids").len(), 2);
    }

    #[tokio::test(flavor = "local")]
    async fn two_turns_at_once_do_not_mix() {
        let stub = Stub::codex(
            r#"if [ $threads = 2 ]; then
                 for thread in thr_2 thr_1 thr_2; do chat "$thread "; done
                 for thread in thr_1 thr_2; do finish; done
               fi"#,
        );
        let codex = model(&stub, "");
        codex.warm().await.unwrap();
        let messages = [Message::new(System, "SYS"), Message::new(User, "go")];
        let (one, two) = (StreamTiming::start(), StreamTiming::start());
        let turn = |timing| Turn {
            messages: &messages,
            max_tokens: 800,
            timing,
        };
        // The second starts once the first is on its way.
        let mut first = codex.stream(turn(&one));
        while asked(&stub).len() < 9 {
            assert!(first.next().now_or_never().is_none());
            tokio::time::sleep(std::time::Duration::from_millis(2)).await;
        }
        let mut second = codex.stream(turn(&two));
        let (first, second) = join(first.next(), second.next()).await;
        let text = |piece: Option<Result<String, ModelError>>| piece.unwrap().unwrap();
        assert_eq!((text(first), text(second)), ("thr_1\n".into(), "thr_2 thr_2\n".into()));
    }

    #[tokio::test(flavor = "local")]
    async fn a_turn_that_is_given_up_or_late_is_interrupted() {
        let late = |seconds, minutes| Some((format!("the Codex turn took longer than {seconds} s"), minutes));
        for (effort, late) in [("", None), ("", late(90, 2)), ("high", late(300, 5))] {
            let stub = Stub::codex(r#"lines 7 c1 '["press cmd+t"]'"#);
            let config = Config {
                codex_effort: effort.into(),
                ..config(&stub)
            };
            let codex = ChatGpt::new("default", &config);
            let (timing, messages) = (StreamTiming::start(), [Message::new(User, "go")]);
            let turn = Turn {
                messages: &messages,
                max_tokens: 800,
                timing: &timing,
            };
            let mut reply = codex.stream(turn);
            assert_eq!(reply.next().await.unwrap().unwrap(), "press cmd+t\n");
            if let Some((why, minutes)) = late {
                tokio::time::pause();
                let error = reply.next().await.unwrap().unwrap_err();
                assert_eq!(error.to_string(), why);
                let slow = Trouble::Slow { of: "ChatGPT", minutes };
                assert_eq!(error.trouble(), Some(&slow));
                tokio::time::resume();
            }
            drop(reply);
            // The start (7), the thread, the turn, the answer to the call.
            stub.wait_seen("messages", 11).await;
            assert_eq!(asked(&stub).last().unwrap(), "turn/interrupt");
        }
    }

    #[tokio::test(flavor = "local")]
    async fn whoever_has_not_come_so_far_hears_what_comes_first() {
        let Some(At::Program(program)) = row("chatgpt").map(|plan| plan.at) else {
            panic!("a plan has a program");
        };
        let nowhere = Config {
            codex_bin: "/nonexistent/codex".into(),
            ..Config::default()
        };
        let stub = Stub::codex(DONE);
        stub.set("account=null");
        for (codex, says, trouble, cause) in [
            (
                ChatGpt::new("", &nowhere),
                MISSING,
                Trouble::NoProgram(program),
                Cause::Other,
            ),
            (
                model(&stub, ""),
                SIGN_IN_HINT,
                Trouble::NoSignIn(program),
                Cause::SignedOut,
            ),
        ] {
            let error = reply_to(&codex, "go", &[], &StreamTiming::start()).await.unwrap_err();
            assert!(error.to_string().ends_with(says), "{error}");
            assert_eq!((error.trouble(), error.cause), (Some(&trouble), cause));
        }
    }
}
