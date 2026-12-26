//! Whether a page may be asked for while the user still talks, by its address alone. To ask a site for a page is a
//! question to it, with all that the user is signed in to, and some sites do something when they hear it: they sign
//! out, unsubscribe, buy, vote. Nobody can list all of these, nor the words for them, so what may open is what is known: a
//! page in the table of `sites.rs`, and the home page of a site that they have named. A wrong no costs two seconds, since
//! the page opens when they have finished, and a wrong yes what they were working on.
//!
//! What the words of an address say counts only for a link that a search engine lists.

mod hosts;
mod parts;
mod sites;
mod words;

use dardo_kernel::redact::holds_a_secret;
use dardo_lines::links::{decoded, link_error};
use dardo_text::unicode::lower_without_marks;
use url::Url;

pub use hosts::public;
use parts::{is_language, is_number, is_of_letters, is_place, is_title};
use sites::{ACTS_BY_ITSELF, CHATS, OF_GITHUB, ONLY_HOME, RESULTS, SITES};
pub(super) use words::acts;

/// It is a page that is known: one of a site in the table, or the first page of a program on this computer.
/// `link`: `https://…`, as `open` takes it.
pub fn only_shows(link: &str) -> bool {
    link_error(link).is_none() && (hosts::is_own_home(link) || public(link).is_some_and(|url| is_known(&url)))
}

/// It is the home page of a site whose name is in what they `said`: `old-trains.example` of "open the old trains". Its host
/// is that name and an ending. What stands before a name is somebody's own, and can be a button or a sentence.
pub(super) fn is_named(link: &str, said: &str) -> bool {
    let Some(url) = public(link).filter(is_home) else {
        return false;
    };
    let host = url.host_str().unwrap_or_default();
    let Some((name, ending)) = host.strip_prefix("www.").unwrap_or(host).split_once('.') else {
        return false;
    };
    let is_a_name = name.bytes().filter(u8::is_ascii_alphabetic).count() >= 3 && !words::is_a_machine(name);
    is_a_name && hosts::is_an_ending(ending) && !waits(host) && is_said(name, said)
}

/// Some of their words, one after another, are this name: "old trains" is `old-trains`. In some languages a name has an
/// ending, so behind a long one more letters may follow.
fn is_said(name: &str, said: &str) -> bool {
    let name = name.replace('-', "");
    let said = lower_without_marks(said);
    let words: Vec<&str> = said.split(|c: char| !c.is_ascii_alphanumeric()).collect();
    let begins_at = |from: usize| {
        let mut rest = name.as_str();
        for word in words[from..].iter().filter(|word| !word.is_empty()) {
            if *word == rest || rest.len() >= 6 && word.starts_with(rest) {
                return true;
            }
            match rest.strip_prefix(word) {
                Some(more) => rest = more,
                None => return false,
            }
        }
        false
    };
    (0..words.len()).any(begins_at)
}

/// Whether a link may be pressed while they still talk. `page`: the address of the page that it stands on.
///
/// It leads to a page that is known, to the home page of that same site, or to where a search engine sends people: it has
/// opened that itself, again and again, and nothing came of it. Nothing else on a site that nobody knows: under a link of
/// just that name `/logga-ut` signs out, and no list of such words is ever complete.
pub fn shows_there(link: &str, page: &str) -> bool {
    let Some(url) = public(link).filter(|_| link_error(link).is_none()) else {
        return false;
    };
    let host = url.host_str().unwrap_or_default();
    if is_known(&url) {
        return true;
    }
    if pages_of(host).or_else(|| pages_above(host)).is_some() || waits(host) {
        return false;
    }
    Url::parse(page).is_ok_and(|page| match page.host_str() == Some(host) {
        true => is_home(&url),
        false => lists_what_it_found(&page) && only_tells(&url),
    })
}

/// `None`: it has an empty part, or a site may read one in another way than this does.
fn path_of(url: &Url) -> Option<Vec<String>> {
    url.path().strip_prefix('/').and_then(parts::of)
}

