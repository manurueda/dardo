//! Where a service is, and whether that is this computer.

use std::collections::BTreeMap;
use std::net::{IpAddr, Ipv6Addr};

use dardo_providers::{NoAddress, Provider, find};
use url::Url;

use super::{Config, ConfigError};

/// It only listens, so it is none of the providers.
const WHISPER_SERVER: (&str, &str) = ("whisper-local", "http://127.0.0.1:8178/v1");

/// Somebody who says yes here sends their keys and screenshots so that others may read
/// them on the way.
const CLEARTEXT_OK: &str = "DARDO_ALLOW_CLEARTEXT_BASE_URL";

/// Where everybody is before the settings say anything else.
pub(super) fn usual_addresses() -> BTreeMap<String, String> {
    let providers = dardo_providers::all().filter_map(|provider| Some((provider.id, provider.address()?)));
    let all = providers.chain([WHISPER_SERVER]);
    all.map(|(id, address)| (id.to_owned(), address.to_owned())).collect()
}

impl Config {
    /// The vendor's address, checked: keys and screenshots go there.
    pub fn base_url(&self, vendor: &str) -> Result<String, ConfigError> {
        let url = self.base_url_unchecked(vendor);
        if url.is_empty() {
            return Ok(url);
        }
        let cleartext_ok = self.env.yes_or_no(CLEARTEXT_OK)?;
        match wrong_with(&url, cleartext_ok == Some(true)) {
            Some(why) => Err(ConfigError(format!("base URL for {vendor:?} {}", must(why)))),
            None => Ok(url),
        }
    }

    /// The same of one who offers models, for whoever says it to the user.
    pub fn address_of(&self, provider: &Provider) -> Result<String, NoAddress> {
        let url = self.base_url_unchecked(provider.place());
        if url.is_empty() {
            return Err(NoAddress::Unknown);
        }
        let cleartext_ok = matches!(self.env.yes_or_no(CLEARTEXT_OK), Ok(Some(true)));
        match wrong_with(&url, cleartext_ok) {
            Some(why) => Err(why),
            None => Ok(url),
        }
    }

    /// The configured address, for a caller with a stricter check of its own.
    pub fn base_url_unchecked(&self, vendor: &str) -> String {
        let url = self
            .env
            .get(&variable_of(vendor))
            .or(self.base_urls.get(vendor).map(String::as_str))
            .unwrap_or("");
        url.trim_end_matches('/').to_owned()
    }

    /// The same, if that is not where everybody has them. Whoever runs what is there gets all that is
    /// meant for them.
    pub fn moved_to(&self, vendor: &str) -> Option<String> {
        let there = self.base_url_unchecked(vendor);
        let is_usual = match usual_address(vendor) {
            Some(usual) => is_one_server(usual, &there),
            None => find(vendor)
                .zip(host_of(&there))
                .is_some_and(|(provider, host)| provider.is_at(&host)),
        };
        (!there.is_empty() && !is_usual).then_some(there)
    }

    /// The variable that has the address, if one does. It counts before the settings.
    pub fn address_variable(&self, vendor: &str) -> Option<String> {
        Some(variable_of(vendor)).filter(|name| self.env.get(name).is_some())
    }
}

/// `None`: the user's own part is in it, or nobody of that name offers models.
pub(super) fn usual_address(vendor: &str) -> Option<&'static str> {
    find(vendor)?.address()
}

fn variable_of(vendor: &str) -> String {
    format!("DARDO_{}_BASE_URL", vendor.to_uppercase().replace('-', "_"))
}

/// The address that all requests begin with. What people copy is often that of one
/// of them.
pub(super) fn base_of(url: &str) -> &str {
    let url = url.trim().trim_end_matches('/');
    let one = ["/chat/completions", "/responses", "/messages", "/models"];
    let base = one.iter().find_map(|end| url.strip_suffix(end));
    base.unwrap_or(url)
}

/// The host in it, by its name or its number.
pub(crate) fn host_of(url: &str) -> Option<String> {
    Url::parse(url).ok()?.host_str().map(str::to_owned)
}

/// Whether one server is at both. Whoever runs it reads what comes to any path of it.
pub(super) fn is_one_server(one: &str, other: &str) -> bool {
    let server = |url: &str| Url::parse(url).ok().map(|url| url.origin());
    server(one).is_some_and(|it| server(other) == Some(it))
}

