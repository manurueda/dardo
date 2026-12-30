//! What they asked for lately: short, in a file of theirs, and only while they want it. What they told Dardo to remember
//! has a file of its own now, and stands here too for an older version, which reads it here.

use std::fs;
use std::io;
use std::path::Path;

use dardo_data::counted;
use dardo_kernel::private;
use dardo_kernel::redact::{names_a_secret, without_all_numbers, without_codes};
use dardo_text::unicode::lower_without_marks;
use serde::{Deserialize, Serialize};
use serde_json::Value;

const TASKS: usize = 12;
const MAX_CHARS: usize = 200;
/// Of all the tasks and notes together.
const MAX_CONTEXT: usize = 1500;

/// Beside the file: what they told an older version to remember, as this one found it.
const COPY: &str = "old.json";
/// And one that nobody could read, as it was.
const UNREADABLE: &str = "unreadable.json";

/// An older app wrote when, too.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Entry {
    text: String,
}

/// Of each kind the newest stands first.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Memory {
    tasks: Vec<Entry>,
    /// What an older app noted by itself when somebody began with "remember" or "never".
    /// "To send the invoice to Ana" can be among it, so nobody goes by these: they are
    /// read as the tasks are, and no new ones come.
    #[serde(rename = "preferences", skip_serializing_if = "Vec::is_empty")]
    notes: Vec<Entry>,
    /// What they told it to remember for good. It stands in `knows.md`, and here for an older version: see
    /// [`dardo_knows::Older`]. One before 0.4.80 knows nothing of this name, and would put its notes among these.
    #[serde(rename = "remembered")]
    kept: Vec<Entry>,
    /// All of `kept` is in `knows.md`, too. No older version writes this.
    #[serde(rename = "in_knows")]
    is_in_knows: bool,
    /// What an older version wrote here went there since this one began. Nobody has written that down yet.
    #[serde(skip)]
    is_taken_over: bool,
}

impl Memory {
    /// One that nobody can read is put aside, and not written over.
    pub fn load(file: &Path) -> Memory {
        let mut memory: Memory = serde_json::from_slice(&fs::read(file).unwrap_or_default()).unwrap_or_else(|_| {
            let aside = file.with_extension(UNREADABLE);
            if !aside.exists() && fs::metadata(file).is_ok_and(|file| file.len() > 0) {
                let _ = fs::rename(file, aside);
            }
            Memory::default()
        });
        // An older app kept numbers of cards, and codes.
        let may_stay = |entry: &Entry| clean(&entry.text).is_some();
        memory.tasks.retain(may_stay);
        memory.notes.retain(may_stay);
        memory
    }

    pub fn save(&self, file: &Path) -> io::Result<()> {
        private::replace(file, &serde_json::to_vec_pretty(self)?)
    }

    /// The user asked for something. What was asked again is the newest again.
    pub fn remember(&mut self, task: &str) {
        let Some(text) = clean(task) else { return };
        self.tasks
            .retain(|entry| entry.text.to_lowercase() != text.to_lowercase());
        self.tasks.insert(0, Entry { text });
        self.tasks.truncate(TASKS);
    }

    /// Something that they asked for is over, and this is what may be kept of its words. What went into a field that
    /// hides it is not in them, and nobody knew that when it began. The answer is whether that was here.
    pub fn is_over(&mut self, said: &str) -> bool {
        let said = said.split_whitespace().collect::<Vec<_>>().join(" ");
        let holds_more = |entry: &Entry| {
            let without = without_all_numbers(&entry.text);
            // A long one is cut off here.
            without != entry.text && said.starts_with(&without) || said == counted(&entry.text)
        };
        let before = self.tasks.len();
        self.tasks.retain(|entry| !holds_more(entry));
        self.tasks.len() != before
    }

    /// What stands here for an older version, the newest last.
    pub fn kept(&self) -> Vec<String> {
        self.kept.iter().rev().map(|entry| entry.text.clone()).collect()
    }

