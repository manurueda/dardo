//! Commands that somebody types all day. No word in them pays or deletes: `git checkout` is no shop, a test is called
//! `buys_a_ticket`, a folder `payments`, and a message says "Delete the old files". What some of them delete all the same
//! is in `removes`.
//!
//! One that is not here is read by its words, as a button is: `make pay`, `./buy.sh`, `stripe charges create`.

use std::sync::LazyLock;

use regex::Regex;

use crate::deny::normalize_for_deny;
use crate::linear::build;
use crate::removes::{before, commands, removes};
use crate::typed_line::is_a_sentence;

/// These do no more than their name says, whatever stands behind it.
const PROGRAMS: &str = "ag|bat|black|cat|cd|chmod|chown|cmake|cmp|cp|df|diff|du|echo|egrep|emacs|eslint|eza|fgrep|\
    flake8|git|grep|gunzip|gzip|hx|isort|jest|jq|ll|ln|ls|mkdir|mocha|mv|mypy|nano|nvim|phpunit|popd|prettier|printf|\
    pushd|pwd|pylint|pyright|pytest|rg|rm|rmdir|rspec|rubocop|ruff|rustfmt|sed|shellcheck|stat|subl|tar|tree|tsc|uniq|\
    unzip|vim|vitest|wc|xdg-open|yq|zed|zip";

/// A sentence for a program that reads can begin with these: "open the shop and buy it". Behind a command is one name.
const WORDS_TOO: &str = "clear|code|cursor|file|head|history|less|man|more|open|sort|tail|touch|vi|which";

/// These also start another program, a script or something of theirs by its name. Here is what they do themselves.
const PARTS: &[(&str, &str)] = &[
    ("find", r"[./~]\S*"),
    (
        "gh",
        "auth|browse|gist|issue|label|pr|project|release|repo|run (?:download|list|view|watch)|search|status",
    ),
    (
        "docker|podman",
        "build|buildx build|images|inspect|kill|login|logs|ps|pull|push|restart|rm|rmi|start|stop|tag|\
         compose (?:-\\S+ \\S+ )*(?:build|config|down|logs|ps|pull|push|restart|start|stop|up|watch)",
    ),
    (
        "kubectl|oc",
        "apply|config|delete|describe|diff|edit|explain|get|logs|port-forward|rollout|scale|top",
    ),
    ("terraform|tofu", "fmt|init|output|plan|show|state|validate|workspace"),
    (
        "cargo",
        "add|b|bench|build|c|check|clean|clippy|doc|fetch|fix|fmt|info|init|install|new|nextest|publish|remove|search|t|\
         test|tree|uninstall|update",
    ),
    ("go", r"(?:build|fmt|test|vet)(?: [./-]\S*)*$"),
    ("swift", "build|package|test"),
    (
        "npm|pnpm|yarn|bun",
        "add|audit|ci|i|info|init|install|link|list|login|ls|outdated|publish|remove|search|t|test|uninstall|update|\
         upgrade|version|view|why|(?:run )?(?:build|check|dev|fmt|format|lint|start|test|typecheck)(?:[:_-]\\S+)?",
    ),
    ("node", "--check|--test"),
    (
        "npx|bunx|pnpm|yarn",
        "cypress|eslint|jest|mocha|playwright|prettier|tsc|tsx --test|vitest",
    ),
    (
        "apt|apt-get|brew|gem|pip|pip3|poetry|uv",
        "add|info|install|list|lock|pip|remove|search|show|sync|uninstall|update|upgrade",
    ),
    ("python|python3", "-m (?:black|mypy|pip|pytest|ruff|unittest|venv)"),
    ("poetry run|uv run", "mypy|pytest|ruff"),
    (
        r"bazel|gradle|\./gradlew|just|make|rake|turbo",
        r"(?:run )?(?:build|check|clean|fmt|format|lint|test)(?:[:_-]\S+)?(?: \w+=\S*| [/:.-]\S*)*$",
    ),
];

/// Git runs what stands behind these.
const STARTS: &str = r"\bgit (?:\S+ )*?(?:-c|-x|--exec\S*|bisect run|filter-branch|submodule foreach) ";

/// It gets a page and sends nothing with it.
const GETS: &str = r"(?:curl|wget)(?: -[cfgiIkLNOqsSv]+| -[oO] \S+)* [^-\s][^\s?]*$";

