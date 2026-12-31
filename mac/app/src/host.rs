//! What a server of the user's own is called where they read of it. Its row in the table is named after the way one speaks
//! to it, which says nothing to them: they know it by the host that they typed.
//!
//! Only what they see has it. What is kept, what they report and what goes out stay as they were: nobody else has to know
//! where it is.

use std::borrow::Cow;

use dardo_kernel::config::host_typed;
use dardo_providers::find;

/// Any server of theirs, whoever made it.
pub const SERVER: &str = "openai-compatible";
/// Of a host, in characters, on a line that has to hold more: "is not ready" has room behind it in every language.
const ON_A_LINE: usize = 20;

/// `words` about whoever thinks, as they read them. `address`: where that server of theirs is.
pub fn by_host<'a>(words: &'a str, address: &str) -> Cow<'a, str> {
    named(words, address, usize::MAX)
}

/// The same where one line has to hold all of it.
pub fn by_host_on_a_line<'a>(words: &'a str, address: &str) -> Cow<'a, str> {
    named(words, address, ON_A_LINE)
}

fn named<'a>(words: &'a str, address: &str, most: usize) -> Cow<'a, str> {
    let name = find(SERVER).expect("the table has it").name;
    match host_typed(address) {
        Some(host) if words.contains(name) => words.replace(name, &shortened(host, most)).into(),
        _ => words.into(),
    }
}

/// Without its middle: one knows it by how it begins and ends.
fn shortened(host: &str, most: usize) -> Cow<'_, str> {
    let all: Vec<char> = host.chars().collect();
    if all.len() <= most {
        return host.into();
    }
    let before = (most - 1) / 2;
    let behind = all.len() - (most - 1 - before);
    let parts = all[..before].iter().chain(&['…']).chain(&all[behind..]);
    parts.collect::<String>().into()
}

#[cfg(test)]
mod tests {
    use dardo_language::Written;

    use super::*;
    use crate::notice::Notice;

    /// In a text from the right the marks around a name stay where they are.
    #[test]
    fn they_read_the_host_that_they_typed() {
        let row = find(SERVER).unwrap();
        for language in Written::all() {
            let told = row.bad_key().told(language.texts());
            let read = by_host(&told, "https://studio.example:8443/v1");
            assert_eq!(read, told.replace(row.name, "studio.example"), "{}", language.code());
            assert!(told.contains(row.name) && !read.contains("8443"), "{read}");
        }
        for (words, address, read) in [
            ("OpenAI-compatible is slow.", "", "OpenAI-compatible is slow."),
            (
                "OpenAI-compatible is slow.",
                "192.168.1.20:8080",
                "192.168.1.20 is slow.",
            ),
            ("Groq is slow.", "https://studio.example/v1", "Groq is slow."),
        ] {
            assert_eq!(by_host(words, address), read);
            assert_eq!(by_host_on_a_line(words, address), read);
        }
    }

    #[test]
    fn a_long_host_leaves_room_on_its_line() {
        let long = "iad01-da243-7f3b2c1d.models.studio.example";
        let words = "OpenAI-compatible is slow.";
        assert_eq!(by_host(words, long), format!("{long} is slow."));
        assert_eq!(by_host_on_a_line(words, long), "iad01-da2…io.example is slow.");
        for host in ["mac-mini.nora.example", "mac-mini.ada.example"] {
            let read = by_host_on_a_line("OpenAI-compatible", host).into_owned();
            assert_eq!((read.chars().count(), read == host), (20, host.len() == 20), "{read}");
        }
        for language in Written::all() {
            let told = language.texts().notices.not_ready("OpenAI-compatible");
            let read = Notice::line(&told).by_host(long);
            assert_eq!(read.short, by_host_on_a_line(&told, long), "{}: cut", language.code());
        }
    }
}