    /// The same, when it is not all in `knows.md`: an older version has written here since.
    pub fn not_in_knows(&self) -> Option<Vec<String>> {
        (!self.is_in_knows && !self.is_taken_over).then(|| self.kept())
    }

    /// It is all there now. Done twice, what they had forgotten in between would come back.
    pub fn taken_over(&mut self) {
        self.is_taken_over = true;
    }

    /// An older version wrote here last.
    pub fn is_of_another(&self) -> bool {
        !self.is_in_knows
    }

    /// `knows.md` cannot be read, or these cannot be written there. They stand here until that is mended.
    pub fn stands_in(&mut self, new: Vec<String>) {
        (self.is_in_knows, self.is_taken_over) = (false, false);
        let new = new.into_iter().map(|text| Entry { text });
        let new: Vec<Entry> = new.rev().filter(|entry| !self.kept.contains(entry)).collect();
        self.kept.splice(..0, new);
    }

    /// All of it is in `knows.md` now, and stands here in these `lines`. Whether that is new.
    pub fn follow(&mut self, lines: Vec<String>) -> bool {
        let is_new = self.kept() != lines || !self.is_in_knows && !lines.is_empty();
        self.is_in_knows = true;
        self.kept = lines.into_iter().rev().map(|text| Entry { text }).collect();
        is_new
    }

    /// All that they told it, and so also what they told the older app, and what they asked for.
    pub fn forget_all(&mut self) {
        self.tasks.clear();
        self.kept.clear();
        self.notes.clear();
    }

    /// They have had these forgotten: "remember that my station is Riverside" goes, too. The answer is whether one was
    /// here.
    pub fn forget(&mut self, gone: &[String]) -> bool {
        let words = |text: &str| {
            let text = lower_without_marks(text);
            let words = text
                .split(|c: char| !c.is_alphanumeric())
                .filter(|word| !word.is_empty());
            format!(" {} ", words.collect::<Vec<_>>().join(" "))
        };
        let gone: Vec<String> = gone
            .iter()
            .map(|text| words(text))
            .filter(|text| !text.trim().is_empty())
            .collect();
        let before = self.tasks.len();
        self.tasks.retain(|entry| {
            let said = words(&entry.text);
            !gone.iter().any(|gone| said.contains(gone))
        });
        self.tasks.len() != before
    }

    /// All of that, and what an older app noted, in their words.
    pub fn told(&self) -> Vec<String> {
        let all = self.kept.iter().chain(&self.notes).map(|entry| entry.text.clone());
        all.filter(|text| text.chars().any(char::is_alphanumeric)).collect()
    }

    /// Before anything is written over what they told an older version. What they asked for lately is no part of it.
    pub fn copy(&self, file: &Path) -> io::Result<()> {
        let copy = file.with_extension(COPY);
        let has_nothing = self.kept.is_empty() && self.notes.is_empty();
        if self.is_in_knows || has_nothing || copy.exists() {
            return Ok(());
        }
        let Ok(text) = fs::read(file) else {
            return Ok(());
        };
        let mut all: Value = serde_json::from_slice(&text)?;
        if let Some(all) = all.as_object_mut() {
            all.remove("tasks");
        }
        private::replace(&copy, &serde_json::to_vec_pretty(&all)?)
    }

    /// What they have had forgotten is in no copy either. When nothing is left there is none.
    pub fn forget_in_copy(&self, file: &Path, gone: &[String]) -> io::Result<()> {
        let copy = file.with_extension(COPY);
        if !copy.exists() {
            return Ok(());
        }
        let before: Value = serde_json::from_slice(&fs::read(&copy)?)?;
        let mut all = before.clone();
        if let Some(kept) = all["remembered"].as_array_mut() {
            kept.retain(|entry| !gone.iter().any(|gone| entry["text"] == **gone));
        }
        if self.notes.is_empty() {
            all["preferences"] = Value::Array(vec![]);
        }
        let is_empty = |kind: &str| all[kind].as_array().is_none_or(Vec::is_empty);
        match all == before {
            _ if is_empty("remembered") && is_empty("preferences") => private::delete(&copy),
            true => Ok(()),
            false => private::replace(&copy, &serde_json::to_vec_pretty(&all)?),
        }
    }

