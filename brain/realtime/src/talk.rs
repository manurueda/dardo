//! The conversation: what the user and the service say, and what it means for
//! the other one.

use std::cell::Cell;
use std::future::pending;
use std::mem::take;
use std::rc::Rc;
use std::time::Duration;

use dardo_gate::{Question, says_escape};
use dardo_kernel::job::unless;
use dardo_kernel::speech::Samples;
use dardo_live::{Desk, NOT_UNDERSTOOD, News, Note, Targets, Tools, asks, voiced};
use dardo_protocol::media::RATE;
use dardo_speech::{is_mute, is_stop, level};
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};
use tokio::time::{Instant, sleep_until, timeout};

use crate::calls::Calls;
use crate::check::Check;
use crate::pace::{Pace, Work};
use crate::realtime::Parts;
use crate::screen::Screen;
use crate::service::{Event, Facts, Input, Service};

const BARGED_IN: &str = "stopped: the user started talking over you";
const HEARD_STOP: &str = "refused: the user said stop; nothing runs until they ask again";
/// A client begins to play the voice a little after it got it, so it also
/// ends later.
const PLAYS_LATE: Duration = Duration::from_secs(1);
/// For the service to hear that it is over.
const GOODBYE: Duration = Duration::from_secs(2);
/// A model that was told what came of a call takes its next step sooner than
/// this. Some say nothing when there is none.
const NEXT_STEP: Duration = Duration::from_secs(5);
/// Whoever was asked has answered by then, or wants something else. A slow service takes its next step sooner, too.
const COMES_OR_NOT: Duration = Duration::from_mins(1);
/// The words come after the user has finished, or never.
const WORDS_COME_WITHIN: Duration = Duration::from_secs(5);
/// So soon after they finished the words are of that, though they talk again. Some services
/// have none for a noise.
const WORDS_FOLLOW: Duration = Duration::from_secs(1);
/// Of the sound so much is kept: a yes is short, and then its words come.
const KEPT: usize = 10 * RATE as usize;
/// When a service tells that they began to talk, it was so long before the last sound that
/// stands out of the room.
const BEGAN_WITHIN: usize = RATE as usize;
/// The room is no louder than its quietest moments and so many dB.
const ROOM: f64 = 10.0;
/// Such a moment.
const LOOK: usize = RATE as usize / 25;

/// What the owner of a conversation wants of it.
pub enum Order {
    Hear(Samples),
    Stop,
}

/// Talk until the owner of `orders` lets go of it, or until the service ends
/// it: then the answer is why. `until`: see [`Talk::until`].
pub async fn talk(
    service: Box<dyn Service>,
    parts: Parts,
    orders: UnboundedReceiver<Order>,
    until: Rc<Cell<Option<Instant>>>,
) -> Option<String> {
    let facts = service.facts();
    let (tell, told) = unbounded_channel();
    let (say, events) = unbounded_channel();
    let (note, notes) = unbounded_channel();
    let pace = Rc::new(Pace::new(&facts));
    let check = Check::new(&parts.finder, pace.clone());
    let screen = Screen {
        eyes: parts.finder.eyes.clone(),
        facts,
        pace: pace.clone(),
        service: tell.clone(),
    };
    let desk = parts.finder.desk.clone();
    let tools = Tools::new(desk.clone(), Targets::by_name(parts.finder), note);
    let talk = Talk {
        desk,
        service: tell,
        orders,
        events,
        notes,
        calls: Calls::new(tools, check),
        pace,
        sound: vec![],
        ended: None,
        earlier: None,
        asked: None,
        speak: parts.speak,
        facts,
        heard: String::new(),
        said: String::new(),
        asks: false,
        waited: None,
        is_broken_off: false,
        is_understood: false,
        unheard_until: None,
        answered: None,
        plays_until: None,
        stopped: false,
        until,
    };
    let mut carried = service.carry(told, say);
    match unless(&mut carried, unless(screen.show(), talk.go_on())).await {
        Err(why) => Some(why),
        Ok(Err(never)) => match never {},
        Ok(Ok(())) => {
            // Nobody tells the service anything any more, so it says goodbye.
            let _ = timeout(GOODBYE, carried).await;
            None
        }
    }
}

struct Talk {
    desk: Rc<dyn Desk>,
    service: UnboundedSender<Input>,
    orders: UnboundedReceiver<Order>,
    events: UnboundedReceiver<Event>,
    /// How the tasks ended that the model had delegated.
    notes: UnboundedReceiver<String>,
    calls: Calls,
    pace: Rc<Pace>,
    /// What the microphone heard since the user began to talk.
    sound: Vec<i16>,
    /// They had finished after so much of it, and when that was told.
    ended: Option<(usize, Instant)>,
    /// What they said before that, until then: its words may still come.
    earlier: Option<(Vec<i16>, Instant)>,
    /// The line that waits, and how much of the sound was there when it asked.
    asked: Option<(String, usize)>,
    /// The client plays the model's voice.
    speak: bool,
    facts: Facts,
    /// What the user said so far, and what the model did.
    heard: String,
    said: String,
    /// The model's last words were a question, so what the user says next is
    /// for it.
    asks: bool,
    /// The line that waited for the user when they began to talk.
    waited: Option<Question>,
    /// One of the model waited for them, and ended there.
    is_broken_off: bool,
    /// All that they said since they began is known.
    is_understood: bool,
    /// They have finished, and a line waits for so long to hear what they said.
    unheard_until: Option<Instant>,
    /// When the model was told what came of its last call. It has not ended a
    /// reply since.
    answered: Option<Instant>,
    plays_until: Option<Instant>,
    /// The user said stop, and nothing since.
    stopped: bool,
    /// The next line can go on from the last one until then, for the owner of the conversation.
    until: Rc<Cell<Option<Instant>>>,
}

