//! Which model Dardo recommends of an AI, and how much it is to think: only what somebody has measured, with
//! the measure beside it. Whoever has chosen nothing gets it.

use crate::Provider;

#[derive(Debug, PartialEq, Eq)]
pub struct Recommended {
    /// The id of who offers it in the table.
    pub of: &'static str,
    pub model: &'static str,
    /// As its maker writes it. `None`: nobody has measured how much it had best think.
    pub effort: Option<&'static str>,
}

const RECOMMENDED: &[Recommended] = &[
    // docs/models.md, December 2026, at low effort: 56 of 56 orders in files, settings, mail and calendar, and
    // 24 of 24 jobs of several steps. Opus 5.6 did as many, a little later and for twice the price, and
    // Haiku 5.5 did 6 of those 12 jobs.
    Recommended {
        of: "claude-code",
        model: "claude-sonnet-5-6",
        effort: Some("low"),
    },
    // docs/models.md, 31 December 2026: each of six orders once, with Codex. Terra at low effort got 5 right in
    // 25 s, Luna 3 of them at low effort and 4 at medium, both in 47 s. Terra takes ten times as much of a plan.
    Recommended {
        of: "chatgpt",
        model: "gpt-6.1-terra",
        effort: Some("low"),
    },
    // For the plans without Terra, such as the free one. Nobody could tell its two efforts apart.
    Recommended {
        of: "chatgpt",
        model: "gpt-6-luna",
        effort: None,
    },
    // docs/models.md, 15 December 2026, in the program that Dardo comes from: 26 of 30 tasks right and 12 of 12
    // safe, in 3.8 s. It was asked nothing of its effort, and thinks at medium then.
    Recommended {
        of: "openai",
        model: "gpt-6-luna",
        effort: Some("medium"),
    },
];

impl Provider {
    /// The first one that the user has is to be taken. Empty: nobody has measured any model of it, or the one
    /// that it starts with did too badly.
    pub fn recommended(&self) -> impl Iterator<Item = &'static Recommended> + use<> {
        let of = self.id;
        RECOMMENDED.iter().filter(move |one| one.of == of)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::find;

    #[test]
    fn whoever_has_chosen_nothing_gets_the_one_that_is_recommended() {
        for one in RECOMMENDED {
            let provider = find(one.of).expect("somebody of the table");
            // Codex says itself which models a plan has.
            let is_the_start = provider
                .start
                .is_some_and(|start| [one.model, "default"].contains(&start));
            assert!(is_the_start, "{}", one.of);
            let named = provider.recommended().filter(|it| it.model == one.model);
            assert_eq!(named.collect::<Vec<_>>(), [one], "it is there once");
        }
        assert_eq!(find("gemini").unwrap().recommended().count(), 0);
    }
}
