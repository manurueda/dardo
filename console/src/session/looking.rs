//! What the brain is shown: the screen or one app, and the elements of that app.

use std::mem;
use std::sync::mpsc::{TryRecvError, channel};
use std::time::{Duration, Instant};

use dardo_picture::Picture;
use dardo_protocol::brain::{AxElement, AxResult, FrameMeta};
use dardo_protocol::{AxPlace, AxQuery, Mode, ev};

use super::{Client, Terms};
use crate::backend::{Answer, Backends, NoAnswer, One, SAYS_SOON, SAYS_WITHIN, last_word};
use crate::plan::Mapping;
use crate::privacy::{
    AxNode, CapturePlan, can_be_read, element_table, owner_at, plan_capture, pressed_at, told_alone, without_secrets,
};

/// How often the brain sees the screen while it works.
pub(super) const PICTURE_EVERY: Duration = Duration::from_secs(1);

/// How often there is a look at it after something was done, and for how long.
/// A button first shows that it was pressed, and only then what it does: the
/// brain takes the screen for still when it hears of no change for 0.15 s.
pub(super) const LOOK_AGAIN: Duration = Duration::from_millis(100);

const PATIENCE: Duration = Duration::from_millis(1500);

/// So long after it looked last, nothing shows them any more that it does. Until then they
/// may go on, and to begin again takes a moment.
const LOOKS_AWAY: Duration = Duration::from_secs(10);

/// How often to look whether an app has said what an element is. A line of the brain waits for that.
const LISTENS_EVERY: Duration = Duration::from_millis(10);

/// Of the JPEG, out of 100: that of the program for the Mac.
const QUALITY: u8 = 70;

/// A picture as it is sent, what it is of, and when it was taken.
struct Look {
    plan: CapturePlan,
    captured: f64,
    picture: Picture,
}

/// An app that has not said yet what one of its elements is.
pub(super) struct Silent {
    query: AxQuery,
    answer: Answer,
    /// What it said first counts if it hangs then. `None`: not a word yet.
    said: Option<Option<AxNode>>,
    until: Instant,
}

impl Client {
    /// Shows the brain the screen, or the app it is bound to, as it is now.
    pub(super) fn show(&mut self) -> Result<(), String> {
        let look = self.look()?;
        let is_new = look
            .as_ref()
            .is_some_and(|look| self.seen.as_ref() != Some(&look.picture));
        let waits = self.expects.is_some_and(|end| self.link.now() < end);
        match look {
            // Nothing more came of it yet.
            Some(_) if waits && !is_new => {}
            Some(look) => self.send(look)?,
            None => self.say_it_is_hidden(),
        }
        if !waits {
            self.expects = None;
        }
        self.due = self.link.now() + if waits { LOOK_AGAIN } else { PICTURE_EVERY };
        Ok(())
    }

    /// Now, and also when nothing in it has changed.
    pub(super) fn show_at_once(&mut self) -> Result<(), String> {
        self.expects = None;
        self.show()
    }

    fn send(&mut self, look: Look) -> Result<(), String> {
        self.hidden = false;
        let Look {
            plan,
            captured,
            picture,
        } = look;
        let [width, height] = [picture.width as u32, picture.height as u32];
        let mapping = Mapping {
            region: plan.region,
            frame: [width, height],
        };
        // Before it leaves: where a password or a card is, it is black.
        let on_it = self.on_it(&mapping)?;
        let number = self.shown.picture(mapping);
        let details = FrameMeta {
            seq: number.into(),
            display: Some(self.terms.scope.display()),
            region: Some(plan.region),
            changed_rect: None,
            windows: plan.windows,
            app: None,
            captured: Some(captured),
        };
        let shows = without_secrets(&picture, &on_it);
        self.link.wire.show(number, &shows.to_jpeg(QUALITY));
        self.link.wire.tell(ev::FRAME_META, &details);
        self.seen = Some(picture);
        if let Some(elements) = self.listed(&on_it, mapping)
            && let Some(news) = self.shown.table(elements)
        {
            self.link.wire.tell(ev::AX_ELEMENTS, &news);
        }
        Ok(())
    }

    fn say_it_is_hidden(&mut self) {
        if !mem::replace(&mut self.hidden, true) {
            let app = self.terms.scope.app().unwrap_or("the app");
            self.words
                .push(format!("nothing to show: {app} has no visible window on its display"));
        }
    }

    /// Something was done: the brain waits to see what comes of it.
    pub(super) fn expect_a_change(&mut self) {
        self.due = self.link.now() + LOOK_AGAIN;
        self.expects = Some(self.link.now() + PATIENCE);
    }

    /// Whoever talks to it has it there all day, and most of that nothing goes on.
    pub(super) fn looks_away_in_time(&mut self) {
        if self.looked.is_some_and(|last| self.link.now() >= last + LOOKS_AWAY) {
            self.looks_away();
        }
    }

