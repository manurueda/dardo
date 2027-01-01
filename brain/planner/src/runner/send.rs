//! One line on its way out: refuse what may not run, ask the gate, look at the
//! screen once more and hand it to the client.

use std::cell::Cell;
use std::iter;
use std::rc::Rc;
use std::slice;
use std::sync::Arc;
use std::time::Duration;

use dardo_gate::keys::is_focus_key;
use dardo_gate::{
    Action, Landing, Verdict, costs_the_same, is_for_anybody, is_place, is_still, is_the_same_text, reader, takes_text,
};
use dardo_kernel::{Frame, Platform};
use dardo_lines::apps::is_terminal;
use dardo_lines::{Command, Element, Place, Point, Verb};
use dardo_protocol::brain::Unread;
use dardo_protocol::{Mode, NotDone};
use futures_util::future::join_all;
use tokio::time::{sleep, timeout};

use super::ended::{came_to_nothing, greyed_out, not_seen};
use super::{Miss, Parts, Runner, Step};
use crate::forecast::{Planned, as_told, may_take_none, takes_no_text, text_of, types_a_text, uses_keys};
use crate::hands::{Copied, Hands, Line, LineId, Ran};
use crate::reaction::Before;
use crate::refusal::{self, Refusal, lets_go};
use crate::rows::ANOTHER_ROW;
use crate::sight;
use crate::unread::why_unread;

/// How long the field of a search or a new mail that just opened may take to
/// get the keys, in seconds. A refusal costs a turn of the model, and that is
/// longer.
const FIELD_COMES_WITHIN: f64 = 1.0;
const LOOKS_EVERY: Duration = Duration::from_millis(50);
/// How long a picture may take to be where it was pasted. Claude Code starts a program of macOS twice for it, and on a
/// busy Mac one start took half a second. Whoever looks before says that nothing came, or sends the words without it.
const A_PICTURE_COMES_WITHIN: Duration = Duration::from_millis(1500);
/// How long an app may take to say that a field has the keys which the click before the text has opened, in seconds.
/// The drawing programs in a browser have such fields. A look of the model takes four times as long and more.
const TELLS_OF_IT_WITHIN: f64 = 0.3;
/// How long an app that gave no answer is asked again what is at a place, in seconds, before the user is.
const ANSWERS_WITHIN: f64 = 5.0;
/// How long a place has to be empty to count as empty, in seconds, once its app gave no answer. Chrome says of a page
/// that comes that nothing is there, and then what is.
const STAYS_EMPTY_FOR: f64 = 2.0;
/// How long an app may take to say that what they pay with is still there, in seconds.
const TELLS_WITHIN: f64 = 1.0;
/// How long a page may take to turn a button on after its box was ticked, in
/// seconds.
const TURNS_ON_WITHIN: f64 = 0.3;
/// How long an app may take to give the keys back to what had them, once its window
/// is in front again, in seconds.
const KEYS_COME_BACK_WITHIN: f64 = 1.0;
/// What the model is told when they did not come back.
const LOST_THE_KEYS: &str = "what had the keys lost them while the user was asked, so nothing was typed or pressed. \
                             Look first, click where it goes and write it again";

pub(super) struct Sent {
    pub(super) id: LineId,
    pub(super) ran: Ran,
    pub(super) before: Before,
    /// Outside a dry run the user would have been asked.
    pub(super) would_ask: bool,
    /// The app's name for what it acted on.
    pub(super) on: Option<String>,
    /// See [`Verdict::may_have_sent`].
    pub(super) may_have_sent: bool,
}

impl Runner {
    pub(super) async fn attempt(&self, mut step: Step, frame: &Rc<Frame>) -> Option<Ran> {
        let sent = if self.halt.is_set() {
            Err(Miss::Stopped)
        } else if let Some(refusal) = self.refusal(&step) {
            Err(Miss::Refused(refusal))
        } else {
            self.turned.borrow_mut().ran = true;
            let sent = self.send(&mut step, frame).await;
            if sent.is_err() {
                self.drawings.not_shown(&step.cmd);
            }
            sent
        };
        match sent {
            Ok(sent) => Some(self.ran(step, sent)),
            Err(miss) => {
                self.missed(&step.cmd, miss);
                None
            }
        }
    }

