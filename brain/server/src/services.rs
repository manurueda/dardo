//! What the sessions get from the program they run in.

use std::future::{pending, ready};
use std::rc::Rc;

use dardo_data::{KeptRepeats, LastPayment, Record};
use dardo_kernel::model::System;
use dardo_kernel::speech::Samples;
use dardo_kernel::{Conversation, Decider, Model, Platform, Recognizer, Tokens};
use dardo_live::{Finder, Listed, Live, Past};
use dardo_planner::{AppNotes, Journal};
use futures_util::future::LocalBoxFuture;
use tokio::sync::watch;

/// Whoever judges, if anybody does.
pub type Judge = Result<Option<Rc<dyn Decider>>, String>;

/// Models by the specs of the settings, and what is kept between sessions.
pub trait Services {
    /// The error says what is wrong with the spec.
    fn model(&self, spec: &str) -> Result<Rc<dyn Model>, String>;

    /// One that goes on with what it was told, after the instructions in
    /// `system`. `None`: this one is asked anew each time, or nobody knows it.
    fn conversation(&self, spec: &str, system: System) -> Option<Box<dyn Conversation>>;

    /// Whoever thinks may be a program of the user's that is only closed. The one who can opens it,
    /// and this ends when it answers, or when it is plain that it will not.
    fn opens<'a>(&'a self, _spec: &'a str) -> LocalBoxFuture<'a, ()> {
        Box::pin(ready(()))
    }

    /// Judges a line when no rule does. `None`: only the safety gate's own
    /// check on this computer. The error says what is wrong with the spec.
    fn decider(&self, spec: &str) -> Judge;

    /// Hears push to talk.
    fn speech(&self) -> Rc<dyn Recognizer>;

    /// Begin a live conversation. The error says why nobody answers.
    fn live<'a>(&'a self, spec: &'a str, parts: LiveParts) -> LocalBoxFuture<'a, Result<Box<dyn Call>, String>>;

    /// What earlier tasks learned about an app, when the user lets it be kept.
    fn app_notes(&self, app: &str) -> Option<AppNotes>;

    /// Where a session writes down what its tasks do.
    fn journal(&self, session: &str) -> Rc<dyn Journal>;

    /// What the user asked for and what came of it, if they want that kept.
    fn record(&self) -> Rc<Record>;

    /// What is done again and again for the user, whichever app they had when they asked for it.
    fn repeats(&self) -> Rc<KeptRepeats>;

    /// When something was pressed to pay, also before this program began.
    fn last_payment(&self) -> Rc<LastPayment>;

    /// What all of them have read and written today.
    fn tokens(&self) -> watch::Receiver<Tokens>;

    /// Has somebody say how much of the user's plan is used, to whoever follows
    /// [`Config::limits`](dardo_kernel::Config::limits). It asks no model, and can take
    /// some seconds.
    fn ask_limits(&self) -> LocalBoxFuture<'_, ()>;
}

/// What a live conversation works with.
pub struct LiveParts {
    pub finder: Finder,
    /// Of the computer the app is on.
    pub platform: Platform,
    /// The app plays the voice of the model.
    pub speak: bool,
    /// The app can send those who make it what the user wants them to know.
    pub tells: bool,
    /// The app of this program asks. Any other one talks only with the models
    /// that the settings allow.
    pub ours: bool,
    /// Of the conversation before this one, and for the one after it. A model
    /// that hears them itself knows nothing of it.
    pub past: Past,
    /// It works from that while they talk. `None`: as ever. A model that hears them itself knows nothing of it.
    pub list: Option<Listed>,
}

/// A live conversation with some model. It ends when this is dropped.
pub trait Call {
    /// What the microphone hears next, at [`RATE`](dardo_protocol::media::RATE).
    fn hear(&self, samples: Samples);

    /// The user stopped everything: what is under way ends here.
    fn stop(&self);

    /// They stopped it only for a look at the list that it was at: that goes on as if they had said these `words`.
    /// False: it has no lists.
    fn go_on(&self, _words: &str) -> bool {
        false
    }

    /// Whether something is under way in it, or was asked. One that cannot tell
    /// says yes.
    fn is_at_work(&self) -> bool {
        true
    }

    /// Whether its next line can go on from the last one, for whoever waits for the
    /// end of that.
    fn goes_on(&self) -> bool {
        self.is_at_work()
    }

    /// A text of theirs is written and about to go out, so that has to be done although nobody hears them any more. One that
    /// lets go of it in time by itself says nothing.
    fn may_go_on(&self) -> bool {
        false
    }

    /// Nobody hears them any more from now on, but what they have said counts. This ends once all of that is done. One
    /// that knows of no list has nothing left to do.
    fn finishes(&self) -> LocalBoxFuture<'static, ()> {
        Box::pin(ready(()))
    }

    /// They took the mouse while they talk: what it does makes room, and goes on when they have finished.
    fn their_hands(&self) {}

    /// The model it is with, when that may not be the one that was asked for.
    fn provider(&self) -> Option<&str> {
        None
    }

    /// Screenshots a second that go to a service.
    fn fps(&self) -> Option<f64> {
        None
    }

    /// Wait until the other side ends it. The answer is why.
    fn ended(&self) -> LocalBoxFuture<'static, String> {
        Box::pin(pending())
    }
}

impl Call for Live {
    fn hear(&self, samples: Samples) {
        Live::hear(self, samples);
    }

    fn stop(&self) {
        Live::stop(self);
    }

    fn go_on(&self, words: &str) -> bool {
        Live::go_on(self, words.into());
        true
    }

    fn is_at_work(&self) -> bool {
        Live::is_at_work(self)
    }

    fn may_go_on(&self) -> bool {
        Live::may_go_on(self)
    }

    fn finishes(&self) -> LocalBoxFuture<'static, ()> {
        Live::finishes(self)
    }

    fn their_hands(&self) {
        Live::their_hands(self);
    }
}
