//! A running Claude Code: the user's own CLI in print mode. Messages go in as
//! JSON lines and the reply's text comes out while the model writes it.
//!
//! It runs on the user's Claude plan and signs in by itself (`program`). It
//! runs locked down: no built-in tools, no MCP servers, no user or project
//! settings (so no hooks or plugins), no slash commands, no saved session and
//! an empty working folder. If it reports a tool or a server anyway, the turn
//! fails.
//!
//! The one of `lookup` is another: it has two tools, for the web, and asks
//! before each use.

mod choices;
mod events;
mod kept;
mod launch;
mod limits;
mod lookup;
mod output;
mod problem;
mod setup;
mod usage;

use std::collections::VecDeque;
use std::fs::File;
use std::io::{Read, Seek};
use std::rc::Rc;
use std::time::Duration;

use async_stream::try_stream;
use dardo_kernel::{Frame, ModelError, Role, StreamTiming, ThisPlan};
use dardo_text::text::strip;
use futures_util::{FutureExt, Stream};
use serde::Serialize;
use serde_json::{Value, json};
use tempfile::TempDir;
use tokio::io::AsyncWriteExt;
use tokio::process::Child;
use tokio::runtime::Handle;
use tokio::sync::mpsc::UnboundedReceiver;
use tokio::time::{Instant, timeout, timeout_at};

use crate::anthropic::Content;
pub use choices::{EFFORT, choices};
use events::{Event, read};
pub use kept::KeptClaude;
pub use launch::ClaudeCode;
pub(crate) use launch::or_default;
pub use lookup::ClaudeLookup;
pub(crate) use problem::SIGN_IN_HINT;
use problem::{Known, broke_off, exit_error, late, turn_error};
pub use setup::SetupError;
pub(crate) use setup::signs_in;
pub use usage::ask_limits;

/// How long one turn may take, its thought included, before it is given up.
const TURN_LIMIT: Duration = Duration::from_secs(120);
/// The same of one that is to think much.
const LONG_TURN_LIMIT: Duration = Duration::from_secs(300);
/// How long an interrupted turn may take to end. It takes a few milliseconds;
/// a new process takes over a second to answer.
const INTERRUPT_LIMIT: Duration = Duration::from_secs(2);
/// How long that may take when it still starts. A busy computer needs many
/// seconds for it, and a new process would have to start too.
const START_LIMIT: Duration = Duration::from_secs(60);
/// How long a reply may take to begin once its turn has. One in a thousand takes
/// longer, and it is that request alone: another one is answered at once.
const BEGINS_WITHIN: Duration = Duration::from_secs(2);
/// What it is told then, before the same message.
const AGAIN: &str = "[That did not reach you, and nobody interrupted anything. Here it is once more.]";
const EXIT_LIMIT: Duration = Duration::from_secs(5);

/// How long one that was told to end may take. Most take a few milliseconds. One that
/// renews their login waits for the answer, and that has taken half a minute.
const END_LIMIT: Duration = Duration::from_secs(60);

/// One process. It is told to end when it is dropped.
#[derive(Debug)]
pub(crate) struct ClaudeProcess {
    /// `None`: it was told to end.
    running: Option<Running>,
    /// What it was not told yet: a turn goes on from where its reader left it.
    unsent: VecDeque<u8>,
    /// The lines that it wrote and nobody has taken yet.
    output: UnboundedReceiver<Value>,
    /// Its error output: a file, so that it never waits for a reader.
    errors: File,
    state: State,
    /// How long a turn of this one may take.
    limit: Duration,
    turns: u32,
    /// How long the last reply took to begin.
    began_after: Duration,
    /// For what a turn says that failed.
    known: Known,
    /// Claude Code goes on for half a minute with the login that it has read. When somebody has
    /// only signed out, it still did after six.
    plan: ThisPlan,
}

/// The program itself.
#[derive(Debug)]
struct Running {
    child: Child,
    /// Empty, and gone with the program.
    folder: TempDir,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum State {
    /// It waits for a message. The line that closes the last turn may still
    /// come.
    Idle,
    /// It has a message, and its turn has not begun.
    Asked,
    Answering,
    /// It was told to stop answering.
    Interrupted,
    /// It takes no other turn.
    Failed,
}

enum Piece {
    Text(String),
    /// The reply is complete.
    End,
    /// It should have begun by now.
    Late,
    /// It was told to stop, and has done so without a word.
    Stopped,
}

impl ClaudeProcess {
    /// Whether it can take one more turn, and the right account pays for it.
    pub fn usable(&mut self) -> bool {
        self.is_idle() && !self.plan.is_over()
    }

    fn is_idle(&mut self) -> bool {
        let runs = |it: &mut Running| matches!(it.child.try_wait(), Ok(None));
        self.state == State::Idle && self.running.as_mut().is_some_and(runs)
    }

    /// The same, after a turn whose reply was dropped is brought to its end.
    async fn ready(&mut self) -> bool {
        let limit = match self.state {
            State::Asked if self.turns == 0 => START_LIMIT,
            State::Asked | State::Answering | State::Interrupted => INTERRUPT_LIMIT,
            State::Idle | State::Failed => return self.usable(),
        };
        let _ = timeout(limit, self.interrupt()).await;
        self.usable()
    }

