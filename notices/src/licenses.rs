//! Whether every crate here has a license that `deny.toml` allows.

use std::collections::BTreeSet;

use toml::{Table, Value};

use crate::crates::cargo;

/// The license and the name of each crate that anything here is built or tried with,
/// on any system.
const EVERY_CRATE: [&str; 7] = [
    "tree",
    "--locked",
    "--workspace",
    "--all-features",
    "--target=all",
    "--prefix=none",
    "--format={l}|{p}",
];

pub fn check() -> Result<(), String> {
    let others = not_allowed(&cargo(&EVERY_CRATE, &[])?)?;
    if others.is_empty() {
        return Ok(());
    }
    let others = others.into_iter().collect::<Vec<_>>().join(", ");
    Err(format!(
        "deny.toml does not allow the license of {others}. Take another crate, or allow it there and say why"
    ))
}

/// The crates of this tree that have another license, each once.
fn not_allowed(tree: &str) -> Result<BTreeSet<String>, String> {
    let deny: Table = include_str!("../../deny.toml")
        .parse()
        .map_err(|why| format!("deny.toml: {why}"))?;
    let allowed = deny.get("licenses").and_then(|licenses| licenses.get("allow"));
    let allowed = allowed.and_then(Value::as_array).ok_or("deny.toml allows no license")?;
    let allowed: Vec<&str> = allowed.iter().filter_map(Value::as_str).collect();
    let crates = tree.lines().filter(|line| !line.is_empty());
    let crates = crates.map(|line| line.split_once('|').unwrap_or(("", line)));
    let others = crates.filter(|(license, _)| !passes(license, &allowed));
    Ok(others
        .map(|(license, one)| format!("{} ({license})", one.trim_end_matches(" (*)")))
        .collect())
}

/// Each OR is read before each AND, whatever the parentheses say. So it can refuse a
/// license that is good, and never lets one pass that is not.
fn passes(license: &str, allowed: &[&str]) -> bool {
    let license = license.replace('/', " OR ");
    let one_of = |part: &str| {
        part.split(" OR ")
            .any(|one| allowed.contains(&one.trim_matches(['(', ')', ' '])))
    };
    license.split(" AND ").all(one_of)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_crate_with_another_license_is_named() {
        let tree = "\
MIT/Apache-2.0|ada v1.0.0
GPL-3.0-only|grace v2.0.0
GPL-3.0-only|grace v2.0.0 (*)

GPL-3.0-only OR MIT|theo v0.3.0 (proc-macro)
MIT AND GPL-3.0-only|nora v1.1.0
(LGPL-3.0-only OR MIT) AND ISC|marta v1.0.0
|ana v0.1.0";
        let others = not_allowed(tree).unwrap();
        let others: Vec<_> = others.iter().map(String::as_str).collect();
        assert_eq!(
            others,
            [
                "ana v0.1.0 ()",
                "grace v2.0.0 (GPL-3.0-only)",
                "nora v1.1.0 (MIT AND GPL-3.0-only)"
            ]
        );
    }
}
