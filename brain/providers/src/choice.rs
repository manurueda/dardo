//! What there is to choose of one AI: its models, and how much each of them is to think. Whoever asks
//! that AI (`brain/models`) fills this in, and a window shows it.

use crate::Provider;

/// A model that the user can take. Of a list of them the first one thinks while they have chosen none.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Choice {
    /// As it is written after `vendor:`.
    pub id: String,
    /// As people say it: `Sonnet 5.6`. The id, if nobody has a name for it.
    pub name: String,
    /// How much it can be asked to think, as its maker writes that and the least first: `low`, `medium`.
    /// None: nobody can ask it.
    pub efforts: Vec<String>,
    /// The one of them that Dardo asks for while the user has chosen none. `None`: there are none.
    pub effort: Option<String>,
    /// It was measured with Dardo, and this one is to be taken.
    pub recommended: bool,
}

/// What the user wants of whoever thinks for them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Wanted {
    pub provider: &'static Provider,
    /// The [`Choice::id`] of the one that they want.
    pub model: String,
    /// One of its [`Choice::efforts`].
    pub effort: Option<String>,
    /// They touched nothing else. That model may think in place of the one that they chose.
    pub is_effort_alone: bool,
}

/// The same, as the settings keep it. What is empty they have not chosen: they get what is recommended then,
/// also when that is another one some day.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Kept {
    /// `None`: they did not touch it.
    pub model: Option<String>,
    pub effort: String,
}

impl Choice {
    pub fn takes(&self, effort: &str) -> bool {
        self.efforts.iter().any(|one| one == effort)
    }
}

impl Wanted {
    /// `among`: what they chose from.
    pub fn kept(&self, among: &[Choice]) -> Kept {
        let is_first = among.first().is_some_and(|first| first.id == self.model);
        // On a server of theirs another one may be the first tomorrow.
        let is_usual = is_first && !self.provider.is_their_own();
        let wanted = among.iter().find(|choice| choice.id == self.model);
        // With another model they may have wanted more than this one can.
        let effort = self
            .effort
            .as_deref()
            .filter(|effort| wanted.is_none_or(|choice| choice.takes(effort)));
        let effort = effort.filter(|effort| wanted.and_then(|choice| choice.effort.as_deref()) != Some(effort));
        let model = || if is_usual { String::new() } else { self.model.clone() };
        Kept {
            model: (!self.is_effort_alone).then(model),
            effort: effort.unwrap_or_default().to_owned(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::find;

    fn choice(id: &str, efforts: &[&str]) -> Choice {
        Choice {
            id: id.into(),
            name: id.into(),
            efforts: efforts.iter().map(|effort| effort.to_string()).collect(),
            effort: efforts.first().map(|effort| effort.to_string()),
            recommended: false,
        }
    }

    #[test]
    fn what_is_recommended_is_kept_as_nothing_chosen() {
        let among = [
            choice("small", &["low", "high"]),
            choice("large", &["low", "high", "max"]),
            choice("plain", &[]),
        ];
        let kept = |of: &str, model: &str, effort: Option<&str>| {
            let wanted = Wanted {
                provider: find(of).unwrap(),
                model: model.into(),
                effort: effort.map(String::from),
                is_effort_alone: false,
            };
            let alone = Wanted {
                is_effort_alone: true,
                ..wanted.clone()
            };
            let (alone, kept) = (alone.kept(&among), wanted.kept(&among));
            assert_eq!((alone.model, &alone.effort), (None, &kept.effort));
            format!("{} {}", kept.model.unwrap(), kept.effort)
        };
        for (of, model, effort, expected) in [
            ("claude-code", "small", Some("low"), " "),
            ("claude-code", "small", None, " "),
            ("claude-code", "small", Some("high"), " high"),
            ("claude-code", "large", Some("low"), "large "),
            ("claude-code", "large", Some("max"), "large max"),
            // It has no such effort, or none at all.
            ("claude-code", "small", Some("max"), " "),
            ("claude-code", "plain", Some("high"), "plain "),
            // One that no list has.
            ("claude-code", "another", Some("high"), "another high"),
            ("ollama", "small", Some("high"), "small high"),
        ] {
            assert_eq!(kept(of, model, effort), expected, "{of} {model} {effort:?}");
        }
    }
}
