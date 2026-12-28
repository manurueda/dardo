//! Whom they talk to when a program uses a microphone, if it is anybody.

use std::ffi::OsStr;
use std::fmt;
use std::path::Path;

/// macOS keeps these open by itself, and nobody talks to anybody then: they
/// wait for "Hey Siri" and for the words of Voice Control, keep the last
/// seconds of sound, and notice that somebody talks. The last one is only the
/// level in the sound settings, where Dardo goes for whoever asks for
/// another microphone.
const NOBODY: [&str; 6] = [
    "corespeechd",
    "corespeechd_system",
    "com.apple.SpeechRecognitionCore.speechrecognitiond",
    "historicalaudiod",
    "micactivityd",
    "Sound.appex/Contents/MacOS/Sound",
];

/// As [`NOBODY`], of Windows. The first waits for the word that wakes an assistant: for
/// Microsoft the one that hears Cortana is the "Speech Runtime Executable". The second is
/// Voice Access, which waits for its commands. The last is the settings. They show how loud
/// a microphone is, and Windows knows that only of one that somebody has open.
#[cfg(any(windows, test))]
const NOBODY_ON_WINDOWS: [&str; 3] = ["SpeechRuntime.exe", "VoiceAccess.exe", "SystemSettings.exe"];

/// Edge shows the pages that other apps are made of, such as those of WhatsApp, and hears
/// for them.
#[cfg(any(windows, test))]
const PAGES: &str = "msedgewebview2.exe";

/// Where Xcode has the phones that it simulates. An app that is tried there
/// opens a microphone again and again, and nobody is on a call.
const PHONES: [&str; 2] = ["CoreSimulator", "XCTestDevices"];

/// The calls of FaceTime and of the iPhone. They go on without their app.
const CALLS: [&str; 2] = ["avconferenced", "callservicesd"];

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Whom {
    /// By the name that they know.
    App(String),
    /// Who has no name for them.
    SomeApp,
    Call,
}

/// For the diary.
impl fmt::Display for Whom {
    fn fmt(&self, to: &mut fmt::Formatter<'_>) -> fmt::Result {
        to.write_str(match self {
            Whom::App(name) => name,
            Whom::SomeApp => "Another app",
            Whom::Call => "A call",
        })
    }
}

/// `program`: the file of it. `owner`: that of the program it works for, which may
/// be the same one. `name`: what an app calls itself.
pub fn whom(program: &Path, owner: &Path, name: impl FnOnce(&Path) -> Option<String>) -> Option<Whom> {
    let is_one_of = |files: &[&str]| files.iter().any(|file| program.ends_with(file));
    let is_tried = program
        .iter()
        .any(|folder| PHONES.iter().any(|phones| folder == *phones));
    if is_tried || is_one_of(&NOBODY) {
        return None;
    }
    if is_one_of(&CALLS) {
        return Some(Whom::Call);
    }
    // A helper has an app of its own inside the one that they know.
    let is_app = |path: &&Path| path.extension() == Some(OsStr::new("app"));
    let app = owner.ancestors().filter(is_app).last();
    let file = |app: &Path| Some(app.file_stem()?.to_string_lossy().into_owned());
    let name = app.and_then(|app| name(app).or_else(|| file(app)));
    Some(name.map_or(Whom::SomeApp, Whom::App))
}

/// As [`whom`], on Windows. `program`: the file of it. `name`: what that says of itself.
#[cfg(any(windows, test))]
pub fn whom_on_windows(program: &str, name: impl FnOnce(&str) -> Option<String>) -> Option<Whom> {
    let file = file_on_windows(program);
    if NOBODY_ON_WINDOWS.iter().any(|nobody| file.eq_ignore_ascii_case(nobody)) {
        return None;
    }
    let says = name(program).map(|name| name.trim().to_owned());
    let stem = || file.rsplit_once('.').map_or(file, |(stem, _)| stem).to_owned();
    Some(Whom::App(says.filter(|name| !name.is_empty()).unwrap_or_else(stem)))
}

/// Whether nobody knows it, but only the program that started it.
#[cfg(any(windows, test))]
pub fn hears_for_another(program: &str) -> bool {
    file_on_windows(program).eq_ignore_ascii_case(PAGES)
}

