//! Which Codex, of all that are on this computer: the newest. The ChatGPT app brings one
//! and keeps it up to date. One that somebody installed for a terminal once grows old
//! beside it, and OpenAI shows an old one fewer models and refuses it the others.

use std::io;
use std::time::Duration;

use futures_util::future::join_all;

use crate::program::{Program, Programs};

/// Of a program that says its version and ends. A busy computer is slow to start one.
const LIMIT: Duration = Duration::from_secs(5);

/// As `codex --version` says it. Older is less: 0.179.0, 0.180.0-alpha.5.1, 0.180.0.
/// The app has one of the middle kind for everybody, so an alpha is no worse for it.
#[derive(Debug, Clone, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version {
    number: Vec<u64>,
    /// Nothing stands behind the number.
    is_out: bool,
    before_it: Vec<Part>,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
enum Part {
    Number(u64),
    Word(String),
}

impl Version {
    /// `None`: that is none.
    pub fn of(said: &str) -> Option<Version> {
        let version = said.split_whitespace().last()?;
        // What stands behind a plus is about the build.
        let version = version.split('+').next()?;
        let (number, before_it) = version.split_once('-').unwrap_or((version, ""));
        let number: Result<Vec<u64>, _> = number.split('.').map(str::parse).collect();
        let part = |part: &str| match part.parse() {
            Ok(number) => Part::Number(number),
            Err(_) => Part::Word(part.to_owned()),
        };
        Some(Version {
            number: number.ok()?,
            is_out: before_it.is_empty(),
            before_it: before_it.split('.').filter(|part| !part.is_empty()).map(part).collect(),
        })
    }
}

/// The newest that nobody else could have put there. With a path the user `chose`, that
/// one or none. Whoever does not say its version comes after all who do.
pub async fn newest(programs: &Programs, chosen: Option<&str>) -> Option<Program> {
    let mut there: Vec<Program> = vec![];
    for program in programs.all("codex", chosen) {
        let is_new = |other: &Program| other.real_path() != program.real_path();
        if there.iter().all(is_new) {
            there.push(program);
        }
    }
    // Most have one, and need not wait for what it says.
    if there.len() < 2 {
        return there.pop();
    }
    let versions = join_all(there.iter().map(|codex| version(codex, LIMIT))).await;
    let all = versions.into_iter().map(Result::unwrap_or_default).zip(there);
    // Of two that are as new, the one that is found first.
    let newest = all.reduce(|best, other| if other.0 > best.0 { other } else { best })?;
    Some(newest.1)
}

/// An error: it did not start, or said nothing in time. What it said may be no version.
pub async fn version(codex: &Program, limit: Duration) -> io::Result<Version> {
    let output = codex.run(&["--version"], limit).await?;
    let said = String::from_utf8_lossy(&output.stdout);
    let version = output.status.success().then(|| Version::of(&said));
    Ok(version.flatten().unwrap_or_default())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_have_an_order() {
        let of = |said: &str| Version::of(said).unwrap();
        let older_first = [
            "codex-cli 0.9.10",
            "codex-cli 0.145.0",
            "codex-cli 0.154.0",
            "codex-cli 0.179.0",
            "codex-cli 0.180.0-alpha.5",
            "codex-cli 0.180.0-alpha.5.1",
            "codex-cli 0.180.0-alpha.29",
            "codex-cli 0.180.0",
            "codex-cli 0.181.0-alpha.1",
            "codex-cli 1.0.0",
        ];
        for pair in older_first.windows(2) {
            assert!(of(pair[0]) < of(pair[1]), "{pair:?}");
        }
        assert_eq!(of("codex-cli 0.180.0\n"), of("0.180.0+4d2c"));
        for none in ["", "codex-cli", "codex-cli unknown", "error: no such option"] {
            assert_eq!(Version::of(none), None, "{none}");
        }
    }
}

#[cfg(all(test, unix))]
mod choice {
    use std::os::unix::fs::{PermissionsExt, symlink};
    use std::path::{Path, PathBuf};

    use dardo_kernel::config::Env;

    use super::*;
    use crate::testing::{env, script};

    /// A Codex in `folder` that does this when it is asked for its version.
    fn codex(folder: &Path, does: &str) -> PathBuf {
        script(folder, "codex", &format!("[ \"$*\" = --version ] && {does}"))
    }

    async fn taken(programs: &Programs, chosen: Option<&str>) -> Option<PathBuf> {
        Some(newest(programs, chosen).await?.path().to_owned())
    }

    /// What somebody has who installed Codex for a terminal in September, and has the
    /// ChatGPT app. Both have the same settings, and the app writes a model into them that
    /// the old one is refused.
    #[tokio::test]
    async fn the_one_of_the_app_is_taken_where_the_other_grew_old() {
        let home = tempfile::tempdir().unwrap();
        let at = |folder: &str| home.path().join(folder);
        let old = codex(&at("bin"), "echo codex-cli 0.154.0");
        let inside = match cfg!(target_os = "macos") {
            true => "apps/ChatGPT.app/Contents/Resources/codex-cli/bin",
            false => "apps/chatgpt/resources",
        };
        let programs = |folders| Programs::only(&Env::default(), folders).with_apps(vec![at("apps")]);
        let both = programs(vec![at("bin")]);
        assert_eq!(taken(&both, None).await, Some(old.clone()), "there is no app yet");
        let of_the_app = codex(&at(inside), "echo codex-cli 0.180.0-alpha.5.1");
        assert_eq!(taken(&both, None).await.as_ref(), Some(&of_the_app));
        // Whoever has only the app has a Codex.
        assert_eq!(taken(&programs(vec![]), None).await.as_ref(), Some(&of_the_app));
        // They wrote down which one they want.
        assert_eq!(taken(&both, old.to_str()).await.as_ref(), Some(&old));
        // And one that is brought up to date afterwards counts at once.
        codex(&at("bin"), "echo codex-cli 0.180.0");
        assert_eq!(taken(&both, None).await, Some(old));
        // Whoever else may write there may have put it there.
        let folder = of_the_app.parent().unwrap();
        std::fs::set_permissions(folder, std::fs::Permissions::from_mode(0o777)).unwrap();
        assert_eq!(taken(&programs(vec![]), None).await, None);
    }

    #[tokio::test]
    async fn one_that_does_not_say_how_new_it_is_comes_last() {
        let home = tempfile::tempdir().unwrap();
        let at = |folder: &str| home.path().join(folder);
        let broken = codex(&at("broken"), "exit 1");
        let old = codex(&at("old"), "echo codex-cli 0.154.0");
        create_link(&old, &at("links"));
        let first = |folders: &[&str]| Programs::only(&env(&[]), folders.iter().map(|folder| at(folder)).collect());
        assert_eq!(taken(&first(&["broken", "old"]), None).await, Some(old.clone()));
        assert_eq!(
            taken(&first(&["broken"]), None).await,
            Some(broken),
            "nobody else is there"
        );
        // The same one by two names is asked once, and is the first of them.
        let link = at("links").join("codex");
        assert_eq!(taken(&first(&["links", "old"]), None).await, Some(link));
        assert_eq!(taken(&first(&[]), None).await, None);
    }

    fn create_link(to: &Path, folder: &Path) {
        std::fs::create_dir_all(folder).unwrap();
        symlink(to, folder.join("codex")).unwrap();
    }
}
