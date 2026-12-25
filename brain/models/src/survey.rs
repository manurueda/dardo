//! Everybody who can think for Dardo, as each stands with this user now.

use dardo_http::Http;
use dardo_kernel::Config;
use dardo_providers::{At, Is, Offer, Provider, Speaks, all};
use futures_util::future::{join, join_all};

use crate::accounts::{Report, check};
use crate::offers::look;

pub struct Survey {
    pub accounts: Report,
    /// In the order of the table.
    pub offers: Vec<Offer>,
}

/// Asks the programs of the plans and the servers of the user's, all at once. No
/// service hears of it.
pub async fn survey(config: &Config, http: &Http) -> Survey {
    let own = all().filter(|provider| provider.is_their_own());
    let servers = join_all(own.map(|server| look(server, config, http)));
    let (accounts, servers) = join(check(config), servers).await;
    let mut servers = servers.into_iter();
    let mut is = |provider: &Provider| match (provider.at, provider.speaks) {
        (At::Own { .. }, _) => Is::Server(servers.next().expect("each of them was looked at")),
        (_, Speaks::ClaudeCode) => Is::Plan(accounts.claude.sign_in),
        (_, Speaks::Codex) => Is::Plan(accounts.chatgpt.sign_in),
        _ => Is::Service {
            key: config.place_of_key(provider).map(|place| place.to_string()),
            address: config.address_of(provider).ok(),
        },
    };
    let offers = all().map(|provider| Offer {
        provider,
        is: is(provider),
    });
    Survey {
        offers: offers.collect(),
        accounts,
    }
}
