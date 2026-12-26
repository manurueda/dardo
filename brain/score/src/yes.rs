//! Their yes. When they are asked whether something may be done, they say so after as long as the order says, or never.
//! What goes by itself is done without them once the time to stop it is over, and while they talk nobody counts.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use dardo_kernel::Job;
use dardo_kernel::wire::Wire;
use dardo_protocol::brain::ConfirmReply;
use dardo_protocol::{ConfirmRequest, ev};
use tokio::time::sleep;

use crate::diary::Diary;
use crate::happened::What;
use crate::voice::MOMENT;

/// So long they can stop what goes by itself: the setting that everybody begins with.
const COUNTS_DOWN: Duration = Duration::from_secs(3);

pub struct Yes {
    wire: Rc<Wire>,
    diary: Rc<Diary>,
    they_talk: Cell<bool>,
    is_asked: Cell<bool>,
    /// They let it go once their time has come. It goes with the question.
    answer: RefCell<Option<Job<()>>>,
}

impl Yes {
    pub fn new(wire: Rc<Wire>, diary: Rc<Diary>) -> Rc<Yes> {
        Rc::new(Yes {
            wire,
            diary,
            they_talk: Cell::default(),
            is_asked: Cell::default(),
            answer: RefCell::default(),
        })
    }

    /// Something waits for them.
    pub fn is_asked(&self) -> bool {
        self.is_asked.get()
    }

    pub fn they_talk(&self, now: bool) {
        self.they_talk.set(now);
    }

    /// `after`: so long it takes them to say yes. `None`: they say nothing.
    pub fn asks(self: &Rc<Self>, request: ConfirmRequest, after: Option<Duration>) {
        let by_itself = request.by_itself == Some(true);
        self.diary.notes(What::IsAsked {
            about: request.summary,
            by_itself,
        });
        let within = after.into_iter().chain(by_itself.then_some(COUNTS_DOWN)).min();
        self.is_asked.set(true);
        self.answer.replace(within.map(|within| {
            let they = self.clone();
            let yes = ConfirmReply {
                confirm_id: request.confirm_id,
                approved: true,
            };
            Job::spawn(async move {
                they.are_silent_for(within).await;
                they.diary.notes(What::LetsItGo);
                they.wire.tell(ev::CONFIRM_REPLY, &yes);
            })
        }));
    }

    /// Nobody asks them any more.
    pub fn is_over(&self) {
        self.is_asked.set(false);
        self.answer.take();
    }

    async fn are_silent_for(&self, mut time: Duration) {
        while !time.is_zero() {
            sleep(MOMENT).await;
            if !self.they_talk.get() {
                time = time.saturating_sub(MOMENT);
            }
        }
    }
}
