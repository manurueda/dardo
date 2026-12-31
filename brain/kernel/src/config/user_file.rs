//! The settings file that the user writes: where it is, and how a program puts a
//! setting into it that they chose, with every other line as it was.

use std::fs;
use std::io::ErrorKind;
use std::ops::Range;
use std::path::{Path, PathBuf};

use toml::de::{DeTable, DeValue};
use toml::{Table, Value};

use super::chosen::goes_along;
use super::{CLAUDE, ConfigError, Env};
use crate::private;

pub fn user_file(env: &Env) -> PathBuf {
    env.home().join(".config/dardo/config.toml")
}

/// Whether the user chose for Live alone: this file names somebody else there than for the
/// rest, or `off`. Only the file tells. In the settings that run, a variable may name
/// another one, and whoever has no key is left out.
pub fn has_its_own_talker(file: &Path) -> bool {
    let plans = word_in(file, "provider").unwrap_or_else(|| CLAUDE.into());
    word_in(file, "live_provider").is_some_and(|talks| !goes_along(&talks, &plans))
}

/// Whether this file has that setting, whatever it says of it.
pub fn is_in(file: &Path, setting: &Setting) -> bool {
    value_in(file, setting.name).is_some_and(|value| match setting.of {
        Some(of) => value.get(of).is_some(),
        None => true,
    })
}

/// What this file says of that setting. `None`: nothing, or that is no word.
pub fn word_in(file: &Path, name: &str) -> Option<String> {
    Some(value_in(file, name)?.as_str()?.to_owned())
}

fn value_in(file: &Path, name: &str) -> Option<Value> {
    let text = fs::read_to_string(file).unwrap_or_default();
    // Whoever writes into it says what is wrong with it.
    let mut settings = parsed(&text).unwrap_or_default();
    settings.remove(&name_in(&settings, name))
}

/// A setting that a program writes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Setting<'a> {
    pub name: &'a str,
    /// Of whom, in a setting that has a value for each: `base_urls`.
    pub of: Option<&'a str>,
    pub value: &'a str,
}

/// Puts these into a file of settings, which may not be there yet.
pub fn write_settings(file: &Path, settings: &[Setting]) -> Result<(), ConfigError> {
    let cannot = |what, why: String| ConfigError(format!("cannot {what} {}: {why}", file.display()));
    // Some keep the real one elsewhere, and have a link to it here.
    let place = fs::canonicalize(file).unwrap_or(file.into());
    let mut text = match fs::read_to_string(&place) {
        Ok(text) => text,
        Err(e) if e.kind() == ErrorKind::NotFound => String::new(),
        Err(e) => return Err(cannot("read", private::reason(&e))),
    };
    for setting in settings {
        text = with(&text, setting).ok_or_else(|| {
            let line = format!("{} = {}", setting.path(), Value::from(setting.value));
            cannot("change", format!("write this into it yourself: {line}"))
        })?;
    }
    private::replace(&place, text.as_bytes()).map_err(|e| cannot("write", private::reason(&e)))
}

impl Setting<'_> {
    fn path(&self) -> String {
        match self.of {
            Some(of) => format!("{}.{of}", self.name),
            None => self.name.into(),
        }
    }

    fn put(&self, settings: &mut Table) -> Option<()> {
        let (table, name) = match self.of {
            Some(of) => {
                let all = settings.entry(self.name).or_insert_with(|| Table::new().into());
                (all.as_table_mut()?, of)
            }
            None => (settings, self.name),
        };
        table.insert(name.into(), self.value.into());
        Some(())
    }
}

/// Windows PowerShell writes a byte order mark first.
fn without_mark(text: &str) -> &str {
    text.trim_start_matches('\u{feff}')
}

fn parsed(text: &str) -> Option<Table> {
    without_mark(text).parse().ok()
}

/// As a setting is written there: a hyphen does as well as an underscore.
fn name_in(settings: &Table, name: &str) -> String {
    let hyphenated = name.replace('_', "-");
    match !settings.contains_key(name) && settings.contains_key(&hyphenated) {
        true => hyphenated,
        false => name.into(),
    }
}

