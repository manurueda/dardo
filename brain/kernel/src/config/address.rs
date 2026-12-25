//! Where a service is, and whether that is this computer.

use std::collections::BTreeMap;
use std::net::{IpAddr, Ipv6Addr};

use url::Url;

use super::{Config, ConfigError};

/// It only listens, so it is none of the providers.
const WHISPER_SERVER: (&str, &str) = ("whisper-local", "http://127.0.0.1:8178/v1");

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
        if !url.is_empty() {
            let cleartext_ok = self.env.yes_or_no("DARDO_ALLOW_CLEARTEXT_BASE_URL")?;
            check_base_url(vendor, &url, cleartext_ok == Some(true))?;
        }
        Ok(url)
    }

    /// The configured address, for a caller with a stricter check of its own.
    pub fn base_url_unchecked(&self, vendor: &str) -> String {
        let name = format!("DARDO_{}_BASE_URL", vendor.to_uppercase().replace('-', "_"));
        let url = self
            .env
            .get(&name)
            .or(self.base_urls.get(vendor).map(String::as_str))
            .unwrap_or("");
        url.trim_end_matches('/').to_owned()
    }
}

/// The address that all requests begin with. What people copy is often that of one
/// of them.
pub fn base_of(url: &str) -> &str {
    let url = url.trim().trim_end_matches('/');
    let one = ["/chat/completions", "/responses", "/messages", "/models"];
    let base = one.iter().find_map(|end| url.strip_suffix(end));
    base.unwrap_or(url)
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

/// The error never repeats the URL, which may hold a credential.
fn check_base_url(vendor: &str, url: &str, cleartext_ok: bool) -> Result<(), ConfigError> {
    let bad = |why: String| Err(ConfigError(format!("base URL for {vendor:?} {why}")));
    let Ok(parsed) = Url::parse(url) else {
        return bad("is not a valid URL".into());
    };
    if !parsed.username().is_empty() || parsed.password().is_some() || parsed.authority().contains('@') {
        return bad("must not contain credentials".into());
    }
    let Some(host) = parsed
        .host_str()
        .filter(|h| !h.is_empty() && matches!(parsed.scheme(), "http" | "https"))
    else {
        return bad("must be an http:// or https:// URL".into());
    };
    if parsed.scheme() == "http" && !is_loopback(host) && !cleartext_ok {
        return bad(format!(
            "uses cleartext http:// to {host:?}, which would send keys and screenshots unencrypted; use https://, an \
             SSH tunnel to a local port, or set DARDO_ALLOW_CLEARTEXT_BASE_URL=1"
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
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
            ("ftp://proxy.example", "http://"),
            ("not a url", "valid URL"),
        ] {
            let e = with(url).unwrap_err().to_string();
            assert!(e.contains(why) && !e.contains("pw-1234"), "{url}: {e}");
        }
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
