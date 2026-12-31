//! The models of a plan with Claude, and how much each of them can be asked to think.

use dardo_providers::Choice;

/// By their names in Claude Code, which lists Opus first: the one that Dardo starts with is before it here.
/// It also has Fable 5.2, for more than twice the price of Sonnet and with nothing to say for it here.
const MODELS: [(&str, &str); 3] = [
    ("claude-sonnet-5-6", "Sonnet 5.6"),
    ("claude-opus-5-6", "Opus 5.6"),
    ("claude-haiku-5-5", "Haiku 5.5"),
];

/// code.claude.com/docs/en/model-config: all three take each of them, and so its program says.
const EFFORTS: [&str; 5] = ["low", "medium", "high", "xhigh", "max"];

/// It does as many jobs as with more thought, and begins sooner (BENCHMARKS.md).
pub const EFFORT: &str = "low";

pub fn choices() -> Vec<Choice> {
    let choice = |(id, name): (&str, &str)| Choice {
        id: id.into(),
        name: name.into(),
        efforts: EFFORTS.map(String::from).into(),
        effort: Some(EFFORT.into()),
        recommended: false,
    };
    MODELS.map(choice).into()
}
