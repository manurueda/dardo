//! What there is to choose of whoever thinks: their models, and how much each of them is to think.

use dardo_http::Http;
use dardo_kernel::Config;
use dardo_kernel::config::split_spec;
use dardo_providers::{Choice, Provider, Speaks, find, name_of};

use crate::offers::look;
use crate::{claude_process, codex};

/// So many are found in a menu as their maker orders them. More of them are in the order of their names.
const AT_A_GLANCE: usize = 12;

/// Of whoever thinks with these settings. The first one does while the user has chosen none, and the one that
/// they have is among them. None: there is nobody to ask, or nobody knows what there is.
pub async fn choices(config: &Config, http: &Http) -> Vec<Choice> {
    let (vendor, model) = split_spec(&config.provider);
    match find(&vendor) {
        Some(provider) => of(provider, model, config, http).await,
        None => vec![],
    }
}

async fn of(provider: &'static Provider, model: &str, config: &Config, http: &Http) -> Vec<Choice> {
    let mut all = match provider.speaks {
        // Codex says it for each plan, with the one first that thinks by itself.
        Speaks::Codex => codex::choices(config).await.unwrap_or_default(),
        Speaks::ClaudeCode => claude_process::choices(),
        _ => offered(provider, config, http).await,
    };
    let start = provider.start.filter(|_| provider.speaks != Speaks::Codex);
    if let Some(start) = start {
        let at = all.iter().position(|choice| choice.id == start);
        let first = at.map_or_else(|| plain(start), |at| all.remove(at));
        all.insert(0, first);
    }
    let is_there = |choice: &Choice| choice.id == model;
    if !model.is_empty() && provider.start != Some(model) && !all.iter().any(is_there) {
        all.push(plain(model));
    }
    // Nobody could tell two of the same name from each other.
    let names: Vec<_> = all.iter().map(|choice| choice.name.clone()).collect();
    let is_double = |name: &String| names.iter().filter(|other| *other == name).count() > 1;
    for choice in &mut all {
        if is_double(&choice.name) {
            choice.name.clone_from(&choice.id);
        }
        choice.recommended = provider.recommended().is_some_and(|best| best.model == choice.id);
    }
    all
}

/// Those that take pictures, or may, as their list says it.
async fn offered(provider: &'static Provider, config: &Config, http: &Http) -> Vec<Choice> {
    let found = look(provider, config, http).await;
    let mut all: Vec<_> = found.that_see(provider).into_iter().map(plain).collect();
    if all.len() > AT_A_GLANCE {
        all.sort_by_cached_key(|choice| choice.name.to_lowercase());
    }
    all
}

/// Nothing more is known of it.
fn plain(id: &str) -> Choice {
    Choice {
        id: id.into(),
        name: name_of(id),
        efforts: vec![],
        effort: None,
        recommended: false,
    }
}
