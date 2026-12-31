//! Whoever thinks for Dardo as the user has chosen it last. Between two orders another model takes the place of the
//! one before, and so it does when that is refused: the plan of the user lacks it, or it is gone.

use std::cell::OnceCell;
use std::mem;
use std::rc::Rc;

use async_stream::try_stream;
use dardo_http::Http;
use dardo_kernel::config::{CoordinateSpace, Now, Refused};
use dardo_kernel::model::{Cause, Space};
use dardo_kernel::recipient::recipients;
use dardo_kernel::{Config, Conversation, Frame, Message, Model, ModelError, Role, StreamTiming, Turn, split_spec};
use dardo_providers::{Choice, Provider, Speaks, Trouble, find};
use futures_util::StreamExt;
use futures_util::future::{LocalBoxFuture, pending};
use futures_util::stream::LocalBoxStream;
use tokio::sync::watch::Receiver;

use crate::choices::usual;
use crate::endpoint::without_server;
use crate::prompt::transcript;

/// What the settings name it for.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Job {
    Thinks,
    Talks,
}

/// The model, and how much it is to think.
type On = (String, Option<String>);

type Begins = Box<dyn Fn(&str, &Config) -> Option<Box<dyn Conversation>>>;

/// A conversation that goes on with another model.
pub struct Followed {
    config: Rc<Config>,
    /// What came since they were looked at last.
    news: Receiver<Now>,
    job: Job,
    on: On,
    /// Until the order ends. From the next one on it does as it prefers.
    counts_as_before: bool,
    begins: Begins,
    model: Box<dyn Conversation>,
    /// Since it began, for whoever goes on in its place.
    said: Vec<Message>,
}

impl Job {
    /// `None`: these settings name it for neither, and nobody chooses another one in its place.
    fn of(spec: &str, config: &Config) -> Option<Job> {
        let now = config.now();
        let named = [(Job::Thinks, now.provider), (Job::Talks, now.live_provider)];
        named.into_iter().find(|(_, one)| one == spec).map(|(job, _)| job)
    }

    fn on(self, config: &Config) -> On {
        let now = config.now();
        let spec = match self {
            Job::Thinks => &now.provider,
            Job::Talks => &now.live_provider,
        };
        let of = find(&split_spec(spec).0);
        let effort = of.and_then(|of| now.effort_of(of)).map(String::from);
        (spec.clone(), effort)
    }
}

/// Who thinks from now on, when that is why the model of `spec` said nothing. `None`: it is not, or there
/// is nobody whom the user agreed to.
fn gives_way(spec: &str, config: &Config, why: &ModelError) -> Option<Choice> {
    // Codex knows itself which models a plan has.
    find(&split_spec(spec).0).filter(|of| of.speaks != Speaks::Codex)?;
    let refused = refused(spec, config, why)?;
    let instead = refused.instead.clone();
    // Whoever passes on hands the screen to the maker of the model, and the user agreed to one by name.
    let other = format!("{}:{}", refused.of, instead.id);
    let agreed = recipients([spec], config);
    if !recipients([other.as_str()], config)
        .iter()
        .all(|one| agreed.contains(one))
    {
        return None;
    }
    config.chosen.gives_way(refused);
    Some(instead)
}

/// The same, and nobody goes by it yet.
pub(crate) fn refused(spec: &str, config: &Config, why: &ModelError) -> Option<Refused> {
    let Some(Trouble::NoModel { .. }) = why.trouble() else {
        return None;
    };
    let (vendor, model) = split_spec(spec);
    let provider = find(&vendor)?;
    let instead = usual(provider).filter(|usual| usual.id != model)?;
    Some(Refused {
        of: provider.id.into(),
        model: model.into(),
        instead,
        is_gone: is_gone(provider, model, config, why),
    })
}

