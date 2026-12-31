//! Who should think for Dardo, asked of somebody at a terminal: from a list, with a
//! server of their own in it. Whoever they take is asked for a word first, and nothing
//! is kept before that has come. No key is said again.

use std::path::PathBuf;
use std::{io, mem};

use dardo_http::Http;
use dardo_kernel::Config;
use dardo_kernel::config::{Env, KeyPlace, split_spec, typed_address};
use dardo_kernel::redact::{self, looks_like_a_key};
use dardo_models::choose::Chosen;
use dardo_models::survey::survey;
use dardo_models::take::{check_address, models_of, take_into, with_typed};
use dardo_models::unknown;
use dardo_providers::{Is, Offer, Pick, Provider, Trouble, Where, find, key_in};

use crate::Failure;
use crate::given::Settings;
use crate::key::{left_behind, not_kept, whose};
use crate::who::state;

/// Any server that speaks like OpenAI's. Only the user knows where it is.
const THEIRS: &str = "openai-compatible";
/// What people type into a terminal to leave a program.
const LEAVES: [&str; 3] = ["exit", "quit", "salir"];
/// And here, to see the list again.
const BACK: &str = "back";
/// So many models of a server are shown.
const SHOWN: usize = 15;
const WAY_BACK: &str = "To see the list again, type back.";
const NO_NAME: &str = "That looks like a key, and not like a name.";
/// Of a server of theirs.
pub const ASKS_IT: &str = "Asking it for one word… If it has to load the model first, that takes a while.";
/// Of whoever may need none.
pub const ITS_KEY: &str = "Its key. Nothing shows while you type or paste it (Enter if it needs none):";

/// Somebody at a terminal.
pub trait Person {
    fn tell(&mut self, words: &str);
    /// Waits for a line. `None`: they are gone.
    fn ask(&mut self, question: &str) -> Option<String>;
    /// The same, and nothing shows what they type.
    fn ask_unseen(&mut self, question: &str) -> io::Result<Option<String>>;
}

pub fn leaves(typed: &str) -> bool {
    LEAVES.contains(&typed.trim().to_lowercase().as_str())
}

/// What there is to know of whoever should think.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Part {
    Address,
    Key,
    Model,
}

/// Why nobody was taken.
enum No {
    Back,
    Left,
    Failed(Failure),
}

impl From<Failure> for No {
    fn from(why: Failure) -> No {
        No::Failed(why)
    }
}

impl From<io::Error> for No {
    fn from(why: io::Error) -> No {
        No::Failed(why.into())
    }
}

/// `None`: they left, and all is as it was.
pub async fn answer(settings: &Settings, env: &Env, person: &mut dyn Person) -> Result<Option<Chosen>, Failure> {
    loop {
        // Each time anew: they may have signed in somewhere since.
        let mut question = Question {
            config: settings.clone().load(env.clone())?,
            file: settings.of_the_user(env),
            http: Http::new(),
            person: &mut *person,
            did_not: None,
        };
        let offers = survey(&question.config, &question.http).await.offers;
        match question.put(&offers).await {
            Ok(chosen) => return Ok(Some(chosen)),
            Err(No::Back) => {}
            Err(No::Left) => return Ok(None),
            Err(No::Failed(why)) => return Err(why),
        }
    }
}

struct Question<'a> {
    config: Config,
    /// Their settings, where it is written who it is.
    file: PathBuf,
    http: Http,
    person: &'a mut dyn Person,
    /// The model that was tried last and will not do. Empty: the one that nobody had named.
    did_not: Option<String>,
}