    /// One turn: the text of the reply as it arrives. When the stream is
    /// dropped before its end the process is left in the turn.
    pub fn ask<'a>(
        &'a mut self,
        text: &'a str,
        images: &'a [Rc<Frame>],
        timing: &'a StreamTiming,
    ) -> impl Stream<Item = Result<String, ModelError>> + 'a {
        try_stream! {
            if !self.is_idle() {
                Err(self.takes_no_turn().await)?;
            }
            self.tell(message(text, images));
            let again = || message(&format!("{AGAIN}\n\n{text}"), images);
            let deadline = Instant::now() + self.limit;
            let mut may_be_late = true;
            loop {
                match self.piece(deadline, may_be_late, timing).await? {
                    Piece::Text(text) => {
                        timing.mark_token();
                        may_be_late = false;
                        yield text;
                    }
                    Piece::End => break,
                    Piece::Late => {
                        may_be_late = false;
                        // One that does not even stop may still answer.
                        if let Ok(Ok(())) = timeout(INTERRUPT_LIMIT, self.interrupt()).await {
                            self.tell(again());
                        }
                    }
                    // Or it stops later, as one does that renews their login just then.
                    Piece::Stopped => {
                        self.end_turn();
                        self.tell(again());
                    }
                }
            }
            self.end_turn();
            timing.mark_done();
        }
    }

    fn tell(&mut self, message: VecDeque<u8>) {
        (self.state, self.unsent) = (State::Asked, message);
    }

    /// The next piece of the reply. A turn that fails stops the process: it
    /// would go on for nobody, on the user's plan.
    async fn piece(
        &mut self,
        deadline: Instant,
        may_be_late: bool,
        timing: &StreamTiming,
    ) -> Result<Piece, ModelError> {
        // Where the way to the model is slow, the next reply is late, too.
        let patience = BEGINS_WITHIN.max(4 * self.began_after);
        let (mut started, mut refused) = (None, None);
        let piece = timeout_at(deadline, async {
            loop {
                let event = match started {
                    None => self.event(timing).await,
                    Some(at) => match timeout_at(at + patience, self.event(timing)).await {
                        Ok(event) => event,
                        Err(_) => return Ok(Piece::Late),
                    },
                };
                match event? {
                    Event::Text(text) => return Ok(Piece::Text(text)),
                    // What another one writes would not go with these words.
                    Event::Refused(why) if timing.first_token().is_some() => return Err(why),
                    Event::Refused(why) => refused = Some(why),
                    Event::Answered if refused.is_some() => {}
                    Event::Answered | Event::Over(_)
                        if refused.is_none() && self.state == State::Interrupted && timing.first_token().is_none() =>
                    {
                        return Ok(Piece::Stopped);
                    }
                    Event::Answered => return Ok(Piece::End),
                    Event::Over(Err(said)) if refused.is_none() => return Err(turn_error(&said, &self.known)),
                    Event::Over(_) => return refused.map_or(Ok(Piece::End), Err),
                    Event::Started => {
                        timing.mark_headers();
                        started = may_be_late.then(Instant::now);
                    }
                    // It asks again by itself where the connection was lost, and
                    // the two in one would be other commands.
                    Event::Begins if timing.first_token().is_some() => {
                        let why = "Claude Code lost the connection in the middle of its reply";
                        return Err(ModelError::network(why).means(broke_off()));
                    }
                    Event::Begins => {
                        refused = None;
                        if let Some(at) = started.take() {
                            self.began_after = at.elapsed();
                        }
                    }
                    Event::Plan { full_until } => self.known.full_until = full_until,
                    Event::Other => {}
                }
            }
        });
        let piece = piece.await.unwrap_or_else(|_| {
            let limit = self.limit.as_secs();
            let e = ModelError::other(format!("Claude Code gave no answer within {limit} s"));
            Err(e.means(late(self.limit, timing.first_token().is_some())))
        });
        if piece.is_err() {
            self.end();
        }
        piece
    }

    /// Ends the turn it is in. What was asked stays in its conversation.
    async fn interrupt(&mut self) -> Result<(), ModelError> {
        let nobody = StreamTiming::start();
        loop {
            // Before the turn has begun there is nothing to interrupt.
            if self.state == State::Answering {
                self.unsent.extend(interrupts(self.turns));
                self.state = State::Interrupted;
            }
            // It may have been over before the interrupt came: all the same.
            if let Event::Over(_) = self.event(&nobody).await? {
                self.end_turn();
                return Ok(());
            }
        }
    }

    fn begin_turn(&mut self) {
        self.state = State::Answering;
        // What it said of the plan until now belongs to the one before.
        self.known.full_until = None;
    }

    fn end_turn(&mut self) {
        self.state = State::Idle;
        self.turns += 1;
    }

    /// The next event of its turn, once it was told everything.
    async fn event(&mut self, timing: &StreamTiming) -> Result<Event, ModelError> {
        self.write().await;
        loop {
            let Some(line) = self.output.recv().await else {
                return Err(self.ended(timing.first_token().is_some()).await);
            };
            let event = read(&line, timing).inspect_err(|_| self.kill())?;
            if self.state == State::Asked {
                match &event {
                    Event::Plan { .. } | Event::Other => {}
                    Event::Started => self.begin_turn(),
                    // It closes the turn before, which was left at the end of
                    // its answer.
                    Event::Over(_) if self.turns > 0 => continue,
                    Event::Over(Err(said)) => return Err(turn_error(said, &self.known)),
                    _ if self.turns == 0 => {
                        self.kill();
                        let why = "Claude Code did not report how it started; refusing to plan";
                        return Err(ModelError::other(why));
                    }
                    // It said in an earlier turn how it started.
                    _ => self.begin_turn(),
                }
            }
            return Ok(event);
        }
    }

    /// Why nobody can ask it anything.
    async fn takes_no_turn(&mut self) -> ModelError {
        let has_ended = |it: &mut Running| matches!(it.child.try_wait(), Ok(Some(_)));
        // As when the system stops it, before anybody has asked it.
        match self.state == State::Idle && self.running.as_mut().is_some_and(has_ended) {
            true => self.ended(false).await,
            false => not_available(),
        }
    }

    /// What it was not told yet. A process that is gone says why on its output, so a
    /// failed write is left for the read.
    async fn write(&mut self) {
        let input = self.running.as_mut().and_then(|it| it.child.stdin.as_mut());
        if let Some(input) = input {
            let _ = input.write_all_buf(&mut self.unsent).await;
        }
    }

    /// Why its output ended. `has_begun`: some of an answer had come.
    async fn ended(&mut self, has_begun: bool) -> ModelError {
        if let Some(running) = &mut self.running {
            let _ = timeout(EXIT_LIMIT, running.child.wait()).await;
        }
        let mut errors = vec![];
        let _ = self.errors.rewind().and_then(|()| self.errors.read_to_end(&mut errors));
        exit_error(strip(&String::from_utf8_lossy(&errors)), &self.known, has_begun)
    }

    /// At once, for it does what it may not.
    fn kill(&mut self) {
        if let Some(running) = &mut self.running {
            let _ = running.child.start_kill();
        }
    }

    /// It gets no other turn, and ends by itself. Nobody kills it: it may be renewing their
    /// login just then, and the old one is worth nothing any more. Without the new one they
    /// would be signed out, in every terminal too.
    fn end(&mut self) {
        let is_asked = matches!(self.state, State::Asked | State::Answering);
        self.state = State::Failed;
        let Some(running) = self.running.take() else {
            return;
        };
        let mut last = std::mem::take(&mut self.unsent);
        if is_asked {
            last.extend(interrupts(self.turns));
        }
        let Ok(runtime) = Handle::try_current() else {
            return;
        };
        // It hears of it now: this program may be about to end too.
        let mut ends = Box::pin(running.ends(last));
        if ends.as_mut().now_or_never().is_none() {
            runtime.spawn(ends);
        }
    }
}