/// Behind this program stands the name of a file, or a text, whatever it says: `cat deploy`.
pub(crate) fn takes_names(program: &str) -> bool {
    let all = [
        PROGRAMS,
        WORDS_TOO,
        "awk|curl|export|kill|killall|man|pkill|rsync|scp|ssh|wget",
    ];
    program != "git"
        && all
            .iter()
            .flat_map(|names| names.split('|'))
            .any(|name| name == program)
}

/// Whether each command in this line is one of these.
pub(crate) fn is_everyday(line: &str) -> bool {
    static KNOWN: LazyLock<Regex> = LazyLock::new(|| {
        let does_part =
            |(programs, does): &(&str, &str)| format!(r"(?:{programs})(?: -[CF] \S+| -\S+)* (?:{does})(?: |$)");
        let any = [
            format!("(?:{PROGRAMS})(?: |$)"),
            format!(r"(?:{WORDS_TOO})(?: -a \S+| -\S+| \d+)*(?: \S+)?$"),
            GETS.to_owned(),
        ];
        let any = any
            .into_iter()
            .chain(PARTS.iter().map(does_part))
            .collect::<Vec<_>>()
            .join("|");
        build(&format!("(?i)^{}(?:{any})", before()))
    });
    static STARTS_ANOTHER: LazyLock<Regex> = LazyLock::new(|| build(STARTS));
    let is_one = |command: &String| KNOWN.is_match(command) && !STARTS_ANOTHER.is_match(command);
    let commands = commands(&normalize_for_deny(line));
    !is_a_sentence(line) && !commands.is_empty() && commands.iter().all(is_one)
}

/// Nobody else hears of what this line does, nothing is committed by it and nothing deleted.
pub(crate) fn tells_nobody(line: &str) -> bool {
    /// Some of what these do goes out, or is what "don't commit" is about. What begins with a word may be said to a
    /// program that reads: "open the pull request".
    static TELLS: LazyLock<Regex> = LazyLock::new(|| {
        let goes_out = r"(?:brew|bun|cargo|docker|gem|npm|pnpm|podman|yarn)(?: -\S+)* (?:login|publish|push)(?: |$)";
        let of_words = format!("(?:{WORDS_TOO})(?: [^./~]*)?$");
        build(&format!(
            "(?i)^{}(?:(?:curl|gh|git|kubectl|oc|wget)(?: |$)|{goes_out}|{of_words})",
            before()
        ))
    });
    static LOOKS: LazyLock<Regex> = LazyLock::new(|| {
        let git = "git(?: -C \\S+)* (?:add|blame|branch|checkout|diff|fetch|grep|log|ls-files|pull|rev-parse|show|stash|\
                   status|switch)";
        let gh = "gh (?:search|status|[a-z]+ (?:checkout|checks|diff|list|status|view|watch))";
        let kubectl = "(?:kubectl|oc) (?:describe|diff|explain|get|logs|top)";
        build(&format!("(?i)^{}(?:{git}|{gh}|{kubectl})(?: |$)", before()))
    });
    let stays = |command: &String| LOOKS.is_match(command) || !TELLS.is_match(command);
    is_everyday(line) && !removes(line) && commands(&normalize_for_deny(line)).iter().all(stays)
}

