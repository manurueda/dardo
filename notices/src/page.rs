//! The file: whose work is in the program, and then their words.

use std::collections::HashMap;

use crate::crates::Crate;
use crate::files::Found;
use crate::kept;

const HEAD: &str = "\
Third-party notices

Dardo is made with the work of many others. First comes what of theirs is in this
program, with its license and the place of its source, and then the words that they
ask to go with it. The license of Dardo itself is in the file LICENSE.
";

#[derive(Default)]
pub struct Page {
    /// A line for each work.
    list: Vec<String>,
    /// Each text once, with all that it is for.
    texts: Vec<(Vec<String>, String)>,
    /// Where a text is, by its words: one more space makes no other text.
    known: HashMap<String, usize>,
    /// The crates that say nowhere whose they are.
    silent: Vec<String>,
}

impl Page {
    pub fn add(&mut self, one: &Crate, found: &[Found]) -> Result<(), String> {
        if let Some(place) = &one.ours {
            for text in found {
                let folder = place.join(&text.folder).display().to_string().replace('\\', "/");
                self.keep(
                    &format!("What Dardo has in {}", folder.trim_end_matches('/')),
                    &text.text,
                );
            }
            return Ok(());
        }
        let name = format!("{} {}", one.name, one.version);
        self.list.push(format!("{name} ({}) {}", one.license, one.repository));
        for text in found {
            self.text(&name, &text.text);
        }
        for (what, text) in kept::inside(one)? {
            self.keep(what, text);
        }
        if !found.iter().any(|text| text.file && text.folder.as_os_str().is_empty()) {
            match kept::from(&one.repository) {
                Some(texts) => texts.iter().for_each(|text| self.text(&name, text)),
                None => self.silent.push(name),
            }
        }
        Ok(())
    }

    /// Of what is no crate.
    pub fn keep(&mut self, what: &str, text: &str) {
        self.list.push(what.into());
        self.text(what, text);
    }

    fn text(&mut self, what: &str, text: &str) {
        let words = text.split_whitespace().collect::<Vec<_>>().join(" ");
        let at = *self.known.entry(words).or_insert_with(|| {
            let text = text.replace("\r\n", "\n");
            self.texts
                .push((Vec::new(), text.trim_end().trim_start_matches('\n').into()));
            self.texts.len() - 1
        });
        let whose = &mut self.texts[at].0;
        if whose.last().is_none_or(|last| last != what) {
            whose.push(what.into());
        }
    }

    pub fn done(self) -> Result<String, String> {
        if !self.silent.is_empty() {
            let silent = self.silent.join(", ");
            return Err(format!(
                "nowhere it says whose these are, so notices/src/kept.rs has to: {silent}"
            ));
        }
        let mut page = format!("{HEAD}\n{}\n", self.list.join("\n"));
        // Longer than the lines that are in the texts themselves.
        let (above, below) = ("=".repeat(100), "-".repeat(100));
        for (whose, text) in self.texts {
            page += &format!("\n{above}\n{}\n{below}\n\n{text}\n", whose.join("\n"));
        }
        Ok(page)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn a_crate(name: &str, repository: &str) -> Crate {
        Crate {
            name: name.into(),
            version: "1.0.0".into(),
            license: "MIT".into(),
            repository: repository.into(),
            ..Crate::default()
        }
    }

    fn found(folder: &str, file: bool, text: &str) -> Found {
        Found {
            folder: folder.into(),
            file,
            text: text.into(),
        }
    }

    #[test]
    fn one_text_for_two_crates_stands_there_once() {
        let mut page = Page::default();
        page.add(&a_crate("ada", ""), &[found("", true, "Take it,\r\nbut say so.\n")])
            .unwrap();
        page.add(&a_crate("theo", ""), &[found("", true, "Take it, but\nsay so.")])
            .unwrap();
        let page = page.done().unwrap();
        assert!(page.contains("\nada 1.0.0 (MIT) \ntheo 1.0.0 (MIT) \n"), "{page}");
        assert!(page.contains("=\nada 1.0.0\ntheo 1.0.0\n-"), "{page}");
        assert_eq!(page.matches("Take it,\nbut say so.\n").count(), 1, "{page}");
        assert_eq!(page.matches("say so").count(), 1, "{page}");
    }

    #[test]
    fn a_crate_that_says_nothing_of_itself_is_an_error() {
        let mut page = Page::default();
        // What it says of others is not enough.
        page.add(
            &a_crate("ada", ""),
            &[found("inside", true, "Of Grace"), found("", false, "Of Theo")],
        )
        .unwrap();
        page.add(&a_crate("nora", ""), &[]).unwrap();
        assert!(page.done().unwrap_err().ends_with(": ada 1.0.0, nora 1.0.0"));
    }

    #[test]
    fn what_is_kept_goes_with_its_crate() {
        let mut page = Page::default();
        page.add(&a_crate("objc2-any", "https://github.com/madsmtm/objc2"), &[])
            .unwrap();
        assert!(page.done().unwrap().contains("Mads Marquart"));
        // Nobody has looked who is in that version.
        let why = Page::default()
            .add(&a_crate("ort-sys", ""), &[found("", true, "MIT")])
            .unwrap_err();
        assert!(why.contains("ort-sys") && why.contains("this is 1.0.0"), "{why}");
        // Nor what this one brings.
        let brings = Crate {
            links: true,
            ..a_crate("sound-sys", "")
        };
        let why = Page::default().add(&brings, &[found("", true, "MIT")]).unwrap_err();
        assert!(why.starts_with("sound-sys brings a library"), "{why}");
    }

    #[test]
    fn what_dardo_took_over_says_where_it_is() {
        let ours = |place: &str| Crate {
            ours: Some(place.into()),
            ..a_crate("dardo-any", "")
        };
        let mut page = Page::default();
        page.add(&ours("mac/stage"), &[found("fonts", true, "A font")]).unwrap();
        page.add(&ours("brain/text"), &[found("", true, "Letters")]).unwrap();
        page.add(&ours("brain/lines"), &[]).unwrap();
        let page = page.done().unwrap();
        assert!(
            page.contains("\nWhat Dardo has in mac/stage/fonts\nWhat Dardo has in brain/text\n\n="),
            "{page}"
        );
        assert!(!page.contains("dardo-any") && !page.contains("brain/lines"), "{page}");
    }
}