/// Whether whoever has the models of `provider` says that nobody has this very one. Most say in one sentence
/// that it does not exist or that the user has no access to it, and then nobody knows which.
fn is_gone(provider: &Provider, model: &str, config: &Config, why: &ModelError) -> bool {
    // Right behind its name. Never "was not found": Anthropic says that also of one that this user lacks.
    const GONE: [&str; 4] = ["not found", "is not found", "does not exist", "has been decommissioned"];
    const PERHAPS_NOT_THEIRS: [&str; 12] = [
        "access",
        "permission",
        "may not",
        "plan",
        "tier",
        "subscription",
        "account",
        "organization",
        "project",
        "region",
        "enabled",
        "not available",
    ];
    // A gateway and whatever is at an address of the user's know only what they have themselves.
    let is_another = provider.passes_on || config.moved_to(provider.place()).is_some();
    let is_said = matches!(
        why.cause,
        Cause::Status {
            code: 400 | 404 | 410,
            ..
        }
    );
    let said = why.to_string();
    let said = without_server(&said).to_lowercase();
    // A page of the web comes from somebody in between.
    let is_a_page = said.contains('<');
    if is_another || !is_said || is_a_page || PERHAPS_NOT_THEIRS.iter().any(|words| said.contains(words)) {
        return false;
    }
    let name = model.to_lowercase();
    said.match_indices(&*name).any(|(at, _)| {
        let is_of_another = |letter: char| letter.is_alphanumeric() || "-_.".contains(letter);
        let behind = said[at + name.len()..].trim_start_matches([' ', '`', '\'', '"']);
        !said[..at].ends_with(is_of_another) && GONE.iter().any(|words| behind.starts_with(words))
    })
}

/// `begins`: one with the model of a spec, that knows its instructions.
pub fn conversation(
    spec: &str,
    config: &Config,
    begins: impl Fn(&str, &Config) -> Option<Box<dyn Conversation>> + 'static,
) -> Option<Box<dyn Conversation>> {
    // Before anybody looks at them, so that nothing is missed.
    let news = config.chosen.follow();
    let model = begins(spec, &config.now())?;
    let Some(job) = Job::of(spec, config) else {
        return Some(model);
    };
    Some(Box::new(Followed {
        config: Rc::new(config.clone()),
        news,
        job,
        on: job.on(config),
        counts_as_before: false,
        begins: Box::new(begins),
        model,
        said: vec![],
    }))
}

impl Followed {
    /// Whether another one begins with what they have chosen. Without one the one before goes on.
    fn takes_up(&mut self, writes: CoordinateSpace) -> bool {
        self.on = self.job.on(&self.config);
        let config = Config {
            coordinate_space: writes,
            ..self.config.now()
        };
        let Some(model) = (self.begins)(&self.on.0, &config) else {
            return false;
        };
        self.model = model;
        true
    }

    /// The same in the middle of an order: what it is told, and whoever carries out its clicks, count as
    /// the one before.
    fn takes_over(&mut self) -> bool {
        let space = self.model.space();
        if !self.takes_up(self.config.coordinate_space) {
            return false;
        }
        self.counts_as_before = self.model.space() != space;
        if self.counts_as_before {
            self.takes_up(match space {
                Space::Pixels => CoordinateSpace::Pixels,
                Space::Norm1000 => CoordinateSpace::Norm1000,
            });
        }
        true
    }
}

impl Conversation for Followed {
    fn name(&self) -> &str {
        self.model.name()
    }

    fn space(&self) -> Space {
        self.model.space()
    }

    fn reads_ahead(&self) -> bool {
        self.model.reads_ahead()
    }

