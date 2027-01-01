//! The desk of this Mac.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};
use std::{process, ptr};

use objc2::rc::Retained;
use objc2::{ClassType, msg_send};
use objc2_app_kit::{
    NSApplicationActivationPolicy, NSRunningApplication, NSWindow, NSWorkspace, NSWorkspaceOpenConfiguration,
};
use objc2_core_foundation::{CFBoolean, CFDictionary, CFNumber, CFRetained, CFString, CFType, CGRect, ConcreteType};
use objc2_core_graphics::{
    CGDisplayBounds, CGDisplayCopyDisplayMode, CGDisplayMode, CGEvent, CGEventSource, CGEventSourceStateID,
    CGEventType, CGGetActiveDisplayList, CGMainDisplayID, CGRectMakeWithDictionaryRepresentation,
    CGSessionCopyCurrentDictionary, CGWindowListCopyWindowInfo, CGWindowListOption, kCGWindowAlpha, kCGWindowBounds,
    kCGWindowLayer, kCGWindowNumber, kCGWindowOwnerName, kCGWindowOwnerPID,
};
use objc2_foundation::{NSArray, NSPoint, NSString, NSURL};

use crate::ax::Node;
use crate::desk::{App, Desk, Window};
use crate::element::{Answer, Attribute, Element, Handle, Unanswered};
use crate::ours::Ours;
use crate::place::{Display, Point, Rect};
use crate::process::Process;
use crate::visits::visits;

/// How long an app that is only one of many may take to answer about one of
/// its elements.
const GLANCE: Duration = Duration::from_millis(200);

/// Asked about a page for the first time, Firefox has the names on it after this
/// long, also of one with 10,000 rows. In front it took 0.1 s.
const READY: Duration = Duration::from_secs(2);

pub struct Mac;

/// How many times somebody clicked since the Mac started, in any app. It needs
/// no permission.
pub fn clicks() -> u32 {
    how_often(CGEventType::LeftMouseDown)
}

fn how_often(event: CGEventType) -> u32 {
    CGEventSource::counter_for_event_type(CGEventSourceStateID::HIDSystemState, event)
}

/// Opens an address where the user opens such ones: a page in their browser, or
/// a pane of System Settings. Whether macOS did.
pub fn browse(address: &str) -> bool {
    let address = NSURL::URLWithString(&NSString::from_str(address));
    address.is_some_and(|address| NSWorkspace::sharedWorkspace().openURL(&address))
}

/// The app that macOS knows by this id, such as `com.apple.Notes`, open or not. One that was only copied it may not know
/// yet: that one is at `place`.
fn app_of(id: &str, place: &str) -> Option<Retained<NSURL>> {
    let known = NSWorkspace::sharedWorkspace().URLForApplicationWithBundleIdentifier(&NSString::from_str(id));
    let copied = || {
        Path::new(place)
            .is_dir()
            .then(|| NSURL::fileURLWithPath(&NSString::from_str(place)))
    };
    known.or_else(copied)
}

pub fn has_app(id: &str, place: &str) -> bool {
    app_of(id, place).is_some()
}

/// It may still be starting.
fn runs(id: &str) -> bool {
    !NSRunningApplication::runningApplicationsWithBundleIdentifier(&NSString::from_str(id)).is_empty()
}

/// Opens it hidden: whatever they look at stays in front. One that runs is left alone, for it would show its window.
pub fn open_out_of_sight(id: &str, place: &str, arguments: &[&str]) {
    let Some(app) = app_of(id, place).filter(|_| !runs(id)) else {
        return;
    };
    let how = NSWorkspaceOpenConfiguration::configuration();
    how.setActivates(false);
    how.setHides(true);
    how.setAddsToRecentItems(false);
    let arguments: Vec<_> = arguments.iter().map(|one| NSString::from_str(one)).collect();
    how.setArguments(&NSArray::from_retained_slice(&arguments));
    let mac = NSWorkspace::sharedWorkspace();
    mac.openApplicationAtURL_configuration_completionHandler(&app, &how, None);
}

/// Whether the screen is locked: nobody sees what is on it.
pub fn is_locked() -> bool {
    let session = CGSessionCopyCurrentDictionary();
    // SAFETY: its keys are strings, and its values are some object.
    let session =
        session.map(|session| unsafe { CFRetained::cast_unchecked::<CFDictionary<CFString, CFType>>(session) });
    let locked = session.and_then(|session| session.get(&CFString::from_static_str("CGSSessionScreenIsLocked")));
    locked.is_some_and(|locked| locked.downcast_ref::<CFBoolean>().is_some_and(CFBoolean::as_bool))
}

