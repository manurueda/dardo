//! The words that can be told, each in a list. Whoever adds one sees it in `all-that-is-sent.txt`.

use dardo_providers::Provider;

/// Each word is written once, so none can be missing from `ALL`.
macro_rules! lists {
    ($($(#[$about:meta])* $list:ident { $($(#[$meaning:meta])* $word:ident = $text:literal,)* })*) => {$(
        $(#[$about])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub enum $list {
            $($(#[$meaning])* $word,)*
        }

        impl $list {
            pub const ALL: &[$list] = &[$($list::$word),*];

            /// Of a word that went out. `None`: another version had it.
            pub fn named(word: &str) -> Option<$list> {
                $list::ALL.iter().copied().find(|one| one.word() == word)
            }

            pub const fn word(self) -> &'static str {
                match self {
                    $($list::$word => $text,)*
                }
            }
        }
    )*};
}

lists! {
    /// What a letter is about.
    Kind {
        Day = "day",
        Request = "request",
        Sentence = "sentence",
    }

    /// How something that they asked for ended.
    Ended {
        Done = "done",
        /// With a question for them.
        Asked = "asked",
        /// By them.
        Stopped = "stopped",
        Failed = "failed",
    }

    System {
        Mac = "macos",
        Windows = "windows",
        Linux = "linux",
    }

    /// How they come by the model that thinks for Dardo. Whose it is and what it is called is not
    /// told.
    Model {
        /// With a plan that they pay, through the program they signed in to.
        Plan = "plan",
        /// With a key of theirs.
        Key = "key",
        /// It runs on a computer of theirs.
        Own = "own",
        Other = "other",
    }
}

impl System {
    /// That this program is made for.
    pub fn here() -> System {
        match std::env::consts::OS {
            "macos" => System::Mac,
            "windows" => System::Windows,
            _ => System::Linux,
        }
    }
}

impl Model {
    /// `None`: nobody of our table thinks for it.
    pub fn of(provider: Option<&Provider>) -> Model {
        match provider {
            None => Model::Other,
            Some(provider) if provider.is_a_plan() => Model::Plan,
            Some(provider) if provider.is_their_own() => Model::Own,
            Some(_) => Model::Key,
        }
    }
}

#[cfg(test)]
mod tests {
    use dardo_providers::find;

    use super::*;

    #[test]
    fn a_model_is_told_by_how_they_come_by_it() {
        for (named, model) in [
            ("claude-code", Model::Plan),
            ("anthropic", Model::Key),
            ("ollama", Model::Own),
            ("my own server at home", Model::Other),
        ] {
            assert_eq!(Model::of(find(named)), model, "{named}");
        }
    }
}
