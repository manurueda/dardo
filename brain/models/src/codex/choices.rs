//! The models of the user's ChatGPT plan that Dardo can use, as Codex lists them (`model/list`).

use dardo_kernel::{Config, ModelError};
use dardo_providers::Choice;

/// Those that take pictures and that Codex does not hide. The first one is what `chatgpt:default` thinks with.
/// `recommended` is for whoever asks: that is in no list of Codex's.
pub async fn choices(_: &Config) -> Result<Vec<Choice>, ModelError> {
    Ok(vec![])
}
