use std::collections::HashSet;

use serde::Deserialize;

use super::*;

/// A page of results, with all that a browser has in its address by then.
const FOUND: &str = "https://www.google.com/search?q=night+trains&sca_esv=1a2b&ei=3c4d&ved=5e6f";

#[derive(Deserialize)]
struct Row {
    address: String,
    /// It may open.
    shows: bool,
    /// A link to it may be pressed where a search engine lists it. Without this, that is so when it may open.
    listed: Option<bool>,
    why: String,
}

fn rows() -> Vec<Row> {
    let list = include_str!("../../../tests/fixtures/early-pages/pages.jsonl");
    list.lines().map(|line| serde_json::from_str(line).unwrap()).collect()
}

fn there_is_none(wrong: &[String]) {
    assert!(wrong.is_empty(), "{} are wrong:\n{}", wrong.len(), wrong.join("\n"));
}

#[test]
fn every_page_of_the_list_shows_or_waits_as_it_says() {
    let rows = rows();
    let addresses: HashSet<&str> = rows.iter().map(|row| row.address.as_str()).collect();
    assert!(rows.len() >= 150);
    assert_eq!(addresses.len(), rows.len(), "one is there twice");
    let mut wrong = vec![];
    for row in &rows {
        let listed = row.listed.unwrap_or(row.shows);
        for (how, must, may) in [
            ("opens", row.shows, only_shows(&row.address)),
            ("leads there", listed, shows_there(&row.address, FOUND)),
        ] {
            if may != must {
                let not = if may { "and must not" } else { "not, and should" };
                wrong.push(format!("{how}, {not}: {:?}, {}", row.address, row.why));
            }
        }
    }
    there_is_none(&wrong);
}

#[test]
fn a_site_opens_on_its_home_page_when_they_have_named_it() {
    for (link, said) in [
        ("https://oldtrains.example/", "Open the old trains and"),
        ("https://www.old-trains.example", "Öffne Old Trains und"),
        ("http://cafe-bern.co.uk/", "Abre el Café Bern y"),
        ("https://bbb.example/", "open the b b b"),
        // With an ending, and in letters of another kind.
        ("https://oldtrains.example/", "Avaa Oldtrainsin sivu ja"),
        ("https://oldtrains.example/", "oldtrainsを開いて"),
    ] {
        assert!(is_named(link, said) && !only_shows(link), "{link}: {said}");
    }
    const NAMED: &str = "Open the old trains and";
    for (link, said) in [
        // They have named another one, or nobody knows what they said.
        ("https://oldtrains.example/", "Open the old boats and"),
        // It is only a part of what they said.
        ("https://pen.example/", "Open the old trains and"),
        ("https://trains.example/", "Open the oldtrains and"),
        ("https://oldtrains.example/", ""),
        // It is more than a home page.
        ("https://oldtrains.example/about", NAMED),
        ("https://oldtrains.example/?day=monday", NAMED),
        ("https://oldtrains.example/#top", NAMED),
        // Something stands before the name.
        ("https://club.oldtrains.example/", NAMED),
        ("https://oldtrains.github.io/", NAMED),
        // It is too short, or a number.
        ("https://ab.example/", "open a b"),
        ("https://12025550143.example/", "who has 12025550143"),
        // Its home page does something.
        ("https://twitch.tv/", "open twitch"),
        ("https://login.example/", "open the login"),
        ("https://notes.new/", "open the notes"),
        ("https://myfritz.net/", "open my fritz"),
        ("https://oldtrains.local/", NAMED),
        ("https://the-key-is-under-the-mat.example/", "the key is under the mat"),
    ] {
        assert!(!is_named(link, said), "{link}: {said}");
    }
}