fn is_home(url: &Url) -> bool {
    url.path() == "/" && url.query().is_none() && url.fragment().is_none()
}

/// A page of a site in the table, or the home page of a host below one.
fn is_known(url: &Url) -> bool {
    let (Some(host), Some(path)) = (url.host_str(), path_of(url)) else {
        return false;
    };
    match pages_of(host) {
        Some(pages) => is_home(url) || pages.iter().any(|page| is_page(page, &path, url)),
        None => is_home(url) && !waits(host) && pages_above(host).is_some_and(|pages| !pages.is_empty()),
    }
}

/// Not even its home page may be asked for. `docs.new` makes a document by being opened, a machine may do on its first page
/// what it is there for, some begin to play, and in some a chat comes up.
fn waits(host: &str) -> bool {
    let acts = [ACTS_BY_ITSELF, CHATS].iter().any(|hosts| hosts::is_in(hosts, host));
    acts || host.ends_with(".new") || has_a_machine(host) || can_hold_a_sentence(host)
}

/// Words of the user can hide in the name of a host, and whoever owns that hears them as soon as somebody asks for it:
/// `the-key-is-under-the-mat.example.net`, or the same with dots.
fn can_hold_a_sentence(host: &str) -> bool {
    host.split('.').count() > 5 || host.split('.').any(|part| part.matches('-').count() > 3)
}

/// A part of its host is the name of one: `login.example.org`. The last two say only whose it is.
fn has_a_machine(host: &str) -> bool {
    host.rsplit('.').skip(2).any(words::is_a_machine)
}

fn lists_what_it_found(page: &Url) -> bool {
    let (Some(host), Some(path)) = (page.host_str(), path_of(page)) else {
        return false;
    };
    let is_one =
        |(hosts, way): &(&str, &str)| hosts.split(' ').any(|name| is_called(host, name)) && leads_to(way, &path);
    let has_words = |query: &str| query.split('&').any(|field| field.starts_with("q="));
    page.query().is_some_and(has_words) && RESULTS.iter().any(is_one)
}

/// On a site that nobody knows: each part of its path shows something by its name, and one at most is the title of a text.
fn only_tells(url: &Url) -> bool {
    let Some(path) = path_of(url) else {
        return false;
    };
    let is_alone = url.query().is_none() && url.fragment().is_none_or(is_place);
    let mut rest = &path[..];
    // Only in front it is a language: `/events/482/ja` says yes to something.
    if let [first, more @ ..] = rest
        && is_language(first)
    {
        rest = more;
    }
    // The year of the news. Any other number is that of something, or of somebody.
    if let [before @ .., last] = rest
        && is_number(last, 4)
        && before.last().is_some_and(|word| words::shows(word))
    {
        rest = before;
    }
    let mut others = rest.iter().filter(|part| !words::shows(part));
    is_alone && path.len() <= 6 && others.next().is_none_or(|part| is_title(part)) && others.next().is_none()
}

/// The pages in the row of a site. `None`: it is not known.
fn pages_of(host: &str) -> Option<&'static [&'static str]> {
    let bare = host.strip_prefix("www.").unwrap_or(host);
    if ONLY_HOME.iter().any(|hosts| hosts.split(' ').any(|name| name == bare)) {
        return Some(&[]);
    }
    let is_it = |hosts: &str| hosts.split(' ').any(|name| is_called(host, name));
    SITES.iter().find(|site| is_it(site.hosts)).map(|site| site.pages)
}

/// Those of the nearest known site above it: of `google.com` for `tools.google.com`.
fn pages_above(host: &str) -> Option<&'static [&'static str]> {
    host.match_indices('.').find_map(|(dot, _)| pages_of(&host[dot + 1..]))
}

