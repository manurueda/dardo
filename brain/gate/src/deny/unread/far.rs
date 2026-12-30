//! Code of another computer that runs though no shell reads it: a program gets its address, it is in a repository that
//! somebody has cloned, or in a file that something else starts, now or later.

use std::ops::Range;

use super::run::{Field, Shell};
use super::says::{files, given, host};

/// Each with the words behind which it runs the first thing that is named, and those behind which it builds or installs
/// each of them.
const BY_ADDRESS: &[(&str, &[&str], &[&str])] = &[
    ("brew", &[], &["install"]),
    ("bun", &["x"], &["add", "install"]),
    ("bunx", &[""], &[]),
    ("cargo", &[], &["install"]),
    ("deno", &["run", "serve", "test"], &["install"]),
    ("npm", &["exec", "x"], &["add", "i", "install"]),
    ("npx", &[""], &[]),
    ("pip", &[], &["install"]),
    ("pip3", &[], &["install"]),
    ("pipx", &["run"], &["install"]),
    ("pnpm", &["dlx"], &["add", "i", "install"]),
    ("python", &[], &["-m pip install"]),
    ("uv", &["run", "tool run"], &["add", "pip install", "tool install"]),
    ("uvx", &[""], &[]),
    ("yarn", &["dlx"], &["add"]),
];
/// Behind these is what they run as well.
const ALSO: [&str; 5] = ["--from", "--git", "--package", "--with", "-p"];
/// Behind these is only where the packages are that they name.
const SHOPS: [&str; 6] = [
    "--extra-index-url",
    "--find-links",
    "--index-url",
    "--registry",
    "-f",
    "-i",
];

/// Files and folders of what starts by itself: with the next terminal, or once somebody signs in.
const BY_ITSELF: [&str; 12] = [
    ".bash_login",
    ".bash_profile",
    ".bashrc",
    ".profile",
    ".zlogin",
    ".zprofile",
    ".zshenv",
    ".zshrc",
    "LaunchAgents",
    "LaunchDaemons",
    "config.fish",
    "cron.d",
];

/// Whoever opens such a file runs it.
const RUNS_ONCE_OPEN: [&str; 8] = [
    ".app",
    ".command",
    ".jar",
    ".mpkg",
    ".pkg",
    ".terminal",
    ".tool",
    ".workflow",
];

/// These are in the folder of a repository, and did not come with it.
const MADE_HERE: [&str; 3] = ["/activate", "node_modules/", "venv/"];

impl Shell {
    pub(super) fn starts_from_afar(&mut self, name: &str, args: &[Field], part: Range<usize>) {
        match name {
            "gh" | "git" => self.clones(name, args),
            "cd" | "popd" | "pushd" => {
                let folder = files(args).next().unwrap_or("~");
                self.left.inside = self.of_a_clone(folder);
            }
            _ => {}
        }
        let file = match name {
            "gmake" | "just" | "make" => given(args, &["--file", "--justfile", "--makefile"], 'f'),
            "installer" => given(args, &["-pkg"], '\0'),
            "nvim" | "vi" | "vim" => given(args, &[], 'S').or_else(|| given(args, &[], 's')),
            "open" | "xdg-open" => files(args).find(|file| RUNS_ONCE_OPEN.iter().any(|ending| file.ends_with(ending))),
            _ => None,
        };
        let text = match (host_of(name, args), file) {
            (Some(host), _) => Some(self.from(&host)),
            (None, Some(file)) => Some(self.reads(file, None)),
            (None, None) if matches!(name, "gmake" | "just" | "make" | "rake") => {
                self.of_a_clone(given(args, &["--directory"], 'C').unwrap_or("."))
            }
            (None, None) => None,
        };
        if let Some(text) = text.filter(|text| self.place_of(text).is_some()) {
            self.runs(&text, None, part);
        }
    }

    /// `git clone https://…/a.git b`: all that is in this folder is from there.
    fn clones(&mut self, name: &str, args: &[Field]) {
        let words = args.iter().map(|arg| &*arg.text);
        let mut words = words.skip_while(|word| *word != "clone").skip(1);
        let is_far =
            |word: &str| address(word).is_some() || word.split_once('@').is_some_and(|(_, at)| at.contains(':'));
        let Some(repository) = words.find(|word| !word.starts_with('-') && (name == "gh" || is_far(word))) else {
            return;
        };
        let named = repository
            .trim_end_matches('/')
            .rsplit(['/', ':'])
            .next()
            .unwrap_or_default();
        let folder = words.next().filter(|word| !word.starts_with('-')).unwrap_or(named);
        let folder = folder.trim_end_matches('/').rsplit('/').next().unwrap_or_default();
        let folder = folder.trim_end_matches(".git").to_owned();
        let place = if is_far(repository) {
            host(repository)
        } else {
            "github.com"
        };
        let text = self.from(place);
        self.left.clones.push((folder, text));
    }

    /// The text of a file, or of a folder, that came with a repository. `None`: it did not.
    pub(super) fn of_a_clone(&self, path: &str) -> Option<String> {
        if MADE_HERE.iter().any(|made| path.contains(made)) {
            return None;
        }
        let is_in = |(folder, _): &&(String, String)| path.split('/').any(|part| part == folder);
        let named = self.left.clones.iter().rfind(is_in).map(|(_, text)| text.clone());
        let is_beside = !path.starts_with(['/', '~', '-']) && !path.starts_with("..");
        named.or_else(|| self.left.inside.clone().filter(|_| is_beside))
    }
}

/// Whoever writes there writes what runs later.
pub(super) fn begins_by_itself(file: &str) -> bool {
    file.split('/').any(|part| BY_ITSELF.contains(&part))
}

/// The computer that has what this program runs, builds or installs: `npx https://…`, `pip install git+https://…`. An
/// address behind that is for whatever runs: `npx lighthouse https://…`.
fn host_of(name: &str, args: &[Field]) -> Option<String> {
    let words: Vec<&str> = args.iter().map(|arg| &*arg.text).collect();
    let (_, runs, installs) = BY_ADDRESS.iter().find(|(program, ..)| *program == name)?;
    let one = runs.iter().find_map(|does| behind(&words, does));
    let mut before = "";
    for word in one.or_else(|| installs.iter().find_map(|does| behind(&words, does)))? {
        let (switch, value) = word.split_once('=').unwrap_or((word, word));
        let is_named = match word.starts_with('-') {
            true => ALSO.contains(&switch),
            false => !SHOPS.contains(&before),
        };
        if let Some(host) = address(value).filter(|_| is_named) {
            return Some(host);
        }
        if one.is_some() && !word.starts_with('-') && !ALSO.contains(&before) {
            return None;
        }
        before = word;
    }
    None
}

fn behind<'w, 'a>(words: &'w [&'a str], does: &str) -> Option<&'w [&'a str]> {
    let does: Vec<&str> = does.split_whitespace().collect();
    let (first, rest) = words.split_at_checked(does.len())?;
    (first == does).then_some(rest)
}

/// Of something on another computer. No file of this one, and no name of a package.
fn address(word: &str) -> Option<String> {
    const SITES: [(&str, &str); 4] = [
        ("bitbucket:", "bitbucket.org"),
        ("gist:", "gist.github.com"),
        ("github:", "github.com"),
        ("gitlab:", "gitlab.com"),
    ];
    let site = SITES.iter().find(|(short, _)| word.starts_with(short));
    let is_far = word.contains("://") && !word.contains("file://") || word.starts_with("git@");
    site.map(|(_, host)| *host)
        .or(is_far.then(|| host(word)))
        .map(str::to_owned)
}
