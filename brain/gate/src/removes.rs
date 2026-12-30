//! Whether a line of a terminal deletes something. That alone is no question:
//! it counts once they said not to delete.
//!
//! It is read as a shell reads it, like what never runs (`deny`). A text in
//! quotes deletes nothing, unless a program runs it: `sh -c "rm old"`.

use std::sync::LazyLock;

use regex::{Captures, Regex};

use crate::agent::QUOTED;
use crate::deny::{FOLDER, REMOVES, WRAPPER, normalize_for_deny};
use crate::linear::build;
use crate::typed_line::is_a_sentence;

/// The programs that delete, and what stands behind those that do other things as well. Between the two can be
/// options.
const DELETES: &[(&str, &str)] = &[
    (REMOVES, ""),
    (
        concat!(
            r"unlink|trash(?:-put|-empty|-rm)?|srm|grm|shred|rimraf|truncate|dropdb|(?:remove|uninstall)-\w+|",
            "clear-(?:content|item|recyclebin)"
        ),
        "",
    ),
    (
        "git",
        concat!(
            r"rm|clean (?:.* )?-(?:-force|-interactive|\w*[fi]\w*)|reset (?:.* )?--hard|stash (?:drop|clear)|",
            r"restore(?: --(?:source|worktree)\S*)* [^-]\S*|checkout (?:.* )?(?:--|\.)|",
            r"(?:branch|tag|push) (?:.* )?(?:-d|--delete|:\S+)|(?:worktree|remote|submodule) (?:remove|rm|prune|deinit)"
        ),
    ),
    ("find", ".*-delete"),
    (
        "fdfind|fd",
        r".*-(?:x|-exec(?:-batch)?) (?:\S*/)?(?:rm|rmdir|unlink|shred|trash)",
    ),
    ("mv", r".*/\.trash\b.*"),
    ("docker|podman|kubectl", "exec .* rm .*"),
    (
        "docker(?:-compose)?|podman",
        r"(?:\w+ )?(?:rm|rmi|remove|prune)|(?:compose )?down .*-(?:v|-volumes)",
    ),
    ("kubectl|oc|helm", "delete|uninstall"),
    ("gh|glab", r"[\w-]+ delete"),
    (
        "aws|gcloud|gsutil|az|doctl|fly(?:ctl)?|heroku|vercel|netlify|firebase|wrangler|terraform|rclone",
        r"(?:[\w-]+ ){0,3}(?:[\w-]+:)?(?:delete|deletefile|destroy|remove|rm|rb|purge|terminate)(?:-[\w-]+)?",
    ),
    (
        "brew|npm|pnpm|yarn|bun|pip3?|pipx|uv|gem|cargo|composer|poetry|conda|apt(?:-get)?|dnf|yum|zypper|snap|\
         flatpak|port|winget|choco|scoop",
        "(?:(?:pip|global|tool) )?(?:uninstall|remove|rm|purge|autoremove)",
    ),
    (
        "psql|mysql|mariadb|sqlite3|duckdb|mongosh?|redis-cli",
        r".*\b(?:drop|delete|truncate|flushall|flushdb|del)\b.*",
    ),
    ("drop|delete", "(?:table|database|schema|view|index|user|role|from) .*"),
    (
        "python[0-9.]*|perl|ruby|node|php|deno|bun",
        r".*-\w*[cer] .*\b(?:os\.remove|rmtree|rmdir|unlink|rm(?:dir)?sync|fs\.rm|file\.delete).*",
    ),
    ("osascript", r".*\b(?:delete|empty)\b.*"),
    ("crontab", "-r"),
    ("defaults|security|tmutil|launchctl", r"(?:delete|remove)\S*"),
    // Whatever the program: `rsync --delete`.
    (r"[\w.-]+", r#"[^"']*--(?:delete|remove|purge|erase|wipe|uninstall)\S*"#),
];
/// It empties a file: `> old.log`.
const EMPTIES: &str = r"(?:(?::|true|echo(?: -n)?|cat /dev/null) ?)?> ?[^>&]";

/// Whether the shell deletes something when it runs `line`. A sentence for a program there does not.
pub(crate) fn removes(line: &str) -> bool {
    // "DROP TABLE users;" begins like one.
    let is_told = is_a_sentence(line) && !line.trim_end().ends_with(';');
    !is_told && in_text(&normalize_for_deny(line))
}

fn in_text(text: &str) -> bool {
    static DELETING: LazyLock<Regex> = LazyLock::new(|| {
        let deletes = DELETES.iter().map(|(programs, behind)| match *behind {
            "" => format!(r"(?:{programs})(?:\.exe)?(?: |$)"),
            behind => format!(r"(?:{programs})(?:\.exe)?(?: -[cgn] \S+| -\S+)* (?:{behind})(?: |$)"),
        });
        let any = deletes.collect::<Vec<_>>().join("|");
        build(&format!("(?i)^{}(?:{EMPTIES}|{FOLDER}(?:{any}))", before()))
    });
    commands(text).iter().any(|command| DELETING.is_match(command))
}

/// What may stand before the program of a command: `xargs -n 1 rm`, `then rm`, `A=b rm`. A pattern.
pub(crate) fn before() -> String {
    let wrapper: String = WRAPPER.split_whitespace().collect();
    format!(
        r"(?:(?:{FOLDER}{wrapper}|parallel|then|do|else|if|while|until|[!{{]|\w+=\S*|-\S+|[\d.]+[smhd]?|[{{}}%]+) )*"
    )
}

/// Each command that a shell runs of this `text`, also inside another one, with one space between its words.
pub(crate) fn commands(text: &str) -> Vec<String> {
    /// What ends a command, or begins one inside another.
    static BETWEEN: LazyLock<Regex> = LazyLock::new(|| build(r"[;&|()`\r\n]+|\s-(?:exec|ok)(?:dir)?\s"));
    /// A line of its own inside this one: `sh -c "…"`, `eval "…"`, `ssh host "…"` and `$(…)`.
    static INSIDE: LazyLock<Regex> = LazyLock::new(|| {
        build(
            r#"(?i)(?:\beval|\bwatch|\bssh\s[^"';&|]*|\s-\w*c|\s-command)\s+(?:"([^"]*)"|'([^']*)')|\$\(([^()]*)\)|`([^`]*)`"#,
        )
    });
    let runs = QUOTED.replace_all(text, |quoted: &Captures| {
        BETWEEN.replace_all(&quoted[0], " ").into_owned()
    });
    let words = |command: &str| command.split_whitespace().collect::<Vec<_>>().join(" ");
    let inside = INSIDE
        .captures_iter(text)
        .filter_map(|line| line.iter().skip(1).flatten().next());
    let mut all: Vec<String> = BETWEEN
        .split(&runs)
        .map(words)
        .filter(|command| !command.is_empty())
        .collect();
    all.extend(inside.flat_map(|line| commands(line.as_str())));
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_a_shell_deletes_is_known_however_it_is_written() {
        let lines = [
            "rm -r old",
            "rm old.pdf",
            "rm -i a b",
            "/bin/rm old",
            r"\rm old",
            r#""rm" old"#,
            "cd old && rm *.log",
            "ls; rm old",
            "ls\nrm old\n",
            "make || rm out",
            r#"find . -name "*.tmp" -delete"#,
            r"find . -name x -exec rm {} \;",
            "find . -print0 | xargs -0 rm",
            "ls | xargs -n 1 rm",
            "ls | xargs -I {} rm {}",
            "fd -e tmp -x rm",
            "trash old",
            "unlink a",
            "rmdir old",
            "shred -u x",
            "truncate -s 0 a.log",
            "> a.log",
            ": > a.log",
            "mv old ~/.Trash/",
            "git clean -fd",
            "git -C site clean -x -f",
            "git rm a",
            "git branch -D old",
            "git push origin --delete old",
            "git push origin :old",
            "git stash drop",
            "git reset --hard HEAD~1",
            "git checkout -- .",
            "git restore a.txt",
            "git worktree remove old",
            "docker rm web",
            "docker volume rm data",
            "docker system prune -f",
            "docker compose down -v",
            "docker exec web rm a",
            "kubectl -n shop delete pod web",
            "gh repo delete old",
            "aws s3 rm s3://old/a",
            "aws ec2 terminate-instances --instance-ids i-1",
            "heroku apps:destroy old",
            "brew uninstall --cask old",
            "npm -g uninstall old",
            "uv pip uninstall old",
            "apt-get -y remove old",
            "rsync -a --delete a/ b/",
            r#"sh -c "rm old""#,
            "bash -lc 'cd x && rm old'",
            r#"ssh host "rm old""#,
            r#"eval "rm old""#,
            "echo $(rm old)",
            r#"echo "$(rm old)""#,
            "echo `rm old`",
            "time rm old",
            "env A=b rm old",
            "A=b rm old",
            "nohup rm old &",
            "timeout 5s /bin/rm old",
            "if true; then rm old; fi",
            r#"for f in *; do rm "$f"; done"#,
            r#"psql -c "DROP TABLE users""#,
            "DROP TABLE users;",
            "delete from users where id = 1;",
            r#"python3 -c "import os; os.remove('x')""#,
            r#"osascript -e 'tell application "Finder" to delete file "x"'"#,
            "crontab -r",
            "dropdb old",
            "defaults delete com.example.old",
            "del old.pdf",
            "Remove-Item old.pdf",
            "Clear-Content a.log",
        ];
        let missed: Vec<_> = lines.iter().filter(|line| !removes(line)).collect();
        assert!(missed.is_empty(), "{} are not known: {missed:#?}", missed.len());
    }

    #[test]
    fn what_only_speaks_of_it_deletes_nothing() {
        let lines = [
            "",
            "ls -la",
            "ls ~/.Trash",
            "cat rm.txt",
            "cat delete.sh",
            "open rm.txt",
            "python3 rm.py",
            "python3 unlink.py -c old",
            r#"grep -r "delete" src"#,
            r#"grep -rn "unlink(" src"#,
            "history | grep rm",
            r#"echo "rm old""#,
            r#"echo "ls; rm old""#,
            "echo rm old",
            "echo 'how to (rm old)'",
            "man rm",
            "which trash",
            "type rm",
            "alias ll='ls -l'",
            "cd clean",
            "cd remove && ls",
            "mkdir removed",
            "trash-list",
            "touch old > /dev/null",
            "date >> a.log",
            "echo done > a.txt",
            "git status",
            "git clean -n",
            "git stash",
            "git stash pop",
            "git branch -a",
            "git tag",
            "git push origin main",
            "git push origin main:main",
            "git checkout main",
            "git checkout -b remove-old",
            "git restore --staged a.txt",
            "git fetch --prune",
            "git log --diff-filter=D",
            r#"git commit -m "Remove the old button""#,
            r#"git commit -m "rm --delete; rm old""#,
            "npm run build",
            "npm install rimraf",
            "npm run remove",
            "brew install trash",
            "brew search rm",
            "brew list",
            "pip install trash-cli",
            "docker run --rm -it alpine",
            "docker ps -a",
            "kubectl get pods",
            "gh pr list",
            r#"gh issue create --title "Delete rm""#,
            "aws s3 ls s3://deleted",
            "find . -name '*.tmp'",
            "rsync -a a/ b/",
            "sed -i '' 's/rm/x/' a.txt",
            r#"psql -c "select 1""#,
            // For a program that reads there.
            "Delete the old files",
            "Trash the old build and rm the rest",
        ];
        let held: Vec<_> = lines.iter().filter(|line| removes(line)).collect();
        assert!(held.is_empty(), "{} delete nothing: {held:#?}", held.len());
    }
}
