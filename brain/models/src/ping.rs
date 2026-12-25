//! One word from a model: whether it answers, and how soon.

use std::time::Duration;

use dardo_kernel::{Message, Model, ModelError, Role, StreamTiming, Turn};
use futures_util::TryStreamExt;
use tokio::time::Instant;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Word {
    pub text: String,
    /// Until it began, and until it was over.
    pub first: Duration,
    pub total: Duration,
}

/// It costs next to nothing, and tells them nothing of the user.
pub async fn ping(model: &dyn Model) -> Result<Word, ModelError> {
    let timing = StreamTiming::start();
    let turn = Turn {
        messages: &[Message::new(Role::User, "Reply with the single word: ok")],
        images: &[],
        max_tokens: 20,
        timing: &timing,
    };
    let text: String = model.stream(turn).try_collect().await?;
    let text: String = text.trim().chars().take(20).collect();
    if text.is_empty() {
        return Err(ModelError::other("no text returned within the 20-token ping limit"));
    }
    let until = |at: Option<Instant>| at.unwrap_or_else(Instant::now) - timing.started;
    Ok(Word {
        text,
        first: until(timing.first_token()),
        total: until(timing.done()),
    })
}

#[cfg(test)]
mod tests {
    use dardo_kernel::testing::{Reply, ScriptedModel};

    use super::*;

    #[tokio::test(start_paused = true)]
    async fn it_needs_a_word_back() {
        let ms = Duration::from_millis;
        let ok = Reply {
            deltas: vec!["o".into(), "k\n".into()],
            before_first: ms(300),
            between: ms(10),
            ..Reply::default()
        };
        let word = Word {
            text: "ok".into(),
            first: ms(300),
            total: ms(310),
        };
        let nothing = || Err(ModelError::other("no text returned within the 20-token ping limit"));
        let gone = ModelError::other("model unavailable");
        for (reply, expected) in [
            (ok, Ok(word)),
            (Reply::from("  "), nothing()),
            (Reply::default(), nothing()),
            (Reply::from(gone.clone()), Err(gone)),
        ] {
            let model = ScriptedModel::new([reply]);
            assert_eq!(ping(&*model).await, expected);
            assert_eq!(model.prompt(0), "Reply with the single word: ok");
        }
    }
}