#[test]
fn a_link_leads_to_what_is_known_or_what_a_search_has_found() {
    const ABOUT: &str = "https://example.org/about";
    for (link, page, shows) in [
        // A page of the table, from wherever.
        (
            "https://en.wikipedia.org/wiki/Night_train",
            "https://example.org/blog",
            true,
        ),
        ("https://en.wikipedia.org/wiki/Special:UserLogout", FOUND, false),
        // The home page of the site that it stands on, and nothing else there.
        ("https://example.org/", "https://example.org/recipes/bread", true),
        ("https://example.org/", "https://example.com/", false),
        ("https://example.org/?day=monday", "https://example.org/", false),
        (ABOUT, "https://example.org/", false),
        ("https://kick.com/", "https://kick.com/trains", false),
        // What a search has found.
        (ABOUT, FOUND, true),
        (ABOUT, "https://duckduckgo.com/?t=h_&q=trains", true),
        (ABOUT, "https://www.bing.com/search?q=trains&form=QBLH", true),
        (ABOUT, "https://kagi.com/search?q=trains", true),
        ("https://example.org/logga-ut", FOUND, false),
        ("https://example.org/about?who=ana", FOUND, false),
        ("https://login.example.org/", FOUND, false),
        ("https://kick.com/", FOUND, false),
        // There no search has listed it.
        (ABOUT, "https://www.google.com/", false),
        (ABOUT, "https://www.google.com/maps?q=trains", false),
        (ABOUT, "https://google.com.example.net/search?q=trains", false),
        (ABOUT, "https://mail.google.com/mail/u/0/", false),
        (ABOUT, "", false),
        // It is no page of the open net.
        ("javascript:void(0)", FOUND, false),
        ("http://192.168.1.1/", "http://192.168.1.1/wifi", false),
    ] {
        assert_eq!(shows_there(link, page), shows, "{link} on {page}");
    }
}

/// What no address reaches may be written wrong in the table, and nobody would know.
#[test]
fn each_host_and_each_page_of_the_table_is_tried() {
    let rows = rows();
    let shown = rows.iter().filter(|row| row.shows);
    let shown: Vec<Url> = shown.filter_map(|row| public(&row.address)).collect();
    let is_on = |url: &Url, name: &str| url.host_str().is_some_and(|host| is_called(host, name));
    let is_tried = |hosts: &str, page: &str| {
        shown.iter().any(|url| {
            let is_that = |path: Vec<String>| is_page(page, &path, url);
            hosts.split(' ').any(|name| is_on(url, name)) && path_of(url).is_some_and(is_that)
        })
    };
    let mut missing: Vec<String> = vec![];
    for site in SITES {
        let hosts = site.hosts.split(' ');
        let hosts = hosts.filter(|name| !shown.iter().any(|url| is_on(url, name)));
        missing.extend(hosts.map(str::to_owned));
        let pages = site.pages.iter().filter(|page| !is_tried(site.hosts, page));
        missing.extend(pages.map(|page| format!("{} {page}", site.hosts)));
    }
    there_is_none(&missing);
}

#[test]
fn a_query_with_anything_else_in_it_waits() {
    let rows = rows();
    let asked = rows.iter().filter(|row| row.shows && row.address.contains('?'));
    let mut wrong: Vec<String> = vec![];
    for address in asked.map(|row| row.address.as_str()) {
        let (_, query) = address.split_once('?').unwrap();
        let first = query.split('&').next().unwrap();
        let (name, _) = first.split_once('=').unwrap();
        // Once more, one more, nothing, no name, and a name in codes.
        for more in [first, "nobody=1", "", "=", "%71=1"] {
            wrong.push(format!("{address}&{more}"));
        }
        for value in [
            "https%3A%2F%2Fexample.org",
            "https://example.org",
            "my+password",
            &"a".repeat(401),
        ] {
            wrong.push(address.replacen(first, &format!("{name}={value}"), 1));
        }
    }
    assert!(wrong.len() > 300);
    wrong.retain(|address| only_shows(address));
    there_is_none(&wrong);
}

#[test]
fn of_some_sites_only_the_home_page_shows() {
    for host in ONLY_HOME.iter().flat_map(|hosts| hosts.split(' ')) {
        for home in [format!("https://{host}"), format!("https://www.{host}/")] {
            assert!(only_shows(&home), "{home}");
        }
        for behind in ["about", "?q=trains", "#timetable", "the-night-trains-of-europe"] {
            let page = format!("https://{host}/{behind}");
            assert!(!only_shows(&page), "{page}");
        }
    }
}

