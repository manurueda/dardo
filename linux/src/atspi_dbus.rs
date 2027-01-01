//! The AT-SPI bus over zbus (Linux only): the registry's applications, the
//! pid behind each connection, who got the keys, and per-object Accessible,
//! Component, Text, Action and EditableText calls. The rules live in `atspi`.
//!
//! Only the end-to-end test runs this, against at-spi2-core and a GTK app.

use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use futures_util::future::{join, join5};
use serde::Serialize;
use serde::de::DeserializeOwned;
use zbus::blocking::{Connection, MessageIterator};
use zbus::zvariant::{DynamicType, OwnedObjectPath, OwnedValue, Type, Value};
use zbus::{MatchRule, block_on, message};

use crate::atspi::{NodeInfo, ObjRef, Source, is_a_press, press_action_index, text_length};

const REGISTRY: &str = "org.a11y.atspi.Registry";
const ROOT: &str = "/org/a11y/atspi/accessible/root";
const ACCESSIBLE: &str = "org.a11y.atspi.Accessible";
const COMPONENT: &str = "org.a11y.atspi.Component";
const TEXT: &str = "org.a11y.atspi.Text";
const EDITABLE: &str = "org.a11y.atspi.EditableText";
const ACTION: &str = "org.a11y.atspi.Action";
const APPLICATION: &str = "org.a11y.atspi.Application";
const COLLECTION: &str = "org.a11y.atspi.Collection";
/// What an app answers instead of an element when there is none.
const NOTHING: &str = "/org/a11y/atspi/null";
/// ATSPI_COORD_TYPE_SCREEN and ATSPI_COORD_TYPE_WINDOW.
const COORD_SCREEN: u32 = 0;
const COORD_WINDOW: u32 = 1;
/// Asked about a page for the first time, Firefox has said all of it after this long, also of a heavy one.
const READY: Duration = Duration::from_millis(500);
/// A Chrome that was woken tells of its page after a tenth of a second. So long it may still come, and who sleeps on for
/// so long never wakes.
const WAKES: Duration = Duration::from_secs(1);
const SLEEPS: Duration = Duration::from_secs(3);

fn e<E: std::fmt::Display>(err: E) -> String {
    format!("at-spi: {err}")
}

/// Nobody answered. An app that knows no such call says so.
fn is_silence(err: &zbus::Error) -> bool {
    match err {
        zbus::Error::MethodError(name, ..) => name.as_str() == "org.freedesktop.DBus.Error.NoReply",
        _ => true,
    }
}

fn element((bus, path): (String, OwnedObjectPath)) -> Option<ObjRef> {
    let path = path.as_str();
    (path != NOTHING).then(|| ObjRef { bus, path: path.into() })
}

/// A copy asks the same bus, with an end of its own.
#[derive(Clone)]
pub struct DbusSource {
    conn: Connection,
    /// The process behind each name of the bus. No name is given twice.
    pids: Arc<Mutex<HashMap<String, u32>>>,
    /// The last element that got the keys.
    keys: Arc<Mutex<Option<ObjRef>>>,
    /// Until when somebody waits for an answer.
    end: Option<Instant>,
    /// One of them did not come.
    is_cut: Arc<AtomicBool>,
    /// Since when a program is asked about its pages, by its name on the bus.
    asked: Arc<Mutex<HashMap<String, Instant>>>,
    /// The programs that were woken, by their names on the bus.
    woken: Arc<Mutex<HashMap<String, Woken>>>,
    /// Those that were seen to look anew at a place.
    looked: Arc<Mutex<HashSet<String>>>,
    /// Since when an element has no name, or a window nothing that has the keys.
    lacks: Arc<Mutex<HashMap<ObjRef, Instant>>>,
}

/// Since when a program knows that somebody reads the screen, and whether it has told of more than its window by then.
struct Woken {
    since: Instant,
    has_told: bool,
}

impl DbusSource {
    /// Connect to the accessibility bus (its address comes from the session
    /// bus), turning toolkit accessibility on for apps that wait for it. The
    /// desktop keeps it on afterwards. `patience`: a busy application must not
    /// stall the client for longer.
    pub fn connect(patience: Duration) -> Result<DbusSource, String> {
        let session = Connection::session().map_err(e)?;
        // org.a11y.Status.IsEnabled = true: GTK4 and Qt only expose their
        // trees once an assistive technology is announced. Best effort.
        let _ = session.call_method(
            Some("org.a11y.Bus"),
            "/org/a11y/bus",
            Some("org.freedesktop.DBus.Properties"),
            "Set",
            &("org.a11y.Status", "IsEnabled", Value::from(true)),
        );
        let address: String = session
            .call_method(
                Some("org.a11y.Bus"),
                "/org/a11y/bus",
                Some("org.a11y.Bus"),
                "GetAddress",
                &(),
            )
            .map_err(e)?
            .body()
            .deserialize()
            .map_err(e)?;
        let conn = zbus::blocking::connection::Builder::address(address.as_str())
            .map_err(e)?
            .method_timeout(patience)
            .build()
            .map_err(e)?;
        Ok(DbusSource {
            conn,
            pids: Arc::default(),
            keys: Arc::default(),
            end: None,
            is_cut: Arc::default(),
            asked: Arc::default(),
            woken: Arc::default(),
            looked: Arc::default(),
            lacks: Arc::default(),
        })
    }

