//! What people call a command, by its words, and whether it ends by itself.
//! Of its words only the name and the one after it are ever shown: the others
//! can hold a key or an address.

/// What a program does once it runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// Its work, and then it ends.
    Ends,
    /// It goes on until somebody stops it, as a server.
    Serves,
    /// It waits for the user: a shell, an editor, an agent. When its work is
    /// over it is still there.
    Talks,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Called {
    /// "cargo test", "npm run build", "train.py".
    pub name: String,
    pub kind: Kind,
}

const SHELLS: &[&str] = &["sh", "bash", "zsh", "fish", "dash", "ksh", "tcsh", "nu"];

/// They run a file that says more than their own name.
const RUN_A_FILE: &[&str] = &[
    "python",
    "node",
    "ruby",
    "perl",
    "php",
    "bun",
    "deno",
    "java",
    "osascript",
];

/// What comes after them is the program.
const BEFORE_ANOTHER: &[&str] = &[
    "sudo",
    "doas",
    "time",
    "gtime",
    "caffeinate",
    "env",
    "nohup",
    "nice",
    "stdbuf",
    "timeout",
    "gtimeout",
    "arch",
    "xcrun",
    "npx",
];

/// The word after the next one is what they run: "npm run build".
const RUN_A_SCRIPT: &[&str] = &[
    "npm", "pnpm", "yarn", "bun", "deno", "turbo", "nx", "just", "task", "mise",
];

const AGENTS: &[(&str, &str)] = &[
    ("claude", "Claude"),
    ("codex", "Codex"),
    ("gemini", "Gemini"),
    ("opencode", "OpenCode"),
    ("aider", "Aider"),
    ("amp", "Amp"),
    ("crush", "Crush"),
    ("copilot", "Copilot"),
    ("cursor-agent", "Cursor"),
];

const TESTS: &[&str] = &[
    "test", "tests", "pytest", "nextest", "vitest", "jest", "mocha", "rspec", "phpunit", "ctest", "xctest",
];
const FETCHES: &[&str] = &["aria2c", "axel", "curl", "wget", "youtube-dl", "yt-dlp"];

/// Editors, pages of text, a talk with another computer or with a database.
const TALKS: &[&str] = &[
    "vim",
    "vi",
    "nvim",
    "nano",
    "pico",
    "emacs",
    "hx",
    "micro",
    "less",
    "more",
    "most",
    "man",
    "top",
    "htop",
    "btop",
    "ssh",
    "mosh",
    "mosh-client",
    "telnet",
    "ftp",
    "sftp",
    "psql",
    "mysql",
    "sqlite3",
    "redis-cli",
    "mongosh",
    "irb",
    "ghci",
    "lldb",
    "gdb",
    "lldb-rpc-server",
    "tmux",
    "screen",
    "zellij",
    "fzf",
    "gum",
    "ranger",
    "yazi",
    "lf",
    "mc",
    "lazygit",
    "lazydocker",
    "tig",
    "k9s",
    "login",
];

const SERVES: &[&str] = &[
    "vite",
    "nodemon",
    "live-server",
    "http-server",
    "browser-sync",
    "ngrok",
    "cloudflared",
    "caddy",
    "nginx",
    "httpd",
    "redis-server",
    "postgres",
    "mongod",
    "mysqld",
    "uvicorn",
    "gunicorn",
    "watchexec",
    "fswatch",
    "entr",
    "bacon",
    "watch",
    "caffeinate",
    "yes",
    "expo",
    "storybook",
    "next-server",
    "http.server",
    "serve",
];

/// "cargo watch", "mkdocs serve", "npm run dev:web". `start` only of a script:
/// "docker start" ends.
const GOES_ON: &[&str] = &[
    "dev",
    "develop",
    "serve",
    "server",
    "watch",
    "preview",
    "storybook",
    "runserver",
    "port-forward",
];

