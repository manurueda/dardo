//! What the user does with the mouse and the keyboard, watched without
//! taking it away from the other apps.
//!
//! X11: XInput2 raw events on the root window (every key, button and motion,
//! whatever window has focus). In Drive mode Dardo posts through XTest, so what
//! comes from there is its own: it carries `EVENT_TAG` and the arbiter ignores
//! it. In any other mode it is a user who sits elsewhere (x11vnc and the like).
//!
//! Wayland: a client can not see global keys. The GlobalShortcuts portal
//! binds a stop shortcut the user confirms in the compositor; any activation
//! stops everything at once. A second one is for the voice.
//!
//! The OS side runs on its own thread and sends here through a channel.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, TryRecvError, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use dardo_console::safety::{EVENT_TAG, UserEvent, UserEventKind};
use dardo_console::session::{UNSEEN, UserMonitor};
use dardo_protocol::Mode;

/// XInput2 raw event types (XI2.h).
pub const XI_RAW_KEY_PRESS: u16 = 13;
pub const XI_RAW_KEY_RELEASE: u16 = 14;
pub const XI_RAW_BUTTON_PRESS: u16 = 15;
pub const XI_RAW_BUTTON_RELEASE: u16 = 16;
pub const XI_RAW_MOTION: u16 = 17;

/// Whether the user pressed or turned something, for the hands: in the middle
/// of a line nobody reads the channel.
#[derive(Debug, Clone, Default)]
pub struct Touched {
    something: Arc<AtomicBool>,
    talk_keys: Arc<AtomicBool>,
    /// When the hands themselves last pressed a shortcut.
    own: Arc<Mutex<Option<Instant>>>,
}

impl Touched {
    /// Control alone is none of it: it is for the voice, and the hands wait
    /// until it is up.
    pub fn note(&self, event: &UserEvent) {
        let kind = event.kind;
        if event.tag != EVENT_TAG
            && matches!(
                kind,
                UserEventKind::KeyDown { .. } | UserEventKind::MouseDown | UserEventKind::Scroll
            )
        {
            self.stop();
        }
    }

    /// They pressed the shortcut, or end the program.
    pub fn stop(&self) {
        self.something.store(true, Ordering::Relaxed);
    }

    /// Since this was last asked.
    pub fn take(&self) -> bool {
        self.something.swap(false, Ordering::Relaxed)
    }

    /// Whether the user holds the keys that the desktop has for the voice.
    pub fn talks(&self) -> bool {
        self.talk_keys.load(Ordering::Relaxed)
    }

    pub fn note_talk_keys(&self, down: bool) {
        self.talk_keys.store(down, Ordering::Relaxed);
    }

    /// The hands on Wayland press a shortcut now. When the desktop tells of
    /// one, it does not say whose keys these were.
    pub fn note_own_shortcut(&self) {
        *self.own.lock().unwrap_or_else(PoisonError::into_inner) = Some(Instant::now());
    }

    /// Whether one that the desktop tells of now may be that one.
    pub fn may_be_own(&self) -> bool {
        let own = *self.own.lock().unwrap_or_else(PoisonError::into_inner);
        own.is_some_and(|at| at.elapsed() < TOLD_WITHIN)
    }
}

/// The keys that mean something by themselves, by their codes on the
/// keyboards here.
#[derive(Debug, Default)]
pub struct Codes {
    pub escape: Vec<u32>,
    pub control: Vec<u32>,
}

