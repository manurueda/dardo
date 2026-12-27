//! The icon of an app, as macOS shows it everywhere.

use std::cell::RefCell;
use std::collections::BTreeMap;

use objc2::rc::Retained;
use objc2_app_kit::{NSImage, NSWorkspace};
use objc2_foundation::NSString;

/// `app`: its name. `None`: there is none of that name here. Only the main thread asks for it.
pub fn icon_of(app: &str) -> Option<Retained<NSImage>> {
    thread_local! {
        /// It is drawn many times, and looked for once.
        static FOUND: RefCell<BTreeMap<String, Retained<NSImage>>> = const { RefCell::new(BTreeMap::new()) };
    }
    let known = FOUND.with_borrow(|found| found.get(app).cloned());
    known.or_else(|| {
        let new = look_for(app)?;
        FOUND.with_borrow_mut(|found| found.insert(app.to_owned(), new.clone()));
        Some(new)
    })
}

fn look_for(app: &str) -> Option<Retained<NSImage>> {
    let mac = NSWorkspace::sharedWorkspace();
    let name = NSString::from_str(app);
    // In their language it is called so only while it runs.
    let running = mac.runningApplications();
    let its = running
        .iter()
        .find(|one| one.localizedName().is_some_and(|its| *its == *name));
    its.and_then(|its| its.icon()).or_else(|| {
        // What came in its place wants the name that programs have for it.
        #[allow(deprecated)]
        let path = mac.fullPathForApplication(&name)?;
        Some(mac.iconForFile(&path))
    })
}