/// `words`: as they stand in the table of what runs. `None`: there are none.
pub fn called(words: &[String]) -> Option<Called> {
    let words = plain(words);
    let mut at = 0;
    loop {
        let program = tool(words.get(at)?);
        at += 1;
        let rest = &words[at..];
        // "nice -n 19 cargo test", "env LANG=C make", and `bun run dev` runs no file.
        let is_next = |word: &&str| !word.contains('=') && !word.starts_with(|c: char| c == '-' || c.is_ascii_digit());
        let is_script = RUN_A_SCRIPT.contains(&program) && rest.first().is_some_and(|first| is_plain(first));
        if BEFORE_ANOTHER.contains(&program) {
            match rest.iter().position(is_next) {
                Some(next) => at += next,
                None => return Some(Called::new(program, kind(program, rest))),
            }
        } else if !is_script && (SHELLS.contains(&program) || is_one_of(RUN_A_FILE, program)) {
            match file_after(program, rest) {
                File::At(next) => {
                    let file = &words[at + next..];
                    let name = tool(file[0]);
                    return Some(match has_words(name) {
                        true => Called::new(&with_words(name, &file[1..]), kind(name, &file[1..])),
                        false => Called::new(name, kind(name, &file[1..])),
                    });
                }
                File::Code => return Some(Called::new(program, Kind::Ends)),
                File::None => return Some(Called::new(program, Kind::Talks)),
            }
        } else {
            return Some(Called::new(&with_words(program, rest), kind(program, rest)));
        }
    }
}

/// What somebody calls the agent that this is, when it is one.
pub fn agent(words: &[String]) -> Option<&'static str> {
    let called = called(words)?;
    let first = called.name.split(' ').next()?;
    AGENTS
        .iter()
        .find(|(program, _)| *program == first)
        .map(|(_, name)| *name)
}

/// Whether that command brings something here, by its name as [`called`] gives it.
pub fn fetches(name: &str) -> bool {
    let mut words = name.split([' ', '(', ')']);
    let (program, does) = (words.next().unwrap_or_default(), words.next().unwrap_or_default());
    FETCHES.contains(&program) || matches!(does, "clone" | "download" | "fetch" | "pull")
}

/// What everybody calls by one word, so nobody needs its name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Known {
    Tests,
    Agent(&'static str),
}

/// By the name that the user reads: "cargo test (parser)", "Fix the tests (Claude)".
pub fn known(name: &str) -> Option<Known> {
    let does = name.split(" (").next().unwrap_or(name);
    let is_it = |agent: &str| name == agent || name.ends_with(&format!("({agent})"));
    if let Some((_, agent)) = AGENTS.iter().find(|(_, agent)| is_it(agent)) {
        return Some(Known::Agent(agent));
    }
    let mut words = does.split(|c: char| !c.is_alphanumeric());
    words.any(|word| TESTS.contains(&word)).then_some(Known::Tests)
}

/// What a group of programs does, by the words of each. The first is what the
/// user began.
pub fn kind_of(group: &[Vec<String>]) -> Kind {
    let kinds: Vec<Kind> = group
        .iter()
        .filter_map(|words| called(words))
        .map(|one| one.kind)
        .collect();
    // `git log` opens a pager and `git commit` an editor. A shell in a group
    // only runs what stands in a file or comes through a pipe.
    let is_talk = |words: &Vec<String>| {
        let program = called(words).map(|one| one.name);
        program.is_some_and(|name| TALKS.contains(&name.split(' ').next().unwrap_or_default()))
    };
    match kinds.first() {
        None => Kind::Ends,
        Some(Kind::Talks) => Kind::Talks,
        _ if group.iter().any(is_talk) => Kind::Talks,
        _ if kinds.contains(&Kind::Serves) => Kind::Serves,
        Some(first) => *first,
    }
}

impl Called {
    fn new(name: &str, kind: Kind) -> Called {
        Called {
            name: name.to_owned(),
            kind,
        }
    }
}

/// `npm` calls itself "npm run dev", in one word.
fn plain(words: &[String]) -> Vec<&str> {
    let (first, rest) = words
        .split_first()
        .map_or(("", &[][..]), |(first, rest)| (first.as_str(), rest));
    let first: Vec<&str> = match first.starts_with('/') {
        true => vec![first],
        false => first.split_whitespace().collect(),
    };
    let rest = rest.iter().map(String::as_str).filter(|word| !word.is_empty());
    first.into_iter().chain(rest).collect()
}

