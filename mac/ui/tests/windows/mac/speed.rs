//! How long the user waits, off the screen: for the layout, and until all of it
//! is painted.

use std::time::Instant;

use dardo_app::View;
use dardo_lines::itself::Part;
use dardo_stage::testing::texts_laid;
use dardo_ui::testing::host::Key;
use dardo_ui::testing::samples;
use objc2::MainThreadMarker;

use super::stage::Stage;

/// The first time, when AppKit makes everything, and one of the usual ones.
fn tell(what: &str, mut once: impl FnMut()) {
    let mut took = || {
        let start = Instant::now();
        once();
        start.elapsed()
    };
    let first = took();
    let mut next: Vec<_> = (0..50).map(|_| took()).collect();
    next.sort();
    println!(
        "{what}: {first:.1?} the first time, then {:.1?} ({:.1?} at most)",
        next[25], next[49]
    );
}

/// With all that the box can have.
fn used(who: &str) -> View {
    samples::paid_by(who, samples::recorded())
}

/// A new one, also when one is open.
fn open(stage: &Stage) {
    if !stage.app.shown().is_empty() {
        stage.hot_key(Key::Open);
    }
    stage.hot_key(Key::Open);
    stage.window().layoutIfNeeded();
}

/// macOS paints as much when a window opens.
fn paint(stage: &Stage) {
    let view = stage.window().contentView().expect("a window has one");
    let area = view.bounds();
    let picture = view.bitmapImageRepForCachingDisplayInRect(area).expect("it has a size");
    view.cacheDisplayInRect_toBitmapImageRep(area, &picture);
}

/// To lay out its words takes as long as much of the rest.
pub fn what_the_box_says_is_laid_out_once(mtm: MainThreadMarker) {
    let stage = Stage::new(used("grace@example.com"), mtm);
    let laid = || {
        let before = texts_laid();
        open(&stage);
        paint(&stage);
        texts_laid() - before
    };
    assert!(laid() > 0, "no test before this one wrote that address");
    assert_eq!(laid(), 0, "it opens again");
}

/// They may have deleted it all there.
pub fn what_a_window_says_is_kept_while_it_is_open(mtm: MainThreadMarker) {
    let stage = Stage::new(samples::ready(), mtm);
    let laid = || {
        let before = texts_laid();
        paint(&stage);
        texts_laid() - before
    };
    stage.ask(Part::History, true);
    laid();
    let again = laid();
    stage.close();
    assert!(laid() > again, "nothing was left of it");
}

pub fn how_long_the_box_takes_to_open(mtm: MainThreadMarker) {
    let start = Instant::now();
    let stage = Stage::new(samples::ready(), mtm);
    println!("the app: {:.1?}", start.elapsed());
    tell("the box opens", || open(&stage));
    let mut is_working = false;
    tell("the box shows what is new", || {
        is_working = !is_working;
        stage.app.hear(if is_working {
            samples::working()
        } else {
            samples::ready()
        });
        stage.window().layoutIfNeeded();
    });
    stage.app.hear(used("ana@example.com"));
    tell("the box opens and is painted", || {
        open(&stage);
        paint(&stage);
    });
}

pub fn how_long_a_long_history_takes_to_open(mtm: MainThreadMarker) {
    let stage = Stage::new(samples::busy(200), mtm);
    tell("200 in the history", || {
        stage.hot_key(Key::Open);
        stage.press("Book the dentist for Monday at 9:30, 15:03");
        stage.window().layoutIfNeeded();
        stage.close();
    });
}

/// The CPU time of the whole process, in two seconds with the box open.
pub fn what_runs_while_nothing_changes(mtm: MainThreadMarker) {
    let stage = Stage::new(samples::working(), mtm);
    stage.hot_key(Key::Open);
    stage.wait(0.5);
    let before = cpu();
    stage.wait(2.0);
    println!("in 2 s with the box open: {:.2} ms of CPU", (cpu() - before) * 1e3);
}

fn cpu() -> f64 {
    // SAFETY: there is room for what it writes.
    let usage = unsafe {
        let mut usage = std::mem::zeroed();
        libc::getrusage(libc::RUSAGE_SELF, &raw mut usage);
        usage
    };
    let seconds = |time: libc::timeval| time.tv_sec as f64 + f64::from(time.tv_usec) / 1e6;
    seconds(usage.ru_utime) + seconds(usage.ru_stime)
}