    /// Why a line may not run as things are. Nobody is asked about it.
    fn refusal(&self, step: &Step) -> Option<Refusal> {
        let cmd = &step.cmd;
        let mouse_down = !self.mouse_down.borrow().is_empty() || self.parts.gate.mouse_held();
        let mut turned = self.turned.borrow_mut();
        if turned.refused {
            return (!lets_go(cmd, mouse_down)).then(|| Refusal::skipped("an earlier line was refused"));
        }
        refusal::by_mode(cmd, &self.parts.settings)
            .or_else(|| self.drawings.refuse(cmd, self.parts.clock.now()))
            .or_else(|| turned.strokes.refuse(cmd, mouse_down))
            .or_else(|| (cmd.holds_mouse() && step.planned.places.is_empty()).then(|| refusal::unplaced_press(cmd)))
            .or_else(|| self.repeats.borrow_mut().refuse(cmd))
    }

    /// Ask the gate and post the line.
    async fn send(&self, step: &mut Step, frame: &Rc<Frame>) -> Result<Sent, Miss> {
        let Parts { gate, hands, ring, .. } = &self.parts;
        let snapped = self.on_element(&step.cmd);
        let cmd = snapped.as_ref().unwrap_or(&step.cmd);
        let preview = Preview {
            hands: &**hands,
            id: hands.begin(cmd, frame),
            sent: Cell::new(false),
        };
        let held = gate.held();
        // The gate counted it as gone, and it is judged once more.
        let stays = |verdict: &Verdict| {
            gate.restore_held(held.clone());
            if verdict.sends {
                gate.is_still_there();
            }
        };
        // Nothing ran, and it may be written again for what is there now.
        let undone = |miss| {
            gate.restore_held(held.clone());
            self.repeats.borrow_mut().forget(cmd);
            miss
        };
        let checked = (&mut step.check).await;
        let checked = self.checked_now(cmd, checked, &step.planned, frame).await;
        let checked = match checked.and_then(|checked| self.for_whom_it_knows(cmd, checked)) {
            Ok(checked) => self.pays_once(cmd, checked).await,
            refused => refused,
        };
        let checked = match checked {
            Ok(checked) => checked,
            Err(refusal) => return Err(undone(Miss::Refused(refusal))),
        };
        if let Some(what) = hands.may_send_unseen(cmd, checked.target.as_deref()).await {
            return Err(undone(Miss::Refused(refusal::may_send_unseen(&cmd.written, what))));
        }
        // They can be saying just now that this one gets none: "a Theo no".
        if let Some(is_known) = hands.they_talk()
            && gate.sends_by_a_list(cmd, &checked)
        {
            is_known.await;
        }
        let keys = self.keys_at_stake(cmd, &checked).await;
        let mut assessed = checked;
        let mut verdict = self.in_its_turn(cmd, &assessed, &step.planned, frame).await;
        if verdict.let_go && !(self.are_back(keys).await && self.is_still_kept(cmd, &verdict).await) {
            return Err(undone(Miss::Outdated(NotDone::StaleTarget.saying(LOST_THE_KEYS))));
        }
        loop {
            if verdict.action == Action::Deny {
                return Err(match verdict.instead {
                    // It is written again once they have finished, and is no repeat then.
                    _ if verdict.waits.is_some() => undone(Miss::Denied(verdict.reason)),
                    Some(words) => undone(Miss::Answered(words)),
                    None if verdict.unasked => undone(Miss::Refused(refusal::unasked(&cmd.written, &verdict.reason))),
                    None if verdict.gone => undone(Miss::Gone),
                    // They were at something else while it waited.
                    None if NotDone::of(&verdict.reason) == Some(NotDone::StaleTarget) => {
                        undone(Miss::Outdated(verdict.reason))
                    }
                    None => Miss::Denied(verdict.reason),
                });
            }
            match self.at_another_price(cmd, &step.planned, frame, &verdict).await {
                Ok(None) => {}
                Ok(Some(checked)) => {
                    stays(&verdict);
                    assessed = checked;
                    verdict = self.in_its_turn(cmd, &assessed, &step.planned, frame).await;
                    continue;
                }
                Err(miss) => return Err(undone(miss)),
            }
            let picture = match self.last_look(cmd, frame, &verdict).await {
                Ok(picture) => picture,
                Err(miss) => return Err(undone(miss)),
            };
            // They had finished when it was judged, and now they go on: "no, to Bruno". Or nobody could tell what that
            // was. Nothing is awaited between this and the post.
            let is_in_doubt_now = gate.is_in_doubt() && !verdict.was_in_doubt;
            if is_in_doubt_now || !gate.has_finished() && !verdict.is_early {
                match verdict.let_go && !is_in_doubt_now {
                    // They have said yes to it, and nobody is asked twice.
                    true => self.they_have_finished().await,
                    // The gate knows whether it has to wait.
                    false => {
                        stays(&verdict);
                        verdict = self.in_its_turn(cmd, &assessed, &step.planned, frame).await;
                    }
                }
                continue;
            }
            let before = Before::now(ring);
            let for_good = verdict.for_good();
            self.parts.rows.acts(cmd, ring.newest(), !for_good.is_empty());
            preview.sent.set(true);
            let line = Line {
                id: preview.id,
                cmd,
                frame,
                picture,
                ax_only: verdict.fast,
                sends: verdict.sends,
                is_a_message: verdict.is_a_message(),
                pays: verdict.pays,
                for_good,
                own: verdict.own,
                on: verdict.target.as_deref(),
            };
            let ran = hands.run(line).await;
            let (on, now) = (verdict.target.as_deref(), self.parts.clock.now());
            self.parts.forecast.borrow_mut().has_run(cmd, on, now);
            match ran {
                Ok(ran) => {
                    let is_a_picture = gate.pastes_a_picture(cmd, verdict.target.as_deref());
                    if is_a_picture && !self.parts.settings.dry_run() {
                        sleep(A_PICTURE_COMES_WITHIN).await;
                    }
                    if self.is_greyed_out(cmd, &verdict, frame).await {
                        return Err(Miss::DidNothing(greyed_out(&verdict)));
                    }
                    if self.needs_a_look(cmd, &verdict).await {
                        return Err(Miss::DidNothing(not_seen()));
                    }
                    let would_ask = verdict.action == Action::Confirm;
                    return Ok(Sent {
                        id: preview.id,
                        ran,
                        before,
                        would_ask,
                        on: verdict.on(),
                        may_have_sent: verdict.may_have_sent(cmd),
                    });
                }
                Err(why) => match NotDone::of(&why) {
                    // The gate let the line through without a judgment because it
                    // would go into one known field. The field refused keyboard
                    // focus, and nothing was typed: judge it the normal way.
                    Some(NotDone::AxFocusFailed) if verdict.fast => {
                        let landing = step.planned.landing().await;
                        assessed = gate.assess(cmd, Some(frame), &self.context(), &landing, false).await;
                        verdict = self.in_its_turn(cmd, &assessed, &step.planned, frame).await;
                    }
                    Some(NotDone::StaleTarget) => return Err(undone(Miss::Outdated(why))),
                    // What the keys were for has not come: nobody got them.
                    Some(NotDone::OpenTimeout) if !matches!(cmd.verb, Verb::Open { .. }) => {
                        return Err(undone(Miss::Failed(why)));
                    }
                    // The app could not read what was there, so it could not put that back.
                    Some(NotDone::OnlyAfterTheEnd) => return Err(undone(Miss::Denied(why))),
                    Some(code @ (NotDone::Compacting | NotDone::Asking)) => {
                        let unread = match code {
                            NotDone::Asking => Unread::Asking,
                            _ => Unread::Compacting,
                        };
                        return Err(undone(Miss::DidNothing(code.saying(why_unread(unread)))));
                    }
                    code => {
                        if code == Some(NotDone::StillThere) {
                            gate.is_still_there();
                        }
                        let nothing = code.and_then(|code| Some(code.saying(came_to_nothing(code)?)));
                        return Err(nothing.map_or(Miss::Failed(why), Miss::DidNothing));
                    }
                },
            }
        }
    }

