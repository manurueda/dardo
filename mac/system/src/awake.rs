//! Keeps the Mac from going to sleep by itself.

use std::ptr::NonNull;

use objc2_core_foundation::{CFRetained, CFString, CFType};

/// `kIOPMAssertPreventUserIdleSystemSleep` and `kIOPMAssertionLevelOn` of the headers of
/// macOS. The screen goes dark as always, and the Mac sleeps when the user wants it to.
const NOT_BY_ITSELF: &str = "PreventUserIdleSystemSleep";
const ON: u32 = 255;
/// `kIOPMACPowerKey`.
const PLUGGED_IN: &str = "AC Power";

/// For as long as somebody holds this.
pub struct Awake(u32);

impl Awake {
    /// `why`: macOS shows it to whoever asks what keeps the Mac awake. `None`: it runs
    /// on its battery, and sleeps as always.
    pub fn new(why: &str) -> Option<Awake> {
        let (kind, why) = (CFString::from_static_str(NOT_BY_ITSELF), CFString::from_str(why));
        let mut id = 0;
        // SAFETY: the two are strings, and `id` has room for a number.
        let went = is_plugged_in().then(|| unsafe { IOPMAssertionCreateWithName(&kind, ON, &why, &mut id) });
        (went == Some(0)).then_some(Awake(id))
    }
}

impl Drop for Awake {
    fn drop(&mut self) {
        // SAFETY: macOS gave this number, and nobody lets go of it twice.
        unsafe { IOPMAssertionRelease(self.0) };
    }
}

fn is_plugged_in() -> bool {
    // SAFETY: it takes nothing, and it is documented that the caller releases what it gives.
    let all = NonNull::new(unsafe { IOPSCopyPowerSourcesInfo() }).map(|all| unsafe { CFRetained::from_raw(all) });
    all.is_some_and(|all| {
        // SAFETY: `all` came from macOS for this, and lends the string for as long as it is there.
        let from = unsafe { IOPSGetProvidingPowerSourceType(&all).as_ref() };
        from.is_some_and(|from| from.to_string() == PLUGGED_IN)
    })
}

#[link(name = "IOKit", kind = "framework")]
unsafe extern "C" {
    fn IOPMAssertionCreateWithName(kind: &CFString, level: u32, name: &CFString, id: &mut u32) -> i32;
    fn IOPMAssertionRelease(id: u32) -> i32;
    fn IOPSCopyPowerSourcesInfo() -> *mut CFType;
    fn IOPSGetProvidingPowerSourceType(all: &CFType) -> *const CFString;
}

#[cfg(test)]
mod tests {
    use std::process::Command;

    use super::*;

    /// What macOS says of itself.
    fn says(what: &str) -> String {
        let said = Command::new("/usr/bin/pmset").args(["-g", what]).output().unwrap();
        String::from_utf8(said.stdout).unwrap()
    }

    #[test]
    fn it_stays_awake_while_somebody_holds_it_and_only_when_plugged_in() {
        let why = format!("A test of Dardo, {}", std::process::id());
        let is_held = || says("assertions").contains(&why);
        let awake = Awake::new(&why);
        assert_eq!(awake.is_some(), says("batt").contains("'AC Power'"));
        assert_eq!(is_held(), awake.is_some());
        drop(awake);
        assert!(!is_held());
    }
}
