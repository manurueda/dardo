//! An address as people type it. They leave out what goes without saying, and they copy what
//! they see: the page of a server, or where one request goes.

use dardo_providers::{At, Provider};
use url::{Host, Url};

use super::address::base_of;
use crate::redact::looks_like_a_key;

/// Where all requests to `provider` begin, by what somebody typed. What cannot be an address
/// comes back as it is, and whoever checks it says why.
pub fn typed_address(typed: &str, provider: &Provider) -> String {
    // What stands behind a # is for the browser that they copied it from.
    let typed = base_of(typed.split('#').next().unwrap_or_default());
    let form = match provider.at {
        At::Own { address, .. } | At::Theirs(address) => address,
        _ => "",
    };
    if let Some(whole) = with_their_part(form, typed) {
        return whole;
    }
    let typed = with_a_scheme(typed);
    let Ok(mut url) = Url::parse(&typed) else {
        return typed;
    };
    // 0.0.0.0 stands in the log of a server that listens to everybody. It is on this computer.
    let is_any = match url.host() {
        Some(Host::Ipv4(ip)) => ip.is_unspecified(),
        Some(Host::Ipv6(ip)) => ip.is_unspecified(),
        _ => false,
    };
    if is_any {
        _ = url.set_host(Some("localhost"));
    }
    if url.path() == "/" {
        url.set_path(path_of(form));
    }
    base_of(url.as_str()).to_owned()
}

/// The host in an address of theirs, as they wrote it: by that they know a server of their own. Without its port and its
/// path, nor what stands before an @, where a key can be.
pub fn host_typed(address: &str) -> Option<&str> {
    let address = address.trim();
    let behind = address.split_once("://").map_or(address, |(_, behind)| behind);
    // Whoever sends it there takes a \ for a /.
    let place = behind.split(['/', '\\', '?', '#']).next()?;
    let host = place.rsplit('@').next()?;
    // A number of the new kind has colons of its own, inside of brackets.
    let end = match host.find(']') {
        Some(at) => at + 1,
        None => host.find(':').unwrap_or(host.len()),
    };
    Some(&host[..end]).filter(|host| !host.is_empty())
}

/// Some gave only what is theirs in the address: a region, or the name of their account.
fn with_their_part(form: &str, typed: &str) -> Option<String> {
    let (before, rest) = form.split_once('<')?;
    let (_, after) = rest.split_once('>')?;
    let is_a_name = |typed: &str| typed.chars().all(|c| c.is_ascii_alphanumeric() || c == '-');
    // The name of a server is told to others on the way. A key there would be, too.
    let is_told = before.matches('/').count() < 3;
    let is_theirs = !typed.is_empty() && is_a_name(typed) && !(is_told && looks_like_a_key(typed));
    is_theirs.then(|| format!("{before}{typed}{after}"))
}

/// `localhost:8080` or `models.example/v1`, as a browser takes it.
fn with_a_scheme(typed: &str) -> String {
    let name = typed.split(['/', '?']).next().unwrap_or_default();
    let is_a_place = name.eq_ignore_ascii_case("localhost") || name.contains(['.', ':']);
    if typed.contains("://") || !is_a_place || looks_like_a_key(name) {
        return typed.to_owned();
    }
    let open = format!("http://{typed}");
    // Nobody has a certificate for a number, nor for a name that only their own network knows.
    let is_in_the_house = |name: &str| !name.contains('.') || name.ends_with(".local");
    match Url::parse(&open).ok().as_ref().and_then(Url::host) {
        Some(Host::Domain(name)) if !is_in_the_house(name) => format!("https://{typed}"),
        Some(_) => open,
        None => typed.to_owned(),
    }
}

/// What stands behind the name of the server in such an address.
fn path_of(form: &str) -> &str {
    let behind = form.split_once("://").map_or(form, |(_, behind)| behind);
    let path = behind.find('/').map_or("", |at| &behind[at..]);
    // A part of it that only the user knows is still missing.
    if path.contains('<') { "" } else { path }
}

#[cfg(test)]
mod tests {
    use dardo_providers::{NoAddress, find};

    use super::*;
    use crate::Config;