    /// When a line was checked, the ones before it were still to run. In its turn
    /// the app can say where the keys are, or what is there in a window of Dardo,
    /// and it is checked again. So is a press that nobody could name, before anybody
    /// is asked about it. A text that nothing there takes is refused.
    async fn checked_now(
        &self,
        cmd: &Command,
        checked: Verdict,
        planned: &Planned,
        frame: &Rc<Frame>,
    ) -> Result<Verdict, Refusal> {
        let needs_the_keys = self.needs_the_keys(cmd) || planned.takes_out;
        let is_old = is_focus_key(cmd) && self.was_early(&checked, planned);
        let targets = if needs_the_keys && (is_old || planned.waits_for_the_keys().await) {
            if is_focus_key(cmd) {
                self.until_it_can_tell().await;
            }
            // In a dry run no click gave them to a field.
            let is_text = types_a_text(cmd) && !self.parts.settings.dry_run();
            let Some(focused) = self.focused(cmd, is_text).await else {
                return Ok(checked);
            };
            if is_text && takes_no_text(&focused) {
                return Err(refusal::no_field());
            }
            vec![focused]
        } else if checked.own {
            self.there(&planned.places, frame).await
        } else if !planned.places.is_empty()
            && let Some(landing) = self.told_anew(&checked, planned, frame).await
        {
            let gate = &self.parts.gate;
            return Ok(gate.assess(cmd, Some(frame), &self.context(), &landing, true).await);
        } else if self.parts.gate.wants_a_name(cmd, &checked) {
            let there = self.there(&planned.places, frame).await;
            if there.iter().all(|on| on.name().is_empty()) {
                return Ok(checked);
            }
            there
        } else {
            return Ok(checked);
        };
        let landing = as_told(targets.into_iter().map(Some).collect());
        let gate = &self.parts.gate;
        Ok(gate.assess(cmd, Some(frame), &self.context(), &landing, true).await)
    }

