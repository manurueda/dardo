//! A page of ours, in a Chrome with a profile of its own. Its server is in this program, and hears what happens in it.

use std::io::{BufRead, BufReader, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};
use std::thread;

use dardo_system::testing::Closing;
use tempfile::TempDir;

use crate::model::Colour;

const CHROME: &str = "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome";
/// Nothing of the user's Chrome: not its windows, its profile or its keys.
const OF_ITS_OWN: [&str; 7] = [
    "--no-first-run",
    "--no-default-browser-check",
    "--disable-search-engine-choice-screen",
    "--use-mock-keychain",
    "--disable-sync",
    "--disable-component-update",
    "--window-size=1000,800",
];
/// Without it a Chrome that windows cover paints nothing.
const PAINTS_ALWAYS: &str = "--disable-backgrounding-occluded-windows";
pub const TRIP: &str = "Two tickets";

pub struct Page {
    pub title: &'static str,
    chrome: Closing,
    heard: Arc<Mutex<Vec<String>>>,
    _profile: TempDir,
}

impl Page {
    /// `None`: there is no Chrome on this Mac. `home`: the one of the user, for whatever Chrome reads there.
    pub fn open(title: &'static str, place: u32, paints_always: bool, home: &Path) -> Option<Page> {
        if !Path::new(CHROME).exists() {
            return None;
        }
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let address = listener.local_addr().unwrap();
        let heard = Arc::<Mutex<Vec<String>>>::default();
        let hears = heard.clone();
        thread::spawn(move || {
            for asked in listener.incoming().map_while(Result::ok) {
                // Chrome opens more than it uses, and one that says nothing holds up no other.
                let hears = hears.clone();
                thread::spawn(move || answer(asked, title, &hears));
            }
        });
        let profile = tempfile::tempdir().unwrap();
        let mut chrome = Command::new(CHROME);
        chrome.env("HOME", home);
        chrome.arg(format!("--user-data-dir={}", profile.path().display()));
        chrome.args(OF_ITS_OWN).arg(format!("--window-position={place},60"));
        chrome.args(paints_always.then_some(PAINTS_ALWAYS));
        let quiet = chrome
            .arg(format!("http://{address}/"))
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        Some(Page {
            title,
            chrome: Closing(quiet.spawn().unwrap()),
            heard,
            _profile: profile,
        })
    }

    pub fn pid(&self) -> u32 {
        self.chrome.0.id()
    }

    /// The page says when it is there, and what happens in it from then on.
    pub fn events(&self) -> Vec<String> {
        self.heard.lock().unwrap().clone()
    }
}

fn answer(mut asked: TcpStream, title: &str, heard: &Mutex<Vec<String>>) -> Option<()> {
    let mut lines = BufReader::new(asked.try_clone().ok()?).lines();
    let first = lines.next()?.ok()?;
    lines
        .map_while(Result::ok)
        .take_while(|line| !line.is_empty())
        .for_each(drop);
    let path = first.split(' ').nth(1)?.to_owned();
    let body = match path.strip_prefix("/said/") {
        Some(what) => {
            heard.lock().unwrap().push(what.replace("%20", " "));
            String::new()
        }
        None if path == "/" => page(title),
        None => String::new(),
    };
    let head = "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nConnection: close\r\nContent-Length:";
    write!(asked, "{head} {}\r\n\r\n{body}", body.len()).ok()
}

/// Its lamp is what [`Colour::after`] says.
fn page(title: &str) -> String {
    let css = |colour: Colour| {
        let [red, green, blue] = colour.rgb();
        format!("rgb({red},{green},{blue})")
    };
    let lamps = [0, 1, 2].map(|events| css(Colour::after(events))).join("','");
    let (field, button) = (css(Colour::Cyan), css(Colour::Magenta));
    format!(
        "<!doctype html><html lang=en><title>{title}</title><style>body{{margin:0;font:20px sans-serif}}\
         #lamp{{height:160px}}input,button{{margin:40px;padding:8px;font-size:24px}}\
         input{{border:18px solid {field}}}button{{border:18px solid {button}}}</style><div id=lamp></div>\
         <input id=what aria-label=What><button id=order>Order</button><script>\
         let n = 0; const lamps = ['{lamps}'], by = id => document.getElementById(id);\
         const says = what => {{ n += 1; by('lamp').style.background = lamps[n % 3];\
         fetch('/said/' + encodeURIComponent(what)); }};\
         by('order').onclick = () => says('ordered ' + by('what').value); says('open');</script></html>"
    )
}