    pub fn delete_copies(file: &Path) -> io::Result<()> {
        let [copy, unreadable] = [COPY, UNREADABLE].map(|kind| private::delete(&file.with_extension(kind)));
        copy.and(unreadable)
    }

    /// What they asked for lately, and the notes, for the model that plans. Empty when it
    /// is nothing.
    pub fn context(&self) -> String {
        let kinds = [
            ("Stated preferences: ", &self.notes),
            ("Recent tasks (newest first): ", &self.tasks),
        ];
        let lines = kinds.into_iter().filter(|(_, entries)| !entries.is_empty());
        let lines = lines.map(|(title, entries)| {
            let texts: Vec<&str> = entries.iter().map(|entry| entry.text.as_str()).collect();
            format!("{title}{}", texts.join(" | "))
        });
        let all = lines.collect::<Vec<_>>().join("\n");
        all.chars().take(MAX_CONTEXT).collect()
    }

    pub fn is_empty(&self) -> bool {
        self.tasks.is_empty() && self.notes.is_empty() && self.kept.is_empty()
    }
}

/// One line without anything that may be a key or a password. Of a card or a code nothing is left.
fn clean(text: &str) -> Option<String> {
    if names_a_secret(text) || without_codes(text) != text {
        return None;
    }
    let words: Vec<&str> = text.split_whitespace().filter(|word| !may_be_a_key(word)).collect();
    let line: String = words.join(" ").chars().take(MAX_CHARS).collect();
    (!line.is_empty()).then_some(line)
}

