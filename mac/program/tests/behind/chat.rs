//! A chat in which nobody answers: an app of its own, as any other in the Dock. It writes into a file what happens in it,
//! and changes the colour of its lamp each time.

use std::cell::{Cell, OnceCell, RefCell};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::thread;
use std::time::{Duration, Instant};

use block2::RcBlock;
use dardo_system::testing::later;
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, NSObject, Sel};
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, Message, class, define_class, msg_send, sel};
use objc2_app_kit::{
    NSAccessibility, NSApplication, NSApplicationActivationPolicy, NSBackingStoreType, NSButton, NSColor, NSEvent,
    NSMenu, NSMenuItem, NSTextField, NSView, NSWindow, NSWindowStyleMask,
};
use objc2_foundation::{NSObjectProtocol, NSPoint, NSRect, NSSize, NSString, NSURL, NSUserDefaults, ns_string};

use crate::model::Colour;

pub const NAME: &str = "Theo Chat";
const ID: &str = "org.example.theo-chat";
/// What the test types: a text is there once all of it is.
pub const HELLO: &str = "Hello Theo";
pub const GRACE: &str = "Hi Grace";
/// Of the patch that is dragged, in points.
pub const KNOB: f64 = 40.0;
const FAR: f64 = 100.0;
const SAID: &str = "said.txt";
const ASKS: &str = "asks-for-the-front";
const SAVED: &str = "untitled.txt";
const LIVES: Duration = Duration::from_secs(300);
const REGISTER: &str = "/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework\
                        /Support/lsregister";

/// Whether this program was opened as that app.
pub fn is_it() -> bool {
    std::env::current_exe().is_ok_and(|exe| exe.file_name().is_some_and(|name| name == NAME))
}

fn app(home: &Path) -> PathBuf {
    home.join("Applications").join(format!("{NAME}.app"))
}

/// The process that it runs as, in the apps of that home.
pub fn pid(home: &Path) -> Option<u32> {
    let said = fs::read_to_string(home.join("Applications").join(SAID)).ok()?;
    said.lines()
        .rev()
        .find_map(|line| line.strip_prefix("  runs as "))?
        .parse()
        .ok()
}

/// What macOS noted down of it goes, too: that there is such an app, and where its panel to save was.
pub fn forget(home: &Path) {
    run("/usr/bin/defaults", &["delete", ID]);
    run(REGISTER, &["-u", &app(home).to_string_lossy()]);
}

fn run(tool: &str, with: &[&str]) -> bool {
    Command::new(tool)
        .args(with)
        .output()
        .is_ok_and(|done| done.status.success())
}

/// It in the folder of apps of that home, for as long as the test lasts.
pub struct Chat(PathBuf);

impl Chat {
    pub fn install(home: &Path) -> Chat {
        let chat = Chat(home.into());
        let app = app(home);
        let contents = app.join("Contents");
        fs::create_dir_all(contents.join("MacOS")).unwrap();
        fs::copy(std::env::current_exe().unwrap(), contents.join("MacOS").join(NAME)).unwrap();
        let of = |key: &str, value: &str| format!("<key>{key}</key><string>{value}</string>");
        let info = [
            ("CFBundleExecutable", NAME),
            ("CFBundleIdentifier", ID),
            ("CFBundleName", NAME),
            ("CFBundlePackageType", "APPL"),
            ("CFBundleShortVersionString", "1.0"),
        ];
        let info: String = info.iter().map(|(key, value)| of(key, value)).collect();
        let info = format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?><plist version=\"1.0\"><dict>{info}\
             <key>NSHighResolutionCapable</key><true/></dict></plist>"
        );
        fs::write(contents.join("Info.plist"), info).unwrap();
        // macOS opens none that nobody signed, and asks about one that comes from the internet.
        let app = app.to_str().unwrap();
        assert!(run("/usr/bin/codesign", &["-f", "-s", "-", app]));
        assert!(
            run("/usr/bin/codesign", &["--verify", "--deep", "--strict", app]),
            "it is signed"
        );
        assert!(
            !run("/usr/bin/xattr", &["-p", "com.apple.quarantine", app]),
            "it is from here"
        );
        assert!(run(REGISTER, &["-f", app]));
        chat
    }

    /// macOS looks through an app before it runs for the first time, and takes the front for that. Those that people use
    /// have done so long ago. `None`: it does not open.
    pub fn opens_and_ends(&self, within: Duration) -> Option<()> {
        let start = Instant::now();
        assert!(run("/usr/bin/open", &["-g", "-a", app(&self.0).to_str().unwrap()]));
        while self.events().is_empty() {
            thread::sleep(Duration::from_millis(50));
            (start.elapsed() < within).then_some(())?;
        }
        self.ends();
        fs::remove_file(self.0.join("Applications").join(SAID)).ok()
    }

    /// Nothing has been done in it yet, and nothing was kept.
    pub fn begins_anew(&self) {
        self.ends();
        for name in [SAID, ASKS, SAVED] {
            // It may not have come to that.
            let _ = fs::remove_file(self.0.join("Applications").join(name));
        }
    }

    /// The next time it asks for the front when it opens, as many apps do.
    pub fn asks_for_the_front(&self) {
        self.ends();
        fs::write(self.0.join("Applications").join(ASKS), "").unwrap();
    }

    /// As a crash would end it. macOS says a moment later that it does not run any more.
    pub fn ends(&self) {
        let Some(pid) = pid(&self.0) else { return };
        run("/bin/kill", &["-9", &pid.to_string()]);
        while run("/bin/kill", &["-0", &pid.to_string()]) {
            thread::sleep(Duration::from_millis(20));
        }
    }

    /// Everything that it wrote down, also what is no more than on the way.
    pub fn log(&self) -> String {
        fs::read_to_string(self.0.join("Applications").join(SAID)).unwrap_or_default()
    }

    /// What has happened in it.
    pub fn events(&self) -> Vec<String> {
        self.log()
            .lines()
            .filter_map(|line| line.strip_prefix("+ "))
            .map(String::from)
            .collect()
    }

    pub fn saved(&self) -> Option<String> {
        fs::read_to_string(self.0.join("Applications").join(SAVED)).ok()
    }
}

