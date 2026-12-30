//! What a program does with a text, by its name.

use super::marks::letters;

/// These run the text that they get.
const SHELLS: &[&str] = &[
    "sh", "bash", "zsh", "dash", "ksh", "mksh", "ash", "yash", "fish", "csh", "tcsh", "rbash",
];

/// These run a program in another language, and here is the switch that has it in the line.
const INTERPRETERS: &[(&str, &[&str])] = &[
    ("python", &["-c"]),
    ("pypy", &["-c"]),
    ("perl", &["-e", "-E"]),
    ("ruby", &["-e"]),
    ("node", &["-e", "-p", "-pe", "--eval", "--print"]),
    ("nodejs", &["-e", "-p", "-pe", "--eval", "--print"]),
    ("bun", &["-e", "-p", "--eval", "--print"]),
    ("deno", &["eval"]),
    ("php", &["-r"]),
    ("lua", &["-e"]),
    ("osascript", &["-e"]),
    ("tclsh", &[]),
    ("expect", &["-c"]),
    ("rscript", &["-e"]),
    ("julia", &["-e", "-E"]),
    ("elixir", &["-e"]),
    ("groovy", &["-e"]),
    ("swift", &["-e"]),
    ("pwsh", &["-c", "-Command"]),
    ("powershell", &["-c", "-Command"]),
];

/// These run the program that is named behind them.
const WRAPPERS: &[&str] = &[
    "adb",
    "arch",
    "builtin",
    "busybox",
    "caffeinate",
    "chroot",
    "chrt",
    "command",
    "doas",
    "docker",
    "env",
    "exec",
    "flock",
    "ionice",
    "kubectl",
    "launchctl",
    "nerdctl",
    "nice",
    "nocorrect",
    "noglob",
    "nohup",
    "oc",
    "parallel",
    "podman",
    "script",
    "setsid",
    "stdbuf",
    "su",
    "sudo",
    "time",
    "timeout",
    "toybox",
    "unbuffer",
    "watch",
    "wsl",
    "xargs",
    "xcrun",
];

/// These write what comes from another computer.
const FETCH: &[&str] = &[
    "aria2c", "axel", "curl", "dig", "drill", "elinks", "fetch", "finger", "ftp", "host", "http", "https", "lftp",
    "links", "lynx", "nc", "ncat", "netcat", "nslookup", "rsh", "rsync", "scp", "sftp", "socat", "ssh", "telnet",
    "w3m", "wget", "whois", "xh",
];

/// Nobody can read what these are given, only what they make of it.
const DECODE: &[&str] = &[
    "7z",
    "7za",
    "ascii85",
    "base32",
    "base64",
    "basenc",
    "brotli",
    "bsdtar",
    "bunzip2",
    "bzcat",
    "cpio",
    "exiftool",
    "gpg",
    "gunzip",
    "gzcat",
    "gzip",
    "hexdump",
    "iconv",
    "lz4",
    "od",
    "openssl",
    "strings",
    "tar",
    "uncompress",
    "unrar",
    "unxz",
    "unzip",
    "uudecode",
    "xattr",
    "xxd",
    "xz",
    "xzcat",
    "zcat",
    "zstd",
    "zstdcat",
];

/// The clipboard: a page may have put something into it.
const PASTE: &[&str] = &["pbpaste", "wl-paste", "xclip", "xsel"];

/// These write nothing.
const SILENT: &[&str] = &[
    ":", "[", "alias", "cd", "chmod", "chown", "cp", "declare", "exit", "export", "false", "kill", "ln", "local",
    "mkdir", "mv", "popd", "pushd", "readonly", "return", "rm", "set", "setopt", "shopt", "sleep", "test", "touch",
    "trap", "true", "typeset", "umask", "unalias", "unset", "wait",
];

/// The same programs under the names that Homebrew gives them.
const OF_GNU: &[&str] = &[
    "gawk", "gbase64", "gcat", "gcut", "gecho", "genv", "ghead", "gnohup", "gprintf", "gsed", "gtac", "gtail",
    "gtimeout", "gtr", "gxargs",
];

/// The name of a program without its folder and its version: "python" of `/usr/bin/python3.12`.
pub(super) fn name(word: &str) -> String {
    let word = letters(word).to_lowercase();
    let last = word.rsplit(['/', '\\']).next().unwrap_or_default();
    let last = last.strip_suffix(".exe").unwrap_or(last);
    if OF_GNU.contains(&last) {
        return last[1..].into();
    }
    let bare = last.trim_end_matches(|c: char| c.is_ascii_digit() || c == '.');
    let has_versions = |bare: &str| INTERPRETERS.iter().any(|(name, _)| *name == bare);
    if has_versions(bare) { bare.into() } else { last.into() }
}

pub(super) fn is_shell(name: &str) -> bool {
    SHELLS.contains(&name)
}

pub(super) fn code_switches(name: &str) -> Option<&'static [&'static str]> {
    let found = INTERPRETERS.iter().find(|(program, _)| *program == name)?;
    Some(found.1)
}

/// It runs a text, or a file that it is given.
pub(super) fn runs_a_text(name: &str) -> bool {
    is_shell(name) || code_switches(name).is_some() || matches!(name, "eval" | "source" | ".")
}

pub(super) fn is_wrapper(name: &str) -> bool {
    WRAPPERS.contains(&name)
}

pub(super) fn fetches(name: &str) -> bool {
    FETCH.contains(&name)
}

pub(super) fn decodes(name: &str) -> bool {
    DECODE.contains(&name)
}

pub(super) fn pastes(name: &str) -> bool {
    PASTE.contains(&name)
}

pub(super) fn is_silent(name: &str) -> bool {
    SILENT.contains(&name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_program_is_known_wherever_it_lies() {
        for (word, known) in [
            ("/usr/bin/python3.12", "python"),
            ("Python3", "python"),
            ("/bin/SH", "sh"),
            ("gbase64", "base64"),
            ("base64", "base64"),
            ("xxd", "xxd"),
            ("bash.exe", "bash"),
            (r"C:\Windows\curl.exe", "curl"),
            ("git", "git"),
            ("bzip2", "bzip2"),
        ] {
            assert_eq!(name(word), known, "{word}");
        }
    }
}
