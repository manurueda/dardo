//! Pages of our own, and the browsers of this Mac with a profile of their own. A server in this program hears each press.
use std::io::{BufRead, BufReader, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use std::{fs, thread};

use dardo_system::testing::Closing;
use dardo_system::{Desk, Point};
use objc2_app_kit::NSRunningApplication;

const PAGE: &str = r##"<!doctype html><html lang=en><meta charset=utf-8><title>Ada's tickets</title>
<style>body{margin:0;font:20px sans-serif}
#b{position:absolute;left:60px;top:60px;width:300px;height:90px;border:0;border-radius:0;background:#f0f;color:#000;font:20px sans-serif}
#lamp{position:absolute;left:420px;top:60px;width:120px;height:90px;background:#0ff}
table{position:absolute;left:60px;top:200px}</style>
<body><button id=b></button><table id=rows></table><script>
const q = new URLSearchParams(location.search), n = q.get('n'), kind = q.get('b');
let b = document.getElementById('b'); const rows = +q.get('rows');
if (q.get('tag')) { const d = document.createElement(q.get('tag')); d.id = 'b'; d.style.height = '56px'; b.replaceWith(d); b = d; }
const says = what => { const x = new XMLHttpRequest(); x.open('GET', '/said/' + what, false); x.send(); };
b.textContent = {next: 'Next', pay: 'Pay 40 €', open: 'Open the report'}[kind];
document.title = kind == 'next' ? "Ada's tickets" : "Ada's order";
if (kind == 'next') b.onclick = () => {
  const over = q.get('over');
  if (!over) { location.href = (q.get('in') || '/shop') + '?' + q.get('to'); return; }
  // The same page goes on: with a dialog over the old button, or another one in its place.
  const to = new URLSearchParams(q.get('to')), m = to.get('n');
  const name = {pay: 'Pay 40 €', open: 'Open the report'}[to.get('b')];
  let next = b;
  if (over != 'swap') {
    next = document.createElement('button');
    next.id = 'b';
    next.style.zIndex = 9;
    if (over == 'replace') b.remove();
    document.body.append(next);
  }
  next.textContent = name;
  next.onclick = () => { fetch('/said/pressed/' + m); };
  const lamp = document.createElement('div');
  lamp.id = 'lamp'; document.body.append(lamp);
  let more = '';
  for (let i = 0; i < +to.get('rows'); i++) more += `<tr><td>${i}</td><td>Ana</td><td><a href="#${i}">Open ${i}</a></td></tr>`;
  document.getElementById('rows').innerHTML = more;
  requestAnimationFrame(() => setTimeout(() => {
    const r = next.getBoundingClientRect();
    const left = window.mozInnerScreenX ?? (screenX + (outerWidth - innerWidth) / 2);
    const top = window.mozInnerScreenY ?? (screenY + outerHeight - innerHeight);
    says('shown/' + m + '/' + Math.round(left + r.x + r.width / 2) + '/' + Math.round(top + r.y + r.height / 2));
  }));
};
else {
  b.onclick = () => { fetch('/said/pressed/' + n); };
  const lamp = document.createElement('div'); lamp.id = 'lamp'; document.body.append(lamp);
}
let all = '';
for (let i = 0; i < rows; i++) all += `<tr><td>${i}</td><td>Ana</td><td><a href="#${i}">Open ${i}</a></td><td><button>Edit</button></td></tr>`;
document.getElementById('rows').innerHTML = all;
if (q.get('keys')) b.focus();
let told = false;
const shows = () => {
  if (told) return;
  told = true;
  const r = b.getBoundingClientRect();
  const left = +q.get('left') || (window.mozInnerScreenX ?? (screenX + (outerWidth - innerWidth) / 2));
  const top = +q.get('top') || (window.mozInnerScreenY ?? (screenY + outerHeight - innerHeight));
  says('shown/' + n + '/' + Math.round(left + r.x + r.width / 2) + '/' + Math.round(top + r.y + r.height / 2));
  const end = performance.now() + +q.get('busy');
  while (performance.now() < end);
  // One task after another, each so long.
  const slice = +q.get('slice'), last = performance.now() + 20000;
  const work = () => {
    const end = performance.now() + slice;
    while (performance.now() < end);
    if (performance.now() < last) setTimeout(work);
  };
  if (slice) work();
};
requestAnimationFrame(() => setTimeout(shows));
setTimeout(shows, rows > 1000 ? 4000 : 1200);
if (self === top) fetch('/next/' + n).then(r => r.text()).then(to => { if (to) location.href = to; });
</script>"##;
/// The same in the frame of another site, as where a card is paid.
const FRAME: &str = r##"<!doctype html><html lang=en><meta charset=utf-8><title>Ada's order</title>
<style>body{margin:0}iframe{position:absolute;left:0;top:0;width:100%;height:100%;border:0}</style><script>
const f = document.createElement('iframe');
const comes = () => {
  if (f.src) return;
  const left = window.mozInnerScreenX ?? (screenX + (outerWidth - innerWidth) / 2);
  const above = window.mozInnerScreenY ?? (screenY + outerHeight - innerHeight);
  const q = new URLSearchParams(location.search), goes_on = q.get('deep') && !q.get('inner');
  for (const one of (q.get('attr') || '').split(',')) {
    const [name, value] = one.split(':');
    if (name) f.setAttribute(name, value);
  }
  const host = location.hostname == 'localhost' ? '127.0.0.1' : 'localhost';
  f.src = 'http://' + host + ':' + location.port + (goes_on ? '/frame' : '/shop') + location.search
    + '&inner=1&left=' + (q.get('left') || left) + '&top=' + (q.get('top') || above);
  document.documentElement.append(f);
};
requestAnimationFrame(() => setTimeout(comes, 30));
setTimeout(comes, 1200);
if (self === top) fetch('/next/' + new URLSearchParams(location.search).get('n')).then(r => r.text()).then(to => { if (to) location.href = to; });
</script>"##;

/// For a look at rest.
const TEXT: &str = r##"<!doctype html><html lang=en><meta charset=utf-8><title>Trains of the week</title>
<style>body{margin:0;font:20px sans-serif}main{margin:30px;max-width:560px}</style>
<main><h1>Trains of the week</h1><p>The night train leaves at nine. <a href="#seats">Seats</a> are by the window.
<p><img alt="A train" width=120 height=60> <button>Open the report</button> <input placeholder="Search">
<ul><li>Ana</li><li>Theo</li><li>Nora</li></ul></main>"##;
const DRAWN: &str = r##"<!doctype html><title>A game</title><style>body{margin:0}</style><canvas id=c></canvas><script>
const c = document.getElementById('c'); c.width = innerWidth; c.height = innerHeight; const d = c.getContext('2d');
let t = 0; setInterval(() => { t++; d.fillStyle = `hsl(${t % 360} 60% 60%)`; d.fillRect((t * 7) % 800, (t * 5) % 500, 60, 60); }, 30);
</script>"##;
/// Parts with nothing in them, each of another kind, and frames that never come.
const BOXES: &str = r##"<!doctype html><html lang=en><title>Boxes</title>
<style>body{margin:0;display:grid;grid-template-columns:repeat(4,235px);grid-auto-rows:115px;gap:10px}
body>*{width:235px;height:115px;margin:0;padding:0;border:0;box-sizing:border-box;background:#cde}</style>
<div></div><div role=group aria-label=Photos></div><section aria-label=Photos></section><iframe src="about:blank"></iframe>
<iframe src="/rest/blank" sandbox></iframe><canvas></canvas><svg viewBox="0 0 9 9"><rect width=9 height=9 /></svg><video></video>
<video controls></video><div tabindex=0></div><div onclick="0"></div><object data="/rest/blank" type="text/html"></object>
<iframe src="http://localhost:PORT/rest/blank"></iframe><fieldset></fieldset><article></article>
<iframe src="http://localhost:1/"></iframe>"##;

const MORE: &str = r##"<!doctype html><html lang=en><title>More boxes</title>
<style>body{margin:0;display:grid;grid-template-columns:repeat(4,235px);grid-auto-rows:115px;gap:10px}
body>*{width:235px;height:115px;margin:0;padding:0;border:0;box-sizing:border-box;background:#cde;display:block}</style>
<div title="Sent yesterday"></div><div title="Sent yesterday" onclick="0"></div><div role=img aria-label=Ana></div><figure></figure>
<p></p><label></label><details open></details><embed src="/rest/blank" type="text/html">
<audio controls></audio><video onclick="0" title=Trains></video><dialog open></dialog><ul></ul>
<object></object><iframe title="Your card" src="/rest/text"></iframe><div contenteditable></div><custom-box></custom-box>"##;

/// One page without a table of where its parts are, which every reader mends.
const PDF: &str = "%PDF-1.4\n1 0 obj<</Type/Catalog/Pages 2 0 R>>endobj\n2 0 obj<</Type/Pages/Kids[3 0 R]/Count 1>>endobj\n\
3 0 obj<</Type/Page/Parent 2 0 R/MediaBox[0 0 400 300]/Contents 4 0 R/Resources<</Font<</F1 5 0 R>>>>>>endobj\n\
4 0 obj<</Length 44>>stream\nBT /F1 24 Tf 40 200 Td (Trains of the week) Tj ET\nendstream endobj\n\
5 0 obj<</Type/Font/Subtype/Type1/BaseFont/Helvetica>>endobj\ntrailer<</Root 1 0 R>>\n%%EOF\n";

#[derive(Default)]
struct Heard {
    events: Vec<(Instant, String)>,
    /// The page of this number goes there.
    goes: Option<(u32, String)>,
}

pub struct Server {
    address: SocketAddr,
    heard: Arc<Mutex<Heard>>,
}

impl Server {
    pub fn open() -> Server {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let address = listener.local_addr().unwrap();
        let heard = Arc::<Mutex<Heard>>::default();
        let hears = heard.clone();
        thread::spawn(move || {
            for asked in listener.incoming().map_while(Result::ok) {
                let hears = hears.clone();
                thread::spawn(move || answer(asked, &hears));
            }
        });
        Server { address, heard }
    }

    pub fn url(&self, path: &str) -> String {
        format!("http://{}{path}", self.address)
    }

    /// When a page said that for the first time, and the rest of it.
    pub fn told(&self, what: &str) -> Option<(Instant, String)> {
        let heard = self.heard.lock().unwrap();
        let mut events = heard.events.iter();
        let found = events.find(|(_, event)| event == what || event.starts_with(&format!("{what}/")));
        found.map(|(at, event)| (*at, event[what.len()..].trim_start_matches('/').to_owned()))
    }

    pub fn sends(&self, page: u32, to: &str) {
        self.heard.lock().unwrap().goes = Some((page, to.into()));
    }

    /// The middle of the button of that page, as it says itself.
    pub fn place(&self, page: u32) -> Option<Point> {
        let (_, place) = self.told(&format!("shown/{page}"))?;
        let (x, y) = place.split_once('/')?;
        Some(Point::new(x.parse().ok()?, y.parse().ok()?))
    }
}

fn answer(mut asked: TcpStream, heard: &Mutex<Heard>) -> Option<()> {
    let mut lines = BufReader::new(asked.try_clone().ok()?).lines();
    let first = lines.next()?.ok()?;
    lines
        .map_while(Result::ok)
        .take_while(|line| !line.is_empty())
        .for_each(drop);
    let path = first.split(' ').nth(1)?.to_owned();
    if let Some(what) = path.strip_prefix("/said/") {
        heard.lock().unwrap().events.push((Instant::now(), what.into()));
    }
    let mut kind = "text/html; charset=utf-8";
    let body = if let Some(page) = path.strip_prefix("/next/") {
        let page: u32 = page.parse().ok()?;
        let end = Instant::now() + Duration::from_secs(600);
        loop {
            if let Some((_, to)) = heard.lock().unwrap().goes.take_if(|(n, _)| *n == page) {
                break to;
            }
            if Instant::now() > end {
                return None;
            }
            thread::sleep(Duration::from_millis(15));
        }
    } else if path.starts_with("/shop") || path.starts_with("/start") {
        PAGE.to_owned()
    } else if let Some(page) = path.strip_prefix("/rest/") {
        match page {
            "text" => TEXT.to_owned(),
            "drawn" => DRAWN.to_owned(),
            "more" => MORE.to_owned(),
            "hangs" => TEXT.to_owned() + "<iframe src='/never' width=300 height=100></iframe>",
            "boxes" => BOXES.replace("PORT", &asked.local_addr().ok()?.port().to_string()),
            "framed" => {
                let port = asked.local_addr().ok()?.port();
                format!(
                    "<title>Framed</title><p>Before<iframe width=700 height=420 src='http://localhost:{port}/rest/text'></iframe>"
                )
            }
            "pdf" => {
                kind = "application/pdf";
                PDF.to_owned()
            }
            _ => String::new(),
        }
    } else if path.starts_with("/never") {
        thread::sleep(Duration::from_secs(600));
        return None;
    } else if path.starts_with("/frame") {
        FRAME.to_owned()
    } else {
        String::new()
    };
    let head = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: {kind}\r\nCache-Control: no-store\r\nConnection: close\r\nContent-Length:"
    );
    write!(asked, "{head} {}\r\n\r\n{body}", body.len()).ok()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Who {
    Chrome,
    Edge,
    Firefox,
    Safari,
    /// What Slack and VS Code are made of.
    Electron,
}

impl Who {
    pub fn named(name: &str) -> Option<Who> {
        Some(match name {
            "chrome" => Who::Chrome,
            "edge" => Who::Edge,
            "firefox" => Who::Firefox,
            "safari" => Who::Safari,
            "electron" => Who::Electron,
            _ => return None,
        })
    }

    pub fn app(self) -> &'static str {
        match self {
            Who::Chrome => "Google Chrome",
            Who::Edge => "Microsoft Edge",
            Who::Firefox => "Firefox",
            Who::Safari => "Safari",
            Who::Electron => "Electron",
        }
    }

    fn program(self) -> PathBuf {
        if self == Who::Electron {
            return std::env::var("PAYS_ELECTRON").unwrap_or_default().into();
        }
        let name = if self == Who::Firefox { "firefox" } else { self.app() };
        PathBuf::from(format!("/Applications/{}.app/Contents/MacOS/{name}", self.app()))
    }

    pub fn is_here(self) -> bool {
        self == Who::Safari || self.program().exists()
    }
}

pub struct Browser {
    who: Who,
    child: Option<Closing>,
    pub pid: i32,
}

const PREFS: [&str; 9] = [
    r#"user_pref("browser.shell.checkDefaultBrowser", false);"#,
    r#"user_pref("browser.aboutwelcome.enabled", false);"#,
    r#"user_pref("datareporting.policy.dataSubmissionEnabled", false);"#,
    r#"user_pref("datareporting.policy.dataSubmissionPolicyBypassNotification", true);"#,
    r#"user_pref("browser.startup.homepage_override.mstone", "ignore");"#,
    r#"user_pref("startup.homepage_welcome_url", "");"#,
    r#"user_pref("browser.preonboarding.enabled", false);"#,
    r#"user_pref("termsofuse.bypassNotification", true);"#,
    r#"user_pref("app.update.enabled", false);"#,
];

impl Browser {
    /// `home`: the one of the user, for whatever a browser reads there. Its profile goes into `folder`, a new one each time.
    pub fn open(who: Who, url: &str, home: &Path, folder: &Path, desk: &dyn Desk) -> Option<Browser> {
        if who == Who::Safari {
            let opens = || {
                Command::new("/usr/bin/open")
                    .env("HOME", home)
                    .args(["-a", "Safari", url])
                    .status()
            };
            opens().ok()?;
            let start = Instant::now();
            loop {
                let found = desk
                    .apps()
                    .into_iter()
                    .find(|app| app.bundle.as_deref() == Some("com.apple.Safari"));
                if let Some(app) = found {
                    return Some(Browser {
                        who,
                        child: None,
                        pid: app.pid,
                    });
                }
                if start.elapsed() > Duration::from_secs(20) {
                    return None;
                }
                thread::sleep(Duration::from_millis(20));
            }
        }
        fs::create_dir_all(folder).ok()?;
        let mut program = Command::new(who.program());
        program.env("HOME", home).stdout(Stdio::null()).stderr(Stdio::null());
        if who == Who::Firefox {
            fs::write(folder.join("user.js"), PREFS.join("\n")).ok()?;
            program.arg("--no-remote").arg("--profile").arg(folder).arg(url);
        } else if who == Who::Electron {
            let main = std::env::var("PAYS_ELECTRON_MAIN").unwrap_or_default();
            program
                .arg(main)
                .arg(url)
                .arg(format!("--user-data-dir={}", folder.display()));
        } else {
            program.arg(format!("--user-data-dir={}", folder.display())).args([
                "--no-first-run",
                "--no-default-browser-check",
                "--disable-search-engine-choice-screen",
                "--use-mock-keychain",
                "--disable-sync",
                "--disable-component-update",
                "--window-size=1000,640",
                "--window-position=10,40",
                url,
            ]);
        }
        let child = program.spawn().ok()?;
        let pid = child.id() as i32;
        Some(Browser {
            who,
            child: Some(Closing(child)),
            pid,
        })
    }

    pub fn end(mut self, desk: &dyn Desk) {
        drop(self.child.take());
        if self.who != Who::Safari {
            return;
        }
        if let Some(app) = NSRunningApplication::runningApplicationWithProcessIdentifier(self.pid) {
            app.terminate();
        }
        let start = Instant::now();
        while desk.runs(self.pid) {
            if start.elapsed() > Duration::from_secs(6) {
                let _ = Command::new("/bin/kill").args(["-9", &self.pid.to_string()]).status();
                thread::sleep(Duration::from_millis(500));
                return;
            }
            thread::sleep(Duration::from_millis(50));
        }
    }
}
