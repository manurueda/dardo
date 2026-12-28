//! A window for the tests on Linux (`scripts/e2e.sh`):
//!
//! `gtk_fixture STATUS_FILE NAME COLOR X Y MORE`
//!
//! It is filled with that colour and holds a "Name" entry, a password entry with
//! a secret in it, a "Press me" button, a label that counts, a "Save" button with
//! a letter that is underlined, and MORE buttons with a number each. Every change
//! is written to STATUS_FILE as JSON, so that a test can check what was done here
//! without reading the screen, and so is where on the screen a hand finds the
//! entries and the buttons. The password is never written out. The file is there
//! once the window is on the screen.
//!
//! The GTK 3 of the machine makes all of it, for the tests ask how Dardo gets on
//! with a real toolkit. It is opened while this runs: whoever builds Dardo needs
//! none.

#[cfg(not(target_os = "linux"))]
fn main() {}

#[cfg(target_os = "linux")]
fn main() {
    linux::main();
}

#[cfg(target_os = "linux")]
mod linux {
    use std::cell::{Cell, RefCell};
    use std::ffi::{CStr, CString, c_char, c_int, c_uint, c_ulong, c_void};
    use std::path::PathBuf;
    use std::ptr::null_mut;
    use std::{env, fs, mem, process};

    use serde_json::{Value, json};

    const SECRET: &CStr = c"hunter2-not-for-the-model";

    /// Whatever GTK makes.
    type Object = *mut c_void;

    unsafe extern "C" {
        fn dlopen(file: *const c_char, how: c_int) -> *mut c_void;
        fn dlsym(library: *mut c_void, name: *const c_char) -> *mut c_void;
    }

    /// A function of GTK 3, or of a library that it brings.
    fn function(name: &str) -> *mut c_void {
        const RTLD_NOW: c_int = 2;
        let name = words(name);
        // SAFETY: two names go in, and an address or nothing comes out.
        let found = unsafe { dlsym(dlopen(c"libgtk-3.so.0".as_ptr(), RTLD_NOW), name.as_ptr()) };
        assert!(!found.is_null(), "no {name:?}: is GTK 3 here (libgtk-3-0t64)?");
        found
    }

    macro_rules! functions {
        ($(fn $name:ident($($given:ident: $kind:ty),*) $(-> $back:ty)?;)*) => {$(
            unsafe fn $name($($given: $kind),*) $(-> $back)? {
                type Function = unsafe extern "C" fn($($kind),*) $(-> $back)?;
                // SAFETY: the function of that name takes these and gives that.
                unsafe { mem::transmute::<*mut c_void, Function>(function(stringify!($name)))($($given),*) }
            }
        )*};
    }