/// One raw XI2 event to a user event. `own`: the devices that only Dardo uses.
pub fn from_raw(evtype: u16, detail: u32, sourceid: u16, codes: &Codes, own: &[u16], t: f64) -> Option<UserEvent> {
    let kind = match evtype {
        XI_RAW_KEY_PRESS | XI_RAW_KEY_RELEASE if codes.control.contains(&detail) => UserEventKind::Control {
            down: evtype == XI_RAW_KEY_PRESS,
        },
        XI_RAW_KEY_PRESS => UserEventKind::KeyDown {
            escape: codes.escape.contains(&detail),
        },
        XI_RAW_KEY_RELEASE => UserEventKind::KeyUp,
        XI_RAW_BUTTON_PRESS if (4..=7).contains(&detail) => UserEventKind::Scroll,
        XI_RAW_BUTTON_PRESS => UserEventKind::MouseDown,
        XI_RAW_BUTTON_RELEASE if (4..=7).contains(&detail) => return None,
        XI_RAW_BUTTON_RELEASE => UserEventKind::MouseUp,
        XI_RAW_MOTION => UserEventKind::MouseMove,
        _ => return None,
    };
    let tag = if own.contains(&sourceid) { EVENT_TAG } else { 0 };
    Some(UserEvent { kind, tag, t })
}

/// XTest devices are named "Virtual core XTEST pointer" / "... keyboard".
pub fn is_xtest_device(name: &str) -> bool {
    name.contains("XTEST")
}

/// Shortcut id bound through the GlobalShortcuts portal.
pub const STOP_SHORTCUT_ID: &str = "dardo-stop";
/// What Dardo proposes: Super+Backspace. It has to be free. GNOME keeps Super+Escape
/// and Super+Shift+Escape for itself, and its portal says all the same that they
/// are bound: they would stop nothing.
pub const STOP_SHORTCUT_TRIGGER: &str = "LOGO+BackSpace";

/// The one for the voice: a short press mutes and unmutes, a long one says one
/// thing.
pub const TALK_SHORTCUT_ID: &str = "dardo-talk";
/// Super+Enter, which has to be free as well. By their sources nothing has it
/// in Mutter, GNOME Shell and gnome-settings-daemon, nor in KWin and Plasma.
/// Where the user gave it to something else, the desktop asks them for others.
pub const TALK_SHORTCUT_TRIGGER: &str = "LOGO+Return";

/// The desktop tells of a shortcut some hundredths of a second after it was
/// pressed, or later when it has a lot to do.
const TOLD_WITHIN: Duration = Duration::from_millis(500);
/// While they are held GNOME says so again and again, for the first time after
/// half a second. So after this without a word they are up. For whoever has
/// made the repeats of their keyboard later than this, or has none, a long
/// press ends here: what they say after it is not heard.
const REPEATS_WITHIN: Duration = Duration::from_secs(1);
/// Super goes up a little later than the other key, and nobody tells when.
const RISES_WITHIN: Duration = Duration::from_millis(300);

/// The keys for the voice, by what the desktop says of them.
///
/// GNOME does not always say that they went up. It looks for a key that goes up
/// by the modifiers that are down at that moment (`process_event` in Mutter's
/// src/core/keybindings.c), and finds nothing once Super is up. But as its
/// portal does not ask it to leave repeats out (`globalshortcuts.c` in
/// xdg-desktop-portal-gnome has no `META_KEY_BINDING_IGNORE_AUTOREPEAT`), it
/// says that they are down for as long as they are. KDE says both once,
/// whatever goes up first (globalshortcutsregistry.cpp in kglobalacceld).
#[derive(Debug, Default)]
pub struct TalkKeys {
    /// This desktop does so.
    repeats: bool,
    are: Are,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
enum Are {
    #[default]
    Up,
    /// And when the desktop last said so.
    Down(f64),
    /// One of them is up, and the other may still be on its way.
    Rising,
}

impl TalkKeys {
    /// `desktop`: what `XDG_CURRENT_DESKTOP` says.
    pub fn of(desktop: Option<&str>) -> TalkKeys {
        TalkKeys {
            repeats: desktop.is_some_and(|names| names.split(':').any(|name| name == "GNOME")),
            are: Are::Up,
        }
    }

    /// How long nobody says anything of them, and that says something, too.
    fn patience(&self) -> Option<Duration> {
        match self.are {
            Are::Up => None,
            Are::Down(_) => self.repeats.then_some(REPEATS_WITHIN),
            Are::Rising => Some(RISES_WITHIN),
        }
    }

