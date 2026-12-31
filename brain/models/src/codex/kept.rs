//! ChatGPT as a conversation: one thread of Codex that takes several turns. What was said
//! stays in it, so a turn says only what is new.

use std::borrow::Cow;
use std::rc::Rc;

use async_stream::try_stream;
use dardo_kernel::model::{Space, System};
use dardo_kernel::{Conversation, Frame, Message, ModelError, Role, StreamTiming};
use futures_util::future::LocalBoxFuture;
use futures_util::stream::LocalBoxStream;

use super::ChatGpt;
use super::thread::{Input, Said, Thread};
use crate::prompt::transcript;

/// Before the instructions.
const PREAMBLE: &str = "You are running inside Dardo through the Codex CLI. You have no tool here. What you write \
                        goes to Dardo as it is, so write only what your instructions ask for.";

/// The same for a model that Codex gives tools and rules of its own all the same. It went for
/// those tools in one of two orders, and at the end it had not written a word.
const IN_AN_OLD_ONE: &str = "\n\nCodex shows you tools such as exec, wait and request_user_input, and maybe rules from \
                             an AGENTS.md. They are for programming and do nothing here. Never call one of them: answer \
                             at once, in text.";

/// The thread is kept until it has taken its share of turns, a turn failed, or its
/// instructions are not the ones it has. Then a new one takes its place, and so it does
/// when the plan of the user does not have the model that thinks in it. In the same one
/// Codex would tell the other model to follow Codex's own instructions.
pub struct KeptChatGpt {
    codex: ChatGpt,
    space: Space,
    system: System,
    share: u32,
    thread: Option<Thread>,
    /// The instructions that it has: it gets them when it starts.
    told: String,
    /// What was said in it.
    said: Vec<Message>,
}

impl KeptChatGpt {
    /// `system` says what its instructions are now. `share` is how many turns a thread
    /// takes: each screenshot stays in it.
    pub fn new(codex: ChatGpt, space: Space, system: System, share: u32) -> KeptChatGpt {
        KeptChatGpt {
            codex,
            space,
            system,
            share,
            thread: None,
            told: String::new(),
            said: vec![],
        }
    }
}

async fn start(codex: &ChatGpt, told: &str) -> Result<Thread, ModelError> {
    let is_old = codex.server().await?.is_old();
    let more = if is_old { IN_AN_OLD_ONE } else { "" };
    codex.start(&(PREAMBLE.to_owned() + more), told, None).await
}

impl Conversation for KeptChatGpt {
    fn name(&self) -> &str {
        &self.codex.name
    }

    fn space(&self) -> Space {
        self.space
    }

    /// Each turn counts against the limits of the plan.
    fn reads_ahead(&self) -> bool {
        false
    }

    fn ready(&mut self) -> LocalBoxFuture<'_, Result<bool, ModelError>> {
        Box::pin(async move {
            let system = (self.system)(self.space);
            if system != self.told {
                (self.thread, self.told) = (None, system);
            }
            if let Some(thread) = &mut self.thread
                && !(thread.ready().await && thread.turns < self.share)
            {
                self.thread = None;
            }
            let turns = match &self.thread {
                Some(thread) => thread.turns,
                None => {
                    let new = start(&self.codex, &self.told).await?;
                    self.said.clear();
                    self.thread.insert(new).turns
                }
            };
            Ok(turns == 0)
        })
    }

    fn ask<'a>(
        &'a mut self,
        text: &'a str,
        images: &'a [Rc<Frame>],
        timing: &'a StreamTiming,
    ) -> LocalBoxStream<'a, Result<String, ModelError>> {
        let KeptChatGpt {
            codex,
            thread,
            told,
            said,
            ..
        } = self;
        Box::pin(try_stream! {
            let mut here = thread
                .as_mut()
                .ok_or_else(|| ModelError::other("the Codex thread has not started"))?;
            said.push(Message::new(Role::User, text));
            here.ask(Input::of(images, text)).await?;
            timing.mark_headers();
            let (mut answer, mut is_other) = (String::new(), false);
            loop {
                let is_empty = answer.trim().is_empty();
                let next = match codex.next(here, timing).await {
                    // Once: with a plan that has none of them it would go on for long.
                    Err(why) if !is_other && is_empty && codex.takes_another(here, &why) => {
                        is_other = true;
                        here = thread.insert(start(codex, told).await?);
                        let all = match &said[..] {
                            [_] => Cow::from(text),
                            all => transcript(all).into(),
                        };
                        here.ask(Input::of(images, all)).await?;
                        continue;
                    }
                    next => next?,
                };
                match next {
                    Said::Text(text) => {
                        answer += &text;
                        timing.mark_token();
                        yield text;
                    }
                    // What was handed on may be done already, and the two in one would
                    // be other commands.
                    Said::Again(why) if !is_empty => Err(why)?,
                    // It was offered no tool, so there are no lines.
                    Said::Again(_) | Said::Lines(_) => {}
                    Said::End => break,
                }
            }
            if answer.trim().is_empty() {
                Err(here.no_words())?;
            }
            said.push(Message::new(Role::Assistant, answer));
            timing.mark_done();
        })
    }
}