impl Drop for Chat {
    fn drop(&mut self) {
        self.ends();
        forget(&self.0);
    }
}

/// One of its windows.
struct Talk {
    window: Retained<NSWindow>,
    lamp: Retained<NSView>,
    field: Retained<NSTextField>,
}

#[derive(Default)]
struct Inside {
    events: Cell<usize>,
    likes: Cell<usize>,
    talks: RefCell<Vec<Talk>>,
    /// What stands in each field, as it was last.
    texts: RefCell<Vec<String>>,
}

define_class!(
    // SAFETY: NSObject asks nothing of its subclasses.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[ivars = Inside]
    struct Acts;

    impl Acts {
        #[unsafe(method(like:))]
        fn like(&self, _: &NSButton) {
            self.ivars().likes.set(self.ivars().likes.get() + 1);
            self.happens(&format!("liked {}", self.ivars().likes.get()));
        }

        #[unsafe(method(send:))]
        fn send(&self, field: &NSTextField) {
            self.happens(&format!("sent {}", field.stringValue()));
            field.setStringValue(ns_string!(""));
        }

        #[unsafe(method(markRead:))]
        fn mark_read(&self, _: &NSMenuItem) {
            self.happens("read");
        }

        #[unsafe(method(newChat:))]
        fn new_chat(&self, _: &NSMenuItem) {
            self.window("Grace", 560.0);
            self.note("a second window");
        }

        #[unsafe(method(closeAll:))]
        fn close_all(&self, _: &NSMenuItem) {
            for talk in &*self.ivars().talks.borrow() {
                talk.window.close();
            }
            self.happens("closed");
        }

        #[unsafe(method(saveChat:))]
        fn save_chat(&self, _: &NSMenuItem) {
            self.asks_where();
        }
    }

    unsafe impl NSObjectProtocol for Acts {}
);

define_class!(
    // SAFETY: a view may have subclasses, and this one is not dropped in a way of its own.
    #[unsafe(super(NSView))]
    #[thread_kind = MainThreadOnly]
    #[ivars = (OnceCell<Retained<Acts>>, Cell<f64>)]
    struct Knob;

    impl Knob {
        /// An ordinary view leaves the first click to its window, and then a drag never comes to it while the app is
        /// behind. This one is of those that take it.
        #[unsafe(method(acceptsFirstMouse:))]
        fn accepts_first_mouse(&self, _: Option<&NSEvent>) -> bool {
            true
        }

        #[unsafe(method(mouseDown:))]
        fn mouse_down(&self, event: &NSEvent) {
            self.ivars().1.set(event.locationInWindow().x);
        }

        #[unsafe(method(mouseUp:))]
        fn mouse_up(&self, event: &NSEvent) {
            let far = event.locationInWindow().x - self.ivars().1.get();
            let Some(acts) = self.ivars().0.get() else { return };
            if far >= FAR {
                acts.happens("dragged");
            } else {
                acts.note(&format!("let go after {far}"));
            }
        }
    }
);

fn at(x: f64, y: f64, width: f64, height: f64) -> NSRect {
    NSRect::new(NSPoint::new(x, y), NSSize::new(width, height))
}