impl Drop for ClaudeProcess {
    fn drop(&mut self) {
        self.end();
    }
}

impl Running {
    /// `last`: what it has still to hear. Half a line would stop it on the spot.
    async fn ends(mut self, mut last: VecDeque<u8>) {
        let by_itself = async {
            if let Some(mut input) = self.child.stdin.take() {
                let _ = input.write_all_buf(&mut last).await;
            }
            let _ = self.child.wait().await;
        };
        if timeout(END_LIMIT, by_itself).await.is_err() {
            let _ = self.child.kill().await;
        }
    }
}

/// When this program ends first, it leaves the other one its folder: one that still
/// starts would stop without it.
impl Drop for Running {
    fn drop(&mut self) {
        drop(self.child.stdin.take());
        for _ in 0..100 {
            if !matches!(self.child.try_wait(), Ok(None)) {
                return;
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        self.folder.disable_cleanup(true);
    }
}

/// The line that breaks off a turn.
fn interrupts(turn: u32) -> Vec<u8> {
    let request = json!({
        "type": "control_request",
        "request_id": format!("turn-{turn}"),
        "request": {"subtype": "interrupt"},
    });
    format!("{request}\n").into_bytes()
}

/// The line that asks for a reply.
fn message(text: &str, images: &[Rc<Frame>]) -> VecDeque<u8> {
    #[derive(Serialize)]
    struct Line<'a> {
        r#type: &'static str,
        message: Content<'a>,
    }
    let message = Content::new(Role::User, text, images);
    let mut line = serde_json::to_vec(&Line {
        r#type: "user",
        message,
    })
    .expect("text and pictures are JSON");
    line.push(b'\n');
    line.into()
}

fn not_available() -> ModelError {
    ModelError::other("Claude Code session is not available")
}

#[cfg(all(test, unix))]
mod tests {
    use std::cell::Cell;

    use super::*;
    use crate::testing::{Stub, counted, frame, stand_still, until};
    use dardo_kernel::{Config, Limit};
    use dardo_language::ENGLISH;
    use dardo_providers::Trouble;
    use futures_util::future::{Either, join, ready, select};
    use futures_util::{StreamExt, TryStreamExt};
    use tokio::time::sleep;

    const BROKE_OFF: Trouble = Trouble::BrokeOff { of: "Claude Code" };

    fn started(stub: &Stub) -> ClaudeProcess {
        ClaudeCode::new(&stub.env()).start("m", None, "SYS").unwrap()
    }

