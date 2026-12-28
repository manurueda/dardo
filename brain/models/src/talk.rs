//! A conversation with a model that keeps nothing of it: all that was said goes
//! with each question.

use std::mem::take;
use std::rc::Rc;

use async_stream::try_stream;
use dardo_kernel::clock::seconds;
use dardo_kernel::model::{Cause, Space, System};
use dardo_kernel::{Conversation, Frame, Message, Model, ModelError, Role, StreamTiming, Turn};
use dardo_text::text::len;
use futures_util::future::LocalBoxFuture;
use futures_util::stream::LocalBoxStream;
use tokio::time::sleep;

/// With so many screenshots in it, it begins anew, and is told what came before in
/// words. Each of them is sent and read again with every question, and some
/// services take no more at once.
const PICTURES: usize = 3;
/// The same of its text, in characters. What it is told when it begins anew has
/// room in it twice.
const LETTERS: usize = 40_000;
/// With a server of the user's, whose models have little room. Some of them drop the
/// oldest words when it is full, and those are what the user wants.
const LETTERS_THERE: usize = 24_000;
/// Of a reply, unless the user set another limit. Some services count all of it against
/// one of theirs, used or not.
const LONGEST: u32 = 4096;
/// A busy service is asked so often.
const TRIES: u32 = 4;
/// Its limit cut the reply before anything in it was known to be an answer: a thought came first, or
/// all of it may be one.
const TOO_LONG: &str = "its reply was too long and was cut off before the answer";
/// When it wants them to wait for longer, they hear that instead.
const LONGEST_WAIT_S: f64 = 60.0;

/// On which terms the user has the model.
#[derive(Debug, Clone, Copy, Default)]
pub struct Terms {
    /// It is on a server of theirs.
    pub is_theirs: bool,
    /// Nobody pays for what it is asked.
    pub is_free: bool,
    /// The longest reply that the user wants, in tokens. `None`: they set none.
    pub limit: Option<u32>,
}

pub struct Talk {
    model: Rc<dyn Model>,
    space: Space,
    terms: Terms,
    system: System,
    /// Its instructions, and what was said after them.
    said: Vec<Message>,
    /// What it has written of its last answer.
    reply: String,
    /// It did not answer to all that was said.
    has_failed: bool,
    /// Somebody wanted something of it.
    was_asked: bool,
}

impl Talk {
    /// `system` says what its instructions are now.
    pub fn new(model: Rc<dyn Model>, space: Space, terms: Terms, system: System) -> Talk {
        Talk {
            model,
            space,
            terms,
            system,
            said: vec![],
            reply: String::new(),
            has_failed: false,
            was_asked: false,
        }
    }

    fn is_full(&self) -> bool {
        let pictures: usize = self.said.iter().map(|message| message.images.len()).sum();
        let letters: usize = self.said.iter().skip(1).map(|message| len(&message.content)).sum();
        let most = if self.terms.is_theirs { LETTERS_THERE } else { LETTERS };
        pictures >= PICTURES || letters > most
    }
}

impl Conversation for Talk {
    fn name(&self) -> &str {
        self.model.name()
    }

    fn space(&self) -> Space {
        self.space
    }

    /// What a server of theirs has read, it still knows when the words come. Where it is
    /// paid, that would be paid twice, and so would each noise in the room.
    fn reads_ahead(&self) -> bool {
        self.terms.is_free
    }