impl Talk {
    async fn go_on(mut self) {
        loop {
            self.pace.works(self.calls.work());
            let unheard_until = self.unheard_until;
            let gives_up = async {
                match unheard_until {
                    Some(end) => sleep_until(end).await,
                    None => pending().await,
                }
            };
            let (is_at_it, answered) = (self.calls.work() != Work::Nothing, self.answered);
            let note = async {
                // Not in the middle of what they asked for: the model would
                // hand over the rest of the job before that is done.
                if is_at_it {
                    pending::<()>().await;
                }
                if let Some(at) = answered {
                    sleep_until(at + NEXT_STEP).await;
                }
                next(&mut self.notes).await
            };
            let ours = unless(gives_up, unless(note, self.calls.next()));
            match unless(self.orders.recv(), unless(next(&mut self.events), ours)).await {
                Err(Some(Order::Hear(samples))) => {
                    self.pace.hears(&samples);
                    self.sees_what_asks();
                    self.sound.extend_from_slice(&samples);
                    self.forgets(self.sound.len().saturating_sub(KEPT));
                    self.tell(Input::Sound(samples));
                }
                Err(Some(Order::Stop)) => self.calls.stop(),
                Err(None) => return self.leaves().await,
                Ok(Err(event)) => self.react(event).await,
                Ok(Ok(Err(()))) => match &*take(&mut self.heard) {
                    "" => self.answer_a_line(NOT_UNDERSTOOD),
                    all => self.hear(all, true).await,
                },
                Ok(Ok(Ok(Err(note)))) => {
                    self.calls.tools.serves_the_user(false);
                    self.tell(Input::Note(format!("[Dardo note] {note}")));
                }
                Ok(Ok(Ok(Ok(answer)))) => {
                    self.answered = Some(Instant::now());
                    self.expects_more();
                    self.tell(answer);
                }
            }
        }
    }

    fn tell(&self, input: Input) {
        // When nobody takes it, the conversation is about to end.
        let _ = self.service.send(input);
    }

    /// Nobody hears them any more. A text of theirs that was about to go out does so first.
    async fn leaves(&mut self) {
        if self.desk.may_go_on() {
            self.desk.goes_now();
            let _ = timeout(GOODBYE, self.calls.next()).await;
        }
    }

    async fn react(&mut self, event: Event) {
        match event {
            Event::Talking(true) => {
                // The words may come after what the model does for them.
                self.calls.tools.serves_the_user(true);
                self.heard.clear();
                // What they said before is over, unless the service tells of both at once. Its words may
                // still come, or never.
                let over = self.ended.take().filter(|(end, _)| *end < self.sound.len());
                self.earlier = over
                    .filter(|_| !self.is_understood)
                    .map(|(end, told)| (self.sound[..end].to_vec(), told + WORDS_FOLLOW));
                // What they said before a line asked is not to it, however late that is told.
                self.sees_what_asks();
                let asked = self.asked.as_ref().map_or(0, |(_, since)| *since);
                self.forgets(self.begins().max(over.map_or(0, |(end, _)| end)).max(asked));
                self.waited = self.desk.question();
                (self.is_understood, self.unheard_until) = (false, None);
                if !self.goes_on() {
                    self.desk.begins();
                }
                self.give_way();
                self.desk.tell(News::Talking(true));
            }
            Event::Talking(false) => {
                self.expects_more();
                self.ended.get_or_insert((self.sound.len(), Instant::now()));
                let waits = self.is_broken_off || self.desk.question().is_some();
                if waits && !self.is_understood {
                    self.unheard_until = Some(Instant::now() + WORDS_COME_WITHIN);
                } else {
                    self.desk.tell(News::Talking(false));
                }
            }
            Event::Heard { words, complete } => self.hear(&words, complete).await,
            Event::Call { id, tool, args } => {
                self.asks = false;
                self.expects_more();
                let refusal = self.stopped.then_some(HEARD_STOP);
                self.calls.begin(id, tool, args, refusal);
            }
            Event::Cancelled(ids) => self.ends(|calls| calls.cancel(&ids)),
            Event::Interrupted => self.hush(),
            Event::Said(_) | Event::Voice(_) if self.stopped => {}
            Event::Said(words) => {
                self.said.push_str(&words);
                self.answer(self.said.clone(), false);
            }
            Event::Voice(sound) => {
                if self.speak {
                    let now = Instant::now();
                    let lasts = Duration::from_secs_f64(sound.len() as f64 / 2.0 / f64::from(RATE));
                    self.plays_until = Some(self.plays_until.unwrap_or(now).max(now) + lasts);
                    self.desk.tell(News::Voice(sound));
                }
            }
            Event::Finished => {
                self.answered = None;
                let words = take(&mut self.said);
                if !words.trim().is_empty() {
                    self.asks = asks(&words);
                    self.answer(words, true);
                }
                if self.calls.work() == Work::Nothing {
                    match self.asks {
                        true => self.expects_more(),
                        // They may break in on its voice.
                        false => self.until.set(self.plays_until.map(|end| end + PLAYS_LATE)),
                    }
                    self.desk.tell(News::Through);
                }
            }
            Event::Problem(why) => self.desk.tell(News::Problem(why)),
        }
    }

    fn answer(&self, words: String, complete: bool) {
        self.desk.tell(News::Answers { words, complete });
    }

    /// Another line may ask since the last sound.
    fn sees_what_asks(&mut self) {
        let asks = self.desk.question().map(|question| question.name);
        if asks.as_ref() != self.asked.as_ref().map(|(name, _)| name) {
            self.asked = asks.map(|name| (name, self.sound.len()));
        }
    }

    /// So many samples at the start of the sound are of nothing any more. One of them stays: a yes
    /// counts where there is no sound at all.
    fn forgets(&mut self, samples: usize) {
        let samples = samples.min(self.sound.len().saturating_sub(1));
        if samples == 0 {
            return;
        }
        self.sound.drain(..samples);
        self.ended = self.ended.map(|(end, told)| (end.saturating_sub(samples).max(1), told));
        if let Some((_, since)) = &mut self.asked {
            *since = since.saturating_sub(samples);
        }
    }

    /// Where in the sound that is what a service tells of now. A slow one tells of a short
    /// "yes" long after they said it.
    fn begins(&self) -> usize {
        let looks = || self.sound.rchunks(LOOK).map(level);
        let mut quietest: Vec<f64> = looks().collect();
        quietest.sort_unstable_by(f64::total_cmp);
        let room = quietest.get(quietest.len() / 5).map_or(0.0, |quiet| quiet + ROOM);
        let only_the_room = looks().position(|look| look > room).unwrap_or(0) * LOOK;
        self.sound.len().saturating_sub(BEGAN_WITHIN + only_the_room)
    }

    async fn hear(&mut self, words: &str, complete: bool) {
        if complete {
            self.heard.clear();
        }
        self.heard.push_str(words);
        // They may be talking again before these words come.
        let earlier = self.earlier.take().filter(|(_, until)| Instant::now() < *until);
        let end = self.ended.map_or(self.sound.len(), |(end, _)| end);
        let sound = earlier
            .as_ref()
            .map_or(&self.sound[..end], |(sound, _)| sound.as_slice());
        let (words, is_unvoiced) = &voiced(self.heard.clone(), sound);
        if !complete {
            self.earlier = earlier;
        }
        if complete {
            if *is_unvoiced {
                self.desk.note(Note::Unvoiced);
            }
            self.is_understood = true;
            self.answer_a_line(words);
        }
        if !words.is_empty() {
            self.desk.tell(News::Heard {
                words: words.clone(),
                means: None,
                complete,
                goes_on: false,
                stops: is_stop(words),
            });
        }
        if complete {
            self.heard.clear();
            // Another service has stopped by itself, and replies to it.
            if self.facts.duplex && is_stop(words) {
                self.stop().await;
            }
            if is_mute(words) {
                self.desk.tell(News::Muted);
            }
        }
    }

