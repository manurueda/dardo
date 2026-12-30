//! What macOS draws around a window, in the shape of what it finds in it: a
//! shadow, and a line on its edge.

use std::time::{Duration, Instant};
use std::{mem, thread};

use dardo_system::is_locked;
use dardo_ui::testing::host::*;
use dardo_ui::testing::samples;
use objc2::runtime::{AnyObject, Bool, Imp, Sel};
use objc2::{AnyThread, ClassType, MainThreadMarker, sel};
use objc2_app_kit::{
    NSAppearance, NSAppearanceCustomization, NSAppearanceNameAqua, NSAppearanceNameDarkAqua, NSBitmapImageRep,
    NSScreen, NSWindow, NSWindowAnimationBehavior,
};
use objc2_core_graphics::{CGRectNull, CGWindowImageOption, CGWindowListOption};
use objc2_foundation::{NSPoint, NSRect, NSSize};
use objc2_quartz_core::CATransaction;

use super::stage::{Mac, Stage, rect};

pub fn the_line_around_the_box_follows_its_corners(mtm: MainThreadMarker) {
    if is_locked() {
        return println!("left out: the screen is locked, and no app shows what is in its windows");
    }
    as_if_they_were_at_it(|| {
        // SAFETY: constants of AppKit.
        for look in unsafe { [NSAppearanceNameDarkAqua, NSAppearanceNameAqua] } {
            let stage = Stage::on(beside_the_displays(mtm), samples::ready(), mtm);
            stage.hot_key(Key::Open);
            let window = stage.window();
            window.setAppearance(NSAppearance::appearanceNamed(look).as_deref());
            window.orderFrontRegardless();
            for (what, view) in [
                ("opens", samples::ready()),
                ("grows", samples::broken()),
                ("shrinks", samples::ready()),
            ] {
                stage.app.hear(view);
                has_only_a_shadow(&window, &format!("{look}, as it {what}"));
            }
            window.orderOut(None);
        }
    });
}

pub fn the_line_around_the_settings_follows_their_corners(mtm: MainThreadMarker) {
    if is_locked() {
        return println!("left out: the screen is locked, and no app shows what is in its windows");
    }
    let test = || {
        // SAFETY: constants of AppKit.
        for look in unsafe { [NSAppearanceNameDarkAqua, NSAppearanceNameAqua] } {
            let mac = beside_the_displays(mtm);
            let there = NSPoint::new(mac.display.frame.mid().x, 100.0);
            let stage = Stage::on(mac, samples::ready(), mtm);
            stage.hot_key(Key::Open);
            stage.press("See options");
            let window = stage.window();
            // macOS lets a window with a title grow as it opens, and it is smaller until then.
            window.setAnimationBehavior(NSWindowAnimationBehavior::None);
            window.setAppearance(NSAppearance::appearanceNamed(look).as_deref());
            window.setFrameOrigin(there);
            window.orderFrontRegardless();
            for (what, by) in [("opens", 0.0), ("grows", 100.0), ("shrinks", -100.0)] {
                let NSSize { width, height } = window.frame().size;
                let size = NSSize::new(width, height + by);
                window.setFrame_display(NSRect::new(there, size), true);
                assert_eq!(window.frame().origin, there, "nobody sees it");
                has_only_a_shadow(&window, &format!("{look}, as it {what}"));
            }
            window.orderOut(None);
        }
    };
    as_if_they_were_at_it(|| where_one_puts_them(test));
}

/// It gets denser towards the window, and a line would stand out. That of macOS 15
/// is uneven by three of 255.
fn has_only_a_shadow(window: &NSWindow, when: &str) {
    const UNEVEN: f64 = 3.5 / 255.0;
    for way in ways_in(window) {
        let is_line = way.windows(2).any(|two| two[1] < two[0] - UNEVEN);
        assert!(!is_line, "{when}: {way:?}");
    }
}