/// The text with this setting. `None`: it is written there in a way that only a
/// person can change.
fn with(text: &str, setting: &Setting) -> Option<String> {
    let text = without_mark(text);
    let mut wanted = parsed(text)?;
    let name = &name_in(&wanted, setting.name);
    let setting = &Setting { name, ..*setting };
    setting.put(&mut wanted)?;
    let (at, new) = change(text, setting)?;
    let mut changed = text.to_owned();
    changed.replace_range(at, &new);
    // Whatever stands there, the file says this now and all that it said before.
    let is_right = changed.parse::<Table>().is_ok_and(|said| said == wanted);
    is_right.then_some(changed)
}

/// What takes the place of what.
fn change(text: &str, setting: &Setting) -> Option<(Range<usize>, String)> {
    let settings = DeTable::parse(text).ok()?;
    let value = Value::from(setting.value);
    let end = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let first_line = (0..0, format!("{} = {value}{end}", setting.path()));
    let Some(there) = settings.get_ref().get(setting.name) else {
        return Some(first_line);
    };
    let Some(of) = setting.of else {
        return Some((there.span(), value.to_string()));
    };
    let DeValue::Table(all) = there.get_ref() else {
        return None;
    };
    if let Some(there) = all.get(of) {
        return Some((there.span(), value.to_string()));
    }
    let start = there.span().start;
    Some(match text.as_bytes().get(start)? {
        // `[base_urls]`: in a line of its own after that.
        b'[' => {
            let line = text[start..].find(['\r', '\n']).map_or(text.len(), |at| start + at);
            (line..line, format!("{end}{of} = {value}"))
        }
        // `base_urls = { … }`
        b'{' => (start + 1..start + 1, format!(" {of} = {value},")),
        // `base_urls.vllm = "…"`
        _ => first_line,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn provider(value: &str) -> Setting<'_> {
        Setting {
            name: "provider",
            of: None,
            value,
        }
    }

    fn address(value: &str) -> Setting<'_> {
        Setting {
            name: "base_urls",
            of: Some("vllm"),
            value,
        }
    }

    #[test]
    fn a_setting_changes_and_every_other_line_stays() {
        let mine = "# mine\nmax_turns = 4 # few\nprovider = 'ollama:x' # at home\n\n[keys]\nopenai = 'MY_KEY'\n";
        for (text, changed) in [
            ("", "provider = \"openai:gpt\"\n"),
            ("max_turns = 4", "provider = \"openai:gpt\"\nmax_turns = 4"),
            // In a table it would be a setting of that table.
            (
                "[keys]\nopenai = 'MY_KEY'\n",
                "provider = \"openai:gpt\"\n[keys]\nopenai = 'MY_KEY'\n",
            ),
            (mine, &*mine.replace("'ollama:x'", "\"openai:gpt\"")),
            (
                "\u{feff}max_turns = 4\r\n",
                "provider = \"openai:gpt\"\r\nmax_turns = 4\r\n",
            ),
        ] {
            assert_eq!(with(text, &provider("openai:gpt")).as_deref(), Some(changed), "{text}");
        }
    }

    /// Or it would stand there twice, and nobody could say which of them counts.
    #[test]
    fn a_name_with_a_hyphen_is_the_same_one() {
        let talks = Setting {
            name: "live_provider",
            ..provider("openai:gpt")
        };
        for (text, changed) in [
            ("live-provider = 'off'\n", "live-provider = \"openai:gpt\"\n"),
            ("live_provider = 'off'\n", "live_provider = \"openai:gpt\"\n"),
            ("max-turns = 4\n", "live_provider = \"openai:gpt\"\nmax-turns = 4\n"),
        ] {
            assert_eq!(with(text, &talks).as_deref(), Some(changed));
        }
        assert_eq!(
            with("[base-urls]\nollama = 'O'\n", &address("U")).as_deref(),
            Some("[base-urls]\nvllm = \"U\"\nollama = 'O'\n")
        );
    }

    #[test]
    fn the_two_lines_of_the_file_say_whether_somebody_is_there_for_live_alone() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("config.toml");
        assert!(!has_its_own_talker(&file), "there is none yet");
        for (text, is_so) in [
            ("max_turns = 4", false),
            ("provider = 'openai:m'", false),
            ("provider = 'openai:m'\nlive_provider = 'openai:m'", false),
            ("provider = 'grok:m'\nlive-provider = 'xai:m'", false),
            ("provider = 'openai'\nlive_provider = 'openai:default'", false),
            // Claude Code does the rest where nobody is named for that.
            ("live_provider = 'claude-code:claude-sonnet-5-6'", false),
            ("live_provider = 'claude-code:claude-opus-5-6'", true),
            ("live_provider = 'gemini-live:m'", true),
            ("provider = 'openai:m'\nlive_provider = 'openai:another'", true),
            // These two hear, and that one only talks.
            ("provider = 'openai'\nlive_provider = 'openai'", true),
            ("provider = 'openai'\nlive_provider = 'openai:gpt-realtime'", true),
            (
                "provider = 'claude-code'\nlive_provider = 'claude-code:claude-haiku-5-5'",
                true,
            ),
            ("\u{feff}provider = 'openai:m'\r\nlive-provider = 'off'\r\n", true),
            ("not settings at all", false),
        ] {
            fs::write(&file, text).unwrap();
            assert_eq!(has_its_own_talker(&file), is_so, "{text}");
        }
    }

    #[test]
    fn an_address_goes_where_the_others_are() {
        for (text, changed) in [
            ("", "base_urls.vllm = \"U\"\n"),
            (
                "[base_urls] # mine\nollama = 'O'\n[ollama]\nthink = true",
                "[base_urls] # mine\nvllm = \"U\"\nollama = 'O'\n[ollama]\nthink = true",
            ),
            (
                "max_turns = 4\r\n[base_urls]",
                "max_turns = 4\r\n[base_urls]\r\nvllm = \"U\"",
            ),
            ("[base_urls]\nvllm = 'old'\n", "[base_urls]\nvllm = \"U\"\n"),
            (
                "base_urls = {ollama = 'O'}\n",
                "base_urls = { vllm = \"U\",ollama = 'O'}\n",
            ),
            ("base_urls = {}", "base_urls = { vllm = \"U\",}"),
            (
                "base_urls.ollama = 'O'\n",
                "base_urls.vllm = \"U\"\nbase_urls.ollama = 'O'\n",
            ),
        ] {
            assert_eq!(with(text, &address("U")).as_deref(), Some(changed), "{text}");
        }
    }

    #[test]
    fn what_cannot_be_changed_is_left_to_the_user() {
        for text in ["base_urls = 7", "not settings at all"] {
            assert_eq!(with(text, &address("U")), None, "{text}");
        }
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("config.toml");
        fs::write(&file, "base_urls = 7").unwrap();
        let why = write_settings(&file, &[address("U")]).unwrap_err().to_string();
        assert!(
            why.ends_with("config.toml: write this into it yourself: base_urls.vllm = \"U\""),
            "{why}"
        );
        assert_eq!(fs::read_to_string(&file).unwrap(), "base_urls = 7");
    }

    #[test]
    fn the_file_is_made_when_it_is_missing_and_a_link_stays_one() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("dardo/config.toml");
        write_settings(&file, &[address("U"), provider("vllm:m")]).unwrap();
        let written = "provider = \"vllm:m\"\nbase_urls.vllm = \"U\"\n";
        assert_eq!(fs::read_to_string(&file).unwrap(), written);
        #[cfg(unix)]
        {
            let link = folder.path().join("link.toml");
            std::os::unix::fs::symlink(&file, &link).unwrap();
            write_settings(&link, &[provider("vllm:n")]).unwrap();
            assert!(fs::symlink_metadata(&link).unwrap().is_symlink());
            assert_eq!(fs::read_to_string(&file).unwrap(), written.replace(":m", ":n"));
        }
    }
}
