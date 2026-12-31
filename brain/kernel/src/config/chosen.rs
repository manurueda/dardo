//! Which of their models the user has chosen of each AI, and how much it is to think. It stands in the
//! settings, and the app that starts a brain changes it while that runs: the next order goes by it.
//!
//! Whoever thinks says here that a model was refused, and which one goes on. Everybody goes by that from then
//! on, also when nobody was looking, and the user is told once.

use std::collections::BTreeMap;
use std::sync::Arc;

use dardo_providers::{Choice, Kept, Provider, find};
use tokio::sync::watch::{Receiver, Sender};

use super::{Config, split_spec};
use crate::egress::gets_words;

/// What Dardo asks ChatGPT for by itself.
const USUAL_OF_CODEX: &str = "low";

/// One for all who think in a program. It knows what was refused for as long as that runs.
#[derive(Debug, Clone)]
pub struct Chosen(Arc<Sender<Now>>);

/// What holds now.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Now {
    /// Since the brain began. `None`: its settings hold.
    since: Option<Since>,
    /// The oldest one first.
    pub refused: Vec<Refused>,
}

/// In place of what the settings of the brain say of the same name.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct Since {
    provider: String,
    live_provider: String,
    models: BTreeMap<String, String>,
    efforts: BTreeMap<String, String>,
}

/// They do not have this model, or not for this user.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refused {
    /// The id that whoever offers it has in the table.
    pub of: String,
    pub model: String,
    /// This one thinks from then on.
    pub instead: Choice,
    /// There is no such model for anybody. Otherwise they may lack it, or only for now.
    pub is_gone: bool,
}

impl Default for Chosen {
    fn default() -> Chosen {
        Chosen(Arc::new(Sender::new(Now::default())))
    }
}

impl Chosen {
    /// What there is now, and then each change.
    pub fn follow(&self) -> Receiver<Now> {
        self.0.subscribe()
    }

    /// Another brain begins, with the settings as they are now. What was refused stays so.
    pub fn begins(&self) {
        self.0.send_if_modified(|now| now.since.take().is_some());
    }

    /// `model` was refused, and `instead` thinks from now on. Only the first time is news.
    pub fn refuse(&self, of: &str, model: &str, instead: &Choice) {
        self.goes_on(of, model, instead, false);
    }

    /// The same of one that nobody has any more: their settings need not name it again.
    pub fn gone(&self, of: &str, model: &str, instead: &Choice) {
        self.goes_on(of, model, instead, true);
    }

    fn goes_on(&self, of: &str, model: &str, instead: &Choice, is_gone: bool) {
        let refused = Refused {
            of: of.into(),
            model: model.into(),
            instead: instead.clone(),
            is_gone,
        };
        self.0.send_if_modified(|now| {
            let is_new = now.instead_of(of, model).is_none() && instead.id != model;
            if is_new {
                now.refused.push(refused);
            }
            is_new
        });
    }

    /// Who thinks in place of a model that was refused. `None`: it was not.
    pub fn instead_of(&self, of: &str, model: &str) -> Option<Choice> {
        self.0.borrow().instead_of(of, model).cloned()
    }
}

impl Now {
    fn instead_of(&self, of: &str, model: &str) -> Option<&Choice> {
        let is_it = |one: &&Refused| one.of == of && one.model == model;
        self.refused.iter().find(is_it).map(|one| &one.instead)
    }

    /// `spec`, or who goes on for it: that one can have been refused, too.
    fn goes_on(&self, spec: &str) -> String {
        let (of, named) = split_spec(spec);
        let mut model = named;
        for _ in &self.refused {
            match self.instead_of(&of, model) {
                Some(instead) => model = &instead.id,
                None => break,
            }
        }
        match model == named {
            true => spec.into(),
            false => format!("{of}:{model}"),
        }
    }
}

impl Config {
    /// These settings with what the user has chosen since they were read, and without what was refused. Whoever
    /// begins to think goes by them.
    pub fn now(&self) -> Config {
        let now = self.chosen.0.borrow();
        let mut config = self.clone();
        if let Some(since) = now.since.clone() {
            Since {
                provider: config.provider,
                live_provider: config.live_provider,
                models: config.models,
                efforts: config.efforts,
            } = since;
        }
        config.provider = now.goes_on(&config.provider);
        config.live_provider = now.goes_on(&config.live_provider);
        config.asks_codex();
        config
    }

    /// The user wants this of `provider`.
    pub fn choose(&mut self, provider: &Provider, kept: &Kept) {
        self.models.insert(provider.id.into(), kept.model.clone());
        self.efforts.insert(provider.id.into(), kept.effort.clone());
        self.asks_codex();
        let is_theirs = |spec: &str| find(&split_spec(spec).0).is_some_and(|other| other.id == provider.id);
        if is_theirs(&self.provider) {
            self.provider = self.whole(provider.id);
        }
        // A service of theirs that hears by itself is another one.
        if is_theirs(&self.live_provider) && gets_words(&self.live_provider) {
            self.live_provider = self.whole(provider.id);
        }
    }

