//! How often an app came to the front. macOS tells of it once, and nobody can ask for it afterwards.

use std::collections::BTreeMap;
use std::mem;
use std::ptr::NonNull;
use std::sync::{Mutex, MutexGuard, Once, PoisonError};

use block2::RcBlock;
use objc2_app_kit::{
    NSRunningApplication, NSWorkspace, NSWorkspaceApplicationKey, NSWorkspaceDidActivateApplicationNotification,
};
use objc2_foundation::NSNotification;

/// It counts from the first question on, and hears of an app while the main thread listens.
pub(crate) fn visits(app: i32) -> u32 {
    static LISTENS: Once = Once::new();
    LISTENS.call_once(listen);
    seen().get(&app).copied().unwrap_or_default()
}

fn seen() -> MutexGuard<'static, BTreeMap<i32, u32>> {
    static SEEN: Mutex<BTreeMap<i32, u32>> = Mutex::new(BTreeMap::new());
    SEEN.lock().unwrap_or_else(PoisonError::into_inner)
}

fn listen() {
    let came = RcBlock::new(|told: NonNull<NSNotification>| {
        // SAFETY: the one who calls holds it until this is through.
        let told = unsafe { told.as_ref() }.userInfo();
        // SAFETY: a constant of AppKit.
        let app = told.and_then(|told| told.objectForKey(unsafe { NSWorkspaceApplicationKey }));
        if let Some(app) = app.and_then(|app| app.downcast::<NSRunningApplication>().ok()) {
            *seen().entry(app.processIdentifier()).or_default() += 1;
        }
    });
    let center = NSWorkspace::sharedWorkspace().notificationCenter();
    // SAFETY: the block holds nothing, and any thread may run it.
    let observer = unsafe {
        let name = NSWorkspaceDidActivateApplicationNotification;
        center.addObserverForName_object_queue_usingBlock(Some(name), None, None, &came)
    };
    // It listens for as long as the program runs.
    mem::forget(observer);
}

#[cfg(test)]
mod tests {
    use objc2::runtime::AnyObject;
    use objc2_foundation::NSDictionary;

    use super::*;

    #[test]
    fn each_time_that_an_app_comes_to_the_front_counts() {
        let app = NSRunningApplication::currentApplication();
        let pid = app.processIdentifier();
        assert_eq!(visits(pid), 0);
        let center = NSWorkspace::sharedWorkspace().notificationCenter();
        for times in 1..3 {
            // SAFETY: as macOS says it, with that app under that name.
            unsafe {
                let told = NSDictionary::from_slices(&[NSWorkspaceApplicationKey], &[&**app as &AnyObject]);
                let name = NSWorkspaceDidActivateApplicationNotification;
                center.postNotificationName_object_userInfo(name, None, Some(told.cast_unchecked()));
            }
            assert_eq!((visits(pid), visits(1)), (times, 0));
        }
    }
}