/// A name or address of this computer. Any other name may resolve elsewhere.
pub fn is_loopback(host: &str) -> bool {
    let name = host.trim_matches(['[', ']']).to_lowercase();
    let name = name.trim_end_matches('.');
    if name == "localhost" {
        return true;
    }
    match name.parse::<IpAddr>() {
        Ok(IpAddr::V6(ip)) => ip == Ipv6Addr::LOCALHOST || ip.to_ipv4_mapped().is_some_and(|v4| v4.is_loopback()),
        Ok(ip) => ip.is_loopback(),
        Err(_) => false,
    }
}

/// Whether a URL points at this computer.
pub fn is_loopback_url(url: &str) -> bool {
    Url::parse(url)
        .ok()
        .and_then(|u| u.host_str().map(is_loopback))
        .unwrap_or(false)
}

/// Why nothing may go there.
fn wrong_with(url: &str, cleartext_ok: bool) -> Option<NoAddress> {
    let Ok(parsed) = Url::parse(url) else {
        return Some(NoAddress::IsNone);
    };
    let names_somebody =
        !parsed.username().is_empty() || parsed.password().is_some() || parsed.authority().contains('@');
    // As in `/v1?api_key=…`. The path of each request goes behind it, so that never works. Then the
    // user would read, and hear, the whole of an address that is no good.
    let has_more_than_a_path = parsed.query().is_some() || parsed.fragment().is_some();
    if names_somebody || has_more_than_a_path {
        return Some(NoAddress::HasPassword);
    }
    let host = parsed.host_str().filter(|host| !host.is_empty());
    match (parsed.scheme(), host) {
        ("https", Some(_)) => None,
        ("http", Some(host)) if cleartext_ok || is_loopback(host) => None,
        ("http", Some(_)) => Some(NoAddress::IsOpen),
        _ => Some(NoAddress::IsNone),
    }
}

/// For whoever writes the settings. It never repeats the URL, which may hold a credential.
fn must(why: NoAddress) -> &'static str {
    match why {
        NoAddress::Unknown | NoAddress::IsNone => "must be an http:// or https:// URL",
        NoAddress::HasPassword => "must not contain credentials, nor anything behind a ? or a #",
        NoAddress::IsOpen => {
            "uses cleartext http://, which would send keys and screenshots unencrypted; use https://, an SSH tunnel to \
             a local port, or set DARDO_ALLOW_CLEARTEXT_BASE_URL=1"
        }
    }
}

#[cfg(test)]
mod tests {
    use dardo_providers::Where;

    use super::*;

    #[test]
    fn loopback_names() {
        for host in [
            "localhost",
            "LOCALHOST.",
            "127.0.0.1",
            "127.9.9.9",
            "[::1]",
            "::ffff:127.0.0.1",
        ] {
            assert!(is_loopback(host), "{host}");
        }
        for host in [
            "",
            "example.com",
            "localhost.example.com",
            "10.0.0.1",
            "::ffff:10.0.0.1",
            "0.0.0.0",
        ] {
            assert!(!is_loopback(host), "{host}");
        }
    }

    #[test]
    fn the_address_of_one_request_tells_that_of_all() {
        for url in [
            "https://x.example/v1",
            " https://x.example/v1/ ",
            "https://x.example/v1/chat/completions",
            "https://x.example/v1/models/",
        ] {
            assert_eq!(base_of(url), "https://x.example/v1", "{url}");
        }
    }

    #[test]
    fn an_address_that_is_not_the_usual_one_is_known() {
        for (vendor, url, is_moved) in [
            ("openai", "https://api.openai.com/v1", false),
            ("openai", "https://far.example/v1", true),
            // The user's own part is in the usual one.
            ("azure", "https://mine.openai.azure.com/openai/v1", false),
            ("azure", "https://far.example/openai/v1", true),
            ("azure", "", false),
            ("vllm", "http://localhost:8000/v1", false),
            ("vllm", "http://localhost:4000/v1", true),
            // It offers no models, and nobody here knows where it usually is.
            ("typesafe", "https://far.example/v1", true),
            ("typesafe", "", false),
        ] {
            let mut config = Config::default();
            config.base_urls.insert(vendor.into(), url.into());
            assert_eq!(config.moved_to(vendor), is_moved.then(|| url.to_owned()), "{vendor}");
        }
    }