    async fn ask(process: &mut ClaudeProcess, text: &str) -> Result<String, ModelError> {
        process.ask(text, &[], &StreamTiming::start()).try_collect().await
    }

    /// The error of the first turn of a program that answers like this. It
    /// gets no other turn, whatever else it writes.
    async fn failure(turn: &str) -> ModelError {
        let stub = Stub::claude(turn);
        let mut process = started(&stub);
        let error = ask(&mut process, "x").await.unwrap_err();
        assert!(!process.ready().await);
        stub.wait_gone(0).await;
        error
    }

    async fn error(turn: &str) -> String {
        failure(turn).await.to_string()
    }

    #[tokio::test]
    async fn sends_one_message_and_streams_the_reply() {
        let stub = Stub::claude(
            "start; event '{\"type\":\"stream_event\",\"event\":{\"type\":\"message_start\",\"message\":{\"usage\":\
             {\"input_tokens\":7}}}}'; say 'click 10 20\\n'; event 'not json'; say 'type \\\"hi\\\"\\n'; \
             event '{\"type\":\"stream_event\",\"event\":{\"type\":\"message_delta\",\"usage\":{\"output_tokens\":9}}}'; stop",
        );
        let (mut process, timing) = (started(&stub), StreamTiming::start());
        let pieces: Vec<String> = process
            .ask("now", &[frame(10, 10)], &timing)
            .try_collect()
            .await
            .unwrap();
        assert_eq!(pieces, ["click 10 20\n", "type \"hi\"\n"]);
        assert!(timing.headers() <= timing.first_token() && timing.first_token() <= timing.done());
        assert_eq!(counted(&timing), (Some(7), None, Some(9)));
        let image =
            json!({"type": "image", "source": {"type": "base64", "media_type": "image/jpeg", "data": "/9hqcGVn"}});
        let content = json!([image, {"type": "text", "text": "now"}]);
        assert_eq!(
            stub.messages(),
            [json!({"type": "user", "message": {"role": "user", "content": content}})]
        );
    }

    #[tokio::test]
    async fn a_reply_that_begins_once_more_is_broken_off() {
        let begins = "event '{\"type\":\"stream_event\",\"event\":{\"type\":\"message_start\"}}'";
        let again = "say 'press tab\\n'; say 'press sp'";
        // Nothing was written yet the first time.
        let stub = Stub::claude(&format!(
            "start; {begins}; {begins}; {again}; {begins}; {again}; stop; result"
        ));
        let (mut process, timing) = (started(&stub), StreamTiming::start());
        let pieces: Vec<_> = process.ask("x", &[], &timing).collect().await;
        let lost = ModelError::network("Claude Code lost the connection in the middle of its reply").means(BROKE_OFF);
        assert_eq!(pieces, [Ok("press tab\n".into()), Ok("press sp".into()), Err(lost)]);
    }

    #[tokio::test]
    async fn one_process_takes_several_turns() {
        // What follows an answer belongs to its turn and is not in the next.
        let late = "stop; event '{\"type\":\"rate_limit_event\"}'; fail '\"result\":\"late\"'";
        for started_line in ["start", "[ \"$n\" -gt 1 ] || start"] {
            let stub = Stub::claude(&format!("{started_line}; say \"answer $n\"; {late}"));
            let mut process = started(&stub);
            for n in 1..=3 {
                assert_eq!(ask(&mut process, "x").await.unwrap(), format!("answer {n}"));
                assert_eq!(process.turns, n);
            }
            assert_eq!(stub.seen("pids").len(), 1);
        }
    }

    /// It comes when the reply is complete, and nobody has to ask anything more.
    #[tokio::test]
    async fn what_it_says_of_the_plan_is_known_at_once() {
        let until = limits::now() + 3600.0;
        let info = json!({"unifiedWindows": {"seven_day": {"utilization": 0.94, "resetsAt": until}}});
        let event = json!({"type": "rate_limit_event", "rate_limit_info": info});
        let stub = Stub::claude(&format!("start; say x; stop; event '{event}'; result"));
        let config = Config {
            env: stub.env(),
            ..Config::default()
        };
        let mut heard = config.limits.follow();
        let mut process = ClaudeCode::of(&config).start("m", None, "SYS").unwrap();
        assert_eq!(ask(&mut process, "x").await.unwrap(), "x");
        heard.changed().await.unwrap();
        let all = heard.borrow().clone().unwrap().all;
        let week = Limit {
            hours: 168,
            percent: 94,
            until,
        };
        assert_eq!(all, [week]);
    }

    /// Its last words are about the plan of whoever paid before.
    #[tokio::test]
    async fn what_it_says_once_another_account_pays_is_not_told() {
        let info = json!({"rateLimitType": "seven_day", "status": "rejected", "resetsAt": limits::now() + 3600.0});
        let event = json!({"type": "rate_limit_event", "rate_limit_info": info});
        let stub = Stub::claude(&format!(
            "start; say x; wait_for go; event '{event}'; fail '\"result\":\"usage limit reached\"'"
        ));
        let config = Config {
            env: stub.env(),
            ..Config::default()
        };
        let heard = config.limits.follow();
        let mut process = ClaudeCode::of(&config).start("m", None, "SYS").unwrap();
        let timing = StreamTiming::start();
        let mut turn = Box::pin(process.ask("x", &[], &timing));
        assert_eq!(turn.next().await, Some(Ok("x".into())));
        config.limits.forget();
        stub.tell("go");
        assert!(turn.next().await.unwrap().is_err());
        assert_eq!(*heard.borrow(), None);
        assert_eq!(config.limits.last_question().used_up, None);
    }

