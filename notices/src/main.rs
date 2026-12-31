//! Whose work is in a program of Dardo, with the words that each of them asks to go
//! with every copy of it. The script of each package calls this:
//!
//! `cargo run -p dardo-notices -- THIRD-PARTY-NOTICES.txt -p dardo-mac`
//!
//! What follows the file goes to Cargo, so it is what the program is built with. A
//! crate that says nowhere whose it is ends this with an error: `kept.rs` is the place
//! for its words. What Dardo took over into its own folders has them beside it.
//!
//! `cargo run -p dardo-notices -- licenses` writes nothing: it is an error when a crate
//! has a license that `deny.toml` does not allow.

mod crates;
mod files;
mod kept;
mod licenses;
mod page;

use std::{env, fs};

use page::Page;

fn main() -> Result<(), String> {
    let mut words = env::args().skip(1);
    let file = words
        .next()
        .ok_or("say a file, and what Cargo builds: FILE -p dardo-mac")?;
    if file == "licenses" {
        return licenses::check();
    }
    let built: Vec<_> = words.collect();
    let mut page = Page::default();
    for one in crates::of(&built)? {
        let found = files::of(&one.folder).map_err(|why| format!("{}: {why}", one.folder.display()))?;
        page.add(&one, &found)?;
    }
    for (what, text) in kept::RUST.iter().chain(kept::beside(&built)) {
        page.keep(what, text);
    }
    fs::write(&file, page.done()?).map_err(|why| format!("{file}: {why}"))
}