/// Where this is tested, a path may be written in another way.
#[cfg(any(windows, test))]
fn file_on_windows(program: &str) -> &str {
    program.rsplit('\\').next().unwrap_or(program)
}

/// Libraries that sign with their own name for the app that uses them. Its
/// program has one that the user knows better.
#[cfg(any(target_os = "linux", test))]
const LIBRARIES: [&str; 3] = ["Chromium", "WEBRTC VoiceEngine", "ZOOM VoiceEngine"];

/// Who takes the sound of a microphone, by what PipeWire `says` of their
/// stream. `own`: the number of this program. `None`: it is this one, or
/// nobody.
#[cfg(any(target_os = "linux", test))]
pub fn whom_on_linux<'a>(says: impl Fn(&str) -> Option<&'a str>, own: u32) -> Option<Whom> {
    let is_own = says("application.process.id").is_some_and(|id| id == own.to_string());
    // Only its level, as every sound settings show it.
    let is_a_level = says("stream.monitor") == Some("true");
    // It gives what it takes to others, without the noise for example, and
    // those are told.
    let is_a_filter = says("node.link-group").is_some();
    if is_own || is_a_level || is_a_filter {
        return None;
    }
    let name = says("application.name").map(|name| name.strip_suffix(" input").unwrap_or(name));
    let name = match name {
        Some(library) if LIBRARIES.contains(&library) => says("application.process.binary").or(name),
        // "PipeWire ALSA [audacity]".
        Some(through) => through
            .strip_suffix(']')
            .and_then(|name| Some(name.split_once(" [")?.1))
            .or(name),
        None => says("node.name"),
    };
    Some(name.map_or(Whom::SomeApp, |name| Whom::App(name.into())))
}

#[cfg(test)]
mod tests {
    use super::*;

    const CHROME: &str = "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome";
    const HELPER: &str = "/Applications/Google Chrome.app/Contents/Frameworks/Google Chrome Framework.framework/\
                          Versions/1.2/Helpers/Google Chrome Helper.app/Contents/MacOS/Google Chrome Helper";
    const WEB_PAGES: &str = "/System/Library/Frameworks/WebKit.framework/Versions/A/XPCServices/\
                             com.apple.WebKit.GPU.xpc/Contents/MacOS/com.apple.WebKit.GPU";

    /// Zoom is the one whose file has another name.
    fn whom(program: &str, owner: &str) -> Option<Whom> {
        let name = |app: &Path| app.ends_with("zoom.us.app").then(|| "Zoom".into());
        super::whom(Path::new(program), Path::new(owner), name)
    }

    #[test]
    fn it_is_the_app_that_they_know() {
        for (program, owner, name) in [
            (CHROME, CHROME, "Google Chrome"),
            (HELPER, CHROME, "Google Chrome"),
            (HELPER, HELPER, "Google Chrome"),
            (
                WEB_PAGES,
                "/System/Applications/Safari.app/Contents/MacOS/Safari",
                "Safari",
            ),
            (
                "/opt/homebrew/bin/sox",
                "/System/Applications/Utilities/Terminal.app/Contents/MacOS/Terminal",
                "Terminal",
            ),
        ] {
            assert_eq!(whom(program, owner), Some(Whom::App(name.into())), "{program}");
        }
        let zoom = "/Applications/zoom.us.app/Contents/MacOS/zoom.us";
        assert_eq!(whom(zoom, zoom), Some(Whom::App("Zoom".into())));
    }

    #[test]
    fn what_has_no_app_is_a_call_or_another_app() {
        for (program, who) in [
            ("/usr/libexec/avconferenced", Whom::Call),
            (
                "/System/Library/PrivateFrameworks/TelephonyUtilities.framework/callservicesd",
                Whom::Call,
            ),
            ("/usr/libexec/replayd", Whom::SomeApp),
            (WEB_PAGES, Whom::SomeApp),
        ] {
            assert_eq!(whom(program, program), Some(who), "{program}");
        }
    }

