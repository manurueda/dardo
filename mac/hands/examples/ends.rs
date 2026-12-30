//! What is at work on this Mac and ends by itself, for a trial with real apps:
//!
//! ```text
//! ends                how many there are of each kind
//! ends "cargo test"   follows those of that name, each until it is over
//! ```
//!
//! Each line begins with the time, in seconds since 1970. It writes the name of
//! nothing but what it was asked for, and at the end how much it has cost.

#[cfg(not(target_os = "macos"))]
fn main() {}

#[cfg(target_os = "macos")]
fn main() {
    use std::sync::Arc;
    use std::sync::mpsc::channel;
    use std::time::Instant;

    use dardo_ends::pick::{Meant, Said, meant};
    use dardo_hands::{at_work, follow};
    use dardo_protocol::ends::{Sign, WorkKind, Works};
    use dardo_system::{Desk, Mac, Programs};

    let name = std::env::args().nth(1).unwrap_or_default();
    let desk: Arc<dyn Desk> = Arc::new(Mac);
    let began = Instant::now();
    let Works { all, silent } = at_work(&*desk, &Programs, &name);
    let took = began.elapsed().as_millis();
    let count = |kind| all.iter().filter(|one| one.kind == kind).count();
    let [downloads, commands, others] = [WorkKind::Download, WorkKind::Command, WorkKind::Other].map(count);
    says(&format!(
        "{downloads} downloads, {commands} commands, {others} others, {} apps silent, after {took} ms",
        silent.len()
    ));
    if name.is_empty() {
        return;
    }
    let said = Said {
        kind: None,
        name: Some(&name),
        app: None,
    };
    let these = match meant(&all, said) {
        Meant::One(one) => vec![one],
        Meant::Several(several) => several,
        Meant::None => vec![],
    };
    let (told, heard) = channel();
    let mut follows = vec![];
    for (n, one) in these.iter().enumerate() {
        let app = one.app.as_deref().unwrap_or("no app");
        let (near, endless) = (one.near, one.endless);
        says(&format!(
            "{n} is {:?} in {app}, near: {near:?}, endless: {endless}",
            one.name
        ));
        let told = told.clone();
        let tell = move |sign, is_behind, _| {
            let _ = told.send((n, sign, is_behind));
        };
        follows.push(follow(desk.clone(), Arc::new(Programs), &one.thing, tell));
    }
    drop(told);
    let (began, before) = (Instant::now(), worked());
    // Each lets go of its end of the line once it is over.
    for (n, sign, is_behind) in heard {
        let behind = if is_behind { ", behind another tab" } else { "" };
        says(&format!("{n}: {}{behind}", sign_name(sign)));
    }
    let (cost, lasted) = (worked() - before, began.elapsed().as_secs_f64());
    says(&format!(
        "{cost:.3} s of work in {lasted:.1} s: {:.2} %",
        100.0 * cost / lasted.max(0.001)
    ));

    fn sign_name(sign: Sign) -> String {
        format!("{sign:?}").to_lowercase()
    }
}

#[cfg(target_os = "macos")]
fn says(what: &str) {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    println!("{:.3} {what}", now.unwrap_or_default().as_secs_f64());
}

/// So many seconds a core has worked for this program.
#[cfg(target_os = "macos")]
fn worked() -> f64 {
    // SAFETY: a struct of numbers, for which all zeros is a value.
    let mut used: libc::rusage = unsafe { std::mem::zeroed() };
    // SAFETY: `used` has room for what it writes.
    unsafe { libc::getrusage(libc::RUSAGE_SELF, &raw mut used) };
    let seconds = |time: libc::timeval| time.tv_sec as f64 + f64::from(time.tv_usec) / 1e6;
    seconds(used.ru_utime) + seconds(used.ru_stime)
}