    fn ready(&mut self) -> LocalBoxFuture<'_, Result<bool, ModelError>> {
        Box::pin(async move {
            let reply = take(&mut self.reply);
            if !reply.trim().is_empty() {
                self.said.push(Message::new(Role::Assistant, reply.trim()));
            }
            let system = (self.system)(self.space);
            let is_another = self.said.first().is_none_or(|told| told.content != system);
            let has_failed = take(&mut self.has_failed);
            if is_another || has_failed || self.is_full() {
                self.said = vec![Message::new(Role::System, system)];
            }
            // A server of theirs reads gigabytes from the disk for that. It does so with their first
            // question, and not each time that the computer starts.
            if self.was_asked || !self.terms.is_theirs {
                // Whoever asks it gets the problem.
                let _ = self.model.warm().await;
            }
            Ok(self.said.len() == 1)
        })
    }

    fn ask<'a>(
        &'a mut self,
        text: &'a str,
        images: &'a [Rc<Frame>],
        timing: &'a StreamTiming,
    ) -> LocalBoxStream<'a, Result<String, ModelError>> {
        self.was_asked = true;
        // Nobody waited for the answer to the last one, and many models want to
        // answer to each.
        let unanswered = self.said.last_mut().filter(|last| last.role == Role::User);
        match unanswered {
            Some(last) => {
                last.content += "\n\n";
                last.content += text;
                last.images.extend_from_slice(images);
            }
            None => self.said.push(Message::new(Role::User, text).showing(images)),
        }
        Box::pin(try_stream! {
            let turn = Turn { messages: &self.said, max_tokens: self.terms.limit.unwrap_or(LONGEST), timing };
            for tries in 1.. {
                let mut problem = None;
                for await piece in self.model.stream(turn) {
                    match piece {
                        Ok(piece) => {
                            self.reply += &piece;
                            yield piece;
                        }
                        Err(error) => problem = Some(error),
                    }
                }
                let is_empty = self.reply.trim().is_empty();
                let wait = match &problem {
                    None if !is_empty => break,
                    // Some write nothing now and then, and something the next time.
                    None => (tries == 1 && !timing.truncated.get()).then_some(0.0),
                    Some(error) => wait_for(error, tries).filter(|_| is_empty),
                };
                match wait {
                    Some(wait) => sleep(seconds(wait)).await,
                    None => {
                        self.has_failed = true;
                        let nothing = || match timing.truncated.get() {
                            true => ModelError::other(TOO_LONG),
                            false => ModelError::refused(None),
                        };
                        Err(problem.unwrap_or_else(nothing))?;
                    }
                }
            }
        })
    }
}

