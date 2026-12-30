//! What the user waits for on this Mac. It is followed for as long as the brain has it
//! among what goes on, and the brain hears what happens with it.

use std::time::Duration;

use dardo_protocol::brain::Repeat;
use dardo_protocol::ends::{RepeatSign, Sign};
use futures_util::StreamExt;
use futures_util::stream::poll_fn;
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender};

use super::{App, Errand, then};
use crate::ports::{Mac, Running};

/// So often somebody looks whether the Mac is still plugged in.
const PLUGGED_IN: Duration = Duration::from_secs(60);

pub(super) struct Waits {
    all: Vec<Wait>,
    told: UnboundedSender<RepeatSign>,
    /// The Mac does not go to sleep by itself for as long as this is there.
    awake: Option<Running>,
}

struct Wait {
    id: String,
    thing: String,
    /// It is followed until this goes.
    _running: Running,
    /// How it ended, or that it rests. The brain can be gone before it has told them,
    /// and the next one hears it again.
    last: Option<RepeatSign>,
}

impl Waits {
    /// `told`: hears what happens with each.
    pub fn new(told: UnboundedSender<RepeatSign>) -> Waits {
        Waits {
            all: vec![],
            told,
            awake: None,
        }
    }

    /// The brain has these now, and no others.
    fn are(&mut self, all: &[Repeat], mac: &dyn Mac) {
        let is_it = |wait: &Wait, one: &Repeat| wait.id == one.id && Some(&wait.thing) == one.thing.as_ref();
        self.all.retain(|wait| all.iter().any(|one| is_it(wait, one)));
        for one in all {
            let Some(thing) = one.thing.as_ref() else { continue };
            if self.all.iter().any(|wait| wait.id == one.id) {
                continue;
            }
            let (id, told) = (one.id.clone(), self.told.clone());
            let tell = move |sign, behind, name| {
                let id = id.clone();
                let _ = told.send(RepeatSign { id, sign, behind, name });
            };
            self.all.push(Wait {
                id: one.id.clone(),
                thing: thing.clone(),
                _running: mac.follow(thing, Box::new(tell)),
                last: None,
            });
        }
    }

    /// Whether anybody waits for that one still.
    fn hears(&mut self, sign: &RepeatSign) -> bool {
        let Some(wait) = self.all.iter_mut().find(|wait| wait.id == sign.id) else {
            return false;
        };
        wait.last = match sign.sign {
            Sign::Still | Sign::Moves | Sign::Silent => None,
            _ => Some(sign.clone()),
        };
        true
    }
}

impl App {
    /// For as long as the app runs.
    pub(super) fn hear_signs(&mut self, mut signs: UnboundedReceiver<RepeatSign>) {
        let signs = poll_fn(move |cx| signs.poll_recv(cx));
        let news = signs.map(|sign| then(move |app| app.hears_a_sign(&sign)));
        self.errands.start(Errand::Waits, news);
    }

    /// `all`: what goes on by itself now, as the brain says it.
    pub(super) fn follow_all(&mut self, all: &[Repeat]) {
        self.waits.are(all, &*self.ports.mac);
        // The brain says them first in every session.
        if !self.knows_repeats {
            let last = self.waits.all.iter().filter_map(|wait| wait.last.as_ref());
            last.for_each(|sign| self.tells_a_sign(sign));
        }
        self.stay_awake();
    }

    fn hears_a_sign(&mut self, sign: &RepeatSign) {
        if self.waits.hears(sign) && self.knows_repeats {
            self.tells_a_sign(sign);
        }
    }

    fn tells_a_sign(&self, sign: &RepeatSign) {
        if let Some(open) = &self.open {
            open.session.tells_a_sign(sign);
        }
    }

    fn stay_awake(&mut self) {
        let waits = !self.waits.all.is_empty();
        self.waits.awake = waits.then(|| self.ports.mac.stay_awake()).flatten();
        self.look_while(waits, Errand::Awake, PLUGGED_IN, App::stay_awake);
    }
}