    /// Hears from now on which element gets the keys.
    pub fn follow_the_keys(&self) -> Result<(), String> {
        let rule = MatchRule::builder()
            .msg_type(message::Type::Signal)
            .interface("org.a11y.atspi.Event.Object")
            .map_err(e)?
            .member("StateChanged")
            .map_err(e)?
            .arg(0, "focused")
            .map_err(e)?
            .build();
        let told = MessageIterator::for_match_rule(rule, &self.conn, None).map_err(e)?;
        // Qt only tells it when somebody has asked for it. The others always do.
        let asked = &("object:state-changed:focused",);
        let _: Result<(), String> = self.call(REGISTRY, "/org/a11y/atspi/registry", REGISTRY, "RegisterEvent", asked);
        let keys = self.keys.clone();
        let follow = move || {
            for message in told.flatten() {
                // What comes after these two is another thing in each toolkit.
                let said = message.body().deserialize_unchecked::<(String, i32)>();
                let header = message.header();
                if let (Ok((_, 1)), Some(bus), Some(path)) = (said, header.sender(), header.path())
                    && let Ok(mut keys) = keys.lock()
                {
                    *keys = Some(ObjRef {
                        bus: bus.to_string(),
                        path: path.to_string(),
                    });
                }
            }
        };
        let thread = thread::Builder::new().name("dardo-keys".into()).spawn(follow);
        thread.map(|_| ()).map_err(e)
    }

    async fn ask<B, R>(&self, dest: &str, path: &str, iface: &str, method: &str, body: &B) -> Result<R, String>
    where
        B: Serialize + DynamicType,
        R: DeserializeOwned + Type,
    {
        if self.end.is_some_and(|end| Instant::now() >= end) {
            self.is_cut.store(true, Ordering::Relaxed);
            return Err(e("nobody waits for it any more"));
        }
        let bus = self.conn.inner();
        let reply = bus.call_method(Some(dest), path, Some(iface), method, body).await;
        if reply.as_ref().is_err_and(is_silence) {
            self.is_cut.store(true, Ordering::Relaxed);
        }
        reply.map_err(e)?.body().deserialize::<R>().map_err(e)
    }

    async fn property<T>(&self, dest: &str, path: &str, iface: &str, name: &str) -> Result<T, String>
    where
        T: TryFrom<OwnedValue>,
        T::Error: std::fmt::Display,
    {
        let asked = (iface, name);
        let value: OwnedValue = self
            .ask(dest, path, "org.freedesktop.DBus.Properties", "Get", &asked)
            .await?;
        T::try_from(value).map_err(e)
    }

    /// `[x, y, w, h]`. `None`: it has no place.
    async fn extents(&self, o: &ObjRef, of: u32) -> Option<[i32; 4]> {
        let asked = (of,);
        let place = self
            .ask::<_, (i32, i32, i32, i32)>(&o.bus, &o.path, COMPONENT, "GetExtents", &asked)
            .await;
        place.ok().map(|(x, y, w, h)| [x, y, w, h])
    }

    fn call<B, R>(&self, dest: &str, path: &str, iface: &str, method: &str, body: &B) -> Result<R, String>
    where
        B: Serialize + DynamicType,
        R: DeserializeOwned + Type,
    {
        block_on(self.ask(dest, path, iface, method, body))
    }

    fn prop<T>(&self, dest: &str, path: &str, iface: &str, name: &str) -> Result<T, String>
    where
        T: TryFrom<OwnedValue>,
        T::Error: std::fmt::Display,
    {
        block_on(self.property(dest, path, iface, name))
    }

    fn below(&self, bus: &str, path: &str) -> Result<Vec<ObjRef>, String> {
        let kids: Vec<(String, OwnedObjectPath)> = self.call(bus, path, ACCESSIBLE, "GetChildren", &())?;
        Ok(kids.into_iter().filter_map(element).collect())
    }

    /// Application names for `--private`, with each application's pid.
    pub fn app_names(&mut self) -> Vec<(u32, String)> {
        let mut out = Vec::new();
        for app in self.apps().unwrap_or_default() {
            if let (Some(pid), Some(name)) = (
                self.pid(&app.bus),
                self.prop::<String>(&app.bus, &app.path, ACCESSIBLE, "Name").ok(),
            ) {
                out.push((pid, name));
            }
        }
        out
    }
}