fn paint(view: &NSView, colour: Colour) {
    let [red, green, blue] = colour.rgb().map(|level| f64::from(level) / 255.0);
    let colour = NSColor::colorWithSRGBRed_green_blue_alpha(red, green, blue, 1.0);
    view.setWantsLayer(true);
    if let Some(layer) = view.layer() {
        layer.setBackgroundColor(Some(&colour.CGColor()));
    }
}

fn patch(place: NSRect, colour: Colour, main: MainThreadMarker) -> Retained<NSView> {
    let view = NSView::initWithFrame(NSView::alloc(main), place);
    paint(&view, colour);
    view
}

impl Acts {
    fn folder() -> PathBuf {
        let program = std::env::current_exe().unwrap();
        // Contents/MacOS/Theo Chat, in its bundle, in the folder of apps.
        program.ancestors().nth(4).unwrap().to_path_buf()
    }

    fn write(line: &str) {
        let file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(Self::folder().join(SAID));
        writeln!(file.unwrap(), "{line}").unwrap();
    }

    fn note(&self, line: &str) {
        Self::write(&format!("  {line}"));
    }

    fn happens(&self, line: &str) {
        let events = &self.ivars().events;
        events.set(events.get() + 1);
        for talk in &*self.ivars().talks.borrow() {
            paint(&talk.lamp, Colour::after(events.get()));
        }
        Self::write(&format!("+ {line}"));
    }

    fn window(&self, name: &str, x: f64) {
        let main = self.mtm();
        // SAFETY: an ordinary window, released once by `Retained`.
        let window = unsafe {
            let window = NSWindow::initWithContentRect_styleMask_backing_defer(
                NSWindow::alloc(main),
                at(x, 200.0, 440.0, 420.0),
                NSWindowStyleMask::Titled | NSWindowStyleMask::Closable | NSWindowStyleMask::Resizable,
                NSBackingStoreType::Buffered,
                false,
            );
            window.setReleasedWhenClosed(false);
            window
        };
        window.setTitle(&NSString::from_str(name));
        let content = window.contentView().unwrap();
        let lamp = patch(
            at(0.0, 300.0, 440.0, 120.0),
            Colour::after(self.ivars().events.get()),
            main,
        );
        content.addSubview(&lamp);
        content.addSubview(&patch(at(20.0, 20.0, 260.0, 64.0), Colour::Cyan, main));
        let field = NSTextField::textFieldWithString(ns_string!(""), main);
        field.setFrame(at(40.0, 40.0, 220.0, 24.0));
        field.setAccessibilityLabel(Some(ns_string!("Message")));
        content.addSubview(&field);
        if name == "Theo" {
            if let Some(cell) = field.cell() {
                cell.setSendsActionOnEndEditing(false);
            }
            let target: &AnyObject = self;
            // SAFETY: it has these methods, and lives as long as the app.
            let button = unsafe {
                field.setTarget(Some(target));
                field.setAction(Some(sel!(send:)));
                NSButton::buttonWithTitle_target_action(ns_string!("Like"), Some(target), Some(sel!(like:)), main)
            };
            content.addSubview(&patch(at(300.0, 20.0, 120.0, 64.0), Colour::Magenta, main));
            button.setFrame(at(320.0, 36.0, 80.0, 32.0));
            content.addSubview(&button);
            let knob = Knob::alloc(main).set_ivars((OnceCell::new(), Cell::new(0.0)));
            // SAFETY: a view is made with its frame.
            let knob: Retained<Knob> = unsafe { msg_send![super(knob), initWithFrame: at(40.0, 180.0, KNOB, KNOB)] };
            paint(&knob, Colour::Yellow);
            let _ = knob.ivars().0.set(self.retain());
            content.addSubview(&knob);
        }
        window.makeKeyAndOrderFront(None);
        window.makeFirstResponder(Some(&field));
        self.ivars().texts.borrow_mut().push(String::new());
        self.ivars().talks.borrow_mut().push(Talk { window, lamp, field });
    }

    /// Says what comes to stand in the fields, letter by letter.
    fn reads_along(&self) {
        let text = |talk: &Talk| talk.field.stringValue().to_string();
        let texts: Vec<_> = self.ivars().talks.borrow().iter().map(text).collect();
        for (n, text) in texts.into_iter().enumerate() {
            let before = std::mem::replace(&mut self.ivars().texts.borrow_mut()[n], text.clone());
            if before == text {
                continue;
            }
            self.note(&format!("field {n}: {text}"));
            if [HELLO, GRACE].get(n) == Some(&&*text) {
                self.happens(&format!("wrote {text}"));
            }
        }
    }