    #[test]
    fn what_macos_hears_by_itself_is_nobody() {
        for program in [
            "/System/Library/PrivateFrameworks/CoreSpeech.framework/corespeechd",
            "/System/Library/PrivateFrameworks/CoreSpeech.framework/corespeechd_system",
            "/System/Library/PrivateFrameworks/SpeechRecognitionCore.framework/XPCServices/\
             com.apple.SpeechRecognitionCore.speechrecognitiond.xpc/Contents/MacOS/\
             com.apple.SpeechRecognitionCore.speechrecognitiond",
            "/usr/libexec/historicalaudiod",
            "/usr/libexec/micactivityd",
            "/System/Library/ExtensionKit/Extensions/Sound.appex/Contents/MacOS/Sound",
        ] {
            assert_eq!(whom(program, program), None, "{program}");
        }
        let own = "/Applications/Sound.app/Contents/MacOS/Sound";
        assert_eq!(whom(own, own), Some(Whom::App("Sound".into())), "that is an app");
    }

    fn on_linux(says: &[(&str, &'static str)]) -> Option<Whom> {
        let says = |key: &str| says.iter().find(|(known, _)| *known == key).map(|(_, value)| *value);
        whom_on_linux(says, 77)
    }

    #[test]
    fn on_linux_it_is_the_app_that_they_know() {
        for (called, program, name) in [
            ("Firefox", "firefox", "Firefox"),
            ("Google Chrome input", "chrome", "Google Chrome"),
            // What is made with Electron calls itself by its libraries.
            ("Chromium input", "slack", "slack"),
            ("WEBRTC VoiceEngine", "Discord", "Discord"),
            ("ZOOM VoiceEngine", "zoom", "zoom"),
            ("PipeWire ALSA [audacity]", "audacity", "audacity"),
        ] {
            let all = [("application.name", called), ("application.process.binary", program)];
            assert_eq!(on_linux(&all), Some(Whom::App(name.into())), "{called}");
        }
        assert_eq!(
            on_linux(&[("node.name", "pw-record")]),
            Some(Whom::App("pw-record".into()))
        );
        assert_eq!(on_linux(&[]), Some(Whom::SomeApp));
    }

    #[test]
    fn on_linux_dardo_itself_a_level_and_a_filter_are_nobody() {
        let name = ("application.name", "Dardo");
        assert_eq!(on_linux(&[name, ("application.process.id", "77")]), None);
        let another = on_linux(&[name, ("application.process.id", "78")]);
        assert_eq!(another, Some(Whom::App("Dardo".into())), "only one of them can listen");
        for nobody in [("stream.monitor", "true"), ("node.link-group", "echo-cancel-1")] {
            assert_eq!(
                on_linux(&[("application.name", "PulseAudio Volume Control"), nobody]),
                None
            );
        }
    }

    #[test]
    fn on_windows_it_is_what_the_file_says_of_itself() {
        let zoom = r"C:\Users\ana\AppData\Roaming\Zoom\bin\Zoom.exe";
        let who = |says: Option<&str>| whom_on_windows(zoom, |_| says.map(String::from));
        assert_eq!(who(Some("Zoom Meetings")), Some(Whom::App("Zoom Meetings".into())));
        for nothing in [None, Some(""), Some(" ")] {
            assert_eq!(who(nothing), Some(Whom::App("Zoom".into())), "{nothing:?}");
        }
    }

    #[test]
    fn what_windows_hears_by_itself_is_nobody() {
        for program in [
            r"C:\Windows\System32\Speech_OneCore\common\SpeechRuntime.exe",
            r"C:\Windows\System32\VoiceAccess.exe",
            r"C:\WINDOWS\ImmersiveControlPanel\systemsettings.exe",
        ] {
            assert_eq!(whom_on_windows(program, |_| Some("Windows".into())), None, "{program}");
        }
    }

    #[test]
    fn a_page_in_an_app_hears_for_that_app() {
        let edge = r"C:\Program Files (x86)\Microsoft";
        assert!(hears_for_another(&format!(
            r"{edge}\EdgeWebView\Application\1.2\msedgewebview2.exe"
        )));
        assert!(!hears_for_another(&format!(r"{edge}\Edge\Application\msedge.exe")));
    }

    #[test]
    fn who_tries_an_app_for_a_phone_talks_to_nobody() {
        let app = "data/Containers/Bundle/Application/2F/Memos.app/Memos";
        for phone in ["CoreSimulator/Devices/7A", "XCTestDevices/7A"] {
            let program = format!("/Users/ana/Library/Developer/{phone}/{app}");
            assert_eq!(whom(&program, "/sbin/launchd_sim"), None, "{program}");
            assert_eq!(whom(&program, &program), None, "{program}");
        }
    }
}