    /// They may have looked for their card for an hour, and nothing old is pressed after
    /// that: it has to be the same button still. When it costs something else by now, they
    /// have to hear of that first, and this is what the gate says about it.
    async fn at_another_price(
        &self,
        cmd: &Command,
        planned: &Planned,
        frame: &Rc<Frame>,
        verdict: &Verdict,
    ) -> Result<Option<Verdict>, Miss> {
        let Parts { gate, hands, clock, .. } = &self.parts;
        // They said yes to what its app could not name, and by now it may be able to.
        if verdict.let_go && verdict.shown().is_none() && planned.landing().await.silent {
            let landing = self.now(&planned.places, frame).await;
            if landing.silent || landing.targets.is_empty() {
                return Ok(None);
            }
            return Ok(Some(
                gate.assess(cmd, Some(frame), &self.context(), &landing, false).await,
            ));
        }
        // Of one that has a number in a list the app compares all but the dialog around it.
        let middle = cmd.element().map(|element| element.area.center());
        let places = middle.as_ref().map_or(&planned.places[..], slice::from_ref);
        // What has neither a place nor goes to the keys is not to be found here.
        let is_found_here = !places.is_empty() || !cmd.keys().is_empty() || cmd.typed().is_some();
        let is_ours_to_look = verdict.pays && is_found_here && hands.can_tell(places);
        let Some(then) = verdict.shown().filter(|_| is_ours_to_look) else {
            return Ok(None);
        };
        let latest = clock.now() + TELLS_WITHIN;
        let now = loop {
            let there = self.there(places, frame).await;
            if let Some(now) = there.into_iter().find(|now| is_still(then, now)) {
                break now;
            }
            if clock.now() >= latest {
                return Err(Miss::Outdated(NotDone::StaleTarget.as_str().into()));
            }
            sleep(LOOKS_EVERY).await;
        };
        if costs_the_same(then, &now) {
            return Ok(None);
        }
        let mut cmd = cmd.clone();
        // Its number stands for what was in the list.
        if let Verb::Use(target, _) = &mut cmd.verb {
            target.element = now.clone();
        }
        let landing = Landing {
            targets: vec![now],
            ..Landing::default()
        };
        Ok(Some(Verdict {
            sum: verdict.sum.clone(),
            moved: verdict.moved + 1,
            ..gate.assess(&cmd, Some(frame), &self.context(), &landing, false).await
        }))
    }

