//! The two shortcuts on Wayland, with a stand-in for the portal of a desktop.
//! It needs a session bus that nobody else is on: `linux/scripts/e2e.sh`
//! starts one, and sets DARDO_LINUX_E2E=1.

#![cfg(target_os = "linux")]

use std::collections::HashMap;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};
use std::{env, thread};

use dardo_console::safety::{UserEvent, UserEventKind};
use dardo_linux::monitor::{Monitor, Touched};
use dardo_linux::portal::{DESTINATION, OBJECT, request_path};
use dardo_linux::portal_dbus::start_shortcut_monitor;
use zbus::message::Header;
use zbus::zvariant::{ObjectPath, OwnedObjectPath, OwnedValue, Value};

const GLOBAL_SHORTCUTS: &str = "org.freedesktop.portal.GlobalShortcuts";
const SESSION: &str = "/org/freedesktop/portal/desktop/session/dardo/1";

type Options = HashMap<String, OwnedValue>;

/// The user has these keys for each of the two in the dialog of the desktop.
struct Desktop {
    keys: [&'static str; 2],
    /// What it was asked for: which shortcut, and with which keys.
    asked: Sender<Vec<(String, String)>>,
}

#[zbus::interface(name = "org.freedesktop.portal.GlobalShortcuts")]
impl Desktop {
    async fn create_session(
        &self,
        options: Options,
        #[zbus(header)] header: Header<'_>,
        #[zbus(connection)] bus: &zbus::Connection,
    ) -> OwnedObjectPath {
        let session = HashMap::from([("session_handle", Value::from(SESSION))]);
        answer(bus, &header, &options, session).await
    }

    async fn bind_shortcuts(
        &self,
        _session: OwnedObjectPath,
        shortcuts: Vec<(String, Options)>,
        _window: String,
        options: Options,
        #[zbus(header)] header: Header<'_>,
        #[zbus(connection)] bus: &zbus::Connection,
    ) -> OwnedObjectPath {
        let wanted = |(id, says): &(String, Options)| (id.clone(), text(&says["preferred_trigger"]));
        self.asked.send(shortcuts.iter().map(wanted).collect()).unwrap();
        let bound = shortcuts.iter().zip(self.keys);
        let bound =
            bound.map(|((id, _), keys)| (id.clone(), HashMap::from([("trigger_description", Value::from(keys))])));
        let bound = Value::from(bound.collect::<Vec<_>>());
        answer(bus, &header, &options, HashMap::from([("shortcuts", bound)])).await
    }
}

/// As a portal does it: with a signal of an object that is there for one
/// question.
async fn answer(
    bus: &zbus::Connection,
    header: &Header<'_>,
    options: &Options,
    results: HashMap<&str, Value<'_>>,
) -> OwnedObjectPath {
    let who = header.sender().unwrap();
    let path = OwnedObjectPath::try_from(request_path(who, &text(&options["handle_token"]))).unwrap();
    let request = "org.freedesktop.portal.Request";
    bus.emit_signal(Some(who.as_str()), &path, request, "Response", &(0u32, results))
        .await
        .unwrap();
    path
}

fn text(value: &OwnedValue) -> String {
    value.downcast_ref::<&str>().unwrap().into()
}

fn desktop(keys: [&'static str; 2]) -> (zbus::blocking::Connection, Receiver<Vec<(String, String)>>) {
    let (asked, wanted) = channel();
    let bus = zbus::blocking::connection::Builder::session().unwrap();
    let bus = bus.name(DESTINATION).unwrap().serve_at(OBJECT, Desktop { keys, asked });
    (bus.unwrap().build().unwrap(), wanted)
}

fn enabled() -> bool {
    let enabled = env::var("DARDO_LINUX_E2E").as_deref() == Ok("1");
    if !enabled {
        eprintln!("skipped: run linux/scripts/e2e.sh");
    }
    enabled
}

fn wait_for(what: &str, mut happened: impl FnMut() -> bool) {
    let too_late = Instant::now() + Duration::from_secs(20);
    while !happened() {
        assert!(Instant::now() < too_late, "still waiting for {what}");
        thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn the_keys_for_the_voice_and_those_that_stop_come_from_the_desktop() {
    if !enabled() {
        return;
    }
    let (bus, wanted) = desktop(["Super+Backspace", "Super+Return"]);
    let hands = Touched::default();
    let mut monitor = Monitor::start(|sender| start_shortcut_monitor(sender, hands.clone())).unwrap();
    let both = [("dardo-stop", "LOGO+BackSpace"), ("dardo-talk", "LOGO+Return")];
    assert_eq!(wanted.recv().unwrap(), both.map(|(id, keys)| (id.into(), keys.into())));

    let says = |signal: &str, session: &str, id: &str| {
        let session = ObjectPath::try_from(session).unwrap();
        let body = (session, id, 0u64, HashMap::<&str, Value>::new());
        let sent = bus.emit_signal(None::<&str>, OBJECT, GLOBAL_SHORTCUTS, signal, &body);
        sent.unwrap();
    };
    // One of another program changes nothing here.
    says(
        "Activated",
        "/org/freedesktop/portal/desktop/session/other/1",
        "dardo-stop",
    );
    says("Activated", SESSION, "dardo-talk");
    wait_for("the keys to go down", || hands.talks());
    says("Deactivated", SESSION, "dardo-talk");
    wait_for("the keys to go up", || !hands.talks());
    assert!(!hands.take(), "they stop nothing");
    says("Activated", SESSION, "dardo-stop");
    wait_for("the end", || hands.take());

    let mut seen = vec![];
    wait_for("all of it", || {
        let new: Vec<UserEvent> = monitor.drain().unwrap();
        seen.extend(new.into_iter().map(|event| event.kind));
        seen.len() >= 4
    });
    let talk = [true, false].map(|down| UserEventKind::Talk { down });
    let stop = [UserEventKind::KeyDown { escape: true }; 2];
    assert_eq!(seen, [talk, stop].concat());
    // The next one takes the same name.
    bus.close().unwrap();
}

#[test]
fn without_keys_for_the_voice_it_starts_and_without_those_that_stop_it_does_not() {
    if !enabled() {
        return;
    }
    for (keys, starts) in [(["Meta+Backspace", ""], true), (["", "Meta+Return"], false)] {
        let (bus, _wanted) = desktop(keys);
        let monitor = Monitor::start(|sender| start_shortcut_monitor(sender, Touched::default()));
        assert_eq!(monitor.is_ok(), starts, "{monitor:?}");
        bus.close().unwrap();
    }
}
