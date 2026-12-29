//! A page of ours, in a Chrome with a profile of its own. Its server is in this program, and hears what happens in it.

use std::io::{BufRead, BufReader, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Instant;

use dardo_system::testing::Closing;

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
/// What goes into its field, each text over the one before.
pub const TRIPS: [&str; 5] = [
    "Two tickets",
    "Three tickets",
    "Four of them",
    "One ticket",
    "Five tickets to Oslo",
];

/// What goes into both of its fields.
pub const BOTH: [&str; 2] = ["One ticket", "Ada"];

/// What goes into its chat, as a line types it.
pub const TYPED: &str = "Hello Ada\\nThe boat leaves at noon";

/// And as the page tells of it.
pub const SENT: &str = "Hello Ada then The boat leaves at noon";

/// What goes into it in two parts.
pub const IN_TWO: [&str; 2] = ["Hello Ada", " and Theo"];

/// The page still takes it when the next line runs.
pub const LONG: &str = "The boat leaves at noon from the old harbour and it takes an hour to the island. We walk up to \
    the lighthouse and eat there. Bring good shoes and a warm coat because the wind is strong on the way back. The last \
    boat leaves at six and it does not wait for anybody. Grace has the tickets and Theo brings the bread. If it rains \
    we meet in the museum by the bridge and go another day.";

/// A chat has an editor of its own, which writes what it hears and takes its time over each letter. Return sends, and
/// with shift it begins a new line. The first letter leaves the caret where it was, as in some that do not know that they
/// have the keys.
const EDITOR: &str = r"
    const box = by('say');
    const sends = () => {
        says('sent ' + box.textContent.replace('\n', ' then '));
        box.textContent = '';
    };
    by('send').onclick = sends;
    box.onbeforeinput = event => {
        event.preventDefault();
        for (const start = performance.now(); performance.now() - start < 3;);
        const caret = getSelection(), text = box.textContent, kind = event.inputType;
        const [from, to] = [caret.anchorOffset, caret.focusOffset].sort((one, other) => one - other);
        if (kind == 'insertParagraph') return sends();
        const put = kind == 'insertLineBreak' ? '\n' : event.data ?? '';
        box.textContent = text.slice(0, from) + put + text.slice(to);
        caret.collapse(box.firstChild ?? box, text ? from + put.length : 0);
        notes(box.textContent);
    };";

pub struct Page {
    pub title: &'static str,
    chrome: Closing,
    heard: Arc<Mutex<Heard>>,
}

#[derive(Default)]
struct Heard {
    events: Vec<String>,
    /// What its field holds, each time that it is something else.
    notes: Vec<(Instant, String)>,
}

impl Page {
    /// `None`: there is no Chrome on this Mac. `home`: the one of the user, for whatever Chrome reads there. Its profile
    /// goes into `folder`.
    pub fn open(title: &'static str, place: u32, paints_always: bool, home: &Path, folder: &Path) -> Option<Page> {
        if !Path::new(CHROME).exists() {
            return None;
        }
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let address = listener.local_addr().unwrap();
        let heard = Arc::<Mutex<Heard>>::default();
        let hears = heard.clone();
        thread::spawn(move || {
            for asked in listener.incoming().map_while(Result::ok) {
                // Chrome opens more than it uses, and one that says nothing holds up no other.
                let hears = hears.clone();
                thread::spawn(move || answer(asked, title, &hears));
            }
        });
        let mut chrome = Command::new(CHROME);
        chrome.env("HOME", home);
        chrome.arg(format!(
            "--user-data-dir={}",
            folder.join(format!("chrome-{place}")).display()
        ));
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
        })
    }

    pub fn pid(&self) -> u32 {
        self.chrome.0.id()
    }

    /// The page says when it is there, and what happens in it from then on.
    pub fn events(&self) -> Vec<String> {
        self.heard.lock().unwrap().events.clone()
    }

    pub fn notes(&self) -> Vec<(Instant, String)> {
        self.heard.lock().unwrap().notes.clone()
    }
}

fn answer(mut asked: TcpStream, title: &str, heard: &Mutex<Heard>) -> Option<()> {
    let mut lines = BufReader::new(asked.try_clone().ok()?).lines();
    let first = lines.next()?.ok()?;
    lines
        .map_while(Result::ok)
        .take_while(|line| !line.is_empty())
        .for_each(drop);
    let path = first.split(' ').nth(1)?.to_owned();
    let told = |kind: &str| path.strip_prefix(kind).map(|what| what.replace("%20", " "));
    if let Some(what) = told("/said/") {
        heard.lock().unwrap().events.push(what);
    }
    if let Some(what) = told("/note/") {
        heard.lock().unwrap().notes.push((Instant::now(), what));
    }
    let body = if path == "/" { page(title) } else { String::new() };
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
         #lamp{{height:160px}}input,button{{margin:40px 20px;padding:8px;font-size:24px}}input{{width:220px}}\
         #say{{margin:0 120px;height:140px;outline:none;white-space:pre-wrap}}#send{{margin-left:760px}}\
         input,#say{{border:18px solid {field}}}button{{border:18px solid {button}}}</style><div id=lamp></div>\
         <input id=what aria-label=What><input id=who aria-label=Who><button id=order>Order</button>\
         <div id=say contenteditable=true role=textbox aria-multiline=true aria-label=Say></div>\
         <button id=send>Send</button><script>\
         let n = 0; const lamps = ['{lamps}'], by = id => document.getElementById(id);\
         const says = what => {{ n += 1; by('lamp').style.background = lamps[n % 3];\
         fetch('/said/' + encodeURIComponent(what)); }};\
         const notes = what => fetch('/note/' + encodeURIComponent(what));\
         by('what').oninput = () => notes(by('what').value);\
         by('order').onclick = () => {{ const who = by('who').value;\
         says('ordered ' + by('what').value + (who && ' for ' + who)); by('who').value = ''; }};{EDITOR}\
         says('open');</script></html>"
    )
}
