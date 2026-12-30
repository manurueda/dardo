//! The shortcut that stops everything, wherever the focus is, and the one for
//! the voice.

use std::collections::HashMap;
use std::env;
use std::sync::mpsc::{Sender, channel};
use std::thread;

use zbus::zvariant::{ObjectPath, OwnedObjectPath, OwnedValue, Value};

use super::answers::parse_shortcuts;
use super::{Options, Portal, e};
use crate::monitor::{self, TalkKeys};
use crate::portal::{DESTINATION, OBJECT};

/// Bind both shortcuts through the GlobalShortcuts portal and report from
/// threads what the user does with them, to the hands too. Fails when the
/// portal backend lacks it, or has no keys to stop Dardo. Without the ones for
/// the voice everything else works.
pub fn start_shortcut_monitor(tx: Sender<monitor::Signal>, hands: monitor::Touched) -> Result<(), String> {
    const GS: &str = "org.freedesktop.portal.GlobalShortcuts";
    let mut p = Portal::connect()?;
    // An unsandboxed client must name an app id on the bus before it can bind
    // GlobalShortcuts; GNOME refuses with "An app id is required". Registering
    // must be the connection's first portal call, and it is best-effort: older
    // portals have no Registry (monitor::bind_error).
    let app_id = monitor::app_id(env::var("DARDO_APP_ID").ok());
    let registered = p
        .conn
        .call_method(
            Some(DESTINATION),
            OBJECT,
            Some("org.freedesktop.host.portal.Registry"),
            "Register",
            &(app_id.as_str(), Options::new()),
        )
        .map(|_| ())
        .map_err(e);
    let session = p.create_session(GS)?;
    let token = p.token();
    let mut o = Options::new();
    o.insert("handle_token", Value::from(token.as_str()));
    // Both at once: a session can bind only once.
    let shortcut = |id, description, keys| {
        let props = [("description", description), ("preferred_trigger", keys)];
        (id, HashMap::from(props.map(|(key, value)| (key, Value::from(value)))))
    };
    let shortcuts = vec![
        shortcut(
            monitor::STOP_SHORTCUT_ID,
            "Stop Dardo (everything it is doing)",
            monitor::STOP_SHORTCUT_TRIGGER,
        ),
        shortcut(
            monitor::TALK_SHORTCUT_ID,
            "Mute and unmute Dardo (hold it to say one thing)",
            monitor::TALK_SHORTCUT_TRIGGER,
        ),
    ];
    let results = p
        .request(
            GS,
            "BindShortcuts",
            &token,
            &(ObjectPath::from(&session), shortcuts, "", o),
        )
        .map_err(|err| monitor::bind_error(err, &app_id, &registered))?;
    // Only a shortcut the compositor bound to real keys can stop the agent.
    let bound = results.get("shortcuts").map(|v| parse_shortcuts(v)).unwrap_or_default();
    monitor::bound_trigger(&bound).map_err(|err| monitor::bind_error(err, &app_id, &registered))?;
    // All of them, in the order in which they come.
    let signals = p.proxy(OBJECT, GS)?.receive_all_signals().map_err(e)?;
    let (say, said) = channel();
    let talk_keys = TalkKeys::of(env::var("XDG_CURRENT_DESKTOP").ok().as_deref());
    let hear = move || {
        let _keep = p;
        for msg in signals {
            let down = match msg.header().member().map(|name| name.as_str()) {
                Some("Activated") => true,
                Some("Deactivated") => false,
                _ => continue,
            };
            let body = msg.body();
            let Ok((handle, id, _ts, _o)) =
                body.deserialize::<(OwnedObjectPath, String, u64, HashMap<String, OwnedValue>)>()
            else {
                continue;
            };
            if handle == session && say.send((id, down)).is_err() {
                return;
            }
        }
    };
    let follow = move || monitor::follow_shortcuts(&said, talk_keys, &hands, &tx);
    let failed = |err| format!("shortcut thread: {err}");
    let thread = |name: &str| thread::Builder::new().name(name.into());
    thread("dardo-signals").spawn(hear).map_err(failed)?;
    thread("dardo-shortcuts").spawn(follow).map_err(failed)?;
    Ok(())
}