    // As their headers have them.
    functions! {
        fn g_set_prgname(name: *const c_char);
        fn g_signal_connect_data(
            object: Object, signal: *const c_char, call: *const c_void, with: *const Window, end: *const c_void,
            how: c_int
        ) -> c_ulong;
        fn g_timeout_add(milliseconds: c_uint, call: extern "C" fn(&Window) -> c_int, with: *const Window) -> c_uint;
        fn atk_object_set_name(object: Object, name: *const c_char);
        fn gdk_screen_get_default() -> Object;
        fn gdk_window_get_origin(window: Object, x: *mut c_int, y: *mut c_int) -> c_int;
        fn gtk_init_check(count: *mut c_int, given: *mut c_void) -> c_int;
        fn gtk_main();
        fn gtk_css_provider_new() -> Object;
        fn gtk_css_provider_load_from_data(
            style: Object, css: *const c_char, length: isize, error: *mut c_void
        ) -> c_int;
        fn gtk_style_context_add_provider_for_screen(screen: Object, style: Object, priority: c_uint);
        fn gtk_window_new(kind: c_int) -> Object;
        fn gtk_window_set_title(window: Object, title: *const c_char);
        fn gtk_window_set_default_size(window: Object, width: c_int, height: c_int);
        fn gtk_window_move(window: Object, x: c_int, y: c_int);
        fn gtk_container_set_border_width(container: Object, width: c_uint);
        fn gtk_container_add(container: Object, widget: Object);
        fn gtk_box_new(orientation: c_int, spacing: c_int) -> Object;
        fn gtk_box_pack_start(container: Object, widget: Object, expand: c_int, fill: c_int, padding: c_uint);
        fn gtk_grid_new() -> Object;
        fn gtk_grid_attach(grid: Object, widget: Object, left: c_int, top: c_int, width: c_int, height: c_int);
        fn gtk_entry_new() -> Object;
        fn gtk_entry_set_visibility(entry: Object, is_visible: c_int);
        fn gtk_entry_set_text(entry: Object, text: *const c_char);
        fn gtk_entry_get_text(entry: Object) -> *const c_char;
        fn gtk_button_new_with_label(label: *const c_char) -> Object;
        fn gtk_button_new_with_mnemonic(label: *const c_char) -> Object;
        fn gtk_label_new(text: *const c_char) -> Object;
        fn gtk_label_set_text(label: Object, text: *const c_char);
        fn gtk_widget_get_accessible(widget: Object) -> Object;
        fn gtk_widget_set_halign(widget: Object, align: c_int);
        fn gtk_widget_show_all(widget: Object);
        fn gtk_widget_get_window(widget: Object) -> Object;
        fn gtk_widget_get_allocated_height(widget: Object) -> c_int;
        fn gtk_widget_translate_coordinates(
            from: Object, to: Object, x: c_int, y: c_int, to_x: *mut c_int, to_y: *mut c_int
        ) -> c_int;
    }

    const TOPLEVEL: c_int = 0;
    const VERTICAL: c_int = 1;
    const START: c_int = 1;
    const PRIORITY_APPLICATION: c_uint = 600;

    fn words(text: &str) -> CString {
        CString::new(text).unwrap()
    }