/// Whether VoiceOver reads the screen to them now.
pub fn has_voice_over() -> bool {
    NSWorkspace::sharedWorkspace().isVoiceOverEnabled()
}

/// The root of an app's elements, for whoever waits at most that long for each of
/// its answers.
pub fn root_of(pid: i32, patience: Duration) -> Handle {
    let root = Arc::new(Node::app(pid).patient_throughout(patience.as_secs_f32()));
    match pid == process::id() as i32 {
        true => Arc::new(Ours::new(root, patience)),
        false => root,
    }
}

impl Desk for Mac {
    fn displays(&self) -> Vec<Display> {
        const MOST: u32 = 16;
        let mut ids = [0; MOST as usize];
        let mut count = 0;
        // SAFETY: there is room for as many as it is told.
        unsafe { CGGetActiveDisplayList(MOST, ids.as_mut_ptr(), &raw mut count) };
        let mut displays: Vec<_> = ids[..count.min(MOST) as usize].iter().map(|id| display(*id)).collect();
        displays.sort_by_key(|display| display.id != CGMainDisplayID());
        displays
    }

    fn pointer(&self) -> Point {
        let now = CGEvent::new(None);
        let at = CGEvent::location(now.as_deref());
        Point::new(at.x, at.y)
    }

    fn windows(&self) -> Vec<Window> {
        let shown = CGWindowListOption::OptionOnScreenOnly | CGWindowListOption::ExcludeDesktopElements;
        let Some(windows) = CGWindowListCopyWindowInfo(shown, 0) else {
            return Vec::new();
        };
        // SAFETY: it is documented as an array of dictionaries by name.
        let windows = unsafe { windows.cast_unchecked::<CFDictionary<CFString, CFType>>() };
        windows.iter().filter_map(|window| read_window(&window)).collect()
    }

    fn numbers(&self) -> Vec<u32> {
        let Some(windows) = CGWindowListCopyWindowInfo(CGWindowListOption::OptionAll, 0) else {
            return Vec::new();
        };
        // SAFETY: it is documented as an array of dictionaries by name.
        let windows = unsafe { windows.cast_unchecked::<CFDictionary<CFString, CFType>>() };
        windows.iter().filter_map(|window| number_of(&window)).collect()
    }

    fn hit(&self, at: Point) -> Option<u32> {
        // AppKit counts from the bottom of the main display, and finds none at all
        // before there is an `NSApplication`.
        let bottom = CGDisplayBounds(CGMainDisplayID()).size.height;
        let at = NSPoint::new(at.x, bottom - at.y);
        // SAFETY: it asks the window server about the windows of every app,
        // and touches none of this one, so any thread may ask.
        let number: isize =
            unsafe { msg_send![NSWindow::class(), windowNumberAtPoint: at, belowWindowWithWindowNumber: 0_isize] };
        u32::try_from(number).ok().filter(|number| *number > 0)
    }

    fn in_menu_bar(&self, at: Point) -> Option<i32> {
        Some(Node::whole_system().at(at)?.pid())
    }

    fn apps(&self) -> Vec<App> {
        let running = NSWorkspace::sharedWorkspace().runningApplications();
        running.iter().map(|app| describe(&app)).collect()
    }

    fn active(&self) -> Option<App> {
        let active = NSWorkspace::sharedWorkspace().frontmostApplication()?;
        Some(describe(&active))
    }

    fn typing(&self) -> Answer<i32> {
        match Node::whole_system().ask(&["AXFocusedApplication"]).remove(0)? {
            Some(Attribute::Element(app)) => Ok(Some(app.pid())),
            Some(_) => Err(Unanswered::Failed),
            None => Ok(None),
        }
    }

    fn types_in_secret(&self) -> bool {
        // SAFETY: it takes nothing, and answers from any thread.
        unsafe { IsSecureEventInputEnabled() != 0 }
    }

    fn touches(&self) -> u32 {
        let events = [
            CGEventType::KeyDown,
            CGEventType::LeftMouseDown,
            CGEventType::RightMouseDown,
            CGEventType::OtherMouseDown,
            CGEventType::ScrollWheel,
        ];
        events.into_iter().map(how_often).fold(0, u32::wrapping_add)
    }

    fn swipes(&self) -> u32 {
        // What the Dock hears of them. The headers have no name for it.
        how_often(CGEventType(30))
    }

    fn visits(&self, pid: i32) -> u32 {
        visits(pid)
    }

    fn process(&self, pid: i32) -> Option<Process> {
        Process::of(pid)
    }

    fn runs(&self, pid: i32) -> bool {
        // Of one of another user macOS says only the program file, and of one whose file is gone it
        // says everything else.
        Process::of(pid).is_some() || Process::program(pid).is_some()
    }