impl Source for DbusSource {
    fn apps(&mut self) -> Result<Vec<ObjRef>, String> {
        self.below(REGISTRY, ROOT)
    }

    fn pid(&mut self, bus: &str) -> Option<u32> {
        let known = self.pids.lock().ok()?.get(bus).copied();
        if known.is_some() {
            return known;
        }
        let pid = self.call(
            "org.freedesktop.DBus",
            "/org/freedesktop/DBus",
            "org.freedesktop.DBus",
            "GetConnectionUnixProcessID",
            &(bus,),
        );
        let pid = pid.ok()?;
        self.pids.lock().ok()?.insert(bus.into(), pid);
        Some(pid)
    }

    /// Everything is asked at once: one by one an app would be asked hundreds
    /// of times for what is around a button.
    fn info(&mut self, o: &ObjRef) -> Result<NodeInfo, String> {
        let (b, p) = (o.bus.as_str(), o.path.as_str());
        let kind = join5(
            self.ask::<_, Vec<String>>(b, p, ACCESSIBLE, "GetInterfaces", &()),
            self.ask::<_, u32>(b, p, ACCESSIBLE, "GetRole", &()),
            self.ask::<_, String>(b, p, ACCESSIBLE, "GetRoleName", &()),
            self.ask::<_, Vec<u32>>(b, p, ACCESSIBLE, "GetState", &()),
            self.extents(o, COORD_SCREEN),
        );
        let names = join(
            self.property::<String>(b, p, ACCESSIBLE, "Name"),
            self.property::<String>(b, p, ACCESSIBLE, "Description"),
        );
        let (kind, (name, description)) = block_on(join(kind, names));
        let (interfaces, role, role_name, states, extents) = kind;
        let is_nowhere = matches!(extents, Some([0, 0, ..]));
        Ok(NodeInfo {
            role: role?,
            role_name: role_name?,
            name: name.unwrap_or_default(),
            description: description.unwrap_or_default(),
            states: states?,
            interfaces: interfaces?,
            extents,
            in_window: is_nowhere.then(|| block_on(self.extents(o, COORD_WINDOW))).flatten(),
        })
    }

    fn children(&mut self, o: &ObjRef) -> Result<Vec<ObjRef>, String> {
        self.below(&o.bus, &o.path)
    }

    fn parent(&mut self, o: &ObjRef) -> Result<Option<ObjRef>, String> {
        self.prop(&o.bus, &o.path, ACCESSIBLE, "Parent").map(element)
    }

    fn at(&mut self, o: &ObjRef, [x, y]: [i32; 2], in_window: bool) -> Option<ObjRef> {
        let of = if in_window { COORD_WINDOW } else { COORD_SCREEN };
        let there = self.call(&o.bus, &o.path, COMPONENT, "GetAccessibleAtPoint", &(x, y, of));
        there.ok().and_then(element)
    }

    fn last_focused(&mut self) -> Option<ObjRef> {
        self.keys.lock().ok()?.clone()
    }

    /// As Orca looks for something: with this state and whatever else it is, the
    /// first one in the order of the window.
    fn with_the_keys(&mut self, window: &ObjRef) -> Option<ObjRef> {
        const FOCUSED: i32 = 1 << 12;
        const ALL: i32 = 1;
        const ANY: i32 = 2;
        const IN_ORDER: u32 = 1;
        let attributes: HashMap<String, String> = HashMap::new();
        let (roles, interfaces): (Vec<i32>, Vec<String>) = (vec![], vec![]);
        let rule = (
            vec![FOCUSED, 0],
            ALL,
            attributes,
            ANY,
            roles,
            ANY,
            interfaces,
            ALL,
            false,
        );
        let asked = (rule, IN_ORDER, 1_i32, true);
        let found = self.call(&window.bus, &window.path, COLLECTION, "GetMatches", &asked);
        let found: Vec<(String, OwnedObjectPath)> = found.ok()?;
        let keys = found.into_iter().find_map(element)?;
        self.lacks.lock().ok()?.remove(window);
        Some(keys)
    }

    fn until(&mut self, end: Instant) {
        self.end = Some(end);
        self.is_cut = Arc::default();
    }

    fn is_cut(&self) -> bool {
        self.is_cut.load(Ordering::Relaxed)
    }

    fn toolkit(&mut self, app: &ObjRef) -> String {
        self.prop(&app.bus, ROOT, APPLICATION, "ToolkitName")
            .unwrap_or_default()
    }

    fn is_new(&mut self, o: &ObjRef) -> bool {
        let Ok(mut asked) = self.asked.lock() else { return false };
        asked.entry(o.bus.clone()).or_insert_with(Instant::now).elapsed() < READY
    }

