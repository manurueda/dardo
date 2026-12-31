//! What people call a model, from the name that its maker's address has for it. Of the makers whose apps they
//! know; any other one keeps the name that it has there, which is the one that whoever runs it knows.

use crate::{Provider, Speaks};

/// `gpt-6-luna`: "GPT-6 Luna". `claude-sonnet-5-6-20261201`: "Claude Sonnet 5.6".
pub fn name_of(id: &str) -> String {
    known(id).unwrap_or_else(|| id.to_owned())
}

impl Provider {
    /// The same of one of its models. Claude Code has only Claude's, and leaves that word out.
    pub fn name_of(&self, id: &str) -> String {
        let name = name_of(id);
        match name.strip_prefix("Claude ") {
            Some(short) if self.speaks == Speaks::ClaudeCode => short.to_owned(),
            _ => name,
        }
    }
}

fn known(id: &str) -> Option<String> {
    // Whoever passes it on writes the maker before it, and Google what it is.
    let name = id.rsplit('/').next()?;
    let mut parts = name.split('-').peekable();
    let mut said = match parts.next()? {
        "claude" => "Claude".to_owned(),
        "gemini" => "Gemini".to_owned(),
        "grok" => "Grok".to_owned(),
        // Its number belongs to the name.
        "gpt" => format!("GPT-{}", parts.next().filter(|part| is_number(part))?),
        _ => return None,
    };
    let mut after_a_number = false;
    parts.peek()?;
    for part in parts {
        let is_number = is_number(part);
        // The day that it came, which nobody says.
        if is_number && part.len() >= 6 {
            continue;
        }
        said.push(if is_number && after_a_number { '.' } else { ' ' });
        match part {
            _ if is_number => said += part,
            "mini" | "nano" => said += part,
            _ if part.chars().all(|c| c.is_ascii_alphabetic()) => {
                said.extend(part.chars().take(1).map(|c| c.to_ascii_uppercase()));
                said += part.get(1..)?;
            }
            // Something that is no part of a name, such as a size with its unit.
            _ => return None,
        }
        after_a_number = is_number;
    }
    Some(said)
}

fn is_number(part: &str) -> bool {
    let is_digit = |c: char| c.is_ascii_digit() || c == '.';
    part.starts_with(|c: char| c.is_ascii_digit()) && part.chars().all(is_digit)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::find;

    #[test]
    fn a_model_is_called_as_the_app_of_its_maker_does() {
        for (id, name) in [
            ("claude-sonnet-5-6", "Claude Sonnet 5.6"),
            ("claude-opus-4-1-20250805", "Claude Opus 4.1"),
            ("claude-sonnet-5-20260501", "Claude Sonnet 5"),
            ("anthropic/claude-haiku-5.5", "Claude Haiku 5.5"),
            ("gpt-6-luna", "GPT-6 Luna"),
            ("openai/gpt-6.1-terra", "GPT-6.1 Terra"),
            ("gpt-5-mini", "GPT-5 mini"),
            ("models/gemini-helium", "Gemini Helium"),
            ("gemini-4-neon", "Gemini 4 Neon"),
            ("gemini-3.1-flash-lite", "Gemini 3.1 Flash Lite"),
            ("grok-4.7", "Grok 4.7"),
            ("grok-4-fast", "Grok 4 Fast"),
        ] {
            assert_eq!(name_of(id), name);
        }
    }

    #[test]
    fn claude_code_does_not_say_whose_its_models_are() {
        let names = ["claude-code", "anthropic"].map(|of| find(of).unwrap().name_of("claude-opus-4-8"));
        assert_eq!(names, ["Opus 4.8", "Claude Opus 4.8"]);
    }

    #[test]
    fn whatever_nobody_has_a_name_for_keeps_the_one_it_has() {
        for id in [
            "",
            "default",
            "gpt",
            "claude",
            "gpt-oss-120b",
            "gpt-4o",
            "qwen3-vl:4b-instruct",
            "ggml-org/gemma-4-E4B-it-GGUF:Q4_K_M",
            "grok-",
            "claude-é",
            "mistral-large-4-0",
        ] {
            assert_eq!(name_of(id), id);
        }
    }
}