    /// `said`: that they went down or up, or nothing for as long as its
    /// patience. What is new for the voice, and when it was so.
    fn hear(&mut self, said: Option<bool>, t: f64) -> Option<UserEvent> {
        let was = self.are;
        self.are = match (said, was) {
            (Some(true), _) => Are::Down(t),
            (Some(false), Are::Down(_)) => Are::Rising,
            (Some(false), _) => was,
            (None, _) => Are::Up,
        };
        let (down, t) = match (was, self.are) {
            (Are::Up | Are::Rising, Are::Down(t)) => (true, t),
            // No repeat comes that late. They press them again, and it kept to itself that they had gone up.
            (Are::Down(last), Are::Down(t)) if t - last > REPEATS_WITHIN.as_secs_f64() => (true, t),
            (Are::Down(_), Are::Rising) => (false, t),
            (Are::Down(last), Are::Up) => (false, last),
            _ => return None,
        };
        let kind = UserEventKind::Talk { down };
        Some(UserEvent { kind, tag: 0, t })
    }
}

/// What the portal says of the shortcuts, for the session and for the hands,
/// until one of them ends. `said`: which one, and whether it went down.
pub fn follow_shortcuts(said: &Receiver<(String, bool)>, mut keys: TalkKeys, hands: &Touched, tx: &Sender<Signal>) {
    let start = Instant::now();
    loop {
        let next = match keys.patience() {
            Some(limit) => said.recv_timeout(limit),
            None => said.recv().map_err(|_| RecvTimeoutError::Disconnected),
        };
        let t = start.elapsed().as_secs_f64();
        let signal = match next {
            // The microphone is the user's to switch on, and a model that is
            // used to a Mac may press Cmd+Return to send something.
            Ok((id, true)) if id == TALK_SHORTCUT_ID && hands.may_be_own() => None,
            Ok((id, down)) if id == TALK_SHORTCUT_ID => keys.hear(Some(down), t).map(Signal::User),
            Ok((id, true)) => shortcut_activated(&id, hands),
            Ok(_) => None,
            Err(RecvTimeoutError::Timeout) => keys.hear(None, t).map(Signal::User),
            Err(RecvTimeoutError::Disconnected) => return,
        };
        hands.note_talk_keys(keys.are != Are::Up);
        if signal.is_some_and(|signal| tx.send(signal).is_err()) {
            return;
        }
    }
}

/// What the OS side sends to the session.
#[derive(Debug, Clone, PartialEq)]
pub enum Signal {
    /// A key, button or pointer event: Esc twice and user takeover are the
    /// core arbiter's call.
    User(UserEvent),
    /// The stop shortcut: stop everything at once.
    Stop,
}

/// What the session is told of the shortcut that stops. The hands stop at once.
pub fn shortcut_activated(id: &str, hands: &Touched) -> Option<Signal> {
    if id != STOP_SHORTCUT_ID {
        return None;
    }
    hands.stop();
    Some(Signal::Stop)
}

/// The stop shortcut only counts when the compositor says which keys trigger
/// it (`trigger_description` from BindShortcuts): a binding the user never
/// confirmed, or one with no keys, is no way to stop the agent.
pub fn bound_trigger(shortcuts: &[(String, String)]) -> Result<String, String> {
    shortcuts
        .iter()
        .find(|(id, trigger)| id == STOP_SHORTCUT_ID && !trigger.trim().is_empty())
        .map(|(_, trigger)| trigger.trim().to_string())
        .ok_or_else(|| "the compositor bound no keys to the stop shortcut".into())
}

/// The app id Dardo registers with the portal before binding the stop
/// shortcut: GNOME refuses BindShortcuts from an unregistered host app with
/// "An app id is required". The portal accepts an id only when
/// a `.desktop` file of that basename is installed, and what it starts too.
/// That is the one in `packaging/`; DARDO_APP_ID names another one (for
/// example the id a package manager gave the AppImage).
pub const DEFAULT_APP_ID: &str = "ai.dardo.app";

pub fn app_id(env: Option<String>) -> String {
    env.map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| DEFAULT_APP_ID.into())
}

