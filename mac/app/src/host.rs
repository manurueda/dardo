//! What a server of the user's own is called where they read of it. Its row in the table is named after the way one speaks
//! to it, which says nothing to them: they know it by the host that they typed.

use std::borrow::Cow;

use dardo_kernel::config::host_typed;
use dardo_providers::find;

/// Any server of theirs, whoever made it.
pub const SERVER: &str = "openai-compatible";

/// `words` about whoever thinks, as they read them. `address`: where that server of theirs is.
///
/// Only what they see has it. What is kept, what they report and what goes out stay as they were: nobody else has to know
/// where it is.
pub fn by_host<'a>(words: &'a str, address: &str) -> Cow<'a, str> {
    let name = find(SERVER).expect("the table has it").name;
    match host_typed(address) {
        Some(host) if words.contains(name) => words.replace(name, host).into(),
        _ => words.into(),
    }
}

#[cfg(test)]
mod tests {
    use dardo_language::Written;

    use super::*;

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
        }
    }
}