    #[test]
    fn a_base_url_must_not_leak() {
        let with = |url: &str| {
            let base_urls = [("openai".to_owned(), url.to_owned())].into();
            let config = Config {
                base_urls,
                ..Config::default()
            };
            config.base_url("openai")
        };
        assert_eq!(with("https://proxy.example/v1/").unwrap(), "https://proxy.example/v1");
        assert!(with("http://127.0.0.1:9/v1").is_ok());
        for (url, why) in [
            ("http://proxy.example/v1", "cleartext"),
            ("https://user:pw-1234@proxy.example/v1", "credentials"),
            ("https://proxy.example/v1?api_key=pw-1234", "credentials"),
            ("http://127.0.0.1:9/v1#pw-1234", "credentials"),
            ("ftp://proxy.example", "must be an http://"),
            ("not a url", "must be an http://"),
        ] {
            let e = with(url).unwrap_err().to_string();
            assert!(e.contains(why) && !e.contains("pw-1234"), "{url}: {e}");
        }
    }

    /// Whoever says it to the user has only this, and nothing of the address.
    #[test]
    fn a_key_in_an_address_is_said_by_nobody() {
        let mut config = Config::default();
        let vllm = dardo_providers::find("vllm").unwrap();
        let there = "https://host/v1?api_key=k-never-said";
        config.base_urls.insert("vllm".into(), there.into());
        let why = config.address_of(vllm).unwrap_err();
        assert_eq!(why, NoAddress::HasPassword);
        let trouble = vllm.no_address(why, Where::default());
        let access = config.access(vllm).unwrap_err();
        let said = [
            config.base_url("vllm").unwrap_err().to_string(),
            access.to_string(),
            trouble.to_string(),
            format!("{trouble:?}"),
        ];
        for words in said {
            assert!(!words.contains("never-said"), "{words}");
        }
    }

    #[test]
    fn why_nothing_may_go_there_is_known_without_a_sentence() {
        let vllm = dardo_providers::find("vllm").unwrap();
        for (url, why) in [
            ("https://x.example/v1", None),
            ("http://[::1]:8000/v1", None),
            ("", Some(NoAddress::Unknown)),
            ("x.example/v1", Some(NoAddress::IsNone)),
            ("ftp://x.example/v1", Some(NoAddress::IsNone)),
            ("https://me:pw@x.example/v1", Some(NoAddress::HasPassword)),
            ("https://x.example/v1?", Some(NoAddress::HasPassword)),
            ("http://x.example/v1?key=k", Some(NoAddress::HasPassword)),
            ("http://x.example/v1", Some(NoAddress::IsOpen)),
        ] {
            let mut config = Config::default();
            config.base_urls.insert("vllm".into(), url.into());
            assert_eq!(config.address_of(vllm).err(), why, "{url}");
        }
    }

    #[test]
    fn whoever_set_a_variable_can_read_which_one_counts() {
        let name = "DARDO_OPENAI_COMPATIBLE_BASE_URL";
        let config = Config {
            env: [(name.to_owned(), "https://set.example/v1/".to_owned())]
                .into_iter()
                .collect(),
            base_urls: [("openai-compatible".to_owned(), "https://written.example/v1".to_owned())].into(),
            ..Config::default()
        };
        assert_eq!(config.base_url_unchecked("openai-compatible"), "https://set.example/v1");
        assert_eq!(config.address_variable("openai-compatible").as_deref(), Some(name));
        assert_eq!(config.address_variable("vllm"), None);
    }

    #[test]
    fn cleartext_is_for_those_who_say_yes() {
        let with = |word: &str| {
            let config = Config {
                base_urls: [("openai".to_owned(), "http://proxy.example/v1".to_owned())].into(),
                env: [("DARDO_ALLOW_CLEARTEXT_BASE_URL".to_owned(), word.to_owned())]
                    .into_iter()
                    .collect(),
                ..Config::default()
            };
            config.base_url("openai").map_err(|e| e.to_string())
        };
        for yes in ["1", " yes "] {
            assert!(with(yes).is_ok(), "{yes:?}");
        }
        assert!(with("0").unwrap_err().contains("cleartext"));
        assert!(with("yse").unwrap_err().contains("must be yes or no"));
    }
}