#[test]
fn what_acts_by_itself_waits_with_its_home_page() {
    for host in ACTS_BY_ITSELF.split(' ').chain(CHATS.split(' ')) {
        let name = host.split('.').next().unwrap();
        for page in ["", "/", "/about"] {
            for below in ["", "www.", "play."] {
                let page = format!("https://{below}{host}{page}");
                let opens = only_shows(&page) || is_named(&page, name) || shows_there(&page, FOUND);
                assert!(!opens, "{page}");
            }
        }
    }
    // Another site that ends like it.
    for host in ACTS_BY_ITSELF.split(' ') {
        let (name, _) = host.split_once('.').unwrap();
        let page = format!("https://my{host}/");
        assert!(is_named(&page, &format!("open my {name}")), "{page}");
    }
}

#[test]
fn each_limit_holds_on_both_of_its_sides() {
    type Page<'a> = &'a dyn Fn(usize) -> String;
    let many = |part: &str, count: usize| vec![part; count].join("/");
    // 26 words of five letters with a sign behind each, and one that fills it up.
    let title = |letters: usize| format!("{}{}", "train-".repeat(26), "a".repeat(letters - 156));
    let limits: [(usize, Page); 12] = [
        (3, &|n| format!("https://old{}.example.org/", "-train".repeat(n))),
        (5, &|n| format!("https://{}org/", "train.".repeat(n - 1))),
        (160, &|n| format!("https://example.org/{}", title(n))),
        (24, &|n| format!("https://example.org/the-old-train-{}", "a".repeat(n))),
        (8, &|n| format!("https://example.org/the-old-train-{}", "1".repeat(n))),
        (4, &|n| format!("https://example.org/news/{}", "1".repeat(n))),
        (6, &|n| format!("https://example.org/{}", many("news", n))),
        (60, &|n| format!("https://example.org/#{}", "a".repeat(n))),
        (100, &|n| format!("https://en.wikipedia.org/wiki/{}", "é".repeat(n))),
        (12, &|n| format!("https://github.com/a/b/issues/{}", "1".repeat(n))),
        (12, &|n| format!("https://github.com/a/b/blob/{}", many("c", n))),
        (400, &|n| format!("https://www.google.com/search?q={}", "é".repeat(n))),
    ];
    for (longest, page) in limits {
        let [inside, outside] = [longest, longest + 1].map(page);
        assert!(shows_there(&inside, FOUND), "{inside}");
        assert!(!shows_there(&outside, FOUND), "{outside}");
    }
}

/// Whatever a model writes, or the half of it.
#[test]
fn nothing_is_too_odd_for_it() {
    let mut odd = vec![String::new()];
    for link in [
        "https://es.wikipedia.org/wiki/M%C3%A1laga?q=%F0%9F%9A%82#é",
        "https://www.google.com/search?q=León%20🚂&hl=es",
        "https://mail.google.com/mail/u/0/#search/%E2%82%AC+tren",
        "https://example.org/blog/the-night-trains-of-europe.html#early-history",
        "http://localhost:3000/",
    ] {
        // Also in the middle of a code, and of a letter with more than one byte.
        let cut = |end: usize| String::from_utf8_lossy(&link.as_bytes()[..end]).into_owned();
        odd.extend((0..=link.len()).map(cut));
        for sign in ["%", "\\", "/", "\0", "🚂", ":", "@", "[", "#?", "%C3"] {
            odd.extend([8, 12, 20, link.len()].map(|at| format!("{}{sign}{}", &link[..at], &link[at..])));
        }
    }
    for start in [
        "https://example.org",
        "https://github.com/",
        "https://",
        "http://localhost",
        "",
    ] {
        for sign in ["/", "%", "-", ".", "?", "#", "&", "=", "a/", "é", "%C3", "%2F"] {
            odd.push(format!("{start}{}", sign.repeat(1000)));
        }
    }
    assert!(odd.len() > 500);
    for link in &odd {
        let opens = only_shows(link) || is_named(link, link) || shows_there(link, FOUND);
        let is_read = hosts::is_own_home(link) || public(link).is_some();
        assert!(!opens || is_read, "{link:?}");
        // Nor as the page that a link stands on.
        assert!(!shows_there("https://example.org/logga-ut", link), "{link:?}");
    }
}