#[cfg(all(test, unix))]
mod tests {
    use std::cell::RefCell;

    use dardo_kernel::UsedUp;
    use dardo_providers::Trouble;
    use futures_util::future::join;
    use futures_util::{FutureExt, StreamExt, TryStreamExt};
    use serde_json::json;

    use super::*;
    use crate::codex::problem::odd;
    use crate::codex::tests::{asked, minds, model, sent};
    use crate::codex::thread::INTERRUPT_LIMIT;
    use crate::testing::{Stub, frame, reply_to, stand_still, until};

    /// It says in which thread it is, and what is asked with "long" goes on until it is
    /// interrupted.
    const ANSWER: &str = r#"chat "$thread"; case "$line" in *long*) interrupted ;; *) finish ;; esac"#;

    fn kept(stub: &Stub, share: u32) -> KeptChatGpt {
        KeptChatGpt::new(model(stub, ""), Space::Pixels, Box::new(|_| "SYS".into()), share)
    }

    async fn ask(kept: &mut KeptChatGpt, text: &str) -> Result<String, ModelError> {
        kept.ask(text, &[], &StreamTiming::start()).try_collect().await
    }

    /// How often it was asked for `method`.
    fn count(stub: &Stub, method: &str) -> usize {
        asked(stub).iter().filter(|asked| *asked == method).count()
    }