    fn ready(&mut self) -> LocalBoxFuture<'_, Result<bool, ModelError>> {
        Box::pin(async move {
            let remembers_nothing = self.model.ready().await?;
            if remembers_nothing {
                self.said.clear();
            }
            Ok(remembers_nothing)
        })
    }

    fn renew(&mut self) -> bool {
        // Whoever rests asks this again and again.
        if !self.news.has_changed().unwrap_or(false) {
            return false;
        }
        self.news.mark_unchanged();
        let begins_anew = mem::take(&mut self.counts_as_before);
        let is_another = self.job.on(&self.config) != self.on;
        (is_another || begins_anew) && self.takes_up(self.config.coordinate_space)
    }

    fn changed(&self) -> LocalBoxFuture<'static, ()> {
        let (config, mut news) = (self.config.clone(), self.news.clone());
        let (job, on) = (self.job, self.on.clone());
        Box::pin(async move {
            loop {
                if news.changed().await.is_err() {
                    pending().await
                }
                if job.on(&config) != on {
                    return;
                }
            }
        })
    }

    fn ask<'a>(
        &'a mut self,
        text: &'a str,
        images: &'a [Rc<Frame>],
        timing: &'a StreamTiming,
    ) -> LocalBoxStream<'a, Result<String, ModelError>> {
        Box::pin(try_stream! {
            let (mut reply, mut problem) = (String::new(), None);
            {
                let mut answer = self.model.ask(text, images, timing);
                while let Some(piece) = answer.next().await {
                    match piece {
                        Ok(piece) => {
                            reply += &piece;
                            yield piece;
                        }
                        Err(why) => problem = Some(why),
                    }
                }
            }
            if let Some(why) = problem {
                let is_silent = reply.is_empty();
                let instead = is_silent.then(|| gives_way(&self.on.0, &self.config, &why)).flatten();
                if instead.is_none() || !self.takes_over() {
                    Err(why)?;
                }
                // It is told all that the other one was.
                let whole = [transcript(&self.said), text.to_owned()];
                let whole = whole.into_iter().filter(|part| !part.is_empty()).collect::<Vec<_>>().join("\n\n");
                self.model.ready().await?;
                let mut answer = self.model.ask(&whole, images, timing);
                while let Some(piece) = answer.next().await {
                    let piece = piece?;
                    reply += &piece;
                    yield piece;
                }
            }
            self.said.push(Message::new(Role::User, text));
            self.said.push(Message::new(Role::Assistant, reply));
        })
    }
}

/// A model that is asked anew each time, and gives way in the same manner.
pub struct GivesWay {
    first: Rc<dyn Model>,
    /// Who goes on for it.
    second: OnceCell<Rc<dyn Model>>,
    config: Config,
    http: Http,
}

impl GivesWay {
    pub fn new(first: Rc<dyn Model>, config: &Config, http: &Http) -> GivesWay {
        GivesWay {
            first,
            second: OnceCell::new(),
            config: config.clone(),
            http: http.clone(),
        }
    }

    fn on(&self) -> &Rc<dyn Model> {
        self.second.get().unwrap_or(&self.first)
    }

    /// `None`: that is not what is wrong, or nobody can go on.
    fn instead(&self, why: &ModelError) -> Option<&Rc<dyn Model>> {
        if self.second.get().is_some() {
            return None;
        }
        let instead = gives_way(self.first.name(), &self.config, why)?;
        let vendor = split_spec(self.first.name()).0;
        let made = crate::make(&format!("{vendor}:{}", instead.id), &self.config.now(), &self.http).ok()?;
        Some(self.second.get_or_init(|| made))
    }
}

impl Model for GivesWay {
    fn name(&self) -> &str {
        self.on().name()
    }

    fn takes_images(&self) -> bool {
        self.on().takes_images()
    }

    fn space(&self) -> Space {
        self.on().space()
    }

    fn warm(&self) -> LocalBoxFuture<'_, Result<(), ModelError>> {
        self.on().warm()
    }

    fn stream<'a>(&'a self, turn: Turn<'a>) -> LocalBoxStream<'a, Result<String, ModelError>> {
        Box::pin(try_stream! {
            let (mut is_silent, mut problem) = (true, None);
            for await piece in self.on().stream(turn) {
                match piece {
                    Ok(piece) => {
                        is_silent = false;
                        yield piece;
                    }
                    Err(why) => problem = Some(why),
                }
            }
            if let Some(why) = problem {
                let instead = is_silent.then(|| self.instead(&why)).flatten();
                let Some(model) = instead else { Err(why)? };
                for await piece in model.stream(turn) {
                    yield piece?;
                }
            }
        })
    }
}

#[cfg(all(test, unix))]
mod tests {
    use std::time::Duration;

