//! What whoever is to think lacks on this Mac, as far as the app can have it brought, and what the user reads of that.

use dardo_language::claude::Texts;
use dardo_providers::Provider;

/// It can come, but only when the user wants it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Missing {
    /// The program is not on this Mac.
    Program,
    /// Nobody is signed in to it.
    SignIn,
}

/// It is on its way, or they are in their browser. Or it did not come.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Brings {
    pub provider: &'static Provider,
    pub missing: Missing,
    /// Why it did not come, in a sentence. `None`: they wait for it.
    pub trouble: Option<String>,
}

impl Missing {
    /// Of Claude Code, in a sentence or two. `trouble`: why it did not come.
    pub(crate) fn of_claude(self, comes: bool, trouble: Option<&str>, texts: &Texts) -> String {
        match (self, trouble) {
            (Missing::SignIn, Some(why)) => texts.did_not_sign_in(why),
            (Missing::SignIn, None) => texts.needs_an_account.into(),
            (Missing::Program, _) if comes => texts.comes.into(),
            (Missing::Program, Some(why)) => texts.did_not_come(why),
            (Missing::Program, None) => texts.needs_it.into(),
        }
    }
}

#[cfg(test)]
mod tests {
    use dardo_language::ENGLISH;

    use super::*;

    #[test]
    fn they_read_what_comes_next() {
        let (program, sign_in) = (Missing::Program, Missing::SignIn);
        let offline = Some("This Mac does not reach claude.ai.");
        for (missing, comes, trouble, begins) in [
            (program, false, None, "Dardo thinks with Claude Code, which is not"),
            (program, true, None, "Claude Code comes from Anthropic."),
            (
                program,
                false,
                offline,
                "Claude Code is not here yet. This Mac does not reach claude.ai.",
            ),
            (sign_in, false, None, "Dardo thinks with Claude Code. Sign in"),
            (sign_in, true, None, "Dardo thinks with Claude Code. Sign in"),
            (
                sign_in,
                false,
                Some("Nobody signed in."),
                "Nobody signed in. Dardo thinks with Claude Code, which needs a paid Claude plan. Sign in again.",
            ),
        ] {
            let sentence = missing.of_claude(comes, trouble, &ENGLISH.claude);
            assert!(sentence.starts_with(begins), "{sentence}");
        }
    }
}
