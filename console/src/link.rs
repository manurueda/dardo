//! The brain, in this program: it thinks on a thread of its own, and what
//! both say to each other never leaves the process.

use std::future::pending;
use std::io;
use std::rc::Rc;
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use dardo::{Installed, Outside};
use dardo_kernel::Config;
use dardo_kernel::config::{Now, Refused};
use dardo_kernel::connection::{Connection, Message};
use dardo_kernel::wire::Wire;
use tokio::runtime::{Builder, Runtime};
use tokio::sync::mpsc::UnboundedReceiver;
use tokio::sync::mpsc::error::TryRecvError;
use tokio::sync::watch::Receiver;
use tokio::time::timeout;

use crate::terminal;

/// How long the session has to let go of what it holds when somebody ends
/// the program.
const LET_GO: Duration = Duration::from_millis(300);
/// As of any program that Ctrl+C ends.
const ENDED: i32 = 130;

pub struct Link {
    // In this order: the end of the wire ends the brain, and only then can
    // its thread be waited for.
    pub wire: Wire,
    heard: UnboundedReceiver<Message>,
    /// Who thinks, as the brain finds it out.
    chosen: Receiver<Now>,
    waiting: Runtime,
    brain: Thread,
}

/// Who runs its models. The thread of the brain asks for them.
pub type Outsiders = Box<dyn FnOnce() -> Rc<dyn Outside> + Send>;

/// Those that this computer has.
pub fn installed() -> Outsiders {
    Box::new(|| Rc::new(Installed))
}

/// The brain says nothing any more.
#[derive(Debug, PartialEq)]
pub struct Over;

impl Link {
    pub fn start(config: Config, outside: Outsiders) -> io::Result<Link> {
        let (ours, its) = Connection::pair();
        let chosen = config.chosen.follow();
        let brain = thread::Builder::new()
            .name("brain".into())
            .spawn(move || think(config, outside, its))?;
        let waiting = Builder::new_current_thread().enable_time().build()?;
        Ok(Link::over(ours, chosen, waiting, Thread(Some(brain))))
    }

    /// To a brain that the test plays, on a clock that goes on only while the
    /// link waits: a wait takes no time, and exactly as long as it should.
    #[cfg(any(test, feature = "testing"))]
    pub fn to(brain: Connection) -> io::Result<Link> {
        let mut waiting = Builder::new_current_thread();
        let waiting = waiting.enable_time().start_paused(true).build()?;
        let chosen = Config::default().chosen.follow();
        Ok(Link::over(brain, chosen, waiting, Thread(None)))
    }

    fn over(
        Connection { heard, told }: Connection,
        chosen: Receiver<Now>,
        waiting: Runtime,
        brain: Thread,
    ) -> Link {
        Link {
            wire: Wire::new(told),
            heard,
            chosen,
            waiting,
            brain,
        }
    }

    /// The moment on the clock that it waits by.
    pub fn now(&self) -> Instant {
        let _on_its_clock = self.waiting.enter();
        tokio::time::Instant::now().into_std()
    }

    /// The next thing the brain says, if it says something in that time.
    pub fn hear(&mut self, within: Duration) -> Result<Option<String>, Over> {
        let heard = &mut self.heard;
        let next = match heard.try_recv() {
            Ok(message) => Some(message),
            Err(TryRecvError::Disconnected) => None,
            // Somebody asks between two letters, and to wait for no time at all takes two
            // where the clock of the system ticks slowly.
            Err(TryRecvError::Empty) if within.is_zero() => return Ok(None),
            Err(TryRecvError::Empty) => match self.waiting.block_on(async { timeout(within, heard.recv()).await }) {
                Ok(next) => next,
                Err(_) => return Ok(None),
            },
        };
        match next {
            Some(Message::Text(text)) => Ok(Some(text)),
            // A voice, which nobody plays here.
            Some(Message::Media(_)) => Ok(None),
            None => Err(Over),
        }
    }

    /// A model that was refused since this was last asked.
    pub fn refused(&mut self) -> Option<Refused> {
        self.chosen.has_changed().ok().filter(|is_news| *is_news)?;
        self.chosen.borrow_and_update().refused.last().cloned()
    }

    /// Why it says nothing any more.
    pub fn why_over(&mut self) -> String {
        self.brain.join().unwrap_or("the brain is gone".into())
    }
}

/// The one the brain runs on.
struct Thread(Option<JoinHandle<Result<(), String>>>);

impl Thread {
    /// Waits for its end. What it said, if it ended by itself.
    fn join(&mut self) -> Option<String> {
        match self.0.take()?.join() {
            Ok(ended) => ended.err(),
            Err(_) => Some("the brain stopped because of a mistake in it".into()),
        }
    }
}

impl Drop for Thread {
    fn drop(&mut self) {
        self.join();
    }
}

fn think(config: Config, outside: Outsiders, app: Connection) -> Result<(), String> {
    dardo::keep_no_log();
    let ended = until_they_leave(async {
        let brain = dardo::start(Rc::new(config), outside()).map_err(|why| why.to_string())?;
        brain.attend(app).await.map_err(String::from)
    });
    // Before another one starts they are asked something, and once it was listened for, Unix leaves Ctrl+C to
    // whoever listens.
    let listens = thread::Builder::new().name("dardo-end".into());
    drop(listens.spawn(|| until_they_leave(pending())));
    ended
}