    /// Nothing goes on until they ask for something.
    pub fn looks_away(&mut self) {
        if self.looked.take().is_some() {
            self.backends.capture.rest();
        }
    }

    /// `None`: nothing of the app it is bound to is on the screen.
    fn look(&mut self) -> Result<Option<Look>, String> {
        self.looked = Some(self.link.now());
        let Terms { scope, max_width, .. } = &self.terms;
        let Backends { capture, probe, .. } = &mut self.backends;
        scope.check(probe.as_ref())?;
        // The user may have moved a display since the last one.
        capture.refresh();
        let display = scope.display();
        let displays = capture.displays();
        let bounds = displays.get(display as usize - 1).ok_or("the display is gone")?;
        let Some(plan) = plan_capture(scope, *bounds, &capture.windows()) else {
            return Ok(None);
        };
        // Whatever was done before this moment is in the picture, and nothing
        // is done until it is taken.
        let captured = self.link.wire.clock.now();
        let Some(frame) = capture.grab(display, &plan)? else {
            return Ok(None);
        };
        if frame.owner != scope.binding() {
            return Err("a picture was not of the app you picked, so it was not sent".into());
        }
        scope.check(probe.as_ref())?;
        Ok(Some(Look {
            plan,
            captured,
            picture: frame.picture.shrunk(*max_width),
        }))
    }

    /// The elements of the app it is bound to, and of no other, in the pixels
    /// of a picture; whether there are more.
    pub(super) fn elements(&mut self, picture: Mapping) -> Result<Option<(Vec<AxElement>, bool)>, String> {
        let on_it = self.on_it(&picture)?;
        Ok(self.listed(&on_it, picture))
    }

    /// What the system says is on a picture, in its pixels: all of the app that
    /// it is bound to, and of the whole screen only what has the keys, and the
    /// form that it is in when that can hold a card.
    fn on_it(&mut self, picture: &Mapping) -> Result<Vec<AxNode>, String> {
        let ax = &mut self.backends.ax;
        if let Some(target) = self.terms.scope.binding() {
            return ax.tree(target, picture);
        }
        // An app that refuses to tell is one that does not say.
        let focused = ax.focus(picture).ok().flatten();
        let of_a_form = focused.as_ref().filter(|focused| can_be_read(focused));
        self.form = of_a_form.and_then(|focused| focused.owner).or(self.form);
        let form = self.form.and_then(|app| ax.tree(app, picture).ok());
        // To read an app takes a moment, so it is over with the form.
        if form.as_ref().is_some_and(|form| !form.iter().any(can_be_read)) {
            self.form = None;
        }
        Ok(form.into_iter().flatten().chain(focused).collect())
    }

    fn listed(&self, on_it: &[AxNode], picture: Mapping) -> Option<(Vec<AxElement>, bool)> {
        let target = self.terms.scope.binding()?;
        let (mut rows, more) = element_table(on_it, target, picture.frame);
        let app = self.backends.probe.program(target.pid);
        for row in &mut rows {
            row.app.clone_from(&app);
        }
        Some((rows, more))
    }

    /// What a click there would press, or without a place what has the keys.
    fn ask_the_app(&mut self, at: Option<AxPlace>) -> Answer {
        let asked = match at {
            // In the middle of that pixel, where the click goes.
            Some(AxPlace { x, y, frame_seq }) => {
                let place = [x, y].map(|side| side as f64 + 0.5);
                self.shown.find(frame_seq).map(|picture| (One::At(place), *picture))
            }
            None => self.shown.last().map(|picture| (One::Keys, picture)),
        };
        let ask = |(which, picture)| self.backends.ax.one(which, &picture);
        // Of a picture that is gone nobody can say anything.
        asked.map_or_else(|| channel().1, ask)
    }

    /// Tells the brain what the apps have said by now. Returns when to look again.
    pub(super) fn heed_the_apps(&mut self) -> Option<Instant> {
        let now = self.link.now();
        for mut app in mem::take(&mut self.silent) {
            let more = loop {
                match app.answer.try_recv() {
                    Ok(said) => app.said = Some(said),
                    Err(more) => break more,
                }
            };
            if more == TryRecvError::Empty && now < app.until {
                self.silent.push(app);
                continue;
            }
            let found = match app.said {
                None => Err(NoAnswer),
                Some(Some(found)) if self.is_shared(&found) => Ok(Some(self.as_told(&found))),
                // Not every desktop can say what lies at a place, and then there is the list.
                Some(_) => app.query.at.map_or(Ok(None), |at| self.listed_at(at)),
            };
            self.tell_of_one(&app.query, found);
        }
        (!self.silent.is_empty()).then(|| now + LISTENS_EVERY)
    }