impl Question<'_> {
    async fn put(&mut self, offers: &[Offer]) -> Result<Chosen, No> {
        let pick = self.whom(&listed(offers))?;
        self.settled(pick).await
    }

    /// One of the list, or somebody else by name.
    fn whom(&mut self, listed: &[(&'static Provider, String)]) -> Result<Pick, No> {
        self.person
            .tell("Who should think for Dardo? Whoever it is gets pictures of your screen and what you ask for.");
        for (number, (_, words)) in (1..).zip(listed) {
            self.person.tell(&format!("{number:>3}  {words}"));
        }
        loop {
            let typed = self.typed("Its number, or the name of another one, such as ollama or openrouter:")?;
            if let Some((provider, _)) = numbered(&typed, listed) {
                return Ok(Pick::of(provider));
            }
            let (vendor, model) = split_spec(&typed);
            match find(&vendor) {
                Some(_) if looks_like_a_key(model) => self.person.tell(NO_NAME),
                Some(provider) => {
                    return Ok(Pick {
                        model: model.into(),
                        ..Pick::of(provider)
                    });
                }
                None if typed.is_empty() => {}
                None => self.person.tell(&unknown(&vendor).to_string()),
            }
        }
    }

    /// Asks for what is missing, until whoever it is has said a word.
    async fn settled(&mut self, mut pick: Pick) -> Result<Chosen, No> {
        let provider = pick.provider;
        let mut missing = vec![];
        let mut knows_the_way = false;
        if provider.id == THEIRS {
            self.person.tell(&format!(
                "Dardo needs its address, such as https://models.example/v1, its key if it has one, and a model of \
                 it that sees pictures. Nothing is kept before it has answered. {WAY_BACK}"
            ));
            knows_the_way = true;
            for part in [Part::Address, Part::Key, Part::Model] {
                match self.stands_elsewhere(part, provider) {
                    Some(where_it_is) => self.person.tell(&where_it_is),
                    None => missing.push(part),
                }
            }
        }
        loop {
            let said = match missing.first() {
                Some(part) => self.ask_for(*part, &mut pick).await?.map(|()| None),
                None => self.one_word(&pick).await.map(Some),
            };
            let trouble = match said {
                Ok(Some(chosen)) => return Ok(chosen),
                Ok(None) => {
                    missing.remove(0);
                    continue;
                }
                Err(trouble) => trouble,
            };
            self.person.tell(&told(&trouble, provider));
            let part = about(&trouble, provider).ok_or(No::Back)?;
            self.did_not = (part == Part::Model && !may_do_later(&trouble)).then(|| pick.model.clone());
            // To ask for it would change nothing.
            if let Some(where_it_is) = self.stands_elsewhere(part, provider) {
                self.person.tell(&where_it_is);
                return Err(No::Back);
            }
            if missing.first() != Some(&part) {
                missing.insert(0, part);
            }
            if !mem::replace(&mut knows_the_way, true) {
                self.person.tell(WAY_BACK);
            }
        }
    }

    /// Why they are not to type it here: a variable has it and counts first, or nobody could
    /// keep a key.
    fn stands_elsewhere(&self, part: Part, provider: &Provider) -> Option<String> {
        let counts = |name: &str| format!("the one in {name}, a variable of your environment, which counts first.");
        match part {
            Part::Address => {
                let name = self.config.address_variable(provider.place())?;
                Some(format!("Its address is {}", counts(&name)))
            }
            Part::Key => {
                if let Some(KeyPlace::Variable(name)) = self.config.place_of_key(provider) {
                    return Some(format!("Its key is {}", counts(name)));
                }
                let (why, whose) = (self.config.no_saved_keys()?, whose(provider.id, &self.config).ok()?);
                Some(format!(
                    "No key can be typed here. {}",
                    not_kept(&whose, why, &self.config)
                ))
            }
            Part::Model => None,
        }
    }

    /// The inner error: that is not it.
    async fn ask_for(&mut self, part: Part, pick: &mut Pick) -> Result<Result<(), Trouble>, No> {
        match part {
            Part::Address => self.address(pick),
            Part::Key => self.key(pick),
            Part::Model => self.model(pick).await,
        }
    }

    fn address(&mut self, pick: &mut Pick) -> Result<Result<(), Trouble>, No> {
        let now = match pick.address() {
            Some(address) => typed_address(address, pick.provider),
            None => self.config.address_of(pick.provider).unwrap_or_default(),
        };
        let typed = self.typed(&format!("Its address{}:", or_enter(&now)))?;
        let address = if typed.is_empty() { pick.address.clone() } else { typed };
        let there = Pick {
            address,
            ..pick.clone()
        };
        let can_be = check_address(&there, &self.config);
        // One that cannot be may have a password in it, and is not shown again.
        if can_be.is_ok() {
            *pick = there;
        }
        Ok(can_be)
    }

    fn key(&mut self, pick: &mut Pick) -> Result<Result<(), Trouble>, No> {
        let whose = whose(pick.provider.id, &self.config).map_err(Failure::Usage)?;
        let there = match with_typed(pick, &self.config) {
            Ok(there) => there,
            Err(trouble) => return Ok(Err(trouble)),
        };
        if let Some(stays) = left_behind(pick.provider, &there) {
            self.person.tell(&stays);
        }
        let question = match pick.provider.is_their_own() {
            true => ITS_KEY.replace("if it needs none", &without_a_key(pick, &there)),
            false => whose.asked(&there),
        };
        let typed = heeded(self.person.ask_unseen(&question)?)?;
        Ok(key_in(&typed).map(|key| {
            if let Some(key) = key {
                // Before anything can say it in an error.
                redact::remember([key.to_owned()]);
                pick.key = key.into();
            }
        }))
    }

    async fn model(&mut self, pick: &mut Pick) -> Result<Result<(), Trouble>, No> {
        loop {
            let models = match models_of(pick, &self.config, &self.http).await {
                Ok(models) => models,
                // They may know of one that is on no list.
                Err(trouble) if about(&trouble, pick.provider) == Some(Part::Model) => {
                    self.person.tell(&told(&trouble, pick.provider));
                    vec![]
                }
                Err(trouble) => return Ok(Err(trouble)),
            };
            let (now, question) = match &models[..] {
                [] => (&pick.model, "The name of its model"),
                // Also after another one, which did not do.
                [only] => (only, "Its model"),
                several => {
                    self.show(several);
                    (&pick.model, "Its model, by number or by name")
                }
            };
            // Enter would only try the same again.
            let is_out = |out: &String| out.is_empty() || out == now;
            let now = if self.did_not.as_ref().is_some_and(is_out) {
                String::new()
            } else {
                now.clone()
            };
            let typed = self.typed(&format!("{question}{}:", or_enter(&now)))?;
            let model = match numbered(&typed, &models) {
                Some(model) => model.clone(),
                None if typed.is_empty() => now,
                None if looks_like_a_key(&typed) => {
                    self.person.tell(NO_NAME);
                    continue;
                }
                None => typed,
            };
            if !model.is_empty() {
                pick.model = model;
                return Ok(Ok(()));
            }
        }
    }

    fn show(&mut self, models: &[String]) {
        self.person.tell(&format!("It has {} models:", models.len()));
        for (number, model) in (1..).zip(models).take(SHOWN) {
            self.person.tell(&format!("{number:>3}  {model}"));
        }
        if let Some(more @ 1..) = models.len().checked_sub(SHOWN) {
            self.person.tell(&format!("     and {more} more, by name"));
        }
    }

    async fn one_word(&mut self, pick: &Pick) -> Result<Chosen, Trouble> {
        self.person.tell(match pick.provider.is_their_own() {
            true => ASKS_IT,
            false => "Asking it for one word…",
        });
        let chosen = take_into(&self.file, pick, &self.config, &self.http).await?;
        if let Some(place) = self.config.env.vault().map(|vault| vault.name())
            && !pick.key.is_empty()
        {
            self.person.tell(&format!("Its key is in {place} now."));
        }
        Ok(chosen)
    }

    fn typed(&mut self, question: &str) -> Result<String, No> {
        heeded(self.person.ask(question))
    }
}

/// What it means to type no key. `there`: the settings with what they typed so far.
fn without_a_key(pick: &Pick, there: &Config) -> String {
    if !pick.key.is_empty() {
        return "for the one that you typed".into();
    }
    let key = there.access(pick.provider).map(|access| access.key);
    match there.place_of_key(pick.provider) {
        Some(KeyPlace::Saved(place)) if matches!(key, Ok(Ok(Some(_)))) => format!("for the one in {place}"),
        _ => "if it needs none".into(),
    }
}

/// Who has a number: the two plans, whoever could begin now, and at the end the server
/// that only the user knows.
fn listed(offers: &[Offer]) -> Vec<(&'static Provider, String)> {
    let is_ready = |offer: &&Offer| match &offer.is {
        Is::Plan(_) => true,
        _ if offer.provider.id == THEIRS => false,
        // Whatever answers there may have no models at all.
        Is::Server(found) if !found.can_think() => false,
        _ => offer.trouble(Where::Here).is_none(),
    };
    let ready = offers.iter().filter(is_ready);
    let ready = ready.map(|offer| {
        (
            offer.provider,
            format!("{} ({})", offer.provider.name, state(&offer.is)),
        )
    });
    let theirs = find(THEIRS).expect("it is in the table");
    let words = "Your own server, or any OpenAI-compatible service".to_owned();
    ready.chain([(theirs, words)]).collect()
}

/// They are numbered from 1.
fn numbered<'a, T>(typed: &str, all: &'a [T]) -> Option<&'a T> {
    all.get(typed.parse::<usize>().ok()?.checked_sub(1)?)
}