    /// The line that waits hears what the user said, and the model does, too.
    fn answer_a_line(&mut self, words: &str) {
        let waited = self.waited.take();
        // What the model asked itself comes first, unless the line is its own. "Escape" is for the card that they see.
        let is_for_it = !self.asks || self.calls.work() == Work::Acting || says_escape(words);
        if is_for_it || self.desk.question().is_some_and(|line| line.by_itself) {
            self.desk.answer(words, waited.as_ref().filter(|_| is_for_it));
        }
        // "Escape" is for that line alone, too, but a no to it.
        let leaves_it = |line: Question| line.stays_or_goes(words) && !says_escape(words);
        if take(&mut self.is_broken_off) && !words.is_empty() && !waited.is_some_and(leaves_it) {
            self.desk.tell(News::HeldBack);
        }
        if self.unheard_until.take().is_some() {
            self.desk.tell(News::Talking(false));
        }
    }

    /// Whether what the user says now can be about what is under way, or was
    /// asked.
    fn goes_on(&self) -> bool {
        let is_at_it = self.answered.is_some_and(|at| at.elapsed() < NEXT_STEP);
        let is_busy = is_at_it || self.is_heard() || self.calls.work() != Work::Nothing;
        !self.stopped && (self.asks || is_busy)
    }

    /// The next step is the model's, or it has asked them something. Neither may ever come.
    fn expects_more(&self) {
        self.until.set((!self.stopped).then(|| Instant::now() + COMES_OR_NOT));
    }

    /// The voice may still play.
    fn is_heard(&self) -> bool {
        self.plays_until.is_some_and(|end| Instant::now() < end + PLAYS_LATE)
    }

    /// The user begins to talk. What the service does not end by itself then
    /// ends here.
    fn give_way(&mut self) {
        // Nobody else drops a text that they may be going on with.
        if self.facts.duplex || self.desk.may_go_on() {
            self.stopped = false;
            self.ends(|calls| calls.break_off(BARGED_IN));
        }
        if self.is_heard() && !self.facts.follows_playback {
            self.hush();
        }
    }

    fn ends(&mut self, some: impl FnOnce(&mut Calls)) {
        let waits = self.desk.question().is_some();
        some(&mut self.calls);
        self.is_broken_off |= waits && self.desk.question().is_none();
    }

    /// Nobody wants to hear the rest of the reply.
    fn hush(&mut self) {
        self.said.clear();
        self.plays_until = None;
        self.desk.tell(News::Hush);
    }

    /// The user said stop. What the model still says or wants is from before
    /// that.
    async fn stop(&mut self) {
        self.stopped = true;
        self.until.set(None);
        self.hush();
        // First its own calls: the desk waits until nothing acts.
        self.calls.stop();
        self.desk.stop(false).await;
    }
}

/// The next message, or nothing for ever when nobody can send one.
async fn next<T>(messages: &mut UnboundedReceiver<T>) -> T {
    match messages.recv().await {
        Some(message) => message,
        None => pending().await,
    }
}

#[cfg(test)]
mod tests {
    use dardo_gate::{Matter, Reply};
    use dardo_live::testing::{button, scraping, speech, view};
    use serde_json::{Value, json};
    use tokio::time::sleep;

    use super::*;
    use crate::testing::{Scene, Told, duplex, facts};

    fn heard(words: &str, complete: bool) -> Event {
        Event::Heard {
            words: words.into(),
            complete,
        }
    }

    fn hears(words: &str, complete: bool) -> News {
        News::Heard {
            words: words.into(),
            means: None,
            complete,
            goes_on: false,
            stops: is_stop(words),
        }
    }

    fn answers(words: &str, complete: bool) -> News {
        News::Answers {
            words: words.into(),
            complete,
        }
    }

    fn said(words: &str) -> Event {
        Event::Said(words.into())
    }

    /// So many seconds of the model's voice.
    fn voice(seconds: usize) -> Vec<u8> {
        vec![1; seconds * 48_000]
    }

    fn error(result: &(String, Value)) -> &str {
        result.1["error"].as_str().unwrap()
    }

    #[tokio::test(start_paused = true)]
    async fn the_service_hears_the_user_and_does_what_they_say() {
        Scene::play(facts(), false, async |scene| {
            let sound: Samples = [7; 480].into();
            scene.live.hear(sound.clone());
            scene.world.desk.shows([button("Search field", 1016, 558)]);
            scene
                .says([
                    Event::Talking(true),
                    heard("search ", false),
                    heard("for Jev", false),
                    heard("Search for Jev", true),
                    Event::Talking(false),
                ])
                .await;
            let lines = json!({"lines": ["click @\"search field\"", "type \"Jev\"", "press enter"]});
            scene.calls("c1", "act", lines).await;
            scene.says([said("Search"), said("ed."), Event::Finished]).await;
            assert_eq!(
                scene.news(),
                [
                    News::Talking(true),
                    hears("search ", false),
                    hears("search for Jev", false),
                    hears("Search for Jev", true),
                    News::Talking(false),
                    answers("Search", false),
                    answers("Searched.", false),
                    answers("Searched.", true),
                ]
            );
            let done = ["click 1036 568 (ok)", "type \"Jev\" (ok)", "press enter (ok)"];
            assert_eq!(scene.results(), [("c1".into(), json!({"ok": true, "done": done}))]);
            let told = scene.told.borrow();
            assert!(
                told.iter()
                    .any(|(_, told)| matches!(told, Told::Sound(heard) if *heard == sound))
            );
            assert!(told.iter().any(|(_, told)| matches!(told, Told::Screen)));
        })
        .await;
    }

    #[tokio::test(start_paused = true)]
    async fn every_utterance_and_every_reply_begins_anew() {
        Scene::play(facts(), false, async |scene| {
            scene
                .says([heard("open safari", true), heard("and ", false), said("Yes.")])
                .await;
            scene.says([Event::Finished, said("Done"), Event::Finished]).await;
            // A reply without words is none.
            scene.says([Event::Finished, said(" "), Event::Finished]).await;
            let news = scene.news();
            assert_eq!(news[1], hears("and ", false));
            assert_eq!(
                news[3..6],
                [answers("Yes.", true), answers("Done", false), answers("Done", true)]
            );
            assert_eq!(news[6..], [answers(" ", false)]);
        })
        .await;
    }