    fn as_told(&self, found: &AxNode) -> AxElement {
        AxElement {
            app: found.owner.and_then(|owner| self.backends.probe.program(owner.pid)),
            ..told_alone(found)
        }
    }

    /// What the brain is told that a click there would press: they may be asked about it next.
    fn keep_in_mind(&mut self, query: &AxQuery, found: Option<&AxElement>) {
        if let Some(at) = query.at {
            self.told = found.map(|on| (at, on.clone()));
        }
    }

    /// What a click there would press, if its app says it at once.
    pub(super) fn under(&mut self, at: AxPlace) -> Option<AxElement> {
        let asked = self.is_asked(Some(at)).then(|| self.ask_the_app(Some(at)));
        let said = asked.and_then(|answer| last_word(&answer, SAYS_SOON));
        match said.filter(|found| self.is_shared(found)) {
            Some(found) => Some(self.as_told(&found)),
            None => self.listed_at(at).ok().flatten(),
        }
    }

    /// Whether the app itself says what is there. Of one that it is bound to there is
    /// the list, but that of a browser can lack its page and that of a long page its end.
    /// Nobody says what lies behind the window of another one, and no click goes there.
    /// No list says what has the keys: a Return on a "Pay 40 €" was no question.
    fn is_asked(&self, at: Option<AxPlace>) -> bool {
        self.terms.scope.binding().is_none() || at.is_none_or(|at| self.is_its_window(at))
    }

    /// Whether the window on top there is one of the app that it is bound to.
    fn is_its_window(&self, AxPlace { x, y, frame_seq }: AxPlace) -> bool {
        let windows = self.backends.capture.windows();
        let owner = |picture: &Mapping| owner_at(&windows, picture.to_global((x, y)));
        self.shown.find(frame_seq).and_then(owner) == self.terms.scope.binding()
    }

    /// Of the app that it is bound to nothing is told but its own.
    fn is_shared(&self, found: &AxNode) -> bool {
        self.terms
            .scope
            .binding()
            .is_none_or(|bound| found.owner == Some(bound))
    }

    /// What a click there would press of the app that it is bound to. `None`: nothing
    /// of its list is there, or the window of another one lies on it.
    fn listed_at(&mut self, at: AxPlace) -> Result<Option<AxElement>, NoAnswer> {
        let AxPlace { x, y, frame_seq } = at;
        let picture = *self.shown.find(frame_seq).ok_or(NoAnswer)?;
        // In the background it does not matter what lies on it.
        let is_covered = self.terms.mode != Mode::Background && !self.is_its_window(at);
        if self.terms.scope.binding().is_none() || is_covered {
            return Ok(None);
        }
        let listed = self.elements(picture).map_err(|_| NoAnswer)?;
        Ok(listed.and_then(|(table, _)| pressed_at(table, (x, y))))
    }

    /// The app by a name, one element, or all of the app that it is bound to.
    pub(super) fn list(&mut self, query: &AxQuery) -> Result<(), String> {
        if self.waits_for_the_window(query) {
            return Ok(());
        }
        let is_one = query.at.is_some() || query.focus == Some(true);
        let (elements, more) = match (&query.opens, self.shown.last()) {
            (Some(name), _) => (Vec::from_iter(self.app_called(name)), false),
            (None, _) if is_one && self.is_asked(query.at) => {
                let app = Silent {
                    query: query.clone(),
                    answer: self.ask_the_app(query.at),
                    said: None,
                    until: self.link.now() + SAYS_WITHIN,
                };
                // Everything goes on until it has said it.
                self.silent.push(app);
                self.heed_the_apps();
                return Ok(());
            }
            // There is its list, and nothing of any other is read.
            (None, _) if is_one => {
                let found = query.at.map_or(Ok(None), |at| self.listed_at(at));
                self.tell_of_one(query, found);
                return Ok(());
            }
            (None, Some(picture)) => self.elements(picture)?.unwrap_or_default(),
            (None, None) => (vec![], true),
        };
        let truncated = more.then_some(true);
        self.tell_of(
            query,
            AxResult {
                elements,
                truncated,
                ..AxResult::default()
            },
        );
        Ok(())
    }

    /// What a click there would press, or what has the keys.
    fn tell_of_one(&mut self, query: &AxQuery, found: Result<Option<AxElement>, NoAnswer>) {
        let silent = found.is_err().then_some(true);
        let found = found.ok().flatten();
        self.keep_in_mind(query, found.as_ref());
        let elements = Vec::from_iter(found);
        self.tell_of(
            query,
            AxResult {
                elements,
                silent,
                ..AxResult::default()
            },
        );
    }

    fn tell_of(&self, query: &AxQuery, found: AxResult) {
        let found = AxResult {
            query_id: query.query_id.clone(),
            ..found
        };
        self.link.wire.tell(ev::AX_RESULT, &found);
    }
}