/// `name`: a host as a row has it.
fn is_called(host: &str, name: &str) -> bool {
    let (host, name) = match name.strip_prefix("[www.]") {
        Some(name) => (host.strip_prefix("www.").unwrap_or(host), name),
        None => (host, name),
    };
    let (Some((first, rest)), Some((name, ends))) = (host.split_once('.'), name.split_once('.')) else {
        return false;
    };
    let is_first = match name {
        "*" => true,
        "WIKI" => (2..=12).contains(&first.len()) && first.bytes().all(|b| b.is_ascii_alphabetic() || b == b'-'),
        name => name == first,
    };
    is_first && ends.split('|').any(|end| end == rest)
}

/// `page`: as a row has it.
fn is_page(page: &str, path: &[String], url: &Url) -> bool {
    let (page, places) = match page.split_once(" #") {
        Some((page, places)) => (page, Some(places)),
        None => (page, None),
    };
    let (way, names) = page.split_once(" ? ").unwrap_or((page, ""));
    let is_there = |place: &str| match places {
        Some(places) => {
            // Such a place is a way inside of a program, and it can take a question along: `#search/trains?compose=new`
            // opens a letter. In a code none of these signs gets through at all.
            let place = parts::of(place).filter(|_| !place.contains(['?', '&', '=']));
            place.is_some_and(|place| places.split_whitespace().any(|way| leads_to(way, &place)))
        }
        None => is_place(place),
    };
    leads_to(way, path) && asks_only(names, url.query()) && url.fragment().is_none_or(is_there)
}

/// Part by part. `way`: a path or a place as a row has it.
fn leads_to(way: &str, path: &[String]) -> bool {
    let mut rest = path.iter();
    let fits = way.split('/').filter(|one| !one.is_empty()).all(|one| match one {
        "**" => rest.len() <= 12 && rest.by_ref().all(|part| is_any(part)),
        one => rest.next().is_some_and(|part| is_one(one, part)),
    });
    fits && rest.next().is_none()
}

/// `one`: a part as a row has it.
fn is_one(one: &str, part: &str) -> bool {
    match one {
        "N" => is_number(part, 12),
        "OWNER" => is_any(part) && !OF_GITHUB.split(' ').any(|own| own.eq_ignore_ascii_case(part)),
        "LANGUAGE" => is_language(part),
        "TITLE" => is_title(part),
        _ => match one.strip_suffix('*') {
            Some(start) => part.starts_with(start) && is_any(part),
            None => one.split('|').any(|word| word == part),
        },
    }
}

/// A colon leads to what is no page to read, as in `Special:UserLogout`.
fn is_any(part: &str) -> bool {
    part.chars().count() <= 100 && !part.contains(':')
}

/// Only the `names` of the row are in the query, each once, and those that have to be there are.
fn asks_only(names: &str, query: Option<&str>) -> bool {
    let mut left: Vec<&str> = names.split_whitespace().collect();
    let is_asked = |field: &str| {
        let Some((name, value)) = field.split_once('=') else {
            return false;
        };
        let at = left
            .iter()
            .position(|one| one.split(['=', '!', ':']).next() == Some(name));
        at.is_some_and(|at| is_value(left.swap_remove(at), value))
    };
    query.is_none_or(|query| query.split('&').all(is_asked)) && !left.iter().any(|one| one.contains('='))
}

/// `one`: its name as the row has it.
fn is_value(one: &str, value: &str) -> bool {
    let Some(value) = decoded(&value.replace('+', " ")) else {
        return false;
    };
    let is_right = one.split_once('=').is_none_or(|(_, only)| value == only);
    // "!w trains" goes on to an encyclopedia, from wherever it stands in a search, and "\trains" to what comes first. With a
    // colon it is the name of a page that is no article.
    let leads_on = one.ends_with('!') && value.contains(['!', '\\']) || one.ends_with(':') && value.contains(':');
    let is_plain = is_of_letters(&value) && !value.contains(char::is_control) && !value.contains("://");
    is_right && !leads_on && is_plain && value.chars().count() <= 400 && !holds_a_secret(&value)
}

#[cfg(test)]
mod tests;