/// What they typed, unless that ends the question.
fn heeded(typed: Option<String>) -> Result<String, No> {
    let typed = typed.ok_or(No::Left)?.trim().to_owned();
    match typed.eq_ignore_ascii_case(BACK) {
        true => Err(No::Back),
        false if leaves(&typed) => Err(No::Left),
        false => Ok(typed),
    }
}

fn or_enter(now: &str) -> String {
    match now {
        "" => String::new(),
        _ => format!(" (Enter for {now})"),
    }
}

/// The table has no name for their server that they would know.
fn told(trouble: &Trouble, provider: &Provider) -> String {
    let said = trouble.to_string();
    match said.strip_prefix(provider.name) {
        _ if provider.id != THEIRS => said,
        Some(rest) => format!("It{rest}"),
        None => said.replace(provider.name, "it"),
    }
}

/// Whether the same model may do in a while, or once they paid or switched it on.
fn may_do_later(trouble: &Trouble) -> bool {
    matches!(
        trouble,
        Trouble::NoMoney { .. }
            | Trouble::NoMore { .. }
            | Trouble::Busy { .. }
            | Trouble::BrokeOff { .. }
            | Trouble::NotOn { .. }
            | Trouble::NoMemory { .. }
            | Trouble::NotKept { .. }
    )
}