    #[tokio::test(start_paused = true)]
    async fn it_is_through_when_a_reply_leaves_nothing_to_do() {
        Scene::play(facts(), false, async |scene| {
            let desk = &scene.world.desk;
            let room = [Event::Talking(true), heard("and then", true), Event::Talking(false)];
            scene.says(room).await;
            assert_eq!(desk.through.take(), 0, "it may be for it");
            scene.says([Event::Finished]).await;
            assert_eq!(desk.through.take(), 1, "it was not");
            desk.takes.set(Duration::from_secs(5));
            scene.acts("c1", "press a").await;
            scene.says([Event::Finished]).await;
            assert_eq!(desk.through.take(), 0, "it works");
            sleep(Duration::from_secs(6)).await;
            scene.says([Event::Finished]).await;
            assert_eq!(desk.through.take(), 1);
        })
        .await;
    }

    /// Whoever holds it leaves the pictures where it works until then. A service may say nothing more, and they may not
    /// answer.
    #[tokio::test(start_paused = true)]
    async fn it_goes_on_while_a_step_is_due_or_it_has_asked_them() {
        let wants = || [Event::Talking(true), heard("tidy up", true), Event::Talking(false)];
        let a_minute = || sleep(Duration::from_secs(60));
        Scene::play(facts(), true, async |scene| {
            let goes_on = || scene.live.goes_on();
            assert!(!goes_on(), "nobody has said anything");
            scene.says(wants()).await;
            assert!(goes_on(), "it may be for it");
            a_minute().await;
            assert!(!goes_on(), "it was not");
            scene.says(wants()).await;
            scene.acts("c1", "press a").await;
            assert!(goes_on(), "it has heard what came of that");
            scene.says([Event::Finished]).await;
            assert!(!goes_on());
            scene.says([said("Which one?"), Event::Finished]).await;
            sleep(Duration::from_secs(50)).await;
            assert!(goes_on(), "it has asked them");
            a_minute().await;
            assert!(!goes_on(), "they do not answer");
            scene
                .says([said("Done."), Event::Voice(voice(3)), Event::Finished])
                .await;
            sleep(Duration::from_secs(2)).await;
            assert!(goes_on(), "they may break in on its voice");
            sleep(Duration::from_secs(3)).await;
            assert!(!goes_on());
        })
        .await;
        Scene::play(duplex(), false, async |scene| {
            scene.world.desk.takes.set(Duration::from_secs(5));
            scene.says(wants()).await;
            scene.acts("c1", "press a").await;
            let stop = [Event::Talking(true), heard("stop", true), Event::Talking(false)];
            scene.says(stop).await;
            assert!(!scene.live.goes_on(), "they said stop");
        })
        .await;
    }

    #[tokio::test(start_paused = true)]
    async fn the_voice_is_played_only_for_a_client_that_asked() {
        for speak in [false, true] {
            Scene::play(facts(), speak, async |scene| {
                scene.says([said("Hi"), Event::Voice(voice(1))]).await;
                let mut expected = vec![answers("Hi", false)];
                if speak {
                    expected.push(News::Voice(voice(1)));
                }
                assert_eq!(scene.news(), expected);
            })
            .await;
        }
    }

    /// Some services tell the words before the end, and some after it.
    #[tokio::test(start_paused = true)]
    async fn a_line_that_waits_hears_what_the_user_says() {
        for (says, waits, goes) in [
            ("sí", Some(Reply::Yes), Some(Reply::Yes)),
            ("cancela", Some(Reply::No), Some(Reply::No)),
            (
                "espera, guarda antes",
                None,
                Some(Reply::Else("espera, guarda antes".into())),
            ),
            ("sigue", Some(Reply::Yes), Some(Reply::Yes)),
            ("gracias", None, None),
            // Only a noise.
            ("", None, None),
        ] {
            for (by_itself, first, reply) in [(false, true, &waits), (true, true, &goes), (true, false, &goes)] {
                Scene::play(facts(), false, async |scene| {
                    let desk = &scene.world.desk;
                    match by_itself {
                        true => desk.announce("I press enter"),
                        false => desk.ask("may I press enter?"),
                    }
                    scene.acts("c1", "press enter").await;
                    let mut events = [Event::Talking(true), heard(says, true), Event::Talking(false)];
                    if !first {
                        events.swap(1, 2);
                    }
                    scene.says(events).await;
                    assert_eq!(desk.answers.take().pop(), *reply, "{says} {by_itself} {first}");
                    let talks: Vec<_> = scene
                        .news()
                        .into_iter()
                        .filter(|news| matches!(news, News::Talking(_)))
                        .collect();
                    assert_eq!(talks, [News::Talking(true), News::Talking(false)]);
                })
                .await;
            }
        }
    }

    /// A key of the keyboard is written down as "yes" now and then. What they said before that
    /// is no voice in it, and a no needs none.
    #[tokio::test(start_paused = true)]
    async fn a_yes_in_a_sound_without_a_voice_is_none() {
        for (says, reply) in [
            ("Yes.", None),
            ("Sí, sigue.", None),
            ("No.", Some(Reply::No)),
            ("Stop.", Some(Reply::No)),
        ] {
            Scene::play(facts(), false, async |scene| {
                let desk = &scene.world.desk;
                desk.ask("may I press enter?");
                scene.acts("c1", "press enter").await;
                scene.live.hear(speech(2_000).into());
                scene.live.hear(scraping(1_500).into());
                let events = [Event::Talking(true), heard(says, false), heard(says, true)];
                scene.says(events).await;
                assert_eq!(desk.answers.take().pop(), reply, "{says}");
                assert_eq!(desk.heard_nothing.get(), usize::from(reply.is_none()), "{says}");
                let notes = desk.notes.take();
                assert_eq!(
                    notes.contains(&"Unvoiced".to_owned()),
                    reply.is_none(),
                    "{says} {notes:?}"
                );
                let is_told = |news: &News| matches!(news, News::Heard { .. });
                assert_eq!(scene.news().iter().any(is_told), reply.is_some(), "{says}");
                if reply.is_none() {
                    scene.live.hear(speech(300).into());
                    scene.says([Event::Talking(true), heard(says, true)]).await;
                    assert_eq!(desk.answers.take().pop(), Some(Reply::Yes), "{says}");
                }
            })
            .await;
        }
    }