/// Registering is best-effort: portals before xdg-desktop-portal 1.19 have
/// no Registry, and KDE and wlroots bind shortcuts without one. Only when
/// binding then fails does the registration error matter, so it is added
/// to the bind error instead of stopping the monitor on its own.
pub fn bind_error(err: String, app_id: &str, registered: &Result<(), String>) -> String {
    match registered {
        Ok(()) => err,
        Err(why) => format!(
            "{err}; registering the portal app id {app_id:?} failed ({why}): install {app_id}.desktop \
             or set DARDO_APP_ID to the id of an installed .desktop file"
        ),
    }
}

/// Two Escape presses at the same instant: the core arbiter's "Esc twice",
/// which stops everything. How a stop reaches the session.
fn stop_events(t: f64) -> [UserEvent; 2] {
    let esc = UserEvent {
        kind: UserEventKind::KeyDown { escape: true },
        tag: 0,
        t,
    };
    [esc, esc]
}

/// The session's end of the monitor thread.
#[derive(Debug)]
pub struct Monitor {
    signals: Receiver<Signal>,
    start: Instant,
}

impl Monitor {
    /// `watch` starts the side of the system, which sends what it sees.
    pub fn start(watch: impl FnOnce(Sender<Signal>) -> Result<(), String>) -> Result<Monitor, String> {
        let (sender, signals) = channel();
        watch(sender)?;
        Ok(Monitor {
            signals,
            start: Instant::now(),
        })
    }

    /// What the user did since the last call. Never blocks. An error: the
    /// thread is gone (lost X connection, portal closed).
    pub fn drain(&mut self) -> Result<Vec<UserEvent>, String> {
        let mut out = Vec::new();
        loop {
            match self.signals.try_recv() {
                Ok(Signal::User(e)) => out.push(e),
                Ok(Signal::Stop) => out.extend(stop_events(self.start.elapsed().as_secs_f64())),
                Err(TryRecvError::Empty) => return Ok(out),
                Err(TryRecvError::Disconnected) => return Err(UNSEEN.into()),
            }
        }
    }
}

/// What the user does, as a session asks for it. A mode that acts needs a way
/// for the user to stop it.
pub fn user(mode: Mode, monitor: Result<Monitor, String>) -> Result<UserMonitor, String> {
    match monitor {
        Ok(mut monitor) => Ok(Box::new(move || monitor.drain())),
        Err(_) if mode.posts_nothing() => Ok(Box::new(|| Ok(vec![]))),
        Err(why) => Err(format!(
            "{} mode needs a way to stop Dardo: Esc twice on X11, or on Wayland the shortcut that you confirm, which \
             GNOME has since version 48. {}",
            mode.as_str(),
            instead(&why)
        )),
    }
}

/// What whoever cannot use this desktop as it is can do.
pub fn instead(why: &str) -> String {
    format!(
        "There is none here. Log in to a session with X11 (Xorg), or watch first with --mode dry-run. What the \
         desktop says: {why}"
    )
}

#[cfg(test)]
mod tests {
    use dardo_console::safety::{Decision, InputArbiter};

    use super::*;

    #[test]
    fn the_portal_app_id_defaults_and_can_be_overridden() {
        assert_eq!(app_id(None), DEFAULT_APP_ID);
        assert_eq!(app_id(Some("  ".into())), DEFAULT_APP_ID);
        assert_eq!(app_id(Some("io.example.Dardo".into())), "io.example.Dardo");
    }

    #[test]
    fn the_package_has_the_file_of_that_id() {
        let file = format!("{}/packaging/{DEFAULT_APP_ID}.desktop", env!("CARGO_MANIFEST_DIR"));
        let starts = std::fs::read_to_string(&file).expect(&file);
        assert!(starts.lines().any(|line| line == "Exec=dardo"), "{starts}");
    }

    #[test]
    fn a_failed_registration_is_named_only_when_binding_fails() {
        let bind = "An app id is required".to_string();
        assert_eq!(bind_error(bind.clone(), DEFAULT_APP_ID, &Ok(())), bind);
        let e = bind_error(bind, "ai.dardo.app", &Err("App info not found".into()));
        assert!(e.starts_with("An app id is required; registering"), "{e}");
        assert!(e.contains("ai.dardo.app.desktop") && e.contains("DARDO_APP_ID"), "{e}");
    }