/// What to ask for once more. `None`: nothing that they could type here helps.
fn about(trouble: &Trouble, provider: &Provider) -> Option<Part> {
    let part = match trouble {
        Trouble::NoAddress { .. } | Trouble::BadAddress { .. } | Trouble::Away { .. } => Part::Address,
        Trouble::NoKey { .. } | Trouble::IsNoKey | Trouble::BadKey { .. } => Part::Key,
        // Another one, or the same again.
        Trouble::NoModel { .. }
        | Trouble::NotOn { .. }
        | Trouble::Blind { .. }
        | Trouble::NoRoom { .. }
        | Trouble::NoMemory { .. }
        | Trouble::AllBlind { .. }
        | Trouble::WhichModel { .. }
        | Trouble::NoMoney { .. }
        | Trouble::NoMore { .. }
        | Trouble::Busy { .. }
        | Trouble::Slow { .. }
        | Trouble::BrokeOff { .. }
        | Trouble::NoWords { .. }
        | Trouble::Odd { .. }
        | Trouble::NotKept { .. } => Part::Model,
        Trouble::NoProgram(_)
        | Trouble::NoSignIn(_)
        | Trouble::KeyIsKept { .. }
        | Trouble::Unreached { .. }
        | Trouble::Offline { .. }
        | Trouble::Ended { .. }
        | Trouble::Closed { .. }
        | Trouble::TooOld { .. }
        | Trouble::BadSettings { .. }
        | Trouble::NotInPlan { .. }
        | Trouble::Scripted => return None,
    };
    (!provider.is_a_plan()).then_some(part)
}

#[cfg(test)]
pub mod testing {
    use std::collections::VecDeque;

    use super::*;

    /// Somebody who types these, one after another, and then is gone.
    #[derive(Default)]
    pub struct Typist {
        types: VecDeque<String>,
        /// What stood in their terminal. Of what they typed there is nothing in it.
        pub saw: Vec<String>,
    }

    impl Typist {
        pub fn new(types: &[&str]) -> Typist {
            Typist {
                types: types.iter().map(ToString::to_string).collect(),
                saw: vec![],
            }
        }
    }

    impl Person for Typist {
        fn tell(&mut self, words: &str) {
            self.saw.push(words.into());
        }

        fn ask(&mut self, question: &str) -> Option<String> {
            self.saw.push(question.into());
            self.types.pop_front()
        }

        fn ask_unseen(&mut self, question: &str) -> io::Result<Option<String>> {
            self.saw.push(format!("(unseen) {question}"));
            Ok(self.types.pop_front())
        }
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::sync::Arc;

    use dardo_http::testing::{Answer, StubServer};
    use dardo_kernel::testing::MemoryVault;
    use dardo_providers::{Found, NoList, Offered, SignIn};
    use serde_json::json;
    use tempfile::TempDir;

    use super::testing::Typist;
    use super::*;

    const ASKS_FOR_THE_KEY: &str =
        "(unseen) Its key. Nothing shows while you type or paste it (Enter if it needs none):";
    const ASKS_FOR_A_WORD: &str = "Asking it for one word… If it has to load the model first, that takes a while.";

    /// Where nobody thinks for Dardo yet.
    struct Computer {
        home: TempDir,
        vault: Arc<MemoryVault>,
        vars: Vec<(String, String)>,
    }

    impl Computer {
        fn new(vault: MemoryVault, vars: &[(&str, &str)]) -> Computer {
            let home = tempfile::tempdir().unwrap();
            let place = home.path().to_str().unwrap();
            let nobody = [("DARDO_CLAUDE_BIN", "/nowhere"), ("DARDO_CODEX_BIN", "/nowhere")];
            let all = [("HOME", place), ("USERPROFILE", place)].into_iter().chain(nobody);
            let all = all.chain(vars.iter().copied());
            Computer {
                vars: all.map(|(name, value)| (name.into(), value.into())).collect(),
                vault: Arc::new(vault),
                home,
            }
        }

        fn env(&self) -> Env {
            let env: Env = self.vars.iter().cloned().collect();
            env.with_vault(self.vault.clone())
        }