    /// What the gate says in the end. While they still talk it goes by what the line lands on now.
    async fn in_its_turn(&self, cmd: &Command, checked: &Verdict, planned: &Planned, frame: &Rc<Frame>) -> Verdict {
        let gate = &self.parts.gate;
        let lands_on = match gate.may_change() {
            true => self.lands_on(cmd, planned, frame).await,
            false => vec![],
        };
        let checked = checked.clone();
        let turn = gate.finalize(cmd, Verdict { lands_on, ..checked });
        self.parts
            .rows
            .while_asked(&self.parts.ring, self.parts.clock.now(), turn)
            .await
    }

    /// A line that they said yes to stays here until then. When they change what they want, or stop, whoever wrote it drops
    /// it where it is.
    async fn they_have_finished(&self) {
        while !self.parts.gate.has_finished() && !self.halt.is_set() {
            sleep(LOOKS_EVERY).await;
        }
    }

    /// All that the line lands on now: what was there when it was planned may be gone. Empty:
    /// nobody can say, or it lands on nothing.
    async fn lands_on(&self, cmd: &Command, planned: &Planned, frame: &Rc<Frame>) -> Vec<Arc<Element>> {
        if let Some(target) = cmd.target() {
            let there = self.there(&[target.element.area.center()], frame).await;
            // The list may be older than the words that stand in the field by now.
            return match there.is_empty() && cmd.typed().is_some() {
                true => vec![],
                false => iter::once(target.element.clone()).chain(there).collect(),
            };
        }
        let places = match cmd.verb {
            // They press nothing, so no place of theirs was planned.
            Verb::Move(at) | Verb::Scroll { at, .. } => vec![at],
            _ => planned.places.clone(),
        };
        let uses_the_keys = !cmd.keys().is_empty() || cmd.typed().is_some();
        match uses_the_keys || !places.is_empty() {
            true => self.there(&places, frame).await,
            false => vec![],
        }
    }

    /// What is at these places now, or has the keys when there are none.
    async fn there(&self, places: &[Point], frame: &Rc<Frame>) -> Vec<Arc<Element>> {
        self.now(places, frame).await.targets
    }

    /// The same, and whether an app gave no answer.
    async fn now(&self, places: &[Point], frame: &Rc<Frame>) -> Landing {
        let hands = &self.parts.hands;
        let asked = match places {
            [] => vec![hands.keys()],
            _ => places.iter().map(|at| hands.under(*at, frame)).collect(),
        };
        as_told(join_all(asked).await)
    }

    /// What is at its places now, where nobody would be asked about the press and
    /// what was said of them may not hold, or where an app gave no answer. `None`:
    /// it holds, also where nothing is by now.
    async fn told_anew(&self, checked: &Verdict, planned: &Planned, frame: &Rc<Frame>) -> Option<Landing> {
        let said = planned.landing().await;
        // A list is as old as the picture that the model saw.
        let is_old = planned.is_listed && checked.action == Action::Allow || self.was_early(checked, planned);
        // What a drag starts on is not pressed.
        if !(said.silent || is_old && planned.places.len() == 1) {
            return None;
        }
        self.until_it_can_tell().await;
        if said.silent {
            return Some(self.until_told(&planned.places, frame).await);
        }
        let mut landing = self.now(&planned.places, frame).await;
        let is_gone = landing.targets.is_empty() && !said.targets.is_empty();
        if landing.silent || is_gone {
            landing = self.until_told(&planned.places, frame).await;
        }
        let was_there = |now: &Arc<Element>| said.targets.iter().any(|then| now.is_as_it_was(then));
        let holds = !landing.silent && landing.targets.iter().all(was_there);
        (!holds).then_some(landing)
    }

    /// Nobody would be asked about the press, and the app was asked before it could
    /// tell what the line before brought: a "Pay 40 €" maybe.
    fn was_early(&self, checked: &Verdict, planned: &Planned) -> bool {
        checked.action == Action::Allow && planned.asked_at < self.parts.forecast.borrow().holds_from
    }

