//! Who thinks, asked of the user in the terminal: before the first task if nobody was
//! chosen yet, and later when they type the command for it. Whoever has a window for this
//! program alone has no shell to type that in.

use std::{io, mem};

use dardo::{Person, Settings, ask_for_its_key, ask_who_thinks};
use dardo_kernel::config::Env;

use crate::consent::was_given;
use crate::runner::without_keys;
use crate::terminal::Terminal;

/// `false`: they were asked, and left.
pub fn is_known(settings: &Settings, env: &Env, terminal: &mut dyn Terminal) -> Result<bool, String> {
    if !settings.name_nobody(env).map_err(|why| why.to_string())? {
        return ask_for_its_key(settings, env, &mut AtTerminal(terminal));
    }
    // Whoever used it before anybody asked this goes on with the one that they agreed to, and reads who it is.
    if was_given(env) {
        return Ok(true);
    }
    ask(settings, env, terminal)
}

/// `false`: they left.
pub fn ask(settings: &Settings, env: &Env, terminal: &mut dyn Terminal) -> Result<bool, String> {
    let is_known = ask_who_thinks(settings, env, &mut AtTerminal(terminal))?;
    if is_known {
        terminal.tell("To choose again, type dardo use here.");
    }
    Ok(is_known)
}

/// Whether they typed that where they were asked for a task. A key is part of the question, as are the models of
/// each, and for the agent none of them would be anything to do on the screen.
pub fn is_asked_for(text: &str) -> bool {
    is_command(text, dardo::command())
}

/// `started`: what starts this program in a shell. A sentence of ours may have named it so.
fn is_command(text: &str, started: &str) -> bool {
    let text = text.to_lowercase();
    let behind = |name: &str| {
        text.trim_start()
            .strip_prefix(name)?
            .strip_prefix(' ')
            .map(str::to_owned)
    };
    let words = behind("dardo").or_else(|| behind(&started.to_lowercase()));
    let word = words.as_deref().and_then(|words| words.split_whitespace().next());
    matches!(word, Some("use" | "key" | "models"))
}

/// Whether somebody else thinks from now on, by `settings`.
pub fn is_another(settings: &mut Settings, env: &Env, terminal: &mut dyn Terminal) -> bool {
    // Whoever was named when the program started would count before them.
    *settings = mem::take(settings).without("provider");
    let taken = ask_who_thinks(settings, env, &mut AtTerminal(terminal));
    taken.unwrap_or_else(|why| {
        terminal.tell(&why);
        false
    })
}

struct AtTerminal<'a>(&'a mut dyn Terminal);

