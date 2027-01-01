//! For measuring: who is asked before a "Pay 40 €" is pressed by its place, with real browsers and the whole program but for its model.
//! Nothing is paid: the pages are our own, and a server in this program hears each press.
#[cfg(not(target_os = "macos"))]
fn main() {}

#[cfg(target_os = "macos")]
mod eyes;
#[cfg(target_os = "macos")]
mod own;
#[cfg(target_os = "macos")]
mod page;
#[cfg(target_os = "macos")]
mod reads;
#[cfg(target_os = "macos")]
mod rest;
#[cfg(target_os = "macos")]
mod run;

#[cfg(target_os = "macos")]
#[allow(dead_code, reason = "for another test")]
#[path = "../behind/model.rs"]
mod model;
#[cfg(target_os = "macos")]
#[allow(dead_code, reason = "for another test")]
#[path = "../behind/theirs.rs"]
mod theirs;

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
    let arguments: Vec<String> = std::env::args().collect();
    if arguments.iter().any(|argument| argument == theirs::ARGUMENT) {
        theirs::show();
    } else if let Some(at) = arguments.iter().position(|argument| argument == own::ARGUMENT) {
        own::show(&arguments[at + 1]);
    } else if std::env::var_os("DARDO_MAC").is_none() {
        println!("left out: it presses buttons on this Mac (DARDO_MAC=1 runs it)");
    } else if std::env::var("PAYS_MODE").as_deref() == Ok("eyes") {
        apart(eyes::look);
    } else if std::env::var("PAYS_MODE").as_deref() == Ok("rest") {
        apart(rest::look);
    } else {
        run::try_all();
    }
}

/// Beside the main thread, whose loop hears which apps there are.
#[cfg(target_os = "macos")]
fn apart(look: fn()) {
    use objc2_foundation::{NSDate, NSRunLoop};
    objc2_app_kit::NSApplication::sharedApplication(objc2::MainThreadMarker::new().unwrap());
    let work = std::thread::spawn(look);
    while !work.is_finished() {
        NSRunLoop::mainRunLoop().runUntilDate(&NSDate::dateWithTimeIntervalSinceNow(0.01));
    }
    if let Err(why) = work.join() {
        std::panic::resume_unwind(why);
    }
}