    fn elements(&self, pid: i32) -> Handle {
        root_of(pid, self.patience())
    }

    fn is_getting_ready(&self, pid: i32) -> bool {
        static ASKED: Mutex<BTreeMap<i32, Instant>> = Mutex::new(BTreeMap::new());
        let mut asked = ASKED.lock().unwrap_or_else(PoisonError::into_inner);
        asked.entry(pid).or_insert_with(Instant::now).elapsed() < READY
    }

    fn glance(&self, pid: i32) -> Handle {
        root_of(pid, GLANCE)
    }
}

fn display(id: u32) -> Display {
    let mode = CGDisplayCopyDisplayMode(id);
    let mode = mode.as_deref();
    let (points, pixels) = (CGDisplayMode::width(mode), CGDisplayMode::pixel_width(mode));
    Display {
        id,
        area: rect(CGDisplayBounds(id)),
        scale: match points {
            0 => 1.0,
            _ => pixels as f64 / points as f64,
        },
    }
}

fn rect(from: CGRect) -> Rect {
    Rect::new(from.origin.x, from.origin.y, from.size.width, from.size.height)
}

fn describe(app: &NSRunningApplication) -> App {
    let path = app.bundleURL().and_then(|url| url.to_file_path());
    let program = app.executableURL().and_then(|url| url.lastPathComponent());
    App {
        pid: app.processIdentifier(),
        name: app.localizedName().map(|name| name.to_string()).unwrap_or_default(),
        bundle: app.bundleIdentifier().map(|id| id.to_string()),
        path,
        program: program.map(|name| name.to_string()),
        in_dock: app.activationPolicy() == NSApplicationActivationPolicy::Regular,
    }
}

fn number_of(window: &CFDictionary<CFString, CFType>) -> Option<u32> {
    // SAFETY: a name of the system, there for as long as the program runs.
    let number = window.get(unsafe { kCGWindowNumber })?.downcast::<CFNumber>().ok()?;
    number.as_i64()?.try_into().ok()
}

fn read_window(window: &CFDictionary<CFString, CFType>) -> Option<Window> {
    fn of<T: ConcreteType>(window: &CFDictionary<CFString, CFType>, key: &CFString) -> Option<CFRetained<T>> {
        window.get(key)?.downcast().ok()
    }
    let number = |key| of::<CFNumber>(window, key);
    // SAFETY: names of the system, there for as long as the program runs.
    let (pid, layer, alpha, name, bounds) = unsafe {
        (
            number(kCGWindowOwnerPID)?,
            number(kCGWindowLayer)?,
            number(kCGWindowAlpha),
            of::<CFString>(window, kCGWindowOwnerName),
            of::<CFDictionary>(window, kCGWindowBounds)?,
        )
    };
    let mut area = CGRect::default();
    // SAFETY: `area` outlives the call.
    let has_area = unsafe { CGRectMakeWithDictionaryRepresentation(Some(&bounds), ptr::from_mut(&mut area)) };
    has_area.then(|| {
        Some(Window {
            id: number_of(window)?,
            pid: pid.as_i32()?,
            owner: name.map(|name| name.to_string()).unwrap_or_default(),
            layer: layer.as_i64()?,
            area: rect(area),
            alpha: alpha.and_then(|alpha| alpha.as_f64()).unwrap_or(1.0),
        })
    })?
}

#[link(name = "Carbon", kind = "framework")]
unsafe extern "C" {
    fn IsSecureEventInputEnabled() -> u8;
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::process::Command;

    use super::*;

    /// Some installers delete what they came from, and an app can be thrown away while it runs.
    #[test]
    fn what_runs_goes_on_without_its_file() {
        let folder = tempfile::tempdir().unwrap();
        let program = folder.path().join("sleep");
        fs::copy("/bin/sleep", &program).unwrap();
        let mut child = Command::new(&program).arg("9").spawn().unwrap();
        let pid = child.id() as i32;
        fs::remove_file(&program).unwrap();
        assert!(Mac.runs(pid));
        child.kill().unwrap();
        child.wait().unwrap();
        assert!(!Mac.runs(pid));
    }

    #[test]
    fn an_app_is_known_by_its_id() {
        assert!(runs("com.apple.finder") && !runs("com.example.nobody"));
        assert!(has_app("com.apple.finder", ""));
        let notes = "/System/Applications/Notes.app";
        for (place, is_there) in [(notes, true), ("/Applications/Nobody.app", false)] {
            assert_eq!(has_app("com.example.nobody", place), is_there, "{place}");
        }
    }
}