/// "/opt/homebrew/bin/Python" is "python", and "-zsh" a shell that somebody
/// signed in to. The ending says nothing of a tool: "npm-cli.js".
fn tool(path: &str) -> &str {
    match path.rsplit('/').next().unwrap_or(path).trim_start_matches('-') {
        "Python" => "python",
        "npm-cli.js" => "npm",
        "npx-cli.js" => "npx",
        "yarn.js" => "yarn",
        name => name,
    }
}

/// Also "python3.13" and "node22".
fn is_one_of(all: &[&str], program: &str) -> bool {
    let bare = program.trim_end_matches(|c: char| c.is_ascii_digit() || c == '.');
    all.contains(&bare)
}

enum File {
    /// So many words further on.
    At(usize),
    /// What it runs stands in its words, and nobody has to see that.
    Code,
    /// It asks the user what to do.
    None,
}

fn file_after(program: &str, rest: &[&str]) -> File {
    // `bash -e` only stops at what goes wrong, and `perl -pe` has code after it.
    let ends_so: &[char] = if SHELLS.contains(&program) { &['c'] } else { &['c', 'e'] };
    let is_code = |flag: &str| flag == "--eval" || !flag.starts_with("--") && flag.ends_with(ends_so);
    for (at, word) in rest.iter().enumerate() {
        match *word {
            // `python -m pytest`.
            "-m" if program.starts_with("python") && at + 1 < rest.len() => return File::At(at + 1),
            flag if flag.starts_with('-') && is_code(flag) => return File::Code,
            flag if flag.starts_with('-') => {}
            _ => return File::At(at),
        }
    }
    File::None
}

/// No flag, no path, no `NAME=value`, nothing that could be a key.
fn is_plain(word: &str) -> bool {
    let is_letter = |b: u8| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b':');
    word.len() <= 24 && word.bytes().all(is_letter) && word.starts_with(|c: char| c.is_ascii_alphanumeric())
}

/// A tool does what its first word says, and a file is all that it is.
fn has_words(name: &str) -> bool {
    !name.contains('.')
}

fn with_words(program: &str, rest: &[&str]) -> String {
    let mut words = vec![program];
    // `cargo +nightly test`.
    let mut rest = rest
        .iter()
        .skip_while(|word| word.starts_with('+'))
        .take_while(|word| is_plain(word));
    let first = rest.next();
    words.extend(first);
    if RUN_A_SCRIPT.contains(&program) && first.is_some_and(|first| matches!(*first, "run" | "task" | "exec" | "x")) {
        words.extend(rest.next());
    }
    words.join(" ")
}

fn kind(program: &str, rest: &[&str]) -> Kind {
    let has = |flags: &[&str]| rest.iter().any(|word| flags.contains(word));
    let plain = rest
        .iter()
        .copied()
        .skip_while(|word| word.starts_with('+'))
        .take_while(|word| is_plain(word));
    let words: Vec<&str> = plain.take(2).collect();
    let first = words.first().copied().unwrap_or_default();
    if AGENTS.iter().any(|(agent, _)| *agent == program) {
        // `claude -p` and `codex exec` answer once.
        let is_once = has(&["-p", "--print", "--prompt"]) || matches!(first, "exec" | "review");
        return if is_once { Kind::Ends } else { Kind::Talks };
    }
    if TALKS.contains(&program) {
        return Kind::Talks;
    }
    let script = RUN_A_SCRIPT.contains(&program).then(|| match first {
        "run" | "task" => words.get(1).copied().unwrap_or_default(),
        script => script,
    });
    // "dev:web" and "build:watch", but no "build-server".
    let goes_on = |word: &str| {
        let mut parts = word.split([':', '-', '_']);
        let (first, last) = (parts.next().unwrap_or_default(), parts.next_back());
        GOES_ON.contains(&first) || first == "start" || matches!(last, Some("dev" | "watch" | "serve"))
    };
    let is_long = match program {
        "tail" | "journalctl" if has(&["-f", "-F"]) => true,
        "docker" | "kubectl" if words.contains(&"logs") && has(&["-f"]) => true,
        "docker" | "docker-compose" | "podman" => words.contains(&"up") && !has(&["-d", "--detach"]),
        "tsc" | "sass" | "esbuild" | "tailwindcss" | "jest" if has(&["-w"]) => true,
        "ping" => !rest.iter().any(|word| word.starts_with("-c")),
        "next" | "ng" | "astro" | "nuxt" | "react-scripts" if first == "start" => true,
        "rails" | "hugo" if matches!(first, "s" | "server") => true,
        "vite" | "expo" | "storybook" if matches!(first, "build" | "export") => false,
        _ => SERVES.contains(&program) || goes_on_by_name(program),
    };
    let is_long = is_long
        || script.is_some_and(goes_on)
        || script.is_none() && GOES_ON.contains(&first)
        || has(&["--watch", "--watchAll", "--serve", "--follow", "runserver"]);
    if is_long { Kind::Serves } else { Kind::Ends }
}