    async fn until_it_can_tell(&self) {
        let settles = self.parts.forecast.borrow().holds_from - self.parts.clock.now();
        if settles > 0.0 {
            sleep(Duration::from_secs_f64(settles)).await;
        }
    }

    /// Once the app of each place has said what is there. A browser says it a moment after it has opened a page, and
    /// until then nobody can tell its "Pay 40 €" from a picture.
    async fn until_told(&self, places: &[Point], frame: &Rc<Frame>) -> Landing {
        let clock = &self.parts.clock;
        let latest = clock.now() + ANSWERS_WITHIN;
        // Silences between do not count: a page at work without a pause answers only now and then.
        let mut is_empty_since = None;
        loop {
            let mut landing = self.now(places, frame).await;
            let now = clock.now();
            if !landing.silent
                && (!landing.targets.is_empty() || now - *is_empty_since.get_or_insert(now) >= STAYS_EMPTY_FOR)
            {
                return landing;
            }
            if self.halt.is_set() || now >= latest {
                landing.silent = true;
                return landing;
            }
            sleep(LOOKS_EVERY).await;
        }
    }

    /// A step that the model took without looking can end in the chat of somebody
    /// else. What it writes is not for them, nor for whoever has it already. A click
    /// on what nobody can name only brings a chat, for all that anybody knows.
    fn for_whom_it_knows(&self, cmd: &Command, checked: Verdict) -> Result<Verdict, Refusal> {
        let hands = &self.parts.hands;
        let on = checked.target.as_deref();
        let types = cmd.typed().is_some();
        let who = on.filter(|_| types || cmd.presses_return()).and_then(reader);
        let is_known = cmd.presses_return() || on.is_some();
        let sends = is_known && checked.sends_to_somebody();
        let is_for_a_chat = sends || who.is_some() || types && on.is_some_and(is_for_anybody);
        if is_for_a_chat && let Some(before) = hands.may_have_theirs() {
            return Err(refusal::may_be_there(&cmd.written, &before));
        }
        if let Some(who) = who {
            return match hands.knows(who) {
                true => Ok(checked),
                false => Err(refusal::for_a_stranger(&cmd.written, who)),
            };
        }
        let may_be_for_one = types && on.is_none();
        match hands.unseen_chat_of().filter(|_| is_for_a_chat || may_be_for_one) {
            Some(who) => Err(refusal::for_whoever_is_there(&cmd.written, &who)),
            None => Ok(checked),
        }
    }

    /// A page that takes its time looks as if nobody had pressed its button.
    /// What is only written there presses nothing again.
    async fn pays_once(&self, cmd: &Command, checked: Verdict) -> Result<Verdict, Refusal> {
        let Parts { gate, hands, .. } = &self.parts;
        match checked.target.as_deref().filter(|_| !gate.is_only_words(cmd, &checked)) {
            Some(on) if hands.may_be_paid_by(on, checked.may_pay()).await => Err(refusal::may_be_paid(&cmd.written)),
            _ => Ok(checked),
        }
    }

    /// What has the keys as the user is asked about a line for it, if anybody can
    /// say. On a PC the question stands in a terminal, which comes to the front for
    /// it, and no app has to give the keys back to the field that had them.
    async fn keys_at_stake(&self, cmd: &Command, checked: &Verdict) -> Option<Arc<Element>> {
        let Parts { settings, hands, .. } = &self.parts;
        let in_a_terminal = settings.platform != Platform::Macos && settings.mode == Mode::Drive;
        if !in_a_terminal || checked.action != Action::Confirm || !uses_keys(cmd) {
            return None;
        }
        hands.keys().await
    }

    /// What they said yes to only because nothing runs it in this file goes into that file alone, on a Mac as well: they may
    /// have gone to a terminal before they said so.
    async fn is_still_kept(&self, cmd: &Command, verdict: &Verdict) -> bool {
        if !(verdict.kept && verdict.needs_yes && uses_keys(cmd)) {
            return true;
        }
        let has = self.parts.hands.keys().await;
        has.zip(verdict.target.as_ref())
            .is_some_and(|(has, had)| is_the_same_text(had, &has))
    }

