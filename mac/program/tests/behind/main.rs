//! Dardo works behind the window of the user, in apps and pages of our own: it opens an app, types, presses a button,
//! sends a message, picks from a menu, drags, opens a second window, saves a file, and fills in a page and writes to a chat in a Chrome with a
//! profile of its own. For each it says whether it was done, whether the pictures that the model gets show it, and
//! whether the front, the pointer and the keys stayed with the user, and their window over the others.
//!
//! All of it is what the program runs, but for the model: that one knows nothing but its pictures, and finds what it
//! needs by the colours in them.
//!
//! `DARDO_MAC=1 cargo test -p dardo-mac --test behind`, and with `DARDO_ONLY="a page,last window"` only what has one of
//! these in its name. What is done in the chat needs `opens an app` before it: a chat that opens says so too, and then
//! the line has done more than it was asked.
//!
//! It needs the permissions of the app, for the terminal that runs it. A window of its own covers the screen and has the
//! keys meanwhile, and as soon as somebody touches the mouse or the keyboard all of it closes.

#[cfg(not(target_os = "macos"))]
fn main() {}

#[cfg(target_os = "macos")]
mod chat;
#[cfg(target_os = "macos")]
mod guard;
#[cfg(target_os = "macos")]
mod model;
#[cfg(target_os = "macos")]
mod page;
#[cfg(target_os = "macos")]
mod run;
#[cfg(target_os = "macos")]
mod theirs;

/// The very ones of the program.
#[cfg(target_os = "macos")]
#[allow(dead_code, unused_imports, reason = "for its own tests")]
#[path = "../../src/brains.rs"]
mod brains;
#[cfg(target_os = "macos")]
#[allow(unused_imports)]
#[path = "../../src/diary.rs"]
mod diary;
#[cfg(target_os = "macos")]
#[allow(unused_imports)]
#[path = "../../src/mac.rs"]
mod mac;
#[cfg(target_os = "macos")]
#[allow(dead_code, unused_imports, reason = "for its own tests")]
#[path = "../../src/ollama.rs"]
mod ollama;
#[cfg(target_os = "macos")]
#[allow(dead_code, unused_imports, reason = "for its own tests")]
#[path = "../../src/providers.rs"]
mod providers;

#[cfg(target_os = "macos")]
fn main() {
    if chat::is_it() {
        chat::show();
    } else if std::env::args().any(|arg| arg == theirs::ARGUMENT) {
        theirs::show();
    } else {
        dardo_system::testing::on_this_mac(
            "a window of ours has the screen and the keys for a minute",
            run::try_all,
        );
    }
}