    #[test]
    fn what_goes_without_saying_may_be_left_out() {
        for (typed, begins) in [
            ("http://localhost:8080/v1", "http://localhost:8080/v1"),
            ("localhost:8080", "http://localhost:8080/v1"),
            ("localhost:8080/", "http://localhost:8080/v1"),
            ("127.0.0.1:8080/v1", "http://127.0.0.1:8080/v1"),
            ("localhost/v1", "http://localhost/v1"),
            ("[::1]:8080", "http://[::1]:8080/v1"),
            (" http://localhost:8080 ", "http://localhost:8080/v1"),
            ("HTTP://LocalHost:8080", "http://localhost:8080/v1"),
            ("models.example", "https://models.example/v1"),
            ("models.example:8443/v1/", "https://models.example:8443/v1"),
            // As it stands in a browser, or in the line that a server begins with.
            ("http://localhost:8080/#/chat/1", "http://localhost:8080/v1"),
            ("http://0.0.0.0:8000", "http://localhost:8000/v1"),
            ("http://[::]:8000/", "http://localhost:8000/v1"),
            // Whoever says more than the name of the server knows where it is.
            ("https://models.example/ai", "https://models.example/ai"),
            (
                "https://models.example/ai/chat/completions",
                "https://models.example/ai",
            ),
        ] {
            let server = find("openai-compatible").unwrap();
            assert_eq!(typed_address(typed, server), begins, "{typed}");
        }
    }

    #[test]
    fn a_server_is_known_by_its_host() {
        for (address, host) in [
            ("https://studio.example:8443/v1", Some("studio.example")),
            ("studio.example/v1?a=b#c", Some("studio.example")),
            ("http://ana:a1B2c3@nas.local:8080", Some("nas.local")),
            ("192.168.1.20:8080", Some("192.168.1.20")),
            ("http://[fd00::1]:8080/v1", Some("[fd00::1]")),
            ("localhost:11434", Some("localhost")),
            (":8080", None),
            ("  ", None),
            // It goes to the first of the two.
            ("https://ada.example\\@studio.example/v1", Some("ada.example")),
        ] {
            assert_eq!(host_typed(address), host, "{address}");
        }
    }

    /// So nothing of them is asked for its number either.
    #[test]
    fn what_is_no_address_stays_as_it_is() {
        let key = "a1B2".repeat(12);
        for typed in ["", "my server", "8080", "qwen", &key, &format!("{key}.{key}.{key}")] {
            for id in ["openai-compatible", "vllm", "azure"] {
                // There it could be the name of theirs.
                if (id, typed) == ("azure", "8080") || (id, typed) == ("azure", "qwen") {
                    continue;
                }
                let provider = find(id).unwrap();
                assert_eq!(typed_address(typed, provider), typed, "{id}");
            }
        }
    }

    #[test]
    fn whoever_has_a_part_of_their_own_may_give_that_alone() {
        let account = "0123456789abcdef0123456789abcdef";
        let of_theirs = format!("https://api.cloudflare.com/client/v4/accounts/{account}/ai/v1");
        for (id, typed, begins) in [
            ("azure", "ana-models", "https://ana-models.openai.azure.com/openai/v1"),
            (
                "azure",
                "https://ana-models.openai.azure.com/",
                "https://ana-models.openai.azure.com/openai/v1",
            ),
            (
                "bedrock",
                "us-east-1",
                "https://bedrock-runtime.us-east-1.amazonaws.com/openai/v1",
            ),
            ("cloudflare", account, &of_theirs),
            // Nobody could say what is missing there.
            ("cloudflare", "https://api.cloudflare.com", "https://api.cloudflare.com"),
            // That of a company, or of whoever passes it on, is as they say.
            ("groq", "https://proxy.example", "https://proxy.example"),
            ("litellm", "localhost:4000", "http://localhost:4000"),
        ] {
            assert_eq!(typed_address(typed, find(id).unwrap()), begins, "{typed}");
        }
    }

    /// In a network of their own nobody has a certificate, and nothing goes there in the open.
    #[test]
    fn what_is_in_the_house_is_known_to_be_open() {
        let server = find("openai-compatible").unwrap();
        for typed in ["192.168.1.20:8080", "nas:8080/v1", "ana.local:1234", "10.0.0.7:11434"] {
            let mut config = Config::default();
            let address = typed_address(typed, server);
            config.base_urls.insert(server.id.into(), address);
            assert_eq!(config.address_of(server), Err(NoAddress::IsOpen), "{typed}");
        }
    }
}