    use dardo_http::testing::{Answer, StubServer};
    use dardo_providers::{Kept, Where};
    use futures_util::TryStreamExt;
    use serde_json::json;
    use tokio::time::timeout;

    use super::*;
    use crate::meant::Meant;
    use crate::testing::{Stub, events, made, reply_to, settings, until};

    const SONNET: &str = "claude-code:claude-sonnet-5-6";
    const OPUS: &str = "claude-code:claude-opus-5-6";
    /// How the program says that a plan has no Opus.
    const REFUSES_OPUS: &str = r#"case "$*" in
        *claude-opus*) start; fail '"result":"Claude Opus is not available with the Claude Pro plan"';;
        *) start; say "$n"; stop; result;;
    esac"#;

    fn config(stub: &Stub, spec: &str) -> Config {
        Config {
            env: stub.env(),
            provider: spec.into(),
            live_provider: spec.into(),
            ..Config::default()
        }
    }

    fn talk(config: &Config, spec: &str) -> Box<dyn Conversation> {
        crate::conversation(spec, config, &Http::new(), Box::new(|_| "SYS".into())).unwrap()
    }

    /// As the app does it, which has these settings too.
    fn choose(config: &Config, model: &str, effort: &str) {
        let mut of_the_app = config.clone();
        let kept = Kept {
            model: Some(model.into()),
            effort: effort.into(),
        };
        of_the_app.choose(find("claude-code").unwrap(), &kept);
        of_the_app.tell();
    }

    async fn ask(talk: &mut dyn Conversation, text: &str) -> Result<String, ModelError> {
        talk.ready().await?;
        talk.ask(text, &[], &StreamTiming::start()).try_collect().await
    }

    /// Waits until the last one was started with this.
    async fn started(stub: &Stub, model: &str, effort: &str) {
        let with = format!("--model {model} --effort {effort} --system-prompt SYS");
        until(&with, || stub.seen("args").join(" ").ends_with(&with)).await;
    }

    #[tokio::test]
    async fn another_model_takes_over_between_two_orders_and_starts_at_once() {
        let stub = Stub::claude("start; say \"$n\"; stop; result");
        let config = config(&stub, SONNET);
        let mut talk = talk(&config, SONNET);
        assert_eq!(ask(&mut *talk, "one").await.unwrap(), "1");
        assert!(!talk.renew(), "nothing was chosen");
        let another = talk.changed();
        choose(&config, "claude-opus-5-6", "high");
        timeout(Duration::from_secs(5), another)
            .await
            .expect("it is known at once");
        // Until the order ends it is the one that it began with.
        assert_eq!(ask(&mut *talk, "two").await.unwrap(), "2");
        assert_eq!(talk.name(), SONNET);
        assert!(talk.renew());
        assert_eq!(talk.name(), OPUS);
        // It starts before anybody asks it anything, and has to be told what was said.
        assert_eq!(talk.ready().await, Ok(true));
        started(&stub, "claude-opus-5-6", "high").await;
        stub.wait_gone(0).await;
        assert_eq!(ask(&mut *talk, "three").await.unwrap(), "1");
    }

    #[tokio::test]
    async fn the_same_choice_changes_nothing_and_the_last_of_many_counts() {
        let stub = Stub::claude("start; say \"$n\"; stop; result");
        let config = config(&stub, SONNET);
        let mut talk = talk(&config, SONNET);
        choose(&config, "", "");
        assert!(!talk.renew(), "that is what thinks");
        for nth in 0..20 {
            choose(
                &config,
                ["claude-haiku-5-5", "claude-opus-5-6"][nth % 2],
                ["low", "max"][nth / 2 % 2],
            );
        }
        assert!(talk.renew() && !talk.renew());
        talk.ready().await.unwrap();
        started(&stub, "claude-opus-5-6", "max").await;
        assert_eq!(stub.seen("pids").len(), 1, "nobody started the others");
    }

    /// Whoever writes a list while they talk has to keep up with them.
    #[tokio::test]
    async fn a_small_job_beside_it_thinks_little_with_the_same_model() {
        let stub = Stub::claude("start; say \"$n\"; stop; result");
        let config = config(&stub, SONNET);
        let quick = Config {
            is_quick: true,
            ..config.clone()
        };
        let mut talk = talk(&quick, SONNET);
        choose(&config, "claude-opus-5-6", "max");
        assert!(talk.renew());
        talk.ready().await.unwrap();
        started(&stub, "claude-opus-5-6", "low").await;
    }

    /// Their plan lacks it: the recommended one answers, and is told all that was said.
    #[tokio::test]
    async fn a_refused_model_gives_way_to_the_recommended_one() {
        let stub = Stub::claude(REFUSES_OPUS);
        let config = config(&stub, OPUS);
        let mut talk = talk(&config, OPUS);
        assert_eq!(ask(&mut *talk, "open the notes").await.unwrap(), "1");
        assert_eq!(talk.name(), SONNET);
        let now = config.now();
        assert_eq!(
            [now.provider, now.live_provider],
            [SONNET, SONNET],
            "everybody goes by that"
        );
        // The next order is one with it from the start.
        assert_eq!(ask(&mut *talk, "and the calendar").await.unwrap(), "2");
        let of_the_next_brain = self::talk(&config, SONNET);
        assert_eq!(of_the_next_brain.name(), SONNET);
    }

    #[tokio::test]
    async fn whoever_goes_on_hears_what_was_said_before() {
        let stub = Stub::claude(
            r#"case "$n" in 1) start; say one; stop; result;;
            *) case "$*" in *claude-opus*) start; fail '"result":"Claude Opus is not available with the Claude Pro plan"';;
            *) start; say "$n"; stop; result;; esac;; esac"#,
        );
        let config = config(&stub, OPUS);
        let mut talk = talk(&config, OPUS);
        assert_eq!(ask(&mut *talk, "open the notes").await.unwrap(), "one");
        assert_eq!(ask(&mut *talk, "write milk").await.unwrap(), "one");
        let last = stub.messages().pop().unwrap().to_string();
        for part in ["open the notes", "one", "write milk"] {
            assert!(last.contains(part), "{last}");
        }
    }

    #[tokio::test]
    async fn whoever_plans_gives_way_too() {
        let stub = Stub::claude(REFUSES_OPUS);
        let config = config(&stub, OPUS);
        let http = Http::new();
        let model = GivesWay::new(crate::make(OPUS, &config, &http).unwrap(), &config, &http);
        for _ in 0..2 {
            let words = crate::testing::text_of(&model, &[]).await;
            assert_eq!((words.as_str(), model.name()), ("1", SONNET));
        }
    }

    fn start(of: &str) -> String {
        format!("{of}:{}", find(of).unwrap().start.unwrap())
    }

    /// What becomes of the choice of a user whose service answers this: who thinks then, and whether the model that
    /// they had chosen is gone for good. `None`: it stays theirs.
    async fn after(spec: &str, key: &str, status: u16, said: &str) -> (String, Option<bool>) {
        let server = StubServer::start([Answer::status(status, said)]);
        let model = made(spec, server.url("/v1"), &[(key, "k")]);
        // As if that server were the one of the service.
        let config = Config {
            provider: spec.into(),
            ..Config::default()
        };
        if let Err(why) = reply_to(&*model, "open the notes", &[], &StreamTiming::start()).await {
            gives_way(spec, &config, &why);
        }
        let refused = config.chosen.follow().borrow().refused.first().map(|one| one.is_gone);
        (config.now().provider, refused)
    }

    fn says(message: &str) -> String {
        json!({"error": {"message": message}}).to_string()
    }

    const OF_GOOGLE: &str = "models/gemini-9 is not found for API version v1beta, or is not supported for \
                             generateContent. Call ListModels to see the list of available models.";
    const GEMINI: [&str; 3] = ["gemini", "gemini-9", "GEMINI_API_KEY"];
    const OPENAI: [&str; 3] = ["openai", "gpt-9", "OPENAI_API_KEY"];

    /// Only this may change a line of their settings.
    #[tokio::test]
    async fn only_a_model_that_nobody_has_is_gone() {
        let groq = ["groq", "ada/m-9", "GROQ_API_KEY"];
        let of_groq = "The model `ada/m-9` has been decommissioned and is no longer supported.";
        for ([of, model, key], status, said) in [
            (GEMINI, 404, OF_GOOGLE),
            (groq, 400, of_groq),
            (OPENAI, 404, "The model `gpt-9` does not exist."),
        ] {
            let found = after(&format!("{of}:{model}"), key, status, &says(said)).await;
            assert_eq!(found, (start(of), Some(true)), "{said}");
        }
    }

    /// Another one thinks for now, and theirs is tried again at the next start.
    #[tokio::test]
    async fn a_model_that_they_may_have_tomorrow_is_not_gone() {
        let anthropic = ["anthropic", "claude-9", "ANTHROPIC_API_KEY"];
        let of_gpt_9 = |said: &str| says(&said.replace("ONE", "the model `gpt-9`"));
        for ([of, model, key], status, said) in [
            // They may lack it, or a right.
            (
                OPENAI,
                404,
                of_gpt_9("ONE does not exist or you do not have access to it."),
            ),
            (OPENAI, 403, of_gpt_9("Project `p` does not have access to ONE")),
            (OPENAI, 404, of_gpt_9("Your organization must be verified to use ONE.")),
            (anthropic, 404, says("model: claude-9 was not found.")),
            // Something is broken there.
            (OPENAI, 500, of_gpt_9("ONE does not exist")),
            (OPENAI, 503, of_gpt_9("ONE does not exist")),
            // Somebody in between, who only has the address before them.
            (GEMINI, 404, "<p>/v1beta/models/gemini-9 not found</p>".into()),
            (
                GEMINI,
                404,
                "/v1beta/models/gemini-9:streamGenerateContent not found".into(),
            ),
            // Another one, and one that somebody else has.
            (OPENAI, 404, says("The model `gpt-9-mini` does not exist")),
            (OPENAI, 404, says("The model `my-gpt-9` does not exist")),
        ] {
            let found = after(&format!("{of}:{model}"), key, status, &said).await;
            assert_eq!(found, (start(of), Some(false)), "{status} {said}");
        }
    }

    #[tokio::test]
    async fn whoever_says_something_else_leaves_them_their_model() {
        for (status, said) in [
            (429, says("Rate limit reached for gpt-9")),
            (429, says("You exceeded your current quota for the model gpt-9")),
            (500, says("The server had an error")),
            (503, "gpt-9 is overloaded".into()),
            (529, says("Overloaded")),
            (401, says("Incorrect API key provided")),
            (200, "<html>gpt-9 not found</html>".into()),
            (200, String::new()),
        ] {
            let found = after("openai:gpt-9", "OPENAI_API_KEY", status, &said).await;
            assert_eq!(found, ("openai:gpt-9".into(), None), "{status} {said}");
        }
        // On a server of theirs they named it themselves, and nobody can say which other one they want.
        let said = says("The model `m` does not exist.");
        let found = after("vllm:m", "VLLM_API_KEY", 404, &said).await;
        assert_eq!(found, ("vllm:m".into(), None));
    }

    /// What it was told, and whoever carries out its clicks, are for the one before.
    #[tokio::test]
    async fn whoever_goes_on_counts_as_the_one_before_until_the_order_ends() {
        let refused = Answer::status(404, says("The model `ada/m-9` does not exist."));
        let ok = || events(&[json!({"choices": [{"delta": {"content": "click 700 400"}}]})]);
        let server = StubServer::start([refused, ok(), ok()]);
        let spec = "groq:ada/m-9";
        let mut config = settings(spec, server.url("/v1"), &[("GROQ_API_KEY", "k")]);
        config.provider = spec.into();
        let system = Box::new(|space| format!("Write X Y in {space:?}."));
        let mut talk = crate::conversation(spec, &config, &Http::new(), system).unwrap();
        for (begins, space) in [(false, Space::Pixels), (true, Space::Norm1000)] {
            assert_eq!(talk.renew(), begins);
            assert_eq!(talk.space(), space);
            assert_eq!(ask(&mut *talk, "press send").await.unwrap(), "click 700 400");
            assert_eq!((talk.name(), talk.space()), (&*start("groq"), space));
            let last = server.requests().pop().unwrap().json().to_string();
            assert!(last.contains(&format!("Write X Y in {space:?}.")), "{last}");
        }
        assert!(!talk.renew(), "it began anew once");
    }

    /// They agreed to somebody by name. OpenRouter hands what it gets to whoever made the model.
    #[tokio::test]
    async fn nobody_gets_it_whom_they_did_not_agree_to() {
        for (spec, key, goes_on) in [
            ("openrouter:google/gemini-9", "OPENROUTER_API_KEY", false),
            ("openrouter:google/gemma-9:free", "OPENROUTER_API_KEY", false),
            ("vercel:ada/m-9", "AI_GATEWAY_API_KEY", false),
            ("openrouter:anthropic/claude-9", "OPENROUTER_API_KEY", true),
        ] {
            let (of, model) = split_spec(spec);
            let found = after(spec, key, 404, &says(&format!("Model {model} not found"))).await;
            let expected = match goes_on {
                true => (start(&of), Some(false)),
                false => (spec.into(), None),
            };
            assert_eq!(found, expected, "{spec}");
        }
    }

    /// What is at an address of theirs knows only what it has itself, whatever its name.
    #[tokio::test]
    async fn a_gateway_of_theirs_does_not_say_what_nobody_has() {
        let server = StubServer::start([Answer::status(404, says(OF_GOOGLE))]);
        let mut config = settings("gemini:gemini-9", server.url("/v1"), &[("GEMINI_API_KEY", "k")]);
        config.provider = "gemini:gemini-9".into();
        let mut talk = talk(&config, "gemini:gemini-9");
        assert!(ask(&mut *talk, "open the notes").await.is_err(), "it has no other");
        let refused = config.chosen.follow().borrow().refused.clone();
        assert!(matches!(&refused[..], [one] if one.model == "gemini-9" && !one.is_gone));
        assert_eq!(config.now().provider, start("gemini"));
    }

    #[tokio::test]
    async fn without_a_connection_their_model_stays_theirs() {
        let nobody = StubServer::start([]);
        let mut config = settings("openai:gpt-9", nobody.url("/v1"), &[("OPENAI_API_KEY", "k")]);
        config.provider = "openai:gpt-9".into();
        let mut talk = talk(&config, "openai:gpt-9");
        assert!(ask(&mut *talk, "open the notes").await.is_err());
        assert_eq!(config.now().provider, "openai:gpt-9");
    }

    /// It says the same of one that nobody has and of one that this plan lacks.
    #[test]
    fn claude_code_says_of_no_model_that_nobody_has_it() {
        let trouble = Meant::Model.trouble(find("claude-code").unwrap(), "claude-opus-5-6", Where::Here);
        for said in [
            "There's an issue with the selected model (claude-opus-5-6). It may not exist or you may not have access to it.",
            "Claude Opus is not available with the Claude Pro plan",
            "Model claude-opus-5-6 not found",
        ] {
            let why = ModelError::other(said).means(trouble.clone());
            let refused = refused(OPUS, &Config::default(), &why).expect(said);
            assert!(!refused.is_gone, "{said}");
        }
    }

    /// Whom they chose for Live alone is asked for what they said of that.
    #[test]
    fn only_whoever_thinks_or_talks_is_followed() {
        let config = Config {
            provider: SONNET.into(),
            live_provider: "openai:gpt-6-luna".into(),
            ..Config::default()
        };
        assert_eq!(Job::of(SONNET, &config), Some(Job::Thinks));
        assert_eq!(Job::of("openai:gpt-6-luna", &config), Some(Job::Talks));
        for spec in [OPUS, "off"] {
            assert_eq!(Job::of(spec, &config), None, "{spec}");
        }
    }
}