        /// Who takes `whom` and types these: what they saw, and whom they have then, or how it ended.
        async fn takes(&self, whom: &str, types: &[&str]) -> (Vec<String>, Result<String, &'static str>) {
            let mut typist = Typist::new(types);
            let settings = Settings::default();
            let mut question = Question {
                config: settings.clone().load(self.env()).unwrap(),
                file: settings.of_the_user(&self.env()),
                http: Http::new(),
                person: &mut typist,
                did_not: None,
            };
            let end = question.settled(Pick::of(find(whom).unwrap())).await;
            let end = end.map(|chosen| chosen.spec).map_err(|no| match no {
                No::Back => "back",
                No::Left => "left",
                No::Failed(why) => panic!("{why}"),
            });
            (typist.saw, end)
        }

        fn wrote(&self, settings: &str) {
            let file = self.file();
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            fs::write(file, settings).unwrap();
        }

        fn file(&self) -> PathBuf {
            self.home.path().join(".config/dardo/config.toml")
        }

        /// What is kept: the settings, and the keys.
        fn has(&self) -> (String, Vec<(String, String)>) {
            let settings = fs::read_to_string(self.file()).unwrap_or_default();
            (settings, self.vault.keys().into_iter().collect())
        }
    }

    fn refuses(code: u16, why: &str) -> Answer {
        Answer::status(code, json!({"error": {"message": why}}).to_string())
    }

    fn one(name: &str, key: &str) -> Vec<(String, String)> {
        vec![(name.into(), key.into())]
    }

    /// As a key lies there that was given for the address of this one.
    fn for_it(key: &str, server: &StubServer) -> String {
        format!("{key} {}", server.url("/v1"))
    }

    #[tokio::test]
    async fn a_server_of_their_own_is_kept_once_it_has_said_a_word() {
        let server = StubServer::start([Answer::models(&["a", "b"]), Answer::words("Yellow")]);
        let computer = Computer::new(MemoryVault::default(), &[]);
        let address = server.url("/v1");
        let copied = format!("{address}/chat/completions");
        let (saw, taken) = computer.takes(THEIRS, &[&copied, " k-typed-1234 ", "2"]).await;
        assert_eq!(taken, Ok("openai-compatible:b".into()));
        assert_eq!(
            saw[1..],
            [
                "Its address (Enter for http://localhost:8000/v1):",
                ASKS_FOR_THE_KEY,
                "It has 2 models:",
                "  1  a",
                "  2  b",
                "Its model, by number or by name:",
                ASKS_FOR_A_WORD,
                "Its key is in the test's memory now.",
            ]
        );
        let requests = server.requests();
        assert_eq!(requests[0].header("authorization"), Some("Bearer k-typed-1234"));
        assert_eq!(requests[1].json()["model"], "b");

        let (settings, keys) = computer.has();
        assert_eq!(keys, one(THEIRS, &for_it("k-typed-1234", &server)));
        let said = [("base_urls", &*address), ("provider", "openai-compatible:b")];
        for (name, value) in said {
            assert!(settings.contains(name) && settings.contains(value), "{settings}");
        }
        assert!(!settings.contains("k-typed"), "{settings}");
    }

    #[tokio::test]
    async fn what_fails_is_said_and_asked_for_again() {
        let list = || Answer::models(&["sees", "blind"]);
        let server = StubServer::start([
            refuses(401, "Incorrect API key provided: k-wrong-1234"),
            list(),
            Answer::words("Blue"),
            list(),
            list(),
            refuses(400, "This model does not support image input."),
            list(),
            Answer::words("Yellow"),
        ]);
        let computer = Computer::new(MemoryVault::default(), &[]);
        let address = server.url("/v1");
        let types = [
            "http://far.example/v1",
            &address,
            "k-wrong-1234",
            "two words",
            "k-right-1234",
            "blind",
            // Nothing, the same once more, and then the other one.
            "",
            "blind",
            "1",
        ];
        let (saw, taken) = computer.takes(THEIRS, &types).await;
        assert_eq!(taken, Ok("openai-compatible:sees".into()), "{saw:#?}");
        let mut rest = saw.iter();
        for words in [
            "That address begins with http://, so others on the way could read your key and your screen. It has to begin with https://.",
            "Its address (Enter for http://localhost:8000/v1):",
            ASKS_FOR_THE_KEY,
            "It does not accept this key.",
            "(unseen) Its key. Nothing shows while you type or paste it (Enter for the one that you typed):",
            "That is no key: it has a space in it, or a sign that no key has.",
            "Its model, by number or by name:",
            "“blind” takes no pictures, and Dardo has to show it the screen.",
            "Its model, by number or by name:",
            "Its model, by number or by name:",
            "“blind” takes no pictures, and Dardo has to show it the screen.",
        ] {
            assert!(
                rest.any(|line| line == words),
                "{words}\nis not in its place in {saw:#?}"
            );
        }
        assert!(!saw.concat().contains("-1234"), "{saw:#?}");
        assert_eq!(computer.has().1, one(THEIRS, &for_it("k-right-1234", &server)));
    }

