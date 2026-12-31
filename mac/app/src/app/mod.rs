//! The app itself: what the user wants, what the brain says and what macOS
//! allows come together here.

mod account;
mod allowing;
mod aloud;
mod asking;
mod behind;
mod bringing;
mod choosing;
mod diary;
mod did;
mod glance;
mod hearing;
mod internet;
mod kept;
mod knowing;
mod left;
mod letters;
mod lights;
mod limits;
mod live;
mod offering;
mod patience;
mod pause;
mod programs;
mod recording;
mod repeats;
mod reporting;
mod seen;
mod session;
mod setup;
mod signing_in;
mod steps;
mod stuck;
mod talking;
mod telling;
#[cfg(test)]
mod tests;
mod to_do;
mod unseen;
mod updating;
mod usage;
mod waits;
mod ways;
mod welcome;
mod whats_new;
mod yielding;

use std::io;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use dardo_data::{AppCheck, Lack, Recordings};
use dardo_eyes::Hold;
use dardo_kernel::Account;
use dardo_kernel::job::Job;
use dardo_knows::Knows;
use dardo_language::{Failed, Texts};
use dardo_lines::itself::KNOWS;
use dardo_protocol::NackScope;
use dardo_protocol::brain::Limits;
use dardo_providers::Provider;
use dardo_stage::{Choices, Stage, Touch};
use dardo_system::Mapping;
use dardo_text::tongue::Tongue;
use dardo_usage::{Number, Usage};
use dardo_voice::Reading;
use futures_util::FutureExt;
use tokio::sync::mpsc::{UnboundedReceiver, unbounded_channel};
use tokio::sync::watch;
use tokio::time::Instant;

use bringing::NotHere;

use crate::errands::Errands;
use crate::host::{SERVER, by_host};
use crate::light::Light;
use crate::memory::Memory;
use crate::microphone::{self, Microphone};
use crate::mind::{Mind, Thinker};
use crate::notice::Notice;
use crate::open::{self, Open};
use crate::orders::Orders;
use crate::others::Others;
use crate::ports::{Places, Ports};
use crate::report::Evidence;
use crate::settings::Settings;
use crate::shortcut::TalkKey;
use crate::show::{self, Show, now};
use crate::tasks::Tasks;
use crate::view::{Fix, Problem, Rehearsal, View};
use crate::wait::{first_of, there};
use crate::wish::Wish;
use allowing::Asked;
use behind::Behind;
use diary::Noted;
use glance::Glance;
use live::{Live, Setback};
use offering::Line;
use patience::Patience;
use session::Broken;
use signing_in::SignedOut;
use telling::Announced;
use unseen::Awaited;
use usage::Asking;
use waits::Waits;
use welcome::Welcome;
use whats_new::News;

/// What there is to see before the app runs.
pub fn first_view(version: &'static str, places: &Places) -> View {
    View {
        version,
        settings: Arc::new(Settings::load(&settings_file(places))),
        has_old_tasks: tasks_file(places).exists(),
        ..View::default()
    }
}

/// Until the user quits: until nobody is left to wish for anything.
/// `view`: begins as [`first_view`].
pub async fn run(
    ports: Ports,
    wishes: UnboundedReceiver<Wish>,
    view: watch::Sender<View>,
    stage: Stage,
    touches: UnboundedReceiver<Touch>,
) {
    App::new(ports, wishes, view, stage, touches).run().await;
}