    #[tokio::test]
    async fn what_it_says_of_the_plan_is_not_kept_while_nobody_wants_to_know_it() {
        let info = json!({"rateLimitType": "seven_day", "status": "rejected", "resetsAt": limits::now() + 3600.0});
        let event = json!({"type": "rate_limit_event", "rate_limit_info": info});
        let stub = Stub::claude(&format!("start; say x; stop; [ $n -gt 1 ] || event '{event}'; result"));
        let config = Config {
            env: stub.env(),
            ..Config::default()
        };
        let mut process = ClaudeCode::of(&config).start("m", None, "SYS").unwrap();
        // All of a turn has been read once the next one is answered.
        for _ in 0..2 {
            ask(&mut process, "x").await.unwrap();
        }
        let heard = config.limits.follow();
        for _ in 0..2 {
            ask(&mut process, "x").await.unwrap();
        }
        assert_eq!(*heard.borrow(), None);
    }

    /// A line before it can say when. Otherwise only its own words do.
    #[tokio::test]
    async fn whoever_is_at_a_limit_reads_when_there_is_more() {
        let until = limits::now() + 7200.0;
        let says = |status: &str| {
            let info = json!({"status": status, "rateLimitType": "five_hour", "resetsAt": until});
            format!(
                "event '{}'",
                json!({"type": "rate_limit_event", "rate_limit_info": info})
            )
        };
        let (full, more) = (says("rejected"), says("allowed"));
        let limit = "fail '\"result\":\"You have hit your session limit · resets 3:45pm\"'";
        let no_more = "Claude Code gives you no more for now.";
        let known = format!("{no_more} Try again in 2 hours, or take another model.");
        let unknown = format!(
            "{no_more} Try again later, or take another model. The model failed: Claude Code error: You have hit your \
             session limit · resets 3:45pm"
        );
        for (turn, told) in [
            (format!("start; {full}; {limit}"), &known),
            (format!("start; {limit}"), &unknown),
            // The last one counts.
            (format!("start; {full}; {more}; {limit}"), &unknown),
        ] {
            assert_eq!(failure(&turn).await.told(ENGLISH), *told, "{turn}");
        }
        // One model has no more this week, and another one of the same plan may.
        let info = json!({"status": "rejected", "rateLimitType": "seven_day_opus", "resetsAt": until});
        let week = json!({"type": "rate_limit_event", "rate_limit_info": info});
        let limit_of_one = r#"fail '"result":"You'\''ve hit your Opus limit · resets Mon 12:00am"'"#;
        let turn = format!("start; event '{week}'; {limit_of_one}");
        assert_eq!(
            failure(&turn).await.told(ENGLISH),
            format!(
                "{no_more} Try again later, or take another model. The model failed: Claude Code error: You've hit \
                 your Opus limit · resets Mon 12:00am"
            )
        );
        // What follows an answer belongs to its turn.
        let stub = Stub::claude(&format!(
            "start; if [ \"$n\" = 1 ]; then say x; stop; {full}; result; else {limit}; fi"
        ));
        let mut process = started(&stub);
        assert_eq!(ask(&mut process, "x").await.unwrap(), "x");
        assert_eq!(ask(&mut process, "x").await.unwrap_err().told(ENGLISH), unknown);
    }

    #[tokio::test]
    async fn tools_that_are_on_stop_the_turn() {
        let on =
            |list: &str| format!("event '{{\"type\":\"system\",\"subtype\":\"init\",{list}}}'; say x; stop; result");
        for list in [
            r#""tools":["Bash"]"#,
            r#""tools":[],"mcp_servers":[{"name":"x"}]"#,
            r#""tools":{"Bash":1}"#,
        ] {
            assert!(
                error(&on(list)).await.contains("started with tools or MCP servers on"),
                "{list}"
            );
        }
        let used =
            r#"{"type":"stream_event","event":{"type":"content_block_start","content_block":{"type":"tool_use"}}}"#;
        assert!(
            error(&format!("start; event '{used}'; stop; result"))
                .await
                .contains("tried to use a tool")
        );
        for unchecked in ["say 'click 1 1'; stop; result", "stop; result", "result"] {
            assert!(
                error(unchecked).await.contains("did not report how it started"),
                "{unchecked}"
            );
        }
    }

    /// It could act while somebody waits until it ends by itself.
    #[tokio::test]
    async fn one_that_may_act_is_killed_at_once() {
        let on = r#"event '{"type":"system","subtype":"init","tools":["Bash"]}'"#;
        let uses = r#"start; event '{"type":"stream_event","event":{"type":"content_block_start","content_block":{"type":"tool_use"}}}'"#;
        for turn in [on, uses, "say 'click 1 1'"] {
            error(&format!("{turn}; exec sleep 60")).await;
        }
    }