    /// Whoever runs with settings that were these goes by them as they are now, from the next order on. What was
    /// refused before is tried again: they want it once more, or have another plan.
    pub fn tell(&self) {
        let since = Since {
            provider: self.provider.clone(),
            live_provider: self.live_provider.clone(),
            models: self.models.clone(),
            efforts: self.efforts.clone(),
        };
        self.chosen.0.send_replace(Now {
            since: Some(since),
            refused: vec![],
        });
    }

    /// `spec` with a model: the one that they chose of that AI, or the one to start with. One that names a model
    /// stays as it is.
    pub(super) fn whole(&self, spec: &str) -> String {
        let (vendor, model) = split_spec(spec);
        let provider = find(&vendor).filter(|_| model.is_empty());
        let model = provider.and_then(|provider| self.model_of(provider));
        match provider.zip(model) {
            Some((provider, model)) => format!("{}:{model}", provider.id),
            None => spec.into(),
        }
    }

    /// Whoever wrote down a model with whom they want to think has chosen it.
    pub(super) fn keeps_the_named(&mut self) {
        let (vendor, model) = split_spec(&self.provider);
        if let Some(of) = find(&vendor) {
            let chosen = if of.start == Some(model) { "" } else { model };
            self.models.insert(of.id.into(), chosen.into());
        }
    }

    /// The one of its models that thinks while nobody names another one. `None`: it has none to start with, and
    /// they have chosen none.
    pub fn model_of(&self, provider: &Provider) -> Option<&str> {
        let chosen = self.models.get(provider.id).map(|model| model.trim());
        chosen.filter(|model| !model.is_empty()).or(provider.start)
    }

    /// How much whoever this is is to think, as the user chose it. `None`: as Dardo asks for by itself.
    pub fn effort_of(&self, provider: &Provider) -> Option<&str> {
        if self.is_quick {
            return None;
        }
        let older = match provider.id {
            "chatgpt" if self.codex_effort != USUAL_OF_CODEX => &self.codex_effort,
            // That one was told to think by another setting.
            "ollama" if !self.ollama_thinks(self.model_of(provider).unwrap_or_default()) => "",
            _ if provider.is_their_own() => &self.reasoning_effort,
            _ => "",
        };
        let effort = self.efforts.get(provider.id).map_or(older, String::as_str).trim();
        (!effort.is_empty()).then_some(effort)
    }