    /// As any other app does it: a sheet that asks for the name of the file.
    fn asks_where(&self) {
        let window = self.ivars().talks.borrow().first().map(|talk| talk.window.clone());
        let Some(window) = window else { return };
        let (acts, folder) = (self.retain(), NSString::from_str(&Self::folder().to_string_lossy()));
        // SAFETY: these are its methods, and the block takes what the answer is, a number.
        unsafe {
            let panel: Retained<NSWindow> = msg_send![class!(NSSavePanel), savePanel];
            let folder = NSURL::fileURLWithPath_isDirectory(&folder, true);
            let _: () = msg_send![&panel, setDirectoryURL: &*folder];
            let _: () = msg_send![&panel, setNameFieldStringValue: ns_string!("untitled")];
            let asked = panel.clone();
            let answered = RcBlock::new(move |answer: isize| {
                let file: Option<Retained<NSURL>> = msg_send![&asked, URL];
                let path = file.and_then(|file| file.path()).map(|path| path.to_string());
                match path.filter(|_| answer == 1) {
                    Some(path) => {
                        let file = Path::new(&path).with_extension("txt");
                        let is_saved = fs::write(&file, HELLO).is_ok();
                        let name = file.file_name().unwrap_or_default().to_string_lossy().into_owned();
                        acts.happens(&format!("saved {name}: {is_saved}"));
                    }
                    None => acts.note("not saved"),
                }
            });
            let _: () = msg_send![&panel, beginSheetModalForWindow: &*window, completionHandler: &*answered];
        }
        self.note("asks where to save");
    }
}

/// One line of a menu: its name, what it does, its key with cmd, and whether that is ours to do.
type Line = (&'static str, Sel, &'static str, bool);

fn menu(title: &str, lines: &[Line], acts: &Acts, main: MainThreadMarker) -> Retained<NSMenuItem> {
    let (title, ours): (_, &AnyObject) = (NSString::from_str(title), acts);
    let menu = NSMenu::initWithTitle(NSMenu::alloc(main), &title);
    for (name, action, key, is_ours) in lines {
        let (name, key) = (NSString::from_str(name), NSString::from_str(key));
        // SAFETY: whoever gets them has these methods, and lives as long as the app.
        unsafe {
            let item = menu.addItemWithTitle_action_keyEquivalent(&name, Some(*action), &key);
            item.setTarget(is_ours.then_some(ours));
        }
    }
    let item = NSMenuItem::new(main);
    item.setTitle(&title);
    item.setSubmenu(Some(&menu));
    item
}

fn menus(app: &NSApplication, acts: &Acts, main: MainThreadMarker) {
    let bar = NSMenu::new(main);
    let add = |title, lines: &[Line]| bar.addItem(&menu(title, lines, acts, main));
    add(NAME, &[("Quit Theo Chat", sel!(terminate:), "q", false)]);
    let file = [
        ("New Chat", sel!(newChat:), "n", true),
        ("Close All", sel!(closeAll:), "w", true),
        ("Save…", sel!(saveChat:), "s", true),
    ];
    add("File", &file);
    let edit = [
        ("Copy", sel!(copy:), "c", false),
        ("Paste", sel!(paste:), "v", false),
        ("Select All", sel!(selectAll:), "a", false),
    ];
    add("Edit", &edit);
    add("Chat", &[("Mark as Read", sel!(markRead:), "", true)]);
    app.setMainMenu(Some(&bar));
}

/// The app itself.
pub fn show() {
    let main = MainThreadMarker::new().unwrap();
    // The test ends it as a crash would, and macOS would ask about the windows of before.
    NSUserDefaults::standardUserDefaults().setBool_forKey(true, ns_string!("ApplePersistenceIgnoreState"));
    let app = NSApplication::sharedApplication(main);
    app.setActivationPolicy(NSApplicationActivationPolicy::Regular);
    Acts::write(&format!("  runs as {}", std::process::id()));
    // Its lamp goes on where it was when it opens again.
    let events = fs::read_to_string(Acts::folder().join(SAID)).unwrap_or_default();
    let events = events.lines().filter(|line| line.starts_with("+ ")).count();
    let inside = Inside {
        events: Cell::new(events),
        ..Inside::default()
    };
    // SAFETY: `init` of an NSObject.
    let acts: Retained<Acts> = unsafe { msg_send![super(Acts::alloc(main).set_ivars(inside)), init] };
    menus(&app, &acts, main);
    acts.window("Theo", 80.0);
    acts.happens("open");
    if Acts::folder().join(ASKS).exists() {
        #[expect(deprecated, reason = "it is what most apps still call")]
        later(main, Duration::from_millis(100), move || {
            app.activateIgnoringOtherApps(true)
        });
    }
    // macOS opened it, so it would stay if the test ended without it.
    later(main, LIVES, || std::process::exit(0));
    reads_on(main, acts);
    NSApplication::sharedApplication(main).run();
}

fn reads_on(main: MainThreadMarker, acts: Retained<Acts>) {
    later(main, Duration::from_millis(30), move || {
        acts.reads_along();
        reads_on(main, acts);
    });
}