    /// Esc, and Control on the left and on the right.
    fn codes() -> Codes {
        Codes {
            escape: vec![9],
            control: vec![37, 105],
        }
    }

    #[test]
    fn raw_events_map_and_xtest_is_tagged() {
        let esc = codes();
        let key = from_raw(XI_RAW_KEY_PRESS, 9, 3, &esc, &[4, 5], 1.0).unwrap();
        assert_eq!((key.kind, key.tag), (UserEventKind::KeyDown { escape: true }, 0));
        let ours = from_raw(XI_RAW_KEY_PRESS, 9, 5, &esc, &[4, 5], 1.0).unwrap();
        assert_eq!(ours.tag, EVENT_TAG);
        assert_eq!(
            from_raw(XI_RAW_KEY_PRESS, 38, 3, &esc, &[], 1.0).unwrap().kind,
            UserEventKind::KeyDown { escape: false }
        );
        assert_eq!(
            from_raw(XI_RAW_BUTTON_PRESS, 4, 3, &esc, &[], 1.0).unwrap().kind,
            UserEventKind::Scroll
        );
        assert_eq!(from_raw(XI_RAW_BUTTON_RELEASE, 5, 3, &esc, &[], 1.0), None);
        assert_eq!(
            from_raw(XI_RAW_BUTTON_PRESS, 1, 3, &esc, &[], 1.0).unwrap().kind,
            UserEventKind::MouseDown
        );
        assert_eq!(
            from_raw(XI_RAW_MOTION, 0, 3, &esc, &[], 1.0).unwrap().kind,
            UserEventKind::MouseMove
        );
        assert_eq!(from_raw(2, 0, 3, &esc, &[], 1.0), None);
        for key in [37, 105] {
            for (event, down) in [(XI_RAW_KEY_PRESS, true), (XI_RAW_KEY_RELEASE, false)] {
                let control = from_raw(event, key, 3, &esc, &[], 1.0).unwrap();
                assert_eq!((control.kind, control.tag), (UserEventKind::Control { down }, 0));
            }
        }
        assert!(is_xtest_device("Virtual core XTEST keyboard"));
        assert!(!is_xtest_device("AT Translated Set 2 keyboard"));
    }

    #[test]
    fn a_press_of_the_user_is_known_in_the_middle_of_a_line() {
        let touched = Touched::default();
        let hands = touched.clone();
        for (event, key, source, is_one) in [
            (XI_RAW_KEY_PRESS, 38, 3, true),
            (XI_RAW_BUTTON_PRESS, 1, 3, true),
            // Control, which is for the voice. The agent's own, a finger that
            // goes up, and a nudge.
            (XI_RAW_KEY_PRESS, 37, 3, false),
            (XI_RAW_KEY_PRESS, 38, 5, false),
            (XI_RAW_KEY_RELEASE, 38, 3, false),
            (XI_RAW_MOTION, 0, 3, false),
        ] {
            touched.note(&from_raw(event, key, source, &codes(), &[5], 0.0).unwrap());
            assert_eq!((hands.take(), hands.take()), (is_one, false), "{event} of {source}");
        }
    }

    fn started() -> (Monitor, Sender<Signal>) {
        let mut system = None;
        let monitor = Monitor::start(|sender| {
            system = Some(sender);
            Ok(())
        });
        (monitor.unwrap(), system.unwrap())
    }

    fn stops(events: Vec<UserEvent>) -> bool {
        let mut arbiter = InputArbiter::default();
        events
            .into_iter()
            .any(|event| arbiter.observe(event, true) == Decision::StopAll)
    }