/// Whoever ends the program ends this first.
fn until_they_leave(work: impl Future<Output = Result<(), String>>) -> Result<(), String> {
    match dardo::runtime::run(work) {
        Ok(Some(ended)) => ended,
        Ok(None) => {
            thread::sleep(LET_GO);
            // The thread that has the terminal waits for this one.
            terminal::give_back();
            dardo::leave(ENDED)
        }
        Err(why) => Err(why.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use std::{env, process::Command};

    use dardo_protocol::brain::Empty;
    use dardo_protocol::ev;
    use serde_json::json;

    use super::*;
    use crate::testing::quiet;

    #[cfg(unix)]
    const PRESSES_HOME: &str = "DARDO_TEST_PRESSES_HOME";
    const TALKS_HOME: &str = "DARDO_TEST_TALKS_HOME";

    #[test]
    fn it_carries_what_both_say() {
        let (ours, mut its) = Connection::pair();
        let mut link = Link::to(ours).unwrap();
        link.wire.tell(ev::LIVE_STOP, &Empty {});
        let Ok(Message::Text(heard)) = its.heard.try_recv() else {
            panic!("nothing was said")
        };
        assert!(heard.contains(ev::LIVE_STOP));

        assert_eq!(link.hear(Duration::ZERO), Ok(None));
        its.told.send(Message::Media(vec![0; 16])).unwrap();
        its.told.send(Message::Text("hello".into())).unwrap();
        assert_eq!(link.hear(Duration::ZERO), Ok(None), "a voice");
        assert_eq!(link.hear(Duration::ZERO), Ok(Some("hello".into())));
        drop(its);
        assert_eq!(link.hear(Duration::from_secs(9)), Err(Over));
        assert_eq!(link.why_over(), "the brain is gone");
    }

    #[test]
    fn waiting_takes_as_long_as_it_may() {
        let (ours, _its) = Connection::pair();
        let mut link = Link::to(ours).unwrap();
        let (began, within) = (link.now(), Duration::from_millis(20));
        assert_eq!(link.hear(within), Ok(None));
        assert_eq!(link.now() - began, within);
    }

    #[test]
    fn a_brain_that_ends_says_why() {
        let home = tempfile::tempdir().unwrap();
        let mut link = Link::start(quiet(home.path()), installed()).unwrap();
        // It expects to be told first what kind of a session this is.
        link.wire.tell(ev::LIVE_STOP, &Empty {});
        let ended = loop {
            if link.hear(Duration::from_secs(20)).is_err() {
                break link.why_over();
            }
        };
        assert!(ended.contains("session.create"), "{ended}");
    }

    /// It would stand in the middle of what they type, once a minute for as long as nobody can converse with them.
    #[test]
    fn why_nobody_converses_is_not_in_the_terminal_twice() {
        let home = tempfile::tempdir().unwrap();
        let mut program = Command::new(env::current_exe().unwrap());
        program.args(["link::tests::talks_to_nobody", "--exact"]);
        let ended = program.env(TALKS_HOME, home.path()).output().unwrap();
        assert!(ended.status.success(), "{ended:?}");
        assert_eq!(String::from_utf8_lossy(&ended.stderr), "");
    }

    /// Not a test of its own: the program of the one above.
    #[test]
    fn talks_to_nobody() {
        let Some(home) = env::var_os(TALKS_HOME) else { return };
        let mut link = Link::start(quiet(home.as_ref()), installed()).unwrap();
        link.wire
            .tell(ev::SESSION_CREATE, &json!({"modes": ["dry-run"], "mode": "dry-run"}));
        link.wire.tell(ev::LIVE_START, &json!({"provider": "nobody:m"}));
        let mut hears = || link.hear(Duration::from_secs(20)).expect("a brain that goes on");
        while !hears().expect("why nobody converses").contains("nobody:m") {}
    }

    /// Between two of them they are asked whether the next one may see the screen.
    #[cfg(unix)]
    #[test]
    fn ctrl_c_ends_the_program_when_a_brain_has_ended() {
        let home = tempfile::tempdir().unwrap();
        let mut program = Command::new(env::current_exe().unwrap());
        program.args(["link::tests::presses_ctrl_c", "--exact"]);
        let ended = program.env(PRESSES_HOME, home.path()).output().unwrap();
        assert_eq!(ended.status.code(), Some(ENDED), "{ended:?}");
    }

    /// Not a test of its own: the program of the one above.
    #[cfg(unix)]
    #[test]
    fn presses_ctrl_c() {
        let Some(home) = env::var_os(PRESSES_HOME) else { return };
        drop(Link::start(quiet(home.as_ref()), installed()).unwrap());
        for _ in 0..500 {
            // SAFETY: it is sent to this program alone.
            unsafe { libc::raise(libc::SIGINT) };
            thread::sleep(Duration::from_millis(20));
        }
    }
}