    /// Nobody talks. Unlike `quiet`, which is the same all the time, it never looks like a voice.
    fn room(ms: usize, softer: i16) -> Vec<i16> {
        scraping(ms).iter().map(|level| level / softer).collect()
    }

    /// In a loud room, in a quiet one and with a microphone that gives nothing: a yes counts,
    /// and what they said before is no voice for a noise, however soft it is. `told`: the service
    /// told of that, and not all at once.
    #[tokio::test(start_paused = true)]
    async fn it_does_not_matter_how_late_a_service_tells_that_they_talk() {
        let yes = Some(Reply::Yes);
        for softer in [10, 100, i16::MAX] {
            for late in [0, 900, 1_100, 4_000] {
                for (last, told, reply) in [
                    (speech(300), false, yes.clone()),
                    (speech(300), true, yes.clone()),
                    (scraping(300), false, None),
                    (scraping(300), true, None),
                    (room(300, softer / 2), true, None),
                ] {
                    Scene::play(facts(), false, async |scene| {
                        let desk = &scene.world.desk;
                        let mut events = vec![Event::Talking(true), heard("thanks", true), Event::Talking(false)];
                        scene.live.hear(speech(300).into());
                        if told {
                            scene.says(events.drain(..)).await;
                        }
                        desk.ask("may I press enter?");
                        scene.acts("c1", "press enter").await;
                        for sound in [room(1_500, softer), last, room(late, softer)] {
                            scene.live.hear(sound.into());
                        }
                        events.extend([Event::Talking(true), heard("Yes.", true)]);
                        scene.says(events).await;
                        assert_eq!(desk.answers.take().pop(), reply, "{softer} {late} {told}");
                    })
                    .await;
                }
            }
        }
    }

    /// Before its words come a key can fall, or they say more. `again`: the service has told of
    /// that as well.
    #[tokio::test(start_paused = true)]
    async fn a_yes_has_the_sound_until_they_had_finished() {
        let key = |later| [room(later, 100), scraping(20)].concat();
        for (first, then, reply) in [
            (speech(300), key(300), Some(Reply::Yes)),
            (speech(300), key(1_200), Some(Reply::Yes)),
            (speech(300), key(4_000), Some(Reply::Yes)),
            (scraping(300), [room(300, 100), speech(300)].concat(), None),
        ] {
            for again in [false, true] {
                Scene::play(facts(), false, async |scene| {
                    let desk = &scene.world.desk;
                    desk.ask("may I press enter?");
                    scene.acts("c1", "press enter").await;
                    scene.live.hear(first[..].into());
                    scene.says([Event::Talking(true), Event::Talking(false)]).await;
                    scene.live.hear(then[..].into());
                    scene.says(again.then_some(Event::Talking(true))).await;
                    scene.says([heard("Yes.", true)]).await;
                    assert_eq!(desk.answers.take().pop(), reply, "{} {again}", then.len());
                })
                .await;
            }
        }
    }

    /// Some services have no words for a noise, nor for all that they say. What comes then has its
    /// own sound.
    #[tokio::test(start_paused = true)]
    async fn what_has_no_words_does_not_stand_for_what_comes_next() {
        for (first, then, reply) in [
            (scraping(300), speech(300), Some(Reply::Yes)),
            (speech(300), scraping(300), None),
        ] {
            Scene::play(facts(), false, async |scene| {
                let desk = &scene.world.desk;
                desk.ask("may I press enter?");
                scene.acts("c1", "press enter").await;
                scene.live.hear(first[..].into());
                scene.says([Event::Talking(true), Event::Talking(false)]).await;
                sleep(Duration::from_secs(2)).await;
                scene.live.hear([room(1_500, 100), then].concat().into());
                scene
                    .says([Event::Talking(true), Event::Talking(false), heard("Yes.", true)])
                    .await;
                assert_eq!(desk.answers.take().pop(), reply);
            })
            .await;
        }
    }

    /// They said yes, a slow service told nothing of it, they clicked, and the next line asks.
    #[tokio::test(start_paused = true)]
    async fn a_yes_from_before_a_line_asked_is_none_to_it() {
        for (before, since, reply) in [
            (speech(300), room(300, 100), None),
            (room(300, 100), speech(300), Some(Reply::Yes)),
        ] {
            Scene::play(facts(), false, async |scene| {
                let desk = &scene.world.desk;
                desk.ask("may I press enter?");
                scene.acts("c1", "press enter").await;
                scene.live.hear([before, room(1_000, 100)].concat().into());
                sleep(Duration::from_millis(1)).await;
                desk.ask("may I delete it?");
                scene
                    .live
                    .hear([room(300, 100), since, room(1_500, 100)].concat().into());
                scene
                    .says([Event::Talking(true), Event::Talking(false), heard("Yes.", true)])
                    .await;
                assert_eq!(desk.answers.take().pop(), reply);
            })
            .await;
        }
    }

    /// The app counts down again once they have finished.
    #[tokio::test(start_paused = true)]
    async fn the_user_has_not_finished_before_it_is_known_what_they_said() {
        for (words, by_itself, reply) in [
            ("espera", true, Some(Reply::No)),
            ("sí", false, Some(Reply::Yes)),
            ("", true, Some(Reply::Else(NOT_UNDERSTOOD.into()))),
            ("", false, None),
        ] {
            Scene::play(facts(), false, async |scene| {
                let desk = &scene.world.desk;
                match by_itself {
                    true => desk.announce("I press enter"),
                    false => desk.ask("may I press enter?"),
                }
                scene
                    .says([Event::Talking(true), heard(words, false), Event::Talking(false)])
                    .await;
                sleep(WORDS_COME_WITHIN / 2).await;
                // They go on.
                scene
                    .says([Event::Talking(true), heard(words, false), Event::Talking(false)])
                    .await;
                sleep(WORDS_COME_WITHIN - Duration::from_millis(10)).await;
                assert!(!scene.news().contains(&News::Talking(false)) && desk.answers.take().is_empty());
                sleep(Duration::from_millis(20)).await;
                let all = Some(hears(words, true)).filter(|_| !words.is_empty());
                let told: Vec<_> = [News::Talking(false)].into_iter().chain(all).collect();
                assert_eq!(scene.news(), told, "that is all they said");
                assert_eq!(desk.answers.take().pop(), reply, "{words} {by_itself}");
            })
            .await;
        }
    }

