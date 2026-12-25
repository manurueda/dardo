//! Plans that people pay for and that Dardo may not use, or not as far as anybody
//! knows. Whoever has one is told why, and what to use instead.

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Barred {
    /// What people may write before a model for it.
    pub ids: &'static [&'static str],
    /// As people know the plan.
    pub plan: &'static str,
    pub why: &'static str,
    /// The provider of the table that has models of the same maker.
    pub instead: &'static str,
}

/// As their terms and pages were on 25 December 2026.
pub const BARRED: &[Barred] = &[
    // antigravity.google/terms, 6 b. The Gemini CLI has ended for these plans.
    Barred {
        ids: &["antigravity", "gemini-cli"],
        plan: "Google AI Pro and Ultra",
        why: "Google does not let other programs use this plan as their model",
        instead: "gemini",
    },
    // docs.z.ai/legal-agreement/subscription-terms
    Barred {
        ids: &["zai-coding-plan", "glm-coding-plan"],
        plan: "GLM Coding Plan",
        why: "Z.ai allows this plan only in the programming tools that it names",
        instead: "zai",
    },
    // alibabacloud.com/help/en/model-studio/token-plan-permissions-and-usage
    Barred {
        ids: &["alibaba-coding-plan", "alibaba-token-plan", "qwen-code"],
        plan: "Alibaba Coding Plan and Token Plan",
        why: "Alibaba allows these plans only in programming tools",
        instead: "alibaba",
    },
    // Its docs describe the way (docs.grok.com/build/overview). Its terms answer
    // 403 to a program, so nobody has read them.
    Barred {
        ids: &["grok-build", "supergrok"],
        plan: "SuperGrok and X Premium",
        why: "nobody has checked yet whether the terms of xAI allow this plan in Dardo",
        instead: "xai",
    },
    // legal.mistral.ai/terms/row-consumer-terms, 3 g
    Barred {
        ids: &["vibe", "mistral-vibe"],
        plan: "Mistral Vibe",
        why: "the terms of Mistral do not let other programs build on this plan without its word",
        instead: "mistral",
    },
    // kiro.dev/faq
    Barred {
        ids: &["kiro"],
        plan: "Kiro",
        why: "Kiro allows this plan in programming editors, not in programs that automate",
        instead: "bedrock",
    },
    // kimi.com/code/docs/en
    Barred {
        ids: &["kimi-code"],
        plan: "Kimi Code",
        why: "Kimi made this plan for programming and points other programs to its ordinary key",
        instead: "moonshot",
    },
    // opencode.ai/docs/go
    Barred {
        ids: &["opencode-go"],
        plan: "OpenCode Go",
        why: "it is made for programming tools, and Dardo is none",
        instead: "opencode",
    },
    // cursor.com/docs/cli/acp leads to the page of Grok Build.
    Barred {
        ids: &["cursor"],
        plan: "Cursor",
        why: "Cursor no longer describes a way for other programs",
        instead: "xai",
    },
];
