//! Plans that people pay for and that Dardo may not use, or not as far as anybody
//! knows. Whoever has one is told why, and what to use instead.

use dardo_language::Texts;

use crate::table::find;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Barred {
    /// What people may write before a model for it.
    pub ids: &'static [&'static str],
    /// As people know them: one, or several of the same company that go together.
    pub plans: &'static [&'static str],
    pub company: &'static str,
    pub why: WhyNot,
    /// The provider of the table that has models of the same maker, for a key.
    pub instead: &'static str,
}

/// What their own terms and pages say.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WhyNot {
    /// No other program may use it.
    NoOthers,
    /// Only programming tools may, or those that they name.
    OnlyTools,
    /// Nothing of a way for others.
    NoWay,
    /// Nothing that settles it, as far as anybody has read.
    Unclear,
}

impl Barred {
    pub fn told(&self, texts: &Texts) -> String {
        let (says, company) = (&texts.barred, self.company);
        let plans: Vec<String> = self.plans.iter().map(|plan| plan.to_string()).collect();
        let plan = texts.writing.and(&plans);
        let why = match self.why {
            WhyNot::NoOthers => says.no_others(company, &plan),
            WhyNot::OnlyTools => says.only_tools(company, &plan),
            WhyNot::NoWay => says.no_way(&plan),
            WhyNot::Unclear => says.unclear(&plan),
        };
        let instead = find(self.instead).map_or(self.instead, |provider| provider.name);
        texts.writing.sentences(&why, &says.with_a_key(instead))
    }
}

/// As their terms and pages were on 25 December 2026.
pub const BARRED: &[Barred] = &[
    // antigravity.google/terms, 6 b. The Gemini CLI has ended for these plans.
    Barred {
        ids: &["antigravity", "gemini-cli"],
        plans: &["Google AI Pro", "Google AI Ultra"],
        company: "Google",
        why: WhyNot::NoOthers,
        instead: "gemini",
    },
    // docs.z.ai/legal-agreement/subscription-terms
    Barred {
        ids: &["zai-coding-plan", "glm-coding-plan"],
        plans: &["GLM Coding Plan"],
        company: "Z.ai",
        why: WhyNot::OnlyTools,
        instead: "zai",
    },
    // alibabacloud.com/help/en/model-studio/token-plan-permissions-and-usage
    Barred {
        ids: &["alibaba-coding-plan", "alibaba-token-plan", "qwen-code"],
        plans: &["Alibaba Coding Plan", "Alibaba Token Plan"],
        company: "Alibaba",
        why: WhyNot::OnlyTools,
        instead: "alibaba",
    },
    // Its docs describe the way (docs.grok.com/build/overview). Its terms answer
    // 403 to a program, so nobody has read them.
    Barred {
        ids: &["grok-build", "supergrok"],
        plans: &["SuperGrok", "X Premium"],
        company: "xAI",
        why: WhyNot::Unclear,
        instead: "xai",
    },
    // legal.mistral.ai/terms/row-consumer-terms, 3 g: nobody builds on it without
    // their word.
    Barred {
        ids: &["vibe", "mistral-vibe"],
        plans: &["Mistral Vibe"],
        company: "Mistral",
        why: WhyNot::Unclear,
        instead: "mistral",
    },
    // kiro.dev/faq: editors for programming, and not what automates.
    Barred {
        ids: &["kiro"],
        plans: &["Kiro"],
        company: "Amazon",
        why: WhyNot::OnlyTools,
        instead: "bedrock",
    },
    // kimi.com/code/docs/en: other programs take the ordinary key.
    Barred {
        ids: &["kimi-code"],
        plans: &["Kimi Code"],
        company: "Moonshot AI",
        why: WhyNot::OnlyTools,
        instead: "moonshot",
    },
    // opencode.ai/docs/go
    Barred {
        ids: &["opencode-go"],
        plans: &["OpenCode Go"],
        company: "OpenCode",
        why: WhyNot::OnlyTools,
        instead: "opencode",
    },
    // cursor.com/docs/cli/acp leads to the page of Grok Build.
    Barred {
        ids: &["cursor"],
        plans: &["Cursor"],
        company: "Cursor",
        why: WhyNot::NoWay,
        instead: "xai",
    },
];

#[cfg(test)]
mod tests {
    use dardo_language::ENGLISH;

    use super::*;

    #[test]
    fn whoever_has_such_a_plan_reads_why_and_what_works() {
        let told = |id: &str| {
            let plan = BARRED.iter().find(|plan| plan.ids.contains(&id)).unwrap();
            plan.told(ENGLISH)
        };
        for (id, says) in [
            (
                "gemini-cli",
                "Google does not let other programs use Google AI Pro and Google AI Ultra. Dardo does work with a key \
                 of Gemini.",
            ),
            (
                "glm-coding-plan",
                "Z.ai allows GLM Coding Plan only in programming tools, and Dardo is none. Dardo does work with a key \
                 of GLM.",
            ),
            (
                "supergrok",
                "It is not clear yet whether other programs may use SuperGrok and X Premium. Dardo does work with a \
                 key of Grok.",
            ),
            (
                "cursor",
                "There is no documented way for other programs to use Cursor. Dardo does work with a key of Grok.",
            ),
        ] {
            assert_eq!(told(id), says);
        }
    }
}