struct App {
    ports: Ports,
    wishes: UnboundedReceiver<Wish>,
    seen: watch::Sender<View>,
    view: View,
    show: Show,
    mind: Mind,
    /// `None`: nobody is there yet.
    thinker: Option<Thinker>,
    open: Option<Open>,
    microphone: Option<Microphone>,
    errands: Errands<Errand, Then>,
    /// While the apps are asked what is open. Once this is gone nothing comes of it.
    asks_what_is_open: Option<Job<()>>,
    tasks: Tasks,
    orders: Orders,
    evidence: Evidence,
    /// The last picture of the sessions that are over.
    pictured: Option<Mapping>,
    memory: Memory,
    /// With what they told it to remember, once they keep cards and want a memory.
    knows: Option<Knows>,
    /// Whether to keep what they said: they are asked, or soon will be.
    offer: Option<Line>,
    /// Of what they said or wrote last: it answers them in it. What it shows by
    /// itself is in the language of the windows, see [`App::shown`].
    tongue: Tongue,
    /// Of the last card about money: what comes of that stands on it, whatever they talk in by
    /// then.
    payment_tongue: Tongue,
    /// The last thing that went by itself, or is about to.
    announced: Option<Announced>,
    wants: Wants,
    /// Why nothing goes on until the user wants something again.
    broken: Option<Broken>,
    /// Why something did not come when they wanted it.
    not_here: Option<NotHere>,
    /// This one is to think as soon as all of it is there.
    wanted: Option<&'static Provider>,
    /// This one has said a word, and thinks as soon as the settings are read again.
    took: Option<&'static Provider>,
    /// A card of theirs says that nobody is signed in to whoever thinks. `None`: they have since.
    signed_out: Option<SignedOut>,
    /// Why the speech model did not come the last time, in English.
    not_fetched: Option<String>,
    /// How long after that it is fetched again.
    fetches_after: Duration,
    fetch_patience: Patience,
    /// They wanted to speak and macOS does not let the app hear them.
    deaf: bool,
    /// macOS lets it use the apps that the user chose, and no other.
    some_apps_only: bool,
    /// `None`: a picture of the screen has come, or they know why none does.
    awaited: Option<Awaited>,
    /// They were told in these words that none comes, and none has come since.
    unseen: Option<String>,
    /// The same of why it cannot begin.
    stuck: Option<String>,
    /// Why no picture leaves now.
    hides: Option<Hold>,
    asked: Option<Asked>,
    live: Live,
    /// They turned it on, and do not know yet whether it hears them.
    greets: bool,
    /// The other apps that use the microphone.
    others: Others,
    /// They know that Live waits for one of those.
    knows_who: bool,
    /// Since Esc twice muted it, or unmuted it, nothing else has.
    switched_by_esc: Option<Instant>,
    /// Why Live does not go on. It is tried again.
    setback: Option<Setback>,
    patience: Patience,
    /// What they said last with the talk keys.
    said: Vec<i16>,
    recordings: Recordings,
    /// What those who make Dardo are told, and what they were told lately.
    usage: Usage,
    asking: Asking,
    /// They talk to Live, or said something with the talk keys, and it is not
    /// known yet what.
    is_unheard: bool,
    /// When what they asked for began, until the brain says what it does about it.
    begun: Option<f64>,
    /// The brain says that the model thinks about what they said in the conversation.
    model_thinks: bool,
    /// What it said last, to be said aloud if nothing is done after it.
    answer: Option<String>,
    /// What it says aloud once they are through.
    unsaid: Vec<Reading>,
    /// Whether VoiceOver read the screen to them when it was looked last.
    has_voice_over: bool,
    behind: Behind,
    /// Which they are, or why they do not work.
    talk_keys: Result<TalkKey, String>,
    /// Whether anybody hears them take over, and the keys that macOS tells no window of.
    is_guarded: bool,
    /// Whether anything went on at the last two Esc.
    escaped: [bool; 2],
    /// Their look at the steps of what it is doing.
    glance: Glance,
    /// `None`: they know how it goes.
    welcome: Option<Welcome>,
    /// `None`: they know all of it.
    news: Option<News>,
    /// What `dardo doctor` knows of the app.
    check: Option<AppCheck>,
    noted: Noted,
    /// What was said last of their plan with Claude, while they want to see it.
    limits: Option<Limits>,
    /// Who was signed in to Claude Code when that was known last.
    payer: Option<Account>,
    /// So often they have taken somebody else to think.
    takes: u32,
    /// The brain of this session has said what goes on by itself. What is new after that begins now.
    knows_repeats: bool,
    waits: Waits,
    /// When somebody last did something, or it did something for them.
    stirred: Instant,
    /// In a window is something of theirs that they have not kept yet.
    has_draft: bool,
    /// A newer version waits until nobody would notice.
    is_due: bool,
    /// A newer version has its place, and begins once this one is gone.
    is_replaced: bool,
}

/// What the user wants now. It happens as soon as it can.
#[derive(Default)]
struct Wants {
    request: Option<Request>,
    /// They hold the talk keys.
    talks: bool,
    /// Since when. In Live too, which hears them without.
    pressed: Option<Instant>,
    /// What they say while it is still at something from when it heard them all the time, until it is sure
    /// that they hold Control for that: the brain cannot take back what it has heard, and goes on.
    unsure: Option<Vec<i16>>,
}

