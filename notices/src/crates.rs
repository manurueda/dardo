//! Which crates are in a program, as Cargo says it.

use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use serde_json::Value;

#[derive(Default)]
pub struct Crate {
    pub name: String,
    pub version: String,
    pub license: String,
    pub repository: String,
    pub folder: PathBuf,
    /// Whether it brings a library that is not Rust, as `links` in its Cargo.toml says.
    pub links: bool,
    /// Where in this repository it is, if it is one of Dardo's own.
    pub ours: Option<PathBuf>,
}

/// Those in what Cargo builds with these words, such as `-p dardo-mac`. The macros are among them: what they write is in
/// the program.
pub fn of(built: &[String]) -> Result<Vec<Crate>, String> {
    let words = ["tree", "--locked", "--edges=normal", "--prefix=none", "--format={p}"];
    let tree = cargo(&words, built)?;
    let system = match built.iter().position(|word| word == "--target") {
        Some(at) => built.get(at + 1).cloned().unwrap_or_default(),
        None => host(&cargo(&["-vV"], &[])?)
            .ok_or("Cargo does not say which system this is")?
            .into(),
    };
    // Every crate with its folder. Without the system Cargo would fetch those of all others, too.
    let words = [
        "metadata",
        "--locked",
        "--format-version=1",
        "--all-features",
        "--filter-platform",
        &system,
    ];
    let mut known: Value = serde_json::from_str(&cargo(&words, &[])?).map_err(|why| why.to_string())?;
    let Value::Array(all) = known["packages"].take() else {
        return Err("Cargo names no crates".into());
    };
    let root = PathBuf::from(known["workspace_root"].as_str().unwrap_or_default());
    let all = all.into_iter().map(|package| read(&package, &root));
    let mut all: HashMap<_, _> = all.map(|one| ((one.name.clone(), one.version.clone()), one)).collect();
    names(&tree)
        .into_iter()
        .map(|(name, version)| {
            let lost = || format!("Cargo does not say where {name} {version} is");
            all.remove(&(name.into(), version.into())).ok_or_else(lost)
        })
        .collect()
}

pub fn cargo(words: &[&str], more: &[String]) -> Result<String, String> {
    let mut cargo = Command::new("cargo");
    cargo
        .args(words)
        .args(more)
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .stderr(Stdio::inherit());
    let said = cargo.output().map_err(|why| format!("cargo: {why}"))?;
    if !said.status.success() {
        return Err(format!("cargo {} ended with {}", words[0], said.status));
    }
    String::from_utf8(said.stdout).map_err(|why| format!("cargo {}: {why}", words[0]))
}

/// `host: aarch64-apple-darwin` in what `cargo -vV` says.
fn host(said: &str) -> Option<&str> {
    said.lines().find_map(|line| line.strip_prefix("host: "))
}

/// Name and version of each crate in a tree, once: `serde v1.0.228`, and what may follow that in the line.
fn names(tree: &str) -> BTreeSet<(&str, &str)> {
    let crates = tree.lines().filter_map(|line| line.split_once(" v"));
    crates
        .filter_map(|(name, rest)| Some((name, rest.split(' ').next()?)))
        .collect()
}

fn read(package: &Value, root: &Path) -> Crate {
    let word = |key: &str| package[key].as_str().unwrap_or_default().to_string();
    let file = PathBuf::from(word("manifest_path"));
    let folder = file.parent().unwrap_or(root);
    // One of others has a place where Cargo got it from.
    let ours = package["source"]
        .is_null()
        .then(|| folder.strip_prefix(root).unwrap_or(Path::new("")).into());
    Crate {
        name: word("name"),
        version: word("version"),
        license: word("license"),
        repository: word("repository"),
        folder: folder.into(),
        links: !package["links"].is_null(),
        ours,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tree_names_each_crate_once() {
        let tree = "dardo-linux v0.5.7 (/somewhere/linux)\nserde v1.0.228\nserde_derive v1.0.228 (proc-macro)\nserde v1.0.228 (*)\n";
        let crates: Vec<_> = names(tree).into_iter().collect();
        assert_eq!(
            crates,
            [
                ("dardo-linux", "0.5.7"),
                ("serde", "1.0.228"),
                ("serde_derive", "1.0.228")
            ]
        );
        assert_eq!(
            host("cargo 1.96.1\nhost: aarch64-apple-darwin\nos: Mac OS\n"),
            Some("aarch64-apple-darwin")
        );
    }

    #[test]
    fn a_crate_without_a_source_is_ours() {
        let package = |source: Value| {
            serde_json::json!({
                "name": "one", "version": "1.0.0", "license": "MIT", "repository": null,
                "manifest_path": "/dardo/mac/stage/Cargo.toml", "source": source, "links": null,
            })
        };
        let root = Path::new("/dardo");
        assert_eq!(read(&package(Value::Null), root).ours, Some("mac/stage".into()));
        assert_eq!(read(&package("registry".into()), root).ours, None);
    }
}
