//! Plans that people pay for already, through the company's own program that they
//! signed in to.

use super::ROW;
use crate::provider::{At, Provider, Speaks};

pub const PLANS: &[Provider] = &[
    // support.claude.com/en/articles/15036540
    Provider {
        id: "claude-code",
        name: "Claude Code",
        company: "Anthropic",
        at: At::Program,
        speaks: Speaks::ClaudeCode,
        start: Some("claude-sonnet-5-6"),
        ..ROW
    },
    // learn.chatgpt.com/docs/app-server
    Provider {
        id: "chatgpt",
        also: &["codex"],
        name: "ChatGPT",
        company: "OpenAI",
        at: At::Program,
        speaks: Speaks::Codex,
        start: Some("default"),
        ..ROW
    },
];