    #[tokio::test]
    async fn says_why_there_is_no_answer() {
        let signed_out =
            "Claude Code is not signed in. Run `claude` once in Terminal and sign in with your Claude account.";
        let (long, cut) = ("x".repeat(400), "x".repeat(300));
        for (turn, expected) in [
            (r#"start; fail '"result":"Not logged in"'"#, signed_out),
            (r#"fail '"result":"Invalid API key. Please run /login"'"#, signed_out),
            ("start; echo 'Please run /login' >&2; exit 1", signed_out),
            (
                r#"start; fail '"subtype":"success","result":"You have hit your limit"'"#,
                "Claude Code error: You have hit your limit",
            ),
            (
                r#"start; fail '"subtype":"error_during_execution"'"#,
                "Claude Code error: error_during_execution",
            ),
            (
                r#"start; fail '"subtype":"error_during_execution","errors":["It broke.","Nothing was saved."]'"#,
                "Claude Code error: It broke. Nothing was saved.",
            ),
            ("start; exit 1", "Claude Code ended without an answer"),
            (
                "echo ' no such model ' >&2; exit 1",
                "Claude Code ended without an answer: no such model",
            ),
            (
                &format!("start; fail '\"result\":\"{long}\"'"),
                &format!("Claude Code error: {cut}"),
            ),
            (
                &format!("echo {long} >&2; exit 1"),
                &format!("Claude Code ended without an answer: {cut}"),
            ),
        ] {
            assert_eq!(error(turn).await, expected, "{turn}");
        }
    }

    /// Its words count where it has some, however far it had come.
    #[tokio::test]
    async fn whoever_ends_before_the_first_word_has_not_broken_off_in_the_middle() {
        let ended = Trouble::Ended {
            of: "Claude Code",
            command: "claude",
        };
        let no_room = Trouble::Odd {
            of: "Claude Code",
            said: "no room on the disk".into(),
        };
        let says = "echo 'no room on the disk' >&2; exit 1";
        for (turn, trouble) in [
            ("exit 1", &ended),
            ("start; exit 1", &ended),
            ("start; say x; exit 1", &BROKE_OFF),
            (&format!("start; {says}"), &no_room),
            (&format!("start; say x; {says}"), &no_room),
        ] {
            assert_eq!(failure(turn).await.trouble(), Some(trouble), "{turn}");
        }
    }

    /// It starts ahead of the turn that needs it.
    #[tokio::test]
    async fn one_that_has_ended_before_anybody_asks_it_says_so() {
        let stub = Stub::claude("");
        let mut process = started(&stub);
        process.running.as_mut().unwrap().child.kill().await.unwrap();
        let ended = Trouble::Ended {
            of: "Claude Code",
            command: "claude",
        };
        let error = ask(&mut process, "x").await.unwrap_err();
        assert_eq!(error.to_string(), "Claude Code ended without an answer");
        assert_eq!(error.trouble(), Some(&ended));
    }

    /// The model does not go on with its reply.
    const REFUSES: &str = "event '{\"type\":\"stream_event\",\"event\":{\"type\":\"message_delta\",\"delta\":\
                           {\"stop_reason\":\"refusal\"}}}'; stop";

    #[tokio::test]
    async fn a_refused_request_is_an_error_and_ends_its_conversation() {
        for turn in [
            format!("start; {BEGINS}; {REFUSES}; result"),
            format!("start; {BEGINS}; {REFUSES}; fail '\"result\":\"API Error\"'"),
            // Another model would write other commands than those that run already.
            format!("start; {BEGINS}; say 'press tab\\n'; {REFUSES}; {BEGINS}; say 'press esc'; stop; result"),
        ] {
            assert_eq!(error(&turn).await, "The model gave no answer", "{turn}");
        }
    }

    #[tokio::test]
    async fn the_model_that_claude_code_asks_instead_gives_the_answer() {
        let turn = format!("start; {BEGINS}; {REFUSES}; {BEGINS}; say \"answer $n\"; stop; result");
        let stub = Stub::claude(&turn);
        let mut process = started(&stub);
        for n in 1..=2 {
            assert_eq!(ask(&mut process, "x").await.unwrap(), format!("answer {n}"));
        }
        assert_eq!(stub.seen("pids").len(), 1);
    }

    /// The head of a reply.
    const BEGINS: &str = "event '{\"type\":\"stream_event\",\"event\":{\"type\":\"message_start\",\"message\":\
                          {\"usage\":{\"input_tokens\":7}}}}'";

    /// One turn. No time passes before it is `there`, then this much, and after
    /// that none until it `ends`.
    async fn ask_and_wait(
        stub: &Stub,
        process: &mut ClaudeProcess,
        there: impl Fn(&StreamTiming) -> bool,
        passes: Duration,
        ends: impl Fn() -> bool,
    ) -> Result<String, ModelError> {
        let (timing, is_over, clock) = (StreamTiming::start(), Cell::new(false), stand_still());
        let waits = async {
            until("it is there", || there(&timing)).await;
            drop(clock);
            sleep(passes).await;
            let _clock = stand_still();
            stub.tell("go");
            until("it ends", || is_over.get() || ends()).await;
        };
        let answers = async {
            let answer = process.ask("now", &[frame(10, 10)], &timing).try_collect().await;
            is_over.set(true);
            answer
        };
        join(answers, waits).await.0
    }

    fn has_started(timing: &StreamTiming) -> bool {
        timing.headers().is_some()
    }

    fn sent(stub: &Stub) -> Vec<Value> {
        stub.messages().iter().map(|line| line["type"].clone()).collect()
    }

    /// One request hangs, and another one is answered at once.
    #[tokio::test(start_paused = true)]
    async fn a_reply_that_does_not_begin_is_asked_for_once_more() {
        let stub = Stub::claude(&format!(
            "start; if [ \"$n\" = 1 ]; then interrupted; else {BEGINS}; say \"$n\"; stop; result; fi"
        ));
        let mut process = started(&stub);
        let asked = Instant::now();
        let answer = ask_and_wait(&stub, &mut process, has_started, BEGINS_WITHIN, || false).await;
        assert_eq!((answer.unwrap().as_str(), asked.elapsed()), ("2", BEGINS_WITHIN));
        assert_eq!(sent(&stub), ["user", "control_request", "user"]);
        let messages = stub.messages();
        let part = |message: usize, part: usize| messages[message]["message"]["content"][part].clone();
        assert_eq!(part(2, 0), part(0, 0), "with the picture");
        assert_eq!(part(2, 1)["text"], format!("{AGAIN}\n\nnow"));
        let _clock = stand_still();
        assert_eq!(ask(&mut process, "x").await.unwrap(), "3", "it goes on as ever");
    }

    /// While it renews their login it hears of nothing else, and that has taken many seconds.
    #[tokio::test(start_paused = true)]
    async fn one_that_stops_late_is_asked_once_more_too() {
        for stops in [
            "interrupted",
            "hear; heard; fail '\"subtype\":\"error_during_execution\"'",
        ] {
            let stub = Stub::claude(&format!(
                "start; if [ \"$n\" = 1 ]; then wait_for go; {stops}; else {BEGINS}; say \"$n\"; stop; result; fi"
            ));
            let mut process = started(&stub);
            let passes = BEGINS_WITHIN + INTERRUPT_LIMIT + Duration::from_secs(1);
            let answer = ask_and_wait(&stub, &mut process, has_started, passes, || false).await;
            assert_eq!(answer.unwrap(), "2", "{stops}");
            assert_eq!(sent(&stub), ["user", "control_request", "user"], "{stops}");
        }
    }

    #[tokio::test(start_paused = true)]
    async fn nobody_is_asked_again_who_still_starts_or_who_thinks() {
        let is_there = |_: &StreamTiming| true;
        let has_begun = |timing: &StreamTiming| timing.input_tokens.get().is_some();
        let late = format!("wait_for go; start; {BEGINS}; say 1; stop; result");
        let thinks = format!("start; {BEGINS}; wait_for go; say 1; stop; result");
        for (turn, begins, passes) in [
            (late, &is_there as &dyn Fn(&StreamTiming) -> bool, 3),
            (thinks, &has_begun, 60),
        ] {
            let stub = Stub::claude(&turn);
            let mut process = started(&stub);
            let passes = Duration::from_secs(passes);
            let answer = ask_and_wait(&stub, &mut process, begins, passes, || false).await;
            assert_eq!(answer.unwrap(), "1", "{turn}");
            assert_eq!(sent(&stub), ["user"], "{turn}");
        }
    }

    /// Where every request takes long, each one twice would take longer.
    #[tokio::test(start_paused = true)]
    async fn who_took_long_the_last_time_may_take_longer() {
        let stub = Stub::claude(&format!(
            "start; wait_for go; rm \"$seen/go\"; {BEGINS}; say \"$n\"; stop; result"
        ));
        let mut process = started(&stub);
        for (n, passes) in [("1", 1), ("2", 3)] {
            let passes = Duration::from_secs(passes);
            let answer = ask_and_wait(&stub, &mut process, has_started, passes, || false).await;
            assert_eq!(answer.unwrap(), n);
        }
        assert_eq!(sent(&stub), ["user", "user"]);
    }

    #[tokio::test(start_paused = true)]
    async fn it_is_asked_again_only_once() {
        let stub = Stub::claude("start; interrupted");
        let mut process = started(&stub);
        let is_asked_again = || stub.messages().len() == 3;
        let answer = ask_and_wait(&stub, &mut process, has_started, BEGINS_WITHIN, is_asked_again).await;
        assert_eq!(
            answer.unwrap_err().to_string(),
            "Claude Code gave no answer within 120 s"
        );
        // Told to end, as whatever nobody waits for.
        let _clock = stand_still();
        stub.wait_seen("messages", 4).await;
        assert_eq!(sent(&stub), ["user", "control_request", "user", "control_request"]);
    }

    /// Nobody waits for the reply any more once the program wrote down that it is `there`.
    async fn left(stub: &Stub, there: &str) {
        let mut process = started(stub);
        let timing = StreamTiming::start();
        let reads = Box::pin(process.ask("x", &[], &timing).for_each(|_| ready(())));
        let is_there = Box::pin(stub.wait_seen(there, 1));
        assert!(matches!(select(reads, is_there).await, Either::Right(_)));
    }

    /// Claude Code renews the login of its user by itself, and from then on the old one is
    /// worth nothing. Killed before it has written the new one down, it signed them out.
    #[tokio::test]
    async fn it_finishes_what_it_is_at_before_it_ends() {
        let renews = r#"echo > "$seen/renews"; wait_for renewed; [ -d "$PWD" ] && echo > "$seen/saved""#;
        for turn in [renews.to_owned(), format!("start; {BEGINS}; say 1; {renews}")] {
            let stub = Stub::claude(&turn);
            left(&stub, "renews").await;
            stub.tell("renewed");
            stub.wait_seen("saved", 1).await;
            stub.wait_gone(0).await;
        }
    }

    /// Dardo may be closed just then.
    #[test]
    fn it_finishes_when_this_program_ends_first_too() {
        let stub = Stub::claude(r#"echo > "$seen/renews"; wait_for renewed; [ -d "$PWD" ] && echo > "$seen/saved""#);
        let runtime = || {
            tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .unwrap()
        };
        let dardo = runtime();
        dardo.block_on(left(&stub, "renews"));
        dardo.shutdown_background();
        stub.tell("renewed");
        runtime().block_on(stub.wait_seen("saved", 1));
    }

    /// Or it would write the rest for nobody, on their plan.
    #[test]
    fn one_that_answers_is_interrupted_when_this_program_ends_first() {
        let stub = Stub::claude(r#"start; say 1; echo > "$seen/says"; interrupted"#);
        let build = || {
            tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build_local(tokio::runtime::LocalOptions::default())
                .unwrap()
        };
        let dardo = build();
        dardo.block_on(async {
            let mut process = started(&stub);
            // Nobody but the runtime has it when that goes.
            tokio::task::spawn_local(async move {
                let timing = StreamTiming::start();
                process.ask("x", &[], &timing).for_each(|_| ready(())).await;
            });
            stub.wait_seen("says", 1).await;
        });
        dardo.shutdown_background();
        build().block_on(stub.wait_seen("messages", 2));
        assert_eq!(sent(&stub), ["user", "control_request"]);
    }

    /// Half a line would stop it on the spot.
    #[tokio::test]
    async fn a_message_that_was_begun_comes_before_its_end() {
        let stub = Stub::claude("start; interrupted");
        let mut process = started(&stub);
        // Longer than what a pipe holds.
        let text = "x".repeat(300_000);
        process.tell(message(&text, &[]));
        let whole = process.unsent.len();
        while process.unsent.len() == whole {
            let _ = timeout(Duration::from_millis(1), process.write()).await;
        }
        assert!(!process.unsent.is_empty(), "half of it");
        drop(process);
        stub.wait_gone(0).await;
        assert_eq!(sent(&stub), ["user", "control_request"]);
        assert_eq!(stub.messages()[0]["message"]["content"][0]["text"], *text);
    }

    #[tokio::test(start_paused = true)]
    async fn one_that_does_not_end_by_itself_is_killed() {
        let clock = stand_still();
        let stub = Stub::claude("exec sleep 60");
        left(&stub, "messages").await;
        drop(clock);
        sleep(END_LIMIT + Duration::from_secs(1)).await;
        stub.wait_gone(0).await;
    }

    /// Nobody sees anything of its thought meanwhile.
    #[tokio::test(start_paused = true)]
    async fn one_that_is_to_think_much_has_five_minutes() {
        for (effort, minutes) in [("low", 2), ("medium", 2), ("high", 5), ("max", 5)] {
            let stub = Stub::claude(":");
            let claude = ClaudeCode::new(&stub.env());
            let (process, clock) = (claude.start("m", Some(effort), "SYS"), stand_still());
            let (mut process, began) = (process.unwrap(), Instant::now());
            let passes = async {
                stub.wait_seen("messages", 1).await;
                drop(clock);
            };
            let (answer, ()) = join(ask(&mut process, "x"), passes).await;
            let slow = Trouble::Slow {
                of: "Claude Code",
                minutes,
            };
            assert_eq!(answer.unwrap_err().trouble(), Some(&slow), "{effort}");
            assert_eq!(began.elapsed().as_secs() / 60, minutes, "{effort}");
        }
    }

    #[tokio::test(start_paused = true)]
    async fn a_turn_has_a_time_limit() {
        let late = ModelError::other("Claude Code gave no answer within 120 s");
        let slow = Trouble::Slow {
            of: "Claude Code",
            minutes: 2,
        };
        let stub = Stub::claude(":");
        let (mut process, clock) = (started(&stub), stand_still());
        let passes = async {
            stub.wait_seen("messages", 1).await;
            drop(clock);
        };
        let (answer, ()) = join(ask(&mut process, "x"), passes).await;
        assert_eq!(answer.unwrap_err(), late.clone().means(slow));
        stub.wait_gone(0).await;

        // Some of it has come. Its output stays open, or it would have ended.
        let clock = stand_still();
        let stub = Stub::claude("start; say 1; cat > /dev/null; exit");
        let (mut process, timing) = (started(&stub), StreamTiming::start());
        let mut reply = Box::pin(process.ask("x", &[], &timing));
        assert_eq!(reply.next().await, Some(Ok("1".into())));
        drop(clock);
        assert_eq!(reply.next().await, Some(Err(late.means(BROKE_OFF))));
    }
}