/// A file that is called "server.js" or "watch-styles.sh".
fn goes_on_by_name(program: &str) -> bool {
    let mut parts = program.split(['.', '-', '_']);
    program.contains('.') && parts.any(|part| matches!(part, "server" | "serve" | "watch" | "daemon"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(line: &str) -> Vec<String> {
        line.split(' ').map(String::from).collect()
    }

    #[test]
    fn what_everybody_calls_by_one_word_needs_no_name() {
        let claude = Some(Known::Agent("Claude"));
        for (name, is) in [
            ("Claude", claude),
            ("Fix the tests (Claude)", claude),
            ("website (Codex)", Some(Known::Agent("Codex"))),
            ("cargo test (parser)", Some(Known::Tests)),
            ("npm run test:unit (website)", Some(Known::Tests)),
            ("pytest", Some(Known::Tests)),
            ("run-tests.sh (website)", Some(Known::Tests)),
            // The folder says nothing of it, nor does a word that only holds those letters.
            ("cargo build (tests)", None),
            ("latest.py", None),
            ("Ask Claude", None),
        ] {
            assert_eq!(known(name), is, "{name}");
        }
    }

    fn told(line: &str) -> (String, Kind) {
        let called = called(&words(line)).unwrap_or_else(|| panic!("{line} is one"));
        (called.name, called.kind)
    }

    #[test]
    fn a_command_goes_by_its_name_and_its_first_word() {
        for (line, name) in [
            ("cargo test --workspace", "cargo test"),
            ("/opt/homebrew/bin/cargo +nightly build --release", "cargo build"),
            ("make", "make"),
            ("ffmpeg -i film.mov film.mp4", "ffmpeg"),
            ("npm run build", "npm run build"),
            ("node /usr/local/bin/npm run build:web", "npm run build:web"),
            ("node /usr/local/lib/npm-cli.js install", "npm install"),
            ("/x/Python.app/Contents/MacOS/Python train.py --lr 0.1", "train.py"),
            ("python3.13 -m pytest tests/one.py", "pytest"),
            ("bash ./build.sh production", "build.sh"),
            ("/bin/bash -p /x/brew install ffmpeg", "brew install"),
            ("bash -lc make", "bash"),
            ("caffeinate -i make all", "make all"),
            ("nice -n 19 cargo test", "cargo test"),
            ("env RUST_LOG=debug cargo run", "cargo run"),
            ("sudo /usr/bin/make install", "make install"),
            ("timeout 10m make", "make"),
            ("bun run build", "bun run build"),
            ("perl -pe s/a/b/ notes.txt", "perl"),
            ("xcodebuild -scheme Dardo archive", "xcodebuild"),
        ] {
            assert_eq!(told(line), (name.into(), Kind::Ends), "{line}");
        }
    }

    /// What comes after can be a key, an address or a path of theirs.
    #[test]
    fn nothing_else_of_its_words_is_shown() {
        for (line, name) in [
            ("curl https://example.org/key=1234", "curl"),
            ("curl -H Authorization:1234 https://example.org", "curl"),
            ("mysqldump --password=1234 shop", "mysqldump"),
            ("cp /private/one.txt /private/two.txt", "cp"),
            ("deploy 0123456789012345678901234567890123456789", "deploy"),
            ("python send.py ada@example.org", "send.py"),
        ] {
            assert_eq!(told(line).0, name, "{line}");
        }
    }

    #[test]
    fn a_server_does_not_end_by_itself() {
        for line in [
            "npm run dev",
            "npm start",
            "pnpm dev:web",
            "yarn watch-css",
            "npm run build:watch",
            "bun run dev",
            "docker logs -f shop",
            "vite",
            "next dev",
            "next-server (v15.1.0)",
            "node server.js",
            "python3 -m http.server 8000",
            "python manage.py runserver",
            "cargo watch -x test",
            "docker compose up",
            "tail -f /x/server.log",
            "tsc -w",
            "jest --watch",
            "mkdocs serve",
            "ping example.org",
            "caffeinate -d",
        ] {
            assert_eq!(told(line).1, Kind::Serves, "{line}");
        }
        for line in [
            "npm run build",
            "npm run build-server",
            "npm test",
            "docker build -f Dockerfile .",
            "vite build",
            "next build",
            "docker compose up -d",
            "docker start shop",
            "ping -c3 example.org",
            "tail -n20 /x/server.log",
            "tsc",
            "python observer.py",
        ] {
            assert_eq!(told(line).1, Kind::Ends, "{line}");
        }
    }

    #[test]
    fn who_waits_for_the_user_is_not_at_work() {
        for line in [
            "-zsh",
            "/bin/zsh -l",
            "bash",
            "python3",
            "node",
            "vim /x/notes.md",
            "less",
            "ssh ada@example.org",
            "claude --resume 1234",
            "node /x/bin/codex",
            "tmux attach",
        ] {
            assert_eq!(told(line).1, Kind::Talks, "{line}");
        }
        for line in ["claude -p hello", "codex exec hello", "gemini --prompt hello"] {
            assert_eq!(told(line).1, Kind::Ends, "{line}");
        }
    }

    #[test]
    fn a_line_does_what_its_programs_do() {
        let of = |lines: &[&str]| kind_of(&lines.iter().map(|line| words(line)).collect::<Vec<_>>());
        assert_eq!(of(&["git push"]), Kind::Ends);
        assert_eq!(of(&["git log", "less"]), Kind::Talks);
        assert_eq!(of(&["git commit", "vim /x/COMMIT_EDITMSG"]), Kind::Talks);
        // What `npm test` runs can be a server.
        assert_eq!(of(&["npm run all", "sh -c x", "node /x/bin/vite"]), Kind::Serves);
        // A script comes through a pipe.
        assert_eq!(of(&["curl -fsSL https://example.org", "sh"]), Kind::Ends);
        assert_eq!(of(&["-zsh"]), Kind::Talks);
        assert_eq!(of(&[]), Kind::Ends);
    }

    #[test]
    fn an_agent_has_a_name_that_people_know() {
        for (line, name) in [
            ("claude", Some("Claude")),
            ("node /x/bin/codex --full-auto", Some("Codex")),
            ("cargo test", None),
            ("claude-monitor", None),
        ] {
            assert_eq!(agent(&words(line)), name, "{line}");
        }
    }

    #[test]
    fn a_program_can_call_itself_what_it_does() {
        let title = [String::from("npm run dev"), String::new(), String::new()];
        assert_eq!(called(&title).unwrap(), Called::new("npm run dev", Kind::Serves));
        assert_eq!(called(&[]), None);
        assert_eq!(called(&[String::new()]), None);
    }

    #[test]
    fn some_commands_are_downloads() {
        for (name, is_one) in [
            ("curl", true),
            ("curl (dardo)", true),
            ("ollama pull (models)", true),
            ("git clone", true),
            ("hf download", true),
            ("cargo test (dardo)", false),
            ("git push (dardo)", false),
            ("Fix the download (Claude)", false),
            ("", false),
        ] {
            assert_eq!(fetches(name), is_one, "{name}");
        }
    }
}
