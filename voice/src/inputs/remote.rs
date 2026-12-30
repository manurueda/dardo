//! What PipeWire tells, and the turns in which it does: nothing comes but
//! while somebody waits for it here.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::{Duration, Instant};

use pipewire::context::ContextRc;
use pipewire::core::{self, CoreRc, PW_ID_CORE};
use pipewire::loop_::Loop;
use pipewire::main_loop::MainLoopRc;
use pipewire::registry::{self, RegistryRc};
use pipewire::{Error, init};

use super::graph::Graph;

/// For whoever waits for news, however long it takes.
pub const LONG: Duration = Duration::from_secs(3_600);

/// The turns of one thread, for as long as this lives.
pub struct Turns {
    context: ContextRc,
    mainloop: MainLoopRc,
}

impl Turns {
    pub fn new() -> Result<Turns, Error> {
        init();
        let mainloop = MainLoopRc::new(None)?;
        let context = ContextRc::new(&mainloop, None)?;
        // Once, and not for each turn: between two of them PipeWire 1.0 takes
        // any thread for this one, and would hand out the sound on its own
        // (`loop_invoke` in its loop.c). SAFETY: this stays on this thread,
        // and leaves it when it ends.
        unsafe { mainloop.loop_().enter() };
        Ok(Turns { context, mainloop })
    }

    pub fn inside(&self) -> &Loop {
        self.mainloop.loop_()
    }

    /// Until something came, or for so long. `false`: nothing did.
    pub fn next(&self, limit: Duration) -> bool {
        // SAFETY: `new` has entered it.
        unsafe { self.inside().iterate_unguarded(limit) > 0 }
    }

    /// `false`: it did not become so until then.
    pub fn until(&self, limit: Instant, is_so: impl Fn() -> bool) -> bool {
        while !is_so() {
            let left = limit.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return false;
            }
            self.next(left);
        }
        true
    }
}

impl Drop for Turns {
    fn drop(&mut self) {
        // SAFETY: `new` has entered it, on this thread.
        unsafe { self.inside().leave() };
    }
}

/// One connection to PipeWire.
pub struct Remote {
    /// They end before what they listen to.
    _listeners: (core::Listener, registry::Listener),
    pub registry: RegistryRc,
    pub core: CoreRc,
    pub graph: Rc<RefCell<Graph>>,
    is_gone: Rc<Cell<bool>>,
    /// What it has not answered yet.
    asked: Rc<Cell<Option<i32>>>,
}

impl Remote {
    pub fn connect(turns: &Turns) -> Result<Remote, Error> {
        let core = turns.context.connect_rc(None)?;
        let registry = core.get_registry_rc()?;
        let (graph, is_gone, asked) = (Rc::<RefCell<Graph>>::default(), Rc::default(), Rc::default());
        let (gone, answered): (Rc<Cell<bool>>, Rc<Cell<Option<i32>>>) = (Rc::clone(&is_gone), Rc::clone(&asked));
        let of_core = core.add_listener_local().done(move |id, seq| {
            if id == PW_ID_CORE && answered.get() == Some(seq.seq()) {
                answered.set(None);
            }
        });
        // What goes wrong with one thing has the number of that one.
        let of_core = of_core.error(move |id, _, _, _| gone.set(gone.get() || id == PW_ID_CORE));
        let (comes, goes) = (graph.clone(), graph.clone());
        let of_registry = registry.add_listener_local().global(move |global| {
            if let Some(props) = global.props {
                comes.borrow_mut().add(global.id, |key| props.get(key));
            }
        });
        let of_registry = of_registry.global_remove(move |id| goes.borrow_mut().remove(id));
        Ok(Remote {
            _listeners: (of_core.register(), of_registry.register()),
            registry,
            core,
            graph,
            is_gone,
            asked,
        })
    }

    pub fn is_gone(&self) -> bool {
        self.is_gone.get()
    }

    /// Until PipeWire has said all that it had to say by now. `false`: not in
    /// time.
    pub fn catches_up(&self, turns: &Turns, limit: Instant) -> bool {
        let Ok(asked) = self.core.sync(0) else {
            return false;
        };
        self.asked.set(Some(asked.seq()));
        turns.until(limit, || self.is_gone() || self.asked.get().is_none()) && !self.is_gone()
    }
}