    /// What had the keys has them again, or nobody can say.
    async fn are_back(&self, had: Option<Arc<Element>>) -> bool {
        let Some(had) = had else { return true };
        let Parts { hands, clock, .. } = &self.parts;
        let latest = clock.now() + KEYS_COME_BACK_WITHIN;
        while !hands.keys().await.is_some_and(|has| is_the_same(&had, &has)) {
            if clock.now() >= latest {
                return false;
            }
            sleep(LOOKS_EVERY).await;
        }
        true
    }

    /// What has the keys now. A text also waits for the field that something
    /// just opened.
    async fn focused(&self, cmd: &Command, is_text: bool) -> Option<Arc<Element>> {
        let Parts { hands, clock, .. } = &self.parts;
        let is_settled = hands.report().is_new;
        let latest = clock.now() + if is_settled { 0.0 } else { FIELD_COMES_WITHIN };
        loop {
            let focused = self.keys_for(cmd).await?;
            if !is_text || !takes_no_text(&focused) || clock.now() >= latest {
                return Some(focused);
            }
            sleep(LOOKS_EVERY).await;
        }
    }

    /// Whether the line still fits the screen, right before it goes out, and
    /// the picture a `copy` takes. Nothing is awaited between the last checks
    /// here and the post.
    async fn last_look(&self, cmd: &Command, frame: &Rc<Frame>, verdict: &Verdict) -> Result<Option<Copied>, Miss> {
        let Parts {
            settings,
            ring,
            hold,
            clock,
            ..
        } = &self.parts;
        let needs_it = !settings.blind && cmd.is_about_the_screen(settings.platform == Platform::Macos);
        let looks_different = sight::changed_under(cmd, frame, ring, clock.now()).await;
        // Next to a video it would look different each time. The model has seen the
        // new picture and means that place, and nobody had to be asked about it.
        let is_second = cmd.point().is_some() && self.looked_different.take() && !verdict.let_go;
        let changed = looks_different && !is_second && !self.is_there_still(cmd, frame, verdict).await;
        // The same button stands in every row of a list.
        let is_another = !verdict.for_good().is_empty() && self.parts.rows.went_on(cmd, ring.newest()).await;
        let copied = match cmd.verb {
            Verb::Copy(area) => Some(sight::copy(area, frame).await),
            _ => None,
        };
        if self.halt.is_set() {
            Err(Miss::Stopped)
        } else if is_another {
            self.looked_different.set(changed);
            Err(Miss::Outdated(NotDone::StaleTarget.saying(ANOTHER_ROW)))
        } else if changed {
            self.looked_different.set(true);
            Err(Miss::Outdated(NotDone::StaleTarget.as_str().into()))
        } else if needs_it && hold.covers(frame) {
            Err(Miss::Outdated(hold.message()))
        } else if let Some(None) = copied {
            Err(Miss::Failed(
                NotDone::BadCommand.saying("nothing to copy in that region"),
            ))
        } else {
            Ok(copied.flatten())
        }
    }

    /// What was clicked did not take it: that was greyed out before, and is still.
    async fn is_greyed_out(&self, cmd: &Command, verdict: &Verdict, frame: &Rc<Frame>) -> bool {
        let Parts {
            settings, hands, clock, ..
        } = &self.parts;
        let is_off = |on: Option<&Element>| on.is_some_and(|on| on.is_disabled);
        // A drag can go on from what takes no click.
        let is_click = cmd.has_to_show() && cmd.end_point() == cmd.point();
        let clicked = cmd.point().filter(|_| is_click && !settings.dry_run());
        let Some(at) = clicked.filter(|_| is_off(verdict.shown())) else {
            return false;
        };
        let latest = clock.now() + TURNS_ON_WITHIN;
        while is_off(hands.under(at, frame).await.as_deref()) {
            if clock.now() >= latest {
                return true;
            }
            sleep(LOOKS_EVERY).await;
        }
        false
    }

