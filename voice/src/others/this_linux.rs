//! Follows the programs that PipeWire tells of.

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::process;
use std::rc::Rc;
use std::thread;
use std::time::{Duration, Instant};

use pipewire::channel::{self, Receiver, Sender};
use pipewire::node::{Node, NodeChangeMask, NodeListener};
use pipewire::sys::pw_node_state_PW_NODE_STATE_RUNNING;
use pipewire::{Error, registry};
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};

use super::{Look, News, follow};
use crate::inputs::remote::{LONG, Remote, Turns};
use crate::whom::{Whom, whom_on_linux};

/// PipeWire tells all of them within some milliseconds.
const TELLS_WITHIN: Duration = Duration::from_secs(1);

/// They are followed for as long as this lives.
pub struct Others {
    close: Sender<()>,
}

impl Others {
    /// Whom the user talks to: at once, and each time that they are others.
    pub fn watch() -> (Others, UnboundedReceiver<Vec<Whom>>) {
        let (told, them) = unbounded_channel();
        let (close, closed) = channel::channel();
        // Without a thread nobody tells of them, and everything else works.
        let _ = thread::Builder::new()
            .name("others".into())
            .spawn(move || watch(closed, &told));
        (Others { close }, them)
    }
}

impl Drop for Others {
    fn drop(&mut self) {
        let _ = self.close.send(());
    }
}

fn watch(closed: Receiver<()>, told: &UnboundedSender<Vec<Whom>>) {
    let Ok(turns) = Turns::new() else {
        return;
    };
    let is_closed = Rc::new(Cell::new(false));
    let close = is_closed.clone();
    let _closed = closed.attach(turns.inside(), move |()| close.set(true));
    let mut programs: Option<Programs> = None;
    let look = || {
        // When PipeWire ends, all that it told is over. It may begin again,
        // and nobody says that.
        programs.take_if(|programs| programs.remote.is_gone());
        if programs.is_none() {
            programs = Programs::connect(&turns).ok();
        }
        let there = programs.as_ref().filter(|programs| !programs.remote.is_gone());
        Look {
            them: there
                .map(|programs| programs.remote.graph.borrow().them())
                .unwrap_or_default(),
            sure: there.is_some(),
        }
    };
    let news = |limit: Option<Duration>| {
        let is_news = turns.next(limit.unwrap_or(LONG));
        match is_closed.get() {
            true => Some(News::Over),
            false => is_news.then_some(News::Changed),
        }
    };
    follow(look, news, told);
}

/// The programs that take sound, and what listens to each of them.
type Streams = Rc<RefCell<BTreeMap<u32, (NodeListener, Node)>>>;

struct Programs {
    /// These end before what they listen to.
    _listener: registry::Listener,
    _streams: Streams,
    remote: Remote,
}

impl Programs {
    fn connect(turns: &Turns) -> Result<Programs, Error> {
        let remote = Remote::connect(turns)?;
        let streams = Streams::default();
        let (registry, graph) = (remote.registry.clone(), remote.graph.clone());
        let (comes, goes) = (streams.clone(), streams.clone());
        let listener = remote.registry.add_listener_local().global(move |global| {
            // One of them may take what the computer plays: that is told by
            // its links.
            if global.props.and_then(|props| props.get("media.class")) != Some("Stream/Input/Audio") {
                return;
            }
            // The list says neither whether it runs nor whose process it is.
            let Ok(node) = registry.bind::<Node, _>(global) else {
                return;
            };
            let (id, graph) = (global.id, graph.clone());
            let listener = node.add_listener_local().info(move |says| {
                let mut graph = graph.borrow_mut();
                let stream = graph.stream(id);
                stream.runs = says.as_raw().state == pw_node_state_PW_NODE_STATE_RUNNING;
                if says.change_mask().contains(NodeChangeMask::PROPS)
                    && let Some(props) = says.props()
                {
                    stream.who = whom_on_linux(|key| props.get(key), process::id());
                }
            });
            let listener = listener.register();
            comes.borrow_mut().insert(id, (listener, node));
        });
        let listener = listener.global_remove(move |id| drop(goes.borrow_mut().remove(&id)));
        let programs = Programs {
            _listener: listener.register(),
            _streams: streams,
            remote,
        };
        // Once for the list, and once for what it asked about each of them.
        let limit = Instant::now() + TELLS_WITHIN;
        let _ = programs.remote.catches_up(turns, limit) && programs.remote.catches_up(turns, limit);
        Ok(programs)
    }
}
