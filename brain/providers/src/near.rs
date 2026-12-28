//! Whom somebody may have meant with a name that nobody has.

use std::cmp::min;

use crate::provider::Provider;
use crate::table::all;

/// Nobody reads through more.
const MOST: usize = 5;
/// Fewer letters stand in too many names.
const LEAST: usize = 3;

/// Whose name has this one in it, or the other way around, or is a slip of the finger away.
/// Those that begin like it come first, and what is written for them before what they are called.
pub fn near(typed: &str) -> Vec<&'static str> {
    let typed = letters(typed);
    let how = |provider: &Provider| {
        let names = names(provider).enumerate();
        names
            .filter_map(|(nth, name)| Some((how_near(&typed, &letters(name))?, nth)))
            .min()
    };
    let mut near: Vec<_> = all()
        .filter_map(|provider| Some((how(provider)?, provider.id)))
        .collect();
    near.sort_unstable();
    near.into_iter().map(|(_, id)| id).take(MOST).collect()
}

fn names(provider: &Provider) -> impl Iterator<Item = &'static str> {
    let Provider {
        id,
        name,
        company,
        also,
        ..
    } = *provider;
    [id, name, company].into_iter().chain(also.iter().copied())
}

/// "LM Studio", "lm-studio" and "lmstudio" are the same.
fn letters(name: &str) -> Vec<char> {
    name.to_lowercase().chars().filter(|c| c.is_alphanumeric()).collect()
}

/// The less, the nearer. `None`: they have nothing to do with each other.
fn how_near(typed: &[char], name: &[char]) -> Option<u8> {
    let (short, long) = if typed.len() < name.len() {
        (typed, name)
    } else {
        (name, typed)
    };
    if short.len() < LEAST {
        return None;
    }
    let may_slip = if short.len() < 6 { 1 } else { 2 };
    match () {
        () if long.starts_with(short) => Some(0),
        () if slips(typed, name) <= may_slip => Some(1),
        () if long.windows(short.len()).any(|part| part == short) => Some(2),
        () => None,
    }
}

/// How many letters were forgotten, added, mistaken or typed before the one in front of them.
fn slips(typed: &[char], name: &[char]) -> usize {
    let mut rows: Vec<Vec<usize>> = vec![(0..=name.len()).collect()];
    for (i, letter) in typed.iter().enumerate() {
        let mut row = vec![i + 1];
        for (j, meant) in name.iter().enumerate() {
            let mistaken = rows[i][j] + usize::from(letter != meant);
            let mut least = min(mistaken, min(rows[i][j + 1], row[j]) + 1);
            if i > 0 && j > 0 && *letter == name[j - 1] && typed[i - 1] == *meant {
                least = min(least, rows[i - 1][j - 1] + 1);
            }
            row.push(least);
        }
        rows.push(row);
    }
    rows[typed.len()][name.len()]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn who_was_meant_comes_first_and_nobody_reads_a_hundred_names() {
        for (typed, first) in [
            ("open router", "openrouter"),
            ("llama.cpp", "llama-cpp"),
            ("opnai", "openai"),
            ("oepnai", "openai"),
            ("antrhopic", "anthropic"),
            ("mistrall", "mistral"),
            ("gorq", "groq"),
            ("Olama", "ollama"),
            ("gemini-live", "gemini"),
            ("foundry", "azure"),
        ] {
            let near = near(typed);
            assert_eq!(near.first(), Some(&first), "{typed}: {near:?}");
            assert!(near.len() <= MOST, "{typed}: {near:?}");
        }
        assert_eq!(
            near("llama"),
            ["llama-cpp", "llama-swap", "llamafile", "ollama", "ollama-cloud"]
        );
        for typed in ["", "3", "ai", "nonsense", "nobody"] {
            assert_eq!(near(typed), [""; 0], "{typed}");
        }
    }
}
