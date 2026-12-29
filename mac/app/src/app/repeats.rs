//! What goes on by itself for the user: the brain says it, and they change it in the menu bar.

use dardo_hands::{Order, Scope};
use dardo_instant::did_not_run;
use dardo_protocol::brain::{Repeat, RepeatChange, RepeatFound, RepeatState};
use dardo_protocol::{Mode, NotDone};
use dardo_stage::plain;
use futures_util::stream::once;

use super::{App, Errand, then};
use crate::notice::Notice;
use crate::show::now;
use crate::words::how_often;

impl App {
    /// They see what is new among them begin. What goes on from yesterday comes back in silence: the brain says that
    /// first in every session.
    pub(super) fn repeats(&mut self, mut all: Vec<Repeat>) {
        // Nobody knows when a thing ends that they wait for: that comes after the others, until its turn.
        let waits = |one: &Repeat| one.thing.is_some() && one.state == RepeatState::Waits;
        all.sort_by(|one, other| {
            let order = waits(one).cmp(&waits(other));
            order.then(one.next.total_cmp(&other.next))
        });
        self.follow_all(&all);
        let is_known = |one: &Repeat| self.view.repeats.iter().any(|known| known.id == one.id);
        let new = all.iter().find(|one| !is_known(one));
        if let Some(new) = new.filter(|_| self.knows_repeats) {
            let texts = self.tongue.texts();
            let words = match new.thing {
                Some(_) => new.what.clone(),
                None => texts.repeats.each(&how_often(new.every, &texts.clock), &new.what),
            };
            self.show.stage.begins(&new.id, &words, new.app.as_deref(), now());
        }
        self.knows_repeats = true;
        self.view.repeats = all.into();
    }

    /// Nobody asked for it just now, so they hear it in Live too: the model of that knows nothing of it.
    pub(super) fn found(&mut self, found: &RepeatFound) {
        let (stage, app) = (&mut self.show.stage, found.app.as_deref());
        match found.trouble {
            true => stage.in_trouble(&found.id, &found.what, app, now()),
            false => stage.found(&found.id, &found.what, app, found.again, now()),
        }
        if self.view.settings.speaks {
            self.read_aloud(&plain(&found.what));
        }
    }

    /// They want to see in this app what it has found. It is them who open it, whatever the agent may use.
    pub(super) fn see(&mut self, name: String) {
        let hands = self.ports.mac.hands();
        let anywhere = Scope {
            mode: Mode::Drive,
            app: None,
            own: false,
        };
        let opens = async move {
            let opened = hands.run(Order::Open(name.clone()), anywhere).await;
            then(move |app| match opened {
                Err(why) if NotDone::of(&why.error) != Some(NotDone::Interrupted) => {
                    let texts = app.tongue.texts();
                    let why = did_not_run(&name, &why.error, texts);
                    app.mention(&Notice::new(texts.went_wrong.did_not_work, why));
                }
                // They have it before them, or have stopped it themselves.
                _ => {}
            })
        };
        self.errands.start(Errand::Sees, once(opens));
    }

    pub(super) fn change_repeat(&self, change: &RepeatChange) {
        if let Some(open) = &self.open {
            open.session.change_repeat(change);
        }
    }
}