    fn lacks_it_since_now(&mut self, o: &ObjRef) -> bool {
        let Ok(mut lacks) = self.lacks.lock() else { return false };
        lacks.entry(o.clone()).or_insert_with(Instant::now).elapsed() < READY
    }

    fn is_empty(&mut self, o: &ObjRef) -> bool {
        // How many there are may also count some that nobody can have.
        let first = self.call(&o.bus, &o.path, ACCESSIBLE, "GetChildAtIndex", &(0i32,));
        first.is_ok_and(|first| element(first).is_none())
    }

    /// Orca asks this of everything, and hardly anybody else does: Chrome takes it for the sign of a screen reader.
    fn wake(&mut self, app: &ObjRef) -> bool {
        let _: Result<HashMap<String, String>, _> = self.call(&app.bus, ROOT, ACCESSIBLE, "GetAttributes", &());
        let Ok(mut woken) = self.woken.lock() else { return false };
        // It sleeps again when nobody has asked it for a while.
        let still = woken.get(&app.bus).filter(|one| !one.has_told);
        let since = still.map_or_else(Instant::now, |one| one.since);
        let has_told = false;
        woken.insert(app.bus.clone(), Woken { since, has_told });
        since.elapsed() < SLEEPS
    }

    fn is_waking(&mut self, o: &ObjRef) -> bool {
        let Ok(mut woken) = self.woken.lock() else { return false };
        woken.get_mut(&o.bus).is_some_and(|one| {
            one.has_told = true;
            one.since.elapsed() < WAKES
        })
    }

    fn has_looked(&mut self, o: &ObjRef, now: bool) -> bool {
        let Ok(mut looked) = self.looked.lock() else {
            return false;
        };
        if now {
            looked.insert(o.bus.clone());
        }
        looked.contains(&o.bus)
    }

    fn text(&mut self, o: &ObjRef, max: i32) -> Option<String> {
        let read = |end: i32| self.call(&o.bus, &o.path, TEXT, "GetText", &(0i32, end)).ok();
        let text: String = read(max)?;
        if !text.is_empty() {
            return Some(text);
        }
        // Firefox says nothing when it is asked for more than there is.
        let count: i32 = self.prop(&o.bus, &o.path, TEXT, "CharacterCount").unwrap_or(0);
        if (1..max).contains(&count) {
            read(count)
        } else {
            Some(text)
        }
    }

    fn can_press(&mut self, o: &ObjRef) -> bool {
        let first: Result<String, _> = self.call(&o.bus, &o.path, ACTION, "GetName", &(0i32,));
        first.is_ok_and(|name| is_a_press(&name))
    }

    fn do_action(&mut self, o: &ObjRef, preferred: &[&str]) -> Result<(), String> {
        let actions: Vec<(String, String, String)> = self.call(&o.bus, &o.path, ACTION, "GetActions", &())?;
        if actions.is_empty() {
            return Err("not_in_background: the element has no action".into());
        }
        // GetActions lists the names in the desktop's language; GetName(i)
        // is the untranslated one that `preferred` holds.
        let localized: Vec<String> = actions.iter().map(|a| a.0.clone()).collect();
        let untranslated = |i: i32| -> Option<String> { self.call(&o.bus, &o.path, ACTION, "GetName", &(i,)).ok() };
        // Only a known press-like action: the first action of an unknown
        // element could do anything (delete, expand, open a menu).
        let index = press_action_index(actions.len(), &localized, untranslated, preferred)
            .ok_or("not_in_background: the element has no press action")?;
        let ok: bool = self.call(&o.bus, &o.path, ACTION, "DoAction", &(index,))?;
        if ok {
            Ok(())
        } else {
            Err("bad_command: the action was refused".into())
        }
    }

    fn grab_focus(&mut self, o: &ObjRef) -> Result<(), String> {
        let ok: bool = self.call(&o.bus, &o.path, COMPONENT, "GrabFocus", &())?;
        if ok {
            Ok(())
        } else {
            Err("bad_command: focus was refused".into())
        }
    }

    fn insert_text(&mut self, o: &ObjRef, text: &str) -> Result<(), String> {
        let caret: i32 = self.prop(&o.bus, &o.path, TEXT, "CaretOffset").unwrap_or(-1);
        let position = if caret >= 0 {
            caret
        } else {
            self.prop(&o.bus, &o.path, TEXT, "CharacterCount").unwrap_or(0)
        };
        let toolkit: String = self.prop(&o.bus, ROOT, APPLICATION, "ToolkitName").unwrap_or_default();
        let length = text_length(text, &toolkit) as i32;
        let ok: bool = self.call(&o.bus, &o.path, EDITABLE, "InsertText", &(position, text, length))?;
        if ok {
            Ok(())
        } else {
            Err("bad_command: the field refused the text".into())
        }
    }
}
