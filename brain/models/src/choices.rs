//! What there is to choose of whoever thinks: their models, and how much each of them is to think.

use dardo_kernel::{Config, ModelError};
use dardo_providers::{Choice, Provider, Speaks};

use crate::codex;

/// The first one thinks while the user has chosen none. None of them: nobody knows what there is.
pub async fn choices(provider: &Provider, config: &Config) -> Result<Vec<Choice>, ModelError> {
    match provider.speaks {
        Speaks::Codex => codex::choices(config).await,
        _ => Ok(vec![]),
    }
}