    /// ChatGPT had a setting of its own for that before the others had one.
    pub(super) fn asks_codex(&mut self) {
        if let Some(effort) = self.efforts.get("chatgpt") {
            let effort = effort.trim();
            self.codex_effort = if effort.is_empty() { USUAL_OF_CODEX } else { effort }.into();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Think;

    fn choice(id: &str) -> Choice {
        Choice {
            id: id.into(),
            name: id.to_uppercase(),
            efforts: vec!["low".into()],
            effort: Some("low".into()),
            recommended: false,
        }
    }

    fn kept(model: &str, effort: &str) -> Kept {
        Kept {
            model: model.into(),
            effort: effort.into(),
        }
    }

    fn of(id: &str) -> &'static Provider {
        find(id).expect("somebody of the table")
    }

    fn both(spec: &str) -> Config {
        Config {
            provider: spec.into(),
            live_provider: spec.into(),
            ..Config::default()
        }
    }

    fn specs(config: &Config) -> [String; 2] {
        [config.provider.clone(), config.live_provider.clone()]
    }

    #[test]
    fn the_next_order_goes_by_what_they_chose_last() {
        let (claude, chatgpt) = (of("claude-code"), of("chatgpt"));
        let of_a_brain = both("claude-code:claude-sonnet-5-6");
        let mut of_the_app = of_a_brain.clone();
        assert_eq!(specs(&of_a_brain.now()), ["claude-code:claude-sonnet-5-6"; 2]);
        assert_eq!(of_a_brain.now().effort_of(claude), None);
        of_the_app.choose(claude, &kept("claude-opus-5-6", "high"));
        of_the_app.choose(chatgpt, &kept("", "xhigh"));
        assert_eq!(
            specs(&of_a_brain.now()),
            ["claude-code:claude-sonnet-5-6"; 2],
            "it is not kept yet"
        );
        of_the_app.tell();
        for now in [of_a_brain.now(), of_the_app.clone()] {
            assert_eq!(specs(&now), ["claude-code:claude-opus-5-6"; 2]);
            let efforts = [now.effort_of(claude), now.effort_of(chatgpt)];
            assert_eq!((efforts, &*now.codex_effort), ([Some("high"), Some("xhigh")], "xhigh"));
        }
        // What is recommended is nothing chosen.
        of_the_app.choose(claude, &kept("", ""));
        of_the_app.choose(chatgpt, &kept("", ""));
        of_the_app.tell();
        let now = of_a_brain.now();
        assert_eq!(specs(&now), ["claude-code:claude-sonnet-5-6"; 2]);
        let efforts = [now.effort_of(claude), now.effort_of(chatgpt)];
        assert_eq!((efforts, &*now.codex_effort), ([None, None], "low"));
    }

    #[test]
    fn whoever_talks_and_is_another_one_goes_on_as_before() {
        for talks in [
            "off",
            "gemini-live:gemini-live-1",
            "claude-code:claude-haiku-5-5",
            "openai:gpt-realtime",
        ] {
            let mut config = Config {
                live_provider: talks.into(),
                ..both("openai:gpt-6-luna")
            };
            config.choose(of("openai"), &kept("gpt-6.1-terra", ""));
            assert_eq!(specs(&config), ["openai:gpt-6.1-terra", talks]);
        }
        // And of whoever does not think it is only kept.
        let mut config = both("claude-code:claude-sonnet-5-6");
        config.choose(of("gemini"), &kept("gemini-4-neon", "high"));
        config.tell();
        assert_eq!(specs(&config.now()), ["claude-code:claude-sonnet-5-6"; 2]);
        assert_eq!(config.whole("gemini"), "gemini:gemini-4-neon");
    }

    #[test]
    fn an_effort_that_an_older_version_kept_holds_until_they_choose_another() {
        let (chatgpt, vllm, ollama) = (of("chatgpt"), of("vllm"), of("ollama"));
        let mut older = Config {
            codex_effort: "high".into(),
            reasoning_effort: "medium".into(),
            ..both("chatgpt:default")
        };
        assert_eq!(
            [older.effort_of(chatgpt), older.effort_of(vllm)],
            [Some("high"), Some("medium")]
        );
        assert_eq!(older.effort_of(of("openai")), None, "that was for servers of theirs");
        assert_eq!(older.effort_of(ollama), None, "it thinks only where they said so");
        older.ollama.think = Think::All(true);
        assert_eq!(older.effort_of(ollama), Some("medium"));
        older.choose(chatgpt, &kept("", ""));
        for theirs in [vllm, ollama] {
            older.choose(theirs, &kept("m", ""));
        }
        assert_eq!([chatgpt, vllm, ollama].map(|of| older.effort_of(of)), [None; 3]);
        assert_eq!(older.now().codex_effort, "low");
    }

    #[test]
    fn whoever_goes_on_for_a_refused_model_does_so_everywhere_and_is_news_once() {
        let config = both("chatgpt:large");
        let mut news = config.chosen.follow();
        for _ in 0..3 {
            config.chosen.refuse("chatgpt", "large", &choice("small"));
        }
        assert!(news.has_changed().unwrap());
        assert_eq!(news.borrow_and_update().refused.len(), 1);
        config.chosen.refuse("chatgpt", "large", &choice("small"));
        assert!(!news.has_changed().unwrap(), "they were told");
        assert_eq!(specs(&config.now()), ["chatgpt:small"; 2]);
        // Of the same name, and of somebody else.
        assert_eq!(config.chosen.instead_of("openai", "large"), None);
        config.chosen.refuse("chatgpt", "small", &choice("least"));
        assert_eq!(specs(&config.now()), ["chatgpt:least"; 2]);
        // The next brain knows it, too.
        config.chosen.begins();
        assert_eq!(specs(&config.now()), ["chatgpt:least"; 2]);
    }

    #[test]
    fn two_that_name_each_other_end_somewhere() {
        let config = both("chatgpt:large");
        config.chosen.refuse("chatgpt", "large", &choice("small"));
        config.chosen.refuse("chatgpt", "small", &choice("large"));
        config.chosen.refuse("chatgpt", "same", &choice("same"));
        assert!(config.now().provider.starts_with("chatgpt:"));
        assert_eq!(config.chosen.instead_of("chatgpt", "same"), None);
    }

    #[test]
    fn whoever_chooses_a_refused_one_again_gets_another_try() {
        let mut config = both("chatgpt:large");
        config.chosen.refuse("chatgpt", "large", &choice("small"));
        config.choose(of("chatgpt"), &kept("large", ""));
        config.tell();
        assert_eq!(specs(&config.now()), ["chatgpt:large"; 2]);
    }

    #[test]
    fn the_next_brain_begins_with_the_settings_as_they_are_then() {
        let mut config = both("claude-code:claude-sonnet-5-6");
        config.choose(of("claude-code"), &kept("claude-opus-5-6", ""));
        config.tell();
        config.chosen.begins();
        let next = Config {
            chosen: config.chosen.clone(),
            ..both("claude-code:claude-haiku-5-5")
        };
        assert_eq!(specs(&next.now()), ["claude-code:claude-haiku-5-5"; 2]);
    }
}