/// Glass of macOS asks whether they are at its window, and has a shadow of its
/// own then. They are at another one.
fn as_if_they_were_at_it(test: impl FnOnce()) {
    extern "C-unwind" fn yes(_: &AnyObject, _: Sel) -> Bool {
        Bool::YES
    }
    let asked = NSWindow::class().instance_method(sel!(hasKeyAppearance));
    let asked = asked.expect("a window can be asked");
    // SAFETY: it takes nothing and answers with a BOOL, as `yes` does.
    let own = unsafe {
        let yes: Imp = mem::transmute(yes as extern "C-unwind" fn(&AnyObject, Sel) -> Bool);
        asked.set_implementation(yes)
    };
    test();
    // SAFETY: it is what was there.
    unsafe { asked.set_implementation(own) };
}

/// macOS would bring a window with a title to a display, where somebody sees it.
pub fn where_one_puts_them(test: impl FnOnce()) {
    extern "C-unwind" fn stays(_: &AnyObject, _: Sel, frame: NSRect, _: *const AnyObject) -> NSRect {
        frame
    }
    let puts = NSWindow::class().instance_method(sel!(constrainFrameRect:toScreen:));
    let puts = puts.expect("a window has its place");
    // SAFETY: it takes and gives what `stays` does.
    let own = unsafe {
        let stays: Imp =
            mem::transmute(stays as extern "C-unwind" fn(&AnyObject, Sel, NSRect, *const AnyObject) -> NSRect);
        puts.set_implementation(stays)
    };
    test();
    // SAFETY: it is what was there.
    unsafe { puts.set_implementation(own) };
}

/// A Mac with a display that is not there, to the right of those that are.
pub fn beside_the_displays(mtm: MainThreadMarker) -> Mac {
    let ends = NSScreen::screens(mtm).into_iter().map(|screen| screen.frame().max().x);
    let area = rect(ends.fold(0.0, f64::max) + 1000.0, 0.0, 1920.0, 1080.0);
    Mac {
        display: Display {
            frame: area,
            visible: area,
            notch: None,
        },
        ..Mac::default()
    }
}

/// How long macOS may take to draw what has changed.
const PATIENCE: Duration = Duration::from_secs(5);

/// From outside of each corner into the window: how much there is in each pixel.
fn ways_in(window: &NSWindow) -> [Vec<f64>; 4] {
    // Then the next picture has all that has changed. On a slow Mac it is a later one.
    CATransaction::flush();
    let start = Instant::now();
    loop {
        match ways_in_its_picture(window) {
            Ok(ways) => return ways,
            Err(why) if start.elapsed() >= PATIENCE => panic!("{why}"),
            Err(_) => thread::sleep(Duration::from_millis(20)),
        }
    }
}

/// `Err`: the picture does not have the box as it is now.
fn ways_in_its_picture(window: &NSWindow) -> Result<[Vec<f64>; 4], String> {
    // SAFETY: a constant of CoreGraphics. With it the picture is as large as
    // the window with what is around it.
    #[expect(deprecated, reason = "ScreenCaptureKit finds no window beside the displays")]
    let image = objc2_core_graphics::CGWindowListCreateImage(
        unsafe { CGRectNull },
        CGWindowListOption::OptionIncludingWindow,
        window.windowNumber() as u32,
        CGWindowImageOption::BestResolution,
    );
    let image = image.expect("macOS shows it");
    let picture = NSBitmapImageRep::initWithCGImage(NSBitmapImageRep::alloc(), &image);
    let ink = |x, y| picture.colorAtX_y(x, y).map_or(0.0, |color| color.alphaComponent());
    let (wide, high) = (picture.pixelsWide(), picture.pixelsHigh());
    let across: Vec<isize> = (0..wide).filter(|x| ink(*x, high / 2) > 0.98).collect();
    let down: Vec<isize> = (0..high).filter(|y| ink(wide / 2, *y) > 0.98).collect();
    let ([left, .., right], [top, .., bottom]) = (&across[..], &down[..]) else {
        return Err(format!("the window is not in its picture of {wide} by {high}"));
    };
    let height = window.frame().size.height * window.backingScaleFactor();
    if ((bottom - top) as f64 - height).abs() >= 3.0 {
        return Err(format!(
            "it is {} high in its picture, and {height} it should be",
            bottom - top
        ));
    }
    Ok([
        (left, 1, top, 1),
        (right, -1, top, 1),
        (left, 1, bottom, -1),
        (right, -1, bottom, -1),
    ]
    .map(|(x, right, y, down)| (-6..24).map(|step| ink(x + step * right, y + step * down)).collect()))
}