/// In seconds, before the same is asked once more after so many tries. `None`: that
/// would not help, or it would take too long.
fn wait_for(error: &ModelError, tries: u32) -> Option<f64> {
    let wait = error.blip_delay()?;
    match error.cause {
        Cause::Status { retry_after, .. } if tries < TRIES => {
            let longer = wait * f64::from(1_u32 << (tries - 1));
            Some(retry_after.unwrap_or(longer)).filter(|wait| *wait <= LONGEST_WAIT_S)
        }
        // The connection may have been closed while nobody used it.
        Cause::Network if tries == 1 => Some(wait),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use dardo_http::testing::{Answer, StubServer};
    use dardo_kernel::testing::{Reply, ScriptedModel};
    use dardo_providers::Trouble;
    use futures_util::future::ready;
    use futures_util::stream::once;
    use futures_util::{StreamExt, TryStreamExt};
    use serde_json::{Value, json};
    use tokio::time::Instant;

    use super::*;
    use crate::testing::{events, frame, made_anew, unended};

    fn talk(model: &Rc<ScriptedModel>) -> Talk {
        talk_with(model.clone(), Terms::default())
    }

    fn talk_with(model: Rc<dyn Model>, terms: Terms) -> Talk {
        Talk::new(model, Space::Pixels, terms, Box::new(|_| "SYS".into()))
    }

    fn on_a_server(is_theirs: bool) -> Terms {
        Terms {
            is_theirs,
            ..Terms::default()
        }
    }

    /// Whether it had to be told all, and what it answered.
    async fn ask(talk: &mut Talk, text: &str, pictures: usize) -> (bool, Result<String, ModelError>) {
        let is_new = talk.ready().await.unwrap();
        let images = vec![frame(1, 1); pictures];
        (
            is_new,
            talk.ask(text, &images, &StreamTiming::start()).try_collect().await,
        )
    }

    /// The messages of call `i`: who, what, and how many pictures.
    fn sent(model: &ScriptedModel, i: usize) -> Vec<String> {
        let sent = &model.sent.borrow()[i];
        let messages = sent.messages.iter();
        messages
            .map(|m| format!("{} {} {}", m.role.as_str(), m.content, m.images.len()))
            .collect()
    }

    #[tokio::test]
    async fn all_that_was_said_goes_with_each_question() {
        let model = ScriptedModel::new(["press tab\n", "DONE"]);
        let mut talk = talk(&model);
        assert_eq!(ask(&mut talk, "one", 1).await, (true, Ok("press tab\n".into())));
        assert_eq!(ask(&mut talk, "two", 1).await, (false, Ok("DONE".into())));
        assert_eq!(sent(&model, 0), ["system SYS 0", "user one 1"]);
        assert_eq!(
            sent(&model, 1),
            ["system SYS 0", "user one 1", "assistant press tab 0", "user two 1"]
        );
    }

    #[tokio::test]
    async fn an_answer_stays_as_far_as_somebody_read_it() {
        let long = Reply {
            deltas: vec!["press tab\n".into(), "press space\n".into()],
            ..Reply::default()
        };
        let model = ScriptedModel::new([long, "DONE".into()]);
        let mut talk = talk(&model);
        for (text, pieces) in [("one", 1), ("two", 0)] {
            talk.ready().await.unwrap();
            let timing = StreamTiming::start();
            let read: Vec<_> = talk.ask(text, &[], &timing).take(pieces).collect().await;
            assert_eq!(read.len(), pieces);
        }
        ask(&mut talk, "three", 0).await.1.unwrap();
        let last = [
            "system SYS 0",
            "user one 0",
            "assistant press tab 0",
            "user two\n\nthree 0",
        ];
        assert_eq!(sent(&model, 1), last, "no two of theirs in a row");
    }

    #[tokio::test]
    async fn it_begins_anew_before_it_gets_too_long() {
        let model = ScriptedModel::new(["ok"; 9]);
        let mut talk = talk(&model);
        let mut begins = vec![];
        for (text, pictures) in [("a", 1), ("b", 1), ("c", 0), ("d", 1), ("e", 1), ("f", 0)] {
            begins.push(ask(&mut talk, text, pictures).await.0);
        }
        assert_eq!(begins, [true, false, false, false, true, false], "after three pictures");
        let long = "x".repeat(LETTERS);
        for (text, is_new) in [(&*long, false), ("g", true), ("h", false)] {
            assert_eq!(ask(&mut talk, text, 0).await.0, is_new);
        }
        assert_eq!(sent(&model, 7), ["system SYS 0", "user g 0"]);
    }

    #[tokio::test]
    async fn a_server_of_the_users_has_less_room() {
        for (is_theirs, begins) in [(true, true), (false, false)] {
            let mut talk = talk_with(ScriptedModel::new(["ok"; 2]), on_a_server(is_theirs));
            ask(&mut talk, &"x".repeat(LETTERS_THERE), 0).await.1.unwrap();
            assert_eq!(ask(&mut talk, "b", 0).await.0, begins);
        }
    }

    /// How much fits there says nothing of who pays for it.
    #[test]
    fn it_is_shown_the_screen_ahead_only_where_nobody_pays() {
        for is_free in [true, false] {
            for is_theirs in [true, false] {
                let terms = Terms {
                    is_free,
                    ..on_a_server(is_theirs)
                };
                let talk = talk_with(ScriptedModel::new([""; 0]), terms);
                assert_eq!(talk.reads_ahead(), is_free);
            }
        }
    }

    /// Answers to anything, and counts how often it was to get ready.
    #[derive(Default)]
    struct Loads(Cell<usize>);

    impl Model for Loads {
        fn name(&self) -> &str {
            "fake:loads"
        }

        fn warm(&self) -> LocalBoxFuture<'_, Result<(), ModelError>> {
            self.0.set(self.0.get() + 1);
            Box::pin(ready(Ok(())))
        }

        fn stream<'a>(&'a self, _: Turn<'a>) -> LocalBoxStream<'a, Result<String, ModelError>> {
            Box::pin(once(ready(Ok("ok".to_owned()))))
        }
    }

    #[tokio::test]
    async fn a_server_of_the_users_loads_a_model_for_nobody() {
        for (is_theirs, loaded) in [(true, [0, 0, 1, 2]), (false, [1, 2, 3, 4])] {
            let model = Rc::new(Loads::default());
            let mut talk = talk_with(model.clone(), on_a_server(is_theirs));
            // Each session gets ready, and more than once.
            talk.ready().await.unwrap();
            assert_eq!(model.0.get(), loaded[0], "{is_theirs}");
            for loaded in &loaded[1..] {
                ask(&mut talk, "a", 0).await.1.unwrap();
                assert_eq!(model.0.get(), *loaded, "{is_theirs}");
            }
        }
    }

    #[tokio::test]
    async fn it_begins_anew_with_other_instructions() {
        let model = ScriptedModel::new(["ok"; 3]);
        let words = Rc::new(Cell::new("one"));
        let told = words.clone();
        let system = move |space| format!("{} {space:?}", told.get());
        let mut talk = Talk::new(model.clone(), Space::Norm1000, on_a_server(true), Box::new(system));
        assert!(ask(&mut talk, "a", 0).await.0 && !ask(&mut talk, "b", 0).await.0);
        words.set("two");
        assert!(ask(&mut talk, "c", 0).await.0);
        assert_eq!(sent(&model, 2), ["system two Norm1000 0", "user c 0"]);
    }

    #[tokio::test]
    async fn after_a_failure_it_has_to_be_told_all() {
        let broken = Reply {
            error: Some(ModelError::network("reset")),
            .."press t".into()
        };
        let model = ScriptedModel::new([broken, "ok".into(), "ok".into()]);
        let mut talk = talk(&model);
        assert_eq!(ask(&mut talk, "a", 0).await.1, Err(ModelError::network("reset")));
        assert_eq!(model.turns(), 1, "a reply that has begun is not asked for twice");
        assert!(ask(&mut talk, "b", 0).await.0 && !ask(&mut talk, "c", 0).await.0);
        assert_eq!(sent(&model, 1), ["system SYS 0", "user b 0"]);
    }

    /// What came of it after these failures, and how long it took.
    async fn after(failures: &[ModelError]) -> (Result<String, ModelError>, f64) {
        let failures = failures.iter().cloned().map(Reply::from);
        let model = ScriptedModel::new(failures.chain(["ok".into()]));
        let start = Instant::now();
        let (_, answer) = ask(&mut talk(&model), "a", 0).await;
        (answer, start.elapsed().as_secs_f64())
    }

    #[tokio::test(start_paused = true)]
    async fn a_busy_service_is_asked_again() {
        let busy = |after| ModelError::status(503, after, "busy");
        let reset = || ModelError::network("reset");
        let no_money = ModelError::status(429, None, "pay").means(Trouble::NoMoney { of: "Groq" });
        for (failures, is_answered, waited) in [
            (vec![busy(None); 3], true, 7.0),
            (vec![busy(None); 4], false, 7.0),
            (vec![busy(Some(30.0)); 2], true, 60.0),
            (vec![busy(Some(90.0))], false, 0.0),
            (vec![busy(Some(f64::INFINITY))], false, 0.0),
            (vec![reset()], true, 1.0),
            (vec![reset(), reset()], false, 1.0),
            (vec![ModelError::new(Cause::TimedOut, "late")], false, 0.0),
            (vec![ModelError::status(401, None, "no key")], false, 0.0),
            (vec![no_money], false, 0.0),
        ] {
            let last = failures.last().unwrap().clone();
            let (answer, took) = after(&failures).await;
            let expected = if is_answered { Ok("ok".into()) } else { Err(last) };
            assert_eq!((answer, took.round()), (expected, waited), "{failures:?}");
        }
    }

    #[tokio::test]
    async fn one_that_writes_nothing_is_asked_once_more() {
        for (replies, answer) in [
            (["", "ok"], Ok("ok".to_owned())),
            (["", " \n"], Err(ModelError::refused(None))),
        ] {
            let model = ScriptedModel::new(replies);
            let (_, said) = ask(&mut talk(&model), "a", 0).await;
            assert_eq!((said.map(|said| said.trim().to_owned()), model.turns()), (answer, 2));
        }
    }

    /// What tasks get, each with a model of its own, from a server that nobody has heard before.
    async fn in_tasks(tasks: usize, answer: fn() -> Answer) -> Vec<Result<String, String>> {
        let server = StubServer::start((0..tasks * 2).map(|_| answer()));
        let mut got = vec![];
        for _ in 0..tasks {
            let model = made_anew("vllm:m", server.url("/v1"), &[]);
            let (_, answer) = ask(&mut talk_with(model, on_a_server(true)), "go", 0).await;
            got.push(answer.map_err(|why| why.to_string()));
        }
        got
    }

    fn says(text: &str, end: Option<&str>) -> Value {
        json!({"choices": [{"delta": {"content": text}, "finish_reason": end}]})
    }

    /// Nobody can tell its first reply from one that broke off, and each task would begin with a first one.
    #[tokio::test]
    async fn a_server_that_never_says_that_it_is_through_is_known_from_the_second_task_on() {
        let got = in_tasks(3, || unended(&[says("press tab\n", None)])).await;
        assert!(
            got[0].as_ref().is_err_and(|why| why.contains("ended too early")),
            "{got:?}"
        );
        assert_eq!(got[1..], [Ok("press tab\n".to_owned()), Ok("press tab\n".to_owned())]);
    }

    /// All of a first reply may be a thought, so nothing of one that is cut is handed on.
    #[tokio::test]
    async fn of_a_first_reply_that_is_cut_they_hear_that_it_was_too_long() {
        let begun = || events(&[says("press tab\npress space\ntype \"The", Some("length"))]);
        let thinks = || events(&[says("<think>I would press", Some("length"))]);
        for answer in [begun, thinks] {
            assert_eq!(in_tasks(2, answer).await, vec![Err(TOO_LONG.to_owned()); 2]);
        }
    }
}