    /// Some services end what they do when the user begins to talk. What they
    /// said then is an answer to it all the same.
    #[tokio::test(start_paused = true)]
    async fn a_line_that_ends_when_they_begin_does_not_go_by_itself_the_next_time() {
        let messages = Matter::Messages { talked_since: false };
        for (says, matter, held_back) in [
            ("no", Matter::Line, true),
            ("escape", Matter::Line, true),
            ("how much is it?", Matter::Line, true),
            ("yes", Matter::Line, false),
            ("OK, go on", Matter::Line, false),
            ("thanks", Matter::Line, false),
            ("", Matter::Line, false),
            ("yes", messages, false),
            ("delete them", messages, true),
        ] {
            for (service, ends) in [(duplex(), None), (facts(), Some(Event::Cancelled(vec!["c1".into()])))] {
                Scene::play(service, false, async |scene| {
                    scene.world.desk.asks("I press enter", true, matter);
                    scene.acts("c1", "press enter").await;
                    scene.says([Event::Talking(true)].into_iter().chain(ends)).await;
                    assert_eq!(scene.world.desk.question(), None);
                    scene.says([heard(says, true), Event::Talking(false)]).await;
                    let news = scene.news();
                    let at = |told: News| news.iter().position(|news| *news == told);
                    let (held, all) = (at(News::HeldBack), at(hears(says, true)));
                    assert_eq!(held.is_some(), held_back, "{says}");
                    assert!(!held_back || held < all, "{says}: they can ask for it again");
                    // It is of what they said then.
                    scene.says([Event::Talking(true), heard("go on", true)]).await;
                    assert!(!scene.news().contains(&News::HeldBack));
                })
                .await;
            }
        }
    }

    /// Whether it is for the model or for a job, only they know.
    #[tokio::test(start_paused = true)]
    async fn an_answer_to_the_model_is_no_yes_to_the_line_of_a_job() {
        for (says, own, by_itself, reply) in [
            ("yes", false, true, None),
            ("no", false, false, None),
            ("no", false, true, Some(Reply::No)),
            ("escape", false, false, Some(Reply::No)),
            ("yes", true, false, Some(Reply::Yes)),
        ] {
            Scene::play(facts(), false, async |scene| {
                let desk = &scene.world.desk;
                match by_itself {
                    true => desk.announce("I press enter"),
                    false => desk.ask("may I press enter?"),
                }
                if own {
                    scene.acts("c1", "press enter").await;
                }
                scene.says([said("Shall I?"), Event::Finished]).await;
                scene
                    .says([Event::Talking(true), Event::Talking(false), heard(says, true)])
                    .await;
                assert_eq!(desk.answers.take().pop(), reply, "{says} {own} {by_itself}");
            })
            .await;
        }
    }

    #[tokio::test(start_paused = true)]
    async fn a_yes_is_for_the_line_that_waited_when_they_began() {
        for (says, reply) in [("yes", None), ("no", Some(Reply::No))] {
            Scene::play(facts(), false, async |scene| {
                let desk = &scene.world.desk;
                scene.says([Event::Talking(true)]).await;
                desk.announce("I press enter");
                scene.says([Event::Talking(false), heard(says, true)]).await;
                assert_eq!(desk.answers.take().pop(), reply);
            })
            .await;
        }
    }

    #[tokio::test(start_paused = true)]
    async fn an_interrupted_reply_is_forgotten() {
        Scene::play(facts(), true, async |scene| {
            let words = "act {\"lines\": [\"press enter\"]}";
            scene.says([said(words), Event::Interrupted, Event::Finished]).await;
            scene.says([said("Sorry"), Event::Finished]).await;
            assert_eq!(
                scene.news(),
                [
                    answers(words, false),
                    News::Hush,
                    answers("Sorry", false),
                    answers("Sorry", true)
                ]
            );
            // Words are never a call, whatever they look like.
            assert!(scene.world.desk.lines.borrow().is_empty() && scene.results().is_empty());
        })
        .await;
    }

    #[tokio::test(start_paused = true)]
    async fn a_problem_does_not_end_the_conversation() {
        Scene::play(facts(), false, async |scene| {
            scene.says([Event::Problem("no credit left".into()), said("Hi")]).await;
            assert_eq!(
                scene.news(),
                [News::Problem("no credit left".into()), answers("Hi", false)]
            );
        })
        .await;
    }

    #[tokio::test(start_paused = true)]
    async fn a_stop_ends_what_is_under_way_and_the_conversation_goes_on() {
        Scene::play(facts(), false, async |scene| {
            scene.world.desk.takes.set(Duration::from_secs(5));
            scene.acts("c1", "press a").await;
            scene.live.stop();
            sleep(Duration::from_millis(1)).await;
            assert!(!scene.world.desk.is_acting());
            assert_eq!(error(&scene.results()[0]), "stopped by the user");
            // Whoever stopped it does not have to be told to.
            assert_eq!(scene.world.desk.stops.get(), 0);
            scene.world.desk.takes.set(Duration::ZERO);
            scene.acts("c2", "press b").await;
            assert_eq!(scene.results()[1].1["ok"], true);
        })
        .await;
    }

    /// Once it has done what it is at, and some say nothing when they have.
    #[tokio::test(start_paused = true)]
    async fn the_model_hears_how_a_delegated_task_ended() {
        for says_so in [true, false] {
            Scene::play(facts(), false, async |scene| {
                scene
                    .calls("c1", "task", json!({"op": "delegate", "text": "tidy up"}))
                    .await;
                assert_eq!(scene.notes(), [""; 0], "it may have more to do");
                match says_so {
                    true => scene.says([Event::Finished]).await,
                    false => sleep(NEXT_STEP).await,
                }
                assert_eq!(scene.notes(), ["Delegated task #1 ended: done: tidy up"], "{says_so}");
            })
            .await;
        }
    }

    #[tokio::test(start_paused = true)]
    async fn what_they_ask_for_now_does_not_wait_for_a_job() {
        Scene::play(facts(), false, async |scene| {
            let desk = &scene.world.desk;
            desk.jobs_take.set(Duration::from_secs(60));
            let says = |words| [Event::Talking(true), heard(words, true), Event::Talking(false)];
            let is_busy = |n: usize| error(&scene.results()[n]).starts_with("busy");
            scene.says(says("look in the mail, and press a")).await;
            scene
                .calls("c1", "task", json!({"op": "delegate", "text": "look in the mail"}))
                .await;
            scene.acts("c2", "press a").await;
            assert!(is_busy(1) && desk.rooms.get() == 0, "both are for the same words");
            scene.says([Event::Finished]).await;
            scene.says(says("where is the wifi")).await;
            scene.calls("c3", "draw", json!({"lines": ["circle 1 2 30"]})).await;
            assert!(is_busy(2) && desk.rooms.get() == 0, "it only shows something");
            let second = Duration::from_secs(1);
            desk.takes.set(NEXT_STEP + second);
            scene.acts("c4", "press b").await;
            sleep(NEXT_STEP).await;
            assert_eq!((desk.rooms.get(), scene.results().len()), (1, 3));
            assert_eq!(scene.notes(), [""; 0], "it is in the middle of that");
            sleep(second * 2).await;
            assert_eq!(scene.results()[3].1["ok"], json!(true));
            assert_eq!(scene.notes(), [""; 0], "it may have more to do");
            scene.says([Event::Finished]).await;
            assert_eq!(scene.notes(), ["Delegated task #1 ended: stopped: look in the mail"]);
            // Nobody asked for what it does after that.
            let _program = desk.take_turn().unwrap();
            scene.acts("c5", "press c").await;
            assert!(is_busy(4) && desk.rooms.get() == 1);
        })
        .await;
    }