    /// What has them after a text. Nobody is asked because of it, so nobody waits
    /// for it as long as before a line.
    async fn has_the_keys(&self) -> Option<Arc<Element>> {
        let limit = Duration::from_secs_f64(TELLS_OF_IT_WITHIN);
        timeout(limit, self.parts.hands.keys()).await.ok().flatten()
    }

    /// Whether what has the keys turns out to be a field with this text in it.
    async fn a_field_has(&self, text: &str) -> bool {
        let Parts { clock, .. } = &self.parts;
        let letters = |text: &str| -> String { text.split_whitespace().collect() };
        // The app sends no more than the beginning of what is in it.
        let begins: String = letters(text).chars().take(24).collect();
        let latest = clock.now() + TELLS_OF_IT_WITHIN;
        while clock.now() < latest {
            sleep(LOOKS_EVERY).await;
            let has = self.has_the_keys().await.filter(|has| takes_text(has));
            if has.is_some_and(|has| letters(&has.value).contains(&begins)) {
                return true;
            }
        }
        false
    }

    /// A model typed into something that may take no text, as a list, and its app
    /// cannot say. In Background its window may be behind another, and no picture
    /// shows the text.
    async fn needs_a_look(&self, cmd: &Command, verdict: &Verdict) -> bool {
        let Parts {
            settings,
            forecast,
            clock,
            ..
        } = &self.parts;
        let Some(text) = text_of(cmd) else { return false };
        let is_sure = verdict.fast || verdict.target.as_ref().is_some_and(|into| !may_take_none(into));
        if is_sure || settings.mode != Mode::Drive || settings.blind {
            return false;
        }
        let into = self.has_the_keys().await.filter(|into| may_take_none(into));
        let Some(into) = into.filter(|into| !is_terminal(&into.app)) else {
            return false;
        };
        // Nothing opens in a list.
        let may_have_one = is_place(&into);
        if !forecast.borrow_mut().needs_a_look(text, into, clock.now()) {
            return false;
        }
        if may_have_one && self.a_field_has(text).await {
            forecast.borrow_mut().went_into_a_field();
            return false;
        }
        true
    }

    /// They let the line go for this thing, and its app says that it is there
    /// still, as it was. A count takes longer than a place next to a video looks
    /// the same. Of money it may show another time, and no other amount.
    async fn is_there_still(&self, cmd: &Command, frame: &Rc<Frame>, verdict: &Verdict) -> bool {
        let Some(at) = cmd.point().filter(|at| verdict.let_go && cmd.end_point() == Some(*at)) else {
            return false;
        };
        let there = self.parts.hands.under(at, frame).await;
        there.zip(verdict.shown()).is_some_and(|(now, then)| {
            now.is_as_it_was(then) || verdict.pays && is_still(then, &now) && costs_the_same(then, &now)
        })
    }

    /// `point X Y` on a known element points at the element: the client then
    /// flies to its exact place and not to the model's guess.
    fn on_element(&self, cmd: &Command) -> Option<Command> {
        let Verb::Point(Place::At(at), label) = &cmd.verb else {
            return None;
        };
        let target = self.table()?.elements.at(*at)?;
        Some(Command {
            verb: Verb::Point(Place::On(target), label.clone()),
            written: cmd.written.clone(),
        })
    }
}

/// What has the keys is what had them, as far as its app tells. A text that was just
/// typed there may have changed its name or its place. And of a page that nobody had
/// asked before, an app may first tell only that it is one.
fn is_the_same(had: &Element, has: &Element) -> bool {
    let is_in_it = had.area.contains(has.area.center());
    let is_called_so = !had.name().is_empty() && had.name() == has.name();
    let is_one = had.role == has.role && (had.area.is_where(has.area) || is_called_so);
    had.app == has.app && (is_one || is_in_it && !takes_text(had))
}

/// Where the client shows that a line will act. Taken back if it never does,
/// also when the run is stopped in the middle of the check.
struct Preview<'a> {
    hands: &'a dyn Hands,
    id: LineId,
    sent: Cell<bool>,
}

impl Drop for Preview<'_> {
    fn drop(&mut self) {
        if !self.sent.get() {
            self.hands.withdraw(self.id);
        }
    }
}