fn may_be_a_key(word: &str) -> bool {
    let word = word.trim_matches(|c: char| c.is_ascii_punctuation());
    word.chars().count() >= 20
        && word.chars().all(|c| c.is_alphanumeric() || "-_./+=".contains(c))
        && word.chars().any(char::is_numeric)
        && word.chars().any(char::is_alphabetic)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn after(said: &[&str]) -> Memory {
        let mut memory = Memory::default();
        said.iter().for_each(|text| memory.remember(text));
        memory
    }

    #[test]
    fn the_model_hears_what_they_asked_for() {
        assert_eq!(after(&[]).context(), "");
        let memory = after(&["open  Notes\n", "read the mail", "open notes"]);
        assert_eq!(
            memory.context(),
            "Recent tasks (newest first): open notes | read the mail"
        );
    }

    #[test]
    fn what_stands_in_their_file_stands_here_for_an_older_version() {
        let mut memory = after(&["open Notes"]);
        assert_eq!(memory.not_in_knows(), Some(vec![]));
        assert!(!memory.follow(vec![]), "there is nothing to write");
        let all = ["I take the train", "My station is Riverside"].map(String::from);
        assert!(memory.follow(all.clone().into()));
        assert!(!memory.follow(all.clone().into()));
        assert_eq!((memory.kept(), memory.not_in_knows()), (all.clone().into(), None));
        assert_eq!(memory.context(), "Recent tasks (newest first): open Notes");
        // An older version writes the same, and no word of whether it is in their file.
        let mut file = serde_json::to_value(&memory).unwrap();
        file.as_object_mut().unwrap().remove("in_knows").unwrap();
        let mut older: Memory = serde_json::from_value(file).unwrap();
        assert_eq!(older.not_in_knows(), Some(all.clone().into()));
        assert!(older.follow(all.clone().into()), "they agree again");
        assert_eq!(older, memory);
        // And these cannot be written into their file.
        memory.stands_in(vec![all[0].clone(), "I walk".into(), "I run".into()]);
        let there = [&all[0], &all[1], "I walk", "I run"].map(String::from);
        assert_eq!(memory.not_in_knows(), Some(there.into()));
        memory.forget_all();
        assert_eq!((memory.kept(), memory.is_empty()), (vec![], true));
    }

    #[test]
    fn what_they_have_forgotten_is_in_nothing_they_asked_for() {
        let mut memory = after(&[
            "remember that my station is Riverside",
            "open Notes",
            "Forget that my station is Riverside!",
        ]);
        assert!(!memory.forget(&["I run".into(), "…".into()]));
        assert!(memory.forget(&["My station is Riverside.".into()]));
        assert_eq!(memory.context(), "Recent tasks (newest first): open Notes");
    }

    #[test]
    fn there_is_a_copy_of_what_an_older_version_was_told() {
        let home = tempfile::tempdir().unwrap();
        let file = home.path().join("memory.json");
        let copy = home.path().join("memory.old.json");
        let read = || serde_json::from_slice::<Value>(&fs::read(&copy).unwrap()).unwrap();
        Memory::default().copy(&file).unwrap();
        let older = r#"{"tasks": [{"text": "open Notes"}], "preferences": [{"text": "I use Arc"}],
            "remembered": [{"text": "I run"}, {"text": "I walk"}], "more": 1}"#;
        fs::write(&file, older).unwrap();
        let mut memory = Memory::load(&file);
        memory.copy(&file).unwrap();
        let mut all: Value = serde_json::from_str(older).unwrap();
        all.as_object_mut().unwrap().remove("tasks");
        assert_eq!(read(), all);
        // Once is enough, and what they have forgotten since is not in it.
        memory.follow(vec!["I walk".into()]);
        memory.save(&file).unwrap();
        memory.stands_in(vec![]);
        memory.copy(&file).unwrap();
        assert_eq!(read(), all);
        memory
            .forget_in_copy(&file, &["I run".into(), "I swim".into()])
            .unwrap();
        assert_eq!(read()["remembered"], serde_json::json!([{"text": "I walk"}]));
        assert_eq!(
            (read()["preferences"].clone(), read()["more"].clone()),
            (all["preferences"].clone(), 1.into())
        );
        memory.forget_all();
        memory.forget_in_copy(&file, &["I walk".into()]).unwrap();
        assert!(!copy.exists(), "nothing is left in it");
        memory.forget_in_copy(&file, &["I walk".into()]).unwrap();
        Memory::delete_copies(&file).unwrap();
        assert!(!copy.exists());
    }

    #[test]
    fn little_is_kept() {
        let long = "é".repeat(300);
        let many: Vec<String> = (0..30).map(|n| format!("open {n} {long}")).collect();
        let memory = after(&many.iter().map(String::as_str).collect::<Vec<_>>());
        assert_eq!(memory.tasks.len(), TASKS);
        assert!(memory.tasks[0].text.starts_with("open 29 "));
        assert_eq!(memory.tasks[0].text.chars().count(), MAX_CHARS);
        assert_eq!(memory.context().chars().count(), MAX_CONTEXT);
    }

    #[test]
    fn keys_and_passwords_are_not() {
        for said in [
            "my Password is hunter2",
            "remember the API key",
            "recuerda que mi contraseña es hunter2",
            "acuérdate de que el pin es 1234",
            "a partir de ahora la clave es hunter2",
            "la CLAVE del wifi es hunter2",
            "el código es 123456",
            "mein Passwort ist hunter2",
            "my pin is 1234",
            "my card is 4242 4242 4242 4242",
            "paga con la 4242424242424242",
            "its cvv is 123",
            "the code they sent is 482913",
        ] {
            assert_eq!(after(&[said]), Memory::default(), "{said}");
        }
        for said in [
            "pinta el panel de Opinión",
            "Dile a Claude Code que mire el PR 1234",
            "ejecuta el código de la línea 120",
        ] {
            assert_ne!(after(&[said]), Memory::default(), "{said}");
        }
        let key = ["abcdef", "ghijkl", "0123456789"].concat();
        let memory = after(&[
            &format!("use \"{key}\" for the build"),
            "see https://example.com/a/long/path",
        ]);
        assert_eq!(
            memory.context(),
            "Recent tasks (newest first): see https://example.com/a/long/path | use for the build"
        );
        assert_eq!(after(&[&key]), Memory::default());
    }

    /// They called it neither a password nor a code, and only its field did.
    #[test]
    fn what_went_into_a_field_that_hides_it_is_forgotten() {
        let long = format!("type 482913 there {}", "and then go on ".repeat(20));
        let hidden = long.replace("482913", "•••");
        for (asked, over) in [
            ("type  482913 there", "type ••• there"),
            ("log me in with hunter2", "(22 letters)"),
            (long.as_str(), hidden.as_str()),
        ] {
            let mut memory = after(&["open Notes 2026", asked]);
            assert!(memory.is_over(over), "{asked}");
            assert_eq!(memory, after(&["open Notes 2026"]), "{asked}");
            assert!(!memory.is_over(over), "{asked}");
        }
        let mut memory = after(&["open Notes 2026"]);
        assert!(!memory.is_over("open Notes 2026") && !memory.is_empty());
    }

    #[test]
    fn comes_back() {
        let home = tempfile::tempdir().unwrap();
        let file = home.path().join("memory.json");
        let mut memory = after(&["open Notes"]);
        memory.follow(vec!["I use Safari".into(), "I use Arc".into()]);
        memory.save(&file).unwrap();
        assert_eq!(Memory::load(&file), memory);
        // One that nobody can read is not written over.
        fs::write(&file, "{half").unwrap();
        assert_eq!(Memory::load(&file), Memory::default());
        memory.save(&file).unwrap();
        let aside = home.path().join("memory.unreadable.json");
        assert_eq!(fs::read_to_string(&aside).unwrap(), "{half");
        assert_eq!(Memory::load(&file), memory);
        Memory::delete_copies(&file).unwrap();
        assert!(!aside.exists());
        fs::write(&file, "").unwrap();
        assert_eq!(Memory::load(&file), Memory::default());
        assert!(!aside.exists(), "nothing stood there");
    }

    #[test]
    fn a_number_that_an_older_app_kept_does_not_come_back() {
        let home = tempfile::tempdir().unwrap();
        let file = home.path().join("memory.json");
        let older = r#"{"tasks": [{"text": "my card is 4242 4242 4242 4242"}, {"text": "open Notes"}],
            "preferences": [{"text": "the code they sent is 482913"}, {"text": "I use Arc"}]}"#;
        fs::write(&file, older).unwrap();
        assert_eq!(
            Memory::load(&file).context(),
            "Stated preferences: I use Arc\nRecent tasks (newest first): open Notes"
        );
    }

    /// It noted what was to be done as well, and cut off how that began.
    #[test]
    fn nobody_goes_by_what_an_older_app_noted() {
        let home = tempfile::tempdir().unwrap();
        let file = home.path().join("memory.json");
        let older = r#"{"version": 1, "tasks": [{"text": "open Notes", "at": "2026-12-20T10:00:00Z"}],
            "preferences": [{"text": "to send the invoice to Ana", "at": "2026-12-20T10:00:00Z"}, {"text": "I use Arc"}]}"#;
        fs::write(&file, older).unwrap();
        let mut memory = Memory::load(&file);
        assert_eq!(memory.kept(), [""; 0]);
        let context = "Stated preferences: to send the invoice to Ana | I use Arc\n\
                       Recent tasks (newest first): open Notes";
        assert_eq!(memory.context(), context);
        memory.follow(vec!["I walk".into()]);
        memory.save(&file).unwrap();
        assert_eq!(
            (Memory::load(&file).context().as_str(), &memory),
            (context, &Memory::load(&file))
        );
        // When they go back to it, it does not count this among its notes.
        let file: serde_json::Value = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
        assert!(!file["preferences"].to_string().contains("I walk"), "{file}");
        // They have all of it forgotten.
        memory.follow(vec![]);
        assert_eq!(memory.context(), context, "not a word of these");
        memory.forget_all();
        assert_eq!(memory.context(), "");
        let only_notes: Memory = serde_json::from_str(r#"{"preferences": [{"text": "I use Arc"}]}"#).unwrap();
        assert!(!only_notes.is_empty() && only_notes.context() == "Stated preferences: I use Arc");
    }
}