    #[tokio::test(start_paused = true)]
    async fn a_service_that_yields_by_itself_decides_what_ends() {
        Scene::play(facts(), true, async |scene| {
            scene.world.desk.takes.set(Duration::from_secs(5));
            scene.says([Event::Voice(voice(10))]).await;
            scene.acts("c1", "press a").await;
            scene.news();
            scene.says([Event::Talking(true), heard("stop", true)]).await;
            assert_eq!(scene.news(), [News::Talking(true), hears("stop", true)]);
            assert!(scene.world.desk.is_acting() && scene.results().is_empty());
            scene
                .says([Event::Cancelled(vec!["c1".into()]), Event::Interrupted])
                .await;
            assert_eq!(scene.news(), [News::Hush]);
            assert!(!scene.world.desk.is_acting() && scene.results().is_empty());
        })
        .await;
    }

    #[tokio::test(start_paused = true)]
    async fn talking_over_a_voice_that_the_service_does_not_follow_ends_it() {
        let service = Facts {
            follows_playback: false,
            ..facts()
        };
        Scene::play(service, true, async |scene| {
            scene.world.desk.takes.set(Duration::from_secs(5));
            scene.acts("c1", "press a").await;
            scene.says([Event::Voice(voice(10)), Event::Finished]).await;
            scene.news();
            scene.says([Event::Talking(true)]).await;
            assert_eq!(scene.news(), [News::Hush, News::Talking(true)]);
            // The service decides about the rest.
            assert!(scene.world.desk.is_acting() && scene.results().is_empty());
            scene.says([Event::Talking(false), Event::Talking(true)]).await;
            assert_eq!(scene.news(), [News::Talking(false), News::Talking(true)]);
        })
        .await;
    }

    #[tokio::test(start_paused = true)]
    async fn talking_over_a_duplex_model_silences_it() {
        Scene::play(duplex(), true, async |scene| {
            // Two seconds in two pieces, the second while the first plays.
            for _ in 0..2 {
                scene.says([said("one two"), Event::Voice(voice(1))]).await;
            }
            scene.news();
            sleep(Duration::from_millis(2900)).await;
            // The client plays it a little later than it got it.
            scene.says([Event::Talking(true), said("three"), Event::Finished]).await;
            assert_eq!(
                scene.news(),
                [
                    News::Hush,
                    News::Talking(true),
                    answers("three", false),
                    answers("three", true)
                ]
            );
            // Nothing plays any more.
            scene.says([Event::Talking(false), Event::Talking(true)]).await;
            assert_eq!(scene.news(), [News::Talking(false), News::Talking(true)]);
            scene.says([Event::Voice(voice(1))]).await;
            sleep(Duration::from_millis(2100)).await;
            scene.news();
            scene.says([Event::Talking(true)]).await;
            assert_eq!(scene.news(), [News::Talking(true)]);
        })
        .await;
    }

    #[tokio::test(start_paused = true)]
    async fn talking_over_the_work_of_a_duplex_model_stops_it() {
        Scene::play(duplex(), true, async |scene| {
            scene.world.desk.takes.set(Duration::from_secs(5));
            scene.acts("c1", "press a").await;
            scene.acts("c2", "press b").await;
            scene.says([Event::Talking(true)]).await;
            let results = scene.results();
            assert_eq!(results.iter().map(error).collect::<Vec<_>>(), [BARGED_IN, BARGED_IN]);
            assert_eq!(*scene.world.desk.lines.borrow(), ["press a"]);
            assert!(!scene.world.desk.is_acting());
        })
        .await;
    }

    #[tokio::test(start_paused = true)]
    async fn who_wants_nobody_to_listen_says_so_to_us_and_not_to_the_service() {
        for service in [facts(), duplex()] {
            Scene::play(service, true, async |scene| {
                scene.says([heard("stop liste", false)]).await;
                assert_eq!(scene.news(), [hears("stop liste", false)]);
                scene.says([heard("Stop listening.", true)]).await;
                assert_eq!(scene.news(), [hears("Stop listening.", true), News::Muted]);
            })
            .await;
        }
    }

    #[tokio::test(start_paused = true)]
    async fn a_spoken_stop_holds_until_the_user_speaks_again() {
        Scene::play(duplex(), true, async |scene| {
            let desk = &scene.world.desk;
            desk.takes.set(Duration::from_secs(5));
            scene
                .says([Event::Talking(true), heard("St", false), heard("op", false)])
                .await;
            // It started before the words were complete.
            scene.acts("c1", "press a").await;
            assert_eq!(desk.stops.get(), 0);
            scene.news();
            scene.says([heard("Stop.", true), Event::Talking(false)]).await;
            assert_eq!(scene.news(), [hears("Stop.", true), News::Hush, News::Talking(false)]);
            assert_eq!((desk.stops.get(), desk.is_acting()), (1, false));
            assert_eq!(error(&scene.results()[0]), "stopped by the user");
            // The model still thinks it should go on.
            scene
                .says([said("Sure, "), Event::Voice(voice(1)), Event::Finished])
                .await;
            scene.acts("c2", "press b").await;
            assert!(scene.news().is_empty());
            assert_eq!(error(&scene.results()[1]), HEARD_STOP);
            desk.takes.set(Duration::ZERO);
            assert_eq!(desk.begins.take(), 1);
            scene.says([Event::Talking(true), said("Yes?")]).await;
            assert_eq!(desk.begins.take(), 1, "what was stopped does not go on");
            scene.acts("c3", "press c").await;
            assert_eq!(scene.news(), [News::Talking(true), answers("Yes?", false)]);
            assert_eq!(scene.results()[2].1["ok"], true);
            assert_eq!(*desk.lines.borrow(), ["press a", "press c"]);
        })
        .await;
    }

