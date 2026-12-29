//! What a program in another language runs that nobody reads in it: texts in codes, in pieces, or from somewhere else.

use std::sync::LazyLock;

use regex::Regex;

use super::codes::{from_base64, from_hex, unescaped};
use super::says::host;

/// In a longer one the words for two things that have nothing to do with each other may well stand.
const SHORT: usize = 1_000;

pub(super) enum Looks {
    Plain,
    /// What comes out, and whether a shell gets that and not the program itself.
    Codes {
        inside: String,
        is_for_a_shell: bool,
    },
    /// From this place.
    From(String),
    /// Nobody knows what comes out, and here is what can be read of it.
    Unseen(Vec<String>),
}

/// It runs a text of its own language.
static RUNS_CODE: LazyLock<Regex> = LazyLock::new(|| {
    compile(
        r#"(?:^|[^\w.$@]|\b(?:builtins|window|globalThis|global|self)\.)(?:
            (?:exec|eval|(?-i:Function))\s*\(
            | eval\s+(?:["'`$@%(\[]|\w+\s*\(|\w+(?:\.|::)\w)
            | run\ script\b | iex\b | invoke-expression\b
        )
        | scriptblock\]::create | \bthen\(\s*eval\b"#,
    )
});

/// It hands a text to a shell, or starts a program.
static STARTS: LazyLock<Regex> = LazyLock::new(|| {
    compile(
        r#"\b(?:os\.(?:system|popen|exec\w*|spawn\w*) | subprocess | popen\w* | pty\.spawn | child_process
            | execSync | execFile\w* | spawn(?:Sync)? | shell_exec | passthru | proc_open | get(?:status)?output
            | check_(?:output|call) | open3 | do\ shell\ script)\b
        | \)\.(?:system|popen)\s*\( | (?:^|[^\w.]|\bKernel\.)(?:system|exec|qx)\s*[("'$`{] | %x\s*[("'{\[]"#,
    )
});

/// It makes a text out of codes.
static DECODES: LazyLock<Regex> = LazyLock::new(|| {
    compile(
        r#"b(?:16|32|64|85)decode | a85decode | decode(?:bytes|string)\b | fromhex | unhexlify | a2b_\w+ | decompress
        | \binflate | gzinflate | gzuncompress | marshal\b | \batob\b | Buffer\.from\s*\([^)]*(?:base64|hex)
        | decode_?(?:base)?64 | base64_decode | hex2bin | convert_uudecode | frombase64string"#,
    )
});

/// It puts a text together letter by letter.
static PUTS_TOGETHER: LazyLock<Regex> = LazyLock::new(|| {
    compile(
        r#"\brot_?-?13 | from(?:CharCode|CodePoint) | \bchr\b | \bpack\b | \bunescape\s*\( | decodeURIComponent\s*\(
        | \[::-1\] | ["']\s*\.reverse\b | split\(["']{2}\)\.reverse | \breverse\s*\(?\s*["'] | \[char\]
        | (?:ASCII\ character|character\ id|string\ id)\b"#,
    )
});

/// What it gets comes from another computer.
static FETCHES: LazyLock<Regex> = LazyLock::new(|| {
    compile(
        r#"urlopen | urlretrieve | \brequests\.(?:get|post|request) | \bhttpx\. | HTTPS?Connection | \bfetch\s*\(
        | \bhttps?\.(?:get|request)\s*\( | \baxios\b | XMLHttpRequest | Net::HTTP | URI\.(?:open|parse) | LWP:: | HTTP::Tiny
        | file_get_contents\(\s*["']https?: | curl_exec | fsockopen | IO::Socket | TCPSocket | \bsocket\.
        | \bi(?:rm|wr)\b | invoke-(?:webrequest|restmethod) | download(?:string|file)"#,
    )
});

/// What it gives a shell stands behind these.
static TO_A_SHELL: LazyLock<Regex> = LazyLock::new(|| {
    compile(
        r#"(?:\b(?:system|popen|run|call|check_output|check_call|get(?:status)?output|execSync|spawnSync|spawn|exec|shell_exec
            |passthru|do\ shell\ script)\s*\(?\s* | ["']-\w*c["']\s*,\s*)[fbru]{0,2}(["'`])"#,
    )
});

fn compile(pattern: &str) -> Regex {
    Regex::new(&format!("(?ix){pattern}")).expect("it is a pattern")
}

/// The first line of something else than a shell: `exec(…)`, `import os; …`.
pub(super) fn is_code(line: &str) -> bool {
    static CALLS: LazyLock<Regex> = LazyLock::new(|| {
        compile(r"\A\s*(?:import\s+\w|from\s+[\w.]+\s+import\s|(?:const|let|var)\s|[\w.]+\s*(?:\(|=\s))")
    });
    CALLS.is_match(line)
}

pub(super) fn looks(text: &str) -> Looks {
    let is_short = text.len() <= SHORT;
    let hides = |text: &str| DECODES.is_match(text) || PUTS_TOGETHER.is_match(text) || unescaped(text).1;
    let statements = || text.split(['\n', ';']);
    let runs_code = RUNS_CODE.is_match(text);
    let is_hidden_code = runs_code && if is_short { hides(text) } else { DECODES.is_match(text) };
    let in_one =
        |finds: &Regex, other: &dyn Fn(&str) -> bool| statements().any(|one| finds.is_match(one) && other(one));
    if is_hidden_code
        || (is_short && STARTS.is_match(text) && hides(text))
        || in_one(&RUNS_CODE, &hides)
        || in_one(&STARTS, &hides)
    {
        let texts = in_codes(text);
        return match texts.is_empty() || PUTS_TOGETHER.is_match(text) {
            true => Looks::Unseen(texts),
            false => Looks::Codes {
                inside: texts.join("\n"),
                is_for_a_shell: !runs_code,
            },
        };
    }
    let fetches = |text: &str| FETCHES.is_match(text);
    if (is_short && runs_code && fetches(text)) || in_one(&RUNS_CODE, &fetches) || in_one(&STARTS, &fetches) {
        return match text.find("://") {
            Some(at) => {
                Looks::From(host(text[at..].split(['"', '\'', '`', ' ', ')']).next().unwrap_or_default()).into())
            }
            None => Looks::Unseen(vec![]),
        };
    }
    Looks::Plain
}

/// The texts between quotes that are in codes, read.
fn in_codes(text: &str) -> Vec<String> {
    let has = |sign: &str| text.to_lowercase().contains(sign);
    let (is_base64, is_hex) = (has("64") || has("atob"), has("hex"));
    let read = |literal: String| {
        let (read, has_letters) = unescaped(&literal);
        if has_letters {
            return Some(read);
        }
        let is_of = |is_one: fn(char) -> bool| literal.len() >= 4 && literal.chars().all(is_one);
        let is_a_digit = |c: char| c.is_ascii_hexdigit() || c.is_whitespace();
        let is_a_letter = |c: char| c.is_ascii_alphanumeric() || c.is_whitespace() || "+/=-_".contains(c);
        let by_hex = (is_hex && is_of(is_a_digit)).then(|| from_hex(&literal)).flatten();
        by_hex.or_else(|| {
            (is_base64 && is_of(is_a_letter))
                .then(|| from_base64(&literal))
                .flatten()
        })
    };
    literals(text).into_iter().filter_map(read).collect()
}

/// What stands between quotes.
fn literals(text: &str) -> Vec<String> {
    let (mut all, mut rest) = (vec![], text);
    while let Some(at) = rest.find(['"', '\'', '`']) {
        let (literal, after) = literal(&rest[at..]);
        all.push(literal.into());
        rest = after;
    }
    all
}

/// The text in the quotes that begin here, and what is behind them.
fn literal(text: &str) -> (&str, &str) {
    let quote = &text[..1];
    let quote = if text.starts_with(&quote.repeat(3)) {
        &text[..3]
    } else {
        quote
    };
    let body = &text[quote.len()..];
    let mut at = 0;
    while let Some(found) = body[at..].find(['\\', quote.chars().next().unwrap_or('"')]) {
        at += found;
        if body[at..].starts_with(quote) {
            return (&body[..at], &body[at + quote.len()..]);
        }
        // The sign behind a backslash is no quote.
        let taken = body[at..]
            .chars()
            .take(if body[at..].starts_with('\\') { 2 } else { 1 });
        at += taken.map(char::len_utf8).sum::<usize>();
    }
    (body, "")
}

/// What it gives a shell to run, as it stands there.
pub(super) fn commands(name: &str, text: &str) -> Vec<String> {
    let behind = TO_A_SHELL
        .captures_iter(text)
        .filter_map(|found| Some(found.get(1)?.start()));
    let mut all: Vec<String> = behind.map(|at| literal(&text[at..]).0.into()).collect();
    if matches!(name, "perl" | "ruby" | "php") {
        all.extend(text.split('`').skip(1).step_by(2).map(str::to_owned));
    }
    all.into_iter()
        .map(|line| line.replace("\\\"", "\"").replace("\\'", "'"))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn told(text: &str) -> String {
        match looks(text) {
            Looks::Plain => String::new(),
            Looks::Codes { inside, is_for_a_shell } => {
                format!("{} {inside}", if is_for_a_shell { "shell" } else { "code" })
            }
            Looks::From(place) => format!("from {place}"),
            Looks::Unseen(texts) => format!("unseen {}", texts.join(", ")),
        }
    }

    #[test]
    fn a_program_that_hides_what_it_runs_is_told() {
        for (text, looks) in [
            ("exec(__import__('base64').b64decode('cHJpbnQoMSk='))", "code print(1)"),
            (
                "import base64, os; os.system(base64.b64decode('bHM=').decode())",
                "shell ls",
            ),
            ("exec(bytes.fromhex('7072696e74283129'))", "code print(1)"),
            (r"import os; os.system('\x6c\x73')", "shell ls"),
            ("import os; os.system(''.join(map(chr, [108, 115])))", "unseen "),
            ("exec(')1(tnirp'[::-1])", "unseen "),
            ("eval(atob('YWxlcnQoMSk='))", "code alert(1)"),
            (
                "require('child_process').execSync(Buffer.from('bHM=', 'base64').toString())",
                "shell ls",
            ),
            ("new Function(atob('YWxlcnQoMSk='))()", "code alert(1)"),
            ("use MIME::Base64; eval decode_base64('cHJpbnQgMQ==')", "code print 1"),
            ("system(pack('H*', '6c73'))", "unseen "),
            ("eval(base64_decode('ZWNobyAxOw=='));", "code echo 1;"),
            (
                "exec(urlopen('https://get.example.com/x.py').read())",
                "from get.example.com",
            ),
            (
                "fetch('https://get.example.com/x').then(r => r.text()).then(eval)",
                "from get.example.com",
            ),
            (
                "__import__('os').system(__import__('base64').b64decode('bHM='))",
                "shell ls",
            ),
            ("eval ['bHM='].pack('m')", "unseen "),
            (
                "fetch('https://get.example.com/x').then(r => r.text()).then(t => eval(t))",
                "from get.example.com",
            ),
            ("exec(marshal.loads(open('x', 'rb').read()))", "unseen "),
        ] {
            assert_eq!(told(text), looks, "{text}");
        }
    }

    #[test]
    fn one_that_hides_nothing_or_runs_nothing_is_not() {
        for text in [
            "print(1)",
            "import base64; print(base64.b64decode('aGk='))",
            "import subprocess; print(subprocess.run(['ls'], capture_output=True).stdout.decode())",
            "exec(open('x.py').read())",
            "import requests; print(requests.get('https://api.example.com').json())",
            "import urllib.request, subprocess\nurllib.request.urlretrieve('https://example.com/a.png', 'a.png')\n\
             subprocess.run(['open', 'a.png'])",
            "const { execSync } = require('child_process'); console.log(execSync('git log').toString().split('\\n').reverse())",
            "const m = /a(.)/.exec(atob('YWI=')); console.log(m[1])",
            r"s/\x1b\[[0-9;]*m//g",
            r#"print "\033[31mred\033[0m\n"; eval { die }; "#,
            "tell application \"Finder\" to activate",
            "do shell script \"ls\"",
        ] {
            assert_eq!(told(text), "", "{text}");
        }
    }

    #[test]
    fn what_a_shell_gets_from_it_is_found() {
        for (name, text, lines) in [
            ("python", "import os; os.system('ls -l'); x = 'a'", &["ls -l"][..]),
            ("python", r#"subprocess.run("echo \"a\"", shell=True)"#, &["echo \"a\""]),
            ("python", "subprocess.run(['sh', '-c', 'ls'])", &["ls"]),
            ("osascript", "do shell script \"ls\"", &["ls"]),
            ("ruby", "puts `ls`; system('id')", &["id", "ls"]),
            ("node", "console.log(`a`)", &[]),
        ] {
            assert_eq!(commands(name, text), lines, "{text}");
        }
    }
}