    #[test]
    fn a_stop_is_esc_twice_to_the_core_and_the_end_of_the_watch_an_error() {
        let (mut monitor, system) = started();
        assert_eq!(monitor.drain(), Ok(vec![]));
        let key = from_raw(XI_RAW_KEY_PRESS, 38, 3, &codes(), &[], 0.1).unwrap();
        system.send(Signal::User(key)).unwrap();
        assert_eq!(monitor.drain(), Ok(vec![key]));
        let hands = Touched::default();
        assert_eq!((shortcut_activated("other", &hands), hands.take()), (None, false));
        system
            .send(shortcut_activated(STOP_SHORTCUT_ID, &hands).unwrap())
            .unwrap();
        assert!(hands.take(), "they stop in the middle of a line");
        assert!(stops(monitor.drain().unwrap()));
        drop(system);
        assert_eq!(
            [monitor.drain(), monitor.drain()],
            [Err(UNSEEN.into()), Err(UNSEEN.into())]
        );
    }

    /// What the voice hears of its keys, and how long it takes until the hands
    /// may go on. `said`: when the desktop said that they went down or up.
    fn talks(desktop: &str, said: &[(f64, bool)]) -> (Vec<(f64, bool)>, f64) {
        let (mut keys, mut told) = (TalkKeys::of(Some(desktop)), vec![]);
        let mut said = said.iter().copied().peekable();
        let mut t = 0.0;
        loop {
            let ends = keys.patience().map(|limit| t + limit.as_secs_f64());
            let next = said.next_if(|(at, _)| ends.is_none_or(|ends| *at < ends));
            t = match (next, ends) {
                (Some((at, _)), _) | (None, Some(at)) => at,
                (None, None) => return (told, t),
            };
            told.extend(keys.hear(next.map(|(_, down)| down), t).map(|event| match event.kind {
                UserEventKind::Talk { down } => (event.t, down),
                other => panic!("{other:?}"),
            }));
        }
    }

    #[test]
    fn the_keys_for_the_voice_are_told_once_down_and_once_up() {
        // As KDE says it, however long they are held.
        let long = [(1.0, true), (9.0, false)];
        assert_eq!(talks("KDE", &long), (long.to_vec(), 9.3), "Super is up a moment later");
        // GNOME says it again and again.
        let held = [(1.0, true), (1.5, true), (1.53, true), (1.56, true), (1.58, false)];
        assert_eq!(talks("ubuntu:GNOME", &held).0, [(1.0, true), (1.58, false)]);
        let twice = [(1.0, true), (1.1, false), (1.2, true), (1.3, false)];
        assert_eq!(talks("GNOME", &twice), (twice.to_vec(), 1.6));
    }

    /// When Super goes up first it says nothing at all.
    #[test]
    fn on_gnome_they_are_up_when_it_says_no_more_that_they_are_down() {
        assert_eq!(talks("GNOME", &[(1.0, true)]), (vec![(1.0, true), (1.0, false)], 2.0));
        let held = [(1.0, true), (1.5, true), (1.75, true)];
        assert_eq!(talks("GNOME", &held), (vec![(1.0, true), (1.75, false)], 2.75));
        // The next time is a new one.
        let (told, _) = talks("GNOME", &[(1.0, true), (4.0, true), (4.1, false)]);
        assert_eq!(told, [(1.0, true), (1.0, false), (4.0, true), (4.1, false)]);
    }

    /// The voice has given up the first press by then, and this one would be for nobody.
    #[test]
    fn whoever_presses_them_again_is_told_also_when_nobody_said_that_they_went_up() {
        let pressed = [(1.0, true), (200.0, true), (201.0, false)];
        assert_eq!(talks("KDE", &pressed).0, pressed);
        // A desktop that repeats them says nothing new with that.
        let repeats = [(1.0, true), (1.6, true), (1.63, true), (1.66, true), (1.7, false)];
        assert_eq!(talks("KDE", &repeats).0, [(1.0, true), (1.7, false)]);
    }