/// What somebody tells a program that reads: `claude "fix the checkout"`.
pub(crate) fn told(line: &str) -> Option<&str> {
    static TELLS: LazyLock<Regex> = LazyLock::new(|| {
        build(r#"^\s*(?:claude|codex|gemini|opencode)(?: --?\w[\w-]*)* +(?:"([^"`$]+)"|'([^']+)')\s*$"#)
    });
    TELLS
        .captures(line)?
        .iter()
        .skip(1)
        .flatten()
        .next()
        .map(|told| told.as_str())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::words::effects;

    #[test]
    fn no_word_in_what_is_typed_all_day_pays() {
        for line in [
            "git checkout main",
            "git checkout -b new",
            "git checkout -- .",
            "git -C ~/code/shop checkout main",
            "git commit -m 'Pay the invoice on time'",
            "git commit -am \"Buy; then pay (twice)\"",
            "git add . && git commit -m 'Checkout: pay later' && git push",
            "git log --grep=payment | head -20",
            "GIT_PAGER=cat git blame src/payments.rs",
            "sudo rm payments.rs",
            "gh pr checkout 12",
            "cargo test buy",
            "cargo add stripe-payments",
            "npm test -- checkout",
            "npm run test:checkout",
            "npx playwright test checkout",
            "npx tsx --test src/checkout.test.ts",
            "node --test tests/payments.test.js",
            "pytest -x -k payment",
            "python3 -m pytest tests/test_payments.py",
            "go test ./payments/...",
            "make test TEST=payments",
            "docker compose -f shop.yaml up checkout",
            "docker logs payments",
            "kubectl get pods -n payments",
            "cd ~/code/payments && ls",
            "vim src/checkout.ts",
            "code src/payment.ts",
            "find . -name 'payment*'",
            "tail -f payments.log",
            "echo pay > todo.txt",
            "open checkout.html",
            "curl localhost:3000/checkout",
        ] {
            assert!(effects(line).contains(&crate::effect::Effect::Pays), "{line}");
            assert!(is_everyday(line), "{line}");
        }
    }

    #[test]
    fn what_can_pay_is_read_by_its_words() {
        for line in [
            "",
            "npm run pay",
            "npm run checkout",
            "yarn buy",
            "make pay",
            "make transfer",
            "./pay.sh",
            "sh transfer.sh",
            "node buy.js",
            "python3 pay.py",
            "python3 -c 'pay()'",
            "cargo run -- pay",
            "gh workflow run pay.yml",
            "docker exec shop pay",
            "docker compose run shop pay",
            "docker run shop pay",
            "kubectl create job pay --from=cronjob/pay",
            "kubectl exec shop -- pay",
            "stripe payments create",
            "curl -X POST https://example.com/pay",
            "curl -d amount=20 https://example.com/pay",
            "curl -s 'https://example.com/pay?amount=20'",
            "echo pay | ./shop",
            "git push && ./pay.sh",
            "git log $(./pay.sh)",
            "git commit -m \"`./pay.sh`\"",
            "git bisect run ./pay.sh",
            "git -c core.pager=./pay.sh log",
            "find . -name '*.pdf' -exec ./pay.sh {} \\;",
            "sh -c './pay.sh'",
            // For a program that reads what they type.
            "open the shop and buy it",
            "find a flight and buy it",
            "head over to the shop and pay",
            "just check the cart and pay",
            "Git checkout is broken, buy a new one",
        ] {
            assert!(!is_everyday(line), "{line}");
        }
    }

    #[test]
    fn what_goes_out_is_known_from_what_stays() {
        for line in [
            "cargo test",
            "npm test && npm run build",
            "git status",
            "git -C ~/code/shop diff src/send.rs",
            "git add . && git diff --cached",
            "git checkout main && git pull",
            "gh pr checkout 12",
            "gh run watch",
            "cd ~/code/shop && ls",
            "rg push src",
            "cat src/login.rs",
            "head -20 src/mail.rs",
            "kubectl get pods",
            "docker compose up",
        ] {
            assert!(tells_nobody(line), "{line}");
        }
        for line in [
            "",
            "git push",
            "git commit -m x",
            "git merge main",
            "cargo test && git push",
            "gh pr create",
            "gh pr merge 3",
            "gh issue comment 3 -b hi",
            "npm publish",
            "cargo publish",
            "docker push shop",
            "npm login",
            "kubectl apply -f a.yaml",
            "curl https://example.com/a",
            "ls | mail ada@example.com",
            "scp a ada@example.com:",
            "make deploy",
            "python3 a.py",
            "rm a.txt",
            "git checkout -- .",
            "git stash drop",
            // For a program that reads.
            "open the pull request",
            "open PR",
        ] {
            assert!(!tells_nobody(line), "{line}");
        }
    }

    #[test]
    fn a_program_that_reads_is_told_something() {
        assert_eq!(told("claude \"fix the checkout\""), Some("fix the checkout"));
        assert_eq!(told("claude -p 'pay the bill'"), Some("pay the bill"));
        for line in [
            "claude",
            "claude mcp add pay",
            "claude \"$(./pay.sh)\"",
            "echo 'pay' | claude",
        ] {
            assert_eq!(told(line), None, "{line}");
        }
    }
}