    #[tokio::test(flavor = "local")]
    async fn it_is_told_once_who_it_is_and_then_only_what_is_new() {
        let stub = Stub::codex(r#"chat "one "; chat "two"; finish"#);
        let mut kept = kept(&stub, 9);
        assert_eq!((kept.name(), kept.reads_ahead()), ("chatgpt:default", false));
        assert_eq!(kept.ready().await, Ok(true));
        let timing = StreamTiming::start();
        let reply: Vec<_> = kept.ask("go", &[frame(64, 40)], &timing).collect().await;
        assert_eq!(reply, [Ok("one ".into()), Ok("two".into())], "as it is written");
        assert!(timing.headers() <= timing.first_token() && timing.first_token() <= timing.done());

        let thread = sent(&stub, "thread/start");
        assert_eq!(thread["baseInstructions"], PREAMBLE);
        assert_eq!(thread["developerInstructions"], "SYS");
        assert_eq!(
            (&thread["dynamicTools"], &thread["ephemeral"]),
            (&json!(null), &json!(true))
        );
        let turn = json!({
            "threadId": "thr_1",
            "input": [
                {"type": "image", "url": "data:image/jpeg;base64,/9hqcGVn"},
                {"type": "text", "text": "go", "text_elements": []},
            ],
            "effort": "low",
        });
        assert_eq!(sent(&stub, "turn/start"), turn);

        assert_eq!(kept.ready().await, Ok(false));
        ask(&mut kept, "and on").await.unwrap();
        let last = stub.messages().pop().unwrap()["params"].clone();
        let new = json!([{"type": "text", "text": "and on", "text_elements": []}]);
        assert_eq!((&last["threadId"], &last["input"]), (&json!("thr_1"), &new));
        assert_eq!(count(&stub, "thread/start"), 1);
    }

    /// Its model has tools that nobody gave it. They are named to it, and if it goes for them
    /// all the same the user reads what helps: a new ChatGPT, and no other words.
    #[tokio::test(flavor = "local")]
    async fn an_old_codex_is_what_has_to_change() {
        let too_old = |why: &ModelError| matches!(why.trouble(), Some(Trouble::TooOld { .. }));
        for (version, is_old) in [("0.154.0", true), ("0.180.0", false)] {
            let stub = Stub::codex("finish");
            stub.set(&format!("version='codex-cli {version}'"));
            let mut kept = kept(&stub, 9);
            kept.ready().await.unwrap();
            let why = ask(&mut kept, "go").await.unwrap_err();
            assert_eq!(too_old(&why), is_old, "{version}: {why}");
            let thread = sent(&stub, "thread/start");
            let names_them = thread["baseInstructions"].as_str().unwrap().contains("exec, wait");
            assert_eq!(names_them, is_old, "{version}");
            // The planner's threads too.
            let said = reply_to(&model(&stub, ""), "go", &[], &StreamTiming::start()).await;
            assert_eq!(said.is_err_and(|why| too_old(&why)), is_old, "{version}");
        }
    }

    /// Whoever got a new one has nothing more to do here.
    #[tokio::test(flavor = "local")]
    async fn it_goes_on_once_codex_is_new_enough() {
        let stub = Stub::codex(ANSWER);
        stub.set("version='codex-cli 0.147.0'");
        let mut kept = kept(&stub, 9);
        for _ in 0..2 {
            let why = kept.ready().await.unwrap_err();
            assert!(matches!(why.trouble(), Some(Trouble::TooOld { .. })), "{why}");
        }
        assert!(stub.seen("pids").is_empty(), "it was not started");
        stub.set("version='codex-cli 0.180.0'");
        assert_eq!(kept.ready().await, Ok(true));
        ask(&mut kept, "go").await.unwrap();
    }

    #[tokio::test(flavor = "local")]
    async fn a_thread_takes_its_share_of_turns() {
        let stub = Stub::codex(ANSWER);
        let mut kept = kept(&stub, 2);
        for (remembers_nothing, thread) in [(true, "thr_1"), (false, "thr_1"), (true, "thr_2")] {
            assert_eq!(kept.ready().await, Ok(remembers_nothing));
            assert_eq!(ask(&mut kept, "go").await.unwrap(), thread);
        }
        assert_eq!(stub.seen("pids").len(), 1);
    }

    /// The model went away between two turns of one task. The next one has to know what
    /// it is about, and not to hear it as an answer of its own.
    #[tokio::test(flavor = "local")]
    async fn another_model_goes_on_with_all_that_was_said() {
        let gone = "[ -e \"$seen/gone\" ] && [ $model = gpt-5.6-sol ]";
        let stub = Stub::codex(&format!("if {gone}; then refused; else {ANSWER}; fi"));
        let codex = model(&stub, "gpt-5.6-sol");
        let mut kept = KeptChatGpt::new(codex, Space::Pixels, Box::new(|_| "SYS".into()), 9);
        for (text, begins, answer) in [
            ("one", true, "thr_1"),
            ("two", false, "thr_2"),
            ("three", false, "thr_2"),
        ] {
            assert_eq!(kept.ready().await, Ok(begins), "{text}");
            assert_eq!(ask(&mut kept, text).await.unwrap(), answer);
            stub.tell("gone");
        }
        assert_eq!(minds(&stub), ["gpt-5.6-sol", "gpt-6-luna"]);
        let turns = stub.messages().into_iter().filter(|m| m["method"] == "turn/start");
        let texts: Vec<_> = turns.map(|m| m["params"]["input"][0]["text"].clone()).collect();
        let all = "[user]\none\n\n[assistant]\nthr_1\n\n[user]\ntwo";
        assert_eq!(texts, ["one", "two", all, "three"]);
    }

    #[tokio::test(flavor = "local")]
    async fn new_instructions_reach_it_before_the_next_turn() {
        let stub = Stub::codex(ANSWER);
        let words = Rc::new(RefCell::new("SYS"));
        let now = words.clone();
        let system = move |_| now.borrow().to_string();
        let mut kept = KeptChatGpt::new(model(&stub, ""), Space::Pixels, Box::new(system), 9);
        for (instructions, remembers_nothing) in [("SYS", true), ("SYS", false), ("NEW", true)] {
            words.replace(instructions);
            assert_eq!(kept.ready().await, Ok(remembers_nothing));
            ask(&mut kept, "go").await.unwrap();
        }
        let threads = stub.messages().into_iter().filter(|m| m["method"] == "thread/start");
        let told: Vec<_> = threads.map(|m| m["params"]["developerInstructions"].clone()).collect();
        assert_eq!(told, ["SYS", "NEW"]);
    }

    #[tokio::test(flavor = "local")]
    async fn a_dropped_reply_is_interrupted_and_remembered() {
        let stub = Stub::codex(ANSWER);
        let mut kept = kept(&stub, 3);
        kept.ready().await.unwrap();
        let timing = StreamTiming::start();
        let first = kept.ask("a long one", &[], &timing).next().await;
        assert_eq!(first, Some(Ok("thr_1".into())));
        // Whoever gets it ready may be cancelled too.
        let _ = kept.ready().now_or_never();
        assert_eq!(kept.ready().await, Ok(false));
        assert_eq!(
            sent(&stub, "turn/interrupt"),
            json!({"threadId": "thr_1", "turnId": "U"})
        );
        // Nobody waited until Codex took this one.
        assert!(kept.ask("a long one", &[], &timing).next().now_or_never().is_none());
        assert_eq!(kept.ready().await, Ok(false));
        assert_eq!(ask(&mut kept, "go").await.unwrap(), "thr_1");
        assert_eq!((count(&stub, "turn/interrupt"), count(&stub, "thread/start")), (2, 1));
        assert_eq!(kept.ready().await, Ok(true), "those turns are of its share");
    }

    #[tokio::test(flavor = "local", start_paused = true)]
    async fn a_thread_that_does_not_end_its_turn_gives_way_to_another() {
        let _clock = stand_still();
        let stub = Stub::codex(r#"chat "$thread"; [ $threads = 1 ] || finish"#);
        let mut kept = kept(&stub, 9);
        kept.ready().await.unwrap();
        kept.ask("go", &[], &StreamTiming::start()).next().await;
        let later = async {
            // The start (7), the thread, the turn.
            stub.wait_seen("messages", 10).await;
            tokio::time::advance(2 * INTERRUPT_LIMIT).await;
        };
        assert_eq!(join(kept.ready(), later).await.0, Ok(true));
        assert_eq!(ask(&mut kept, "go").await.unwrap(), "thr_2");
    }

    #[tokio::test(flavor = "local")]
    async fn what_somebody_has_read_is_not_taken_back() {
        let again = r#"note error '{"willRetry":true,"error":{"message":"it broke off"}}'"#;
        for (turn, expected) in [
            (format!("{again}; chat one; finish"), vec![Ok("one".into())]),
            (
                format!("chat one; {again}; chat one; finish"),
                vec![Ok("one".into()), Err(odd("Codex error: it broke off", "it broke off"))],
            ),
            (
                "chat ' '; finish".into(),
                vec![Ok(" ".into()), Err(ModelError::refused(None))],
            ),
        ] {
            let stub = Stub::codex(&turn);
            let mut kept = kept(&stub, 9);
            kept.ready().await.unwrap();
            let reply: Vec<_> = kept.ask("go", &[], &StreamTiming::start()).collect().await;
            assert_eq!(reply, expected, "{turn}");
        }
    }

    #[tokio::test(flavor = "local")]
    async fn each_message_of_a_turn_has_lines_of_its_own() {
        let piece = |item: &str, text: &str| {
            format!(r#"note item/agentMessage/delta '{{"itemId":"{item}","delta":"{text}"}}'"#)
        };
        let pieces = [piece("a", "press "), piece("a", "tab"), piece("b", "DONE")];
        let stub = Stub::codex(&(pieces.join("; ") + "; finish"));
        let mut kept = kept(&stub, 9);
        kept.ready().await.unwrap();
        assert_eq!(ask(&mut kept, "go").await.unwrap(), "press tab\nDONE");
    }

    #[tokio::test(flavor = "local")]
    async fn a_plan_that_is_used_up_says_until_when() {
        let full = r#"{"usedPercent":100,"windowDurationMins":300,"resetsAt":'$(($(date +%s) + 7200))'}"#;
        let failed = r#"{"message":"You have hit your usage limit.","codexErrorInfo":"usageLimitExceeded"}"#;
        let failed = format!(r#"note turn/completed '{{"turn":{{"status":"failed","error":{failed}}}}}'"#);
        let stub = Stub::codex(&format!(r#"if [ -e "$seen/more" ]; then {ANSWER}; else {failed}; fi"#));
        stub.set(&format!(
            r#"limits='{{"result":{{"rateLimits":{{"primary":{full}}}}}}}'"#
        ));
        let mut kept = kept(&stub, 9);
        let limits = kept.codex.limits.clone();
        kept.ready().await.unwrap();
        let e = ask(&mut kept, "go").await.unwrap_err();
        assert_eq!(e.to_string(), "Codex turn failed: You have hit your usage limit.");
        let Some(&Trouble::NoMore {
            of: "ChatGPT",
            wait: wait @ Some(seconds),
        }) = e.trouble()
        else {
            panic!("{e:?}");
        };
        assert!((7100..=7200).contains(&seconds), "{seconds}");
        let chatgpt = UsedUp::Other { of: "ChatGPT", wait };
        assert_eq!(limits.last_question().used_up, Some(chatgpt));
        stub.tell("more");
        // It is asked anew then, and by another one: they may have signed in to another account.
        assert_eq!(kept.ready().await, Ok(true));
        assert_eq!(ask(&mut kept, "go").await.unwrap(), "thr_1");
        assert_eq!(limits.last_question().used_up, None);
    }

    #[tokio::test(flavor = "local")]
    async fn a_codex_that_stopped_is_started_again() {
        let stub = Stub::codex(&format!(
            "[ -e \"$seen/ends\" ] && exit 1; {ANSWER}; wait_for go; exit 1"
        ));
        let mut kept = kept(&stub, 9);
        kept.ready().await.unwrap();
        assert_eq!(ask(&mut kept, "go").await.unwrap(), "thr_1");
        // Between two turns.
        let server = kept.thread.as_ref().unwrap().server.clone();
        stub.tell("go");
        until("it stops", || server.has_stopped()).await;
        assert_eq!(kept.ready().await, Ok(true));
        // In the middle of one.
        stub.tell("ends");
        let e = ask(&mut kept, "go").await.unwrap_err();
        assert_eq!(e.to_string(), "the Codex CLI stopped mid-turn");
        assert_eq!(kept.ready().await, Ok(true));
        assert_eq!(stub.seen("pids").len(), 3);
    }

    /// What Codex says for whoever signed in to another account while it runs, and for whoever has used up the one that it has.
    /// It reads the file of the sign-in at its start, and later only for the same account.
    const REFUSED: [&str; 2] = [
        r#""message":"Your access token could not be refreshed because you have since logged out or signed in to another account. Please sign in again.","codexErrorInfo":"unauthorized""#,
        r#""message":"You have hit your usage limit.","codexErrorInfo":"usageLimitExceeded""#,
    ];

    /// It answers those who were `new` at its start, and refuses the others.
    fn of_two_accounts(refusal: &str) -> Stub {
        let failed = format!(r#"note turn/completed '{{"turn":{{"status":"failed","error":{{{refusal}}}}}}}'"#);
        let stub = Stub::codex(&format!(r#"if [ "$who" = new ]; then {ANSWER}; else {failed}; fi"#));
        stub.set("who=old");
        stub
    }

    #[tokio::test(flavor = "local")]
    async fn whoever_presses_sign_in_is_asked_with_the_account_that_they_took() {
        for refusal in REFUSED {
            let stub = of_two_accounts(refusal);
            let mut kept = kept(&stub, 9);
            kept.ready().await.unwrap();
            ask(&mut kept, "go").await.unwrap_err();
            stub.set(r#"who=new; [ "$*" = login ] && exit"#);
            let config = dardo_kernel::Config {
                env: stub.env(),
                ..Default::default()
            };
            crate::accounts::sign_in(&dardo_providers::CHATGPT, &config)
                .await
                .unwrap();
            kept.ready().await.unwrap();
            assert_eq!(ask(&mut kept, "go").await.as_deref(), Ok("thr_1"), "{refusal}");
        }
    }

    #[tokio::test(flavor = "local")]
    async fn whoever_signs_in_in_a_terminal_is_asked_with_the_account_that_they_took() {
        for refusal in REFUSED {
            let stub = of_two_accounts(refusal);
            let mut kept = kept(&stub, 9);
            kept.ready().await.unwrap();
            ask(&mut kept, "go").await.unwrap_err();
            stub.set("who=new");
            kept.ready().await.unwrap();
            assert_eq!(ask(&mut kept, "go").await.as_deref(), Ok("thr_1"), "{refusal}");
        }
    }
}