    #[tokio::test]
    async fn the_only_one_that_sees_is_offered_after_another_that_does_not() {
        let list = || Answer::ok(r#"{"data": [{"id": "blind", "type": "llm"}, {"id": "sees", "type": "vlm"}]}"#);
        let refuses = refuses(400, "This model does not support image input.");
        let server = StubServer::start([list(), refuses, list(), Answer::words("Yellow")]);
        let computer = Computer::new(MemoryVault::default(), &[]);
        let (saw, taken) = computer.takes(THEIRS, &[&server.url("/v1"), "", "blind", ""]).await;
        assert_eq!(taken, Ok("openai-compatible:sees".into()), "{saw:#?}");
        let last = saw.iter().rfind(|line| line.starts_with("Its model"));
        assert_eq!(last.unwrap(), "Its model (Enter for sees):");
    }

    /// They press it without a look at what it stands for.
    #[tokio::test]
    async fn enter_is_for_a_model_that_may_do() {
        let list = || Answer::models(&["m"]);
        for (fails, asks, types) in [
            (Answer::words("Blue"), "Its model:", "1"),
            (Answer::words(""), "Its model:", "m"),
            // It may do now.
            (refuses(503, "overloaded"), "Its model (Enter for m):", ""),
            (refuses(402, "Insufficient credits"), "Its model (Enter for m):", ""),
        ] {
            let server = StubServer::start([list(), fails, list(), Answer::words("Yellow")]);
            let computer = Computer::new(MemoryVault::default(), &[]);
            let (saw, taken) = computer.takes(THEIRS, &[&server.url("/v1"), "", "", types]).await;
            assert_eq!(taken, Ok("openai-compatible:m".into()), "{saw:#?}");
            let last = saw.iter().rfind(|line| line.starts_with("Its model"));
            assert_eq!(last.unwrap(), asks, "{saw:#?}");
        }
    }

    #[tokio::test]
    async fn whoever_goes_back_or_leaves_has_what_they_had() {
        let server = StubServer::start(std::iter::repeat_with(|| Answer::models(&["m"])).take(8));
        let address = server.url("/v1");
        for (types, end) in [
            (&["Back"][..], "back"),
            (&["exit"], "left"),
            // They closed it.
            (&[], "left"),
            (&[&address, "back"], "back"),
            (&[&address, "k-typed", " Quit"], "left"),
        ] {
            let computer = Computer::new(MemoryVault::with(&[("groq", "k")]), &[]);
            computer.wrote("# mine\n");
            assert_eq!(computer.takes(THEIRS, types).await.1, Err(end), "{types:?}");
            assert_eq!(computer.has(), ("# mine\n".into(), one("groq", "k")));
        }
    }

    /// Nor does it go to anybody.
    #[tokio::test]
    async fn a_key_in_another_place_is_not_said_again() {
        let server = StubServer::start([Answer::models(&["m"]), Answer::models(&["m"])]);
        let address = server.url("/v1");
        let key = "a1B2".repeat(8);
        let hides = "https://ana:pw-1234@models.example/v1";
        let computer = Computer::new(MemoryVault::default(), &[]);
        let (saw, _) = computer.takes(THEIRS, &[hides, &address, "", &key, "exit"]).await;
        let all = saw.concat();
        assert!(saw.iter().any(|line| line == NO_NAME), "{all}");
        assert!(!all.contains("pw-1234") && !all.contains(&key), "{all}");
        assert!(server.requests().iter().all(|request| request.path == "/v1/models"));
    }

    #[tokio::test]
    async fn where_no_key_can_be_kept_they_read_where_it_can_go() {
        let no_place = "No key can be typed here. There is no keyring here. GNOME Keyring, KWallet and KeePassXC \
                        are one. Set OPENAI_COMPATIBLE_API_KEY in your environment instead.";
        // Whoever needs none goes on.
        let server = StubServer::start([Answer::models(&["m"]), Answer::words("yellow")]);
        let computer = Computer::new(MemoryVault::missing(), &[]);
        let (saw, taken) = computer.takes(THEIRS, &[&server.url("/v1"), ""]).await;
        assert_eq!(taken, Ok("openai-compatible:m".into()));
        assert!(saw.contains(&no_place.to_owned()), "{saw:#?}");
        assert!(!saw.concat().contains("(unseen)"));

        let locked = StubServer::start([refuses(401, "Missing API key")]);
        let (saw, taken) = computer.takes(THEIRS, &[&locked.url("/v1")]).await;
        assert_eq!(taken, Err("back"));
        assert_eq!(saw[saw.len() - 2..], ["It needs a key.", no_place]);
    }

    /// To ask for what counts for nothing would go on for ever.
    #[tokio::test]
    async fn what_a_variable_says_is_asked_of_nobody() {
        let server = StubServer::start([
            Answer::models(&["m"]),
            Answer::words("yellow"),
            refuses(401, "Invalid API key"),
        ]);
        let address = server.url("/v1");
        let set = [
            ("DARDO_OPENAI_COMPATIBLE_BASE_URL", &*address),
            ("OPENAI_COMPATIBLE_API_KEY", "k-set-1234"),
        ];
        let computer = Computer::new(MemoryVault::default(), &set);
        let (saw, taken) = computer.takes(THEIRS, &[""]).await;
        assert_eq!(taken, Ok("openai-compatible:m".into()));
        let first = "a variable of your environment, which counts first.";
        assert_eq!(
            saw[1..4],
            [
                format!("Its address is the one in DARDO_OPENAI_COMPATIBLE_BASE_URL, {first}"),
                format!("Its key is the one in OPENAI_COMPATIBLE_API_KEY, {first}"),
                "Its model (Enter for m):".into(),
            ]
        );
        assert_eq!(server.requests()[1].header("authorization"), Some("Bearer k-set-1234"));

        let (saw, taken) = computer.takes(THEIRS, &[]).await;
        assert_eq!(taken, Err("back"));
        assert_eq!(saw[saw.len() - 2], "It does not accept this key.");
    }

    #[tokio::test]
    async fn a_saved_key_goes_to_the_address_that_it_was_given_for() {
        let [before, after] = [(); 2].map(|()| StubServer::start([Answer::models(&["m"]), Answer::words("yellow")]));
        let kept = for_it("k-saved", &before);
        let computer = Computer::new(MemoryVault::with(&[(THEIRS, &kept)]), &[]);
        computer.wrote(&format!("[base_urls]\nopenai-compatible = \"{}\"\n", before.url("/v1")));
        let (saw, taken) = computer.takes(THEIRS, &["", "", ""]).await;
        assert!(taken.is_ok(), "{saw:#?}");
        assert_eq!(saw[1], format!("Its address (Enter for {}):", before.url("/v1")));
        assert!(
            saw[2].ends_with("(Enter for the one in the test's memory):"),
            "{saw:#?}"
        );
        assert_eq!(before.requests()[0].header("authorization"), Some("Bearer k-saved"));

        let (saw, taken) = computer.takes(THEIRS, &[&after.url("/v1"), "", ""]).await;
        assert!(taken.is_ok(), "{saw:#?}");
        let stays = format!(
            "The key in the test's memory is for {}, and does not go to {}.",
            before.url("/v1"),
            after.url("/v1")
        );
        assert_eq!(saw[2..4], [stays, ASKS_FOR_THE_KEY.into()]);
        assert!(
            after
                .requests()
                .iter()
                .all(|request| request.header("authorization").is_none())
        );
        assert_eq!(computer.has().1, one(THEIRS, &kept), "for whoever goes back");
    }

    /// Their file has another address for it than when they saved the key.
    #[tokio::test]
    async fn a_service_that_was_moved_asks_for_the_key_of_there() {
        let server = StubServer::start([Answer::words("ok")]);
        let computer = Computer::new(MemoryVault::with(&[("groq", "gsk-saved")]), &[]);
        computer.wrote(&format!("[base_urls]\ngroq = \"{}\"\n", server.url("/v1")));
        let (saw, taken) = computer.takes("groq", &["gsk-typed"]).await;
        assert!(taken.is_ok(), "{saw:#?}");
        let there = server.url("/v1");
        let stays =
            format!("The key in the test's memory is for https://api.groq.com/openai/v1, and does not go to {there}.");
        assert_eq!(saw[1..4], ["Groq needs a key.", WAY_BACK, &stays]);
        let asks = format!("(unseen) Dardo has Groq at {there}, and the key goes there. Nothing shows");
        assert!(saw[4].starts_with(&asks), "{saw:#?}");
        let sent = server.requests();
        assert_eq!(sent.len(), 1, "nothing went there without it");
        assert_eq!(sent[0].header("authorization"), Some("Bearer gsk-typed"));
        assert_eq!(computer.has().1, one("groq", &for_it("gsk-typed", &server)));
    }

    /// Its table says where it is and which model it has to begin with.
    #[tokio::test]
    async fn a_service_is_asked_for_what_is_missing() {
        let server = StubServer::start([Answer::words("ok")]);
        let computer = Computer::new(MemoryVault::default(), &[("DARDO_GROQ_BASE_URL", &server.url("/v1"))]);
        let (saw, taken) = computer.takes("groq", &["gsk-typed"]).await;
        assert!(taken.unwrap().starts_with("groq:"));
        assert_eq!(saw[..3], ["Asking it for one word…", "Groq needs a key.", WAY_BACK]);
        assert!(saw[3].starts_with("(unseen) Dardo has Groq at http://"), "{saw:#?}");
        assert_eq!(computer.has().1, one("groq", &for_it("gsk-typed", &server)));

        // Of a plan there is nothing to type.
        let (saw, taken) = computer.takes("claude-code", &[]).await;
        assert_eq!(taken, Err("back"));
        assert!(saw[1].starts_with("Dardo does not find Claude Code on this computer."));
    }

    #[tokio::test]
    async fn of_many_models_the_first_are_shown_and_all_have_a_number() {
        let names: Vec<String> = (1..=20).map(|number| format!("m-{number}")).collect();
        let names: Vec<&str> = names.iter().map(String::as_str).collect();
        let server = StubServer::start([Answer::models(&names), Answer::words("yellow")]);
        let computer = Computer::new(MemoryVault::default(), &[]);
        let (saw, taken) = computer.takes(THEIRS, &[&server.url("/v1"), "", "17"]).await;
        assert_eq!(taken, Ok("openai-compatible:m-17".into()));
        assert!(saw.contains(&" 15  m-15".to_owned()) && !saw.concat().contains("m-16"));
        assert!(saw.contains(&"     and 5 more, by name".to_owned()), "{saw:#?}");
    }

    #[test]
    fn whoever_could_begin_now_has_a_number() {
        let found = |models| {
            Is::Server(Found {
                address: "http://localhost:1/v1".into(),
                models,
            })
        };
        let one = || {
            Ok(vec![Offered {
                id: "m".into(),
                sees: None,
                ..Offered::default()
            }])
        };
        let service = |key: Option<&str>| Is::Service {
            key: key.map(String::from),
            address: Ok("https://api.example/v1".into()),
        };
        let offers = [
            ("claude-code", Is::Plan(SignIn::NotInstalled)),
            ("openai", service(Some("$OPENAI_API_KEY"))),
            ("groq", service(None)),
            ("lmstudio", found(one())),
            ("vllm", found(Err(NoList::Nobody))),
            // A page that somebody writes listens there, too.
            ("llama-cpp", found(Err(NoList::Status(404)))),
            (THEIRS, found(one())),
        ];
        let offers = offers.map(|(id, is)| Offer {
            provider: find(id).unwrap(),
            is,
        });
        let words: Vec<String> = listed(&offers).into_iter().map(|(_, words)| words).collect();
        assert_eq!(
            words,
            [
                "Claude Code (not found)",
                "OpenAI (key in $OPENAI_API_KEY)",
                "LM Studio (1 model)",
                "Your own server, or any OpenAI-compatible service",
            ]
        );
    }

    #[test]
    fn they_are_taken_by_number_or_by_name() {
        let key = "a1B2".repeat(8);
        let numbers = [("openai", "One"), (THEIRS, "Two")].map(|(id, words)| (find(id).unwrap(), words.to_owned()));
        let computer = Computer::new(MemoryVault::default(), &[]);
        for (types, taken, said) in [
            (&["2"][..], "openai-compatible:", ""),
            (&["", "Grok"], "xai:", ""),
            (&["vllm:my/model"], "vllm:my/model", ""),
            (
                &["3", "1"],
                "openai:",
                "unknown provider vendor '3' (dardo models lists them all)",
            ),
            (&["supergrok", "1"], "openai:", "It is not clear yet"),
            (&[&format!("groq:{key}"), "1"], "openai:", NO_NAME),
            (&[&key, "1"], "openai:", "that looks like a key"),
        ] {
            let mut typist = Typist::new(types);
            let mut question = Question {
                config: Config::default(),
                file: computer.file(),
                http: Http::new(),
                person: &mut typist,
                did_not: None,
            };
            let Ok(pick) = question.whom(&numbers) else {
                panic!("{types:?}")
            };
            assert_eq!(format!("{}:{}", pick.provider.id, pick.model), taken);
            assert_eq!(typist.saw[1..3], ["  1  One", "  2  Two"]);
            assert!(typist.saw[4..].concat().contains(said), "{:?}", typist.saw);
            assert!(!typist.saw.concat().contains(&key), "{types:?}");
        }
    }

    #[tokio::test]
    async fn whoever_goes_back_sees_the_list_again() {
        let computer = Computer::new(MemoryVault::default(), &[]);
        let mut typist = Typist::new(&[THEIRS, "back", "exit"]);
        let answer = answer(&Settings::default(), &computer.env(), &mut typist).await;
        assert_eq!(answer, Ok(None));
        let lists = typist
            .saw
            .iter()
            .filter(|line| line.starts_with("Who should think for Dardo?"));
        assert_eq!(lists.count(), 2, "{:#?}", typist.saw);
    }
}