    /// GTK gives it back with each call, on the one thread that there is.
    struct Window {
        status: PathBuf,
        window: Object,
        name: Object,
        counter: Object,
        /// What a hand looks for.
        parts: [(&'static str, Object); 4],
        pressed: Cell<u64>,
        saved: Cell<u64>,
        told: RefCell<String>,
    }

    impl Window {
        /// Near its left edge: the other app lies on the rest.
        fn place(&self, part: Object) -> [c_int; 2] {
            let (mut left, mut top, mut x, mut y) = (0, 0, 0, 0);
            // SAFETY: both are on the screen, and the four numbers are here.
            unsafe {
                gdk_window_get_origin(gtk_widget_get_window(self.window), &mut left, &mut top);
                let middle = gtk_widget_get_allocated_height(part) / 2;
                gtk_widget_translate_coordinates(part, self.window, 20, middle, &mut x, &mut y);
            }
            [left + x, top + y]
        }

        /// Writes the file anew when something in it is another thing now.
        fn tell(&self) {
            // SAFETY: the text is the entry's own, and nothing changes it meanwhile.
            let name = unsafe { CStr::from_ptr(gtk_entry_get_text(self.name)) };
            let told = json!({
                "pid": process::id(),
                "pressed": self.pressed.get(),
                "saved": self.saved.get(),
                "name": name.to_str().unwrap(),
                "places": Value::from_iter(self.parts.map(|(title, part)| (title, self.place(part)))),
            });
            let told = told.to_string();
            if *self.told.borrow() != told {
                // Whoever reads it at this moment gets all of it.
                let new = self.status.with_extension("new");
                fs::write(&new, &told).unwrap();
                fs::rename(new, &self.status).unwrap();
                self.told.replace(told);
            }
        }
    }

    extern "C" fn pressed(_: Object, window: &Window) {
        window.pressed.update(|times| times + 1);
        let count = words(&format!("Pressed {}", window.pressed.get()));
        // SAFETY: GTK makes its own copy of the text.
        unsafe { gtk_label_set_text(window.counter, count.as_ptr()) };
        window.tell();
    }

    extern "C" fn saved(_: Object, window: &Window) {
        window.saved.update(|times| times + 1);
        window.tell();
    }

    extern "C" fn written(_: Object, window: &Window) {
        window.tell();
    }

    extern "C" fn shown(_: Object, _: *mut c_void, window: &Window) -> c_int {
        window.tell();
        // SAFETY: the window outlives the loop that calls back.
        unsafe { g_timeout_add(100, look_again, window) };
        0
    }

    /// A window manager can move the window.
    extern "C" fn look_again(window: &Window) -> c_int {
        window.tell();
        1
    }

    pub fn main() {
        let given: Vec<String> = env::args().skip(1).collect();
        let [status, app, color, x, y, more] = &given[..] else {
            panic!("gtk_fixture STATUS_FILE NAME COLOR X Y MORE");
        };
        let number = |text: &str| text.parse::<c_int>().expect("a number");
        let css = words(&format!("window, box {{ background-color: {color}; }}"));
        // SAFETY: each call is as its header says, on the one thread of GTK, and what
        // it calls back with outlives the loop at the end.
        unsafe {
            // Before GTK starts: WM_CLASS and the AT-SPI application name come from it.
            g_set_prgname(words(app).as_ptr());
            assert!(gtk_init_check(null_mut(), null_mut()) != 0, "there is no display");
            let style = gtk_css_provider_new();
            gtk_css_provider_load_from_data(style, css.as_ptr(), -1, null_mut());
            gtk_style_context_add_provider_for_screen(gdk_screen_get_default(), style, PRIORITY_APPLICATION);

            let window = gtk_window_new(TOPLEVEL);
            gtk_window_set_title(window, words(&format!("Dardo Fixture {app}")).as_ptr());
            gtk_window_set_default_size(window, 400, 300);
            gtk_window_move(window, number(x), number(y));
            let all = gtk_box_new(VERTICAL, 8);
            gtk_container_set_border_width(all, 16);
            gtk_container_add(window, all);

            let name = gtk_entry_new();
            atk_object_set_name(gtk_widget_get_accessible(name), c"Name".as_ptr());
            let password = gtk_entry_new();
            gtk_entry_set_visibility(password, 0);
            gtk_entry_set_text(password, SECRET.as_ptr());
            atk_object_set_name(gtk_widget_get_accessible(password), c"Password".as_ptr());
            let button = gtk_button_new_with_label(c"Press me".as_ptr());
            let counter = gtk_label_new(c"Pressed 0".as_ptr());
            // The S is underlined, and its name is "Save". The other app lies right of it.
            let save = gtk_button_new_with_mnemonic(c"_Save".as_ptr());
            gtk_widget_set_halign(save, START);
            let grid = gtk_grid_new();
            for n in 0..number(more) {
                let one = gtk_button_new_with_label(words(&(n + 1).to_string()).as_ptr());
                gtk_grid_attach(grid, one, n % 24, n / 24, 1, 1);
            }
            for part in [name, password, button, counter, save, grid] {
                gtk_box_pack_start(all, part, 0, 0, 0);
            }

            let fixture = Window {
                status: status.into(),
                window,
                name,
                counter,
                parts: [
                    ("Name", name),
                    ("Password", password),
                    ("Press me", button),
                    ("Save", save),
                ],
                pressed: Cell::default(),
                saved: Cell::default(),
                told: RefCell::default(),
            };
            for (object, signal, call) in [
                (button, c"clicked", pressed as *const c_void),
                (save, c"clicked", saved as *const c_void),
                (name, c"changed", written as *const c_void),
                (window, c"map-event", shown as *const c_void),
                (window, c"destroy", function("gtk_main_quit").cast_const()),
            ] {
                g_signal_connect_data(object, signal.as_ptr(), call, &fixture, null_mut(), 0);
            }
            gtk_widget_show_all(window);
            gtk_main();
        }
    }
}
