//! Who gets what the app sees and hears. They agree to these words, so they say all of
//! it.

pub use crate::written::sharing::Texts;

/// What a sentence about it depends on.
#[derive(Debug, Clone, Copy)]
pub struct Sent<'a> {
    /// For as long as it hears them, and not only when they ask for something.
    pub is_live: bool,
    /// `None`: the whole screen.
    pub only_app: Option<&'a str>,
    /// Their voice too, and not only what became text here.
    pub has_voice: bool,
    /// And what they told it to remember, and asked for before.
    pub has_memory: bool,
    pub to: &'a [String],
}

/// Somebody who gets what they say.
#[derive(Debug, Clone, PartialEq)]
pub struct Gets {
    /// "Anthropic".
    pub who: String,
    /// As they said it, and not only the words of it.
    pub voice: bool,
    /// With pictures of the screen.
    pub pictures: bool,
}

impl crate::Texts {
    /// What nearly everybody reads, before anything else of the app. So it has only
    /// what goes there, and in few words. `has_memory` as in [`Sent`].
    /// `held`: the keys without which it does not hear them.
    pub fn sent_to_claude_alone(&self, has_memory: bool, held: Option<&str>) -> String {
        let texts = &self.sharing;
        let remembered = has_memory.then_some(texts.remembered);
        let what = [Some(texts.words), remembered, Some(texts.pictures)];
        let what: Vec<String> = what.into_iter().flatten().map(String::from).collect();
        let what = self.writing.and(&what);
        match held {
            Some(keys) => texts.claude_alone_held(keys, &what),
            None => texts.claude_alone(&what),
        }
    }

    /// Only who gets what, in a short sentence for all who get the same. `only_app` as in [`Sent`].
    pub fn sent_in_short(&self, all: &[Gets], only_app: Option<&str>) -> String {
        let texts = &self.sharing;
        let sees = only_app.map_or_else(|| texts.pictures.to_owned(), |app| texts.windows(app));
        // Whoever thinks comes first.
        let kinds = [(false, true), (true, true), (true, false), (false, false)];
        let sentences = kinds.into_iter().filter_map(|(voice, pictures)| {
            let same = all.iter().filter(|one| (one.voice, one.pictures) == (voice, pictures));
            let to: Vec<_> = same.map(|one| one.who.clone()).collect();
            let hears = if voice { texts.voice } else { texts.words };
            let what: Vec<_> = [hears.to_owned()]
                .into_iter()
                .chain(pictures.then(|| sees.clone()))
                .collect();
            (!to.is_empty()).then(|| texts.sends(&self.writing.and(&to), &self.writing.and(&what)))
        });
        let all = sentences.reduce(|before, next| self.writing.sentences(&before, &next));
        all.unwrap_or_else(|| texts.nobody.into())
    }

    pub fn sent(&self, sent: &Sent) -> String {
        let texts = &self.sharing;
        let [what, text_in_it] = match sent.only_app {
            Some(app) => [texts.windows(app), texts.text_in_them.into()],
            None => [texts.screen, texts.text_in_it].map(String::from),
        };
        let voice = sent.has_voice.then_some(texts.voice);
        let memory = sent.has_memory.then_some([texts.remembered, texts.asked_before]);
        let more = voice.into_iter().chain(memory.into_iter().flatten());
        let what: Vec<String> = [what, text_in_it].into_iter().chain(more.map(String::from)).collect();
        let (to, what) = (self.writing.and(sent.to), self.writing.and(&what));
        let sends = match sent.is_live {
            true => texts.while_live(&to, &what),
            false => texts.when_asked(&to, &what),
        };
        match sent.has_voice {
            true => sends,
            false => self.writing.sentences(&sends, texts.voice_stays),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Written;

    #[test]
    fn one_sentence_follows_another_as_its_language_writes_it() {
        for (code, ends) in [
            ("en", " to Anthropic. Your voice stays on this Mac."),
            ("ja", "をAnthropicに送ります。あなたの声はこのMacから出ません。"),
        ] {
            let sent = Written::of(code).unwrap().texts().sent(&Sent {
                is_live: false,
                only_app: None,
                has_voice: false,
                has_memory: false,
                to: &["Anthropic".to_owned()],
            });
            assert!(sent.ends_with(ends), "{sent}");
        }
    }
}
