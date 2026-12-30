//! What a real Chrome brings is found and followed to its end, whatever it is
//! called on the way. That Chrome has a window and a profile of its own, as
//! people have one: nobody drives it, and it looks at all that it brings.
//!
//! `DARDO_MAC=1 cargo test -p dardo-hands --test downloads`

#[cfg(not(target_os = "macos"))]
fn main() {}

#[cfg(target_os = "macos")]
fn main() {
    dardo_system::testing::on_this_mac("it downloads in a Chrome of its own", downloads::try_all);
}

#[cfg(target_os = "macos")]
mod downloads {
    use std::collections::BTreeMap;
    use std::fs;
    use std::io::{BufRead, BufReader, Write};
    use std::net::{TcpListener, TcpStream};
    use std::os::unix::fs::DirEntryExt;
    use std::path::Path;
    use std::process::{Command, Stdio};
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::mpsc::{Receiver, channel};
    use std::thread;
    use std::time::{Duration, Instant};

    use dardo_hands::{Follows, at_work, follow};
    use dardo_protocol::ends::{AtWork, Sign, WorkKind};
    use dardo_system::testing::Closing;
    use dardo_system::{Mac, Programs};
    use objc2_foundation::{NSDate, NSRunLoop};

    const CHROME: &str = "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome";

    /// It asks nothing when it starts, and that is all: how it brings a file is
    /// as in any other.
    const ASKS_NOTHING: [&str; 6] = [
        "--no-first-run",
        "--no-default-browser-check",
        "--disable-search-engine-choice-screen",
        "--use-mock-keychain",
        "--window-size=1000,700",
        "--window-position=120,80",
    ];

    /// This one breaks off and is sent again from its beginning.
    const AGAIN: &str = "again.mp4";