enum Request {
    Ask(String),
    /// Only to see what it would do.
    Rehearse(String),
    /// What a button under something that did not work stands for.
    GoOn(String),
}

#[derive(PartialEq)]
enum Errand {
    Providers,
    /// Everybody who could think.
    Offers,
    /// What there is to choose of whoever thinks.
    Choices,
    /// Until a model that they chose is refused.
    Refused,
    /// Until whom they took has said a word.
    Take,
    ForgetKey,
    /// What the record has of the days before.
    Orders,
    /// What somebody lacks who is to think, by who that is.
    Brings(&'static str),
    /// Until they have signed in there, from the card that says that nobody is.
    Browser(&'static str),
    AddsToClaude,
    Internet,
    /// Until it is sure that there is none.
    Offline,
    /// Who else uses the microphone.
    Others,
    /// Until one of them counts, or does not any more.
    OthersCount,
    Download,
    /// What the user said, as this Mac understands it.
    Words,
    /// Until the first one of the screen comes.
    Picture,
    /// Until it has not begun for too long.
    Stuck,
    /// They are about to allow something.
    Permissions,
    /// Until they have done what they do first.
    Welcome,
    /// Until they have seen what is new.
    News,
    /// Until they have seen it for a moment.
    Light(Light),
    /// Until they have read what it means.
    ReadsLight,
    /// What Live lacks.
    Lacks,
    SignIn,
    /// Until it is fetched again.
    SpeechModel,
    /// A pause, and then what failed.
    Again,
    Updates,
    /// Until this version is known to go well.
    Settles,
    /// To look for a moment for the newer version.
    Gap,
    Install,
    /// What they say, for as long as it is recorded.
    Phrases,
    /// To see how much is recorded, without what is too old.
    Recordings,
    /// Until more of it is.
    OldRecordings,
    DeleteRecordings,
    /// What they sent is on its way, under this number.
    Sentence(Number),
    /// Until there is more to tell of how it is used.
    Usage,
    /// That is on its way.
    Letter,
    /// Until they have said whether it may be told.
    AsksUsage,
    /// Until what is known of their plan with Claude does not hold any more.
    Limits,
    /// The app opens where they can see what was found.
    Sees,
    /// Where it has worked behind their windows.
    Behind,
    /// Where the pointer is, after they have looked at the steps.
    Glance,
    /// What happens with what they wait for.
    Waits,
    /// Whether the Mac is plugged in, while they wait.
    Awake,
    /// Until it has said what it says aloud, or they have answered.
    Aloud,
}

/// What comes of an errand.
type Then = Box<dyn FnOnce(&mut App)>;

fn then(change: impl FnOnce(&mut App) + 'static) -> Then {
    Box::new(change)
}

enum Event {
    /// `None`: the user quits.
    Wish(Option<Wish>),
    Session(open::News),
    Microphone(microphone::News),
    Show(show::News),
    Mind(Result<Thinker, String>),
    Errand(Then),
}

impl App {
    fn new(
        ports: Ports,
        wishes: UnboundedReceiver<Wish>,
        seen: watch::Sender<View>,
        stage: Stage,
        touches: UnboundedReceiver<Touch>,
    ) -> App {
        let mut view = seen.borrow().clone();
        view.speech = ports.brains.speech_models();
        // They were told before this start: once is enough.
        let checked = AppCheck::load(&ports.env.home());
        let some_apps_only = checked.is_some_and(|(check, _)| check.some_apps_only);
        let memory = Memory::load(&memory_file(&ports.places));
        let mut tongue = Tongue::reading(view.settings.shown_in.as_deref(), &ports.mac.languages());
        tongue.hears(&memory.not_in_knows().unwrap_or_default().join(" "));
        tongue.hears(&known(&ports.places, &view.settings));
        tongue.hears(&memory.context());
        let (welcomed, known) = (view.settings.welcomed, view.settings.known_news);
        let (told, signs) = unbounded_channel();
        let usage = letters::usage(&ports, view.version);
        let talk_keys = Ok(view.settings.talk_key());
        let mut app = App {
            mind: Mind::new(ports.brains.clone(), ports.env.clone(), &ports.places.app),
            show: Show::new(stage, touches, ports.mac.desk()),
            tasks: Tasks::default(),
            orders: Orders::default(),
            evidence: Evidence::default(),
            pictured: None,
            memory,
            knows: None,
            offer: None,
            recordings: Recordings::in_folder(ports.places.folder.join("voice")),
            usage,
            asking: Asking::default(),
            welcome: (!welcomed).then(Welcome::default),
            news: welcomed.then(|| News::after(known)).flatten(),
            tongue,
            payment_tongue: tongue,
            announced: None,
            ports,
            wishes,
            seen,
            view,
            thinker: None,
            open: None,
            microphone: None,
            errands: Errands::default(),
            asks_what_is_open: None,
            wants: Wants::default(),
            broken: None,
            not_here: None,
            wanted: None,
            took: None,
            signed_out: None,
            not_fetched: None,
            fetches_after: Duration::ZERO,
            fetch_patience: Patience::default(),
            deaf: false,
            some_apps_only,
            awaited: None,
            unseen: None,
            stuck: None,
            hides: None,
            asked: None,
            live: Live::default(),
            greets: false,
            others: Others::default(),
            knows_who: false,
            switched_by_esc: None,
            setback: None,
            patience: Patience::default(),
            said: vec![],
            is_unheard: false,
            begun: None,
            model_thinks: false,
            unsaid: vec![],
            has_voice_over: false,
            answer: None,
            behind: Behind::default(),
            talk_keys,
            is_guarded: true,
            escaped: [false; 2],
            glance: Glance::default(),
            check: None,
            noted: Noted::default(),
            limits: None,
            payer: None,
            takes: 0,
            knows_repeats: false,
            waits: Waits::new(told),
            stirred: Instant::now(),
            has_draft: false,
            is_due: false,
            is_replaced: false,
        };
        app.follow_language();
        app.look_at_permissions();
        app.watch_internet();
        app.hear_signs(signs);
        app.watch_others();
        app.show_as_chosen();
        app.say_if_updated();
        app.settles();
        app.look_at_recordings();
        app
    }

    async fn run(mut self) {
        self.begin_diary();
        while !self.is_replaced {
            self.settle().await;
            self.publish();
            self.note_changes();
            let event = self.next().await;
            if event.is_life() {
                self.stirred = Instant::now();
            }
            self.note(&event);
            match event {
                Event::Wish(Some(wish)) => {
                    if let Wish::Bring(_) | Wish::Take(_) = wish {
                        self.reads_their_file().await;
                    }
                    self.wish(wish);
                }
                Event::Wish(None) => break,
                Event::Session(news) => self.told(news).await,
                Event::Microphone(news) => self.heard(news),
                Event::Show(news) => self.touched(news),
                Event::Mind(news) => self.thinks(news).await,
                Event::Errand(then) => then(&mut self),
            }
        }
        self.leave().await;
        // Whoever quits has perhaps just told it something.
        self.learns_of_them();
        self.ports.updates.settled();
        self.end_diary();
    }

    async fn next(&mut self) -> Event {
        loop {
            let event = first_of([
                self.wishes.recv().map(Event::Wish).boxed_local(),
                there(self.open.as_mut().map(Open::next))
                    .map(Event::Session)
                    .boxed_local(),
                there(self.microphone.as_mut().map(Microphone::next))
                    .map(Event::Microphone)
                    .boxed_local(),
                self.show.next().map(Event::Show).boxed_local(),
                self.mind.next().map(Event::Mind).boxed_local(),
                self.errands.next().map(Event::Errand).boxed_local(),
            ])
            .await;
            match event {
                // Many times a second, and nothing follows from it here.
                Event::Microphone(microphone::News::Sound {
                    samples,
                    level,
                    is_back: false,
                }) if !self.begins_live() => self.pass_on(&samples, level),
                event => return event,
            }
        }
    }

    fn wish(&mut self, wish: Wish) {
        match wish {
            Wish::Ask(text) => self.ask(&text),
            Wish::Rehearse(text) => self.rehearse(text),
            Wish::Talk(on) => self.talk(on),
            Wish::Live(on) => self.switch_live(on),
            Wish::Stop => self.stop(),
            Wish::Again => {
                self.fetch_again();
                self.try_again();
            }
            Wish::Agree(yes) => self.agree(yes),
            Wish::Change(change) => self.change(change),
            Wish::Know(change) => self.change_what_it_knows(change),
            Wish::Bring(provider) => self.bring(provider),
            Wish::AddToClaude => self.add_to_claude(),
            Wish::SeeOffers => {
                self.look_at_offers();
                self.look_at_choices();
            }
            Wish::Take(pick) => self.take(pick),
            Wish::Choose(wanted) => self.choose(&wanted),
            Wish::Stay => self.stay(),
            Wish::ForgetKey(provider) => self.forget_key(provider),
            Wish::Allow => self.allow(),
            Wish::OpenSystemSettings => self.open_system_settings(),
            Wish::SeePermissions => self.look_at_permissions(),
            Wish::SeeVersion => self.ports.updates.look_now(),
            Wish::SeeAccount => self.look_at_account(),
            Wish::Forget => self.forget(),
            Wish::DeleteRecordings => self.delete_recordings(),
            Wish::TalkKeys(keys) => self.talk_keys = keys,
            Wish::Repeat(change) => self.change_repeat(&change),
            Wish::Ring(ring) => self.show.stage.goes_on_at(ring),
            Wish::Icon(icon) => {
                self.found_home(icon);
                self.found_arrow(icon);
            }
            Wish::BoxOpens => self.show.stage.rest_consent(),
            Wish::Usage(yes) => self.answers_usage(yes, None),
            Wish::Sample(on) => self.sample(on),
            Wish::Writes(on) => self.has_draft = on,
        }
    }

    /// Makes what there is what the user wants.
    async fn settle(&mut self) {
        // Whoever has a session looks when they want something, and what they typed waits for this.
        if self.open.is_none() || self.wants.request.is_some() || self.knows.is_none() {
            self.look_in_their_file();
        }
        let known = self.learns_of_them();
        *self.mind.tongue.lock() = self.tongue;
        *self.mind.shown.lock() = self.view.shown_in;
        *self.mind.aloud.lock() = self.view.settings.speaks;
        self.mind.choose(&self.view.settings, known);

        let plan = self.plan();
        let goes_on = self.open.as_mut().zip(plan.as_ref());
        if !goes_on.is_some_and(|(open, plan)| open.follow(plan)) {
            let is_at_something = !self.orders.under_way().is_empty();
            // Of what macOS took away they read on a card.
            match self.forbidden() {
                Some(_) => _ = self.leave().await,
                None => self.break_off().await,
            }
            match plan {
                Some(plan) => {
                    self.is_allowed_again();
                    self.enter(plan);
                }
                None => {
                    // Nobody is there to do any of it. Whoever comes next says what still goes on.
                    self.view.repeats = Arc::default();
                    if is_at_something {
                        self.tell_forbidden();
                    }
                }
            }
        }
        if self.wants_anything()
            && let Some(problem) = self.blocked(self.shown())
        {
            self.give_up(&problem.notice);
        }
        self.follow_others();
        self.follow_aloud();
        self.follow_voice();
        self.record_voice();
        // What they say may be a no to what is about to happen.
        let talks = self.is_unheard || self.wants.pressed.is_some();
        self.show.stage.hold(talks, now());
        self.show_that_it_thinks();
        self.show_internet();
        self.show_limits();
        self.fetch_speech_model();
        self.look_for_needs();
        self.look_for_a_picture();
        self.look_if_stuck();
        self.look_for_updates();
        self.look_for_a_gap();
        self.hint();
        self.look_at_light();
        self.follow_glance();
        self.follow_welcome();
        self.follow_news();
        self.follow_letters();
        self.follow_usage();
        self.show.stage.to_do(&self.view.settings.to_do, now());
        self.deliver();
    }

    fn wants_anything(&self) -> bool {
        self.wants.request.is_some() || self.wants.talks
    }

    fn give_up(&mut self, why: &Notice) {
        if matches!(self.wants.request, Some(Request::Rehearse(_))) {
            self.view.rehearsal = Some(Rehearsal::Failed(self.as_they_know_it(&why.full)));
        }
        self.wants = Wants::default();
        self.notify(why);
    }

    fn stop(&mut self) {
        if let Some(open) = &self.open {
            open.session.stop(NackScope::Escape);
        }
        // Nothing that they said until now is for what comes next, which Live
        // goes on to hear.
        self.wants = Wants::default();
        self.glance.is_over();
        self.microphone.take_if(|microphone| !microphone.is_live());
        self.said.clear();
        (self.is_unheard, self.begun) = (false, None);
        self.errands.cancel(&Errand::Words);
        self.hush();
        if self.rehearses() {
            self.view.rehearsal = Some(Rehearsal::Failed(self.shown().orders.ended.by_hand.into()));
        }
        self.show.stage.cancel_preview(now());
    }

    /// What went wrong may not go wrong any more.
    fn try_again(&mut self) {
        self.setback = None;
        self.patience = Patience::default();
        self.errands.cancel(&Errand::Again);
        self.look_at_permissions();
        if self
            .view
            .problem
            .as_ref()
            .is_some_and(|problem| problem.fix == Fix::Models)
        {
            self.look_at_models();
        }
        if self.open.is_some() {
            return;
        }
        let failed = self.thinker.take_if(|thinker| thinker.brain.is_err()).is_some();
        let broke = self.broken.take().is_some();
        if failed || (broke && self.thinker.is_none()) {
            self.mind.again();
        }
    }

    /// What does not work, and they have to know: a line beside the companion,
    /// and all of it where they can read it. From now on "report this" is about
    /// that.
    fn notify(&mut self, notice: &Notice) {
        self.evidence().fails_in_passing(&notice.full);
        self.mention(&notice.by_host(&self.their_server()));
    }

    /// `words` about whoever thinks, for their eyes: see [`crate::host`].
    fn as_they_know_it(&self, words: &str) -> String {
        by_host(words, &self.their_server()).into_owned()
    }

    /// Where a server of their own is. Empty: they have none.
    fn their_server(&self) -> String {
        let config = self.thinker.as_ref().map(|thinker| &thinker.config);
        config
            .map(|config| config.base_url_unchecked(SERVER))
            .unwrap_or_default()
    }

    /// The same of what is no failure, or may name something of theirs: no report
    /// is about it.
    fn mention(&mut self, notice: &Notice) {
        self.show.stage.error(&notice.short, now());
        if notice.has_more() {
            self.show.stage.say(&notice.full, now());
        }
    }

    /// Whatever goes wrong with a file, the app goes on. Returns whether nothing did.
    fn saved(&mut self, failed: Failed, done: io::Result<()>) -> bool {
        if let Err(why) = &done {
            self.notify(&Notice::failed(failed, &dardo_kernel::private::reason(why)));
        }
        done.is_ok()
    }
}

fn missing(lack: Lack, texts: &Texts) -> Problem {
    Problem {
        notice: Notice::told(lack.told(&texts.notices)),
        fix: Fix::Allow(lack),
    }
}

/// It stops nothing: in an app they chose it can still work.
fn some_apps_only(texts: &Texts) -> Problem {
    Problem {
        notice: Notice::told(texts.notices.some_apps_only),
        fix: Fix::OpenSettings,
    }
}

fn choices(view: &View, has_voice_over: bool) -> Choices {
    let settings = &view.settings;
    Choices {
        companion: settings.companion,
        follows_pointer: settings.follows_pointer,
        speed: settings.speed,
        text_size: settings.text_size,
        speaks: settings.speaks && !settings.is_muted() && !has_voice_over,
        drawings_seen: settings.drawings_seen,
        in_screenshots: settings.in_screenshots,
        list_in_corner: settings.list_in_corner,
        shown_in: view.shown_in,
    }
}

fn settings_file(places: &Places) -> PathBuf {
    places.folder.join("settings.json")
}

fn tasks_file(places: &Places) -> PathBuf {
    places.folder.join("tasks.json")
}

/// With what they told it to remember.
fn knows_file(places: &Places) -> PathBuf {
    places.folder.join(KNOWS)
}

/// What stands in there of theirs, for whoever wants to know what they talk in.
fn known(places: &Places, settings: &Settings) -> String {
    let mut knows = Knows::new(knows_file(places));
    // Who has to go by it says why it cannot be read.
    if !settings.memory || knows.look().is_err() {
        return String::new();
    }
    let book = knows.book();
    let texts = book.cards.iter().map(|card| &card.text);
    let all: Vec<&str> = book.sentences.iter().chain(texts).map(String::as_str).collect();
    all.join(" ")
}

fn memory_file(places: &Places) -> PathBuf {
    places.folder.join("memory.json")
}