    #[test]
    fn a_shortcut_reaches_the_session_and_the_hands() {
        let (portal, said) = channel();
        let (tx, signals) = channel();
        let hands = Touched::default();
        // The last one of the agent is long over.
        *hands.own.lock().unwrap() = Instant::now().checked_sub(TOLD_WITHIN);
        for (id, down) in [
            ("other", true),
            (STOP_SHORTCUT_ID, true),
            (STOP_SHORTCUT_ID, false),
            (TALK_SHORTCUT_ID, true),
        ] {
            portal.send((id.to_string(), down)).unwrap();
        }
        drop(portal);
        follow_shortcuts(&said, TalkKeys::default(), &hands, &tx);
        assert_eq!(signals.try_recv(), Ok(Signal::Stop));
        let Ok(Signal::User(talk)) = signals.try_recv() else {
            panic!("the voice hears nothing of its keys");
        };
        assert_eq!((talk.kind, talk.tag), (UserEventKind::Talk { down: true }, 0));
        assert!(signals.try_recv().is_err() && hands.take() && hands.talks());
    }

    #[test]
    fn a_shortcut_of_the_agent_stops_it_and_switches_no_microphone_on() {
        let (portal, said) = channel();
        let (tx, signals) = channel();
        let hands = Touched::default();
        hands.note_own_shortcut();
        for (id, down) in [
            (TALK_SHORTCUT_ID, true),
            (TALK_SHORTCUT_ID, false),
            (STOP_SHORTCUT_ID, true),
        ] {
            portal.send((id.to_string(), down)).unwrap();
        }
        drop(portal);
        follow_shortcuts(&said, TalkKeys::default(), &hands, &tx);
        assert_eq!(signals.try_iter().collect::<Vec<_>>(), [Signal::Stop]);
        assert!(!hands.talks());
    }

    #[test]
    fn only_a_mode_that_acts_needs_a_way_to_stop_it() {
        let none = || Monitor::start(|_| Err("An app id is required".into()));
        for mode in [Mode::DryRun, Mode::Guide] {
            let mut user = user(mode, none()).unwrap();
            assert!((0..5).all(|_| user() == Ok(vec![])), "nobody stopped it");
        }
        let why = user(Mode::Background, none()).err().unwrap();
        assert!(why.starts_with("background mode needs a way to stop"), "{why}");
        assert!(
            why.contains("--mode dry-run") && why.ends_with(": An app id is required"),
            "{why}"
        );
        let (monitor, system) = started();
        let mut user = user(Mode::Background, Ok(monitor)).unwrap();
        system.send(Signal::Stop).unwrap();
        assert!(stops(user().unwrap()) && user() == Ok(vec![]));
    }

    /// And whoever reads the guides knows them.
    #[test]
    fn the_keys_that_stop_it_are_none_that_a_desktop_keeps_for_itself() {
        assert!(!STOP_SHORTCUT_TRIGGER.ends_with("Escape"), "{STOP_SHORTCUT_TRIGGER}");
        assert_ne!(STOP_SHORTCUT_TRIGGER, TALK_SHORTCUT_TRIGGER);
        let guides = [include_str!("../README.md"), include_str!("../packaging/README.txt")];
        for keys in ["Super+Backspace", "Super+Enter"] {
            assert!(guides.iter().all(|guide| guide.contains(keys)), "{keys}");
        }
    }

    #[test]
    fn the_stop_shortcut_needs_keys_the_compositor_bound() {
        let s = |id: &str, t: &str| (id.to_string(), t.to_string());
        assert_eq!(
            bound_trigger(&[s(STOP_SHORTCUT_ID, "Press <super>BackSpace")]),
            Ok("Press <super>BackSpace".into())
        );
        assert!(bound_trigger(&[s(STOP_SHORTCUT_ID, "  ")]).is_err());
        assert!(bound_trigger(&[s("other", "Ctrl+Q")]).is_err());
        // Without the keys for the voice it can be stopped all the same, and
        // not the other way round.
        let both = |stop, talk| bound_trigger(&[s(STOP_SHORTCUT_ID, stop), s(TALK_SHORTCUT_ID, talk)]);
        assert_eq!(both("Meta+Backspace", ""), Ok("Meta+Backspace".into()));
        assert!(both("", "Meta+Return").is_err());
        assert!(bound_trigger(&[]).is_err());
    }
}