    pub fn try_all() {
        if !Path::new(CHROME).exists() {
            return println!("left out: there is no Chrome");
        }
        let folder = tempfile::tempdir().unwrap();
        let folder = folder.path().canonicalize().unwrap();
        let [profile, down] = ["profile", "down"].map(|name| folder.join(name));
        fs::create_dir_all(profile.join("Default")).unwrap();
        fs::create_dir(&down).unwrap();
        let goes_to = format!(r#"{{"download": {{"default_directory": {down:?}, "directory_upgrade": true}}}}"#);
        fs::write(profile.join("Default/Preferences"), goes_to).unwrap();
        let (server, port) = Server::new();
        // Whoever starts it once more only hands that page to it.
        let opens = |name: &str| {
            let mut chrome = Command::new(CHROME);
            chrome
                .arg(format!("--user-data-dir={}", profile.display()))
                .args(ASKS_NOTHING);
            chrome.arg(format!("http://127.0.0.1:{port}/{name}"));
            Closing(chrome.stdout(Stdio::null()).stderr(Stdio::null()).spawn().unwrap())
        };
        let _chrome = opens("film.mp4");
        let film = wait_for("the first", 40, || found_in(&down).pop());
        let _hands_on = opens(AGAIN);
        let is_other = |one: &AtWork| one.thing != film.thing;
        let again = wait_for("the second", 20, || found_in(&down).into_iter().find(is_other));
        println!(
            "they are {:?} here, and there {:?}",
            files(&down),
            [&film.name, &again.name]
        );
        for one in [&film, &again] {
            assert!(
                one.name.is_empty() || ["film.mp4", AGAIN].contains(&&*one.name),
                "{one:?}"
            );
        }
        let [film, again] = [follows(&film), follows(&again)];
        assert!(
            film.1.recv_timeout(Duration::from_secs(2)).is_err(),
            "it still comes in"
        );
        let were = files(&down);
        server.breaks_off.store(true, Ordering::Relaxed);
        let is_another = |now: &Files| now.len() == 2 && !now.keys().eq(were.keys());
        let now = wait_for("another file", 20, || Some(files(&down)).filter(is_another));
        println!("one broke off, and now they are {now:?}");
        assert!(
            again.1.recv_timeout(Duration::from_secs(4)).is_err(),
            "it goes on in that one"
        );
        server.is_all.store(true, Ordering::Relaxed);
        let sent = Instant::now();
        for (name, (_follows, heard)) in [("film.mp4", film), (AGAIN, again)] {
            wait_for("the whole one", 20, || down.join(name).exists().then_some(()));
            let whole = Instant::now();
            let end = heard.recv_timeout(Duration::from_secs(10)).expect("that it is over");
            println!(
                "{name} had its name {:.2?} after its last byte, and they hear it {:.2?} later",
                whole - sent,
                whole.elapsed()
            );
            assert_eq!(end, (Sign::Well, false, Some(name.into())));
            assert!(whole.elapsed() < Duration::from_secs(2), "nobody has to look first");
        }
        println!("all of it works");
    }

    type Heard = (Sign, bool, Option<String>);

    fn follows(one: &AtWork) -> (Follows, Receiver<Heard>) {
        let (told, heard) = channel();
        let tell = move |sign, is_behind, name| {
            let _ = told.send((sign, is_behind, name));
        };
        (follow(Arc::new(Mac), Arc::new(Programs), &one.thing, tell), heard)
    }

    /// What Chrome writes into that folder, as Dardo finds it.
    fn found_in(folder: &Path) -> Vec<AtWork> {
        let folder = folder.to_str().unwrap();
        let is_here = |one: &AtWork| {
            let is_chrome = one.app.as_deref() == Some("Google Chrome");
            is_chrome && one.kind == WorkKind::Download && one.thing.contains(folder)
        };
        at_work(&Mac, &Programs, "").all.into_iter().filter(is_here).collect()
    }

    /// By their numbers.
    type Files = BTreeMap<u64, String>;

    fn files(folder: &Path) -> Files {
        let all = fs::read_dir(folder).unwrap().flatten();
        all.map(|one| (one.ino(), one.file_name().to_string_lossy().into_owned()))
            .collect()
    }

    fn wait_for<T>(what: &str, seconds: u64, there: impl Fn() -> Option<T>) -> T {
        let began = Instant::now();
        while began.elapsed() < Duration::from_secs(seconds) {
            if let Some(there) = there() {
                return there;
            }
            // Only so does macOS tell which apps there are now.
            NSRunLoop::mainRunLoop().runUntilDate(&NSDate::dateWithTimeIntervalSinceNow(0.01));
            thread::sleep(Duration::from_millis(10));
        }
        panic!("{what} does not come");
    }

    /// Sends files, a hundred kilobytes each tenth of a second, until the test
    /// says that this is all of them.
    #[derive(Default)]
    struct Server {
        /// It was asked for `AGAIN`, and breaks off once the test says so.
        was_asked: AtomicBool,
        breaks_off: AtomicBool,
        is_all: AtomicBool,
    }

    impl Server {
        /// With its port.
        fn new() -> (Arc<Server>, u16) {
            let listens = TcpListener::bind("127.0.0.1:0").unwrap();
            let port = listens.local_addr().unwrap().port();
            let server = Arc::new(Server::default());
            let sends = server.clone();
            thread::spawn(move || {
                for asked in listens.incoming().flatten() {
                    let sends = sends.clone();
                    thread::spawn(move || sends.answers(asked));
                }
            });
            (server, port)
        }

        /// A browser that hangs up gets no more.
        fn answers(&self, mut to: TcpStream) -> std::io::Result<()> {
            let mut lines = BufReader::new(to.try_clone()?).lines();
            let asked = lines.next().transpose()?.unwrap_or_default();
            lines
                .map_while(Result::ok)
                .take_while(|line| !line.is_empty())
                .for_each(drop);
            let Some(name) = asked.split(['/', ' ']).find(|word| word.ends_with(".mp4")) else {
                return to.write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
            };
            // It gets less than it was told, and nothing by which it could go on.
            let (size, is_done) = match name == AGAIN && !self.was_asked.swap(true, Ordering::Relaxed) {
                true => ("Content-Length: 500000000\r\n", &self.breaks_off),
                false => ("", &self.is_all),
            };
            let about = "Content-Type: application/octet-stream\r\nConnection: close\r\n";
            let named = format!("Content-Disposition: attachment; filename=\"{name}\"\r\n");
            to.write_all(format!("HTTP/1.1 200 OK\r\n{about}{size}{named}\r\n").as_bytes())?;
            while !is_done.load(Ordering::Relaxed) {
                to.write_all(&[b'x'; 100_000])?;
                thread::sleep(Duration::from_millis(100));
            }
            Ok(())
        }
    }
}