    #[tokio::test(start_paused = true)]
    async fn what_the_user_says_is_new_when_nothing_is_under_way_and_nothing_was_asked() {
        Scene::play(facts(), true, async |scene| {
            let desk = &scene.world.desk;
            let is_new = async || {
                scene.says([Event::Talking(true), Event::Talking(false)]).await;
                desk.begins.take() == 1
            };
            assert!(is_new().await, "at first");
            desk.takes.set(Duration::from_secs(1));
            scene.acts("c1", "press a").await;
            assert!(!is_new().await, "it is at work");
            scene.says([Event::Finished]).await;
            sleep(Duration::from_secs(2)).await;
            assert!(!is_new().await, "it thinks about the next step");
            for which in ["Which one? Tell me.", "どれですか？"] {
                scene.says([said(which), Event::Finished]).await;
                sleep(Duration::from_secs(60)).await;
                assert!(!is_new().await, "they answer");
            }
            scene.acts("c2", "press b").await;
            sleep(Duration::from_secs(2)).await;
            scene.says([Event::Finished]).await;
            assert!(is_new().await, "it was done, and said nothing");
            scene.acts("c3", "press c").await;
            sleep(Duration::from_secs(1) + NEXT_STEP).await;
            assert!(is_new().await, "not even that it was done");
            scene.says([Event::Voice(voice(1)), Event::Finished]).await;
            assert!(!is_new().await, "they talk over it");
            sleep(Duration::from_secs(2)).await;
            assert!(is_new().await);
            scene.says([said("All set."), Event::Finished]).await;
            assert!(is_new().await, "it asked nothing");
        })
        .await;
    }

    #[tokio::test(start_paused = true)]
    async fn a_request_that_begins_with_stop_is_none() {
        Scene::play(duplex(), true, async |scene| {
            scene.says([Event::Talking(true), heard("Stop the timer", true)]).await;
            scene.acts("c1", "press a").await;
            assert_eq!(scene.world.desk.stops.get(), 0);
            assert_eq!(scene.results()[0].1["ok"], true);
        })
        .await;
    }

    /// The screen changes four times a second.
    async fn moves(scene: &Scene, seconds: u32) {
        for i in 0..seconds * 4 {
            sleep(Duration::from_millis(250)).await;
            let t = scene.world.ring.newest().unwrap().t + 0.25;
            scene.world.ring.push(view(t, 32, 24, 50 * (1 + i % 4) as u8));
        }
    }

    #[tokio::test(start_paused = true)]
    async fn sees_more_while_the_user_talks_and_after_an_action() {
        let film = facts();
        let billed = Facts {
            fps: 0.5,
            burst_fps: 2.5,
            kept: Some(2),
            ..facts()
        };
        for (service, rest, talking, burst) in [(film, 3.0, 1.0, 1.0), (billed, 3.0, 2.0, 0.4)] {
            Scene::play(service, false, async |scene| {
                let gaps = |start: Instant| {
                    let times = scene.screenshots(start);
                    times.windows(2).map(|pair| pair[1] - pair[0]).collect::<Vec<_>>()
                };
                // A new screenshot comes every 250 ms, so that is how late one can be.
                let about = |gap: f64, wanted: f64| (wanted..wanted + 0.26).contains(&(gap + 0.001));
                let start = Instant::now();
                moves(&scene, 12).await;
                assert!(gaps(start).iter().all(|gap| about(*gap, rest)), "{:?}", gaps(start));
                let start = Instant::now();
                for _ in 0..12 {
                    scene.live.hear([3000; 960].into());
                    moves(&scene, 1).await;
                }
                assert!(
                    gaps(start)[1..].iter().all(|gap| about(*gap, talking)),
                    "{:?}",
                    gaps(start)
                );
                sleep(Duration::from_secs(5)).await;
                let start = Instant::now();
                scene.acts("c1", "press a").await;
                moves(&scene, 2).await;
                let first = gaps(start);
                assert!(first.iter().all(|gap| about(*gap, burst)), "{first:?}");
                assert!(first.len() >= if burst < 1.0 { 3 } else { 1 }, "{first:?}");
                moves(&scene, 12).await;
                let last = *gaps(start).last().unwrap();
                assert!(about(last, rest), "{last}");
            })
            .await;
        }
    }

    #[tokio::test(start_paused = true)]
    async fn the_service_can_end_it() {
        Scene::play(facts(), false, async |scene| {
            scene.world.desk.takes.set(Duration::from_secs(5));
            scene.acts("c1", "press a").await;
            let ended = scene.live.ended();
            scene.over.send("the quota is used up".into()).unwrap();
            assert_eq!(ended.await, "the quota is used up");
            assert_eq!(scene.live.ended().await, "the quota is used up");
            assert!(!scene.world.desk.is_acting());
            // Nobody listens, and that is no problem.
            scene.live.hear([0; 480].into());
            scene.live.stop();
        })
        .await;
    }

    /// They go on behind a whole sentence, so the text that waited for that stays where it is. Whoever turns the microphone
    /// off has said it all.
    #[tokio::test(start_paused = true)]
    async fn a_text_goes_out_when_nothing_more_of_it_comes() {
        for (service, goes_on) in [(facts(), true), (duplex(), true), (facts(), false)] {
            Scene::play(service, false, async |scene| {
                scene.world.desk.rests.set(Duration::from_secs(3));
                let lines = json!({"lines": ["type \"I am late\"", "press enter"]});
                scene.calls("c1", "act", lines).await;
                let typed = vec!["type \"I am late\"".to_owned()];
                assert_eq!(*scene.world.desk.lines.borrow(), typed);
                if goes_on {
                    scene.says([Event::Talking(true)]).await;
                    assert_eq!(scene.results().iter().map(error).collect::<Vec<_>>(), [BARGED_IN]);
                }
                let Scene { world, live, .. } = scene;
                drop(live);
                sleep(Duration::from_secs(5)).await;
                assert_eq!(world.desk.lines.borrow().len(), if goes_on { 1 } else { 2 });
            })
            .await;
        }
    }

    #[tokio::test(start_paused = true)]
    async fn it_ends_when_its_owner_lets_go() {
        Scene::play(facts(), false, async |scene| {
            scene.world.desk.takes.set(Duration::from_secs(5));
            scene.acts("c1", "press a").await;
            let Scene { world, live, told, .. } = scene;
            assert!(world.desk.is_acting());
            drop(live);
            sleep(Duration::from_millis(1)).await;
            assert!(!world.desk.is_acting());
            assert!(world.desk.take_turn().is_some());
            let before = told.borrow().len();
            world.push_screen(9.0, Some((0, 0)));
            sleep(Duration::from_secs(10)).await;
            assert_eq!(told.borrow().len(), before);
        })
        .await;
    }
}