impl Person for AtTerminal<'_> {
    fn tell(&mut self, words: &str) {
        self.0.tell(words);
    }

    fn ask(&mut self, question: &str) -> Option<String> {
        self.0.ask(question).map(|typed| without_keys(&typed))
    }

    fn ask_unseen(&mut self, question: &str) -> io::Result<Option<String>> {
        self.0.ask_unseen(question)
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::sync::Arc;

    use dardo_http::testing::{Answer, StubServer};
    use dardo_kernel::testing::MemoryVault;
    use dardo_protocol::brain::Platform;
    use tempfile::TempDir;

    use super::*;
    use crate::args::Args;
    use crate::runner::{System, Words, run};
    use crate::testing::{Room, Script, env};

    const SYSTEM: System = System {
        name: "dardo-test",
        platform: Platform::Linux,
        words: |_| Words::USUAL,
        open: |_| Err("nobody asked for a real screen".into()),
    };

    /// Where nobody was chosen yet, and no plan is.
    struct Computer {
        home: TempDir,
        vault: Arc<MemoryVault>,
    }

    impl Computer {
        fn new() -> Computer {
            Computer {
                home: tempfile::tempdir().unwrap(),
                vault: Arc::default(),
            }
        }

        /// The same, whose user has agreed to somebody. 0.5.7 wrote that down, and asked nobody
        /// who should think: it took the first that works.
        fn before_an_update(agreed: &str) -> Computer {
            let computer = Computer::new();
            let folder = computer.home.path().join(".dardo");
            fs::create_dir(&folder).unwrap();
            fs::write(folder.join("client-consent.json"), agreed).unwrap();
            computer
        }

        /// The program with these words, on a screen that is none.
        fn starts(&self, given: &[&str], user: &mut Script) -> Result<(), String> {
            self.runs(&[], &[&["--fake"], given].concat(), user)
        }

        /// The same with these variables, and on the screen that is there.
        fn runs(&self, more: &[(&str, &str)], given: &[&str], user: &mut Script) -> Result<(), String> {
            let script = self.home.path().join("script");
            fs::write(&script, "done \"The one before\"").unwrap();
            let vars = [
                ("DARDO_CLAUDE_BIN", "/nowhere"),
                ("DARDO_CODEX_BIN", "/nowhere"),
                ("DARDO_FAKE_SCRIPT_FILE", script.to_str().unwrap()),
            ];
            let env = env(self.home.path(), &[&vars, more].concat()).with_vault(self.vault.clone());
            let given = [&["--decider", "local"], given].concat();
            let args = Args::read(&given.iter().map(ToString::to_string).collect::<Vec<_>>())?;
            run(&SYSTEM, args, &env, user)
        }

        fn settings(&self) -> Option<String> {
            fs::read_to_string(self.home.path().join(".config/dardo/config.toml")).ok()
        }
    }

    /// Whether they read these, one after another.
    fn reads(user: &Script, lines: &[&str]) -> bool {
        let mut told = user.told.iter();
        lines.iter().all(|line| told.any(|words| words == line))
    }

    #[test]
    fn whoever_starts_it_for_the_first_time_names_a_server_of_theirs() {
        let done = || Answer::words("done \"All set\"");
        let server = StubServer::start([Answer::models(&["sees-4b"]), Answer::words("yellow"), done(), done()]);
        let computer = Computer::new();
        let address = server.url("/v1");
        let mut user = Script::new(["openai-compatible", &address, "k-typed", "", "try it"]);
        assert_eq!(computer.starts(&[], &mut user), Ok(()));
        let lines = [
            "From now on openai-compatible:sees-4b thinks for Dardo.",
            "A model of this size is for orders that you type, one step at a time, and not for the voice. Look yourself \
             whether it did what it says.",
            "To choose again, type dardo use here.",
            "All set",
        ];
        assert!(reads(&user, &lines), "{:#?}", user.told);
        assert_eq!(user.unseen.len(), 1, "the key: {:?}", user.unseen);
        assert_eq!(
            computer.vault.keys(),
            [("openai-compatible".to_owned(), format!("k-typed {address}"))].into()
        );

        // From then on nobody asks.
        let mut user = Script::new(["try it"]);
        assert_eq!(computer.starts(&[], &mut user), Ok(()));
        assert!(reads(&user, &["All set"]), "{:#?}", user.told);
        assert_eq!(user.asked.len(), 2, "{:?}", user.asked);
        let sent = server.requests();
        let keys: Vec<_> = sent.iter().map(|request| request.header("authorization")).collect();
        assert_eq!(keys, [Some("Bearer k-typed"); 4]);
    }

    #[test]
    fn whoever_wrote_another_address_into_the_file_is_asked_for_its_key() {
        let wants = Answer::status(401, r#"{"error": "a key is missing"}"#);
        let server = StubServer::start([wants, Answer::models(&["m"]), Answer::words("done \"All set\"")]);
        let address = server.url("/v1");
        let before = MemoryVault::with(&[("openai-compatible", "k-before https://a.example/v1")]);
        let computer = Computer {
            vault: Arc::new(before),
            ..Computer::new()
        };
        let their = computer.home.path().join(".config/dardo");
        fs::create_dir_all(&their).unwrap();
        let settings = format!("provider = \"openai-compatible:m\"\nbase_urls.openai-compatible = \"{address}\"\n");
        fs::write(their.join("config.toml"), settings).unwrap();
        let mut user = Script::new(["k-typed", "try it"]);
        assert_eq!(computer.starts(&[], &mut user), Ok(()));
        assert!(reads(&user, &["All set"]), "{:#?}", user.told);
        let sent = server.requests();
        let keys: Vec<_> = sent.iter().map(|request| request.header("authorization")).collect();
        assert_eq!(keys, [None, Some("Bearer k-typed"), Some("Bearer k-typed")]);
    }

    /// A script would wait for ever.
    #[test]
    fn whoever_has_a_task_for_it_or_no_terminal_is_not_asked() {
        for (given, mut user) in [
            (&["--text", "try it"][..], Script::new(["1"])),
            (&["--text", "try it"], Script::new([])),
            (&[], Script::new([])),
        ] {
            assert!(Computer::new().starts(given, &mut user).is_err());
            let asked = [&user.asked[..], &user.unseen].concat();
            assert!(asked.iter().all(|asks| asks == "\nWhat should Dardo do?"), "{asked:?}");
        }
    }

    #[test]
    fn an_update_asks_nobody_what_they_have_answered() {
        let sees = r#"{"models": [{"name": "qwen3-vl:4b", "capabilities": ["completion", "vision"]}]}"#;
        let ollama = StubServer::start([Answer::ok(sees)]);
        let on_ollama = ollama.url("/v1");
        let hands = r#""your mouse and keyboard"]}"#;
        for (variable, value, agreed_to, thinks) in [
            ("OPENAI_API_KEY", "k", "OpenAI", "openai:gpt-6-luna"),
            ("ANTHROPIC_API_KEY", "k", "Anthropic", "anthropic:claude-haiku-5-5"),
            ("GEMINI_API_KEY", "k", "Google", "gemini:gemini-helium"),
            ("DEEPSEEK_API_KEY", "k", "DeepSeek", "deepseek:deepseek-flash"),
            (
                "OPENROUTER_API_KEY",
                "k",
                "OpenRouter (Anthropic model)",
                "openrouter:anthropic/claude-haiku-5.5",
            ),
            // Nobody else hears of that.
            ("DARDO_OLLAMA_BASE_URL", &on_ollama, "", "ollama:qwen3-vl:4b"),
        ] {
            let whom = if agreed_to.is_empty() {
                String::new()
            } else {
                format!("{agreed_to:?},")
            };
            let computer = Computer::before_an_update(&format!(r#"{{"accepted":[{whom}{hands}"#));
            let mut user = Script::new(["try it"]);
            let came_to = computer.runs(&[(variable, value)], &[], &mut user).unwrap_err();
            assert_eq!(came_to, "nobody asked for a real screen", "{thinks}: {:?}", user.asked);
            assert!(
                user.asked.is_empty() && user.unseen.is_empty(),
                "{thinks}: {:?}",
                user.asked
            );
            let note = format!("note: you named no model, so this uses {thinks}, which works here");
            assert!(user.told[0].starts_with(&note), "{:?}", user.told);
            assert_eq!(computer.settings(), None);
        }
    }

    /// Something works on their computer, and nobody has told them who gets their screen.
    #[test]
    fn whoever_never_agreed_is_asked_who_should_think() {
        for agreed in [None, Some("{}"), Some("no longer what it was")] {
            let computer = agreed.map_or_else(Computer::new, Computer::before_an_update);
            let mut user = Script::new(["exit"]);
            assert_eq!(computer.runs(&[("OPENAI_API_KEY", "k")], &[], &mut user), Ok(()));
            assert!(
                user.asked[0].ends_with("such as ollama or openrouter:"),
                "{:?}",
                user.asked
            );
        }
    }

    /// Such as a plan that has ended.
    #[test]
    fn whoever_agreed_to_somebody_who_is_gone_is_asked_as_at_the_first_start() {
        let done = Answer::words("done \"All set\"");
        let server = StubServer::start([Answer::models(&["sees-4b"]), Answer::words("yellow"), done]);
        let computer = Computer::before_an_update(r#"{"accepted":["Anthropic","your mouse and keyboard"]}"#);
        let mut user = Script::new(["openai-compatible", &server.url("/v1"), "", "", "try it"]);
        assert_eq!(computer.starts(&[], &mut user), Ok(()));
        let lines = [
            "From now on openai-compatible:sees-4b thinks for Dardo.",
            "To choose again, type dardo use here.",
            "All set",
        ];
        assert!(reads(&user, &lines), "{:#?}", user.told);
        assert!(
            user.told[0].starts_with("note: nothing here can think for Dardo yet. "),
            "{:?}",
            user.told[0]
        );
    }

    /// It all begins anew once they have chosen.
    #[test]
    fn whoever_is_asked_who_thinks_reads_once_why_nobody_hears_them() {
        let server = StubServer::start([Answer::models(&["sees-4b"]), Answer::words("yellow")]);
        let computer = Computer::before_an_update(r#"{"accepted":["Anthropic","your mouse and keyboard"]}"#);
        let mut user = Script::new(["openai-compatible", &server.url("/v1"), "", ""]);
        let room = Room::default();
        room.inside().trouble = Some("I find no microphone.".into());
        user.room = Some(room);
        let came_to = computer.runs(&[], &["--yes"], &mut user);
        assert_eq!(came_to, Err("nobody asked for a real screen".into()));
        let told = |line: &str| user.told.iter().filter(|told| told.starts_with(line)).count();
        assert_eq!(told("I find no microphone."), 1, "{:#?}", user.told);
        assert_eq!(told("From now on openai-compatible:sees-4b"), 1, "{:#?}", user.told);
    }

    #[test]
    fn whoever_leaves_the_question_has_left() {
        let computer = Computer::new();
        let mut user = Script::new(["exit", "try it"]);
        assert_eq!(computer.starts(&[], &mut user), Ok(()));
        assert_eq!((user.asked.len(), computer.settings()), (1, None));
        assert_eq!(user.told.last().unwrap(), "Nothing has changed.");
    }

    #[test]
    fn another_one_can_think_between_two_tasks() {
        let words = Answer::words("done \"The one after\"");
        let server = StubServer::start([Answer::models(&["m"]), Answer::words("yellow"), words]);
        let address = server.url("/v1");
        let mut user = Script::new([
            "one",
            "dardo use",
            "exit",
            "two",
            " Dardo  key openai",
            "openai-compatible",
            &address,
            "",
            "",
            "three",
        ]);
        let computer = Computer::new();
        // Their choice counts before what the program was started with.
        assert_eq!(computer.starts(&["--provider", "fake:script"], &mut user), Ok(()));
        let lines = [
            "The one before",
            "Nothing has changed.",
            "The one before",
            "From now on openai-compatible:m thinks for Dardo.",
            "The one after",
        ];
        assert!(reads(&user, &lines), "{:#?}", user.told);
        let settings = computer.settings().unwrap();
        assert!(settings.contains("openai-compatible:m"), "{settings}");
    }

    #[test]
    fn a_task_about_dardo_is_no_command() {
        for (typed, is_one) in [
            ("dardo use", true),
            ("Dardo use openrouter", true),
            ("dardo key", true),
            // As a sentence tells them: "OpenAI has no model called x. To see which there are, type …".
            ("dardo models openai", true),
            ("dardo", false),
            ("use dardo", false),
            ("dardo users of this page", false),
            ("", false),
        ] {
            assert_eq!(is_asked_for(typed), is_one, "{typed}");
            for started in ["./dardo", r"/home/ada/free\ fall/dardo", r#""C:\Free Fall\dardo.exe""#] {
                assert_eq!(is_command(typed, started), is_one, "{typed}");
                let typed = typed.replacen("dardo", started, 1);
                assert_eq!(is_command(&typed, started), is_one, "{typed}");
            }
        }
    }
}
