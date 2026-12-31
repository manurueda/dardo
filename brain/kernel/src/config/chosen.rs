//! What the user has chosen of whoever thinks: which of their models, and how much it is to think. The app
//! that starts a brain changes it while that runs, and the next order goes by it.
//!
//! Whoever thinks says here that a model was refused, and which one goes on. Everybody goes by that from then
//! on, also when nobody was looking, and the user is told once.

use std::collections::BTreeMap;
use std::sync::Arc;

use dardo_providers::Choice;
use tokio::sync::watch::{Receiver, Sender};

use super::{Config, split_spec};

/// One for all who think in a program. It knows what was refused for as long as that runs.
#[derive(Debug, Clone)]
pub struct Chosen(Arc<Sender<Now>>);

/// What holds now.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Now {
    /// Since the brain began. `None`: its settings hold.
    pub since: Option<Since>,
    /// The oldest one first.
    pub refused: Vec<Refused>,
}

/// In place of what the settings of the brain say.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Since {
    /// `vendor:model`: who thinks, and who talks in Live.
    pub thinks: String,
    pub talks: String,
    /// How much, by the id of whoever thinks. Those that are not here think as much as Dardo asks for by itself.
    pub efforts: BTreeMap<String, String>,
}

/// They do not have this model, or not for this user.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refused {
    /// The id that whoever offers it has in the table.
    pub of: String,
    pub model: String,
    /// This one thinks from then on.
    pub instead: Choice,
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

    /// They have chosen. What was refused before is tried again: they want it once more, or have another plan.
    pub fn choose(&self, since: Since) {
        let now = Now {
            since: Some(since),
            refused: vec![],
        };
        self.0.send_if_modified(|was| {
            let is_new = *was != now;
            *was = now;
            is_new
        });
    }

    /// `model` was refused, and `instead` thinks from now on. Only the first time is news.
    pub fn refuse(&self, of: &str, model: &str, instead: &Choice) {
        let refused = Refused {
            of: of.into(),
            model: model.into(),
            instead: instead.clone(),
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
        let refused = self.refused.iter().find(|one| one.of == of && one.model == model)?;
        Some(&refused.instead)
    }

    /// `spec`, or who goes on for it: that one can have been refused, too.
    fn goes_on(&self, spec: &str) -> String {
        let (of, model) = split_spec(spec);
        let mut model = model;
        for _ in &self.refused {
            match self.instead_of(&of, model) {
                Some(instead) => model = &instead.id,
                None => break,
            }
        }
        if model == split_spec(spec).1 {
            spec.into()
        } else {
            format!("{of}:{model}")
        }
    }
}

impl Config {
    /// Who thinks for the next order, as `vendor:model`: `provider`, or whom the user has chosen since.
    pub fn thinks(&self) -> String {
        let now = self.chosen.0.borrow();
        now.goes_on(now.since.as_ref().map_or(&*self.provider, |since| &*since.thinks))
    }

    /// Who talks in Live, in the same way.
    pub fn talks(&self) -> String {
        let now = self.chosen.0.borrow();
        now.goes_on(now.since.as_ref().map_or(&*self.live_provider, |since| &*since.talks))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn choice(id: &str) -> Choice {
        Choice {
            id: id.into(),
            name: id.to_uppercase(),
            efforts: vec!["low".into()],
            effort: Some("low".into()),
            recommended: false,
        }
    }

    fn config() -> Config {
        Config {
            provider: "chatgpt:large".into(),
            live_provider: "chatgpt:large".into(),
            ..Config::default()
        }
    }

    #[test]
    fn the_next_order_goes_by_what_they_chose_last() {
        let config = config();
        let of_a_session = config.clone();
        assert_eq!(
            (config.thinks(), config.talks()),
            ("chatgpt:large".into(), "chatgpt:large".into())
        );
        config.chosen.choose(Since {
            thinks: "chatgpt:small".into(),
            talks: "claude-code:m".into(),
            ..Since::default()
        });
        let now = (of_a_session.thinks(), of_a_session.talks());
        assert_eq!(now, ("chatgpt:small".into(), "claude-code:m".into()));
    }

    #[test]
    fn whoever_goes_on_for_a_refused_model_does_so_everywhere_and_is_news_once() {
        let config = config();
        let mut news = config.chosen.follow();
        for _ in 0..3 {
            config.chosen.refuse("chatgpt", "large", &choice("small"));
        }
        assert!(news.has_changed().unwrap());
        assert_eq!(news.borrow_and_update().refused.len(), 1);
        config.chosen.refuse("chatgpt", "large", &choice("small"));
        assert!(!news.has_changed().unwrap(), "they were told");
        assert_eq!(config.thinks(), "chatgpt:small");
        // Of the same name, and of somebody else.
        assert_eq!(config.chosen.instead_of("openai", "large"), None);
        config.chosen.refuse("chatgpt", "small", &choice("least"));
        assert_eq!(
            (config.thinks(), config.talks()),
            ("chatgpt:least".into(), "chatgpt:least".into())
        );
    }

    #[test]
    fn two_that_name_each_other_end_somewhere() {
        let config = config();
        config.chosen.refuse("chatgpt", "large", &choice("small"));
        config.chosen.refuse("chatgpt", "small", &choice("large"));
        config.chosen.refuse("chatgpt", "same", &choice("same"));
        assert!(config.thinks().starts_with("chatgpt:"));
        assert_eq!(config.chosen.instead_of("chatgpt", "same"), None);
    }

    #[test]
    fn whoever_chooses_a_refused_one_again_gets_another_try() {
        let config = config();
        config.chosen.refuse("chatgpt", "large", &choice("small"));
        config.chosen.choose(Since {
            thinks: "chatgpt:large".into(),
            talks: "chatgpt:large".into(),
            ..Since::default()
        });
        assert_eq!(config.thinks(), "chatgpt:large");
    }
}
